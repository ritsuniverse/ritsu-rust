mod clock;
mod input;
pub mod keyboard;
pub mod preview;
pub mod render;
pub mod scene;
pub mod scene_egui;
mod sounds;
pub mod ui;

pub use input::{GameplayInput, GameplayInputKind};

use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use clock::PlaybackClock;
use rodio::{
    DeviceSinkBuilder, MixerDeviceSink, Player, Source, buffer::SamplesBuffer, cpal::BufferSize,
};

/// Immutable decoded buffers, shared by the loader, live output and retries.
/// No device, input capture, playback cursor or user settings are transferred.
#[derive(Clone)]
pub struct PreparedAudio {
    music: SamplesBuffer,
    skin_sounds: [SamplesBuffer; 4],
    hit_sounds: [SamplesBuffer; 4],
    samples: Arc<HashMap<PathBuf, SamplesBuffer>>,
    sample_count: usize,
}

impl PreparedAudio {
    /// Conservative PCM budget. A fallback shared between sets counts twice.
    pub fn decoded_bytes(&self) -> usize {
        let effects: usize = self
            .skin_sounds
            .iter()
            .chain(&self.hit_sounds)
            .map(|s| s.len())
            .sum();
        (self.music.len() + self.sample_count + effects) * std::mem::size_of::<f32>()
    }
}

/// Music and effects share one output device. All sounds are decoded and
/// cached before playback so the audio thread never reads the beatmap file.
pub struct Audio {
    counters: FrameMetrics,
    device: Option<MixerDeviceSink>,
    music: Option<Player>,
    preview: std::sync::Weak<Player>,
    prepared_music: Option<SamplesBuffer>,
    hits_dir: Option<PathBuf>,
    skin_sounds: [SamplesBuffer; 4],
    hit_sounds: [SamplesBuffer; 4],
    clock: Cell<PlaybackClock>,
    playback: Option<Playback>,
    buffer_ms: f64,
    music_volume: f32,
    mix: Mix,
    window: WindowPreferences,
    effects_volume: f32,
    fps_limit: Option<u32>,
    precise_limiter: bool,
    fullscreen_change: Option<bool>,
    samples: Arc<HashMap<PathBuf, SamplesBuffer>>,
    sample_count: usize,
    gameplay_keys: [u16; 2],
    #[cfg(windows)]
    capture: Option<input::Capture>,
    input_enabled: bool,
    input_mapping: input::InputTimeMapping,
    input_scale: f32,
}

struct Mix {
    music: f32,
    effects: f32,
    active: f32,
    inactive: f32,
    preview: f32,
    focused: bool,
    focus_gain: f32,
    fade: Option<(Instant, f32)>,
}
#[derive(Default)]
struct WindowPreferences {
    confine: ritsu_contracts::MouseConfinement,
    grabbed: bool,
    minimise: bool,
    ui_scale: Option<f32>,
    resolution: Option<[u32; 2]>,
    pending: bool,
    fullscreen: bool,
}

/// Each cue starts a fresh rodio timebase. Keep the original PCM cursor
/// available even after the player drains, so rewinding always works.
struct Playback {
    samples: Option<SamplesBuffer>,
    origin_ms: f64,
    speed: f32,
    rate: f64,
    remaining_ms: f64,
}

impl Playback {
    fn new(samples: Option<SamplesBuffer>) -> Self {
        Self {
            samples,
            origin_ms: 0.,
            speed: 1.,
            rate: 1.,
            remaining_ms: 0.,
        }
    }

    fn map_ms(&self, elapsed_ms: f64) -> f64 {
        self.origin_ms + elapsed_ms * self.rate
    }
}

/// Bounded, decoded effect prepared outside the audio lock.
pub struct Audition(SamplesBuffer);
impl Audition {
    pub fn decode(bytes: &[u8], name: &Path) -> Result<Self, String> {
        sounds::decode_bytes(bytes, name, 512 * 1024).map(Self)
    }
}

impl Default for Audio {
    fn default() -> Self {
        Self {
            device: None,
            counters: FrameMetrics::default(),
            music: None,
            preview: std::sync::Weak::new(),
            prepared_music: None,
            hits_dir: None,
            skin_sounds: std::array::from_fn(sounds::stock),
            hit_sounds: std::array::from_fn(sounds::stock),
            clock: Cell::new(PlaybackClock::default()),
            playback: None,
            buffer_ms: 0.0,
            music_volume: 0.7,
            mix: Mix {
                music: 0.7,
                effects: 1.,
                active: 1.,
                inactive: 1.,
                preview: 1.,
                focused: true,
                focus_gain: 1.,
                fade: None,
            },
            window: WindowPreferences::default(),
            effects_volume: 1.0,
            fps_limit: None,
            precise_limiter: false,
            fullscreen_change: None,
            samples: Arc::default(),
            sample_count: 0,
            gameplay_keys: [90, 88],
            #[cfg(windows)]
            capture: None,
            input_enabled: false,
            input_mapping: input::InputTimeMapping::default(),
            input_scale: 1.0,
        }
    }
}

