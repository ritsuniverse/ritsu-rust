//! Skins of the linked osu!lazer folder. The profile only keeps where their
//! files are: one small list per skin, rewritten with each library refresh.
use super::*;
use ritsu_client::LinkedSkin;
use std::collections::BTreeMap;

const FOLDER: &str = "lazer-skins";

#[derive(Deserialize)]
struct Row {
    id: String,
    name: String,
    files: BTreeMap<String, String>,
}

pub(crate) fn refresh(profile: &Path, root: &Path) -> Result<(), String> {
    let store = root
        .join("files")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    keep(profile, &store, &read_helper(root, Some("--skins"))?)
}

/// lazer adds the name of the archive: "Name [archive]". Once is enough.
fn said_once(name: &str) -> String {
    let words = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let name = words(name);
    match name.strip_suffix(']').and_then(|s| s.split_once(" [")) {
        Some((first, again)) if first == again => first.into(),
        _ => name,
    }
}

fn is_artwork(file: &str) -> bool {
    let file = file.to_ascii_lowercase();
    [".png", ".jpg", ".jpeg", ".wav", ".ogg", ".mp3"]
        .iter()
        .any(|e| file.ends_with(e))
}

/// Everything is read before anything is written. No row at all leaves only
/// the skin in use, which its own files decide about.
pub(crate) fn keep(profile: &Path, store: &Path, rows: &[u8]) -> Result<(), String> {
    let folder = profile.join(FOLDER);
    let mut skins = vec![];
    for row in rows.split(|&b| b == b'\n').filter(|r| !r.is_empty()) {
        let row: Row =
            serde_json::from_slice(row).map_err(|e| format!("Unsupported skin list: {e}"))?;
        if row.id.len() != 36 || !row.id.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-') {
            return Err("Unsupported skin list".into());
        }
        if row.files.keys().any(|f| is_artwork(f)) {
            let skin = LinkedSkin {
                name: said_once(&row.name),
                store: store.to_owned(),
                files: row.files,
            };
            let file = folder.join(row.id).with_extension(LinkedSkin::EXTENSION);
            skins.push((file, skin.to_bytes()?));
        }
    }
    if !skins.is_empty() {
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    }
    for (path, bytes) in &skins {
        if std::fs::read(path).ok().as_ref() != Some(bytes) {
            atomic(path, bytes)?;
        }
    }
    let used = std::fs::read_to_string(profile.join("skin.txt")).unwrap_or_default();
    for old in list(profile) {
        if old != Path::new(used.trim()) && !skins.iter().any(|(path, _)| *path == old) {
            std::fs::remove_file(old).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub(crate) fn list(profile: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(profile.join(FOLDER)) else {
        return vec![];
    };
    let paths = entries.flatten().map(|e| e.path());
    paths.filter(|p| LinkedSkin::is(p)).collect()
}

/// For the captures: "lazer:WhiteCat" is the first linked skin with that name.
pub(crate) fn asked(profile: &Path, skin: PathBuf) -> PathBuf {
    let Some(name) = skin.to_str().and_then(|s| s.strip_prefix("lazer:")) else {
        return skin;
    };
    let mut all = list(profile).into_iter();
    all.find(|p| ritsu_client::skin_name(p).contains(name))
        .unwrap_or(skin.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: char, name: &str, files: &[&str]) -> String {
        let id = format!("{0}-0000-4000-8000-000000000000", id.to_string().repeat(8));
        let files: BTreeMap<_, _> = files.iter().map(|f| (*f, "ab".repeat(32))).collect();
        serde_json::json!({"id": id, "name": name, "files": files}).to_string() + "\n"
    }
    fn names(profile: &Path) -> Vec<String> {
        let mut names: Vec<_> = list(profile)
            .iter()
            .map(|p| ritsu_client::skin_name(p))
            .collect();
        names.sort();
        names
    }

    #[test]
    fn the_list_follows_lazer_but_never_drops_the_skin_in_use() {
        let dir = tempfile::tempdir().unwrap();
        let (profile, store) = (dir.path().join("profile"), dir.path().join("files"));
        std::fs::create_dir(&profile).unwrap();
        let first = row('a', "First", &["skin.ini", "cursor.png"]);
        let second = row('b', "Second", &["normal-hitnormal.wav"]);
        keep(&profile, &store, (first.clone() + &second).as_bytes()).unwrap();
        assert_eq!(names(&profile), ["First", "Second"]);
        // The same skin keeps its place, so what was chosen for it stays.
        let place = |name: &str| {
            let all = list(&profile);
            all.into_iter()
                .find(|p| ritsu_client::skin_name(p) == name)
                .unwrap()
        };
        let path = place("First");
        let renamed = row('a', "Renamed", &["cursor.png"]);
        keep(&profile, &store, (renamed + &second).as_bytes()).unwrap();
        assert_eq!(place("Renamed"), path);
        std::fs::write(profile.join("skin.txt"), path.to_str().unwrap()).unwrap();
        keep(&profile, &store, b"").unwrap();
        assert_eq!(names(&profile), ["Renamed"]);
    }

    #[test]
    fn packs_without_artwork_are_left_out_and_doubled_names_are_said_once() {
        let dir = tempfile::tempdir().unwrap();
        let rows = row('a', "User", &["skin.ini", "one.osk", "two.osk"])
            + &row(
                'b',
                "-        # WhiteCat (1.0) 『CK』 #- [- # WhiteCat (1.0) 『CK』 #-]",
                &["cursor.png"],
            )
            + &row('c', "Rafis [HDDT]", &["cursor.png"]);
        keep(dir.path(), dir.path(), rows.as_bytes()).unwrap();
        assert_eq!(
            names(dir.path()),
            ["- # WhiteCat (1.0) 『CK』 #-", "Rafis [HDDT]"]
        );
    }

    #[test]
    fn a_strange_answer_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let good = row('a', "First", &["cursor.png"]);
        keep(dir.path(), dir.path(), good.as_bytes()).unwrap();
        let outside = good.replace("aaaaaaaa-0000", "../aaaaa-0000");
        for bad in [outside.as_str(), "{", "{\"id\":\"a\"}"] {
            assert!(keep(dir.path(), dir.path(), bad.as_bytes()).is_err());
            assert_eq!(names(dir.path()), ["First"]);
        }
    }
}
