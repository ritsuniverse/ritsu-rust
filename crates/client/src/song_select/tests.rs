use super::*;
use ritsu_contracts::{Settings, Stats, interface::Placement};

pub(crate) fn select_view<'a>(
    maps: &'a [MapInfo],
    settings: &'a Settings,
    stats: &'a Stats,
) -> View<'a> {
    View {
        retries: 0,
        failure_progress: None,
        screen: Screen::Select,
        settings,
        maps,
        selected: 1,
        library_revision: 1,
        cover: None,
        lazer_detected: &[],
        lazer_linked: None,
        lazer_busy: false,
        sources: &[],
        stats,
        replay: false,
        can_replay: false,
        review: {
            static EMPTY: std::sync::LazyLock<ritsu_contracts::ReplayReview> =
                std::sync::LazyLock::new(Default::default);
            &EMPTY
        },
        replay_speed: 1.,
        replay_duration_ms: 0.,
        mods: 16,
        score_multiplier: 1.,
        config: {
            static HR: ritsu_contracts::profiles::PlayConfig =
                ritsu_contracts::profiles::PlayConfig::standard(16);
            &HR
        },
        error: None,
        time_ms: 0.,
        first_hit_ms: 0.,
        preempt_ms: 0.,
        radius: 0.,
        cursor: [0., 0.],
        objects: &[],
        last_hit: None,
        timing: &[],
        windows: [0.; 3],
        leaving: &[],
        beat: None,
        presses: [0; 4],
        hits: &[],
        spinner_progress: 0.,
        spinner_angle: 0.,
        spinner_rpm: 0.,
        health: 1.,
        break_progress: 0.,
        failed: false,
        keys: 0,
        pressed: false,
        tracking: false,
    }
}

pub(crate) fn fixture_map() -> MapInfo {
    MapInfo {
        catalogue: Default::default(),
        source: String::new(),
        difficulty: None,
        favorite: false,
        title: "First".into(),
        artist: "Ritsu".into(),
        version: "Mixed".into(),
        creator: "Fixture".into(),
        duration_ms: 5000.,
        count: 3,
        best: 123,
    }
}

#[test]
fn previous_uses_listening_history_across_jumps_but_not_across_libraries() {
    let tracks = [
        fixture_map(),
        MapInfo {
            version: "Second difficulty".into(),
            ..fixture_map()
        },
        MapInfo {
            title: "Skipped".into(),
            ..fixture_map()
        },
        MapInfo {
            title: "Chosen".into(),
            ..fixture_map()
        },
    ];
    let mut history = crate::media::ListeningHistory::default();
    for index in [0, 1, 3, 2] {
        history.observe(7, &tracks, Some(index));
    }
    assert_eq!(history.previous(&tracks, 2), Some(3));
    history.returning = Some(3);
    history.observe(7, &tracks, None);
    history.observe(7, &tracks, Some(3));
    assert_eq!(history.previous(&tracks, 3), Some(1));
    history.returning = Some(1);
    history.observe(7, &tracks, Some(1));
    assert_eq!(history.previous(&tracks, 1), None);
    history.observe(7, &tracks, Some(3));
    history.observe(8, &tracks, Some(2));
    assert_eq!(history.previous(&tracks, 2), None);
}

