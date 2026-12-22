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
fn isolated_session_survives_seek_and_rejects_stale_saves() {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    let mut session = Session::open(&mut app).unwrap();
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
