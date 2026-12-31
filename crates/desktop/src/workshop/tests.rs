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
    session.arrivals(true);
    session.panel.library = false;
    session.panel.category = ritsu_client::workshop::Category::Elements;
    session.panel.art_mode = true;
    let ctx = Context::default();
    let run = |s: &mut Session, events, app: &mut App| {
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280., 800.),
            )),
            events,
            // Without sticking to the edges.
            modifiers: egui::Modifiers::ALT,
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
fn whitecat_saved_edit_is_per_skin_and_roundtrips_when_available() {
    let Some(skin) = std::env::var_os("RITSU_TEST_WHITECAT") else {
        return;
    };
    let root = tempfile::tempdir().unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    app.skin_source = Some(skin.into());
    let mut session = Session::open(&mut app).unwrap();
    session.arrivals(true);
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
    let mut restored = Session::open(&mut app).unwrap();
    restored.arrivals(true);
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
    session.arrivals(true);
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
    s.switch_skin(base.clone(), &Context::default(), &mut app.ui)
        .unwrap();
    let data = ritsu_client::ComponentData::read(&donor, Component::Cursor).unwrap();
    s.sources.components.apply(&data).unwrap();
    let draft = s.sources.clone();
    s.save(&mut app.ui).unwrap();
    std::fs::rename(&donor, files.path().join("moved")).unwrap();
    s.switch_skin(PathBuf::new(), &Context::default(), &mut app.ui)
        .unwrap();
    assert_eq!(s.sources, Sources::default());
    s.switch_skin(base.clone(), &Context::default(), &mut app.ui)
        .unwrap();
    assert_eq!(s.sources, draft);
    s.sources.prefer_skin = true;
    assert!(s
        .switch_skin(donor, &Context::default(), &mut app.ui)
        .is_err());
    assert!(s.sources.prefer_skin);
    assert_eq!(s.skin, Some(base.clone()));
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    assert_eq!(app.skin_source, Some(base.clone()));
    assert_eq!(Session::open(&mut app).unwrap().sources, draft);
    assert_eq!(std::fs::read_dir(base).unwrap().count(), 2);
    assert!(!app.lib.has(app.selected));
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
    s.switch_skin(archive.clone(), &Context::default(), &mut app.ui)
        .unwrap();
    assert_eq!(s.skin.as_ref(), Some(&archive));
    s.switch_skin(PathBuf::new(), &Context::default(), &mut app.ui)
        .unwrap();
    assert!(s.skin.is_none());
    assert_eq!(std::fs::read(archive).unwrap(), original);
    assert_eq!(
        std::fs::read_to_string(root.path().join("skin.txt")).unwrap(),
        ""
    );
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
    session.arrivals(true);
    let old = session.sources.prefer_skin;
    session.sources.prefer_skin = !old;
    session.save_version("Test".into()).unwrap();
    assert!(session.save_version("test".into()).is_err());
    let reopened = Session::open(&mut app).unwrap();
    assert_eq!(reopened.panel.versions["Test"].0.prefer_skin, !old);
    assert_eq!(reopened.sources.prefer_skin, old);
}

/// Draws the workshop, without a window.
fn frame(ctx: &Context, session: &mut Session, app: &mut App) {
    let raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1280., 720.),
        )),
        ..Default::default()
    };
    let _ = ctx.run(raw, |ctx| {
        assert!(!session
            .update(ctx, &mut app.ui, &mut app.sounds_dirty)
            .unwrap());
    });
}

#[test]
fn both_sides_of_the_comparison_play_the_same_thing() {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    let mut session = Session::open(&mut app).unwrap();
    session.arrivals(true);
    let ctx = Context::default();
    session.panel.original = true;
    for show in [Show::One, Show::All, Show::Map] {
        session.panel.show = show;
        for _ in 0..3 {
            frame(&ctx, &mut session, &mut app);
        }
        let [mine, skin] = &session.heads;
        assert!(mine.tick.is_some());
        assert_eq!(mine.tick, skin.tick);
        assert_eq!(mine.game.stats, skin.game.stats);
        assert_eq!(mine.game.input, skin.game.input);
    }
    // Nothing of it is a play.
    assert_eq!(app.game.stats, Stats::default());
    assert!(!app.lib.has(app.selected));
}