// Exercise the normal input path, without dispatching actions to the desktop,
// writing a favourite, refreshing the library or actually starting a song.
#[test]
fn stable_controls_follow_their_artwork_after_resize() {
    let dir = tempfile::tempdir().unwrap();
    let mut client = Client::default();
    if let Some(real) = std::env::var_os("RITSU_TEST_STABLE") {
        client.set_skin(Some(std::path::Path::new(&real))).unwrap();
    } else {
        for (file, w, h) in [
            ("selection-mode.png", 1143, 930),
            ("mode-osu-small.png", 2200, 1450),
            ("menu-back.png", 272, 91),
        ] {
            image::RgbaImage::new(w, h)
                .save(dir.path().join(file))
                .unwrap();
        }
        client.set_skin(Some(dir.path())).unwrap();
    }
    let ctx = Context::default();
    let maps = [
        MapInfo {
            title: "Another".into(),
            ..fixture_map()
        },
        fixture_map(),
    ];
    let mut settings = Settings::default();
    settings.interface.select("Stable");
    let stats = Stats::default();
    let mut view = select_view(&maps, &settings, &stats);
    view.lazer_linked = Some(dir.path());
    view.mods = 0;
    for size in [
        vec2(1280., 800.),
        vec2(1024., 768.),
        vec2(1600., 720.),
        vec2(1280., 720.),
    ] {
        let outer = Rect::from_min_size(egui::Pos2::ZERO, size);
        let unit = (size.x / 1366.).min(size.y / 768.);
        let click = |client: &mut Client, x: f32, y: f32| {
            let pos = egui::pos2(
                (size.x - 1366. * unit) * 0.5 + x * unit,
                if y < 0. { size.y + y * unit } else { y * unit },
            );
            let mut action = Action::None;
            for pressed in [None, Some(true), Some(false)] {
                let mut events = vec![egui::Event::PointerMoved(pos)];
                if let Some(pressed) = pressed {
                    events.push(egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    });
                }
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(outer),
                        max_texture_side: Some(8192),
                        events,
                        ..Default::default()
                    },
                    |ctx| {
                        action = client.show(ctx, &view);
                    },
                );
            }
            action
        };
        for (x, y) in [(965., 39.), (1240., 39.), (1120., 39.), (792., 66.)] {
            click(&mut client, x, y);
            assert!(
                ctx.memory(|m| m.any_popup_open()),
                "popup at {x},{y} {size:?}"
            );
            click(&mut client, 540., 290.);
            assert!(!ctx.memory(|m| m.any_popup_open()));
        }
        click(&mut client, 1170., 96.);
        assert!(ctx.wants_keyboard_input());
        click(&mut client, 540., 290.);
        for tab in 1..=4 {
            click(&mut client, 791. + tab as f32 * 119., 66.);
            assert_eq!(client.search_index.tab(), Some(tab), "{size:?}");
        }
        click(&mut client, 355., 51.);
        assert!(!client.preview_enabled());
        click(&mut client, 355., 51.);
        assert!(client.preview_enabled());
        assert!(matches!(click(&mut client, 410., 51.), Action::Favorite(1)));
        click(&mut client, 344., 128.);
        assert!(client.song.details);
        click(&mut client, 344., 128.);
        assert!(!client.song.details);
        assert!(matches!(click(&mut client, 431., -39.), Action::Select(0)));
        let chrome = classic::Chrome::load(&ctx, client.game.skin.selection(true));
        let two_rows = chrome
            .mode_button
            .decoration
            .as_ref()
            .is_some_and(|im| im.two_rows);
        if two_rows {
            click(&mut client, 1100., -60.);
            assert!(client.settings_open());
            client.settings = Default::default();
            client.song.random_history.push_front(0);
            assert!(matches!(click(&mut client, 1020., -28.), Action::Select(0)));
        }
        if chrome.composite() {
            let (refresh, limit, chat) = if two_rows {
                ((987., -60.), (1120., -26.), (1240., -45.))
            } else {
                ((980., -40.), (1070., -37.), (1163., -37.))
            };
            assert!(matches!(
                click(&mut client, refresh.0, refresh.1),
                Action::RefreshLazer
            ));
            assert!(matches!(
                click(&mut client, limit.0, limit.1),
                Action::Settings(_)
            ));
            click(&mut client, chat.0, chat.1);
            assert!(client.song.notice.as_ref().unwrap().0.contains("no chat"));
            assert!(matches!(click(&mut client, 1250., -118.), Action::Play));
        }
        click(&mut client, 353., -39.);
        assert!(client.song.mods_open);
        client.song.mods_open = false;
        click(&mut client, 510., -39.);
        assert!(client.song.options);
        client.song.options = false;
        if two_rows {
            click(&mut client, 254., -60.);
        } else {
            click(&mut client, 290., -70.);
        }
        assert!(
            client.song.modes && !client.settings_open(),
            "mode {size:?}"
        );
        click(&mut client, 600., 100.);
        assert!(!client.song.modes);
        client.settings = Default::default();
        click(&mut client, 740., -55.);
        assert!(client.profile_open(), "{size:?}");
        client.close_profile();
        click(&mut client, 100., -40.);
        assert!(client.home);
        client.home = false;
    }
}

