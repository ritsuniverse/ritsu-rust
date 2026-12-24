//! Capture the main menu with the real music of a read-only lazer library, muted,
//! in a fresh profile. The code of a language may follow the size.
use super::{lazer, live, settings, App};
use egui::{Event, Key, Modifiers, ViewportCommand};
use ritsu_contracts::{mods, profiles::PlayConfig, QueueAction};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Capture, key pressed before it, and time to settle.
const STAGES: [(&str, Option<Key>, u64); 10] = [
    ("closed", None, 6000),
    ("menu", Some(Key::P), 1200),
    ("create", Some(Key::C), 1000),
    ("stacked", Some(Key::Escape), 1000),
    ("stacked-create", Some(Key::C), 1000),
    ("exit", None, 900),
    ("leaving", Some(Key::P), 180),
    ("arrived", None, 900),
    ("empty", None, 1500),
    ("empty-closed", Some(Key::Escape), 1200),
];

fn argument(n: usize, default: usize) -> Result<usize, String> {
    match std::env::args().nth(n) {
        None => Ok(default),
        Some(value) => value
            .parse()
            .ok()
            .filter(|v| (480..=8192).contains(v))
            .ok_or_else(|| "Invalid capture size".into()),
    }
}

pub(super) fn run(root: PathBuf, out: PathBuf) -> Result<(), String> {
    let pixels = [argument(4, 1920)?, argument(5, 1080)?];
    let viewport = egui::vec2(pixels[0] as f32, pixels[1] as f32);
    let parent = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let canonical = |p: &Path| p.canonicalize().map_err(|e| e.to_string());
    if canonical(parent)?.starts_with(canonical(&root)?) {
        return Err("Choose a capture folder outside the lazer installation".into());
    }
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;

    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut app = App::new(temp.path().join("one"), None)?;
    app.lib = lazer::load(temp.path().join("one"), &root)?;
    app.link.root = Some(root);
    app.link.revision += 1;
    let mut found = Vec::new();
    for index in 0..app.lib.maps.len().min(4000) {
        let fresh = found
            .last()
            .is_none_or(|&last: &usize| app.lib.maps[last].title != app.lib.maps[index].title);
        if fresh
            && app.lib.select_cover(index).is_ok()
            && app.lib.covers[index].is_some()
            && app.lib.select_linked(index).is_ok()
        {
            found.push(index);
            if found.len() == 5 {
                break;
            }
        }
    }
    let &[song, last, ref queue @ ..] = found.as_slice() else {
        return Err("No readable lazer beatmaps".into());
    };
    app.selected = song;
    let attempt = serde_json::json!({
        "map": app.lib.ids[last],
        "source": "",
        "config": PlayConfig::standard(mods::HD | mods::DT),
        "failed": true,
        "percent": 62,
        "unix_seconds": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_secs()
            - 720,
    });
    std::fs::write(app.lib.dir.join("last-attempt.json"), attempt.to_string())
        .map_err(|e| e.to_string())?;
    let mut waiting_list = Some(queue.to_vec());
    app.settings.master = 0.;
    let language = std::env::args().nth(6).unwrap_or_else(|| "en".into());
    app.settings.language.clone_from(&language);
    app.ui.home();
    // Only the bundled beatmaps.
    let mut newcomer = Some(App::new(temp.path().join("two"), None)?);

    let started = Instant::now();
    let mut since = started;
    let (mut stage, mut waiting, mut resize, mut entered) = (0, false, true, false);
    let mut frames: Vec<f32> = Vec::new();
    let slot = live::Slot::default();
    let (tx, rx) = std::sync::mpsc::channel();
    ritsu_framework::run_shared_with_input(
        settings::options(&app.settings),
        move |ctx, audio| {
            let close = |result| {
                let _ = tx.send(result);
                ctx.send_viewport_cmd(ViewportCommand::Close);
            };
            // The window takes a few frames to close.
            if stage == STAGES.len() {
                return;
            }
            if started.elapsed().as_secs() > 55 {
                return close(Err(format!(
                    "Main menu check timed out at {}: {} frames, {:.1} s, {:?} at {}, waiting {waiting}",
                    STAGES[stage].0,
                    frames.len(),
                    since.elapsed().as_secs_f32(),
                    ctx.screen_rect().size(),
                    ctx.pixels_per_point(),
                )));
            }
            ctx.request_repaint();
            if resize {
                let size = viewport / ctx.pixels_per_point();
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
                resize = false;
            }
            if let Some(rows) = waiting_list.take() {
                let mut audio = audio.lock().unwrap();
                settings::apply(&app.settings, &mut audio);
                let added = app.queue_command(QueueAction::AddMany(rows), &mut audio);
                if let Err(e) = added {
                    return close(Err(e));
                }
            }
            // The player's own mouse and keys must not change the captures.
            let captured = ctx.input_mut(|input| {
                let shot = input.events.iter().find_map(|e| match e {
                    Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                });
                input.events.clear();
                input.pointer = Default::default();
                input.focused = true;
                shot
            });
            if let Some(image) = captured.filter(|_| waiting) {
                waiting = false;
                since = Instant::now();
                if image.size != pixels {
                    resize = true;
                    return;
                }
                let bytes: Vec<_> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                let saved = image::save_buffer(
                    out.join(format!("{}.png", STAGES[stage].0)),
                    &bytes,
                    pixels[0] as u32,
                    pixels[1] as u32,
                    image::ColorType::Rgba8,
                );
                if let Err(e) = saved {
                    return close(Err(e.to_string()));
                }
                frames.sort_by(f32::total_cmp);
                println!(
                    "{:5.1} s  {:15} {:5} frames   median {:.2} ms   99% {:.2} ms",
                    started.elapsed().as_secs_f32(),
                    STAGES[stage].0,
                    frames.len(),
                    frames[frames.len() / 2],
                    frames[frames.len() * 99 / 100],
                );
                frames.clear();
                stage += 1;
                entered = false;
                if stage == STAGES.len() {
                    return close(Ok(()));
                }
            }
            if !entered {
                entered = true;
                match STAGES[stage].0 {
                    "stacked" => app.settings.menu_stacked = true,
                    "exit" => {
                        app.settings.menu_stacked = false;
                        app.settings.exit_hold_ms = 0;
                        app.ui.home();
                    }
                    "empty" => {
                        app = newcomer.take().unwrap();
                        app.settings.master = 0.;
                        app.settings.language.clone_from(&language);
                        app.ui.open_menu();
                    }
                    _ => {}
                }
                // From Create: back to the first buttons, the logo, then the question.
                let keys = match STAGES[stage].0 {
                    "exit" => vec![Key::Escape; 3],
                    "leaving" => vec![Key::Escape, Key::P, Key::P],
                    _ => STAGES[stage].1.into_iter().collect(),
                };
                for key in keys {
                    ctx.input_mut(|input| input.events.push(press(key)));
                    app.spawn_frame(ctx, audio, &slot);
                    ctx.input_mut(|input| input.events.clear());
                }
            }
            let begin = Instant::now();
            app.spawn_frame(ctx, audio, &slot);
            frames.push(begin.elapsed().as_secs_f32() * 1000.);
            if !waiting
                && since.elapsed() >= Duration::from_millis(STAGES[stage].2)
                && (ctx.screen_rect().size() * ctx.pixels_per_point()).round() == viewport
            {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
                waiting = true;
            }
        },
        None,
    )?;
    rx.try_recv().map_err(|_| "Missing main menu result")?
}

fn press(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}
