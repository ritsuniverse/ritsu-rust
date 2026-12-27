//! Captures of a screen with the real music of a read-only lazer library, muted,
//! in a fresh profile. The code of a language may follow the size.
use super::{lazer, live, settings, App};
use egui::{Event, Key, Modifiers, ViewportCommand};
use ritsu_framework::Audio;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(super) type Shared = Arc<Mutex<Audio>>;

/// Name of a capture, and milliseconds to settle.
pub(super) type Stage = (&'static str, u64);

pub(super) struct Check {
    pub app: App,
    /// Beatmaps with a cover and a song.
    pub songs: Vec<usize>,
    pub language: String,
    pub temp: tempfile::TempDir,
    out: PathBuf,
    pixels: [usize; 2],
}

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

impl Check {
    pub fn new(root: PathBuf, out: PathBuf) -> Result<Self, String> {
        let pixels = [argument(4, 1920)?, argument(5, 1080)?];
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
        let mut app = App::new(temp.path().join(crate::preferences::FIRST), None)?;
        app.lib = lazer::load(temp.path().join(crate::preferences::FIRST), &root)?;
        app.link.root = Some(root);
        app.link.revision += 1;
        let mut songs = Vec::new();
        for index in 0..app.lib.maps.len().min(4000) {
            let fresh = songs
                .last()
                .is_none_or(|&last: &usize| app.lib.maps[last].title != app.lib.maps[index].title);
            if fresh
                && app.lib.select_cover(index).is_ok()
                && app.lib.covers[index].is_some()
                && app.lib.select_linked(index).is_ok()
            {
                songs.push(index);
                if songs.len() == 5 {
                    break;
                }
            }
        }
        app.selected = *songs.first().ok_or("No readable lazer beatmaps")?;
        app.settings.master = 0.;
        let language = std::env::args().nth(6).unwrap_or_else(|| "en".into());
        app.settings.language.clone_from(&language);
        if std::env::args().any(|arg| arg == "larger") {
            app.settings.larger_text = true;
            app.settings.clearer_text = true;
        }
        // Screens that open before the first frame of the client.
        ritsu_lang::set(&language);
        Ok(Self {
            app,
            songs,
            language,
            temp,
            out,
            pixels,
        })
    }

    /// `enter` prepares each stage, on its first frame.
    pub fn run(
        self,
        stages: &'static [Stage],
        mut enter: impl FnMut(&str, &mut App, &egui::Context, &Shared) -> Result<(), String> + 'static,
    ) -> Result<(), String> {
        let Self {
            mut app,
            out,
            pixels,
            temp,
            ..
        } = self;
        let viewport = egui::vec2(pixels[0] as f32, pixels[1] as f32);
        let started = Instant::now();
        let (mut since, mut asked) = (started, started);
        let (mut stage, mut waiting, mut resize, mut entered) = (0, false, true, false);
        let mut frames: Vec<f32> = Vec::new();
        let (tx, rx) = std::sync::mpsc::channel();
        ritsu_framework::run_shared_with_input(
            settings::options(&app.settings),
            move |ctx, audio| {
                let close = |result| {
                    let _ = tx.send(result);
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                };
                // The window takes a few frames to close.
                if stage == stages.len() {
                    return;
                }
                if started.elapsed().as_secs() > 55 {
                    return close(Err(format!(
                        "Capture timed out at {}: {} frames, {:.1} s, {:?} at {}, waiting {waiting}",
                        stages[stage].0,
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
                // The player's own mouse and keys must not change the captures.
                let driven = ctx.data(|d| d.get_temp::<Hand>(hand()).is_some());
                let captured = ctx.input_mut(|input| {
                    let shot = input.events.iter().find_map(|e| match e {
                        Event::Screenshot { image, .. } => Some(image.clone()),
                        _ => None,
                    });
                    input.events.clear();
                    if !driven {
                        input.pointer = Default::default();
                    }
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
                        out.join(format!("{}.png", stages[stage].0)),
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
                        stages[stage].0,
                        frames.len(),
                        frames[frames.len() / 2],
                        frames[frames.len() * 99 / 100],
                    );
                    frames.clear();
                    stage += 1;
                    entered = false;
                    if stage == stages.len() {
                        return close(Ok(()));
                    }
                }
                if !entered {
                    entered = true;
                    if let Err(e) = enter(stages[stage].0, &mut app, ctx, audio) {
                        return close(Err(e));
                    }
                    ctx.input_mut(|input| input.events.clear());
                }
                let begin = Instant::now();
                app.volume_frame(ctx, audio);
                app.spawn_frame(ctx, audio, &live::Slot::default());
                app.volume_after(ctx, audio);
                frames.push(begin.elapsed().as_secs_f32() * 1000.);
                if !waiting
                    && since.elapsed() >= Duration::from_millis(stages[stage].1)
                    && (ctx.screen_rect().size() * ctx.pixels_per_point()).round() == viewport
                {
                    ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
                    waiting = true;
                    asked = Instant::now();
                } else if waiting && asked.elapsed().as_secs() >= 3 {
                    // Lost while the window was hidden or resized.
                    ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
                    asked = Instant::now();
                }
            },
            Some(only_ours),
        )?;
        drop(temp);
        rx.try_recv().map_err(|_| "Missing capture result")?
    }
}

/// Mouse events to come, one per frame.
type Hand = std::collections::VecDeque<Event>;

fn hand() -> egui::Id {
    egui::Id::new("capture-hand")
}

fn only_ours(ctx: &egui::Context, raw: &mut egui::RawInput) {
    let pointer = |e: &Event| {
        matches!(
            e,
            Event::PointerMoved(_) | Event::PointerButton { .. } | Event::PointerGone
        )
    };
    raw.events.retain(|e| !pointer(e));
    let next =
        |d: &mut egui::util::IdTypeMap| d.get_temp_mut_or_default::<Hand>(hand()).pop_front();
    if ctx.data(|d| d.get_temp::<Hand>(hand()).is_some()) {
        raw.events.extend(ctx.data_mut(next));
    }
}

/// Leaves the pointer somewhere.
pub(super) fn point(ctx: &egui::Context, pos: egui::Pos2) {
    ctx.data_mut(|d| {
        let hand = d.get_temp_mut_or_default::<Hand>(hand());
        hand.push_back(Event::PointerMoved(pos));
    });
}

/// Clicks over the next frames, like a real mouse.
pub(super) fn click(ctx: &egui::Context, pos: egui::Pos2, button: egui::PointerButton) {
    let event = |pressed| Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Modifiers::NONE,
    };
    mouse(ctx, [Event::PointerMoved(pos), event(true), event(false)]);
}

/// Any other gesture, one event per frame.
pub(super) fn mouse(ctx: &egui::Context, events: impl IntoIterator<Item = Event>) {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Hand>(hand()).extend(events));
}

/// One frame with these events.
pub(super) fn send(app: &mut App, ctx: &egui::Context, audio: &Shared, events: Vec<Event>) {
    let modifiers = events.iter().find_map(|event| match event {
        Event::Key { modifiers, .. } => Some(*modifiers),
        _ => None,
    });
    ctx.input_mut(|input| {
        input.modifiers = modifiers.unwrap_or_default();
        input.events = events;
    });
    app.volume_frame(ctx, audio);
    app.spawn_frame(ctx, audio, &live::Slot::default());
    ctx.input_mut(|input| {
        input.modifiers = Modifiers::NONE;
        input.events.clear();
    });
}

pub(super) fn press(key: Key, modifiers: Modifiers) -> Vec<Event> {
    vec![Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }]
}
