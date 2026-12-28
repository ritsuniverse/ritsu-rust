//! Capture the main menu: its buttons, both layouts, the way out and the way to
//! Song Select, then a profile without any beatmap.
use super::{
    screen_check::{press, send, Check, Stage},
    settings, App,
};
use egui::{Key, Modifiers};
use ritsu_contracts::{mods, profiles::PlayConfig, QueueAction};
use std::path::PathBuf;

const STAGES: [Stage; 11] = [
    ("closed", 6000),
    ("menu", 1200),
    ("create", 1000),
    ("stacked", 1000),
    ("stacked-create", 1000),
    ("exit", 900),
    ("leaving", 180),
    ("arrived", 900),
    ("empty", 1500),
    ("empty-closed", 1200),
    ("edit", 1200),
];

pub(super) fn run(root: PathBuf, out: PathBuf) -> Result<(), String> {
    let mut check = Check::new(root, out)?;
    let app = &mut check.app;
    let &[_, last, ref queue @ ..] = check.songs.as_slice() else {
        return Err("Not enough readable lazer beatmaps".into());
    };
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
    app.ui.home();
    // Only the bundled beatmaps.
    let mut newcomer = Some(App::new(check.temp.path().join("two"), None)?);
    let language = check.language.clone();
    check.run(&STAGES, move |stage, app, ctx, audio| {
        // From Create: back to the first buttons, the logo, then the question.
        let keys: &[Key] = match stage {
            "closed" => {
                let mut audio = audio.lock().unwrap();
                settings::apply(&app.settings, &mut audio);
                let rows = waiting_list.take().unwrap_or_default();
                app.queue_command(QueueAction::AddMany(rows), &mut audio)?;
                &[]
            }
            "menu" => &[Key::P],
            "create" | "stacked-create" => &[Key::C],
            "stacked" => {
                app.settings.menu_stacked = true;
                &[Key::Escape]
            }
            "exit" => {
                app.settings.menu_stacked = false;
                app.settings.exit_hold_ms = 0;
                app.ui.home();
                &[Key::Escape; 3]
            }
            "leaving" => &[Key::Escape, Key::P, Key::P],
            "empty" => {
                *app = newcomer.take().unwrap();
                app.settings.master = 0.;
                app.settings.language.clone_from(&language);
                app.ui.open_menu();
                &[]
            }
            "empty-closed" => &[Key::Escape],
            "edit" => {
                app.ui.open_menu();
                app.ui.edit_screen(&app.settings, None);
                &[]
            }
            _ => &[],
        };
        for &key in keys {
            send(app, ctx, audio, press(key, Modifiers::NONE));
        }
        Ok(())
    })
}
