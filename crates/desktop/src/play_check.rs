//! Captures from the launch to the results, played by a machine that errs.
use super::screen_check::{point, press, send, Check, Stage};
use super::{Action, Screen};
use egui::{Key, Modifiers};
use std::path::PathBuf;

const STAGES: [Stage; 13] = [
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
    ("watch", 1500),
    ("back", 2600),
];

pub(super) fn run(root: PathBuf, out: PathBuf) -> Result<(), String> {
    let mut check = Check::new(root, out)?;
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
    let chart = check.app.lib.load_chart(row)?;
    let frames = super::trace::generate(&chart, "human");
    let end = chart.info.duration_ms;
    let rest = chart.drain.breaks().first().copied();
    let rest = rest.unwrap_or((end * 0.5, end * 0.5));
    check.run(&STAGES, move |stage, app, ctx, audio| {
        let screen = ctx.screen_rect();
        let part = |x: f32, y: f32| screen.min + screen.size() * egui::vec2(x, y);
        let seek = |ms: f64| audio.lock().unwrap().seek_ms(ms);
        match stage {
            "launch" => {
                super::settings::apply(&app.settings, &mut audio.lock().unwrap());
                app.bot = Some(frames.clone());
                point(ctx, part(0.5, 0.3));
                app.command(Action::Play, &mut audio.lock().unwrap())?;
            }
            "held" => point(ctx, part(0.9, 0.12)),
            // A key sent in the middle of a play would take its inputs away.
            "start" if app.screen == Screen::Playing => {}
            "start" => {
                point(ctx, part(0.5, 0.3));
                let enter = press(Key::Enter, Modifiers::NONE);
                send(app, ctx, audio, enter);
            }
            "play" => {
                if app.screen != Screen::Playing {
                    return Err("The play did not start".into());
                }
                seek((rest.0 - 6000.).max(end * 0.2));
            }
            "break" => seek(rest.0 + 0.4 * (rest.1 - rest.0)),
            "pause" => app.command(Action::Pause, &mut audio.lock().unwrap())?,
            "fail" => {
                app.command(Action::Resume, &mut audio.lock().unwrap())?;
                app.game.health.failed = true;
            }
            "again" => app.command(Action::Retry, &mut audio.lock().unwrap())?,
            "results" => seek(end + 400.),
            "analysis" => {
                let part = press(Key::A, Modifiers::NONE);
                send(app, ctx, audio, part);
            }
            "scores" => send(app, ctx, audio, press(Key::S, Modifiers::NONE)),
            "watch" => {
                app.command(Action::WatchFrom(end * 0.5), &mut audio.lock().unwrap())?;
            }
            "back" => {
                let mut audio = audio.lock().unwrap();
                app.command(Action::ReplaySeek(end - 200.), &mut audio)?;
            }
            _ => {}
        }
        Ok(())
    })
}