/// Times in milliseconds. Input age ends at native dequeue, not scanout.
#[derive(Default, Clone, Copy, Debug)]
pub struct FrameMetrics {
    pub layers: [render::LayerMetrics; 5],
    pub draws: u64,
    pub triangles: u64,
    pub gpu_ms: Option<f64>,
    pub queue_max: Option<f64>,
    pub oldest_input: Option<Instant>,
    pub input_to_ui: Option<f64>,
    pub events: usize,
    pub native: bool,
    pub worker_ms: f64,
    pub ticks: usize,
    pub wait_ms: f64,
    pub buffer_ms: f64,
    pub samples_bytes: usize,
}
impl Audio {
    pub fn record_worker(&mut self, time: Duration) {
        self.counters.ticks += 1;
        self.counters.worker_ms += time.as_secs_f64() * 1000.;
    }
    pub fn take_metrics(&mut self) -> FrameMetrics {
        let mut m = std::mem::take(&mut self.counters);
        m.input_to_ui = m
            .oldest_input
            .map(|time| time.elapsed().as_secs_f64() * 1000.);
        m.buffer_ms = self.buffer_ms;
        m.samples_bytes = self.sample_count * std::mem::size_of::<f32>();
        m
    }

    /// Decode on a loader thread. A path alone never identifies the contents.
    pub fn prepare_music(&mut self, path: &Path) -> Result<(), String> {
        self.prepared_music = None;
        // Bound decoded audio to 256 MiB of samples, including malformed inputs.
        self.prepared_music = Some(sounds::decode(path, 64 * 1024 * 1024)?);
        Ok(())
    }

    pub fn into_prepared(self) -> Result<PreparedAudio, String> {
        Ok(PreparedAudio {
            music: self.prepared_music.ok_or("Music has not been prepared.")?,
            skin_sounds: self.skin_sounds,
            hit_sounds: self.hit_sounds,
            samples: self.samples,
            sample_count: self.sample_count,
        })
    }

    pub fn play(&mut self, path: &Path) -> Result<(), String> {
        self.prepare_music(path)?;
        let samples = self.prepared_music.take().unwrap();
        let player = self.open_player()?;
        self.start_player(player, samples, false);
        Ok(())
    }

    /// Open output before replacing any live state. No file reads or decoding.
    pub fn play_prepared(&mut self, prepared: &PreparedAudio, paused: bool) -> Result<(), String> {
        let player = self.open_player()?;
        self.install_prepared(player, prepared, paused);
        Ok(())
    }

    fn install_prepared(&mut self, player: Player, prepared: &PreparedAudio, paused: bool) {
        self.skin_sounds = prepared.skin_sounds.clone();
        self.hit_sounds = prepared.hit_sounds.clone();
        self.hits_dir = None;
        self.samples = prepared.samples.clone();
        self.sample_count = prepared.sample_count;
        self.start_player(player, prepared.music.clone(), paused);
    }

    fn open_player(&mut self) -> Result<Player, String> {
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

        Ok(Player::connect_new(self.device.as_ref().unwrap().mixer()))
    }

    fn start_player(&mut self, music: Player, samples: SamplesBuffer, paused: bool) {
        self.stop();
        self.playback = Some(Playback::new(Some(samples)));
        self.cue(Some(music), 0., paused);
    }

    /// Drive replay time without an output device.
    pub fn start_silent(&mut self, paused: bool) {
        self.stop();
        self.playback = Some(Playback::new(None));
        self.cue(None, 0., paused);
    }

    pub fn speed(&self) -> f32 {
        self.playback.as_ref().map_or(1., |p| p.speed)
    }

    /// Changes pitch with speed. Re-cue at the current map position so
    /// rodio never reinterprets elapsed samples at the new sample rate.
    pub fn set_speed(&mut self, speed: f32) {
        if !speed.is_finite() {
            return;
        }
        let speed = speed.clamp(0.05, 2.);
        if self.speed() != speed
            && let Some(playback) = &mut self.playback
        {
            playback.speed = speed;
            self.seek_ms(self.position_ms());
        }
    }

    /// Seek in audio milliseconds, preserving the current pause state.
    /// A target beyond the file continues silently through the post-roll.
    pub fn seek_ms(&mut self, ms: f64) {
        let Some(playback) = &self.playback else {
            return;
        };
        if !ms.is_finite() {
            return;
        }
        let player = playback.samples.as_ref().and_then(|_| {
            self.device
                .as_ref()
                .map(|device| Player::connect_new(device.mixer()))
        });
        self.cue(player, ms.max(0.), self.clock.get().tick.is_none());
    }

