use super::*;

#[test]
fn fps_limit_accepts_custom_and_two_thousand() {
    for fps in [0, 30, 165, 1000, 2000, 2001] {
        let s = Settings {
            fps,
            ..Default::default()
        };
        assert_eq!(settings::validate(&s).is_ok(), fps <= 2000);
    }
}

fn map() -> (tempfile::TempDir, App) {
    let dir = tempfile::tempdir().unwrap();
    let app = App::new(dir.path().to_owned(), None).unwrap();
    (dir, app)
}
#[test]
fn settings_capture_shortcuts_and_preserve_pending_launch_and_pause() {
    let (_dir, mut app) = map();
    let ctx = Context::default();
    let mut audio = Audio::default();
    let frame = |app: &mut App, audio: &mut Audio, key: Key, ctrl: bool| {
        let modifiers = if ctrl {
            egui::Modifiers::CTRL
        } else {
            egui::Modifiers::NONE
        };
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280., 720.),
            )),
            modifiers,
            focused: true,
            events: vec![
                Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed: true,
                    repeat: false,
                    modifiers,
                },
                Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed: false,
                    repeat: false,
                    modifiers,
                },
            ],
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| app.frame(ctx, audio));
    };
    frame(&mut app, &mut audio, Key::O, true);
    assert!(app.ui.settings_open());
    for key in [Key::F2, Key::Enter, Key::ArrowDown] {
        frame(&mut app, &mut audio, key, false);
        assert_eq!(app.selected, 0);
        assert!(!app.loader.pending());
    }
    frame(&mut app, &mut audio, Key::Escape, false);
    assert!(app.ui.in_selection());
    app.command(Action::Play, &mut audio).unwrap();
    app.ui.open_settings(&app.settings);
    frame(&mut app, &mut audio, Key::Escape, false);
    assert!(app.loader.pending() && app.launch.is_some() && !app.ui.settings_open());
    app.command(Action::Back, &mut audio).unwrap();
    app.chart = Some(Chart::load(&app.lib.files[0]).unwrap().into());
    app.game = Game::prepared(app.chart.as_ref().unwrap());
    app.screen = Screen::Paused;
    frame(&mut app, &mut audio, Key::O, true);
    assert!(app.ui.settings_open());
    for key in [Key::R, Key::Enter, Key::Escape] {
        frame(&mut app, &mut audio, key, false);
        assert!(app.screen == Screen::Paused && !app.loader.pending() && app.resuming.is_none());
    }
    assert!(!app.ui.settings_open());
}

#[test]
fn settings_above_pause_and_failure_block_clicks_and_restore_the_underlay() {
    for failed in [false, true] {
        let (_dir, mut app) = map();
        let ctx = Context::default();
        let mut audio = Audio::default();
        app.chart = Some(Chart::load(&app.lib.files[0]).unwrap().into());
        app.game = Game::prepared(app.chart.as_ref().unwrap());
        app.screen = Screen::Paused;
        app.game.health.failed = failed;
        let mut frame = |app: &mut App, time: f64, events: Vec<Event>| {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280., 768.),
                )),
                focused: true,
                time: Some(time),
                events,
                ..Default::default()
            };
            let output = ctx.run(raw, |ctx| app.frame(ctx, &mut audio));
            assert!(
                app.screen == Screen::Paused && !app.loader.pending() && app.resuming.is_none()
            );
            texts(&ctx, output)
        };
        frame(&mut app, 0., vec![]);
        app.ui.open_settings(&app.settings);
        assert!(app.ui.select_settings_category("input"));
        frame(&mut app, 0.3, vec![]);
        let labels = frame(&mut app, 1., vec![]);
        let find = |labels: &[(String, egui::Pos2)], name: &str| {
            let found = labels.iter().find(|(text, _)| text == name);
            found.unwrap_or_else(|| panic!("{name} in {labels:?}")).1
        };
        find(&labels, "Quit");
        let first = find(&labels, if failed { "Retry" } else { "Continue" });
        // What is above the buttons of the pause.
        let over = || {
            let layer = ctx.layer_id_at(egui::pos2(60., 310.)).unwrap();
            layer.id == egui::Id::new("settings-overlay")
        };
        assert!(over());
        // First button overlaps the settings rail/content. Outside the drawer
        // the same click may dismiss settings but must not trigger gameplay.
        for (i, x) in [-160., 160.].into_iter().enumerate() {
            let pos = first + egui::vec2(x, 0.);
            for pressed in [true, false] {
                frame(
                    &mut app,
                    1.1 + i as f64 * 0.2 + if pressed { 0. } else { 0.05 },
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                );
            }
            assert_eq!(app.ui.settings_open(), i == 0);
        }
        let restored = frame(&mut app, 1.9, vec![]);
        find(&restored, "Quit");
        assert!(!over());
    }
}

