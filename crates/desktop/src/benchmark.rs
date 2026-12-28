//! One native render run in a fresh process. Only the requested new report
//! survives. No profile, linked library, audio output or gameplay inputs.
use super::*;
mod diagnostics;
use diagnostics::Diagnostics;
use ritsu_framework::render;
use std::{path::Path, time::Instant};

const WARMUP_MS: f64 = 2000.;

struct Replay {
    app: App,
    expected: Game,
    end_ms: f64,
}

impl Replay {
    fn load(dir: &Path, inputs: &[PathBuf]) -> Result<Self, String> {
        let mut app = App::new(dir.into(), None)?;
        let (chart, frames, score) = match inputs {
            [] => {
                let chart = Chart::load(&dir.join("demo-v1/pulse.osu"))?;
                let frames = trace::generate(&chart, "clean");
                (chart, frames, None)
            }
            [map] => {
                let chart = Chart::load_with_media(map, Some((PathBuf::new(), None)))?;
                let frames = trace::generate(&chart, "clean");
                (chart, frames, None)
            }
            [map, replay] => {
                let (chart, record) = Record::load_chart(map, replay)?;
                (chart, record.frames, Some(record.last))
            }
            _ => return Err("Expected a map and an optional v2/v3 replay".into()),
        };
        if frames.is_empty()
            || frames.windows(2).any(|p| p[0].ms > p[1].ms)
            || frames
                .iter()
                .any(|f| !(0. ..=chart.info.duration_ms + 5000.).contains(&f.ms))
        {
            return Err("Invalid replay timeline".into());
        }
        let end_ms = (chart.info.duration_ms + 650.).max(frames.last().unwrap().ms);
        // Oracle consumes only recorded events, independently of display cadence.
        let mut expected = Game::default();
        expected.allow_failure_playback = true;
        for &frame in &frames {
            expected.step(&chart, frame);
        }
        expected.step(
            &chart,
            Frame {
                ms: end_ms,
                ..expected.input
            },
        );
        if score.is_some_and(|s| s != expected.stats.score)
            || expected.trace.len() != chart.objects.len()
        {
            return Err("Incomplete replay or reference score mismatch".into());
        }
        app.lib = Library::new(dir.to_owned());
        app.lib.maps.push(chart.info.clone());
        app.chart = Some(chart.into());
        app.frames = frames;
        app.screen = Screen::Playing;
        app.settings.fps = 0;
        app.settings.vsync = false;
        app.settings.fullscreen = true;
        let mut replay = Self {
            app,
            expected,
            end_ms,
        };
        replay.rewind();
        Ok(replay)
    }

    fn rewind(&mut self) {
        self.app.game = Game::default();
        self.app.game.allow_failure_playback = true;
        self.app.playback = Some((0, self.expected.stats.score));
    }

    fn verify(&self) -> Result<(), String> {
        let game = &self.app.game;
        if self.app.playback.unwrap().0 != self.app.frames.len()
            || game.trace != self.expected.trace
            || game.nested != self.expected.nested
            || game.stats.score != self.expected.stats.score
            || game.stats.max_combo != self.expected.stats.max_combo
        {
            return Err("Rendered replay diverged from reference simulation".into());
        }
        Ok(())
    }
}

#[derive(Default)]
struct Samples {
    start_offset_s: f64,
    layers: [[u64; 3]; 5],
    intervals: Vec<f64>,
    // Diagnostic intervals, from the start of a frame that creates at least
    // one slider to the start of the next frame, including presentation.
    slider_frames: Vec<f64>,
    reserve_frame: Option<f64>,
    waits: Vec<f64>,
    draws: u64,
    triangles: u64,
    prepare_ms: f64,
    gpu_sum: f64,
    gpu_samples: usize,
}