    fn cue(&mut self, player: Option<Player>, ms: f64, paused: bool) {
        if let Some(previous) = self.music.take() {
            previous.stop();
        }
        let playback = self.playback.as_mut().unwrap();
        playback.origin_ms = ms;
        playback.rate = f64::from(playback.speed);
        playback.remaining_ms = 0.;
        self.clock.set(PlaybackClock::default());
        if let (Some(music), Some(mut samples)) = (player, playback.samples.clone())
            && let Ok(offset) = Duration::try_from_secs_f64(ms / 1000.)
            && offset < samples.total_duration().unwrap_or_default()
            && samples.try_seek(offset).is_ok()
            && samples.len() > 0
        {
            music.set_volume(self.music_volume);
            if paused {
                music.pause();
            }
            // Rodio truncates the scaled sample rate to an integer. Use
            // that exact ratio to avoid drift on long, slow replays.
            let original_rate = samples.sample_rate().get();
            let source = samples.speed(playback.speed);
            let hz = f64::from(source.sample_rate().get());
            playback.rate = hz / f64::from(original_rate);
            playback.remaining_ms =
                source.len() as f64 * 1000. / hz / f64::from(source.channels().get());
            music.append(source);
            self.music = Some(music);
        }
        if !paused {
            self.clock.get_mut().restart(Instant::now());
        }
    }

    pub fn stop(&mut self) {
        self.set_gameplay_input(false);
        if let Some(music) = self.music.take() {
            music.stop();
        }
        self.clock.set(PlaybackClock::default());
        self.playback = None;
    }

    /// Volume and pitch after simulation has stopped. A retry installs a fresh player.
    pub fn fail_sweep(&self, progress: f32) {
        if let Some(player) = &self.music {
            let remaining = 1. - progress.clamp(0., 1.);
            player.set_speed(remaining.max(0.06));
            player.set_volume(self.music_volume * remaining);
        }
    }

    pub fn pause(&mut self) {
        self.set_gameplay_input(false);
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
        if self.clock.get().tick.is_none() && self.playback.is_some() {
            if let Some(music) = &self.music {
                music.play();
            }
            self.clock.get_mut().resume(Instant::now());
        }
    }

    /// Interpolates the position of buffers submitted to the audio device.
    /// The output-buffer duration is a latency estimate, not a DAC timestamp.
    /// The same clock continues through the post-roll when the source ends.
    pub fn position_ms(&self) -> f64 {
        let Some(playback) = &self.playback else {
            return 0.;
        };
        let mut clock = self.clock.get();
        let (source_ms, drained) = self.music.as_ref().map_or((0.0, true), |music| {
            (music.get_pos().as_secs_f64() * 1000.0, music.empty())
        });
        let position = clock.sample(
            Instant::now(),
            source_ms,
            drained,
            playback.remaining_ms,
            self.buffer_ms,
        );
        self.clock.set(clock);
        playback.map_ms(position)
    }