#[test]
fn it_opens_without_a_beatmap() {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    app.lib.files.clear();
    let mut session = Session::open(&mut app).unwrap();
    session.arrivals(true);
    assert!(session.map.is_none());
    session.panel.show = Show::Map;
    frame(&Context::default(), &mut session, &mut app);
    assert!(session.heads[0].tick.is_some());
}

#[test]
fn a_change_saved_elsewhere_is_not_overwritten() {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    let mut session = Session::open(&mut app).unwrap();
    session.arrivals(true);
    let mut stale = Session::open(&mut app).unwrap();
    session.sources.prefer_skin = true;
    session.save(&mut app.ui).unwrap();
    assert!(stale.save(&mut app.ui).is_err());
    assert!(Session::open(&mut app).unwrap().sources.prefer_skin);
}

#[test]
fn colours_and_sizes_are_kept_and_can_be_forgotten() {
    use ritsu_client::look::{Hue, Paint, Size};
    let root = tempfile::tempdir().unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    let files = tempfile::tempdir().unwrap();
    let path = files.path().join("Skin");
    make_skin(&path);
    let mut session = Session::open(&mut app).unwrap();
    session.arrivals(true);
    session.refresh_skins(Some(&path)).unwrap();
    let look = &mut session.sources.look;
    look.sizes.insert(Size::Cursor, 1.5);
    let spin = Paint::Fixed([10, 20, 30]).graded(Hue::Cursor.ways()[0]);
    look.paints.insert(Hue::Cursor, Paint::Gradient(spin));
    let look = look.clone();
    session.save(&mut app.ui).unwrap();
    assert_eq!(session.kept, [PathBuf::new()]);
    assert_eq!(Session::open(&mut app).unwrap().sources.look, look);
    // Not while it is open.
    session.forget(Path::new("")).unwrap();
    assert_eq!(session.kept.len(), 1);
    session
        .switch_skin(path, &Context::default(), &mut app.ui)
        .unwrap();
    session.forget(Path::new("")).unwrap();
    assert!(session.kept.is_empty());
    session
        .switch_skin(PathBuf::new(), &Context::default(), &mut app.ui)
        .unwrap();
    assert!(session.sources.look.is_empty());
}

#[test]
fn a_new_skin_has_the_changes_and_the_first_one_is_left_alone() {
    use ritsu_client::look::{Paint, Size};
    let root = tempfile::tempdir().unwrap();
    let files = tempfile::tempdir().unwrap();
    let path = files.path().join("Skin");
    make_skin(&path);
    let ini = std::fs::read(path.join("skin.ini")).unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    let mut session = Session::open(&mut app).unwrap();
    session.arrivals(true);
    assert!(session
        .save_as("Mine", &Context::default(), &mut app.ui)
        .is_err());
    session.refresh_skins(Some(&path)).unwrap();
    session
        .switch_skin(path.clone(), &Context::default(), &mut app.ui)
        .unwrap();
    session.sources.look.combos = Some(vec![Paint::Fixed([1, 2, 3]), Paint::Fixed([4, 5, 6])]);
    session.sources.look.sizes.insert(Size::Circle, 1.3);
    session
        .save_as("Mine", &Context::default(), &mut app.ui)
        .unwrap();
    let made = root.path().join("skins/Mine.osk");
    assert_eq!(session.skin.as_deref(), Some(made.as_path()));
    assert_eq!(session.skin_name, "Mine");
    // Its colours are in the file, its size is not something a file can say.
    let look = &session.sources.look;
    assert!(look.combos.is_none());
    assert_eq!(look.sizes[&Size::Circle], 1.3);
    let mut archive = ritsu_client::SkinArchive::open(&made).unwrap();
    let text = archive.read_relative("skin.ini", 9999).unwrap().unwrap();
    let text = String::from_utf8(text).unwrap();
    assert!(text.contains("1,2,3") && text.contains("4,5,6"), "{text}");
    // The name is taken now.
    assert!(session
        .save_as("Mine", &Context::default(), &mut app.ui)
        .is_err());
    session
        .switch_skin(path.clone(), &Context::default(), &mut app.ui)
        .unwrap();
    assert!(session.sources.look.is_empty());
    assert_eq!(std::fs::read(path.join("skin.ini")).unwrap(), ini);
}

