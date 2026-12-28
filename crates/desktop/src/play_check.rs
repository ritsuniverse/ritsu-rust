//! Captures from the launch to the results, played by a machine that errs.
use super::screen_check::{point, press, send, Check, Stage};
use super::{Action, Screen};
use egui::{Key, Modifiers};
use std::path::PathBuf;

const STAGES: [Stage; 31] = [
    ("launch", 1200),
    ("held", 700),
    ("start", 1600),
    ("play", 900),
    ("break", 900),
    ("pause", 900),
    ("fail", 2900),
    ("again", 900),
    ("results", 2600),
    ("analysis", 900),
    ("scores", 900),
    ("watch", 2500),
    ("hit", 300),
    ("hit-late", 300),
    ("slider-end", 300),
    ("back", 2600),
    ("select", 1500),
    ("mods", 900),
    ("simulate", 1200),
    ("simulate-changed", 900),
    ("simulate-score", 1200),
    // Song Select on its way, with each level of animations.
    ("home-light", 900),
    ("come-light", 60),
    ("home-normal", 900),
    ("come-normal", 60),
    ("home-lively", 900),
    ("come-lively", 60),
    // Once more, with the first score to pass.
    ("board-launch", 1200),
    ("board-start", 1600),
    ("board", 900),
    ("board-open", 900),
];