    /// Position of samples already submitted to the output device, before
    /// output-buffer compensation. Useful for comparing the map clock
    /// with the source in diagnostics.
    pub fn submitted_audio_position_ms(&self) -> Option<f64> {
        let playback = self.playback.as_ref()?;
        self.music
            .as_ref()
            .map(|music| playback.map_ms(music.get_pos().as_secs_f64() * 1000.0))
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
            self.hit_sounds = sounds::prepare(dir, &self.skin_sounds);
            self.hits_dir = Some(dir.to_owned());
        }
    }

    pub fn prepare_linked_hits(&mut self, paths: &[Option<PathBuf>; 4]) {
        self.hits_dir = None;
        self.hit_sounds = std::array::from_fn(|i| {
            paths[i]
                .as_deref()
                .and_then(|path| sounds::decode(path, 512 * 1024).ok())
                .unwrap_or_else(|| self.skin_sounds[i].clone())
        });
    }

    /// Load a skin's supported hitsound files. Beatmap overrides still take
    /// precedence, and missing or invalid skin files use stock samples.
    pub fn set_skin_sounds<'a>(&mut self, files: impl Iterator<Item = (&'a str, &'a [u8])>) {
        self.skin_sounds = sounds::load_skin(files);
        self.hit_sounds = self.skin_sounds.clone();
        self.hits_dir = None;
    }

    /// Enable foreground-only gameplay capture while the player is actively
    /// playing. Pausing, restarting or stopping audio disables this capture.
    pub fn set_gameplay_input(&mut self, enabled: bool) {
        if self.input_enabled != enabled {
            self.input_enabled = enabled;
            let ms = self.position_ms();
            self.input_mapping.reset(Instant::now(), ms);
            #[cfg(windows)]
            if let Some(capture) = &mut self.capture {
                capture.set_enabled(enabled);
            }
        }
    }

    /// Drain independently received gameplay events with map-clock timestamps.
    /// None selects the existing egui input path (including self-test).
    pub fn drain_gameplay_input(&mut self) -> Option<Vec<GameplayInput>> {
        #[cfg(windows)]
        {
            if self.input_enabled {
                let events = self.capture.as_mut()?.drain()?;
                self.counters.native = true;
                self.counters.events += events.len();
                if let Some(first) = events.first() {
                    self.counters.oldest_input.get_or_insert(first.at);
                    let age = first.at.elapsed().as_secs_f64() * 1000.;
                    self.counters.queue_max =
                        Some(self.counters.queue_max.unwrap_or_default().max(age));
                }
                let ms = self.position_ms();
                return Some(
                    self.input_mapping
                        .map(events, Instant::now(), ms, self.input_scale),
                );
            }
        }
        None
    }

    /// A loss of foreground focus or a full input queue invalidates the
    /// capture. The desktop should pause and clear held game keys.
    pub fn gameplay_input_focus_lost(&mut self) -> bool {
        #[cfg(windows)]
        if let Some(capture) = &mut self.capture {
            return capture.take_focus_lost();
        }
        false
    }

    /// Zero is muted; one is full scale. Applied immediately to playing music.
    pub fn set_volumes(&mut self, music: f32, effects: f32) {
        self.mix.music = gain(music);
        self.mix.effects = gain(effects);
        self.refresh_mix();
    }

    pub fn set_master(&mut self, active: f32, inactive: f32, preview: f32) {
        self.mix.active = gain(active);
        self.mix.inactive = gain(inactive);
        if !self.mix.focused {
            self.mix.fade = None;
            self.mix.focus_gain = self.mix.inactive;
        }
        self.mix.preview = gain(preview);
        self.refresh_mix();
    }

    fn refresh_mix(&mut self) {
        let volume = self.mix.active * self.mix.focus_gain;
        self.music_volume = self.mix.music * volume;
        self.effects_volume = self.mix.effects * volume;
        if let Some(player) = &self.music {
            player.set_volume(self.music_volume);
        }
        if let Some(player) = self.preview.upgrade() {
            player.set_volume(self.music_volume * self.mix.preview);
        }
    }

    pub fn configure_window(&mut self, settings: &ritsu_contracts::Settings) {
        let w = &mut self.window;
        w.minimise = settings.fullscreen && settings.minimise_unfocused;
        w.confine = settings.confine_mouse;
        w.ui_scale = Some(settings.ui_scale);
        w.pending = !settings.fullscreen
            && settings.window_size.is_some()
            && (w.resolution != settings.window_size || w.fullscreen);
        w.resolution = settings.window_size;
        w.fullscreen = settings.fullscreen;
    }
    // Ritsu C# OsuGame.updateActiveState applies OutQuint over 4 s on loss, 400 ms on return.
    fn fade_focus(&mut self, now: Instant) {
        if let Some((start, from)) = self.mix.fade {
            let (target, seconds) = if self.mix.focused {
                (1., 0.4)
            } else {
                (self.mix.inactive, 4.)
            };
            let t = (now.duration_since(start).as_secs_f32() / seconds).min(1.);
            self.mix.focus_gain = target + (from - target) * (1. - t).powi(5);
            if t >= 1. || from == target {
                self.mix.fade = None;
            }
            self.refresh_mix();
        }
    }

    fn update_window(&mut self, ctx: &egui::Context) {
        use egui::{CursorGrab, ViewportCommand};
        let focused = ctx.input(|i| i.focused);
        if self.mix.focused != focused {
            self.mix.focused = focused;
            self.mix.fade = Some((Instant::now(), self.mix.focus_gain));
            if !focused && self.window.minimise {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
            }
        }
        if self.mix.fade.is_some() {
            self.fade_focus(Instant::now());
        }
        let w = &mut self.window;
        use ritsu_contracts::MouseConfinement::*;
        let grab = focused
            && match w.confine {
                Never => false,
                DuringGameplay => self.input_enabled,
                Always => true,
            };
        if grab != w.grabbed {
            w.grabbed = grab;
            ctx.send_viewport_cmd(ViewportCommand::CursorGrab(if grab {
                CursorGrab::Confined
            } else {
                CursorGrab::None
            }));
        }
        if let Some(scale) = w.ui_scale.take() {
            ctx.set_zoom_factor(scale);
        }
        if w.pending && !ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
            w.pending = false;
            if let Some([width, height]) = w.resolution {
                let pixels = ctx.pixels_per_point();
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(
                    egui::vec2(width as f32, height as f32) / pixels,
                ));
            }
        }
    }

    pub fn set_precise_limiter(&mut self, enabled: bool) {
        self.precise_limiter = enabled;
    }
    pub fn set_fps_limit(&mut self, limit: Option<u32>) {
        self.fps_limit = limit.filter(|fps| *fps > 0).map(|fps| fps.clamp(1, 1000));
    }

    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        self.fullscreen_change = Some(fullscreen);
    }

    /// Windows virtual-key codes for the two gameplay actions. Apply between
    /// sessions so the simulation can reset its held-button state.
    pub fn set_gameplay_keys(&mut self, keys: [u16; 2]) {
        if self.gameplay_keys == keys
            || keys[0] == keys[1]
            || keys.iter().any(|key| !keyboard::valid(*key))
        {
            return;
        }
        self.gameplay_keys = keys;
        #[cfg(windows)]
        if let Some(capture) = &mut self.capture {
            capture.set_keys(keys);
        }
    }

    pub fn clear_samples(&mut self) {
        self.samples = Arc::default();
        self.sample_count = 0;
    }

    pub fn prepare_sample(&mut self, path: &Path) -> Result<(), String> {
        if self.samples.contains_key(path) {
            return Ok(());
        }
        let decoded = sounds::decode(path, 512 * 1024)?;
        self.cache_sample(path, decoded)
    }

    /// One local workshop preview. Does not replace the live game's sample bank.
    pub fn audition(&mut self, sample: Audition) -> Result<(), String> {
        let player = self.open_player()?;
        player.set_volume(self.effects_volume);
        player.append(sample.0);
        player.detach();
        Ok(())
    }

    pub fn prepare_sample_bytes(&mut self, name: &Path, bytes: &[u8]) -> Result<(), String> {
        if self.samples.contains_key(name) {
            return Ok(());
        }
        let decoded = sounds::decode_bytes(bytes, name, 512 * 1024)?;
        self.cache_sample(name, decoded)
    }

    fn cache_sample(&mut self, path: &Path, decoded: SamplesBuffer) -> Result<(), String> {
        // Bounded 64 MiB total, with immutable predecoded samples shared
        // by playback. Never open a file from the judgement path.
        if self.sample_count + decoded.len() > 16 * 1024 * 1024 {
            return Err("The hitsound sample cache is full.".into());
        }
        self.sample_count += decoded.len();
        Arc::make_mut(&mut self.samples).insert(path.to_owned(), decoded);
        Ok(())
    }

    pub fn hit_file(&mut self, path: &Path, volume: f32) -> bool {
        if let (Some(device), Some(sample)) = (&self.device, self.samples.get(path)) {
            device
                .mixer()
                .add(sample.clone().amplify(self.effects_volume * gain(volume)));
            true
        } else {
            false
        }
    }

    pub fn hit_skin(&mut self, index: usize, volume: f32) {
        if let (Some(device), Some(sample)) = (&self.device, self.skin_sounds.get(index)) {
            device
                .mixer()
                .add(sample.clone().amplify(self.effects_volume * gain(volume)));
        }
    }
    pub fn hit_layer(&mut self, index: usize, volume: f32) {
        if let (Some(device), Some(sample)) = (&self.device, self.hit_sounds.get(index)) {
            device
                .mixer()
                .add(sample.clone().amplify(self.effects_volume * gain(volume)));
        }
    }

    pub fn hit(&mut self) {
        self.hit_sample(0);
    }

    /// Every successful hit plays normal, with the osu! hit flags adding
    /// whistle (2), finish (4) and clap (8) concurrently.
    pub fn hit_sample(&mut self, bits: u8) {
        self.hit_sample_volume(bits, 1.0);
    }

    pub fn hit_sample_volume(&mut self, bits: u8, volume: f32) {
        let volume = self.effects_volume * gain(volume);
        if let Some(device) = &self.device {
            let mixer = device.mixer();
            mixer.add(self.hit_sounds[0].clone().amplify(volume));
            for (index, sample) in self.hit_sounds.iter().enumerate().skip(1) {
                if bits & (1 << index) != 0 {
                    mixer.add(sample.clone().amplify(volume));
                }
            }
        }
    }
}
fn gain(volume: f32) -> f32 {
    if volume.is_finite() {
        volume.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Settings that are applied at window creation. VSync changes require
/// restarting the native renderer; fullscreen and FPS cap can change live.
#[derive(Clone, Copy, Debug)]
pub struct RunOptions {
    pub renderer: ritsu_contracts::RendererPreference,
    pub vsync: bool,
    pub fullscreen: bool,
    pub fps_limit: Option<u32>,
    /// Use the gameplay sleep margin for a silent render-only run.
    pub precise_without_audio: bool,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            renderer: Default::default(),
            vsync: true,
            fullscreen: false,
            fps_limit: None,
            precise_without_audio: false,
        }
    }
}

