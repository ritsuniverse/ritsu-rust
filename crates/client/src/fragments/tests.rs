use super::*;
use image::Rgba;
use std::fs;

fn fixture() -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let source = temp.path().join("skin");
    fs::create_dir_all(source.join("other")).unwrap();
    fs::write(
        source.join("Skin.INI"),
        "\u{feff}[General]\r\n Name : Old  // credit\r\nAuthor: A\r\n[Unknown]\r\nName: Z\r\n",
    )
    .unwrap();
    fs::write(source.join("other/Unknown.bin"), [1, 2, 0, 255]).unwrap();
    for (d, file) in [(1, "scorebar-bg.png"), (2, "Scorebar-bg@2x.PNG")] {
        let mut img = RgbaImage::from_pixel(32 * d, 12 * d, Rgba([40, 33, 22, 0]));
        for y in 2 * d..7 * d {
            for x in 20 * d..25 * d {
                if d == 1 || x == 40 || y == 4 || x == 49 || y == 13 || (x == 45 && y == 9) {
                    img.put_pixel(x, y, Rgba([20, 13, 35, 1]));
                }
            }
        }
        img.put_pixel(2 * d, 2 * d, Rgba([1, 4, 10, 255]));
        img.put_pixel(2 * d + 1, 2 * d + 1, Rgba([0, 5, 12, 128]));
        img.save(source.join(file)).unwrap();
    }
    (temp, source)
}

#[test]
fn nested_masks_move_together_and_restore_transactionally() {
    let (_temp, source) = fixture();
    let mut e = Editor::open(&source).unwrap();
    let original = e.preview(true);
    assert_eq!(e.groups().len(), 2);
    assert_eq!(e.groups()[0].parts, 1);
    assert_eq!(e.groups()[1].parts, 2);
    assert_eq!(e.groups()[1].bounds, [20, 2, 5, 5]);
    assert_eq!(e.limits(1), [-20, -2, 7, 5]);
    e.set_offset(1, [-5, 1]).unwrap();
    let recipe = e.recipe();
    let moved = e.preview(false);
    assert_eq!(e.group_at([35, 11]), Some(1));
    assert_eq!(e.group_at([34, 11]), None);
    assert_eq!(moved[(35, 11)], original[(45, 9)]);
    assert_eq!(moved[(45, 9)][3], 0);
    assert_eq!(moved[(0, 0)], original[(0, 0)]);
    assert!(e.undo());
    assert_eq!(e.preview(false), original);
    // SD collision even though the HD pixel lands in a transparent hole.
    assert!(e.set_offset(1, [-19, -1]).is_err());
    assert!(e.set_offset(1, [8, 0]).is_err());
    assert!(e.set_offset(2, [1, 1]).is_err());
    let mut bad: Recipe = serde_json::from_str(&recipe).unwrap();
    bad.scorebar_bg[1] = [i32::MAX, i32::MIN];
    assert!(e.restore(&serde_json::to_string(&bad).unwrap()).is_err());
    assert_eq!(e.preview(false), original);
    assert!(e.redo());
    assert!(e.reset());
    assert_eq!(e.preview(false), original);
    assert!(e.undo());
    assert_eq!(e.preview(false), moved);
    let mut reopened = Editor::open(&source).unwrap();
    reopened.restore(&recipe).unwrap();
    assert_eq!(reopened.preview(false), moved);
}

#[test]
fn export_validates_copy_preserves_source_and_refuses_overwrite() {
    let (temp, source) = fixture();
    let mut e = Editor::open(&source).unwrap();
    let before = archive::Files::load(&source).unwrap().revision();
    let dest = temp.path().join("copy.osk");
    assert!(e.export(&source.join("inside.osk"), "Copy").is_err());
    assert!(e.export(&dest, "A\nAuthor: B").is_err());
    e.set_offset(1, [-5, 1]).unwrap();
    e.export(&dest, "Copy").unwrap();
    assert_eq!(archive::Files::load(&source).unwrap().revision(), before);
    let mut copy = Editor::open(&dest).unwrap();
    assert_eq!(copy.preview(true), e.preview(false));
    assert_eq!(
        copy.secondary.as_ref().unwrap().source,
        e.secondary.as_ref().unwrap().bake(e.groups()).unwrap()
    );
    assert!(copy.restore(&e.recipe()).is_err());
    let mut zip = crate::SkinArchive::open(&dest).unwrap();
    assert_eq!(zip.files().count(), 4);
    assert_eq!(
        zip.read("Skin.INI", 1024).unwrap(),
        "\u{feff}[General]\r\n Name : Copy  // credit\r\nAuthor: A\r\n[Unknown]\r\nName: Z\r\n"
            .as_bytes()
    );
    assert_eq!(zip.read("other/Unknown.bin", 32).unwrap(), [1, 2, 0, 255]);
    drop(zip);
    let previous = fs::read(&dest).unwrap();
    assert!(e.export(&dest, "Different").is_err());
    assert_eq!(fs::read(&dest).unwrap(), previous);
    let next = temp.path().join("next.osk");
    copy.export(&next, "Third").unwrap();
    let mut a = crate::SkinArchive::open(&dest).unwrap();
    let mut b = crate::SkinArchive::open(&next).unwrap();
    for file in ["scorebar-bg.png", "Scorebar-bg@2x.PNG"] {
        assert_eq!(a.read(file, 65536), b.read(file, 65536));
    }
}

#[test]
fn changed_source_and_ambiguous_pairs_are_rejected() {
    let (temp, source) = fixture();
    let e = Editor::open(&source).unwrap();
    fs::write(source.join("other/Unknown.bin"), [1, 2, 0, 254]).unwrap();
    let dest = temp.path().join("copy.osk");
    assert!(e.export(&dest, "Copy").is_err());
    assert!(!dest.exists());
    assert!(Editor::open(&source).unwrap().restore(&e.recipe()).is_err());
    let sd = source.join("scorebar-bg.png");
    let mut img = image::open(&sd).unwrap().into_rgba8();
    img.put_pixel(9, 8, Rgba([5; 4]));
    img.save(&sd).unwrap();
    assert!(Editor::open(&source).is_err());
    fs::remove_file(sd).unwrap();
    assert_eq!(Editor::open(&source).unwrap().density(), 2);
}

#[test]
fn local_whitecat_round_trip() {
    let Some(path) = std::env::var_os("RITSU_TEST_WHITECAT") else {
        return;
    };
    let path = Path::new(&path);
    let mut e = Editor::open(path).unwrap();
    let before = e.preview(true);
    assert_eq!(e.groups().len(), 2);
    assert_eq!(e.groups()[1].parts, 2);
    e.set_offset(1, [-125, 8]).unwrap();
    let recipe = e.recipe();
    assert!(e.undo());
    assert_eq!(before, e.preview(false));
    let mut restored = Editor::open(path).unwrap();
    restored.restore(&recipe).unwrap();
    let temp = tempfile::tempdir().unwrap();
    let dest = temp.path().join("test.osk");
    restored.export(&dest, "Local test").unwrap();
    let copy = Editor::open(&dest).unwrap();
    assert_eq!(
        copy.preview(true).as_raw(),
        restored.preview(false).as_raw()
    );
    assert_eq!(
        copy.secondary.unwrap().source.as_raw(),
        restored
            .secondary
            .as_ref()
            .unwrap()
            .bake(restored.groups())
            .unwrap()
            .as_raw()
    );
    assert_eq!(e.revision, archive::Files::load(path).unwrap().revision());
}
