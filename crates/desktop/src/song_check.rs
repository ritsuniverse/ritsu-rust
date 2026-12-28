//! Capture Song Select over a real library, with scores made up. A number after
//! the language repeats the library that many times, to try a very large one.
use super::{
    screen_check::{click, press, send, Check, Stage},
    settings, App,
};
use egui::{Event, Key, Modifiers, PointerButton};
use ritsu_contracts::{
    mods,
    profiles::{Book, Play, PlayConfig, Ruleset},
    song_select::{Changes, Look, Panels, ScoreSort, StatsView, Titles},
    Action,
};
use std::path::PathBuf;

const STAGES: [Stage; 22] = [
    ("select", 5000),
    ("closed", 900),
    ("keep", 900),
    ("details", 900),
    ("details-end", 700),
    ("classic", 1200),
    ("list", 700),
    ("grouped", 1200),
    ("panel", 900),
    ("border", 900),
    ("advanced", 1000),
    ("nomods", 1200),
    ("menu", 700),
    ("options", 700),
    ("order", 800),
    ("search", 3000),
    ("history", 900),
    ("score", 900),
    ("performance", 1500),
    ("taiko", 3500),
    ("mania", 3500),
    ("catch", 3500),
];

fn scores(app: &mut App, row: usize) -> Result<(), String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
    let played = [
        mods::HD | mods::DT,
        0,
        mods::HR,
        mods::HD,
        mods::DT,
        0,
        mods::HD | mods::HR,
        0,
        mods::FL,
        0,
    ];
    let plays = played.iter().enumerate().map(|(n, &bits)| Play {
        map: app.lib.ids[row].clone(),
        title: app.lib.maps[row].title.clone(),
        score: 981_240 - n as u64 * 71_310,
        mods: bits,
        accuracy: 99.42 - n as f64 * 1.37,
        combo: 812 - n as u32 * 61,
        misses: (n * n) as u32,
        pp: Some(312. - n as f64 * 27.),
        unix_seconds: now - (n as u64 * n as u64) * 9_000 - 60,
        ..Default::default()
    });
    let book = Book {
        plays: plays.collect(),
        ..Default::default()
    };
    app.ui.set_profile_book(book);
    Ok(())
}

/// Only what the list shows is repeated: the first rows are the real ones.
fn repeat(lib: &mut crate::library::Library, times: usize) {
    let own = lib.maps.len();
    for copy in 1..times {
        for i in 0..own {
            let mut map = lib.maps[i].clone();
            let set = map.catalogue.set_id.unwrap_or_default();
            map.catalogue.set_id = Some(format!("{set}-{copy}"));
            lib.maps.push(map);
            lib.covers.push(lib.covers[i].clone());
            lib.files
                .push(lib.files.get(i).cloned().unwrap_or_default());
            lib.ids.push(format!("{}-{copy}", lib.ids[i]));
        }
    }
}

pub(super) fn run(root: PathBuf, out: PathBuf) -> Result<(), String> {
    let mut check = Check::new(root, out)?;
    if let Some(times) = std::env::args().nth(7).and_then(|n| n.parse().ok()) {
        repeat(&mut check.app.lib, std::cmp::min(times, 100));
    }
    check.app.init_profiles();
    check.app.ui.reveal_map();
    let row = check.songs[1];
    check.app.selected = row;
    scores(&mut check.app, row)?;
    println!("         {} difficulties", check.app.lib.maps.len());
    check.run(&STAGES, move |stage, app, ctx, audio| {
        let look = Look::default();
        app.settings.song_select = match stage {
            "closed" => Look {
                open: false,
                ..look
            },
            "keep" => Look {
                stats: StatsView::Keep,
                changes: Changes::Difference,
                ..look
            },
            "classic" | "list" | "grouped" => Look {
                panels: Panels::Classic,
                sort: ScoreSort::Pp,
                ..look
            },
            "panel" => Look {
                titles: Titles::Panel,
                changes: Changes::Colour,
                reversed: true,
                ..look
            },
            "advanced" | "mania" => Look {
                advanced: true,
                ..look
            },
            "border" => Look {
                titles: Titles::Border,
                same_mods: true,
                ..look
            },
            _ => look,
        };
        let fast = PlayConfig::standard(mods::HD | mods::DT);
        app.config = if stage == "nomods" {
            PlayConfig::standard(0)
        } else {
            fast
        };
        let screen = ctx.screen_rect();
        let at = |x: f32, y: f32| screen.min + screen.size() * egui::vec2(x, y);
        let escape = || press(Key::Escape, Modifiers::NONE);
        match stage {
            "select" => settings::apply(&app.settings, &mut audio.lock().unwrap()),
            "details" => app.ui.show_details(true),
            "details-end" => {
                let wheel = Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::vec2(0., -30.),
                    modifiers: Modifiers::NONE,
                };
                let pos = at(0.2, 0.75);
                send(app, ctx, audio, vec![Event::PointerMoved(pos), wheel]);
            }
            "classic" => app.ui.show_details(false),
            "list" => click(ctx, at(0.785, 0.166), PointerButton::Primary),
            // Its fourth entry.
            "grouped" => click(ctx, at(0.785, 0.32), PointerButton::Primary),
            "menu" => click(ctx, at(0.8, 0.6), PointerButton::Secondary),
            "options" => {
                send(app, ctx, audio, escape());
                send(app, ctx, audio, press(Key::F3, Modifiers::NONE));
            }
            "search" => {
                send(app, ctx, audio, escape());
                send(app, ctx, audio, press(Key::F, Modifiers::CTRL));
                send(app, ctx, audio, vec![Event::Text("stars>4".into())]);
            }
            "order" => {
                send(app, ctx, audio, escape());
                click(ctx, at(0.655, 0.164), PointerButton::Secondary);
            }
            "history" => {
                // Its cross, then the box again.
                click(ctx, at(0.9766, 0.079), PointerButton::Primary);
                send(app, ctx, audio, vec![]);
                click(ctx, at(0.7, 0.079), PointerButton::Primary);
            }
            "score" => {
                send(app, ctx, audio, escape());
                app.ui.score_details(0);
            }
            "performance" => {
                app.ui.close_score_details();
                app.settings.performance = ritsu_contracts::Performance::Advanced;
            }
            "taiko" | "mania" | "catch" => {
                app.settings.performance = ritsu_contracts::Performance::Basic;
                let mode = match stage {
                    "taiko" => Ruleset::Taiko,
                    "mania" => Ruleset::Mania,
                    _ => Ruleset::Catch,
                };
                send(app, ctx, audio, escape());
                let mut audio = audio.lock().unwrap();
                app.command(Action::ChooseMode(mode), &mut audio)?;
            }
            _ => {}
        }
        Ok(())
    })
}