#[derive(Default)]
struct FramePacer {
    previous: Option<Instant>,
    limit: Option<u32>,
    // Residual lateness against the scheduled timeline, not a queue of frames.
    late: Duration,
}

impl FramePacer {
    fn spin_window(fps: u32, precise: bool) -> Duration {
        Duration::from_micros(if precise && fps == 1000 { 600 } else { 300 })
    }

    fn deadline(&self, fps: u32, period: Duration) -> Option<Instant> {
        // Never start early against the original timeline. Reclaim at most
        // 1/8 of one period per frame, even after a scheduler hiccup.
        let previous = self.previous.filter(|_| self.limit == Some(fps))?;
        Some(previous + (period - self.late.min(period / 8)))
    }

    fn observe(&mut self, now: Instant, fps: u32, period: Duration) {
        self.late = match self.previous.filter(|_| self.limit == Some(fps)) {
            Some(previous) => {
                let elapsed = now.saturating_duration_since(previous);
                if elapsed >= period + period {
                    // A missed frame, pause or window drag is not recoverable.
                    Duration::ZERO
                } else {
                    (self.late + elapsed).saturating_sub(period).min(period / 2)
                }
            }
            None => Duration::ZERO,
        };
        self.previous = Some(now);
        self.limit = Some(fps);
    }

