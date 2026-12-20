use super::*;

fn map() -> (tempfile::TempDir, App) {
    let dir = tempfile::tempdir().unwrap();
    let app = App::new(dir.path().to_owned(), None).unwrap();
    (dir, app)
}
#[test]
fn hit_windows_and_new_presses() {
    let (_dir, app) = map();
    let c = Chart::load(&app.lib.files[0]).unwrap();
    for (offset, expected) in [
        (0., 300),
        (49.5, 300),
        (50., 100),
        (99.5, 100),
        (100., 50),
        (149.5, 50),
        (150., 0),
    ] {
        let mut game = Game::default();
        game.step(
            &c,
            Frame {
                ms: 2000. + offset,
                pos: c.objects[0].pos,
                keys: 1,
            },
        );
        assert_eq!(game.trace, [(0, expected)]);
        game.step(
            &c,
            Frame {
                ms: 2500.,
                pos: c.objects[1].pos,
                keys: 1,
            },
        );
        assert_eq!(game.trace.len(), 1);
        game.step(
            &c,
            Frame {
                ms: 2500.,
                pos: c.objects[1].pos,
                keys: 3,
            },
        );
        assert_eq!(game.trace[1], (1, 300));
    }
}
#[test]
fn replay_roundtrip_across_cadences() {
    let (dir, mut app) = map();
    let c = Chart::load(&app.lib.files[0]).unwrap();
    let mut frames = vec![];
    for o in &c.objects {
        let mut press = |ms, pos, keys| frames.push(Frame { ms, pos, keys });
        match &o.kind {
            Kind::Circle => press(o.start, o.pos, 1),
            Kind::Slider {
                tick_positions,
                repeats,
                ..
            } => {
                assert_eq!(*repeats, 2);
                assert_eq!(tick_positions.len(), 1);
                for j in 0..=200 {
                    press(
                        o.start + 10. * j as f64,
                        [116. + 2.8 * (100 - (100i32 - j).abs()) as f32, 192.],
                        1,
                    )
                }
            }
            Kind::Spinner => {
                for j in 0..=200 {
                    let a = j as f32 * 0.25;
                    press(
                        o.start + 10. * j as f64,
                        [256. + 80. * a.cos(), 192. + 80. * a.sin()],
                        1,
                    )
                }
            }
        }
        press(o.end + 1., o.pos, 0)
    }
    let run = |frames: &[Frame], step: f64| {
        let mut g = Game::default();
        let mut t = 0.;
        for f in frames {
            while t < f.ms {
                g.step(&c, Frame { ms: t, ..g.input });
                t += step
            }
            g.step(&c, *f);
        }
        (g.stats, g.trace)
    };
    let reference = run(&frames, 1000. / 60.);
    assert_eq!(reference.0.n300, 16);
    app.lib.save(0, reference.0.score, frames).unwrap();
    let other = App::new(dir.path().to_owned(), None).unwrap();
    let saved = other.lib.read(&c).unwrap();
    assert_eq!(other.lib.maps[0].best, reference.0.score);
    for cadence in [1000. / 144., 1000. / 240., 500.] {
        assert_eq!(reference, run(&saved.frames, cadence))
    }
}
#[test]
fn malformed_files_leave_library_intact() {
    let (dir, mut app) = map();
    let base = dir.path().join("bad");
    std::fs::create_dir(&base).unwrap();
    let p = base.join("bad.osu");
    std::fs::write(&p, "broken").unwrap();
    assert!(app.lib.scan(&base).is_err());
    assert_eq!(app.lib.maps.len(), 3);
    std::fs::copy(&app.lib.files[0], &p).unwrap();
    assert!(Chart::load(&p).is_err());
    let c = Chart::load(&app.lib.files[0]).unwrap();
    std::fs::write(dir.path().join(format!("v1-{}.json", c.id)), "{}").unwrap();
    assert!(app.lib.read(&c).is_err());
}
