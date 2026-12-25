use super::*;

#[test]
fn drag_preview_once_then_undo() {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    let path = root.path().join("skin.2");
    std::fs::create_dir(&path).unwrap();
    let mut pixels = image::RgbaImage::new(280, 80);
    for y in 4..70 {
        for x in 20..115 {
            pixels.put_pixel(x, y, image::Rgba([255, 0, 50, 175]));
        }
    }
    pixels.save(path.join("scorebar-bg.png")).unwrap();
    app.skin_source = Some(path);
    let mut session = Session::open(&mut app).unwrap();
    session.panel.library = false;
    session.panel.category = ritsu_client::workshop::Category::Elements;
    session.panel.canvas.snap = false;
    let ctx = Context::default();
    let run = |s: &mut Session, events, app: &mut App| {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280., 800.),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            s.update(ctx, &mut app.ui, &mut app.sounds_dirty).unwrap();
        });
    };
    for _ in 0..3 {
        run(&mut session, vec![], &mut app);
    }
    let area = session.heads[0].rect.unwrap();
    let scale = (area.width() / 1024.).min(area.height() / 768.);
    let start = area.min + egui::vec2(50., 25.) * scale;
    let end = start + egui::vec2(86., 4.) * scale;
    let click = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    run(
        &mut session,
        vec![Event::PointerMoved(start), click(start, true)],
        &mut app,
    );
    run(
        &mut session,
        vec![Event::PointerMoved(start.lerp(end, 0.5))],
        &mut app,
    );
    run(&mut session, vec![Event::PointerMoved(end)], &mut app);
    run(&mut session, vec![click(end, false)], &mut app);
    let e = session.editor.as_mut().unwrap();
    assert_eq!(e.groups()[0].offset, [86, 4]);
    assert!(e.undo());
    assert_eq!(e.groups()[0].offset, [0, 0]);
    assert!(!e.undo());
    std::fs::write(
        app.skin_source.as_ref().unwrap().join("new-file.txt"),
        b"new revision",
    )
    .unwrap();
    assert!(session.save(&mut app.ui).is_err());
    assert!(!root.path().join("workshop-v1.json").exists());
    assert!(!app.lib.has(app.selected));
}

#[test]
fn hud_drag_group_undo_and_save_roundtrip() {
    use ritsu_client::layout::HudKind;
    let root = tempfile::tempdir().unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    let mut s = Session::open(&mut app).unwrap();
    s.panel.library = false;
    s.panel.canvas.snap = false;
    let ctx = Context::default();
    let mut frame = |session: &mut Session, events: Vec<Event>, mods: egui::Modifiers| {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280., 800.),
            )),
            events,
            modifiers: mods,
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            assert!(!session
                .update(ctx, &mut app.ui, &mut app.sounds_dirty)
                .unwrap());
        });
    };
    for _ in 0..3 {
        frame(&mut s, vec![], Default::default());
    }
    let loads = ritsu_client::texture_loads();
    let item = |s: &Session, kind| {
        s.heads[0]
            .state
            .hud_items()
            .iter()
            .find(|i| i.kind == kind)
            .unwrap()
            .clone()
    };
    let first = item(&s, HudKind::Combo);
    let start = first.hit_center();
    let end = start + egui::vec2(75., -62.);
    let click = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(
        &mut s,
        vec![Event::PointerMoved(start), click(start, true)],
        Default::default(),
    );
    frame(
        &mut s,
        vec![Event::PointerMoved(start.lerp(end, 0.5))],
        Default::default(),
    );
    frame(&mut s, vec![Event::PointerMoved(end)], Default::default());
    frame(&mut s, vec![click(end, false)], Default::default());
    assert!(s.panel.canvas.is_selected(&first.id));
    assert!(item(&s, HudKind::Combo).hit_center().distance(end) < 0.01);
    let moved = s.sources.edits.clone();
    assert!(!moved.is_empty());
    let mut shortcut = |s: &mut Session, key: egui::Key, shift| {
        let modifiers = egui::Modifiers {
            command: true,
            ctrl: true,
            shift,
            ..Default::default()
        };
        let press = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        frame(s, vec![press(true), press(false)], modifiers);
    };
    shortcut(&mut s, egui::Key::Z, false);
    assert!(s.sources.edits.is_empty());
    shortcut(&mut s, egui::Key::Y, false);
    assert_eq!(s.sources.edits, moved);
    let score = item(&s, HudKind::Score);
    s.panel.canvas.select(&score.id, true);
    shortcut(&mut s, egui::Key::G, false);
    assert_eq!(s.sources.edits.members(&first.id).len(), 2);
    shortcut(&mut s, egui::Key::G, true);
    assert_eq!(s.sources.edits, moved);
    shortcut(&mut s, egui::Key::Z, false);
    assert_eq!(s.sources.edits.members(&first.id).len(), 2);
    assert_eq!(loads, ritsu_client::texture_loads());
    let mut edit = score.edit;
    edit.rotation = 23.;
    edit.scale = [1.25, 0.85];
    edit.anchor = [0., 1.];
    edit.origin = [0., 0.];
    assert!(s.sources.edits.set(&score, edit));
    s.save(&mut app.ui).unwrap();
    let reopened = Session::open(&mut app).unwrap();
    assert_eq!(reopened.sources.edits, s.sources.edits);
    let saved = reopened.sources.edits.get(&score.id, score.geometry);
    assert_eq!(saved.rotation, 23.);
    assert_eq!(saved.anchor, edit.anchor);
    assert_eq!(saved.origin, edit.origin);
    assert_eq!(saved.scale, edit.scale);
    assert_eq!(reopened.sources.edits.members(&score.id).len(), 2);
    assert!(!app.lib.has(app.selected));
}

