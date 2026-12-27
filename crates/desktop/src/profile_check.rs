//! Capture the profile page with made-up plays on real beatmaps, in a
//! temporary folder. No profile of the player is read.
use super::screen_check::{click, press, send, Check, Stage};
use super::{atomic, preferences, profiles, App};
use egui::{Context, Id, Key, Modifiers, PointerButton, Pos2};
use ritsu_contracts::{
    mods,
    profiles::{
        page::{Ask, Death, Layout, Look, Rule, Section, Sheet},
        Book, Play,
    },
    Stats,
};
use std::path::PathBuf;

const STAGES: [Stage; 20] = [
    ("page", 4500),
    ("flags", 900),
    ("scores", 1800),
    ("mastery", 1500),
    ("goals", 1500),
    ("history", 1500),
    ("ranking", 2200),
    ("menu", 900),
    ("drawer", 1000),
    ("rules", 1000),
    ("kinds", 1000),
    ("speedrun", 900),
    ("progress", 1800),
    ("card", 1800),
    ("journal", 1800),
    ("days", 1500),
    ("toasts", 900),
    ("notices", 900),
    ("sudden", 4000),
    ("coloured", 1800),
];

/// From 0 to 1, the same at each capture.
fn chance(seed: usize) -> f64 {
    let x = (seed as f64 * 12.9898).sin() * 43758.5453;
    x - x.floor()
}

pub(super) fn book(app: &App, plays: usize, seed: usize) -> Book {
    let now = std::time::SystemTime::now();
    let now = now.duration_since(std::time::UNIX_EPOCH);
    let now = now.unwrap_or_default().as_secs();
    let maps = app.lib.maps.len().min(600);
    let play = |n: usize| {
        let r = |k: usize| chance(seed * 977 + n * 31 + k);
        let row = (r(0) * maps as f64) as usize * 7 % maps;
        let info = &app.lib.maps[row];
        let source = app.lib.files[row].file_name().unwrap_or_default();
        let source = source.to_string_lossy().into_owned();
        let known = app.lib.ids[row].clone();
        let accuracy = 100. - 9. * r(1) * r(2);
        let misses = if accuracy > 99. {
            0
        } else {
            (r(3) * 9.) as u32
        };
        let stars = info.difficulty.as_ref().map_or(4., |d| d.stars);
        let grown = 0.55 + 0.45 * n as f64 / plays as f64;
        let count = info.count.max(50) as u32;
        let sets = [
            0,
            0,
            mods::HD,
            mods::HR,
            mods::DT,
            mods::HD | mods::DT,
            mods::HD | mods::HR,
        ];
        // More and more plays, and days without any.
        let ago = 360. * (1. - (n as f64 / plays as f64).powf(0.7));
        let day = ago.floor() as u64;
        Play {
            map: if known.is_empty() {
                blake3::hash(source.as_bytes()).to_hex().to_string()
            } else {
                known
            },
            source,
            title: format!("{} - {} [{}]", info.artist, info.title, info.version),
            set: Some(format!("{}{}", info.artist, info.title)),
            map_status: Some(1),
            score: 200_000 + (accuracy * 8000. * (0.7 + 0.3 * r(4))) as u64,
            accuracy,
            misses,
            combo: count - misses * 20.min(count / 12),
            mods: sets[(r(5) * sets.len() as f64) as usize],
            pp: Some((stars * 38. * grown * (accuracy / 100.).powi(6)).max(4.)),
            unix_seconds: now.saturating_sub(day * 86_400 + (r(6) * 30_000.) as u64 + 60),
            stats: Some(Stats {
                n300: count - misses - 9,
                n100: 7,
                n50: 2,
                misses,
                ..Default::default()
            }),
            ..Default::default()
        }
    };
    Book {
        plays: (0..plays).map(play).collect(),
        country: ["FR", "BE", "DE", ""][seed % 4].into(),
        ..Default::default()
    }
}

fn place(ctx: &Context, id: Id) -> Result<Pos2, String> {
    let found = ctx.read_response(id);
    let found = found.ok_or_else(|| format!("{id:?} is not on the screen"))?;
    Ok(found.interact_rect.center())
}

