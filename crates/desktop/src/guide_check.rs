//! Capture the guides: each step of the menu, then the other screens.
use super::screen_check::{press, send, Check, Stage};
use egui::{Key, Modifiers};
use ritsu_contracts::{guide::Style, Action, QueueAction};
use std::path::PathBuf;

const STAGES: [Stage; 26] = [
    ("home-1", 5000),
    ("home-2", 700),
    ("home-3", 700),
    ("home-4", 700),
    ("home-last", 700),
    ("select-1", 2500),
    ("select-2", 700),
    ("select-3", 700),
    ("select-4", 700),
    ("select-5", 700),
    ("select-6", 700),
    ("select-all", 1200),
    ("select-try", 1200),
    ("queue-all", 1200),
    ("mods-all", 1800),
    ("mods-1", 1200),
    ("settings-all", 1500),
    ("settings-1", 1200),
    ("settings-lines", 1500),
    ("library-all", 1500),
    ("library-1", 1200),
    ("get-all", 2500),
    ("profile-all", 2500),
    ("profile-1", 1200),
    ("launch-all", 3000),
    ("launch-last", 1500),
];

pub(super) fn run(root: PathBuf, out: PathBuf) -> Result<(), String> {
    let mut check = Check::new(root, out)?;
    check
        .app
        .start_guides(check.temp.path().join("guides.json"));
    let plays = super::profile_check::book(&check.app, 400, 0);
    let plays = serde_json::to_vec(&plays).map_err(|e| e.to_string())?;
    let file = super::profiles::HISTORY;
    super::atomic(&check.app.lib.dir.join(file), &plays)?;
    check.app.init_profiles();
    let staged = super::library_check::staged(&check.app, &check.songs);
    check.app.discover.staged = Some(staged);
    check.app.ui.open_menu();
    check.run(&STAGES, move |stage, app, ctx, audio| {
        let key = |app: &mut super::App, key| {
            send(app, ctx, audio, press(key, Modifiers::NONE));
        };
        // F7 closes the guide that is open, then shows this one.
        let again = |app: &mut super::App, style| {
            app.settings.guides.style = style;
            key(app, Key::Escape);
            send(app, ctx, audio, vec![]);
            send(app, ctx, audio, press(Key::F7, Modifiers::NONE));
        };
        match stage {
            "home-1" => super::settings::apply(&app.settings, &mut audio.lock().unwrap()),
            "home-2" | "home-3" | "home-4" | "home-last" | "select-2" | "select-3" | "select-4"
            | "select-5" | "select-6" => key(app, Key::ArrowRight),
            "select-1" => {
                key(app, Key::Escape);
                app.ui.reveal_map();
            }
            "select-all" => again(app, Style::All),
            "select-try" => again(app, Style::Try),
            "queue-all" => {
                send(app, ctx, audio, press(Key::F7, Modifiers::NONE));
                app.settings.guides.style = Style::All;
                app.queue_command(QueueAction::Add, &mut audio.lock().unwrap())?;
                app.ui.open_queue();
            }
            "mods-all" => {
                key(app, Key::Escape);
                app.ui.close_queue();
                app.ui.open_mods();
            }
            "mods-1" => again(app, Style::Steps),
            "settings-all" => {
                key(app, Key::Escape);
                app.settings.guides.style = Style::All;
                app.ui.reveal_map();
                app.ui.open_settings(&app.settings);
            }
            "settings-1" => again(app, Style::Steps),
            "settings-lines" => {
                key(app, Key::Escape);
                app.ui
                    .open_setting(ctx, &app.settings, "screens", "guide_style");
            }
            "library-all" => {
                key(app, Key::Escape);
                key(app, Key::Escape);
                app.settings.guides.style = Style::All;
                app.ui.open_library();
            }
            "library-1" => again(app, Style::Steps),
            "get-all" => {
                key(app, Key::Escape);
                app.settings.guides.style = Style::All;
                app.ui.open_catalogue();
            }
            "profile-all" => {
                key(app, Key::Escape);
                app.settings.guides.style = Style::All;
                app.ui.open_profile(None);
            }
            "profile-1" => again(app, Style::Steps),
            "launch-all" => {
                app.ui.reveal_map();
                key(app, Key::Escape);
                key(app, Key::Escape);
                send(app, ctx, audio, vec![]);
                app.settings.guides.style = Style::All;
                app.command(Action::Play, &mut audio.lock().unwrap())?;
            }
            "launch-last" => {
                again(app, Style::Steps);
                for _ in 0..3 {
                    send(app, ctx, audio, press(Key::ArrowRight, Modifiers::NONE));
                }
            }
            _ => {}
        }
        app.sync_queue();
        Ok(())
    })
}