#[test]
fn isolated_session_survives_seek_and_rejects_stale_saves() {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    let mut session = Session::open(&mut app).unwrap();
    session.panel.library = false;
    session.panel.pair = true;
    let ctx = Context::default();
    let run = |s: &mut Session, app: &mut App, width| {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, 700.),
            )),
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            assert!(!s.update(ctx, &mut app.ui, &mut app.sounds_dirty).unwrap());
        });
    };
    run(&mut session, &mut app, 1280.);
    assert!(session.heads[1].tick > session.heads[0].tick);
    session.panel.time[1] = session.panel.time[0];
    run(&mut session, &mut app, 1280.);
    assert_eq!(session.heads[0].game.stats, session.heads[1].game.stats);
    assert_eq!(session.heads[0].game.input, session.heads[1].game.input);
    assert_eq!(
        session.heads[0].game.health.value,
        session.heads[1].game.health.value
    );
    run(&mut session, &mut app, 800.);
    assert_eq!(app.game.stats, Stats::default());
    assert!(!app.lib.has(app.selected));
    assert_eq!(app.screen, Screen::Select);
    let mut stale = Session::open(&mut app).unwrap();
    session.sources.prefer_skin = true;
    session.save(&mut app.ui).unwrap();
    assert!(stale.save(&mut app.ui).is_err());
    let restored = Session::open(&mut app).unwrap();
    assert!(restored.sources.prefer_skin);
    assert!(!app.lib.has(app.selected));
}

#[test]
fn whitecat_saved_edit_is_per_skin_and_roundtrips_when_available() {
    let Some(skin) = std::env::var_os("RITSU_TEST_WHITECAT") else {
        return;
    };
    let root = tempfile::tempdir().unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    app.skin_source = Some(skin.into());
    let mut session = Session::open(&mut app).unwrap();
    let editor = session.editor.as_mut().unwrap();
    let right = editor
        .groups()
        .iter()
        .enumerate()
        .max_by_key(|(_, g)| g.bounds[0])
        .unwrap()
        .0;
    editor.set_offset(right, [-125, 8]).unwrap();
    let expected = editor.recipe();
    session.sources.progress_group = Some(right);
    session.save(&mut app.ui).unwrap();
    let restored = Session::open(&mut app).unwrap();
    assert_eq!(restored.recipe().unwrap(), expected);
    assert!(restored
        .visuals
        .diagnostic()
        .contains("Native progress translation [-125, 8]"));
    assert!(saved_visuals(root.path(), app.skin_source.as_deref())
        .unwrap()
        .diagnostic()
        .contains("composited scorebar"));
    assert!(!saved_visuals(root.path(), None)
        .unwrap()
        .diagnostic()
        .contains("composited scorebar"));
    assert!(!app.lib.has(app.selected));
}