#[test]
fn setup_from_general_returns_to_appearance_and_preserves_selection() {
    let (_dir, mut app) = map();
    let selected = app.selected;
    let ctx = Context::default();
    let mut audio = Audio::default();
    app.ui.open_settings(&app.settings);
    assert!(app.ui.select_settings_category("general"));
    let mut time = 0.;
    let mut frame = |app: &mut App, events: Vec<Event>| {
        time += 0.35;
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280., 800.),
            )),
            focused: true,
            time: Some(time),
            events,
            ..Default::default()
        };
        let output = ctx.run(raw, |ctx| app.frame(ctx, &mut audio));
        assert!(app.ui.settings_open() && app.screen == Screen::Select);
        assert_eq!(app.selected, selected);
        texts(&ctx, output)
    };
    let mut click = |app: &mut App, label: &str| {
        for _ in 0..3 {
            frame(app, vec![]);
        }
        let labels = frame(app, vec![]);
        let pos = labels
            .iter()
            .find(|(text, _)| text == label)
            .unwrap_or_else(|| panic!("Missing {label} from {labels:?}"))
            .1;
        for pressed in [true, false] {
            frame(
                app,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
    };
    click(&mut app, "Run the setup wizard");
    // Language, beatmaps, the other clients, then the look.
    click(&mut app, "Continue");
    click(&mut app, "Continue");
    click(&mut app, "Continue");
    click(&mut app, "Continue");
    // Only opt into the actual stable install on a developer machine.
    // The test profile is disposable and never changes the active skin.
    if std::env::var_os("RITSU_TEST_DETECTED_SKINS").is_some() {
        click(&mut app, "Add these skins");
        let choices = workshop::choices(&app.lib.dir, None);
        assert!(!choices.is_empty());
        eprintln!(
            "Detected {} Stable skins in the temporary profile",
            choices.len()
        );
    }
    click(&mut app, "Continue");
    click(&mut app, "Keep these choices");
    frame(&mut app, vec![]);
    let labels = frame(&mut app, vec![]);
    assert!(
        labels.iter().any(|(s, _)| s == "Skin Workshop"),
        "{labels:?}"
    );
    assert!(app.skin_source.is_none());
    assert!(app.link.root.is_none());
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
fn slider_snapshots_share_the_stacked_path_and_keep_independent_ticks() {
    let (_dir, app) = map();
    let chart = Chart::load(&app.lib.files[0]).unwrap();
    let slider = chart
        .objects
        .iter()
        .find(|o| matches!(o.kind, Kind::Slider { .. }))
        .unwrap();
    let Kind::Slider {
        path,
        tick_positions,
        ..
    } = &slider.kind
    else {
        unreachable!()
    };
    let game = Game::default();
    let mut objects = game.render_objects(&chart, slider.start);
    let shown = objects
        .iter_mut()
        .find(|o| o.start == slider.start)
        .unwrap();
    let Kind::Slider {
        path: render_path,
        tick_positions: visible,
        ..
    } = &mut shown.kind
    else {
        unreachable!()
    };
    assert!(std::sync::Arc::ptr_eq(path, render_path));
    assert!(!visible.is_empty());
    visible.clear();
    assert!(!tick_positions.is_empty());
}

#[test]
fn visible_objects_follow_appearances_same_time_hits_and_map_changes() {
    let (_dir, app) = map();
    let chart = Chart::load(&app.lib.files[0]).unwrap();
    let other = Chart::load(&app.lib.files[1]).unwrap();
    let first = &chart.objects[0];
    let appears = first.start - chart.preempt;
    let mut game = Game::default();
    assert!(game.prepare_objects(&chart, appears - 1.));
    assert!(game.visible_objects().is_empty());
    assert!(game.prepare_objects(&chart, appears));
    assert!(!game.prepare_objects(&chart, appears + 1.));
    let frame = Frame {
        ms: first.start,
        pos: first.pos,
        keys: 0,
    };
    game.step(&chart, frame);
    game.prepare_objects(&chart, first.start);
    assert_eq!(game.visible_objects()[0].start, first.start);
    assert!(!game.prepare_objects(&chart, first.start));
    game.step(&chart, Frame { keys: 1, ..frame });
    assert!(game.prepare_objects(&chart, first.start));
    assert!(game
        .visible_objects()
        .iter()
        .all(|o| o.start != first.start));

    let mut replay = Game::default();
    assert!(replay.prepare_objects(&chart, first.start));
    assert_eq!(replay.visible_objects()[0].start, first.start);
    assert!(replay.prepare_objects(&other, first.start));
    assert!(replay.prepare_objects(&chart, first.start));
    replay.invalidate_objects();
    assert!(replay.prepare_objects(&chart, first.start));
}

#[test]
fn visible_objects_reuse_tick_storage_across_reversals_and_seeks() {
    fn ticks(game: &Game) -> &[[f32; 2]] {
        game.visible_objects()
            .iter()
            .find_map(|o| match &o.kind {
                Kind::Slider { tick_positions, .. } => Some(tick_positions.as_slice()),
                _ => None,
            })
            .unwrap()
    }
    let (_dir, app) = map();
    let chart = Chart::load(&app.lib.files[0]).unwrap();
    let start = chart
        .objects
        .iter()
        .find(|o| matches!(o.kind, Kind::Slider { .. }))
        .unwrap()
        .start;
    let mut game = Game::default();
    assert!(game.prepare_objects(&chart, start));
    let list = game.visible_objects().as_ptr();
    let buffer = ticks(&game).as_ptr();
    for (delta, count) in [
        (0., 1),
        (499.99, 1),
        (500., 0),
        (999.99, 0),
        (1000., 1),
        (1500., 0),
        (0., 1),
    ] {
        game.prepare_objects(&chart, start + delta);
        assert_eq!(ticks(&game).len(), count);
        assert_eq!(ticks(&game).as_ptr(), buffer);
        assert_eq!(game.visible_objects().as_ptr(), list);
        assert!(!game.prepare_objects(&chart, start + delta));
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
    std::fs::write(dir.path().join(format!("v2-{}.json", c.id)), "{}").unwrap();
    assert!(app.lib.read(&c).is_err());
}

// Inputs generated by tools/reference, using osu.Game.Rulesets.Osu.dll at e38ee37b38.
// Exercise the same list of judgements through the Rust scoring accumulator.
#[test]
fn standardised_scores_match_csharp() {
    let (_dir, app) = map();
    for (index, expected) in [
        (0, [(1000320, 20), (888840, 20), (801648, 19), (752054, 12)]),
        (1, [(1000000, 25), (795248, 25), (680201, 24), (235628, 6)]),
        (
            2,
            [(1000000, 12), (847932, 12), (727665, 11), (1000000, 12)],
        ),
    ] {
        let c = Chart::load(&app.lib.files[index]).unwrap();
        for (scenario, pair) in expected.into_iter().enumerate() {
            let mut g = Game::default();
            for (j, o) in c.objects.iter().enumerate() {
                let mut at = |ms, pos, keys| g.step(&c, Frame { ms, pos, keys });
                let head = o.start + if j == 0 && scenario == 1 { 60. } else { 0. };
                let miss = j == 0 && scenario == 2;
                match &o.kind {
                    Kind::Circle => at(
                        if miss { o.start + 160. } else { head },
                        o.pos,
                        if miss { 0 } else { 1 },
                    ),
                    Kind::Slider { path, repeats, .. } => {
                        if miss {
                            at(o.start + 150., o.pos, 0)
                        }
                        let mut t = if miss { o.start + 155. } else { head };
                        while t <= o.end {
                            let phase = (t - o.start) / (o.end - o.start) * *repeats as f64;
                            let p = 1. - (phase % 2. - 1.).abs();
                            let v = path[(p * (path.len() - 1) as f64).round() as usize];
                            at(
                                t,
                                v,
                                if scenario == 3 && o.end - t <= 50. {
                                    0
                                } else {
                                    1
                                },
                            );
                            t += 5.;
                        }
                    }
                    Kind::Spinner => {
                        for k in 0..400 {
                            let a = k as f32 * 0.24;
                            at(
                                o.start + k as f64 * 5.,
                                [256. + 90. * a.cos(), 192. + 90. * a.sin()],
                                1,
                            );
                        }
                    }
                }
                at(o.end.max(head) + 200., o.pos, 0)
            }
            assert_eq!(
                (g.stats.score, g.stats.max_combo),
                pair,
                "{} scenario {scenario} {:?}",
                c.info.version,
                g.stats
            );
        }
    }
}
#[test]
fn tail_window_is_36ms_and_preheld_key_cannot_substitute() {
    let (_dir, app) = map();
    let c = Chart::load(&app.lib.files[0]).unwrap();
    for (early, other, tail) in [(35., false, 1), (37., false, 0), (37., true, 0)] {
        let mut g = Game::default();
        g.allow_failure_playback = true;
        let extra = if other { 2 } else { 0 };
        g.step(
            &c,
            Frame {
                ms: 5500.,
                pos: [116., 192.],
                keys: extra,
            },
        );
        for j in 0..=2000 {
            let pos = [116. + 0.28 * (1000 - (1000i32 - j).abs()) as f32, 192.];
            let keys = if (j as f64) < 2000. - early {
                1 | extra
            } else {
                extra
            };
            g.step(
                &c,
                Frame {
                    ms: 6000. + j as f64,
                    pos,
                    keys,
                },
            );
            if j < 2000 {
                assert!(!g.sounds.contains(&(8, 4)))
            }
        }
        assert_eq!(g.sounds.contains(&(8, 4)), tail == 1);
        assert_eq!(g.stats.tail_hits, tail, "early {early}, preheld {other}");
        assert_eq!(g.stats.tick_hits, 3);
    }
}
#[test]
fn rocking_back_and_forth_does_not_clear_a_spinner() {
    let (_dir, app) = map();
    let c = Chart::load(&app.lib.files[0]).unwrap();
    let mut g = Game::default();
    g.allow_failure_playback = true;
    for j in 0..=200 {
        let pos = if j % 2 == 0 {
            [256., 100.]
        } else {
            [360., 192.]
        };
        g.step(
            &c,
            Frame {
                ms: 11000. + j as f64 * 10.,
                pos,
                keys: 1,
            },
        );
    }
    assert_eq!(g.trace.last(), Some(&(14, 0)));
    assert_eq!(g.stats.bonus, 0);
}

#[test]
fn ordered_heads_block_then_force_an_earlier_miss() {
    let (_dir, app) = map();
    let mut chart = Chart::load(&app.lib.files[0]).unwrap();
    chart.objects[1].start = 2080.;
    chart.objects[1].end = 2080.;
    let mut game = Game::default();
    let pos = chart.objects[1].pos;
    game.step(
        &chart,
        Frame {
            ms: 1990.,
            pos,
            keys: 1,
        },
    );
    assert!(game.trace.is_empty());
    game.step(
        &chart,
        Frame {
            ms: 2001.,
            pos,
            keys: 0,
        },
    );
    game.step(
        &chart,
        Frame {
            ms: 2080.,
            pos,
            keys: 1,
        },
    );
    assert_eq!(game.trace, [(0, 0), (1, 300)]);
    let mut early = Game::default();
    early.step(
        &chart,
        Frame {
            ms: 1600.,
            pos: chart.objects[0].pos,
            keys: 1,
        },
    );
    assert_eq!(early.trace, [(0, 0)]);
}

#[test]
fn stacked_circles_combo_colours_and_local_background() {
    let (_dir, app) = map();
    let source = &app.lib.files[0];
    let parent = source.parent().unwrap();
    let path = parent.join("test.osu");
    let base = std::fs::read_to_string(source).unwrap();
    let (head, _) = base.split_once("[HitObjects]").unwrap();
    let header = head.replace(
        "[TimingPoints]",
        "[Events]\n0,0,\"sample.png\",0,0\n\n[TimingPoints]",
    );
    let image = parent.join("sample.png");
    image::RgbImage::new(1, 1).save(&image).unwrap();
    std::fs::write(
        &path,
        format!("{header}[Colours]\nCombo1 : 50,110,220\nCombo2 : 255,17,17\n\n[HitObjects]\n100,100,1000,1,0\n100,100,1100,1,0\n100,100,1200,5,0\n"),
    )
    .unwrap();
    let c = Chart::load(&path).unwrap();
    assert_eq!(c.background, Some(image.canonicalize().unwrap()));
    assert!(c.objects[0].pos[0] < c.objects[1].pos[0]);
    assert!(c.objects[1].pos[0] < c.objects[2].pos[0]);
    assert_eq!(
        c.objects
            .iter()
            .map(|o| (o.combo_index, o.number))
            .collect::<Vec<_>>(),
        [(1, 1), (1, 2), (2, 1)]
    );
    // C# increments ComboIndexWithOffsets before picking the first colour.
    assert_eq!(c.objects[0].map_colour, Some([255, 17, 17]));
    assert_eq!(c.objects[2].map_colour, Some([50, 110, 220]));
}

#[test]
fn old_replay_files_remain_untouched() {
    let (_dir, mut app) = map();
    let c = Chart::load(&app.lib.files[0]).unwrap();
    let original = app.lib.dir.join(format!("v1-{}.json", c.id));
    std::fs::write(&original, b"old").unwrap();
    app.lib.save(0, 123, vec![Frame::default()]).unwrap();
    assert_eq!(std::fs::read(&original).unwrap(), b"old");
    assert_eq!(app.lib.read(&c).unwrap().last, 123);
}

#[test]
fn drain_rates_match_reference_and_misses_fail() {
    let (_temp, app) = map();
    for (i, expected) in [3.0517578125e-5, 4.57763671875e-5, 3.4332275390625e-5]
        .into_iter()
        .enumerate()
    {
        let chart = Chart::load(&app.lib.files[i]).unwrap();
        assert_eq!(chart.drain.rate, expected, "{}", chart.info.version);
        let mut g = Game::default();
        g.step(
            &chart,
            Frame {
                ms: 1999.,
                ..Default::default()
            },
        );
        assert_eq!(g.health.value, 1.);
        g.step(
            &chart,
            Frame {
                ms: chart.info.duration_ms + 1000.,
                ..Default::default()
            },
        );
        assert!(g.health.failed, "{}", chart.info.version);
        assert_eq!(g.health.value, 0.);
        let frozen = g.stats.clone();
        g.step(
            &chart,
            Frame {
                ms: chart.info.duration_ms + 2000.,
                ..Default::default()
            },
        );
        assert_eq!(g.stats, frozen);
    }
}
#[test]
fn stationary_gaps_no_drain_before_first_note_or_during_break() {
    let (_temp, app) = map();
    let source = &app.lib.files[0];
    let file = source.with_file_name("break.osu");
    let base = std::fs::read_to_string(source).unwrap();
    let (head, _) = base.split_once("[HitObjects]").unwrap();
    let header = head.replace("[TimingPoints]", "[Events]\n2,3500,7900\n\n[TimingPoints]");
    std::fs::write(
        &file,
        format!("{header}[HitObjects]\n100,100,2000,1,0\n100,100,3000,1,0\n100,100,8200,1,0\n"),
    )
    .unwrap();
    let c = Chart::load(&file).unwrap();
    let mut game = Game::default();
    game.step(
        &c,
        Frame {
            ms: 3200.,
            ..Default::default()
        },
    );
    let value = game.health.value;
    assert!(value < 1. && value > 0.);
    game.step(
        &c,
        Frame {
            ms: 8150.,
            ..Default::default()
        },
    );
    assert_eq!(value, game.health.value);
}
#[test]
fn raw_events_across_a_long_frame_match_individual_render_updates() {
    use ritsu_framework::{GameplayInput, GameplayInputKind::Button};
    let run = |batched: bool| {
        let (_temp, mut app) = map();
        let chart = Chart::load(&app.lib.files[0]).unwrap();
        let mut events = vec![];
        for (i, obj) in chart.objects.iter().take(3).enumerate() {
            for (offset, pressed) in [(0., true), (7., false)] {
                events.push(GameplayInput {
                    ms: obj.start + offset,
                    pos: obj.pos,
                    kind: Button {
                        mask: 1 << (i % 2),
                        pressed,
                    },
                });
            }
        }
        app.chart = Some(chart.into());
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(512., 384.));
        if batched {
            app.raw_events(events, rect, 3100.)
        } else {
            for event in events {
                app.raw_events(vec![event], rect, event.ms)
            }
            app.raw_events(vec![], rect, 3100.);
        }
        assert_eq!(app.game.stats.n300, 3);
        assert_eq!(app.frames.len(), 6);
        (app.game.stats, app.game.health.value, app.frames)
    };
    assert_eq!(run(true), run(false));
}

#[test]
fn raw_debounce_preserves_accepted_timestamps_across_updates() {
    use ritsu_framework::{GameplayInput, GameplayInputKind::Button};
    let run = |batched: bool| {
        let (_temp, mut app) = map();
        let chart = Chart::load(&app.lib.files[0]).unwrap();
        let obj = &chart.objects[0];
        let start = obj.start;
        let events: Vec<_> = [
            (0., true),
            (7., false),
            (12., true),
            (14., false),
            (22., true),
            (30., false),
        ]
        .into_iter()
        .map(|(offset, pressed)| GameplayInput {
            ms: start + offset + 55.,
            pos: obj.pos,
            kind: Button { mask: 1, pressed },
        })
        .collect();
        app.chart = Some(chart.into());
        app.settings.key_debounce = true;
        app.settings.offset_ms = -55;
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(512., 384.));
        if batched {
            app.raw_events(events, rect, start + 35.);
        } else {
            for event in events {
                app.raw_events(vec![event], rect, event.ms - 55.);
            }
            app.raw_events(vec![], rect, start + 35.);
        }
        let frames: Vec<_> = app.frames.iter().map(|f| (f.ms - start, f.keys)).collect();
        assert_eq!(frames, [(0., 1), (7., 0), (22., 1), (30., 0)]);
        assert_eq!(app.game.stats.n300, 1);
        assert_eq!(app.game.input.keys, 0);
        (app.game.stats, app.frames)
    };
    assert_eq!(run(true), run(false));
}

#[test]
fn settings_persist_and_invalid_edits_preserve_previous_values() {
    let legacy: Settings =
        serde_json::from_str(r#"{"keys":["Z","C"],"fps":1000,"fullscreen":true}"#).unwrap();
    assert_eq!(legacy.keys, [90, 67]);
    assert!(legacy.fullscreen);
    let (dir, mut app) = map();
    let mut audio = Audio::default();
    let mut settings = Settings {
        keys: [161, 269],
        offset_ms: 65,
        sensitivity: 1.75,
        fullscreen: true,
        music: 0.34,
        ..Default::default()
    };
    app.command(Action::Settings(settings.clone()), &mut audio)
        .unwrap();
    let expected = settings.clone();
    settings.keys = [82, 82];
    app.command(Action::Settings(settings), &mut audio).unwrap();
    assert!(app.error.is_some());
    assert_eq!(settings::load(dir.path()).unwrap(), expected);
    assert_eq!(app.settings, expected);
}

#[test]
fn universal_offset_advances_gameplay_in_real_milliseconds() {
    let (_dir, app) = map();
    let mut chart = Chart::load(&app.lib.files[0]).unwrap();
    chart.info.catalogue.online_offset_ms = 0;
    for rate in [0.75, 1., 1.5] {
        let mut settings = Settings {
            offset_ms: 4,
            ..Default::default()
        };
        let click = 2000. + rate;
        assert_eq!(
            live::time(&settings, click, &chart, rate),
            2000. + 5. * rate
        );
        settings.offset_ms = -1;
        assert_eq!(live::time(&settings, click, &chart, rate), 2000.);
        settings.map_offset_ms = 7;
        assert_eq!(live::time(&settings, click, &chart, rate), 1993.);
    }
}

#[test]
fn offset_scales_game_coordinates_once_and_filters_mouse_buttons() {
    let (_dir, mut app) = map();
    let mut chart = Chart::load(&app.lib.files[0]).unwrap();
    chart.info.catalogue.online_offset_ms = -20;
    app.settings.offset_ms = -55;
    app.settings.sensitivity = 2.;
    app.settings.mouse_buttons = false;
    let pos = chart.objects[0].pos;
    app.chart = Some(chart.into());
    let events = [4, 1]
        .into_iter()
        .map(|mask| ritsu_framework::GameplayInput {
            ms: 2035.,
            pos: [(pos[0] + 256.) / 2., (pos[1] + 192.) / 2.],
            kind: ritsu_framework::GameplayInputKind::Button {
                mask,
                pressed: true,
            },
        })
        .collect();
    app.raw_events(
        events,
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(512., 384.)),
        2010.,
    );
    let f = app.frames.last().unwrap();
    assert_eq!((f.ms, f.pos, f.keys), (2000., pos, 1));
    assert_eq!(app.game.stats.n300, 1);
    assert_eq!(
        live::time(&app.settings, 12., app.chart.as_ref().unwrap(), 1.),
        0.
    );
}

#[test]
fn legacy_slider_velocity_sample_layers_and_custom_filenames() {
    let (_dir, app) = map();
    let file = app.lib.files[0].with_file_name("samples.osu");
    let base = std::fs::read_to_string(&app.lib.files[0]).unwrap();
    let header = base.split_once("[TimingPoints]").unwrap().0;
    let header = header
        .lines()
        .map(|line| {
            if line.starts_with("SliderMultiplier:") {
                "SliderMultiplier:2.02"
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&file,format!("{header}\n[TimingPoints]\n879,200,4,2,22,52,1,0\n1279,-192.307692307692,4,2,22,52,0,0\n[HitObjects]\n256,128,1279,6,0,L|256:228,1,52.5200000000001,2|0,3:2|2:0,2:0:0:0:\n280,260,1479,1,2,3:2:0:0:\n200,212,1800,1,0,0:0:0:75:click.wav\n")).unwrap();
    let c = Chart::load(&file).unwrap();
    assert_eq!((c.objects[0].end - 36.).ceil(), 1344.);
    let samples = &c.samples[1][0];
    assert!(samples
        .iter()
        .any(|s| s.name == "drum-hitnormal22" && s.volume == 0.52));
    assert!(samples
        .iter()
        .any(|s| s.name == "soft-hitwhistle22" && s.layer == 1));
    assert!(c.samples[2][0]
        .iter()
        .any(|s| s.name == "click.wav" && s.volume == 0.75));
}

#[test]
fn final_note_has_no_unearned_combo_health_bonus() {
    let (_dir, app) = map();
    let chart = Chart::load(&app.lib.files[2]).unwrap();
    let mut game = Game::default();
    for o in &chart.objects {
        game.step(
            &chart,
            Frame {
                ms: o.start,
                pos: o.pos,
                keys: 1,
            },
        );
        game.step(
            &chart,
            Frame {
                ms: o.start + 1.,
                pos: o.pos,
                keys: 0,
            },
        );
    }
    assert!((game.health.value - 0.95234).abs() < 0.00001);
}

#[test]
fn palette_opens_simulation_via_keyboard_and_returns_to_selection() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(dir.path().to_owned(), None).unwrap();
    let mut audio = Audio::default();
    let ctx = Context::default();
    let mut frame =
        |app: &mut App, key: Option<egui::Key>, modifiers: egui::Modifiers, text: &str| {
            let mut raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(720., 540.),
                )),
                modifiers,
                ..Default::default()
            };
            if let Some(key) = key {
                for pressed in [true, false] {
                    raw.events.push(egui::Event::Key {
                        key,
                        physical_key: Some(key),
                        pressed,
                        repeat: false,
                        modifiers,
                    });
                }
            }
            if !text.is_empty() {
                raw.events.push(egui::Event::Text(text.into()));
            }
            let _ = ctx.run(raw, |ctx| app.frame(ctx, &mut audio));
        };
    frame(
        &mut app,
        Some(egui::Key::P),
        egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
        "",
    );
    frame(&mut app, None, egui::Modifiers::NONE, "/simulate");
    frame(&mut app, Some(egui::Key::Enter), egui::Modifiers::NONE, "");
    assert!(app.analysis.is_some());
    frame(&mut app, Some(egui::Key::Escape), egui::Modifiers::NONE, "");
    assert!(app.analysis.is_none());
    assert!(app.screen == Screen::Select);
}

