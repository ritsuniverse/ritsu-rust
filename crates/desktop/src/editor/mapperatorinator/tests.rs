use super::*;
use std::io::Write;
pub(super) fn task() -> Task {
    Task {
        cancel: Arc::default(),
        progress: mpsc::channel().0,
    }
}
#[test]
fn no_setup_or_network_when_opening_or_cancelling() {
    let dir = tempfile::tempdir().unwrap();
    let mut editor = crate::editor::Editor::open(dir.path());
    editor.mapper.open = true;
    let ctx = egui::Context::default();
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(340., 420.),
        )),
        ..Default::default()
    };
    let _ = ctx.run(input, |ctx| {
        assert!(editor
            .ui(ctx, &mut ritsu_framework::Audio::default())
            .is_none());
    });
    assert!(!editor.back());
    assert!(!editor.mapper.open);
    let t = task();
    t.cancel.store(true, Ordering::Relaxed);
    assert!(setup::install(&dir.path().join("mapperatorinator"), &t).is_err());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
}
#[test]
fn inference_uses_isolated_paths_and_explicit_parameters() {
    let dir = tempfile::tempdir().unwrap();
    let run = tempfile::tempdir_in(dir.path()).unwrap();
    let source = dir.path().join("song ${foo} +device=gpu.WAV");
    fs::write(&source, b"fixture").unwrap();
    let name = prepare_track(&source, run.path()).unwrap();
    assert_eq!(name, "song foo devicegpu.wav");
    assert_eq!(fs::read(&source).unwrap(), b"fixture");
    let mut p = Parameters {
        model: 1,
        mode: 3,
        seed: Some(42),
        ..Default::default()
    };
    let args = p.args("run-123", &name);
    for expected in [
        "v32-mini",
        "gamemode=3",
        "keycount=4",
        "seed=42",
        "device=cpu",
        "export_osz=true",
    ] {
        assert!(args.contains(&expected.to_owned()))
    }
    p.mode = 1;
    assert!(!p
        .args("run-123", &name)
        .iter()
        .any(|a| a.starts_with("keycount=")));
    for online in [false, true] {
        let cmd = command(Path::new("python"), dir.path(), online).unwrap();
        let env = |name: &str| {
            cmd.get_envs()
                .find(|(k, _)| *k == name)
                .and_then(|(_, v)| v)
                .and_then(|v| v.to_str())
        };
        assert_eq!(env("HF_HUB_OFFLINE"), (!online).then_some("1"));
        assert_eq!(env("HF_TOKEN"), None);
        assert_eq!(env("HF_HUB_DISABLE_IMPLICIT_TOKEN"), Some("1"));
        assert_eq!(env("HF_HUB_DISABLE_TELEMETRY"), Some("1"));
    }
}
pub(super) fn archive(name: &str) -> fs::File {
    use std::io::Seek;
    let mut zip = zip::ZipWriter::new(tempfile::tempfile().unwrap());
    zip.start_file(name, zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(b"fixture").unwrap();
    let mut file = zip.finish().unwrap();
    file.rewind().unwrap();
    file
}
#[test]
fn validates_and_keeps_each_generated_archive() {
    let dir = tempfile::tempdir().unwrap();
    let run = tempfile::tempdir_in(dir.path()).unwrap();
    assert!(save_output(dir.path(), run.path()).is_err());
    let path = run.path().join("map.osz");
    for name in ["file.txt", "map.osu"] {
        std::io::copy(&mut archive(name), &mut fs::File::create(&path).unwrap()).unwrap();
        assert_eq!(
            save_output(dir.path(), run.path()).is_ok(),
            name == "map.osu"
        );
    }
    let final_path = save_output(dir.path(), run.path()).unwrap();
    drop(run);
    assert!(final_path.is_file());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);
}