#[test]
fn song_select_shortcuts_obey_modal_and_selection() {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    let ctx = Context::default();
    let mut frame = |key: egui::Key| {
        let mut action = Action::None;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280., 720.),
                )),
                events: [true, false]
                    .into_iter()
                    .map(|pressed| egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: Default::default(),
                    })
                    .collect(),
                ..Default::default()
            },
            |ctx| action = app.draw(ctx),
        );
        action
    };
    assert!(matches!(frame(egui::Key::F2), Action::Select(1 | 2)));
    assert!(matches!(frame(egui::Key::F1), Action::None));
    // The mods come in with the next frame.
    assert!(matches!(frame(egui::Key::F20), Action::None));
    // A mod counts at once, and Enter closes the mods without playing.
    assert!(matches!(frame(egui::Key::V), Action::ApplyMods(cfg) if cfg.active("AT")));
    assert!(matches!(frame(egui::Key::Enter), Action::None));
    assert!(matches!(frame(egui::Key::F1), Action::None));
    assert!(matches!(frame(egui::Key::F20), Action::None));
    assert!(matches!(frame(egui::Key::Escape), Action::None));
    assert!(matches!(frame(egui::Key::Enter), Action::Play));
    assert!(matches!(frame(egui::Key::F4), Action::None));
}
#[test]
fn menu_to_workshop_and_back_preserves_keys_and_copies_from_a_real_tile() {
    use ritsu_client::workshop::Category;
    let root = tempfile::tempdir().unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    app.ui.home();
    let ctx = Context::default();
    let viewport = Some(Rect::from_min_size(
        egui::Pos2::ZERO,
        egui::vec2(1280., 720.),
    ));
    let keys = |key| {
        [true, false]
            .into_iter()
            .map(|pressed| Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Default::default(),
            })
            .collect::<Vec<_>>()
    };
    let menu = |app: &mut App, key| {
        let mut action = Action::None;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: viewport,
                events: keys(key),
                ..Default::default()
            },
            |ctx| action = app.draw(ctx),
        );
        action
    };
    // The logo is alone at first, then P goes straight to song selection.
    assert!(matches!(menu(&mut app, Key::P), Action::None));
    assert!(app.ui.is_home());
    assert!(matches!(menu(&mut app, Key::P), Action::None));
    assert!(!app.ui.is_home());
    app.ui.home();
    assert!(matches!(menu(&mut app, Key::P), Action::None));
    app.ui.open_menu();
    assert!(matches!(menu(&mut app, Key::W), Action::None));
    assert!(matches!(menu(&mut app, Key::W), Action::Workshop));
    let path = root.path().join("Donor");
    make_skin(&path);
    let mut session = Session::open(&mut app).unwrap();
    session.refresh_skins(Some(&path)).unwrap();
    let frame = |session: &mut Session, app: &mut App, events| {
        let mut closed = false;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: viewport,
                events,
                ..Default::default()
            },
            |ctx| {
                closed = session
                    .update(ctx, &mut app.ui, &mut app.sounds_dirty)
                    .unwrap();
            },
        );
        closed
    };
    let click = |session: &mut Session, app: &mut App, pos| {
        for pressed in [true, false] {
            assert!(!frame(
                session,
                app,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default()
                    }
                ]
            ));
        }
    };
    assert!(!frame(&mut session, &mut app, vec![]));
    click(&mut session, &mut app, egui::pos2(105., 381.));
    assert_eq!(session.panel.category, Category::Cursor);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while session.panel.loading_pictures() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert!(!frame(&mut session, &mut app, vec![]));
    }
    click(&mut session, &mut app, egui::pos2(359., 235.));
    assert!(
        session.sources.components.contains(Component::Cursor),
        "{}",
        session.panel.message
    );
    for key in [Key::Tab, Key::Tab, Key::F3, Key::F3] {
        assert!(!frame(&mut session, &mut app, keys(key)));
    }
    assert!(session.panel.library && !session.panel.original);
    assert!(!frame(&mut session, &mut app, keys(Key::F2)));
    assert!(!session.sources.components.contains(Component::Cursor));
    assert!(frame(&mut session, &mut app, keys(Key::Escape)));
    app.ui.leave_workshop(&session.panel, &app.settings);
    assert!(matches!(menu(&mut app, Key::O), Action::None));
    assert!(app.ui.settings_open());
}

#[test]
fn skin_choices_are_profile_local_and_exports_never_overwrite() {
    let root = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let source = files.path().join("Skins/Test");
    make_skin(&source);
    let home = root.path();
    select_skin(home, Some(&source)).unwrap();
    edit_label(home, &source, &Action::RenameSkin("Alias".into())).unwrap();
    edit_label(home, &source, &Action::PinSkin).unwrap();
    let skins = choices(home, Some(&source));
    assert!(skins[0].active && skins[0].pinned);
    assert_eq!(skins[0].name, "Alias");
    let dest = home.join("test.osk");
    ritsu_client::fragments::export_source(&source, &dest).unwrap();
    assert!(ritsu_client::fragments::export_source(&source, &dest).is_err());
    edit_label(home, &source, &Action::RemoveSkin).unwrap();
    select_skin(home, None).unwrap();
    assert!(choices(home, None).is_empty());
    assert!(source.join("cursor.png").exists());
    edit_label(home, &source, &Action::Skin(Some(source.clone()))).unwrap();
    assert_eq!(choices(home, None).len(), 1);
}