#[test]
fn session_survives_restart_without_applying_to_another_profile() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("local-001");
    let mut app = App::new(path.clone(), None).unwrap();
    app.config.toggle("HD");
    app.session_command("save", "Restart").unwrap();
    drop(app);
    let mut second = App::new(dir.path().join("local-002"), None).unwrap();
    assert!(second.session_command("load", "Restart").is_err());
    let mut first = App::new(path, None).unwrap();
    first.session_command("load", "Restart").unwrap();
    assert!(first.config.active("HD"));
}

/// Every text of a frame, with its middle.
fn texts(ctx: &Context, output: egui::FullOutput) -> Vec<(String, egui::Pos2)> {
    let old = output.shapes.into_iter().filter_map(|s| match s.shape {
        egui::Shape::Text(t) => Some((t.galley.text().to_owned(), t.pos + t.galley.size() * 0.5)),
        _ => None,
    });
    let new = ritsu_framework::ui::painted(ctx).into_iter();
    old.chain(new.map(|t| (t.text, t.rect.center()))).collect()
}

/// Appearance as the player sees it, driven with the mouse.
struct Appearance {
    app: App,
    ctx: Context,
    audio: Audio,
    time: f64,
}

impl Appearance {
    fn open(root: PathBuf) -> Self {
        let mut app = App::new(root, None).unwrap();
        let ctx = Context::default();
        app.ui
            .open_setting(&ctx, &app.settings, "appearance", "skin");
        Self {
            app,
            ctx,
            audio: Audio::default(),
            time: 0.,
        }
    }