impl Samples {
    fn report(
        &mut self,
        replay: &Replay,
        size: [u32; 2],
        diagnostics: Option<&Diagnostics>,
    ) -> Result<serde_json::Value, String> {
        replay.verify()?;
        let n = self.intervals.len();
        if n < 100 {
            return Err("Too few frames to measure 1% lows".into());
        }
        let pacing = !self.waits.is_empty();
        if pacing && self.waits.len() != n {
            return Err("Incomplete limiter timings".into());
        }
        // Summarise after capture, while intervals are still chronological.
        let mut timeline = Vec::new();
        let mut first = 0;
        let mut elapsed_ms = 0.;
        let mut from = 0.;
        for end in 1..=n {
            elapsed_ms += self.intervals[end - 1];
            if elapsed_ms - from >= 1000. || end == n {
                let part = &mut self.intervals[first..end];
                let count = part.len();
                let timing = pacing.then(|| {
                    let waits = &self.waits[first..end];
                    let wait_ms = waits.iter().sum::<f64>() / count as f64;
                    let period = 1000. / replay.app.settings.fps as f64;
                    let over_budget = part
                        .iter()
                        .zip(waits)
                        .filter(|(interval, wait)| **interval - **wait >= period)
                        .count();
                    serde_json::json!({
                        "wait_ms": wait_ms,
                        "outside_wait_ms": (elapsed_ms - from) / count as f64 - wait_ms,
                        "over_budget_frames": over_budget,
                        "frames": count
                    })
                });
                let rank = (99 * count).div_ceil(100) - 1;
                let p99 = *part.select_nth_unstable_by(rank, f64::total_cmp).1;
                let mut row = serde_json::json!({"from_ms":from, "until_ms":elapsed_ms,
                    "fps":1000. * count as f64 / (elapsed_ms - from), "p99_ms":p99, "pacing":timing});
                if let Some(d) = diagnostics {
                    row["diagnostics"] = d.report(timeline.len(), part);
                }
                timeline.push(row);
                from = elapsed_ms;
                first = end;
            }
        }
        self.intervals.sort_unstable_by(f64::total_cmp);
        let elapsed: f64 = self.intervals.iter().sum();
        let slow = &self.intervals[n - n.div_ceil(100)..];
        let chart = replay.app.chart.as_ref().unwrap();
        let stats = &replay.app.game.stats;
        use std::hash::Hasher;
        let mut identity = std::collections::hash_map::DefaultHasher::new();
        for f in &replay.app.frames {
            identity.write_u64(f.ms.to_bits());
            identity.write_u32(f.pos[0].to_bits());
            identity.write_u32(f.pos[1].to_bits());
            identity.write_u8(f.keys);
        }
        let (skin, _, _) = replay.app.ui.profile_context();
        let skin = if skin.is_empty() { "Argon" } else { skin };
        let mut report = serde_json::json!({
            "geometry_cache": render::geometry_cache_enabled(),
            "backend": render::active_backend(), "adapter": render::adapter_name(),
            "width": size[0], "height": size[1],
            "skin": skin, "title": chart.info.title, "version": chart.info.version,
            "map_id": chart.id,"replay_id":format!("{:016x}",identity.finish()), "replay_frames": replay.app.frames.len(),
            "verified": true, "judgements": replay.app.game.trace.len(),
            "score": stats.score, "combo": stats.max_combo,
            "start_offset_s":self.start_offset_s, "timeline":timeline,
            "warmup_ms": WARMUP_MS, "elapsed_ms": elapsed, "frames": n,
            "fps": 1000. * n as f64 / elapsed,
            "fps_limit": replay.app.settings.fps, "precise_limiter":replay.app.settings.precise_limiter, "fullscreen": replay.app.settings.fullscreen,
            "p01_ms": self.intervals[n.div_ceil(100) - 1],
            "p50_ms": self.intervals[n.div_ceil(2) - 1],
            "p75_ms": self.intervals[(75 * n).div_ceil(100) - 1],
            "p90_ms": self.intervals[(90 * n).div_ceil(100) - 1],
            "p99_ms": self.intervals[(99 * n).div_ceil(100) - 1],
            "p50_fps": 1000. / self.intervals[n - n.div_ceil(2)],
            "p75_fps": 1000. / self.intervals[n - (75 * n).div_ceil(100)],
            "p90_fps": 1000. / self.intervals[n - (90 * n).div_ceil(100)],
            "over1": n - self.intervals.partition_point(|&ms| ms <= 1.),
            "over2": n - self.intervals.partition_point(|&ms| ms <= 2.),
            "low_1_fps": 1000. * slow.len() as f64 / slow.iter().sum::<f64>(),
            "layers":self.layers.map(|l|l.map(|v|v as f64/n as f64)), "draws": self.draws as f64 / n as f64,
            "triangles": self.triangles as f64 / n as f64,
            "cpu_prepare_ms": self.prepare_ms / n as f64,
            "gpu_samples": self.gpu_samples,
            "gpu_ms": (self.gpu_samples > 0).then(|| self.gpu_sum / self.gpu_samples as f64),
        });
        if let Some(duration) = self.reserve_frame {
            report["slider_reserve_frame_ms"] = serde_json::json!(duration);
            report["slider_frames_ms"] = serde_json::json!(self.slider_frames);
        }
        Ok(report)
    }
}

