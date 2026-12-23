//! Native endpoint identities are independent of their (possibly duplicate) display names.
use super::{Audio, MixerDeviceSink, Player};
use ritsu_contracts::AudioOutput;
use rodio::{
    DeviceSinkBuilder,
    cpal::{
        self, BufferSize, Device, StreamError,
        traits::{DeviceTrait, HostTrait},
    },
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::{Duration, Instant};

/// Zero asks the driver to choose its buffer.
pub const BUFFER_SIZES: [u32; 6] = [0, 128, 256, 512, 1024, 2048];

fn describe(device: &Device) -> Option<AudioOutput> {
    let id = device.id().ok()?.to_string();
    let name = device
        .description()
        .map(|d| d.name().to_owned())
        .unwrap_or_else(|_| id.clone());
    Some(AudioOutput { id, name })
}

pub fn devices() -> Result<Vec<AudioOutput>, String> {
    let mut list: Vec<_> = cpal::default_host()
        .output_devices()
        .map_err(|e| e.to_string())?
        .filter_map(|device| describe(&device))
        .collect();
    list.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
    list.dedup_by(|a, b| a.id == b.id);
    Ok(list)
}

pub(super) struct State {
    preferred: Option<AudioOutput>,
    frames: u32,
    fallback: bool,
    lost: Arc<AtomicBool>,
    retry: Option<Instant>,
    pending_status: Option<String>,
    pub(super) generation: Arc<()>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            preferred: None,
            frames: 512,
            fallback: false,
            lost: Arc::default(),
            retry: None,
            pending_status: None,
            generation: Arc::default(),
        }
    }
}

pub fn status(ctx: &egui::Context) -> Option<String> {
    ctx.data(|d| d.get_temp(egui::Id::new("audio.output.status")))
}

fn buffer_ms(size: &BufferSize, rate: u32) -> f64 {
    match size {
        BufferSize::Fixed(frames) => *frames as f64 * 1000. / rate as f64,
        BufferSize::Default => 20.,
    }
}

fn open(device: Device, frames: u32, lost: &Arc<AtomicBool>) -> Result<MixerDeviceSink, String> {
    let signal = Arc::clone(lost);
    let callback = move |error| {
        if !matches!(error, StreamError::BufferUnderrun) {
            signal.store(true, Ordering::Release);
        }
    };
    let requested = if frames == 0 {
        BufferSize::Default
    } else {
        BufferSize::Fixed(frames)
    };
    DeviceSinkBuilder::from_device(device.clone())
        .and_then(|b| {
            b.with_buffer_size(requested)
                .with_error_callback(callback.clone())
                .open_stream()
        })
        .or_else(|_| {
            DeviceSinkBuilder::from_device(device)?
                .with_error_callback(callback)
                .open_sink_or_fallback()
        })
        .map_err(|error| error.to_string())
}

impl State {
    fn connect(&mut self) -> Result<MixerDeviceSink, String> {
        let host = cpal::default_host();
        let preferred = self.preferred.as_ref().and_then(|p| {
            host.output_devices()
                .ok()?
                .find(|device| device.id().is_ok_and(|id| id.to_string() == p.id))
        });
        let mut error = String::from("No audio output is available.");
        let default = host.default_output_device();
        let others = || host.output_devices().into_iter().flatten();
        for device in preferred
            .into_iter()
            .chain(default)
            .chain(std::iter::once_with(others).flatten())
        {
            let lost = Arc::default();
            let info = describe(&device);
            match open(device, self.frames, &lost) {
                Ok(mut sink) => {
                    sink.log_on_drop(false);
                    self.lost = lost;
                    self.retry = None;
                    let fallback = self
                        .preferred
                        .as_ref()
                        .is_some_and(|p| info.as_ref().is_none_or(|d| d.id != p.id));
                    self.fallback = fallback;
                    let name = info.map_or_else(|| "Audio output".into(), |d| d.name);
                    let config = sink.config();
                    let hz = config.sample_rate().get();
                    let latency = buffer_ms(config.buffer_size(), hz);
                    let prefix = if fallback {
                        "Preferred output unavailable. Using "
                    } else {
                        "Active output · "
                    };
                    let size = match config.buffer_size() {
                        BufferSize::Fixed(n) => format!("{n} frames"),
                        BufferSize::Default => "driver buffer".into(),
                    };
                    self.pending_status = Some(format!(
                        "{prefix}{name} · {hz} Hz · {size} · ~{latency:.1} ms estimated buffer"
                    ));
                    return Ok(sink);
                }
                Err(e) => error = e,
            }
        }
        let message = format!("Cannot open audio output: {error}");
        self.pending_status = Some(message.clone());
        Err(message)
    }
}

