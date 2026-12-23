//! Capture the normal offline menu path with read-only lazer media and a fresh profile.
use super::{lazer, settings, App};
use egui::{Event, Key, ViewportCommand};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub(super) fn run(root: PathBuf, out: PathBuf) -> Result<(), String> {
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut app = App::new(temp.path().to_owned(), None)?;
    app.lib = lazer::load(temp.path().to_owned(), &root)?;
    app.link.root = Some(root.clone());
    app.link.revision += 1;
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
    app.ui.home();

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
    let settings_check = std::env::args_os()
        .nth(4)
        .is_some_and(|s| s == "--settings");
    let names: &[&str] = if settings_check {
        &[
            "menu.png",
            "play.png",
            "select.png",
            "input.png",
            "gameplay.png",
            "graphics.png",
            "audio.png",
            "appearance.png",
            "profiles.png",
            "debug.png",
            "menus.png",
            "library.png",
            "general.png",
            "back.png",
        ]
    } else {
        &["menu.png", "play.png", "select.png"]
    };
    let mut stage = 0;
    let mut waiting = false;
    let mut resize = true;
    let started = Instant::now();
    let mut since = started;
    let (tx, rx) = std::sync::mpsc::channel();

    ritsu_framework::run_with_options(settings::options(&app.settings), move |ctx, _| {
        let close = |result| {
            let _ = tx.send(result);
            ctx.send_viewport_cmd(ViewportCommand::Close);
        };
        if started.elapsed().as_secs() > 45 || ctx.input(|i| i.key_pressed(Key::Escape)) {
            return close(Err("Song Select check interrupted or timed out".into()));
        }
        ctx.request_repaint();
        if resize {
            let size = egui::vec2(1280., 720.) / ctx.pixels_per_point();
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
            resize = false;
        }
        let captured = ctx.input_mut(|input| {
            let shot = input.events.iter().find_map(|e| match e {
                Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            });
            input.events.clear();
            shot
        });
        if let Some(image) = captured.filter(|_| waiting) {
            if image.size != [1280, 720] {
                resize = true;
                waiting = false;
                since = Instant::now();
                return;
            }
            let bytes: Vec<_> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
            if let Err(e) = image::save_buffer(
                out.join(names[stage]),
                &bytes,
                image.width() as u32,
                image.height() as u32,
                image::ColorType::Rgba8,
            ) {
                return close(Err(e.to_string()));
            }
            stage += 1;
            if stage == names.len() {
                return close(Ok(()));
            }
            since = Instant::now();
            waiting = false;
            if stage > 2 {
                if stage == names.len() - 1 {
                    ctx.input_mut(|input| {
                        input.events.push(Event::Key {
                            key: Key::Escape,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        })
                    });
                } else {
                    if stage == 3 {
                        app.ui.open_settings(&app.settings);
                    }
                    let label = [
                        "Input",
                        "Gameplay",
                        "Graphics",
                        "Audio",
                        "Appearance",
                        "Local profiles",
                        "Debug",
                        "Menus",
                        "Library",
                        "General",
                    ][stage - 3];
                    if !app.ui.select_settings_category(label) {
                        return close(Err(format!("Missing {label}")));
                    }
                }
            } else {
                // P opens Play, the next P chooses Solo. Exercise the actual menu.
                ctx.input_mut(|input| {
                    input.events.push(Event::Key {
                        key: Key::P,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    })
                });
            }
        }
        if stage == 2
            && app
                .ratings
                .tick(&mut app.lib, app.link.revision, 0, app.selected)
        {
            app.filter_revision += 1;
        }
        let cmd = app.draw(ctx);
        if stage >= 3
            && (!matches!(cmd, super::Action::None)
                || app.selected != fallback.unwrap()
                || app.ui.settings_open() != (stage < names.len() - 1)
                || (stage == names.len() - 1 && !app.ui.in_selection()))
        {
            return close(Err(format!(
                "Settings leaked input or navigation at stage {stage}"
            )));
        }
        let ready = stage != 2 || app.lib.maps[app.selected].difficulty.is_some();
        if !waiting
            && ready
            && since.elapsed() >= Duration::from_millis(if stage == 2 { 3800 } else { 900 })
            && (ctx.screen_rect().size() * ctx.pixels_per_point()).round()
                == egui::vec2(1280., 720.)
        {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            waiting = true;
        }
    })?;
    rx.try_recv().map_err(|_| "Missing Song Select result")?
}