    /// Draws one frame. Returns its labels, with the middle of each.
    fn frame(&mut self, events: Vec<Event>) -> Vec<(String, egui::Pos2)> {
        self.time += 0.35;
        let size = egui::vec2(1600., 900.);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
            focused: true,
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let (app, audio) = (&mut self.app, &mut self.audio);
        let output = self.ctx.run(raw, |ctx| app.frame(ctx, audio));
        texts(&self.ctx, output)
    }

    fn labels(&mut self) -> Vec<(String, egui::Pos2)> {
        for _ in 0..3 {
            self.frame(vec![]);
        }
        self.frame(vec![])
    }

    fn click(&mut self, label: &str) {
        let labels = self.labels();
        let pos = labels
            .iter()
            .rfind(|(text, _)| text == label)
            .unwrap_or_else(|| panic!("Missing {label} from {labels:?}"))
            .1;
        self.click_at(pos);
    }

    /// Opens the list of skins.
    fn list(&mut self) {
        self.labels();
        let list = self.ctx.read_response(egui::Id::new(("set", "skin")));
        self.click_at(list.unwrap().rect.center());
    }

    fn click_at(&mut self, pos: egui::Pos2) {
        for pressed in [true, false] {
            self.frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
        }
    }

    fn says(&mut self, part: &str) -> bool {
        self.labels().iter().any(|(text, _)| text.contains(part))
    }
}