pub(super) fn run(root: PathBuf, out: PathBuf) -> Result<(), String> {
    let mut check = Check::new(root, out)?;
    let profiles = check.temp.path().to_owned();
    let app = &mut check.app;
    let write = |dir: &std::path::Path, book: &Book| {
        let bytes = serde_json::to_vec(book).map_err(|e| e.to_string())?;
        atomic(&dir.join(profiles::HISTORY), &bytes)
    };
    write(&app.lib.dir, &book(app, 640, 0))?;
    for (name, plays, seed, sheet) in [
        ("Tablet", 260, 1, Sheet::default()),
        (
            "HR only",
            90,
            2,
            Sheet {
                rule: Rule::Only,
                mods: mods::HR,
                colour: Some([0x7f, 0xd6, 0x6b]),
                ..Default::default()
            },
        ),
        (
            "SD Profile 3",
            34,
            3,
            Sheet {
                death: Death::Sudden,
                ..Default::default()
            },
        ),
    ] {
        let dir = preferences::create(&profiles, name, None)?;
        write(&dir, &book(app, plays, seed))?;
        super::page::save_sheet(&dir, &sheet)?;
    }
    // The cover of a beatmap makes a banner like any other picture.
    let covers: Vec<_> = check
        .songs
        .iter()
        .filter_map(|&i| app.lib.covers[i].clone())
        .collect();
    for path in covers {
        let kept = ritsu_contracts::profiles::page::Banner::Choose(path);
        if app.keep_banner(kept).is_ok() {
            break;
        }
    }
    app.init_profiles();
    app.ui.reveal_map();
    check.run(&STAGES, move |stage, app, ctx, audio| {
        let look = |app: &mut App, layout| {
            app.settings.profile = Look {
                layout,
                ..Default::default()
            };
        };
        match stage {
            "page" => {
                super::settings::apply(&app.settings, &mut audio.lock().unwrap());
                app.ui.open_profile(None);
            }
            "scores" => {
                send(app, ctx, audio, press(Key::Escape, Modifiers::NONE));
                app.ui.open_profile(Some(Section::Scores));
            }
            "mastery" => app.ui.open_profile(Some(Section::Mastery)),
            "goals" => app.ui.open_profile(Some(Section::Goals)),
            "flags" => {
                let at = place(ctx, Id::new("profile-flag"))?;
                click(ctx, at, PointerButton::Primary);
            }
            "history" => {
                send(app, ctx, audio, press(Key::Escape, Modifiers::NONE));
                app.ui.open_profile(Some(Section::History));
            }
            "ranking" => app.ui.open_profile(Some(Section::Ranking)),
            "menu" => {
                let at = place(ctx, Id::new("profile-rival").with(preferences::FIRST))?;
                click(ctx, at, PointerButton::Secondary);
            }
            "drawer" => {
                send(app, ctx, audio, press(Key::Escape, Modifiers::NONE));
                click(
                    ctx,
                    place(ctx, Id::new("profile-settings"))?,
                    PointerButton::Primary,
                );
            }
            "rules" => {
                let sheet = Sheet {
                    rule: Rule::Block,
                    mods: mods::DT,
                    ..Default::default()
                };
                let mut audio = audio.lock().unwrap();
                app.page_ask(Ask::Sheet(sheet), &mut audio)?;
                app.ui.open_profile_rules();
            }
            "kinds" => {
                let sheet = Ask::Sheet(Sheet::default());
                app.page_ask(sheet, &mut audio.lock().unwrap())?;
                send(app, ctx, audio, press(Key::Escape, Modifiers::NONE));
                click(
                    ctx,
                    place(ctx, Id::new("profile-new"))?,
                    PointerButton::Primary,
                );
            }
            "speedrun" => {
                send(app, ctx, audio, press(Key::Escape, Modifiers::NONE));
                app.ui.open_speedrun();
            }
            "progress" => {
                send(app, ctx, audio, press(Key::Escape, Modifiers::NONE));
                look(app, Layout::Progress);
                app.ui.open_profile(None);
            }
            "card" => look(app, Layout::Card),
            "journal" => look(app, Layout::Journal),
            "days" => {
                send(app, ctx, audio, press(Key::PageDown, Modifiers::NONE));
            }
            "toasts" => {
                let advice = ritsu_contracts::profiles::advice::Advice { ms: -6, offset: -6 };
                app.ui.advise_offset(advice);
            }
            "notices" => send(app, ctx, audio, press(Key::N, Modifiers::CTRL)),
            "sudden" => {
                send(app, ctx, audio, press(Key::Escape, Modifiers::NONE));
                look(app, Layout::Page);
                let id = app.ui.profile_cards().iter();
                let id = id.filter(|card| card.sheet.death != Death::Never);
                let id = id.map(|card| card.id.clone()).next();
                let id = id.ok_or("no such profile")?;
                let language = app.settings.language.clone();
                let root = app.link.root.clone().ok_or("no library")?;
                let switch = ritsu_contracts::LocalAction::Switch(id);
                app.local_action(switch, &mut audio.lock().unwrap())?;
                app.lib = super::lazer::load(app.lib.dir.clone(), &root)?;
                app.link.root = Some(root);
                app.link.revision += 1;
                app.settings.language = language;
                app.settings.master = 0.;
                super::settings::apply(&app.settings, &mut audio.lock().unwrap());
                app.ui.open_profile(None);
            }
            "coloured" => {
                app.settings.profile.coloured = true;
                app.ui.open_profile(Some(Section::Changes));
            }
            _ => {}
        }
        Ok(())
    })
}