#[test]
fn the_hud_of_a_skin_is_saved_with_the_settings() {
    use ritsu_contracts::{
        interface::Slot,
        run::{Element, Hud},
    };
    let root = tempfile::tempdir().unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    let path = root.path().join("one");
    make_skin(&path);
    app.skin_source = Some(path.clone());
    app.wear_skin();
    let mut session = Session::open(&mut app).unwrap();
    let slot = Slot::Hud(Hud::Lazer, Element::Combo);
    let mut mine = app.settings.clone();
    mine.interface.make_part_editable(slot);
    let mut place = mine.interface.placement(slot);
    place.offset = [30., 0.];
    assert!(mine.interface.set_placement(slot, place));
    session.sources.play = mine.skin_hud();
    // Something else of the settings changes meanwhile.
    app.settings.master = 0.25;
    session.follow(&app.settings);
    assert!(session.sources.play.is_some());
    session.save(&mut app.ui).unwrap();
    let saved = session.ask.take().expect("settings to save");
    assert_eq!(saved.master, 0.25);
    assert_eq!(saved.interface.placement(slot).offset, [30., 0.]);
    app.settings = saved;
    session.follow(&app.settings);
    assert!(session.kept.contains(&path) || session.settings.skin_hud().is_some());
    let again = Session::open(&mut app).unwrap();
    assert_eq!(again.sources.play, session.sources.play);
    // Argon has its own.
    app.skin_source = None;
    app.wear_skin();
    assert_eq!(app.settings.interface.placement(slot).offset, [0., 0.]);
    assert_eq!(Session::open(&mut app).unwrap().sources.play, None);
}

#[test]
fn the_workshop_plays_the_song_that_is_chosen() {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    let mut session = Session::open(&mut app).unwrap();
    let id = |s: &Session| s.map.as_ref().unwrap().chart.id.clone();
    let first = id(&session);
    app.selected = 1;
    session.follow_song(&mut app);
    assert_ne!(id(&session), first);
    assert_eq!(id(&session), app.lib.ids[1]);
    session.panel.show = Show::Map;
    app.selected = 0;
    session.follow_song(&mut app);
    assert_eq!(id(&session), first);
    assert!(session.panel.time > 0.);
}

#[test]
fn the_skin_in_use_is_not_read_again() {
    let root = tempfile::tempdir().unwrap();
    let mut app = App::new(root.path().to_owned(), None).unwrap();
    let path = root.path().join("one");
    make_skin(&path);
    assert!(app.ui.skin_twin(Some(&path)).is_none());
    app.ui
        .install_visuals(saved_visuals(root.path(), Some(&path)).unwrap());
    assert!(app.ui.skin_twin(Some(&path)).is_some());
    assert!(app.ui.skin_twin(None).is_none());
    std::fs::write(path.join("skin.ini"), b"[General]\nName: Changed\n").unwrap();
    assert!(app.ui.skin_twin(Some(&path)).is_none());
}

#[test]
fn preview_keeps_live_hits_but_never_replays_seek_history() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(dir.path().into(), None).unwrap();
    let mut s = Session::open(&mut app).unwrap();
    s.panel.show = Show::Map;
    s.panel.recorded = false;
    let first = s.map.as_ref().unwrap().chart.objects[0].start;
    let ctx = Context::default();
    let rect = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280., 720.));
    let mut advance = |time| {
        s.panel.time = time;
        let _ = ctx.run(
            egui::RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            },
            |ctx| {
                s.stage(
                    ctx,
                    Stage {
                        rect,
                        mine: Some(rect),
                        skin: Some(rect),
                    },
                    "Preview",
                )
                .unwrap();
            },
        );
        !s.heads[0].game.sounds.is_empty() || !s.heads[0].game.sound_presses.is_empty()
    };
    assert!(!advance(first - 35.));
    assert!(advance(first + 35.));
    assert!(!advance(first + 35.));
    assert!(!advance(0.));
    assert!(!advance(first + 35.));
    s.panel.playing = false;
    let mut audio = Audio::default();
    let start = std::time::Instant::now();
    loop {
        s.preview_hits(&app.lib, app.selected, &mut audio);
        if matches!(s.hits, hits::Preview::Ready(_)) {
            break;
        }
        assert!(start.elapsed().as_secs() < 5, "{}", s.panel.message);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    app.selected = 1;
    s.follow_song(&mut app);
    assert!(matches!(s.hits, hits::Preview::Idle));
}