fn skin_folder(path: &std::path::Path) {
    std::fs::create_dir_all(path).unwrap();
    std::fs::write(path.join("skin.ini"), b"[General]\nName: Example\n").unwrap();
    image::RgbaImage::from_pixel(8, 8, image::Rgba([50, 230, 120, 255]))
        .save(path.join("cursor.png"))
        .unwrap();
}

#[test]
fn another_skin_can_be_chosen_when_the_current_one_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let root = dir.path().join("local-001");
    drop(App::new(root.clone(), None).unwrap());
    let next = files.path().join("Second");
    skin_folder(&next);
    workshop::select_skin(&root, Some(&next)).unwrap();
    workshop::select_skin(&root, Some(&files.path().join("gone.osk"))).unwrap();
    let mut page = Appearance::open(root.clone());
    // The player learns which one is missing.
    let error = page.app.error.clone().unwrap();
    let folder = files.path().file_name().unwrap().to_string_lossy();
    assert_eq!(
        error,
        format!("gone.osk is no longer in {folder}. Using Argon until you choose another skin.")
    );
    page.list();
    page.click("Second");
    page.frame(vec![]);
    assert_eq!(page.app.skin_source.as_ref(), Some(&next));
    assert_eq!(page.app.error, None);
    assert_eq!(App::new(root, None).unwrap().skin_source, Some(next));
}

