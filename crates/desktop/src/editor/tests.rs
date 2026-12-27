use super::*;
use std::sync::Arc;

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
    let s = editor.session.as_mut().unwrap();
    assert!(s.sheet.changed());
    s.sheet.doc.fields[0] = "Draft".into();
    Arc::make_mut(&mut s.sheet.doc.notes).remove(0);
    assert_eq!(s.sheet.snap(126, 1), 250);
    s.save().unwrap();
    assert!(!s.sheet.changed());
    editor.close();
    assert_eq!(editor.rows[0].title, "Draft");
    let path = editor.drafts[0].clone();
    let doc = read(&path.join("draft.osu")).unwrap();
    assert_eq!(doc.fields[0], "Draft");
    assert!(doc.notes.iter().any(|n| n.kind & 2 != 0));
    assert!(doc.notes.iter().any(|n| n.kind & 8 != 0));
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
    s.sheet.doc.tempo(None, 1000., 150.);
    assert_eq!(s.sheet.snap(1151, 0), 1200);
    let mut n = Note::parse("256,192,1000,8,0,2000,0:0:0:0:").unwrap();
    n.retime(1500);
    assert_eq!(n.end(), 2500);
    Arc::make_mut(&mut s.sheet.doc.notes).push(n);
    s.save().unwrap();
    let d = read(&s.path.join("draft.osu")).unwrap();
    assert_eq!(d.beat(1151).2, 400.);
    assert_eq!(d.notes[0].end(), 2500);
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
