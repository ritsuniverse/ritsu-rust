//! Capture the top bar and everything it opens. Nothing goes over the network:
//! the download on its way is only a sleeping thread.
use super::{
    screen_check::{press, send, Check, Stage},
    settings,
};
use egui::{Key, Modifiers};
use ritsu_contracts::catalogue::{Download, Source};
use std::path::PathBuf;

const STAGES: [Stage; 9] = [
    ("home", 6000),
    ("music", 1200),
    ("playlist", 1500),
    ("volume", 300),
    ("select", 2500),
    ("toasts", 900),
    ("notices", 900),
    ("profiles", 700),
    ("catalogue", 1000),
];

fn set(id: u64, title: &str) -> Download {
    Download {
        source: Source::Auto,
        id,
        video: false,
        title: title.into(),
    }
}

pub(super) fn run(root: PathBuf, out: PathBuf) -> Result<(), String> {
    let mut check = Check::new(root, out)?;
    check.app.init_profiles();
    check.app.ui.open_menu();
    check.run(&STAGES, |stage, app, ctx, audio| {
        let mut key = |key, modifiers| send(app, ctx, audio, press(key, modifiers));
        match stage {
            "home" => settings::apply(&app.settings, &mut audio.lock().unwrap()),
            "music" => key(Key::F6, Modifiers::NONE),
            "playlist" => app.settings.bar.playlist = true,
            "volume" => {
                key(Key::Escape, Modifiers::NONE);
                key(Key::F4, Modifiers::CTRL);
            }
            "select" => {
                key(Key::F4, Modifiers::CTRL);
                app.ui.reveal_map();
            }
            "toasts" => {
                let ready = [("a", "Kaleido Rain"), ("b", "Petal Protocol")];
                let ready = ready.map(|(id, title)| (id.into(), title.into()));
                app.ui.library_ready(ready.into());
                app.ui.download(vec![set(1, "Neon Aquifer")]);
                app.ui.next_download(false);
                app.ui.catalogue_result(Err("HTTP 500".into()));
                app.ui.set_download(false, 0.);
                app.ui
                    .download(vec![set(2, "Glass Harbor"), set(3, "Ink Runner")]);
                app.ui.next_download(false);
                app.sleep_as_download(0.4);
            }
            "notices" => key(Key::N, Modifiers::CTRL),
            "profiles" => {
                key(Key::Escape, Modifiers::NONE);
                ritsu_client::open_profiles(ctx);
            }
            "catalogue" => {
                key(Key::Escape, Modifiers::NONE);
                key(Key::B, Modifiers::CTRL);
            }
            _ => {}
        }
        Ok(())
    })
}
