//! Capture the search (Ctrl+K) over a real library, with scores made up.
use super::{
    screen_check::{press, send, Check, Shared, Stage},
    settings, App,
};
use egui::{Context, Event, Key, Modifiers};
use ritsu_contracts::{
    mods,
    profiles::{Book, Play},
};
use std::path::PathBuf;
use std::time::Instant;

const STAGES: [Stage; 14] = [
    ("select", 4500),
    ("empty", 700),
    ("letter", 700),
    ("setting", 500),
    ("beatmap", 1200),
    ("commands", 500),
    ("top", 900),
    ("nochoke", 2200),
    ("strains", 600),
    ("bpm", 500),
    ("nothing", 500),
    ("opened", 900),
    ("skills", 4000),
    ("home", 1500),
];

/// Seven scores on the first songs, one of them marked.
fn scores(app: &mut App, songs: &[usize]) -> Result<(), String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_secs();
    let mods = [mods::HD | mods::DT, 0, mods::HR, mods::HD, mods::DT, 0, 0];
    let songs = songs.iter().cycle().zip(mods).enumerate();
    let plays = songs.map(|(n, (&row, mods))| Play {
        map: app.lib.ids[row].clone(),
        title: app.lib.maps[row].title.clone(),
        score: 900_000 - n as u64 * 31_000,
        mods,
        accuracy: 99.4 - n as f64 * 1.3,
        combo: 400,
        misses: n as u32,
        pp: Some(312. - n as f64 * 27.),
        unix_seconds: now - (n as u64 * n as u64) * 9_000 - 60,
        ..Default::default()
    });
    let plays = plays.collect();
    app.ui.set_profile_book(Book {
        plays,
        ..Default::default()
    });
    Ok(())
}

/// Opens the search again and types this. Says how long the lists took.
fn find(app: &mut App, ctx: &Context, audio: &Shared, text: &str) {
    if app.commands.is_open() {
        send(app, ctx, audio, press(Key::K, Modifiers::CTRL));
    }
    send(app, ctx, audio, press(Key::K, Modifiers::CTRL));
    let opened = Instant::now();
    send(app, ctx, audio, vec![]);
    let opened = opened.elapsed();
    if text.is_empty() {
        println!("         opens in {opened:.1?}");
        return;
    }
    let idle = Instant::now();
    send(app, ctx, audio, vec![]);
    let idle = idle.elapsed();
    let typed = Instant::now();
    send(app, ctx, audio, vec![Event::Text(text.into())]);
    let typed = typed.elapsed();
    println!("         {text:?}: {typed:.1?}, {idle:.1?} without typing");
}

pub(super) fn run(root: PathBuf, out: PathBuf) -> Result<(), String> {
    let mut check = Check::new(root, out)?;
    check.app.init_profiles();
    check.app.ui.reveal_map();
    let songs = check.songs.clone();
    scores(&mut check.app, &songs)?;
    let title = check.app.lib.maps[songs[1]].title.clone();
    let count = check.app.lib.maps.len();
    println!("         {count} difficulties");
    check.run(&STAGES, move |stage, app, ctx, audio| {
        let text = match stage {
            "select" => {
                settings::apply(&app.settings, &mut audio.lock().unwrap());
                return Ok(());
            }
            "empty" => "",
            "letter" => "s",
            "setting" => "curseur",
            "beatmap" => title.split(' ').next().unwrap_or_default(),
            "commands" => "/",
            "top" => "/top ",
            "nochoke" => "/nochoke ",
            "strains" => "/strains ",
            "bpm" => "/bpm 200 --keep-ar",
            "nothing" => "/zzzz",
            "opened" => {
                find(app, ctx, audio, "cursor size");
                send(app, ctx, audio, press(Key::Enter, Modifiers::NONE));
                return Ok(());
            }
            "skills" => {
                send(app, ctx, audio, press(Key::Escape, Modifiers::NONE));
                find(app, ctx, audio, "/skillcard");
                send(app, ctx, audio, press(Key::Enter, Modifiers::NONE));
                return Ok(());
            }
            _ => {
                app.ui.close_skills();
                send(app, ctx, audio, press(Key::Escape, Modifiers::NONE));
                app.ui.home();
                ""
            }
        };
        find(app, ctx, audio, text);
        Ok(())
    })
}
