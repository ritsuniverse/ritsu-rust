//! Explicit integration run with an isolated profile, dynamic input and real audio.
use super::*;
use egui::{Pos2, ViewportCommand};

pub fn run() -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let curve = std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--self-test")
        && std::env::args_os().skip(2).any(|s| s == "--curve");
    if curve {
        // Keep the original duration but force a tight turn and a self-intersection.
        // Change only the disposable copy, before App::new computes content IDs.
        let path = demo(dir.path())?.join("pulse.osu");
        let chart = include_str!("../../../fixtures/pulse.osu").replace(
            "L|396:192,2,280",
            "B|258:272|258:272|344:223|290:64|242:114|242:114|100:264,1,560",
        );
        std::fs::write(path, chart).map_err(|e| e.to_string())?;
    }
    let mut app = App::new(dir.path().to_owned(), None)?;
    app.synthetic = true;
    if let Some(skin) = std::env::args_os().nth(2).filter(|s| s != "--curve") {
        app.command(Action::Skin(Some(skin.into())), &mut Audio::default())?;
    }
    let started = std::time::Instant::now();
    let fail = std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--self-test-fail");
    if fail {
        app.lib.save(app.selected, 123, vec![Frame::default()])?;
    }
    let mut frame = 0;
    let mut expected = None;
    let mut result_frames = 0;
    let mut key = false;
    let mut capture = 0;
    let mut retries = Vec::new();
    let mut stage = 0;
    let bench = std::env::args_os().nth(1).is_some_and(|s| s == "--bench");
    if let Some(root) = std::env::args_os().nth(3).filter(|_| bench) {
        app.lib = lazer::load(dir.path().into(), std::path::Path::new(&root))?;
        let query = std::env::args().nth(4).unwrap_or_default().to_lowercase();
        let (index, map) = app
            .lib
            .maps
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                format!("{} {}", m.title, m.version)
                    .to_lowercase()
                    .contains(&query)
            })
            .max_by_key(|(_, m)| (m.count as f64 * 1e6 / m.duration_ms.max(10000.)) as u64)
            .ok_or("No matching difficulty")?;
        eprintln!(
            "Benchmark {} [{}] {} objects",
            map.title, map.version, map.count
        );
        app.selected = index;
    }
    let mut mark = started;
    let mut last = started;
    let mut intervals = Vec::new();
    let mut wait = 0.;
    let mut cpu = 0.;
    let options = if bench {
        app.settings.music = 0.;
        app.settings.effects = 0.;
        app.settings.fps = 1000;
        app.settings.fullscreen = true;
        app.settings.vsync = false;
        settings::options(&app.settings)
    } else {
        Default::default()
    };
    ritsu_framework::run_with_options(options, move |ctx, audio| {
        let begin = std::time::Instant::now();
        if bench {
            if frame > 33
                && (audio.position_ms() > 20000. || ctx.input(|i| i.key_pressed(Key::Escape)))
            {
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            if frame == 0 {
                settings::apply(&app.settings, audio);
            }
            let now = std::time::Instant::now();
            let metrics = audio.take_metrics();
            if frame <= 33 {
                mark = now;
            } else {
                intervals.push((now - last).as_secs_f64() * 1000.);
                wait += metrics.wait_ms;
                if (now - mark).as_secs_f64() >= 1. {
                    intervals.sort_by(f64::total_cmp);
                    let n = intervals.len();
                    eprintln!(
                        "FPS {:.0} p50 {:.3} p99 {:.3} limiter {:.3} CPU {:.3} ms {:?}",
                        n as f64 / (now - mark).as_secs_f64(),
                        intervals[n / 2],
                        intervals[n * 99 / 100],
                        wait / n as f64,
                        cpu / n as f64,
                        ctx.input(|i| (
                            i.viewport().fullscreen,
                            i.screen_rect().size(),
                            i.viewport().monitor_size
                        ))
                    );
                    mark = now;
                    intervals.clear();
                    wait = 0.;
                    cpu = 0.;
                }
            }
            last = now;
        }
        assert!(started.elapsed().as_secs() < 70, "integration timeout");
        frame += 1;
        ctx.input(|i| {
            for e in &i.events {
                if let Event::Screenshot { image, .. } = e {
                    let bytes: Vec<_> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                    let output = std::env::temp_dir()
                        .join(format!("ritsu-{}-{capture}.png", std::process::id()));
                    image::save_buffer(
                        &output,
                        &bytes,
                        image.width() as u32,
                        image.height() as u32,
                        image::ColorType::Rgba8,
                    )
                    .unwrap();
                    eprintln!("Screenshot {}", output.display());
                    capture += 1;
                }
            }
        });
        let shot = || {
            if !bench {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            }
        };
        match frame {
            6 => shot(),
            18 => app.command(Action::Play, audio).unwrap(),
            20 => app.command(Action::Pause, audio).unwrap(),
            22 => app.command(Action::Resume, audio).unwrap(),
            23..=32 if !bench => {
                let start = std::time::Instant::now();
                app.command(Action::Retry, audio).unwrap();
                retries.push(start.elapsed());
            }
            33 if !bench => eprintln!("Ten warm retries {retries:?}"),
            _ => {}
        }
        if bench {
            app.game.health.failed = false;
            app.game.health.value = 1.;
        }
        ctx.input_mut(|i| {
            i.focused = true;
            i.events.clear()
        });
        if !fail && app.screen == Screen::Playing && app.playback.is_none() {
            let t = audio.position_ms();
            let chart = app.chart.as_ref().unwrap();
            let field = ritsu_client::field(ctx.screen_rect());
            let obj = chart.objects.iter().find(|o| t <= o.end + 65.);
            let mut pos = [256., 192.];
            let mut pressed = false;
            if let Some(o) = obj {
                pos = o.pos;
                pressed = t >= o.start;
                if pressed {
                    match o.kind {
                        Kind::Slider { .. } => pos = slider_position(o, t.min(o.end)),
                        Kind::Spinner => {
                            let a = (t - o.start) as f32 * 0.025;
                            pos = [256. + 90. * a.cos(), 192. + 90. * a.sin()]
                        }
                        _ => {}
                    }
                }
            }
            let p = Pos2::new(
                field.left() + pos[0] * field.width() / 512.,
                field.top() + pos[1] * field.height() / 384.,
            );
            ctx.input_mut(|i| {
                i.events.push(Event::PointerMoved(p));
                if pressed != key {
                    i.events.push(Event::PointerButton {
                        pos: p,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    });
                    key = pressed
                }
            });
            if stage == 0 && t > 1650. {
                shot();
                stage = 1
            }
            if stage == 2 && t > 12000. {
                shot();
                stage = 3
            }
            if stage == 1 && t > if curve { 6110. } else { 6400. } {
                shot();
                stage = 2
            }
        }
        app.frame(ctx, audio);
        if bench && frame > 33 {
            cpu += begin.elapsed().as_secs_f64() * 1000.;
        }
        assert!(app.error.is_none(), "{:?}", app.error);
        if app.screen == Screen::Results
            || (fail && app.screen == Screen::Paused && app.game.health.failed)
        {
            if bench {
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            result_frames += 1;
            if result_frames == 4 {
                shot()
            }
            if result_frames == 15 {
                eprintln!("End of run {:?} {:?}", app.playback, app.game.stats);
                if fail {
                    assert!(app.game.health.failed && app.game.health.value == 0.);
                    let saved = app.lib.read(app.chart.as_ref().unwrap()).unwrap();
                    assert_eq!((saved.best, saved.last), (123, 123));
                    assert_eq!(saved.frames, vec![Frame::default()]);
                    app.command(Action::Retry, audio).unwrap();
                    assert!(!app.game.health.failed && app.game.health.value == 1.);
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
                assert_eq!(app.game.trace.len(), 16);
                assert!(app.game.stats.n300 >= 10);
                if app.playback.is_some() {
                    assert_eq!(
                        expected.as_ref(),
                        Some(&(
                            app.game.trace.clone(),
                            app.game.nested.clone(),
                            app.game.stats.clone()
                        ))
                    );
                    ctx.send_viewport_cmd(ViewportCommand::Close)
                } else {
                    expected = Some((
                        app.game.trace.clone(),
                        app.game.nested.clone(),
                        app.game.stats.clone(),
                    ));
                    app = App::new(dir.path().to_owned(), None).unwrap();
                    app.synthetic = true;
                    app.command(Action::Replay, audio).unwrap();
                    result_frames = 0;
                }
            }
        }
    })
}

/// Test the actual packaged reader, direct audio playback and reconnect in a throwaway profile.
pub fn lazer(root: PathBuf) -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut app = App::new(dir.path().to_owned(), None)?;
    if let Some(skin) = std::env::args_os().nth(3) {
        app.command(Action::Skin(Some(skin.into())), &mut Audio::default())?;
    }
    let local = app.lib.ids.clone();
    app.command(Action::LinkLazer(root.clone()), &mut Audio::default())?;
    let started = std::time::Instant::now();
    let mut stage = 0;
    let mut frames = 0;
    let mut count = 0;
    let mut screenshots = 0;
    ritsu_framework::run(move |ctx, audio| {
        assert!(
            started.elapsed().as_secs() < 120,
            "lazer integration timeout"
        );
        ctx.input_mut(|i| {
            i.focused = true;
            for e in &i.events {
                if let Event::Screenshot { image, .. } = e {
                    let bytes: Vec<_> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                    let output = std::env::temp_dir()
                        .join(format!("ritsu-{}-{screenshots}.png", std::process::id()));
                    image::save_buffer(
                        &output,
                        &bytes,
                        image.width() as u32,
                        image.height() as u32,
                        image::ColorType::Rgba8,
                    )
                    .unwrap();
                    eprintln!("Screenshot {}", output.display());
                    screenshots += 1;
                }
            }
            i.events.clear()
        });
        app.synthetic = true;
        app.frame(ctx, audio);
        assert!(app.error.is_none(), "{:?}", app.error);
        if app.link.busy() {
            return;
        }
        frames += 1;
        let shot = || ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        match stage {
            0 if frames == 25 => {
                count = app.lib.maps.len();
                assert!(count > 0 && app.lib.linked.is_some());
                eprintln!("Linked {count} difficulties in {:?}", started.elapsed());
                stage = 1
            }
            1 => {
                let mut valid = 0;
                let mut backgrounds = 0;
                let mut first = None;
                let mut probe = Audio::default();
                for i in 0..count {
                    match app.lib.chart(i, &mut probe) {
                        Ok(c) => {
                            valid += 1;
                            if c.background.is_some() {
                                backgrounds += 1;
                                if first.is_none() && c.objects[0].start < 5000. {
                                    first = Some(i)
                                }
                            }
                        }
                        Err(e) => eprintln!("Chart {i}: {e}"),
                    }
                }
                eprintln!("Parsed {valid}/{count}, backgrounds {backgrounds}");
                app.command(Action::Select(first.unwrap_or(0)), audio)
                    .unwrap();
                frames = 0;
                stage = 6;
            }
            6 if frames >= 40 => {
                shot();
                stage = 7;
            }
            7 if screenshots == 1 => {
                app.command(Action::Play, audio).unwrap();
                stage = 2;
            }
            2 if audio.position_ms() > app.chart.as_ref().unwrap().objects[0].start.max(300.) => {
                assert_eq!(app.screen, Screen::Playing);
                eprintln!("Playing at {} ms", audio.position_ms());
                shot();
                stage = 3;
            }
            3 if screenshots == 2 => {
                app.command(Action::Back, audio).unwrap();
                app.command(Action::RefreshLazer, audio).unwrap();
                stage = 4;
            }
            4 => {
                assert_eq!(count, app.lib.maps.len());
                app = App::new(dir.path().to_owned(), None).unwrap();
                assert!(app.link.busy());
                stage = 5;
            }
            5 => {
                assert_eq!(app.link.root.as_ref(), Some(&root));
                assert_eq!(count, app.lib.maps.len());
                app.command(Action::UnlinkLazer, audio).unwrap();
                assert_eq!(app.lib.ids, local);
                assert!(App::new(dir.path().to_owned(), None)
                    .unwrap()
                    .link
                    .root
                    .is_none());
                eprintln!("Refresh, restart and disconnect passed");
                stage = 8;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            _ => {}
        }
    })
}
/// Exercise real Windows capture, settings persistence and a blocked render loop.
pub fn live_test() -> Result<(), String> {
    let before = ritsu_framework::render::drawn_batches();
    let focus_timeout = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let timed_out = focus_timeout.clone();
    let mut waiting = None;
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let base = dir.path().to_path_buf();
    let mut app = App::new(base.clone(), None)?;
    let slot = live::Slot::default();
    let mut frame = 0;
    let mut capture = 0;
    let preferences = Settings {
        renderer: if std::env::args_os().any(|s| s == "--dx12") {
            RendererPreference::DirectX12
        } else {
            RendererPreference::Automatic
        },
        keys: [160, 32],
        fullscreen: true,
        performance: Performance::Basic,
        music: 0.25,
        effects: 0.5,
        fps: 120,
        offset_ms: 20,
        ..Settings::default()
    };
    ritsu_framework::run_shared(settings::options(&preferences), move |ctx, shared| {
        frame += 1;
        ctx.input(|i| {
            for e in &i.events {
                if let Event::Screenshot { image, .. } = e {
                    let bytes: Vec<_> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                    let output = std::env::temp_dir()
                        .join(format!("ritsu-{}-panel{capture}.png", std::process::id()));
                    image::save_buffer(
                        &output,
                        &bytes,
                        image.width() as u32,
                        image.height() as u32,
                        image::ColorType::Rgba8,
                    )
                    .unwrap();
                    eprintln!("Screenshot {}", output.display());
                    capture += 1;
                }
            }
        });
        if frame == 1 {
            live::spawn(&slot, shared);
            app.command(
                Action::Settings(preferences.clone()),
                &mut shared.lock().unwrap(),
            )
            .unwrap();
            app = App::new(base.clone(), None).unwrap();
            assert_eq!(app.settings, preferences);
            app.ui.open_settings(&app.settings);
        }
        if frame == 7 {
            #[cfg(windows)]
            ctx.input(|i| {
                assert_eq!(i.viewport().fullscreen, Some(true));
                if let Some(size) = i.viewport().monitor_size {
                    assert!(
                        (size - i.screen_rect().size()).length() < 2.,
                        "fullscreen surface mismatch"
                    );
                    eprintln!("Fullscreen surface matches monitor {size:?}");
                }
            });
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        }
        // Fullscreen transitions can briefly leave a different window in front.
        // Wait for genuine focus without disabling the client's pause-on-blur.
        if (16..=35).contains(&frame) && (!ctx.input(|i| i.focused) || app.screen == Screen::Paused)
        {
            let since = waiting.get_or_insert_with(|| {
                ctx.send_viewport_cmd(ViewportCommand::Focus);
                std::time::Instant::now()
            });
            if since.elapsed().as_secs() >= 8 {
                timed_out.store(true, std::sync::atomic::Ordering::Relaxed);
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            if ctx.input(|i| i.focused) && app.screen == Screen::Paused {
                app.command(Action::Resume, &mut shared.lock().unwrap())
                    .unwrap();
            }
            frame -= 1;
            ctx.request_repaint_after(std::time::Duration::from_millis(20));
            return;
        }
        if frame == 16 {
            assert!(capture > 0);
            app = App::new(base.clone(), None).unwrap();
            app.profile_command(ProfileAction::Start(CaptureMode::Continuous, false));
            app.command(Action::Play, &mut shared.lock().unwrap())
                .unwrap();
        }
        if frame == 17 && (app.loader.pending() || app.loader.armed) {
            app.spawn_frame(ctx, shared, &slot);
            assert!(app.error.is_none(), "{:?}", app.error);
            frame -= 1;
            return;
        }
        if frame == 24 || frame == 142 {
            ctx.input_mut(|i| {
                i.modifiers.ctrl = true;
                i.events.push(Event::Key {
                    key: Key::F11,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: i.modifiers,
                });
            });
        }
        app.spawn_frame(ctx, shared, &slot);
        if frame == 130 || frame == 144 {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        }
        if frame == 135 {
            app.profile_command(ProfileAction::Stop);
        }
        if frame == 152 {
            assert_eq!(capture, 3);
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if frame == 35 && app.screen == Screen::Paused {
            frame -= 1;
            ctx.request_repaint();
            return;
        }
        if frame == 35 {
            let time = || {
                slot.lock()
                    .unwrap()
                    .as_ref()
                    .expect("game must have foreground focus")
                    .game
                    .input
                    .ms
            };
            let before = time();
            std::thread::sleep(std::time::Duration::from_millis(150));
            let elapsed = time() - before;
            eprintln!("Simulation advanced {elapsed}ms while the render thread slept 150ms");
            assert!(elapsed > 60.);
        }
    })?;
    if focus_timeout.load(std::sync::atomic::Ordering::Relaxed) {
        return Err("Live test needs foreground focus for gameplay".into());
    }
    let batches = ritsu_framework::render::drawn_batches() - before;
    eprintln!("Ritsu native GPU batches: {batches}");
    assert!(batches > 0, "gameplay must submit native batches");
    let path = std::fs::read_dir(dir.path().join("profiles/frame"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let report: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path.join("summary.json")).unwrap()).unwrap();
    let groups = report["groups"].as_array().unwrap();
    assert!(groups
        .iter()
        .any(|g| g["draws_per_frame"].as_f64().unwrap() > 0.
            && g["triangles_per_frame"].as_f64().unwrap() > 0.));
    for g in groups {
        eprintln!(
            "GPU {:?} ms / {} samples, {} draws, {} triangles",
            g["gpu_pass_ms"], g["gpu_samples"], g["draws_per_frame"], g["triangles_per_frame"]
        );
    }
    Ok(())
}