pub fn run() -> Result<(), String> {
    let launched = Instant::now();
    let mut args = std::env::args_os().skip(2);
    let (renderer, backend) = match args.next().as_deref().and_then(|s| s.to_str()) {
        Some("vulkan") => (RendererPreference::Vulkan, "Vulkan"),
        Some("dx11") => (RendererPreference::DirectX11, "Dx11"),
        Some("dx12") => (RendererPreference::DirectX12, "Dx12"),
        _ => return Err("Expected vulkan, dx11 or dx12".into()),
    };
    let output = PathBuf::from(args.next().ok_or("Missing output file")?);
    let cap = if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--pacing-worker")
    {
        Some(
            args.next()
                .and_then(|v| v.to_str()?.parse::<u32>().ok())
                .filter(|fps| (30..=ritsu_framework::MAX_FPS).contains(fps))
                .ok_or("Expected 30..2000 FPS")?,
        )
    } else {
        None
    };
    let mut args = args.peekable();
    let precise = cap.is_some() && args.next_if(|v| v == "--precise").is_some();
    if precise && cap != Some(1000) {
        return Err("--precise requires a 1000 FPS cap".into());
    }
    if output.exists() {
        return Err("Benchmark output already exists".into());
    }
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut replay = Replay::load(dir.path(), &args.map(PathBuf::from).collect::<Vec<_>>())?;
    if let Some(path) = std::env::var_os("RITSU_BENCH_SKIN").filter(|p| !p.is_empty()) {
        replay.app.ui.set_skin(Some(Path::new(&path)))?;
    }
    replay.app.settings.renderer = renderer;
    // Keep the normal renderer comparison uncapped and fullscreen. The pacing
    // worker exercises the windowed limiter without an audio clock.
    if let Some(cap) = cap {
        replay.app.settings.fps = cap;
        replay.app.settings.precise_limiter = precise;
        replay.app.settings.fullscreen = false;
    }
    let mut focused = false;
    let mut warmup = None;
    let mut reserve = None;
    let mut reserving = None;
    let mut start = None;
    let mut last = None;
    let mut size = [0; 2];
    let mut samples = Samples::default();
    let mut diagnostics = Diagnostics::requested();
    let (tx, rx) = std::sync::mpsc::channel();
    let mut options = settings::options(&replay.app.settings);
    options.precise_without_audio = precise;
    ritsu_framework::run_with_options(options, move |ctx, audio| {
        let now = Instant::now();
        let finish = |result| {
            let _ = tx.send(result);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        };
        if render::active_backend() != backend {
            return finish(Err(format!(
                "{backend} unavailable, got {}",
                render::active_backend()
            )));
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            return finish(Err("Benchmark cancelled".into()));
        }
        ctx.request_repaint();
        let pixels = ctx.screen_rect().size() * ctx.pixels_per_point();
        let current = [pixels.x.round() as u32, pixels.y.round() as u32];
        let (draws, triangles, gpu) = ritsu_framework::render_metrics(true);
        let layers = render::layer_metrics();
        let surface = diagnostics.as_ref().map(|_| render::surface_metrics());
        let warm_ms = (now - *warmup.get_or_insert(now)).as_secs_f64() * 1000.;
        if let Some(t) = reserving.take() {
            samples.reserve_frame = Some(now.duration_since(t).as_secs_f64() * 1000.);
        }
        if start.is_none() && reserve.is_none() && warm_ms >= WARMUP_MS / 2. {
            let chart = replay.app.chart.as_ref().unwrap();
            if diagnostics.is_some() {
                reserving = Some(now);
            }
            reserve = Some(replay.app.ui.reserve_sliders(
                ctx,
                &replay.app.settings,
                chart.radius,
                &chart.objects,
            ));
        }
        let ms = if warm_ms < WARMUP_MS {
            warm_ms
        } else {
            let origin = *start.get_or_insert_with(|| {
                samples.start_offset_s = (now - launched).as_secs_f64();
                replay.rewind();
                replay
                    .app
                    .ui
                    .begin_slider_run(reserve.take().unwrap_or_default());
                size = current;
                now
            });
            if size != current {
                return finish(Err("Window size changed during measurement".into()));
            }
            if let Some(previous) = last.replace(now) {
                if cap.is_some() {
                    samples.waits.push(audio.take_metrics().wait_ms);
                }
                samples
                    .intervals
                    .push((now - previous).as_secs_f64() * 1000.);
                for (sum, l) in samples.layers.iter_mut().zip(layers) {
                    sum[0] += l.draws;
                    sum[1] += l.triangles;
                    sum[2] += l.upload_bytes;
                }
                samples.draws += draws;
                samples.triangles += triangles;
                if let Some(ms) = gpu {
                    samples.gpu_sum += ms;
                    samples.gpu_samples += 1;
                }
                if let Some(diagnostics) = &mut diagnostics {
                    if replay.app.ui.slider_metrics().created > 0 {
                        samples
                            .slider_frames
                            .push(*samples.intervals.last().unwrap());
                    }
                    diagnostics.current.add(
                        surface.unwrap(),
                        focused,
                        samples.intervals.last().copied().unwrap(),
                    );
                    diagnostics.observe(
                        &samples,
                        origin,
                        (now - origin).as_secs_f64() * 1000. >= replay.end_ms,
                    );
                }
            }
            (now - origin).as_secs_f64() * 1000.
        };
        if diagnostics.is_some() {
            focused = ctx.input(|i| i.focused);
        }
        replay.app.game.clear_sounds();
        replay.app.advance_replay(ms.min(replay.end_ms));
        if start.is_some() && ms >= replay.end_ms {
            return finish(samples.report(&replay, size, diagnostics.as_ref()));
        }
        let _ = replay.app.draw(ctx);
        // Every measured interval starts at a prepared frame. The final callback
        // above closes the last interval without drawing an extra frame.
        if start.is_some() {
            samples.prepare_ms += now.elapsed().as_secs_f64() * 1000.;
        }
    })?;
    let report = rx.try_recv().map_err(|_| "Benchmark interrupted")??;
    let file = std::fs::File::create_new(output).map_err(|e| e.to_string())?;
    serde_json::to_writer_pretty(file, &report).map_err(|e| e.to_string())
}