#[test]
fn a_skin_that_cannot_be_used_says_why_and_keeps_the_current_one() {
    let dir = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let root = dir.path().join("local-001");
    drop(App::new(root.clone(), None).unwrap());
    let (good, broken) = (files.path().join("Good"), files.path().join("Broken.osk"));
    skin_folder(&good);
    std::fs::write(&broken, b"not an archive").unwrap();
    workshop::select_skin(&root, Some(&broken)).unwrap();
    workshop::select_skin(&root, Some(&good)).unwrap();
    let mut page = Appearance::open(root);
    page.list();
    page.click("Broken");
    assert!(
        page.says("Broken.osk was not loaded."),
        "{:?}",
        page.labels()
    );
    assert!(page.app.ui.settings_open());
    assert_eq!(page.app.skin_source, Some(good));
}

#[test]
fn a_skin_of_the_linked_lazer_folder_is_chosen_like_any_other() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("local-001");
    drop(App::new(root.clone(), None).unwrap());
    let source = dir.path().join("source");
    skin_folder(&source);
    // The way osu!lazer keeps it: each file under its hash.
    let store = dir.path().join("files");
    let mut files = std::collections::BTreeMap::new();
    for (name, c) in [("skin.ini", "a"), ("cursor.png", "b")] {
        let hash = c.repeat(64);
        let to = lazer::hashed(&store, &hash).unwrap();
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(source.join(name), to).unwrap();
        files.insert(name, hash);
    }
    let id = "0f8fad5b-d9cb-469f-a165-70867728950e";
    let row = serde_json::json!({"id": id, "name": "WhiteCat", "files": files});
    lazer::skins::keep(&root, &store, row.to_string().as_bytes()).unwrap();
    let mut page = Appearance::open(root.clone());
    page.app.stable_skins = None;
    page.list();
    // Another copy may carry the same name.
    assert!(page.says("osu!lazer"));
    page.click("WhiteCat · osu!lazer");
    page.frame(vec![]);
    let chosen = page.app.skin_source.clone().unwrap();
    assert_eq!(ritsu_client::skin_name(&chosen), "WhiteCat");
    drop(page);
    assert_eq!(
        App::new(root.clone(), None).unwrap().skin_source,
        Some(chosen)
    );
    std::fs::remove_dir_all(&store).unwrap();
    let app = App::new(root, None).unwrap();
    assert_eq!(
        app.error.as_deref(),
        Some(
            "WhiteCat was not loaded. Its files are no longer in osu!lazer. \
             Using Argon until you choose another skin."
        )
    );
}