    fn wait(&mut self, limit: Option<u32>, precise: bool) {
        let Some(fps) = limit.filter(|fps| *fps > 0) else {
            *self = Self::default();
            return;
        };
        let period = Duration::from_secs_f64(1.0 / fps as f64);
        if let Some(deadline) = self.deadline(fps, period) {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let guard = Self::spin_window(fps, precise);
            if remaining > guard {
                std::thread::sleep(remaining - guard);
            }
            while Instant::now() < deadline {
                std::hint::spin_loop();
            }
        }
        self.observe(Instant::now(), fps, period);
    }
}
struct Application<F> {
    callback: F,
    audio: Arc<Mutex<Audio>>,
    pacer: FramePacer,
    precise_without_audio: bool,
    smoke_frames: Option<u32>,
    last_frame: Option<Instant>,
    frame_intervals: Vec<f64>,
}

impl<F> Drop for Application<F> {
    fn drop(&mut self) {
        // Release timestamp buffers before the platform tears down the GPU driver.
        let _ = render_metrics(false);
    }
}

impl<F> eframe::App for Application<F>
where
    F: FnMut(&egui::Context, &Arc<Mutex<Audio>>),
{
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0., 0., 0., 1.]
    }

    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        let (limit, precise) = {
            let mut audio = self.audio.lock().unwrap();
            audio.update_window(context);
            audio.input_scale = context.pixels_per_point();
            (
                audio.fps_limit,
                self.precise_without_audio
                    || (audio.precise_limiter && audio.clock.get().tick.is_some()),
            )
        };
        // Input capture and simulation continue while the render thread waits.
        let start = Instant::now();
        self.pacer.wait(limit, precise);
        let elapsed = start.elapsed();
        self.audio.lock().unwrap().counters.wait_ms = elapsed.as_secs_f64() * 1000.;
        (self.callback)(context, &self.audio);
        let (playing, fullscreen) = {
            let mut audio = self.audio.lock().unwrap();
            (
                audio.clock.get().tick.is_some(),
                audio.fullscreen_change.take(),
            )
        };
        if let Some(fullscreen) = fullscreen {
            context.send_viewport_cmd(egui::ViewportCommand::Fullscreen(fullscreen));
        }
        // Keep the game clock rendering even when the mouse is stationary.
        if self.smoke_frames.is_some() || playing {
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
    run_with_options(RunOptions::default(), app)
}

pub fn run_with_options(
    options: RunOptions,
    mut app: impl FnMut(&egui::Context, &mut Audio) + 'static,
) -> Result<(), String> {
    run_shared(options, move |context, audio| {
        app(context, &mut audio.lock().unwrap())
    })
}

/// Shared audio and input state for simulations that advance off the render
/// thread. The callback owns its lock lifetimes; framework waits hold no lock.
pub fn run_shared(
    settings: RunOptions,
    app: impl FnMut(&egui::Context, &Arc<Mutex<Audio>>) + 'static,
) -> Result<(), String> {
    let smoke_frames = std::env::var("RITSU_SMOKE").ok().map(|value| {
        value
            .parse::<u32>()
            .ok()
            .filter(|count| *count > 1)
            .unwrap_or(8)
    });
    let mut options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        vsync: settings.vsync,
        viewport: egui::ViewportBuilder::default()
            .with_title("Ritsu")
            .with_inner_size(
                if std::env::args_os()
                    .nth(1)
                    .is_some_and(|s| s == "--capture-replay" || s == "--self-test-workshop")
                {
                    [1280., 720.]
                } else {
                    [1280., 800.]
                },
            )
            // On Windows an explicit size can override borderless fullscreen at creation.
            // Apply the native transition once the window exists.
            .with_min_inner_size([800.0, 600.0]),
        ..Default::default()
    };
    render::configure(&mut options.wgpu_options, settings.renderer);
    // Keep VSync while limiting how many completed frames can queue for presentation.
    options.wgpu_options.desired_maximum_frame_latency = Some(1);
    options.wgpu_options.present_mode = if settings.vsync {
        eframe::wgpu::PresentMode::AutoVsync
    } else {
        eframe::wgpu::PresentMode::AutoNoVsync
    };
    #[cfg(windows)]
    keyboard::install(&mut options);
    eframe::run_native(
        "Ritsu",
        options,
        Box::new(move |creation| {
            if let Some(state) = &creation.wgpu_render_state {
                render::install(state);
                let info = state.adapter.get_info();
                eprintln!("Renderer {} {:?}", info.name, info.backend);
            }
            let mut audio = Audio::default();
            audio.set_fps_limit(settings.fps_limit);
            if settings.fullscreen {
                audio.set_fullscreen(true);
            }
            #[cfg(windows)]
            {
                use raw_window_handle::{HasWindowHandle, RawWindowHandle};
                // The automated desktop demo drives its existing synthetic
                // egui events. It must not be affected by native devices.
                if !std::env::args_os().any(|arg| {
                    arg == "--self-test"
                        || arg == "--benchmark-worker"
                        || arg == "--pacing-worker"
                        || arg == "--capture-replay"
                }) && let Ok(handle) = creation.window_handle()
                    && let RawWindowHandle::Win32(handle) = handle.as_raw()
                {
                    audio.capture = input::Capture::start(handle.hwnd.get());
                }
            }
            Ok(Box::new(Application {
                callback: app,
                audio: Arc::new(Mutex::new(audio)),
                pacer: FramePacer::default(),
                precise_without_audio: settings.precise_without_audio,
                smoke_frames,
                last_frame: None,
                frame_intervals: Vec::new(),
            }))
        }),
    )
    .map_err(|error| error.to_string())
}

