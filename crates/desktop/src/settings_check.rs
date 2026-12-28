//! Capture the settings: each category, the search, the keys, the workshop.
use super::screen_check::{click, press, send, Check, Stage};
use egui::{Event, Id, Key, Modifiers, PointerButton};
use ritsu_contracts::Action;
use std::path::PathBuf;

const STAGES: [Stage; 40] = [
    ("general", 2500),
    ("library", 900),
    ("profiles", 900),
    ("profiles-rules", 900),
    ("twitch", 900),
    ("input", 900),
    ("tablet", 900),
    ("gameplay", 900),
    ("modes", 900),
    ("appearance", 900),
    ("skins-open", 900),
    ("skins-search", 900),
    ("screens", 900),
    ("screens-select", 1200),
    ("screens-mods", 1500),
    ("screens-menus", 1500),
    ("audio", 1500),
    ("graphics", 900),
    ("maintenance", 900),
    ("question", 900),
    ("debug", 900),
    ("search", 1200),
    ("changed", 1200),
    ("keys-button", 900),
    ("keys", 1200),
    ("keys-waiting", 900),
    ("keys-clash", 900),
    ("workshops", 900),
    ("interface", 1500),
    ("home", 1800),
    ("setup-welcome", 1200),
    ("setup-beatmaps", 900),
    ("setup-alone", 900),
    ("setup-import", 900),
    ("setup-look", 900),
    ("setup-skins", 900),
    ("setup-play", 900),
    ("sources", 1500),
    ("clients", 1500),
    ("clients-done", 600),
];

