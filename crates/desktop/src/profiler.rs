//! Opt-in local frame recording. Only the writer touches the filesystem.
use super::*;
use ritsu_framework::FrameMetrics;
use std::{
    io,
    path::Path,
    sync::{
        mpsc::{sync_channel, SyncSender, TrySendError},
        Arc,
    },
    thread::JoinHandle,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
mod report;
pub(super) mod system;

#[derive(Default)]
pub struct Profiler {
    tx: Option<SyncSender<Row>>,
    worker: Option<JoinHandle<io::Result<String>>>,
    start: Option<Instant>,
    previous: Option<Row>,
    dropped: u64,
    startup_vsync: bool,
    pub loading: bool,
    last_directory: Option<PathBuf>,
    texture_sample: Option<(Instant, usize, usize)>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
struct Scene {
    backend: &'static str,
    screen: String,
    selection: (usize, u64),
    map: String,
    skin: String,
    fps: u32,
    precise_limiter: bool,
    vsync: bool,
    fullscreen: bool,
    width: u32,
    height: u32,
    dim_percent: u32,
    overlay: Performance,
    linking: bool,
}
#[derive(Clone)]
struct Row {
    scene: Arc<Scene>,
    at: u64,
    dt: u64,
    map_ms: f64,
    update: f64,
    metrics: FrameMetrics,
    textures: usize,
    texture_bytes: usize,
    loads: u64,
    dropped: u64,
}

fn folder(dir: &Path) -> PathBuf {
    dir.join("profiles").join("frame")
}
// The Windows shell interprets forward slashes as switches. Use a native
// absolute path (not a verbatim \\?\ path) and a single, unquoted argument.
#[cfg(any(windows, test))]
fn capture_directory(base: &Path, current: Option<&Path>) -> io::Result<PathBuf> {
    std::fs::create_dir_all(base)?;
    if let Some(path) = current.filter(|p| p.is_dir()) {
        return std::path::absolute(path);
    }
    let mut newest = None;
    for entry in std::fs::read_dir(base)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some((kind, stamp)) = name.to_str().and_then(|s| s.split_once('-')) else {
            continue;
        };
        if !matches!(kind, "Timed" | "Continuous" | "Spikes") {
            continue;
        }
        let Ok(stamp) = stamp.parse::<u128>() else {
            continue;
        };
        if entry.file_type()?.is_dir()
            && entry.path().join("report.html").is_file()
            && newest.as_ref().is_none_or(|(t, _)| stamp > *t)
        {
            newest = Some((stamp, entry.path()));
        }
    }
    std::path::absolute(newest.map_or_else(|| base.to_owned(), |(_, p)| p))
}
fn expired(mode: CaptureMode, elapsed: Duration) -> bool {
    elapsed.as_secs() >= if mode == CaptureMode::Timed { 30 } else { 7200 }
}
impl Profiler {
    pub fn new(startup_vsync: bool) -> Self {
        Self {
            startup_vsync,
            loading: false,
            last_directory: None,
            tx: None,
            worker: None,
            start: None,
            previous: None,
            dropped: 0,
            texture_sample: None,
        }
    }
    fn stop(&mut self, status: &mut ProfileStatus) {
        self.texture_sample = None;
        self.previous = None;
        self.tx = None;
        self.start = None;
        status.active = None;
        status.exporting = self.worker.is_some();
    }
    pub fn command(&mut self, action: ProfileAction, dir: &Path, status: &mut ProfileStatus) {
        let base = folder(dir);
        match action {
            ProfileAction::Stop => self.stop(status),
            ProfileAction::Open => {
                #[cfg(windows)]
                if let Err(e) = capture_directory(&base, self.last_directory.as_deref())
                    .and_then(|path| std::process::Command::new("explorer.exe").arg(path).spawn())
                {
                    status.message = e.to_string();
                }
            }
            ProfileAction::Start(mode, gpu) if self.worker.is_none() => {
                let start = Instant::now();
                let timestamp = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis();
                let destination = base.join(format!("{mode:?}-{timestamp}"));
                let (tx, rx) = sync_channel(8192);
                match std::thread::Builder::new()
                    .name("frame-report".into())
                    .spawn(move || report::run(&base, mode, timestamp, gpu, rx))
                {
                    Ok(worker) => {
                        self.last_directory = Some(destination);
                        self.worker = Some(worker);
                        self.tx = Some(tx);
                        self.start = Some(start);
                        self.dropped = 0;

                        *status = ProfileStatus {
                            active: Some(mode),
                            ..Default::default()
                        };
                    }
                    Err(e) => status.message = e.to_string(),
                }
            }
            _ => {}
        }
    }
    pub fn poll(&mut self, status: &mut ProfileStatus) {
        if self.worker.as_ref().is_some_and(|job| job.is_finished()) {
            let result = self.worker.take().unwrap().join();
            self.stop(status);
            status.message = match result {
                Ok(Ok(msg)) => format!("{msg} · {} frames dropped", self.dropped),
                Ok(Err(e)) => format!("Capture failed: {e}"),
                Err(_) => "Capture writer stopped unexpectedly".into(),
            };
        }
    }
    fn push(&mut self, mut row: Row, begin: Instant, wait: f64, status: &mut ProfileStatus) {
        let (Some(start), Some(mode)) = (self.start, status.active) else {
            return;
        };
        let elapsed = begin.saturating_duration_since(start);
        row.at = elapsed.as_micros() as u64;
        status.seconds = elapsed.as_secs();
        let m = row.metrics;
        if let Some(mut last) = self.previous.replace(row) {
            last.metrics.layers = m.layers;
            last.metrics.draws = m.draws;
            last.metrics.triangles = m.triangles;
            last.metrics.gpu_ms = m.gpu_ms;
            last.dt = elapsed.as_micros() as u64 - last.at;
            // Pacing before this callback belongs to the interval that just ended.
            last.metrics.wait_ms = wait;
            last.dropped = self.dropped;
            if last.dt > 0 {
                match self.tx.as_ref().unwrap().try_send(last) {
                    Err(TrySendError::Full(_)) => self.dropped += 1,
                    Err(TrySendError::Disconnected(_)) => self.stop(status),
                    Ok(()) => {}
                }
            }
        }
        if expired(mode, elapsed) {
            self.stop(status);
        }
    }
}
impl Drop for Profiler {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl App {
    pub fn profile_command(&mut self, cmd: ProfileAction) {
        if matches!(
            cmd,
            ProfileAction::Compare { .. }
                | ProfileAction::OpenComparison
                | ProfileAction::CancelComparison
        ) {
            self.comparison_command(cmd);
            return;
        }
        if self.comparison.running() {
            return;
        }
        self.profiler
            .command(cmd, &self.lib.dir, self.ui.profiler_status());
    }
    pub fn profile_poll(&mut self, ctx: &Context) {
        self.comparison_poll(ctx);
        self.profiler.poll(self.ui.profiler_status());
        if ctx.input(|i| {
            i.modifiers.ctrl
                && i.modifiers.shift
                && !i.modifiers.alt
                && i.events.iter().any(|e| {
                    matches!(
                        e,
                        Event::Key {
                            key: Key::F11,
                            pressed: true,
                            repeat: false,
                            ..
                        }
                    )
                })
        }) {
            self.profile_command(if self.profiler.start.is_some() {
                ProfileAction::Stop
            } else {
                ProfileAction::Start(CaptureMode::Timed, self.ui.profile_gpu())
            });
        }
    }
    pub fn profile_frame(
        &mut self,
        ctx: &Context,
        begin: Instant,
        map_ms: f64,
        metrics: FrameMetrics,
    ) {
        let mut metrics = metrics;
        (metrics.draws, metrics.triangles, metrics.gpu_ms) =
            ritsu_framework::render_metrics(self.profiler.start.is_some());
        metrics.layers = ritsu_framework::render::layer_metrics();
        let loading = std::mem::take(&mut self.profiler.loading);
        if self.profiler.start.is_none() {
            return;
        }
        let (skin, settings, library) = self.ui.profile_context();
        let screen = if loading {
            "Loading"
        } else if settings {
            "Settings"
        } else if library {
            "Library"
        } else {
            match self.screen {
                Screen::Select => "Song select",
                Screen::Playing if self.playback.is_some() => "Replay",
                Screen::Playing => "Gameplay",
                Screen::Paused => "Pause",
                Screen::Results => "Results",
            }
        };
        let skin = if skin.is_empty() { "Argon" } else { skin };
        let map = self.lib.maps.get(self.selected);
        let size = ctx.screen_rect().size() * ctx.pixels_per_point();
        let overlay = self.monitor.mode(self.settings.performance);
        let fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        let dim_percent = (self.settings.dim * 100.).round() as u32;
        let selection = (self.selected, self.link.revision);
        let fps = if self.profiler.startup_vsync {
            0
        } else {
            self.settings.fps
        };
        let precise_limiter = fps == 1000 && self.settings.precise_limiter;
        let scene = self
            .profiler
            .previous
            .as_ref()
            .map(|r| &r.scene)
            .filter(|s| {
                s.screen == screen
                    && s.selection == selection
                    && s.skin == skin
                    && s.overlay == overlay
                    && s.fps == fps
                    && s.precise_limiter == precise_limiter
                    && s.fullscreen == fullscreen
                    && s.width == size.x.round() as u32
                    && s.height == size.y.round() as u32
                    && s.dim_percent == dim_percent
                    && s.linking == self.link.busy()
            })
            .cloned()
            .unwrap_or_else(|| {
                Arc::new(Scene {
                    backend: ritsu_framework::render::active_backend(),
                    selection,
                    screen: screen.into(),
                    map: map
                        .map(|m| format!("{} - {} [{}]", m.artist, m.title, m.version))
                        .unwrap_or_default(),
                    skin: skin.into(),
                    fps,
                    precise_limiter,
                    vsync: self.profiler.startup_vsync,
                    fullscreen,
                    width: size.x.round() as u32,
                    height: size.y.round() as u32,
                    dim_percent,
                    overlay,
                    linking: self.link.busy(),
                })
            });
        if self
            .profiler
            .texture_sample
            .is_some_and(|(at, _, _)| begin.duration_since(at) >= Duration::from_secs(1))
        {
            self.profiler.texture_sample = None;
        }
        let (_, textures, texture_bytes) = *self.profiler.texture_sample.get_or_insert_with(|| {
            let manager = ctx.tex_manager();
            let textures = manager.read();
            (
                begin,
                textures.num_allocated(),
                textures.allocated().map(|(_, m)| m.bytes_used()).sum(),
            )
        });
        let row = Row {
            scene,
            at: 0,
            dt: 0,
            map_ms,
            update: begin.elapsed().as_secs_f64() * 1000.,
            metrics,
            textures,
            texture_bytes,
            loads: ritsu_client::texture_loads(),
            dropped: 0,
        };
        let status = self.ui.profiler_status();
        self.profiler.push(row, begin, metrics.wait_ms, status);
        if let Some(mode) = status.active {
            ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("capture"),
            ))
            .text(
                ctx.screen_rect().right_top() + egui::vec2(-10., 88.),
                egui::Align2::RIGHT_TOP,
                format!("REC  {mode:?}  {} s", status.seconds),
                egui::FontId::monospace(13.),
                egui::Color32::from_rgb(255, 104, 174),
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, io::Read};
    #[test]
    fn folder_opens_current_or_latest_complete_capture() {
        let d = tempfile::tempdir().unwrap();
        let base = folder(&d.path().join("Ritsu été"));
        let target = || capture_directory(&base, None).unwrap();
        assert_eq!(target(), base);
        #[cfg(windows)]
        assert!(!target().to_string_lossy().contains('/'));
        for name in ["Timed-15", "Continuous-101", "Spikes-50", "other-800"] {
            let path = base.join(name);
            fs::create_dir(&path).unwrap();
            fs::write(path.join("report.html"), "test").unwrap();
        }
        let current = base.join("Continuous-201");
        fs::create_dir(&current).unwrap();
        assert_eq!(target(), base.join("Continuous-101"));
        assert_eq!(capture_directory(&base, Some(&current)).unwrap(), current);
    }
    #[test]
    fn shortcut_records_live_metrics_even_with_overlay_disabled() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let ctx = Context::default();
        let toggle = |app: &mut App| {
            let mut input = egui::RawInput::default();
            input.modifiers.ctrl = true;
            input.modifiers.shift = true;
            input.events.push(Event::Key {
                key: Key::F11,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: input.modifiers,
            });
            input.events.push(Event::Key {
                key: Key::F11,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: input.modifiers,
            });
            let _ = ctx.run(input, |ctx| app.profile_poll(ctx));
        };
        toggle(&mut app);
        let start = app.profiler.start.unwrap();
        app.screen = Screen::Playing;
        let _ = ctx.run(Default::default(), |ctx| {
            for n in 0..=1000 {
                app.profile_frame(
                    ctx,
                    start + Duration::from_millis(n),
                    n as f64,
                    FrameMetrics {
                        events: 1,
                        worker_ms: 0.03,
                        ..Default::default()
                    },
                );
            }
        });
        toggle(&mut app);
        assert!(app.ui.profiler_status().exporting);
        drop(app);
        let path = fs::read_dir(folder(dir.path()))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let summary: serde_json::Value =
            serde_json::from_slice(&fs::read(path.join("summary.json")).unwrap()).unwrap();
        assert_eq!(summary["groups"][0]["avg_fps"], 1000.);
        assert_eq!(summary["groups"][0]["events"], 1000);
        assert_eq!(summary["groups"][0]["context"]["screen"], "Gameplay");
    }
    fn sample() -> Row {
        Row {
            scene: Arc::new(Scene {
                backend: ritsu_framework::render::active_backend(),
                screen: "Gameplay".into(),
                map: "</script> & é".into(),
                skin: "Argon".into(),
                selection: (0, 0),
                fps: 1000,
                precise_limiter: false,
                vsync: false,
                fullscreen: true,
                width: 1920,
                height: 1080,
                dim_percent: 80,
                overlay: Performance::Fps,
                linking: false,
            }),
            at: 0,
            dt: 0,
            map_ms: 1234.,
            update: 0.1,
            metrics: FrameMetrics::default(),
            textures: 2,
            texture_bytes: 800,
            loads: 0,
            dropped: 0,
        }
    }
    fn capture(
        mode: CaptureMode,
        times: &[u64],
    ) -> (tempfile::TempDir, PathBuf, serde_json::Value) {
        let dir = tempfile::tempdir().unwrap();
        let mut status = ProfileStatus::default();
        let mut rec = Profiler::new(false);
        rec.command(ProfileAction::Start(mode, false), dir.path(), &mut status);
        let start = rec.start.unwrap();
        for &t in times {
            let mut row = sample();
            row.metrics.draws = 7;
            row.metrics.triangles = 321;
            row.metrics.gpu_ms = (t == 1000).then_some(0.25);
            if t >= 60_000_000 {
                Arc::make_mut(&mut row.scene).screen = "Results".into();
            }
            rec.push(row, start + Duration::from_micros(t), 0.25, &mut status);
        }
        if mode == CaptureMode::Timed {
            assert!(status.active.is_none());
        }
        drop(rec);
        let path = fs::read_dir(folder(dir.path()))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let summary =
            serde_json::from_slice(&fs::read(path.join("summary.json")).unwrap()).unwrap();
        assert!(fs::read_to_string(path.join("report.html"))
            .unwrap()
            .contains("\\u003c/script>"));
        (dir, path, summary)
    }
    #[test]
    fn timed_stops_at_thirty_seconds_and_measures_tail() {
        let (_d, _p, s) = capture(CaptureMode::Timed, &[0, 1000, 2000, 3000, 30_000_000]);
        let g = &s["groups"][0];
        assert_eq!(g["frames"], 4);
        assert_eq!(g["p50_ms"], 1.);
        assert_eq!(g["over_budget"], 0.25);
        assert_eq!(g["limiter_ms"], 0.25);
        assert_eq!(g["spikes"], 1);
    }
    #[test]
    fn continuous_rotates_and_groups_on_exit() {
        let (_d, path, s) = capture(CaptureMode::Continuous, &[0, 1000, 60_000_000, 60_001_000]);
        assert_eq!(s["groups"].as_array().unwrap().len(), 2);
        assert_eq!(s["saved_frames"], 3);
        assert_eq!(s["groups"][0]["gpu_samples"], 1);
        assert_eq!(s["groups"][0]["gpu_pass_ms"], 0.25);
        assert_eq!(s["groups"][0]["triangles_per_frame"], 321.);
        assert_eq!(s["groups"][0]["draws_per_frame"], 7.);
        assert!(s["groups"][1]["gpu_pass_ms"].is_null());
        assert_eq!(
            fs::read_dir(path)
                .unwrap()
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "gz"))
                .count(),
            2
        );
    }
    #[test]
    fn spikes_keep_context_and_do_not_duplicate_frames() {
        let mut times: Vec<_> = (0..=20).map(|i| i * 1000).collect();
        times.extend((28..=49).map(|i| i * 1000));
        let (_d, path, s) = capture(CaptureMode::Spikes, &times);
        let file = fs::read_dir(path)
            .unwrap()
            .flatten()
            .find(|e| e.path().extension().is_some_and(|x| x == "gz"))
            .unwrap();
        let mut text = String::new();
        flate2::read::GzDecoder::new(fs::File::open(file.path()).unwrap())
            .read_to_string(&mut text)
            .unwrap();
        assert_eq!(s["groups"][0]["spikes"], 1);
        assert!(text.contains("20000,0,1234.00,8000"));
        assert!(!text
            .lines()
            .any(|l| l.starts_with("1000,") || l.starts_with("45000,")));
        assert_eq!(
            text.lines().count() - 1,
            s["saved_frames"].as_u64().unwrap() as usize
        );
    }
    #[cfg(windows)]
    #[test]
    #[ignore = "requires local NVIDIA driver"]
    fn driver_provides_samples() {
        let gpu = system::Gpu::start(true);
        for _ in 0..40 {
            if let Some(line) = gpu.sample() {
                println!("Sample {line}");
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("no NVIDIA samples");
    }
}