#[test]
fn the_skins_of_osu_stable_are_offered_until_they_are_listed() {
    const OFFER: &str = "Add my osu!stable skins";
    let dir = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let stable = files.path().join("Skins");
    skin_folder(&stable.join("First"));
    skin_folder(&stable.join("Second"));
    let mut page = Appearance::open(dir.path().join("local-001"));
    page.app.stable_skins = None;
    page.app.skins_ready = false;
    assert!(!page.says(OFFER));
    page.app.stable_skins = Some(stable.clone());
    page.app.skins_ready = false;
    page.click(OFFER);
    assert!(!page.says(OFFER));
    // Nothing changes before the player chooses one.
    assert_eq!(page.app.skin_source, None);
    page.list();
    page.click("Second");
    page.frame(vec![]);
    assert_eq!(page.app.skin_source, Some(stable.join("Second")));
}

#[test]
fn map_and_score_order_survive_reopening_only_the_same_profile() {
    use ritsu_contracts::song_select::{MapGroup, MapOrder, MapSort, ScoreSort};
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("first");
    let mut app = App::new(path.clone(), None).unwrap();
    let order = MapOrder {
        sort: MapSort::Bpm,
        group: MapGroup::Difficulty,
        reverse: true,
        reverse_groups: true,
        reverse_collection: true,
    };
    app.ui.restore_map_order(order);
    app.save_map_order();
    let mut look = app.settings.song_select;
    look.sort = ScoreSort::Pp;
    look.reversed = true;
    app.command(Action::SongSelect(look), &mut Audio::default())
        .unwrap();
    drop(app);
    let restored = App::new(path, None).unwrap();
    assert_eq!(restored.ui.map_order(), order);
    assert_eq!(restored.settings.song_select, look);
    let fresh = App::new(root.path().join("second"), None).unwrap();
    assert_eq!(fresh.ui.map_order(), MapOrder::default());
    assert_eq!(fresh.settings.song_select.sort, ScoreSort::Score);
}
