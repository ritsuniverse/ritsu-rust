mod clock;
mod sounds;

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use clock::PlaybackClock;
use rodio::{
    DeviceSinkBuilder, MixerDeviceSink, Player, Source, buffer::SamplesBuffer, cpal::BufferSize,
};

/// Music and effects share one output device. All sounds are decoded and
/// cached before playback so the audio thread never reads the beatmap file.
pub struct Audio {
    device: Option<MixerDeviceSink>,
    music: Option<Player>,
    cached_music: Option<(PathBuf, SamplesBuffer)>,
    hits_dir: Option<PathBuf>,
    hit_sounds: [SamplesBuffer; 4],
    clock: Cell<PlaybackClock>,
    duration_ms: f64,
    buffer_ms: f64,
}

impl Default for Audio {
    fn default() -> Self {
        Self {
            device: None,
            music: None,
            cached_music: None,
            hits_dir: None,
            hit_sounds: std::array::from_fn(sounds::stock),
            clock: Cell::new(PlaybackClock::default()),
            duration_ms: 0.0,
            buffer_ms: 0.0,
        }
    }
}

impl Audio {
    pub fn play(&mut self, path: &Path) -> Result<(), String> {
        if self
            .cached_music
            .as_ref()
            .map(|(cached, _)| cached.as_path())
            != Some(path)
        {
            // Bound decoded audio to 256 MiB of samples, including malformed inputs.
            let decoded = sounds::decode(path, 64 * 1024 * 1024)?;
            self.cached_music = Some((path.to_owned(), decoded));
        }

        if self.device.is_none() {
            // The upstream game targets a 10 ms output buffer. Rodio defaults
            // to approximately 50 ms; request 512 frames and retain its stable
            // fallback when the device does not support a smaller buffer.
            let mut device = DeviceSinkBuilder::from_default_device()
                .and_then(|builder| {
                    builder
                        .with_buffer_size(BufferSize::Fixed(512))
                        .open_stream()
                })
                .or_else(|_| DeviceSinkBuilder::open_default_sink())
                .map_err(|error| format!("Cannot open audio output: {error}"))?;
            let config = device.config();
            self.buffer_ms = match config.buffer_size() {
                BufferSize::Fixed(frames) => {
                    *frames as f64 / config.sample_rate().get() as f64 * 1000.0
                }
                BufferSize::Default => 20.0,
            };
            device.log_on_drop(false);
            self.device = Some(device);
        }

        let decoded = &self.cached_music.as_ref().unwrap().1;
        self.duration_ms = decoded.total_duration().unwrap_or_default().as_secs_f64() * 1000.0;
        let samples = decoded.clone();
        self.stop();
        let music = Player::connect_new(self.device.as_ref().unwrap().mixer());
        music.set_volume(0.7);
        self.clock.get_mut().restart(Instant::now());
        music.append(samples);
        self.music = Some(music);
        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(music) = self.music.take() {
            music.stop();
        }
        self.clock.set(PlaybackClock::default());
    }

    pub fn pause(&mut self) {
        if self.clock.get().tick.is_some() {
            // Freeze the latest interpolated position before asking the
            // already-buffered audio to stop.
            self.position_ms();
            if let Some(music) = &self.music {
                music.pause();
            }
            self.clock.get_mut().pause();
        }
    }

    pub fn resume(&mut self) {
        if self.clock.get().tick.is_none()
            && let Some(music) = &self.music
        {
            music.play();
            self.clock.get_mut().resume(Instant::now());
        }
    }

    /// Interpolates the position of buffers submitted to the audio device.
    /// The output-buffer duration is a latency estimate, not a DAC timestamp.
    /// The same clock continues through the post-roll when the source ends.
    pub fn position_ms(&self) -> f64 {
        let mut clock = self.clock.get();
        let (source_ms, drained) = self.music.as_ref().map_or((0.0, false), |music| {
            (music.get_pos().as_secs_f64() * 1000.0, music.empty())
        });
        let position = clock.sample(
            Instant::now(),
            source_ms,
            drained,
            self.duration_ms,
            self.buffer_ms,
        );
        self.clock.set(clock);
        position
    }