fn make_skin(path: &Path) {
    std::fs::create_dir_all(path).unwrap();
    std::fs::write(path.join("skin.ini"), b"[General]\nName: Example\n").unwrap();
    image::RgbaImage::from_pixel(8, 8, image::Rgba([50, 230, 120, 255]))
        .save(path.join("cursor.png"))
        .unwrap();
}

#[test]
fn setup_registers_stable_skins_without_switching_or_copying_them() {
    let profile = tempfile::tempdir().unwrap();
    let source = tempfile::tempdir().unwrap();
    assert!(index_skins(profile.path(), source.path()).is_err());
    let skins = source.path().join("Skins");
    let first = skins.join("One");
    std::fs::create_dir_all(&first).unwrap();
    std::fs::write(first.join("skin.ini"), b"[General]").unwrap();
    std::fs::write(skins.join("Second.OSK"), b"archive").unwrap();
    std::fs::create_dir(skins.join("Other")).unwrap();
    for dir in [source.path(), skins.as_path()] {
        assert_eq!(index_skins(profile.path(), dir).unwrap(), 2);
        let list = choices(profile.path(), None);
        assert_eq!(list.len(), 2);
        assert!(list.iter().all(|i| !i.active && i.path.starts_with(&skins)));
    }
    assert!(!profile.path().join("skin.txt").exists());
    assert_eq!(std::fs::read(first.join("skin.ini")).unwrap(), b"[General]");
    assert_eq!(std::fs::read_dir(profile.path()).unwrap().count(), 1);
}

#[test]
fn catalogue_discovers_only_skin_siblings_and_remembers_explicit_sources() {
    let root = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let active = files.path().join("Skins/Base");
    let sibling = files.path().join("Skins/Friend");
    let donor = files.path().join("Downloads/Donor");
    for path in [
        &active,
        &sibling,
        &donor,
        &files.path().join("Downloads/Other"),
    ] {
        make_skin(path);
    }
    std::fs::create_dir(files.path().join("Skins/Unknown")).unwrap();
    select_skin(root.path(), Some(&active)).unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    let mut session = Session::open(&mut app).unwrap();
    assert_eq!(session.skins, [active.clone(), sibling.clone()]);
    session.refresh_skins(Some(&donor)).unwrap();
    session.refresh_skins(Some(&donor)).unwrap();
    assert_eq!(session.skin, Some(active.clone()));
    assert_eq!(
        session.skins,
        [active.clone(), donor.clone(), sibling.clone()]
    );
    let mut restored = Session::open(&mut app).unwrap();
    assert_eq!(restored.skins, session.skins);
    std::fs::rename(&donor, files.path().join("moved")).unwrap();
    restored.refresh_skins(None).unwrap();
    assert_eq!(restored.skins, [active, sibling]);
    let other = tempfile::tempdir().unwrap();
    let mut other_app = App::new(other.path().to_owned(), None).unwrap();
    assert!(Session::open(&mut other_app).unwrap().skins.is_empty());
}

#[test]
fn switch_restores_drafts_without_donor_and_leaves_failed_switch_intact() {
    let root = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let base = files.path().join("Base");
    let donor = files.path().join("Donor");
    make_skin(&base);
    make_skin(&donor);
    image::RgbaImage::from_pixel(15, 15, image::Rgba([255, 0, 0, 255]))
        .save(donor.join("cursor.png"))
        .unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    let mut s = Session::open(&mut app).unwrap();
    s.refresh_skins(Some(&base)).unwrap();
    s.switch_skin(base.clone(), &mut app.ui).unwrap();
    let data = ritsu_client::ComponentData::read(&donor, Component::Cursor).unwrap();
    s.sources.components.apply(&data).unwrap();
    let draft = s.sources.clone();
    s.save(&mut app.ui).unwrap();
    std::fs::rename(&donor, files.path().join("moved")).unwrap();
    s.switch_skin(PathBuf::new(), &mut app.ui).unwrap();
    assert_eq!(s.sources, Sources::default());
    s.switch_skin(base.clone(), &mut app.ui).unwrap();
    assert_eq!(s.sources, draft);
    s.sources.prefer_skin = true;
    assert!(s.switch_skin(donor, &mut app.ui).is_err());
    assert!(s.sources.prefer_skin);
    assert_eq!(s.skin, Some(base.clone()));
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    assert_eq!(app.skin_source, Some(base.clone()));
    assert_eq!(Session::open(&mut app).unwrap().sources, draft);
    assert_eq!(std::fs::read_dir(base).unwrap().count(), 2);
    assert!(!app.lib.has(app.selected));
}

