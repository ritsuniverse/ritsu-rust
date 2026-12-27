//! The scorebar cut into pieces. The skin has to be known file by file for
//! that, which is slow: it is done once, and again when its files change.
use super::*;
use ritsu_client::fragments::{quick_revision, source_revision};
use std::thread::JoinHandle;

const FILE: &str = "skin-revisions.json";

/// By skin: the names, sizes and dates of its files, then their content.
type Known = BTreeMap<String, [String; 2]>;

fn known(root: &Path) -> Known {
    let bytes = std::fs::read(root.join(FILE)).unwrap_or_default();
    serde_json::from_slice(&bytes).unwrap_or_default()
}
fn revision(root: &Path, skin: &Path) -> Option<String> {
    let quick = quick_revision(skin)?;
    let key = source_key(Some(skin));
    if let Some([seen, revision]) = known(root).remove(&key) {
        if seen == quick {
            return Some(revision);
        }
    }
    let revision = source_revision(skin)?;
    let mut all = known(root);
    all.insert(key, [quick, revision.clone()]);
    // Without it, the skin is only read again the next time.
    if let Ok(bytes) = serde_json::to_vec_pretty(&all) {
        let _ = atomic(&root.join(FILE), &bytes);
    }
    Some(revision)
}

pub(super) struct Cut {
    pub editor: Result<Editor, String>,
    pub revision: Option<String>,
}
pub(super) fn cut(root: &Path, skin: &Path) -> Cut {
    let revision = revision(root, skin);
    let editor = match &revision {
        Some(revision) => Editor::open_known(skin, revision.clone()),
        None => Editor::open(skin),
    };
    Cut { editor, revision }
}
/// The same without waiting for it.
pub(super) fn start(root: &Path, skin: &Path) -> Option<JoinHandle<Cut>> {
    let (root, skin) = (root.to_owned(), skin.to_owned());
    std::thread::Builder::new()
        .name("ritsu-scorebar".into())
        .spawn(move || cut(&root, &skin))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skin_is_read_whole_once_and_again_when_it_changes() {
        let root = tempfile::tempdir().unwrap();
        let skin = root.path().join("skin");
        std::fs::create_dir(&skin).unwrap();
        let bar = image::RgbaImage::from_pixel(8, 8, image::Rgba([9, 9, 9, 255]));
        bar.save(skin.join("scorebar-bg.png")).unwrap();
        let first = cut(root.path(), &skin);
        assert_eq!(first.revision, source_revision(&skin));
        let recipe = first.editor.unwrap().recipe();
        assert_eq!(recipe, Editor::open(&skin).unwrap().recipe());
        // What was noted is trusted while the files look the same.
        let mut noted = known(root.path());
        noted.values_mut().next().unwrap()[1] = "noted".into();
        let bytes = serde_json::to_vec(&noted).unwrap();
        std::fs::write(root.path().join(FILE), bytes).unwrap();
        assert_eq!(cut(root.path(), &skin).revision.unwrap(), "noted");
        std::fs::write(skin.join("more.txt"), b"more").unwrap();
        assert_eq!(cut(root.path(), &skin).revision, source_revision(&skin));
    }
}
