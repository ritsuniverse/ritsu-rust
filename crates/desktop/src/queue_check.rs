//! Capture the play queue over Song Select and the main menu.
use super::screen_check::{click, mouse, point, press, send, Check, Stage};
use egui::{Event, Id, Key, Modifiers, PointerButton, Pos2};
use ritsu_contracts::{profiles::PlayConfig, twitch, QueueAction};
use std::path::PathBuf;

const STAGES: [Stage; 13] = [
    ("empty", 5000),
    ("twitch-off", 700),
    ("filled", 1500),
    ("over", 900),
    ("drag", 900),
    ("dropped", 700),
    ("menu", 900),
    ("requests", 1200),
    ("running", 900),
    ("saved", 900),
    ("naming", 900),
    ("home", 1500),
    ("home-empty", 900),
];

/// Where a control was with the last frame.
fn place(ctx: &egui::Context, id: impl std::hash::Hash) -> Result<Pos2, String> {
    let found = ctx.read_response(Id::new(id));
    let rect = found.ok_or("a control of the queue is not on the screen")?;
    Ok(rect.interact_rect.center())
}

fn request(id: u64, viewer: &str, row: Option<usize>, resolving: bool) -> twitch::Request {
    twitch::Request {
        id,
        viewer: viewer.into(),
        title: format!("Beatmap #{}", 2_480_000 + id),
        row,
        link: String::new(),
        resolving,
    }
}

pub(super) fn run(root: PathBuf, out: PathBuf) -> Result<(), String> {
    let mut check = Check::new(root, out)?;
    check.app.init_profiles();
    check.app.ui.reveal_map();
    let songs = check.songs.clone();
    let song = move |i: usize| songs[i % songs.len()];
    check.app.selected = song(1);
    check.run(&STAGES, move |stage, app, ctx, audio| {
        let escape = || press(Key::Escape, Modifiers::NONE);
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let queue =
            |app: &mut super::App, command| app.queue_command(command, &mut audio.lock().unwrap());
        match stage {
            "empty" => {
                super::settings::apply(&app.settings, &mut audio.lock().unwrap());
                app.ui.open_queue();
            }
            // Only for the pictures: nothing is saved and no chat is opened.
            "twitch-off" => {
                app.twitch.staged = true;
                app.settings.twitch.channel = "some_channel".into();
            }
            "filled" => {
                use ritsu_contracts::mods::{DT, HD, HR};
                for (mods, rows) in [
                    (HD | DT, vec![2, 5]),
                    (0, vec![1, 7, 9]),
                    (HD | HR, vec![11, 13, 4]),
                ] {
                    app.config = PlayConfig::standard(mods);
                    let rows = rows.into_iter().map(&song).collect();
                    queue(app, QueueAction::AddMany(rows))?;
                }
                app.config = PlayConfig::standard(HD);
                app.queue.credit(&app.lib, song(5), "mochi_tan".into());
                queue(app, QueueAction::Save("Evening".into()))?;
            }
            "over" => point(ctx, place(ctx, ("queue-row", 1usize))?),
            "drag" => {
                let at = place(ctx, ("queue-row", 1usize))?;
                let last = place(ctx, ("queue-row", 3usize))?;
                let to = |part: f32| at + (last - at) * part - egui::vec2(0., 12.);
                let moves = [0.1, 0.5, 1.].map(|part| Event::PointerMoved(to(part)));
                mouse(ctx, [button(at, true)].into_iter().chain(moves));
            }
            "dropped" => {
                let at = ctx.input(|i| i.pointer.latest_pos()).unwrap_or_default();
                mouse(ctx, [button(at, false)]);
            }
            "menu" => {
                let at = place(ctx, ("queue-row", 2usize))?;
                click(ctx, at, PointerButton::Secondary);
            }
            "requests" => {
                send(app, ctx, audio, escape());
                app.settings.twitch.enabled = true;
                app.ui.twitch_status(twitch::Status {
                    state: twitch::State::Connected,
                    connection: "Connected · #channel".into(),
                    requests: vec![
                        request(1, "mochi_tan", Some(song(3)), false),
                        request(2, "lateralus7", None, false),
                        request(3, "pixelfern", None, true),
                    ],
                });
            }
            "running" => {
                app.settings.twitch.enabled = false;
                app.ui.twitch_status(twitch::Status::default());
                app.queue.run_for_check();
            }
            "saved" => click(ctx, place(ctx, "queue-saved")?, PointerButton::Primary),
            "naming" => {
                send(app, ctx, audio, press(Key::ArrowDown, Modifiers::NONE));
                send(app, ctx, audio, press(Key::Enter, Modifiers::NONE));
                send(app, ctx, audio, vec![]);
                send(app, ctx, audio, vec![Event::Text("evening".into())]);
            }
            "home" => {
                send(app, ctx, audio, escape());
                send(app, ctx, audio, escape());
                app.ui.open_menu();
                send(app, ctx, audio, vec![]);
                app.ui.open_queue();
            }
            "home-empty" => queue(app, QueueAction::Clear)?,
            _ => {}
        }
        app.sync_queue();
        Ok(())
    })
}
