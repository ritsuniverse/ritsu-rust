use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rodio::{DeviceSinkBuilder, MixerDeviceSink, Player, Source, buffer::SamplesBuffer};

/// Music and effects share one output device. Music samples are decoded and
/// cached before playback so the audio thread never reads the beatmap file.
pub struct Audio {
    device: Option<MixerDeviceSink>,
    music: Option<Player>,
    cached_music: Option<(PathBuf, SamplesBuffer)>,
    hit_sound: SamplesBuffer,
    elapsed: Duration,
    started_at: Option<Instant>,
}

impl Default for Audio {
    fn default() -> Self {
        const SAMPLE_RATE: u32 = 44_100;
        let samples = (0..SAMPLE_RATE / 20)
            .map(|index| {
                let t = index as f32 / SAMPLE_RATE as f32;
                let envelope = (-t * 95.0).exp();
                (t * 1350.0 * std::f32::consts::TAU).sin() * envelope * 0.18
            })
            .collect::<Vec<_>>();
        let hit_sound = SamplesBuffer::new(
            1.try_into().unwrap(),
            SAMPLE_RATE.try_into().unwrap(),
            samples,
        );
        Self {
            device: None,
            music: None,
            cached_music: None,
            hit_sound,
            elapsed: Duration::ZERO,
            started_at: None,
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
            let file = File::open(path)
                .map_err(|error| format!("Cannot open audio {}: {error}", path.display()))?;
            let decoder = rodio::Decoder::try_from(file)
                .map_err(|error| format!("Cannot decode audio {}: {error}", path.display()))?;
            let channels = decoder.channels();
            let sample_rate = decoder.sample_rate();
            // Bound decoded audio to 256 MiB of samples, including malformed inputs.
            const MAX_SAMPLES: usize = 64 * 1024 * 1024;
            let samples: Vec<_> = decoder.take(MAX_SAMPLES + 1).collect();
            if samples.len() > MAX_SAMPLES {
                return Err(format!(
                    "Audio exceeds the 256 MiB decoded sample limit: {}",
                    path.display()
                ));
            }
            if samples.is_empty() {
                return Err(format!("Audio contains no samples: {}", path.display()));
            }
            self.cached_music = Some((
                path.to_owned(),
                SamplesBuffer::new(channels, sample_rate, samples),
            ));
        }

        if self.device.is_none() {
            self.device = Some(
                DeviceSinkBuilder::open_default_sink()
                    .map_err(|error| format!("Cannot open audio output: {error}"))?,
            );
        }

        self.stop();
        let music = Player::connect_new(self.device.as_ref().unwrap().mixer());
        music.set_volume(0.7);
        music.append(self.cached_music.as_ref().unwrap().1.clone());
        self.music = Some(music);
        self.started_at = Some(Instant::now());
        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(music) = self.music.take() {
            music.stop();
        }
        self.started_at = None;
        self.elapsed = Duration::ZERO;
    }

    pub fn pause(&mut self) {
        if let Some(started_at) = self.started_at.take() {
            self.elapsed += started_at.elapsed();
            if let Some(music) = &self.music {
                music.pause();
            }
        }
    }

    pub fn resume(&mut self) {
        if self.started_at.is_none()
            && let Some(music) = &self.music
        {
            music.play();
            self.started_at = Some(Instant::now());
        }
    }

    /// The map clock advances during playback, remains fixed while paused,
    /// and keeps advancing after a song ends for final object judgments.
    pub fn position_ms(&self) -> f64 {
        let elapsed = self.elapsed
            + self
                .started_at
                .map_or(Duration::ZERO, |start| start.elapsed());
        elapsed.as_secs_f64() * 1000.0
    }

    pub fn hit(&mut self) {
        if let Some(device) = &self.device {
            device.mixer().add(self.hit_sound.clone());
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
        if self.smoke_frames.is_some() || self.audio.started_at.is_some() {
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
    let options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: egui::ViewportBuilder::default()
            .with_title("Ritsu")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([800.0, 600.0]),
        ..Default::default()
    };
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
