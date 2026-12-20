//! Explicit integration run with an isolated profile, dynamic input and real audio.
use super::*;
use egui::{Pos2, ViewportCommand};

pub fn run() -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut app = App::new(dir.path().to_owned(), None)?;
    app.synthetic = true;
    if let Some(skin) = std::env::args_os().nth(2) {
        app.command(Action::Skin(Some(skin.into())), &mut Audio::default())?;
    }
    let started = std::time::Instant::now();
    let fail = std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--self-test-fail");
    if fail {
        app.lib.save(app.selected, 123, vec![Frame::default()])?;
    }
    let mut frame = 0;
    let mut expected = None;
    let mut result_frames = 0;
    let mut key = false;
    let mut capture = 0;
    let mut retries = Vec::new();
    let mut stage = 0;
    ritsu_framework::run(move |ctx, audio| {
        assert!(started.elapsed().as_secs() < 70, "integration timeout");
        frame += 1;
        ctx.input(|i| {
            for e in &i.events {
                if let Event::Screenshot { image, .. } = e {
                    let bytes: Vec<_> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                    let output = std::env::temp_dir()
                        .join(format!("ritsu-{}-{capture}.png", std::process::id()));
                    image::save_buffer(
                        &output,
                        &bytes,
                        image.width() as u32,
                        image.height() as u32,
                        image::ColorType::Rgba8,
                    )
                    .unwrap();
                    eprintln!("Screenshot {}", output.display());
                    capture += 1;
                }
            }
        });
        let shot = || ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
        match frame {
            6 => shot(),
            18 => app.command(Action::Play, audio).unwrap(),
            20 => app.command(Action::Pause, audio).unwrap(),
            22 => app.command(Action::Resume, audio).unwrap(),
            23..=32 => {
                let start = std::time::Instant::now();
                app.command(Action::Retry, audio).unwrap();
                retries.push(start.elapsed());
            }
            33 => eprintln!("Ten warm retries {retries:?}"),
            _ => {}
        }
        ctx.input_mut(|i| {
            i.focused = true;
            i.events.clear()
        });
        if !fail && app.screen == Screen::Playing && app.playback.is_none() {
            let t = audio.position_ms();
            let chart = app.chart.as_ref().unwrap();
            let field = ritsu_client::field(ctx.screen_rect());
            let obj = chart.objects.iter().find(|o| t <= o.end + 65.);
            let mut pos = [256., 192.];
            let mut pressed = false;
            if let Some(o) = obj {
                pos = o.pos;
                pressed = t >= o.start;
                if pressed {
                    match o.kind {
                        Kind::Slider { .. } => {
                            pos[0] += 0.28 * (1000. - (t - o.start - 1000.).abs()) as f32
                        }
                        Kind::Spinner => {
                            let a = (t - o.start) as f32 * 0.025;
                            pos = [256. + 90. * a.cos(), 192. + 90. * a.sin()]
                        }
                        _ => {}
                    }
                }
            }
            let p = Pos2::new(
                field.left() + pos[0] * field.width() / 512.,
                field.top() + pos[1] * field.height() / 384.,
            );
            ctx.input_mut(|i| {
                i.events.push(Event::PointerMoved(p));
                if pressed != key {
                    i.events.push(Event::PointerButton {
                        pos: p,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    });
                    key = pressed
                }
            });
            if stage == 0 && t > 1650. {
                shot();
                stage = 1
            }
            if stage == 2 && t > 12000. {
                shot();
                stage = 3
            }
            if stage == 1 && t > 6400. {
                shot();
                stage = 2
            }
        }
        app.frame(ctx, audio);
        assert!(app.error.is_none(), "{:?}", app.error);
        if app.screen == Screen::Results {
            result_frames += 1;
            if result_frames == 4 {
                shot()
            }
            if result_frames == 15 {
                eprintln!("End of run {:?} {:?}", app.playback, app.game.stats);
                if fail {
                    assert!(app.game.health.failed && app.game.health.value == 0.);
                    let saved = app.lib.read(app.chart.as_ref().unwrap()).unwrap();
                    assert_eq!((saved.best, saved.last), (123, 123));
                    assert_eq!(saved.frames, vec![Frame::default()]);
                    app.command(Action::Retry, audio).unwrap();
                    assert!(!app.game.health.failed && app.game.health.value == 1.);
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
                assert_eq!(app.game.trace.len(), 16);
                assert!(app.game.stats.n300 >= 10);
                if app.playback.is_some() {
                    assert_eq!(
                        expected.as_ref(),
                        Some(&(
                            app.game.trace.clone(),
                            app.game.nested.clone(),
                            app.game.stats.clone()
                        ))
                    );
                    ctx.send_viewport_cmd(ViewportCommand::Close)
                } else {
                    expected = Some((
                        app.game.trace.clone(),
                        app.game.nested.clone(),
                        app.game.stats.clone(),
                    ));
                    app = App::new(dir.path().to_owned(), None).unwrap();
                    app.synthetic = true;
                    app.command(Action::Replay, audio).unwrap();
                    result_frames = 0;
                }
            }
        }
    })
}