/// Offline visual reference. Advance only after the previous framebuffer has
/// been read, so encoding speed never skips events or changes video timing.
pub fn capture() -> Result<(), String> {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let args: Vec<PathBuf> = std::env::args_os().skip(2).map(PathBuf::from).collect();
    let [map, skin, output, encoder] = args.as_slice() else {
        return Err("Usage: --capture-replay MAP SKIN OUT.mp4 FFMPEG".into());
    };
    if output.exists() || !encoder.is_file() || output.extension().is_none_or(|x| x != "mp4") {
        return Err("Provide a new .mp4 output and a path to ffmpeg".into());
    }
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut replay = Replay::load(dir.path(), std::slice::from_ref(map))?;
    replay.app.ui.set_skin(Some(skin))?;
    replay.app.settings.fullscreen = false;
    replay.app.settings.dim = 1.;
    let mut writer = Command::new(encoder.canonicalize().map_err(|e| e.to_string())?)
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-n",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            "1280x720",
            "-r",
            "30",
            "-i",
            "pipe:0",
            "-an",
            "-c:v",
            "libx264",
            "-preset",
            "veryfast",
            "-crf",
            "16",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
        ])
        .arg(output)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut pipe = writer.stdin.take().unwrap();
    let mut rgba = Vec::with_capacity(1280 * 720 * 4);
    let mut index = 0u32;
    let mut pending = false;
    let mut requested = Instant::now();
    let (tx, rx) = std::sync::mpsc::channel();
    let result = ritsu_framework::run_with_options(
        settings::options(&replay.app.settings),
        move |ctx, _| {
            let finish = |result| {
                let _ = tx.send(result);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            };
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                return finish(Err("Capture cancelled".into()));
            }
            ctx.request_repaint();
            if let Some(image) = ctx.input(|i| {
                i.events.iter().find_map(|e| match e {
                    Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            }) {
                if image.size != [1280, 720] {
                    return finish(Err(format!("Expected 1280x720, got {:?}", image.size)));
                }
                rgba.clear();
                rgba.extend(image.pixels.iter().flat_map(|p| p.to_array()));
                if let Err(e) = pipe.write_all(&rgba) {
                    return finish(Err(e.to_string()));
                }
                if f64::from(index) * 1000. / 30. >= replay.end_ms {
                    eprintln!("{} frames at 30 fps", index + 1);
                    return finish(replay.verify());
                }
                index += 1;
                pending = false;
            }
            if !pending {
                let ms = (f64::from(index) * 1000. / 30.).min(replay.end_ms);
                replay.app.game.clear_sounds();
                replay.app.advance_replay(ms);
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
                requested = Instant::now();
                pending = true;
            } else if requested.elapsed().as_secs() > 10 {
                return finish(Err("Framebuffer readback timeout".into()));
            }
            let _ = replay.app.draw(ctx);
        },
    );
    let encoded = writer.wait().map_err(|e| e.to_string())?;
    result?;
    rx.try_recv().map_err(|_| "Capture interrupted")??;
    if !encoded.success() {
        return Err(format!("ffmpeg failed ({encoded})"));
    }
    Ok(())
}