pub(super) fn run(root: PathBuf, out: PathBuf) -> Result<(), String> {
    let mut check = Check::new(root, out)?;
    // A picture, to see where it shows.
    let picture = include_bytes!("../../client/assets/menu/logo.png");
    let place = check.temp.path().join(crate::preferences::FIRST);
    std::fs::write(place.join("profile-picture.png"), picture).map_err(|e| e.to_string())?;
    check.app.init_profiles();
    check.app.ui.reveal_map();
    // One with a break shows more.
    let mut chosen = None;
    for &row in &check.songs {
        let chart = check.app.lib.load_chart(row)?;
        if !chart.drain.breaks().is_empty() {
            chosen = Some(row);
            break;
        }
    }
    let row = chosen.unwrap_or(check.songs[0]);
    check.app.selected = row;
    // A set, and a skin after it.
    if let Some(name) = std::env::args()
        .nth(7)
        .filter(|arg| arg != "guides" && arg != "larger")
    {
        check.app.settings.choose_interface(&name);
        if check.app.settings.interface.name() != name {
            return Err(format!("No set called {name}"));
        }
        if let Some(skin) = std::env::args_os().nth(8) {
            let skin = super::lazer::skins::asked(check.temp.path(), skin.into());
            check.app.ui.set_skin(Some(&skin))?;
            check.app.skin_source = Some(skin);
        }
    }
    let chart = check.app.lib.load_chart(row)?;
    let frames = super::trace::generate(&chart, "human");
    let end = chart.info.duration_ms;
    // Moments of a hit, held still in the replay.
    let after = |slider: bool, from: f64| {
        let kind = |o: &&ritsu_core::Object| {
            slider == matches!(o.kind, ritsu_core::Kind::Slider { .. }) && o.end > from
        };
        chart.objects.iter().find(kind).map_or(from, |o| o.end)
    };
    let (circle, slider) = (after(false, end * 0.3), after(true, end * 0.3));
    let rest = chart.drain.breaks().first().copied();
    let rest = rest.unwrap_or((end * 0.5, end * 0.5));
    // The guides of these screens, when the last argument asks for them.
    let guides = std::env::args().nth(7).is_some_and(|arg| arg == "guides");
    if guides {
        check
            .app
            .start_guides(check.temp.path().join("guides.json"));
        check.app.settings.guides.style = ritsu_contracts::guide::Style::All;
    }
    check.run(&STAGES, move |stage, app, ctx, audio| {
        let help = |app: &mut super::App| {
            send(app, ctx, audio, press(Key::F7, Modifiers::NONE));
        };
        if guides && matches!(stage, "scores" | "watch" | "back") {
            help(app);
        }
        let screen = ctx.screen_rect();
        let part = |x: f32, y: f32| screen.min + screen.size() * egui::vec2(x, y);
        let seek = |ms: f64| audio.lock().unwrap().seek_ms(ms);
        match stage {
            "launch" | "board-launch" => {
                super::settings::apply(&app.settings, &mut audio.lock().unwrap());
                app.bot = Some(frames.clone());
                point(ctx, part(0.5, 0.3));
                app.command(Action::Play, &mut audio.lock().unwrap())?;
            }
            "held" => point(ctx, part(0.9, 0.12)),
            // A key sent in the middle of a play would take its inputs away.
            "start" if app.screen == Screen::Playing => {}
            "start" | "board-start" => {
                point(ctx, part(0.5, 0.3));
                let enter = press(Key::Enter, Modifiers::NONE);
                send(app, ctx, audio, enter);
            }
            "play" | "board" => {
                if app.screen != Screen::Playing {
                    return Err("The play did not start".into());
                }
                seek((rest.0 - 6000.).max(end * 0.2));
            }
            "break" | "board-open" => seek(rest.0 + 0.4 * (rest.1 - rest.0)),
            "pause" => app.command(Action::Pause, &mut audio.lock().unwrap())?,
            "fail" => {
                app.command(Action::Resume, &mut audio.lock().unwrap())?;
                app.game.health.failed = true;
            }
            "again" => app.command(Action::Retry, &mut audio.lock().unwrap())?,
            "results" => seek(end + 400.),
            // With the guides, this one is still about the results.
            "analysis" if guides => {}
            "scores" if guides => send(app, ctx, audio, press(Key::A, Modifiers::NONE)),
            "analysis" => {
                let part = press(Key::A, Modifiers::NONE);
                send(app, ctx, audio, part);
            }
            "scores" => send(app, ctx, audio, press(Key::S, Modifiers::NONE)),
            "watch" => {
                // No guide opens by itself while the machine plays.
                app.bot = None;
                app.command(Action::WatchFrom(end * 0.5), &mut audio.lock().unwrap())?;
            }
            "hit" => {
                app.settings.hit_effect = ritsu_contracts::HitEffect::Burst;
                let mut audio = audio.lock().unwrap();
                app.command(Action::Pause, &mut audio)?;
                app.command(Action::ReplaySeek(circle + 45.), &mut audio)?;
            }
            "hit-late" => {
                let mut audio = audio.lock().unwrap();
                app.command(Action::ReplaySeek(circle + 120.), &mut audio)?;
            }
            "slider-end" => {
                let mut audio = audio.lock().unwrap();
                app.command(Action::ReplaySeek(slider + 80.), &mut audio)?;
            }
            // The guide of the replay opened by itself, and holds it.
            "back" if guides => {}
            "back" => {
                let mut audio = audio.lock().unwrap();
                app.command(Action::Resume, &mut audio)?;
                app.command(Action::ReplaySeek(end - 200.), &mut audio)?;
            }
            // The list with the score that was just set.
            "select" => app.command(Action::Back, &mut audio.lock().unwrap())?,
            "mods" => send(app, ctx, audio, press(Key::F1, Modifiers::NONE)),
            "simulate" => {
                send(app, ctx, audio, press(Key::Escape, Modifiers::NONE));
                app.command(Action::Simulate, &mut audio.lock().unwrap())?;
            }
            "home-light" | "home-normal" | "home-lively" => {
                app.analysis = None;
                app.settings.set_motion_level(match stage {
                    "home-light" => 1,
                    "home-normal" => 2,
                    _ => 3,
                });
                app.ui.show_home(true);
            }
            "come-light" | "come-normal" | "come-lively" => app.ui.show_home(false),
            "simulate-changed" => app.try_simulation(),
            "simulate-score" => {
                let last = app.ui.command_book().plays.len();
                let last = last.checked_sub(1).ok_or("no play")?;
                app.command(Action::SimulateScore(last), &mut audio.lock().unwrap())?;
            }
            _ => {}
        }
        if guides && matches!(stage, "analysis" | "scores") {
            help(app);
        }
        Ok(())
    })
}
