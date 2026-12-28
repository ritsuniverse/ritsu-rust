use super::*;
#[test]
fn mode_presets_restore_filters_preserve_standard_and_reject_invalid_settings() {
    use ritsu_contracts::mods::{HD, NC};
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(dir.path().into(), None).unwrap();
    app.config.toggle("HD");
    app.session_command("save", "Standard").unwrap();
    let standard = app.config.clone();
    let legacy = serde_json::to_value(&standard).unwrap();
    assert_eq!(
        serde_json::to_value(&read(dir.path()).unwrap()[0].config).unwrap(),
        legacy
    );
    for (mode, extra, converted, keys) in [
        (Ruleset::Taiko, ritsu_core::taiko::SWAP, Some(false), None),
        (Ruleset::Catch, ritsu_core::catch::MIRROR, Some(true), None),
        (
            Ruleset::Mania,
            ritsu_core::mania::KEY_FLAGS[3],
            None,
            Some(4),
        ),
    ] {
        let bits = extra | HD | NC;
        let name = format!("{mode:?}");
        app.switch_mode(mode).unwrap();
        app.set_mode_bits(bits);
        Client::prepare_mode_filters(mode, bits, converted, keys).unwrap()(&mut app.ui);
        app.session_command("save", &name).unwrap();
        let (preset, label) = app.session_choices().unwrap().pop().unwrap();
        assert_eq!(preset, name);
        assert!(label.starts_with(&format!("osu!{}", name.to_lowercase())));
        assert!(label.contains("NC") && !label.contains("DT"));
        app.set_mode_bits(0);
        app.session_command("load", "Standard").unwrap();
        assert_eq!(app.modes.mode, None);
        assert_eq!(app.config, standard);
        let mut bad = read(dir.path()).unwrap().pop().unwrap();
        for (invalid, invalid_keys) in [(512, None), (64 | 256, None), (0, Some(19))] {
            bad.config = Setup::Mode {
                mode,
                mods: invalid,
                rate: None,
                converted,
                keys: invalid_keys,
            };
            assert!(app.load_session(&bad).is_err());
            assert_eq!(app.modes.mode, None);
        }
        app.session_command("load", &name).unwrap();
        assert_eq!(app.modes.mode, Some(mode));
        assert_eq!(app.mode_bits(), bits);
        assert_eq!(app.ui.session_mode_filters(), (converted, keys));
        assert_eq!(app.config, standard);
    }
}

#[test]
fn round_trip_is_profile_local_and_checks_skin_before_changing_mods() {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    app.config.toggle("HD");
    app.settings.show_keys = true;
    app.settings.show_hud = false;
    app.session_command("save", "Training").unwrap();
    assert!(app.session_command("save", "training").is_err());
    assert!(read(&root.path().join("other")).unwrap().is_empty());
    let saved = read(root.path()).unwrap().remove(0);
    app.config.toggle("HD");
    app.settings.show_keys = false;
    app.settings.show_hud = true;
    let mut missing = saved.clone();
    missing.skin = Some(root.path().join("missing.osk"));
    assert!(app.load_session(&missing).is_err());
    assert!(!app.config.active("HD"));
    app.session_command("load", "Training").unwrap();
    assert!(app.config.active("HD") && app.settings.show_keys && !app.settings.show_hud);
    app.choose_session(&saved, true).unwrap();
    assert!(app.session_choices().unwrap().is_empty());
    assert!(app.choose_session(&saved, false).is_err());
    atomic(&root.path().join(FILE), b"broken").unwrap();
    assert!(app.session_command("save", "Another").is_err());
    assert_eq!(std::fs::read(root.path().join(FILE)).unwrap(), b"broken");
}
#[test]
fn narrow_bpm_modal_rejects_stale_mods() {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    app.bpm_command("150").unwrap();
    let ctx = Context::default();
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(640., 480.),
            )),
            ..Default::default()
        },
        |ctx| app.show_session_dialog(ctx),
    );
    let Some(Task::Tempo(t)) = app.sessions.task.take() else {
        panic!()
    };
    app.config.toggle("HD");
    assert!(t.apply(&mut app, "150").is_err());
    assert!(app.config.active("HD"));
}

#[test]
fn custom_rate_round_trips_and_tracks_mod_toggles() {
    use ritsu_contracts::mods::{DT, HD, HT};
    let root = tempfile::tempdir().unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    for mode in [Ruleset::Taiko, Ruleset::Catch, Ruleset::Mania] {
        app.switch_mode(mode).unwrap();
        let name = format!("{mode:?}");
        app.set_mode_rate(1.25).unwrap();
        app.toggle_mode_mod(HD).unwrap();
        assert_eq!(app.mode_rate(), 1.25);
        assert_eq!(app.mode_bits(), DT | HD);
        app.session_command("save", &name).unwrap();
        app.toggle_mode_mod(HT).unwrap();
        assert_eq!(app.mode_rate(), 0.75);
        app.session_command("load", &name).unwrap();
        assert_eq!(app.mode_rate(), 1.25);
        app.set_mode_rate(0.84).unwrap();
        assert_eq!(app.mode_bits(), HT | HD);
        app.set_mode_rate(1.).unwrap();
        assert_eq!(app.mode_bits(), HD);
    }
}