#[test]
fn setup_keeps_source_and_skin_until_explicit_user_actions() {
    let settings = Settings::default();
    let stats = Stats::default();
    let maps = [fixture_map(), fixture_map()];
    let mut view = select_view(&maps, &settings, &stats);
    view.lazer_linked = Some(std::path::Path::new("Example"));
    for size in [vec2(1280., 720.), vec2(480., 560.)] {
        let ctx = Context::default();
        let mut client = Client::default();
        let input = |client: &mut Client, key: Option<Key>| {
            let mut action = Action::None;
            let events = key
                .into_iter()
                .flat_map(|key| {
                    [true, false].map(|pressed| egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: Default::default(),
                    })
                })
                .collect();
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    action = client.show(ctx, &view);
                },
            );
            action
        };
        client.first_run_setup(&settings);
        assert!(matches!(input(&mut client, None), Action::None));
        for page in 1..6 {
            assert!(matches!(input(&mut client, Some(Key::Enter)), Action::None));
            assert!(client.settings_open());
            if page == 2 {
                // Looking for the other clients only reads.
                let look = ritsu_contracts::clients::Ask::Look;
                assert!(matches!(input(&mut client, None), Action::Client(ask) if ask == look));
            }
        }
        assert!(matches!(
            input(&mut client, Some(Key::Enter)),
            Action::Settings(_)
        ));
        assert!(!client.settings_open());
        client.open_settings(&settings);
        client.settings.begin_setup(false);
        input(&mut client, None);
        assert!(matches!(
            input(&mut client, Some(Key::Escape)),
            Action::None
        ));
        assert!(client.settings_open());
        input(&mut client, Some(Key::Escape));
        assert!(!client.settings_open());
    }
}

#[test]
fn switching_layouts_preserves_playback_filters_and_mods_even_when_hidden() {
    let ctx = Context::default();
    let mut client = Client {
        search: "mixed".into(),
        ..Client::default()
    };
    client.song.details = true;
    let map = fixture_map();
    let maps = [
        MapInfo {
            version: "Easy".into(),
            ..map.clone()
        },
        map,
    ];
    let mut tracks = maps.to_vec();
    let mut songs = Client::default();
    let mut next = |tracks: &[MapInfo], at| songs.next_song(tracks, tracks.len() as u64, at, false);
    assert_eq!(next(&tracks, 0), None);
    tracks.push(MapInfo {
        title: "Another".into(),
        ..tracks[0].clone()
    });
    assert_eq!(next(&tracks, 0), Some(2));
    assert_eq!(next(&tracks, 2), Some(0));
    let mut settings = Settings::default();
    let mut generation = None;
    for name in ["Lazer", "Stable", "Hidden", "Lazer"] {
        if name == "Hidden" {
            assert!(settings.interface.create(name));
            for slot in Slot::FIXED {
                assert!(settings.interface.set_placement(
                    slot,
                    Placement {
                        visible: false,
                        ..Default::default()
                    }
                ));
            }
        } else {
            assert!(settings.interface.select(name));
        }
        if name == "Stable" {
            assert!(!settings.interface.placement(Slot::TopBar).visible);
        }
        if name == "Lazer" {
            assert!(settings.interface.placement(Slot::TopBar).visible);
        }
        let stats = Stats::default();
        let view = View {
            mods: 16,
            ..select_view(&maps, &settings, &stats)
        };
        let mut input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1024., 768.))),
            ..Default::default()
        };
        if name == "Hidden" {
            input.events.push(egui::Event::Key {
                key: Key::Enter,
                physical_key: Some(Key::Enter),
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            });
        }
        let _ = ctx.run(input, |ctx| {
            let action = client.show(ctx, &view);
            if name == "Hidden" {
                assert!(matches!(action, Action::Play));
            } else {
                assert!(matches!(action, Action::None));
            }
        });
        assert_eq!(client.search_index.matches, [1]);
        assert_eq!(client.search, "mixed");
        assert_eq!(
            *generation.get_or_insert(client.search_index.generation()),
            client.search_index.generation()
        );
        assert_eq!(view.mods, 16);
        assert_eq!(client.song.last, Some(1));
        assert!(client.song.details);
        assert!(client.preview_enabled());
        if name == "Stable" {
            client.set_transport(Some((12.0, 65.0, false)));
            for (key, open) in [(Key::F6, true), (Key::Escape, false)] {
                let raw = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1024., 768.))),
                    events: [true, false]
                        .into_iter()
                        .map(|pressed| egui::Event::Key {
                            key,
                            physical_key: Some(key),
                            pressed,
                            repeat: false,
                            modifiers: Default::default(),
                        })
                        .collect(),
                    ..Default::default()
                };
                let _ = ctx.run(raw, |ctx| {
                    assert!(matches!(client.show(ctx, &view), Action::None));
                });
                assert_eq!(topbar::is_open(&ctx), open);
                assert!(client.in_selection());
            }
        }
    }
}