pub use eframe::egui_wgpu::profiling_gpu::collect as render_metrics;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_replay_preserves_pause_rate_and_position_across_seeks() {
        let mut audio = Audio::default();
        audio.start_silent(true);
        audio.seek_ms(5000.);
        audio.set_speed(0.01);
        assert_eq!(audio.speed(), 0.05);
        assert_eq!(audio.position_ms(), 5000.);
        audio.set_speed(3.);
        audio.set_speed(f32::NAN);
        assert_eq!(audio.speed(), 2.);
        audio.resume();
        audio.clock.get_mut().tick = Some(Instant::now() - Duration::from_secs(1));
        audio.pause();
        let paused = audio.position_ms();
        assert!(paused >= 7000.);
        audio.set_speed(0.5);
        assert_eq!(audio.position_ms(), paused);
        audio.seek_ms(-1.);
        assert_eq!(audio.position_ms(), 0.);
        audio.resume();
        audio.seek_ms(100.);
        assert!(audio.clock.get().tick.is_some());
        audio.stop();
        audio.resume();
        assert_eq!(audio.position_ms(), 0.);
        assert_eq!(audio.speed(), 1.);
    }

    #[test]
    fn replay_cue_uses_pcm_offset_and_scaled_elapsed_time_after_post_roll() {
        let mut audio = Audio::default();
        let track = SamplesBuffer::new(
            1.try_into().unwrap(),
            1000.try_into().unwrap(),
            (0..1000)
                .map(|i| if i < 500 { -1. } else { 1. })
                .collect::<Vec<_>>(),
        );
        let (first, _) = Player::new();
        audio.start_player(first, track, true);
        audio.seek_ms(2000.);
        assert_eq!(audio.position_ms(), 2000.);
        audio.set_speed(0.5);
        let (player, mut output) = Player::new();
        audio.cue(Some(player), 500., true);
        assert_eq!(audio.position_ms(), 500.);
        assert_eq!(audio.submitted_audio_position_ms(), Some(500.));
        assert!(output.by_ref().take(20).all(|s| s == 0.));
        audio.resume();
        assert!(output.by_ref().take(100).filter(|s| *s > 0.).count() >= 95);
        assert!((590.0..=600.0).contains(&audio.submitted_audio_position_ms().unwrap()));
        assert!((590.0..=600.0).contains(&audio.position_ms()));
        output.by_ref().take(600).for_each(drop);
        assert!(audio.position_ms() >= 1000.);
        let (player, mut output) = Player::new();
        audio.cue(Some(player), 200., false);
        assert_eq!(audio.submitted_audio_position_ms(), Some(200.));
        assert!(output.by_ref().take(100).any(|s| s < 0.));
    }

    #[test]
    fn master_and_inactive_fade_keep_the_music_to_effects_ratio() {
        let mut audio = Audio::default();
        audio.set_master(0.5, 0.25, 0.75);
        audio.set_volumes(1., 0.5);
        let start = Instant::now();
        audio.mix.focused = false;
        audio.mix.fade = Some((start, 1.));
        audio.fade_focus(start + Duration::from_secs(2));
        assert!(audio.music_volume > 0.125 && audio.music_volume < 0.5);
        assert_eq!(audio.effects_volume, audio.music_volume / 2.);
        audio.fade_focus(start + Duration::from_secs(4));
        assert_eq!(audio.music_volume, 0.125);
        audio.mix.focused = true;
        audio.mix.fade = Some((start, audio.mix.focus_gain));
        audio.fade_focus(start + Duration::from_millis(400));
        assert_eq!(audio.music_volume, 0.5);
        assert_eq!(audio.effects_volume, 0.25);
        assert!(audio.mix.fade.is_none());
    }

    #[test]
    fn prepared_audio_retries_share_samples_and_start_frozen() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<PreparedAudio>();
        let prepared = std::thread::spawn(|| {
            let mut loader = Audio {
                prepared_music: Some(sounds::stock(0)),
                ..Audio::default()
            };
            loader
                .cache_sample(Path::new("hit.wav"), sounds::stock(1))
                .unwrap();
            loader.into_prepared().unwrap()
        })
        .join()
        .unwrap();
        let mut audio = Audio::default();
        audio.set_volumes(0.25, 0.5);
        for _ in 0..20 {
            let (player, mut output) = Player::new();
            audio.install_prepared(player, &prepared, true);
            assert!(Arc::ptr_eq(&prepared.samples, &audio.samples));
            assert_eq!(
                audio.take_metrics().samples_bytes,
                prepared.sample_count * 4
            );
            assert!(audio.music.as_ref().unwrap().is_paused());
            assert_eq!(audio.music.as_ref().unwrap().volume(), 0.25);
            assert!(output.by_ref().take(512).all(|s| s == 0.0));
            assert_eq!(audio.position_ms(), 0.0);
            assert_eq!(audio.submitted_audio_position_ms(), Some(0.0));
            audio.resume();
            assert!(output.by_ref().take(1024).any(|s| s != 0.0));
        }
        audio.clear_samples();
        assert_eq!(prepared.samples.len(), 1);
    }

    #[cfg(windows)]
    #[test]
    fn audio_can_be_shared_with_simulation_thread() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Arc<Mutex<Audio>>>();
        let audio = Arc::new(Mutex::new(Audio::default()));
        let worker_audio = audio.clone();
        std::thread::spawn(move || {
            let mut audio = worker_audio.lock().unwrap();
            audio.set_volumes(0.25, 0.5);
            audio.set_gameplay_keys([65, 66]);
        })
        .join()
        .unwrap();
        let audio = audio.lock().unwrap();
        assert_eq!(audio.music_volume, 0.25);
        assert_eq!(audio.effects_volume, 0.5);
        assert_eq!(audio.gameplay_keys, [65, 66]);
    }

    #[test]
    fn invalid_options_do_not_break_runtime_state() {
        let mut audio = Audio::default();
        audio.set_fps_limit(Some(0));
        assert_eq!(audio.fps_limit, None);
        audio.set_fps_limit(Some(2000));
        assert_eq!(audio.fps_limit, Some(1000));
        audio.set_volumes(f32::NAN, 1.5);
        assert_eq!(audio.music_volume, 0.0);
        assert_eq!(audio.effects_volume, 1.0);
        audio.set_gameplay_keys([90, 90]);
        assert_eq!(audio.gameplay_keys, [90, 88]);
    }

    #[test]
    fn small_wake_errors_do_not_accumulate() {
        let mut pacer = FramePacer::default();
        let p = Duration::from_millis(1);
        let start = Instant::now();
        pacer.observe(start, 1000, p);
        for n in 1..=10_000 {
            let target = pacer.deadline(1000, p).unwrap();
            assert_eq!(target, start + p * n);
            pacer.observe(target + Duration::from_micros(75), 1000, p);
        }
        assert_eq!(pacer.late, Duration::from_micros(75));
    }

    #[test]
    fn pacing_bounds_recovery_and_resets_after_stalls_and_limit_changes() {
        let mut pacer = FramePacer::default();
        let p = Duration::from_millis(1);
        let start = Instant::now();
        pacer.observe(start, 1000, p);
        let late = start + Duration::from_micros(1700);
        pacer.observe(late, 1000, p);
        assert_eq!(pacer.late, p / 2);
        assert_eq!(
            pacer.deadline(1000, p),
            Some(late + Duration::from_micros(875))
        );
        assert!(
            pacer
                .deadline(240, Duration::from_secs_f64(1. / 240.))
                .is_none()
        );
        let stalled = late + Duration::from_millis(10);
        pacer.observe(stalled, 1000, p);
        assert_eq!(pacer.deadline(1000, p), Some(stalled + p));
        pacer.wait(None, false);
        assert!(pacer.deadline(1000, p).is_none());
    }

    #[test]
    fn frame_pacer_enforces_limit_and_can_remove_it() {
        let mut pacer = FramePacer::default();
        pacer.wait(Some(100), false);
        let first = pacer.previous.unwrap();
        pacer.wait(Some(100), false);
        assert!(pacer.previous.unwrap().duration_since(first) >= Duration::from_millis(10));
        pacer.wait(None, true);
        assert_eq!(FramePacer::spin_window(1000, true).as_micros(), 600);
        assert_eq!(FramePacer::spin_window(1000, false).as_micros(), 300);
        assert_eq!(FramePacer::spin_window(900, true).as_micros(), 300);
    }
}
