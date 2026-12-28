//! Capture the launch, gameplay and intermission screens with read-only lazer media and a fresh profile.
use super::{lazer, settings, Action, App, Screen};
use egui::{Event, Key, ViewportCommand};
use std::path::{Path, PathBuf};
use std::time::Instant;

pub(super) fn run(root: PathBuf, out: PathBuf, replay: bool) -> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut app = App::new(temp.path().to_owned(), None)?;
    app.lib = lazer::load(temp.path().to_owned(), &root)?;
    lazer::skins::refresh(temp.path(), &root)?;
    app.link.root = Some(root.clone());
    app.link.revision += 1;
    if replay {
        let map = PathBuf::from(std::env::args_os().nth(5).ok_or("Missing linked map")?);
        let source = PathBuf::from(std::env::args_os().nth(6).ok_or("Missing replay file")?);
        let index = app
            .lib
            .files
            .iter()
            .position(|f| f.file_name() == map.file_name())
            .ok_or("Map absent from linked library")?;
        app.lib.select_linked(index)?;
        app.selected = index;
        if source.metadata().map_err(|e| e.to_string())?.len() > 96_000_000 {
            return Err("Replay too large".into());
        }
        std::fs::copy(source, app.lib.path(&app.lib.ids[index])).map_err(|e| e.to_string())?;
    } else {
        // Prefer the difficulty in the reference recording when it is available.
        let reference = app.lib.maps.iter().position(|m| {
            m.title.eq_ignore_ascii_case("jump pack 3")
                && m.version.eq_ignore_ascii_case("A Match Into Water")
        });
        let candidates = reference.into_iter().chain(0..app.lib.maps.len());
        let mut fallback = None;
        for index in candidates {
            app.lib.select_cover(index)?;
            if (app.lib.covers[index].is_some() || fallback.is_none())
                && app.lib.select_linked(index).is_ok()
            {
                fallback = Some(index);
                if app.lib.covers[index].is_some() {
                    break;
                }
            }
        }
        app.selected = fallback.ok_or("No readable lazer beatmaps")?;
    }
    if let Some(skin) = std::env::args_os().nth(4).filter(|s| s != "-") {
        app.command(
            Action::Skin(Some(lazer::skins::asked(temp.path(), skin.into()))),
            &mut super::Audio::default(),
        )?;
    }

    let parent = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if parent
        .canonicalize()
        .map_err(|e| e.to_string())?
        .starts_with(root.canonicalize().map_err(|e| e.to_string())?)
    {
        return Err("Choose a capture folder outside the lazer installation".into());
    }
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let names = if replay {
        [
            "launch.png",
            "launch-paused.png",
            "playback.png",
            "paused.png",
            "results.png",
        ]
    } else {
        [
            "launch.png",
            "launch-paused.png",
            "gameplay.png",
            "pause.png",
            "failed.png",
        ]
    };
    let mut stage = 0;
    let mut waiting = false;
    let mut started_play = false;
    let started = Instant::now();
    let mut since = started;
    let (tx, rx) = std::sync::mpsc::channel();
    // No OS raw-input capture on this audio instance.
    let mut mock = egui::InputState::default();
    let mut audio = super::Audio::default();
    audio.set_mutes([true; 4]);
    ritsu_framework::run_with_options(settings::options(&app.settings), move |ctx, _| {
        let close = |result| {
            let _ = tx.send(result);
            ctx.send_viewport_cmd(ViewportCommand::Close);
        };
        if started.elapsed().as_secs() > 60 || ctx.input(|i| i.key_pressed(Key::Escape)) {
            return close(Err(format!(
                "Launch check interrupted or timed out at stage {stage}"
            )));
        }
        ctx.request_repaint();
        let pixels = ctx.pixels_per_point();
        let size = egui::vec2(1280., 720.);
        if (ctx.screen_rect().size() * pixels).round() != size {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size / pixels));
            return;
        }
        if !started_play {
            if let Err(err) = app.command(
                if replay { Action::Replay } else { Action::Play },
                &mut audio,
            ) {
                return close(Err(err));
            }
            started_play = true;
            since = Instant::now();
        }
        let shot = ctx.input(|input| {
            input.events.iter().find_map(|e| match e {
                Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = shot.filter(|_| waiting) {
            if image.size != [1280, 720] {
                waiting = false;
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(size / pixels));
                return;
            }
            let bytes: Vec<_> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
            if let Err(e) = image::save_buffer(
                out.join(names[stage]),
                &bytes,
                1280,
                720,
                image::ColorType::Rgba8,
            ) {
                return close(Err(e.to_string()));
            }
            let result = match stage {
                2 if replay => app
                    .command(Action::Pause, &mut audio)
                    .and_then(|_| app.command(Action::ReplaySeek(1000.), &mut audio))
                    .and_then(|_| app.command(Action::ReplayStep(true), &mut audio))
                    .and_then(|_| app.command(Action::ReplayStep(false), &mut audio))
                    .and_then(|_| app.command(Action::ReplaySpeed(0.75), &mut audio)),
                3 if replay => {
                    let end = app.chart.as_ref().unwrap().info.duration_ms;
                    app.command(Action::ReplaySeek(end - 1500.), &mut audio)
                        .and_then(|_| app.command(Action::ReplaySpeed(2.), &mut audio))
                        .and_then(|_| app.command(Action::Resume, &mut audio))
                }
                4 if replay => {
                    let Some((_, expected)) = app.playback else {
                        return close(Err("Lost replay".into()));
                    };
                    eprintln!("Replay score {} expected {expected}", app.game.stats.score);
                    if app.game.stats.score != expected {
                        return close(Err("Replay mismatch".into()));
                    }
                    return close(app.command(Action::Back, &mut audio));
                }
                2 => app.command(Action::Pause, &mut audio),
                3 => app.command(Action::Resume, &mut audio),
                4 => app.command(Action::Retry, &mut audio),
                _ => Ok(()),
            };
            if let Err(e) = result {
                return close(Err(e));
            }
            stage += 1;
            since = Instant::now();
            waiting = false;
        }
        // Keep activity on the dim slider past the normal automatic start.
        // Feed egui's pointer state directly, without moving the system cursor.
        let point = if replay && stage == 3 {
            egui::pos2(1260., 160.)
        } else if stage == 1 {
            egui::pos2(
                1138. + (since.elapsed().as_secs_f32() * 12.).sin() * 8.,
                116.,
            )
        } else {
            egui::pos2(640., 360.)
        } / pixels;
        ctx.input_mut(|input| {
            let raw = egui::RawInput {
                time: Some(input.time),
                focused: true,
                screen_rect: Some(input.screen_rect()),
                events: vec![Event::PointerMoved(point)],
                ..Default::default()
            };
            mock = std::mem::take(&mut mock).begin_pass(raw, true, pixels, &Default::default());
            input.focused = true;
            input.events.clone_from(&mock.events);
            input.pointer.clone_from(&mock.pointer);
        });
        if let Err(e) = app.prepare_frame(ctx) {
            return close(Err(e));
        }
        if !replay && stage == 4 && app.screen == Screen::Playing && !app.loader.armed {
            app.game.health.failed = true;
        }
        if replay && stage == 2 && app.screen == Screen::Playing && app.replay_speed == 1. {
            let time = app.chart.as_ref().unwrap().info.duration_ms * 0.4;
            if let Err(e) = app
                .command(Action::ReplaySeek(time), &mut audio)
                .and_then(|_| app.command(Action::ReplaySpeed(1.25), &mut audio))
            {
                return close(Err(e));
            }
            since = Instant::now();
        }
        app.frame(ctx, &mut audio);
        if let Some(err) = app.error.clone() {
            return close(Err(err));
        }
        if stage < 2 && (app.screen != Screen::Select || app.launch.is_none()) {
            return close(Err("Countdown ended while checking launch settings".into()));
        }
        if stage == 5 && app.screen == Screen::Playing && app.launch.is_none() {
            if app.game.health.failed {
                return close(Err("Retry retained failure".into()));
            }
            let result = app.command(Action::Back, &mut audio).and_then(|_| {
                if app.screen == Screen::Select && app.chart.is_none() {
                    Ok(())
                } else {
                    Err("Back did not leave gameplay".into())
                }
            });
            return close(result);
        }
        let elapsed = since.elapsed().as_millis();
        let ready = match stage {
            0 => elapsed >= 1250,
            1 => elapsed >= 950,
            2 if replay => app.replay_speed == 1.25 && elapsed >= 600,
            3 if replay => app.screen == Screen::Paused && elapsed >= 450,
            4 if replay => app.screen == Screen::Results && elapsed >= 2100,
            2 => {
                app.screen == Screen::Playing
                    && app.launch.is_none()
                    && app.chart.as_ref().is_some_and(|chart| {
                        let now = app.loader.display.unwrap_or(app.game.input.ms);
                        now >= chart.objects[0].start - chart.preempt * 0.4
                    })
            }
            3 => app.screen == Screen::Paused && !app.game.health.failed && elapsed >= 2900,
            4 => {
                if app.screen == Screen::Playing {
                    since = Instant::now();
                }
                app.screen == Screen::Paused && app.game.health.failed && elapsed >= 2900
            }
            _ => false,
        };
        if ready && !waiting {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            waiting = true;
        }
    })?;
    rx.try_recv().map_err(|_| "Missing launch check result")?
}