#[test]
fn the_mode_strip_of_stable_launches_play_and_advanced() {
    let maps = [fixture_map(), fixture_map()];
    let stats = Stats::default();
    // The 4.0 screen has its own controls, tested with it.
    let preset = "Stable";
    for size in [vec2(1366., 768.), vec2(600., 900.)] {
        let mut client = Client::default();
        client.select_ruleset(Ruleset::Mania, 0, &[(1, "NF")]);
        let mut settings = Settings::default();
        settings.interface.select(preset);
        let view = select_view(&maps, &settings, &stats);
        let ctx = Context::default();
        let outer = Rect::from_min_size(egui::Pos2::ZERO, size);
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(outer),
                ..Default::default()
            },
            |ctx| {
                let _ = client.show(ctx, &view);
            },
        );
        let top = topbar::selection_height(&ctx, settings.interface.placement(Slot::TopBar));
        let ranking = frames(outer, top, &settings.interface, OPEN)[3].1;
        let mut click = |x| {
            let pos = ranking.min + vec2(x, 49.) * (ranking.width() / 625.);
            let mut action = Action::None;
            for pressed in [None, Some(true), Some(false)] {
                let mut events = vec![egui::Event::PointerMoved(pos)];
                if let Some(pressed) = pressed {
                    events.push(egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    });
                }
                let _ = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(outer),
                        events,
                        ..Default::default()
                    },
                    |ctx| action = client.show(ctx, &view),
                );
            }
            action
        };
        assert!(matches!(click(357.), Action::ModeAdvanced), "{preset}");
        assert!(matches!(click(506.), Action::Play), "{preset}");
    }
}

#[test]
fn mode_mods_toggle_with_f1_and_block_play_until_closed() {
    let mut client = Client::default();
    client.select_ruleset(Ruleset::Taiko, 0, &[(1, "NF")]);
    let maps = [fixture_map(), fixture_map()];
    let settings = Settings::default();
    let stats = Stats::default();
    let view = select_view(&maps, &settings, &stats);
    let ctx = Context::default();
    for (key, open) in [(Key::F1, true), (Key::Enter, true), (Key::F1, false)] {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1280., 720.))),
            events: [true, false]
                .into_iter()
                .map(|pressed| egui::Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat: false,
                    modifiers: Default::default(),
                })
                .collect(),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            assert!(matches!(client.show(ctx, &view), Action::None));
        });
        assert_eq!(client.song.mods_open, open);
    }
}

#[test]
fn stable_lists_the_scores_of_the_other_sets() {
    use ritsu_contracts::song_select::{Score, Song};
    let score = |player: &str, points, index| Score {
        player: player.into(),
        own: index == Some(0),
        points,
        accuracy: 97.5,
        combo: 420,
        grade: "A",
        index,
        ..Default::default()
    };
    let mut client = Client::default();
    client.set_song(Song {
        scores: vec![score("Me", 700_000, Some(0)), score("Other", 900_000, None)].into(),
        ..Default::default()
    });
    let maps = [fixture_map(), fixture_map()];
    let mut settings = Settings::default();
    assert!(settings.choose_interface("Stable"));
    let stats = Stats::default();
    let ctx = Context::default();
    let frame = |settings: &Settings, client: &mut Client, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(1366., 768.))),
            events,
            ..Default::default()
        };
        let output = ctx.run(input, |ctx| {
            client.show(ctx, &select_view(&maps, settings, &stats));
        });
        // This screen writes with egui itself.
        let mut texts: Vec<String> = ritsu_framework::ui::painted(&ctx)
            .into_iter()
            .map(|t| t.text)
            .collect();
        for shape in output.shapes {
            if let egui::Shape::Text(text) = shape.shape {
                texts.push(text.galley.text().to_owned());
            }
        }
        move |text: &str| texts.iter().filter(|t| t.contains(text)).count()
    };
    let _ = frame(&settings, &mut client, vec![]);
    let seen = frame(&settings, &mut client, vec![]);
    assert!(seen("Other") > 0 && seen("900,000") > 0);
    // In the list, and under it.
    let mine = seen("700,000");
    settings.song_select.all_profiles = false;
    let seen = frame(&settings, &mut client, vec![]);
    assert!(seen("Other") == 0 && seen("700,000") == mine);
    // The mods are those of the other sets.
    client.open_mods();
    let _ = frame(&settings, &mut client, vec![]);
    let seen = frame(&settings, &mut client, vec![]);
    assert!(seen("Double Time") > 0 && seen("700,000") == 0);
    let key = egui::Event::Key {
        key: Key::F1,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    };
    let _ = frame(&settings, &mut client, vec![key]);
    assert!(!client.song.mods_open);
}
