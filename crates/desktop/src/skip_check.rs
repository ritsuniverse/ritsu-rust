//! Captures of the first notes when the intro is skipped at once, or later.
use super::screen_check::{mouse, press, send, Check, Stage};
use super::{Action, Screen};
use egui::{Event, Key, Modifiers, PointerButton};
use std::path::PathBuf;

const STAGES: [Stage; 21] = [
    ("launch", 150),
    ("wait", 1),
    ("skip", 1500),
    ("01", 120),
    ("02", 120),
    ("03", 120),
    ("04", 120),
    ("05", 120),
    ("06", 120),
    ("07", 120),
    ("08", 120),
    ("09", 120),
    ("10", 120),
    ("11", 120),
    ("12", 120),
    ("13", 120),
    ("14", 120),
    ("15", 120),
    ("16", 120),
    ("17", 120),
    ("18", 120),
];

pub(super) fn run(root: PathBuf, out: PathBuf) -> Result<(), String> {
    let mut check = Check::new(root, out)?;
    let late = std::env::args().nth(7).is_some_and(|a| a == "late");
    let mut chosen = None;
    // The first ones left out, to try others.
    let mut left: usize = std::env::args()
        .nth(9)
        .map_or(Ok(0), |n| n.parse().map_err(|_| "Invalid number"))?;
    for row in 0..check.app.lib.maps.len().min(4000) {
        if check.app.lib.select_linked(row).is_err() {
            continue;
        }
        let Ok(chart) = check.app.lib.load_chart(row) else {
            continue;
        };
        let sliders = chart.objects.iter().take(8);
        // Long enough for something to go wrong.
        let sliders = sliders.filter(|o| match &o.kind {
            ritsu_core::Kind::Slider { path, .. } => path.len() > 60,
            _ => false,
        });
        if chart.objects[0].start > 6000. && sliders.count() >= 2 {
            if left == 0 {
                chosen = Some(row);
                break;
            }
            left -= 1;
        }
    }
    let row = chosen.ok_or("No beatmap with an intro and sliders")?;
    check.app.selected = row;
    check.app.settings.snake_in = true;
    check.app.settings.snake_out = true;
    check.app.settings.dim = 1.;
    check.app.settings.fps = 1000;
    if let Some(skin) = std::env::args_os().nth(8) {
        let skin = super::lazer::skins::asked(check.temp.path(), skin.into());
        check.app.ui.set_skin(Some(&skin))?;
        check.app.skin_source = Some(skin);
    }
    let chart = check.app.lib.load_chart(row)?;
    println!("{} first {}", chart.info.title, chart.objects[0].start);
    // The machine also has to move during the intro, for its time to go on.
    let mut frames = Vec::new();
    let mut last = ritsu_core::Frame::default();
    let mut ms = 0.;
    for frame in super::trace::generate(&chart, "human") {
        while ms < frame.ms && ms < chart.objects[0].start + 8000. {
            frames.push(ritsu_core::Frame { ms, ..last });
            ms += 2.;
        }
        frames.push(frame);
        last = frame;
    }
    check.run(&STAGES, move |stage, app, ctx, audio| {
        println!(
            "{stage} at {:.0} {:?}",
            app.game.input.ms,
            app.screen == Screen::Playing
        );
        match stage {
            "launch" => {
                super::settings::apply(&app.settings, &mut audio.lock().unwrap());
                app.bot = Some(frames.clone());
                app.command(Action::Play, &mut audio.lock().unwrap())?;
                send(app, ctx, audio, press(Key::Enter, Modifiers::NONE));
            }
            "wait" if late => std::thread::sleep(std::time::Duration::from_millis(1)),
            "skip" => {
                let pos = ritsu_client::Skip::area(ctx.screen_rect(), false).center();
                let button = |pressed| Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                let before = if late { 1200 } else { 0 };
                let wait = (0..before).map(|_| Event::PointerMoved(pos));
                let clicks = (0..400).flat_map(|_| [button(true), button(false)]);
                mouse(ctx, wait.chain(clicks).collect::<Vec<_>>());
            }
            _ => {}
        }
        Ok(())
    })
}