    /// Position of samples already submitted to the output device, before
    /// output-buffer compensation. Useful for comparing the map clock
    /// with the source in diagnostics.
    pub fn submitted_audio_position_ms(&self) -> Option<f64> {
        self.music
            .as_ref()
            .map(|music| music.get_pos().as_secs_f64() * 1000.0)
    }

    /// Nominal output latency used by the interpolation. Physical latency
    /// depends on the system mixer, hardware and driver.
    pub fn estimated_output_buffer_ms(&self) -> f64 {
        self.buffer_ms
    }

    /// Prepare unindexed normal sample-set overrides from a beatmap directory.
    /// Missing or invalid sample files use the corresponding stock effect.
    pub fn prepare_hits(&mut self, dir: &Path) {
        if self.hits_dir.as_deref() != Some(dir) {
            self.hit_sounds = sounds::prepare(dir);
            self.hits_dir = Some(dir.to_owned());
        }
    }

    pub fn hit(&mut self) {
        self.hit_sample(0);
    }

    /// Every successful hit plays normal, with the osu! hit flags adding
    /// whistle (2), finish (4) and clap (8) concurrently.
    pub fn hit_sample(&mut self, bits: u8) {
        if let Some(device) = &self.device {
            let mixer = device.mixer();
            mixer.add(self.hit_sounds[0].clone());
            for (index, sample) in self.hit_sounds.iter().enumerate().skip(1) {
                if bits & (1 << index) != 0 {
                    mixer.add(sample.clone());
                }
            }
        }
    }
}
struct Application<F> {
    callback: F,
    audio: Audio,
    smoke_frames: Option<u32>,
    last_frame: Option<Instant>,
    frame_intervals: Vec<f64>,
}

impl<F> eframe::App for Application<F>
where
    F: FnMut(&egui::Context, &mut Audio),
{
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        (self.callback)(context, &mut self.audio);
        // Keep the game clock rendering even when the mouse is stationary.
        if self.smoke_frames.is_some() || self.audio.clock.get().tick.is_some() {
            context.request_repaint()
        } else {
            context.request_repaint_after(Duration::from_millis(32))
        }
        if let Some(remaining) = &mut self.smoke_frames {
            let now = Instant::now();
            if let Some(previous) = self.last_frame.replace(now) {
                self.frame_intervals
                    .push((now - previous).as_secs_f64() * 1000.0);
            }
            *remaining -= 1;
            if *remaining == 0 {
                if !self.frame_intervals.is_empty() {
                    self.frame_intervals.sort_by(f64::total_cmp);
                    let count = self.frame_intervals.len();
                    let p99 = self.frame_intervals[(0.99 * count as f64).ceil() as usize - 1];
                    eprintln!(
                        "Ritsu rendered {} frames; frame interval p99 = {:.2} ms",
                        count + 1,
                        p99
                    );
                }
                context.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

pub fn run(app: impl FnMut(&egui::Context, &mut Audio) + 'static) -> Result<(), String> {
    let smoke_frames = std::env::var("RITSU_SMOKE").ok().map(|value| {
        value
            .parse::<u32>()
            .ok()
            .filter(|count| *count > 1)
            .unwrap_or(8)
    });
    let mut options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_title("Ritsu")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([800.0, 600.0]),
        ..Default::default()
    };
    // Keep VSync while limiting how many completed frames can queue for presentation.
    options.wgpu_options.desired_maximum_frame_latency = Some(1);
    eframe::run_native(
        "Ritsu",
        options,
        Box::new(move |_| {
            Ok(Box::new(Application {
                callback: app,
                audio: Audio::default(),
                smoke_frames,
                last_frame: None,
                frame_intervals: Vec::new(),
            }))
        }),
    )
    .map_err(|error| error.to_string())
}