pub(super) fn run(root: PathBuf, out: PathBuf) -> Result<(), String> {
    let mut check = Check::new(root, out)?;
    let mut target = String::new();
    if let Some(dir) = check.app.lib.dir.parent() {
        for name in ["Relax", "Speed"] {
            let made = crate::preferences::create(dir, name, None)?;
            target = made
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into();
        }
    }
    check.app.init_profiles();
    check.app.ui.reveal_map();
    check.run(&STAGES, move |stage, app, ctx, audio| {
        let key = |key| press(key, Modifiers::NONE);
        let hit = |id: Id| -> Result<(), String> {
            let found = ctx.read_response(id).ok_or(format!("no {id:?}"))?;
            click(ctx, found.interact_rect.center(), PointerButton::Primary);
            Ok(())
        };
        let go = |app: &mut super::App, page: &str, key: &str| {
            let settings = app.settings.clone();
            app.ui.open_setting(ctx, &settings, page, key);
        };
        match stage {
            "general" => {
                super::settings::apply(&app.settings, &mut audio.lock().unwrap());
                app.ui.open_settings(&app.settings);
            }
            // Only for the pictures: no chat is opened.
            "profiles-rules" => {
                app.twitch.staged = true;
                let mut next = app.settings.clone();
                next.automatic_profile = true;
                next.twitch.enabled = true;
                next.twitch.channel = "some_channel".into();
                next.key_debounce = true;
                next.tablet.enabled = true;
                next.tablet.rotation = 8;
                next.trail = !next.trail;
                next.dim = 0.62;
                for (required, exact) in [(ritsu_contracts::mods::DT, false), (0, true)] {
                    next.profile_rules
                        .push(ritsu_contracts::profiles::SwitchRule {
                            target: target.clone(),
                            required,
                            exact,
                        });
                }
                app.command(Action::Settings(next), &mut audio.lock().unwrap())?;
                if let Some(error) = &app.error {
                    return Err(error.clone());
                }
                go(app, "profiles", "switching");
            }
            "tablet" => go(app, "input", "tablet"),
            "appearance" => {
                app.ui.select_settings_category(stage);
                // Invented too.
                let skin = |name: &str| ritsu_contracts::SkinChoice {
                    path: name.into(),
                    name: name.into(),
                    active: false,
                    pinned: name == "Aristia",
                    lazer: name.starts_with('W'),
                };
                let names = ["Aristia", "Cookiezi 32", "Seoul v9", "Vaxei", "WhiteCat"];
                app.ui.set_skin_choices(names.map(skin).into(), None);
            }
            "skins-open" => hit(Id::new(("set", "skin")))?,
            "skins-search" => send(app, ctx, audio, vec![Event::Text("ar".into())]),
            "screens-select" => hit(Id::new(("set-fold", "select")))?,
            "screens-mods" => hit(Id::new(("set-fold", "mods")))?,
            "screens-menus" => hit(Id::new(("set-fold", "menus")))?,
            "question" => hit(Id::new(("set", "grid_clear")))?,
            "search" => {
                let settings = app.settings.clone();
                app.ui.find_setting(&settings, "skip");
            }
            "changed" => {
                send(app, ctx, audio, key(Key::Escape));
                hit(Id::new("settings-changed"))?;
            }
            "keys-button" => go(app, "input", "keys"),
            "keys" => hit(Id::new("set-configure"))?,
            "keys-waiting" => hit(Id::new(("set-key", "Command(Music)".to_owned())))?,
            "keys-clash" => send(app, ctx, audio, press(Key::O, Modifiers::CTRL)),
            "workshops" => {
                // The conflict, then the keys.
                send(app, ctx, audio, key(Key::Escape));
                send(app, ctx, audio, key(Key::Escape));
                go(app, "appearance", "workshops");
            }
            "interface" => hit(Id::new(("set-workshop", "interface")))?,
            "home" => {
                send(app, ctx, audio, key(Key::Escape));
                send(app, ctx, audio, key(Key::Escape));
                app.ui.open_menu();
                send(app, ctx, audio, vec![]);
                go(app, "screens", "menu_buttons");
            }
            "setup-welcome" => {
                for _ in 0..2 {
                    send(app, ctx, audio, key(Key::Escape));
                }
                app.ui.first_run_setup(&app.settings);
            }
            "sources" => {
                send(app, ctx, audio, key(Key::Enter));
                // The linked folder, read as if it were another one.
                if let Some(root) = app.link.root.clone() {
                    use crate::sources::{gather, Known};
                    let empty = super::Library::new(app.lib.dir.clone());
                    let whole = app.lib.pager.as_ref().map(|p| p.total());
                    let whole = whole.unwrap_or(app.lib.files.len());
                    for (known, new) in [(&empty, true), (&app.lib, false)] {
                        let known = Known::new(known);
                        let found = gather(&app.lib.dir, std::slice::from_ref(&root), known, &[])?;
                        let state = &found.states[0];
                        eprintln!("sources {whole} {} {}", state.maps, state.twins);
                        if state.error.is_some() || (state.maps > 0) != new {
                            return Err(format!("{state:?}"));
                        }
                    }
                }
                // Invented too.
                let songs = |name: &str, maps, twins, error| ritsu_contracts::Source {
                    path: PathBuf::from(name),
                    maps,
                    twins,
                    error,
                    ..Default::default()
                };
                app.sources = vec![
                    songs("D:/osu!/Songs", 12_480, 312, None),
                    songs("E:/Old/osu", 0, 0, Some("source.gone")),
                ];
                app.lib.merged = true;
                app.ui.open_settings(&app.settings);
                app.ui.manage_sources();
            }
            "clients" => {
                send(app, ctx, audio, key(Key::Escape));
                app.ui.open_settings(&app.settings);
                app.ui.import_clients();
            }
            // Invented: the real ones hold the folders of the player.
            "clients-done" => {
                use ritsu_contracts::clients::{Found, State, Told};
                let found = |name: &str, path: &str| Found {
                    name: name.into(),
                    path: path.into(),
                };
                app.ui.set_clients(State {
                    clients: vec![
                        found("osu!lazer", "D:/Games/osu"),
                        found("Torii", "D:/Games/osu"),
                        found("Ritsu C#", "D:/Games/ritsu"),
                        found("osu!stable", "D:/Games/osu!"),
                    ],
                    told: Some(Told::Collections {
                        made: 3,
                        maps: 544,
                        missing: 12,
                    }),
                    can_undo: true,
                    ..Default::default()
                });
            }
            // As if nothing was linked.
            "setup-alone" => {
                let root = app.link.root.take();
                let trial = app.trial_link.take();
                send(app, ctx, audio, key(Key::Enter));
                app.link.root = root;
                app.trial_link = trial;
            }
            "setup-import" => {
                send(app, ctx, audio, key(Key::Escape));
                send(app, ctx, audio, key(Key::Enter));
            }
            page if page.starts_with("setup-") => {
                send(app, ctx, audio, key(Key::Enter));
            }
            page => {
                if stage == "maintenance" {
                    send(app, ctx, audio, vec![Event::PointerGone]);
                }
                app.ui.select_settings_category(page);
            }
        }
        Ok(())
    })
}