#[test]
fn library_primes_hud_without_showing_an_extra_stage() {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    let mut session = Session::open(&mut app).unwrap();
    assert!(session.panel.library);
    let ctx = Context::default();
    let raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280., 800.),
        )),
        ..Default::default()
    };
    let _ = ctx.run(raw, |ctx| {
        assert!(!session
            .update(ctx, &mut app.ui, &mut app.sounds_dirty)
            .unwrap());
    });
    assert!(!session.heads[0].state.hud_items().is_empty());
}

#[test]
fn adding_an_archive_is_read_only_until_activation() {
    let root = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let folder = files.path().join("Source");
    make_skin(&folder);
    image::RgbaImage::from_pixel(80, 40, image::Rgba([255, 0, 0, 255]))
        .save(folder.join("scorebar-bg.png"))
        .unwrap();
    let archive = files.path().join("Example.osk");
    Editor::open(&folder)
        .unwrap()
        .export(&archive, "My skin")
        .unwrap();
    let original = std::fs::read(&archive).unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    let mut s = Session::open(&mut app).unwrap();
    s.refresh_skins(Some(&archive)).unwrap();
    assert_eq!(s.skins.as_slice(), std::slice::from_ref(&archive));
    assert!(s.skin.is_none());
    assert!(!root.path().join("skin.txt").exists());
    s.switch_skin(archive.clone(), &mut app.ui).unwrap();
    assert_eq!(s.skin.as_ref(), Some(&archive));
    s.switch_skin(PathBuf::new(), &mut app.ui).unwrap();
    assert!(s.skin.is_none());
    assert_eq!(std::fs::read(archive).unwrap(), original);
    assert_eq!(
        std::fs::read_to_string(root.path().join("skin.txt")).unwrap(),
        ""
    );
}

#[test]
fn dirty_switch_requires_confirmation_and_escape_keeps_the_draft() {
    let root = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let path = files.path().join("Skin");
    make_skin(&path);
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    let mut s = Session::open(&mut app).unwrap();
    s.refresh_skins(Some(&path)).unwrap();
    let ctx = Context::default();
    let run = |s: &mut Session, app: &mut App, events| {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280., 800.),
            )),
            events,
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            assert!(!s.frame(
                ctx,
                &mut app.ui,
                &mut app.sounds_dirty,
                &mut app.skin_source
            ));
        });
    };
    s.sources.prefer_skin = true;
    s.panel.switch_skin = Some(path.clone());
    run(&mut s, &mut app, vec![]);
    run(&mut s, &mut app, vec![]);
    assert!(app.skin_source.is_none());
    let escape = |pressed| Event::Key {
        key: Key::Escape,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Default::default(),
    };
    run(&mut s, &mut app, vec![escape(true), escape(false)]);
    assert!(s.sources.prefer_skin);
    assert!(!root.path().join("skin.txt").exists());
    s.save(&mut app.ui).unwrap();
    app.sounds_dirty = false;
    s.panel.switch_skin = Some(path.clone());
    run(&mut s, &mut app, vec![]);
    assert_eq!(app.skin_source, Some(path));
    assert!(app.sounds_dirty);
}
#[test]
fn only_replacing_the_background_supersedes_scorebar_moves() {
    let files = tempfile::tempdir().unwrap();
    let folder = files.path().join("Source");
    make_skin(&folder);
    let png = folder.join("cursor.png");
    let mut sources = Sources::default();
    for (layer, replaces) in [("scorebar-marker", false), ("scorebar-bg", true)] {
        let data = ritsu_client::ComponentData::from_png(&png, Component::Scorebar, layer).unwrap();
        sources.components.apply(&data).unwrap();
        assert_eq!(replaces_artwork(&sources), replaces);
    }
}

#[test]
fn restore_only_hidden_labels() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("skin");
    edit_label(root.path(), &path, &Action::RemoveSkin).unwrap();
    assert_eq!(restore_hidden(root.path()).unwrap(), 1);
    assert_eq!(restore_hidden(root.path()).unwrap(), 0);
}
#[test]
fn named_version_survives_without_changing_live_skin() {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    let mut session = Session::open(&mut app).unwrap();
    let old = session.sources.prefer_skin;
    session.sources.prefer_skin = !old;
    session.save_version("Test".into()).unwrap();
    assert!(session.save_version("test".into()).is_err());
    let reopened = Session::open(&mut app).unwrap();
    assert_eq!(reopened.panel.versions["Test"].0.prefer_skin, !old);
    assert_eq!(reopened.sources.prefer_skin, old);
}
