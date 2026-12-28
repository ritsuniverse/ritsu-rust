//! Capture the top bar and everything it opens. Nothing goes over the network:
//! the download on its way is only a sleeping thread.
use super::{
    screen_check::{press, send, Check, Stage},
    settings,
};
use egui::{Key, Modifiers};
use ritsu_contracts::catalogue::{Download, Source};
use std::path::PathBuf;

const STAGES: [Stage; 10] = [
    ("home", 6000),
    ("music", 1200),
    ("playlist", 1500),
    ("volume", 300),
    ("select", 2500),
    ("meters", 700),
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
        into: None,
    }
}

/// The master is muted whenever these are not zero: captures stay silent.
fn levels(app: &mut super::App, volumes: ritsu_client::Volumes) {
    for (meter, value) in ritsu_contracts::volume::Meter::ALL.into_iter().zip(volumes) {
        *app.settings.volume_mut(meter) = value;
    }
}

pub(super) fn run(root: PathBuf, out: PathBuf) -> Result<(), String> {
    let mut check = Check::new(root, out)?;
    check.app.init_profiles();
    check.app.ui.open_menu();
    check.run(&STAGES, |stage, app, ctx, audio| {
        let key =
            |app: &mut super::App, key, modifiers| send(app, ctx, audio, press(key, modifiers));
        match stage {
            "home" => settings::apply(&app.settings, &mut audio.lock().unwrap()),
            "music" => key(app, Key::F6, Modifiers::NONE),
            "playlist" => app.settings.bar.playlist = true,
            "volume" => {
                key(app, Key::Escape, Modifiers::NONE);
                key(app, Key::F4, Modifiers::CTRL);
                levels(app, [0.62, 0.8, 1., 0.45]);
            }
            "select" => {
                levels(app, [0.; 4]);
                key(app, Key::F4, Modifiers::CTRL);
                app.ui.reveal_map();
            }
            "meters" => {
                key(app, Key::F4, Modifiers::CTRL);
                key(app, Key::ArrowRight, Modifiers::ALT);
                levels(app, [1., 0.8, 0.6, 0.]);
            }
            "toasts" => {
                levels(app, [0.; 4]);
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
            "notices" => key(app, Key::N, Modifiers::CTRL),
            "profiles" => {
                key(app, Key::Escape, Modifiers::NONE);
                ritsu_client::open_profiles(ctx);
            }
            "catalogue" => {
                key(app, Key::Escape, Modifiers::NONE);
                key(app, Key::B, Modifiers::CTRL);
            }
            _ => {}
        }
        Ok(())
    })
}