impl Audio {
    pub fn configure_output(&mut self, preferred: Option<AudioOutput>, frames: u32) {
        let changed = self.output.preferred != preferred || self.output.frames != frames;
        self.output.preferred = preferred;
        self.output.frames = frames;
        if self.device.is_some() && (changed || self.output.fallback || self.output.retry.is_some())
        {
            let _ = self.replace_output();
        }
    }

    fn replace_output(&mut self) -> Result<(), String> {
        // Keep the existing stream until a replacement is ready. Re-cue from
        // the old clock before changing its buffer estimate, preserving pause and rate.
        let sink = self.output.connect()?;
        let position = self
            .playback
            .as_ref()
            .and_then(|p| p.samples.as_ref())
            .map(|_| self.position_ms());
        let config = sink.config();
        self.buffer_ms = buffer_ms(config.buffer_size(), config.sample_rate().get());
        self.device = Some(sink);
        self.output.generation = Arc::default();
        if let Some(position) = position {
            self.seek_ms(position);
        }
        Ok(())
    }

    pub(super) fn poll_output(&mut self, ctx: &egui::Context) {
        let retry = self.output.retry.is_some_and(|d| Instant::now() >= d);
        if (self.output.lost.swap(false, Ordering::AcqRel) || retry)
            && self.replace_output().is_err()
        {
            self.output.retry = Some(Instant::now() + Duration::from_secs(2));
        }
        if let Some(message) = self.output.pending_status.take() {
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("audio.output.status"), message));
        }
    }

    pub(super) fn open_player(&mut self) -> Result<Player, String> {
        if self.device.is_none() || self.output.retry.is_some() {
            self.replace_output()?;
        }
        Ok(Player::connect_new(self.device.as_ref().unwrap().mixer()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn buffer_duration_uses_negotiated_rate() {
        assert_eq!(buffer_ms(&BufferSize::Fixed(480), 48000), 10.);
        assert_eq!(buffer_ms(&BufferSize::Fixed(441), 44100), 10.);
        assert_eq!(buffer_ms(&BufferSize::Default, 44100), 20.);
    }

    #[test]
    #[ignore = "requires an available physical output"]
    fn native_output_switch_keeps_pause_and_missing_preference() {
        let first = devices().unwrap().into_iter().next().unwrap();
        let mut audio = Audio::default();
        audio.configure_output(Some(first), 512);
        let player = audio.open_player().unwrap();
        let track = super::super::SamplesBuffer::new(
            1.try_into().unwrap(),
            48000.try_into().unwrap(),
            vec![0.; 96000],
        );
        audio.start_player(player, track, true);
        audio.seek_ms(500.);
        audio.set_speed(0.75);
        let missing = AudioOutput {
            id: "ritsu-missing-device".into(),
            name: "Missing".into(),
        };
        audio.configure_output(Some(missing.clone()), 1024);
        assert!(audio.output.fallback);
        assert_eq!(audio.output.preferred, Some(missing));
        assert!(audio.music.as_ref().unwrap().is_paused());
        assert_eq!(audio.position_ms(), 500.);
        assert_eq!(audio.speed(), 0.75);
        audio.configure_output(None, 0);
        assert!(!audio.output.fallback);
        assert_eq!(audio.position_ms(), 500.);
    }

    #[test]
    fn configuring_silent_replay_never_opens_hardware() {
        let mut audio = Audio::default();
        audio.start_silent(true);
        audio.seek_ms(1450.);
        audio.set_speed(0.75);
        let missing = AudioOutput {
            id: "missing".into(),
            name: "Headphones".into(),
        };
        audio.configure_output(Some(missing.clone()), 256);
        assert!(audio.device.is_none());
        assert_eq!(audio.position_ms(), 1450.);
        assert_eq!(audio.speed(), 0.75);
        assert_eq!(audio.output.preferred, Some(missing));
    }
}