/// Still images of a play at given times of the map, to lay beside those of
/// another client that got the same inputs.
pub fn stills() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(2).collect();
    let [map, skin, inputs, output, effect, lit, cursor, times, mods @ ..] = args.as_slice() else {
        return Err("Usage: --capture-hits MAP SKIN|- FRAMES.json OUT_DIR classic|burst|instant LIGHTING CURSOR FROM:TO:STEP,... [MOD ...]".into());
    };
    let mut marks = vec![];
    for span in times.split(',') {
        let parts: Result<Vec<f64>, _> = span.split(':').map(str::parse).collect();
        let [from, to, step] = parts.map_err(|e| e.to_string())?[..] else {
            return Err("Expected FROM:TO:STEP".into());
        };
        let count = ((to - from) / step + 1e-6).floor() as u32;
        marks.extend((0..=count).map(|i| from + f64::from(i) * step));
    }
    let output = PathBuf::from(output);
    std::fs::create_dir_all(&output).map_err(|e| e.to_string())?;
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut replay = Replay::load(dir.path(), &[PathBuf::from(map)])?;
    let mut config = ritsu_contracts::profiles::PlayConfig::standard(0);
    for acronym in mods {
        config.toggle(acronym);
    }
    let chart = Chart::load_with_config(Path::new(map), Some((PathBuf::new(), None)), &config)?;
    replay.app.chart = Some(chart.into());
    let frames = std::fs::read(inputs).map_err(|e| e.to_string())?;
    replay.app.frames = serde_json::from_slice(&frames).map_err(|e| e.to_string())?;
    if skin != "-" {
        replay.app.ui.set_skin(Some(Path::new(skin)))?;
    }
    let settings = &mut replay.app.settings;
    settings.fullscreen = false;
    settings.dim = 1.;
    settings.show_hud = false;
    settings.show_keys = false;
    settings.show_replay_settings = false;
    settings.hit_lighting = lit == "1";
    settings.hit_effect = match effect.as_str() {
        "classic" => ritsu_contracts::HitEffect::Classic,
        "burst" => ritsu_contracts::HitEffect::Burst,
        "instant" => ritsu_contracts::HitEffect::Instant,
        _ => return Err("Unknown effect".into()),
    };
    if cursor != "1" {
        settings.trail = false;
        settings.cursor_scale = 0.;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let (mut index, mut shown, mut asked) = (0, 0, false);
    ritsu_framework::run_with_options(settings::options(&replay.app.settings), move |ctx, _| {
        ctx.request_repaint();
        let image = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(shot) = image {
            let bytes: Vec<u8> = shot.pixels.iter().flat_map(|p| p.to_array()).collect();
            let [w, h] = shot.size.map(|n| n as u32);
            let path = output.join(format!("{:07.1}.png", marks[index]));
            let saved = image::save_buffer(path, &bytes, w, h, image::ColorType::Rgba8);
            index += 1;
            (shown, asked) = (0, false);
            if saved.is_err() || index == marks.len() {
                let _ = tx.send(saved.map_err(|e| e.to_string()));
                return ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        let Some(&mark) = marks.get(index) else {
            return;
        };
        replay.app.game.clear_sounds();
        // Step by step, as a play does: some effects remember when they began.
        let before = replay.app.game.input.ms;
        let next = mark.min(before + 10.).max(before);
        replay.app.advance_replay(next);
        shown += u32::from(next >= mark);
        if shown >= 2 && !asked {
            asked = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
        let _ = replay.app.draw(ctx);
    })?;
    rx.try_recv().map_err(|_| "Capture interrupted")?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_extensionless_map_and_checks_v2_score() {
        let dir = tempfile::tempdir().unwrap();
        let run = Replay::load(dir.path(), &[]).unwrap();
        let map = dir.path().join("hashed");
        std::fs::write(&map, include_bytes!("../../../fixtures/pulse.osu")).unwrap();
        Replay::load(dir.path(), std::slice::from_ref(&map)).unwrap();
        let mut record = Record {
            version: 2,
            mods: Some(0),
            config: None,
            map: run.app.chart.unwrap().id.clone(),
            best: 0,
            last: run.expected.stats.score,
            frames: run.app.frames,
        };
        let paths = [map, dir.path().join("record.json")];
        std::fs::write(&paths[1], serde_json::to_vec(&record).unwrap()).unwrap();
        Replay::load(dir.path(), &paths).unwrap();
        record.last += 1;
        std::fs::write(&paths[1], serde_json::to_vec(&record).unwrap()).unwrap();
        assert!(Replay::load(dir.path(), &paths).is_err());
    }

    #[test]
    fn pulse_matches_at_irregular_cadence_and_reports_slowest_one_percent() {
        let dir = tempfile::tempdir().unwrap();
        let mut replay = Replay::load(dir.path(), &[]).unwrap();
        replay.app.advance_replay(1999.);
        replay.rewind();
        let mut ms = 0.;
        while ms < replay.end_ms {
            replay.app.advance_replay(ms);
            ms += 16.37;
        }
        replay.app.advance_replay(replay.end_ms);
        let mut samples = Samples {
            intervals: vec![1.; 198],
            ..Samples::default()
        };
        samples.intervals.extend([9., 11.]);
        let report = samples.report(&replay, [1280, 720], None).unwrap();
        assert!(report["timeline"][0].get("diagnostics").is_none());
        assert_eq!(report["judgements"], 16);
        assert_eq!(report["timeline"][0]["until_ms"], 218.);
        assert_eq!(report["p99_ms"], 1.);
        assert_eq!(report["p01_ms"], 1.);
        assert_eq!(report["fps_limit"], 0);
        assert_eq!(report["fullscreen"], true);
        assert_eq!(report["low_1_fps"], 100.);
        assert!(report["timeline"][0]["pacing"].is_null());
        replay.app.settings.fps = 1000;
        samples.waits = vec![0.25; 200];
        let timed = samples.report(&replay, [1280, 720], None).unwrap();
        let timing = &timed["timeline"][0]["pacing"];
        assert_eq!(timing["wait_ms"], 0.25);
        assert_eq!(timing["over_budget_frames"], 2);
        assert_eq!(timing["frames"], 200);
        assert!(report["gpu_ms"].is_null());
        // A reversed input also checks that the report sorts before selecting ranks.
        let mut varied = Samples {
            intervals: (1..=200).rev().map(|i| f64::from(i) / 50.).collect(),
            ..Samples::default()
        };
        let ranks = varied.report(&replay, [1280, 720], None).unwrap();
        assert_eq!(ranks["p75_ms"], 3.);
        assert_eq!(ranks["p90_ms"], 3.6);
        assert_eq!(ranks["p50_fps"], 1000. / 2.02);
        assert_eq!(ranks["p75_fps"], 1000. / 1.02);
        assert_eq!(ranks["p90_fps"], 1000. / 0.42);
        assert_eq!(ranks["over1"], 150);
        assert_eq!(ranks["over2"], 100);
        replay.app.game.stats.score += 1;
        assert!(replay.verify().is_err());
    }
}
