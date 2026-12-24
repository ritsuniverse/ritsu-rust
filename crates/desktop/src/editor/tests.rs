use super::*;

#[test]
fn copy_save_reopen_play_and_export_are_isolated() {
    let root = tempfile::tempdir().unwrap();
    let demo = library::demo(root.path()).unwrap();
    let mut lib = Library::new(root.path().to_owned());
    lib.scan(&demo).unwrap();
    let idx = lib
        .files
        .iter()
        .position(|f| f.ends_with("pulse.osu"))
        .unwrap();
    let original = fs::read(&lib.files[idx]).unwrap();
    let mut editor = Editor::open(root.path());
    editor.fork(&lib, idx).unwrap();
    assert!(!editor.back());
    assert!(editor.confirm);
    assert!(!editor.back());
    let s = editor.session.as_mut().unwrap();
    let before = s.doc.clone();
    s.doc.fields[0] = "Draft".into();
    Arc::make_mut(&mut s.doc.notes).remove(0);
    s.checkpoint(before.clone(), false);
    s.history(false);
    assert!(s.doc == before);
    s.history(true);
    assert_eq!(s.doc.fields[0], "Draft");
    assert_eq!(s.snap(126, 1), 250);
    s.save().unwrap();
    assert!(!editor.back());
    let path = editor.drafts[0].1.clone();
    let doc = read(&path.join("draft.osu")).unwrap();
    assert_eq!(doc.fields[0], "Draft");
    assert!(doc.notes.iter().any(|n| n.name() == "Slider"));
    assert!(doc.notes.iter().any(|n| n.name() == "Spinner"));
    editor.load(path, doc, None).unwrap();
    let out = root.path().join("export.osz");
    editor.export(&out).unwrap();
    assert!(editor.export(&out).is_err());
    let mut archive = zip::ZipArchive::new(fs::File::open(out).unwrap()).unwrap();
    assert_eq!(archive.len(), 2);
    assert!(archive.by_name("track.wav").is_ok());
    assert!(archive.by_name("draft.osu").is_ok());
    assert_eq!(original, fs::read(&lib.files[idx]).unwrap());
}
#[test]
fn blank_draft_and_tempo_roundtrip() {
    let root = tempfile::tempdir().unwrap();
    let demo = library::demo(root.path()).unwrap();
    let mut editor = Editor::open(root.path());
    editor.new_map(&demo.join("pulse.wav")).unwrap();
    let s = editor.session.as_mut().unwrap();
    s.save().unwrap();
    assert!(s.playtest().is_err());
    s.doc.tempo(None, 1000., 150.);
    assert_eq!(s.snap(1151, 0), 1200);
    let mut n = Note::parse("256,192,1000,8,0,2000,0:0:0:0:").unwrap();
    n.retime(1500);
    assert_eq!(n.end(), 2500);
    Arc::make_mut(&mut s.doc.notes).push(n);
    s.save().unwrap();
    let d = read(&s.path.join("draft.osu")).unwrap();
    assert_eq!(d.beat(1151).2, 400.);
    assert_eq!(d.notes[0].end(), 2500);
    assert!(!editor.back());
    assert!(editor.back());
}

#[test]
fn editor_draws_blank_and_selected_objects_in_a_narrow_window() {
    let root = tempfile::tempdir().unwrap();
    let demo = library::demo(root.path()).unwrap();
    let ctx = egui::Context::default();
    let mut audio = Audio::default();
    let mut editor = Editor::open(root.path());
    editor.new_map(&demo.join("pulse.wav")).unwrap();
    for row in [
        "",
        "256,192,500,2,0,L|396:192,2,140",
        "256,192,750,8,0,2000,0:0:0:0:",
    ] {
        let s = editor.session.as_mut().unwrap();
        if let Some(n) = Note::parse(row) {
            Arc::make_mut(&mut s.doc.notes).push(n);
            s.selected = Some(s.doc.notes.len() - 1);
        }
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(640., 480.),
            )),
            ..Default::default()
        };
        let output = ctx.run(input, |ctx| {
            assert!(editor.ui(ctx, &mut audio).is_none());
        });
        assert!(!output.shapes.is_empty());
    }
}

#[test]
fn fork_preserves_timing_inheritance_breaks_and_unicode_without_external_events() {
    let input="osu file format v14\n[Metadata]\nTitleUnicode:夜\n[Events]\n2,1100,3400\nVideo,0,\"video.mp4\"\n[TimingPoints]\n0,500,3,2,1,80,1,1\n500,-50,4,2,1,80,0,1\n";
    let mut doc = Document::parse(input).unwrap();
    doc.tempo(Some(0), 100., 150.);
    let out = doc.encode("track.mp3", None).unwrap();
    assert!(out.contains("TitleUnicode:夜"));
    assert!(out.contains("2,1100,3400"));
    assert!(out.contains("100,400,3,2,1,80,1,1\n500,-50,4,2,1,80,0,1"));
    assert!(!out.contains("video.mp4"));
}
