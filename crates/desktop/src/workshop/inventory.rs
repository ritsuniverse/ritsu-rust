//! Local paths only. Refreshing this index never removes a skin or a saved design.
use super::*;
use std::collections::{BTreeSet, HashSet};
use std::fs;

const HISTORY: &str = "workshop-skins-v1.json";
const MAX_HISTORY_BYTES: usize = 1024 * 1024;

fn history(root: &Path) -> Result<BTreeSet<PathBuf>, String> {
    let path = root.join(HISTORY);
    let mut file = match fs::File::open(&path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Default::default()),
        Err(e) => return Err(e.to_string()),
    };
    use std::io::Read;
    let mut bytes = vec![];
    file.by_ref()
        .take(MAX_HISTORY_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > MAX_HISTORY_BYTES {
        return Err("Skin list is too large.".into());
    }
    serde_json::from_slice(&bytes).map_err(|e| format!("Cannot read {HISTORY}. {e}"))
}

fn remember(root: &Path, paths: &[&Path], prune: bool) -> Result<(), String> {
    let mut list = history(root)?;
    let previous = list.len();
    if prune {
        // A permission error is not evidence that the file has been deleted.
        list.retain(|p| p.is_absolute() && !matches!(p.try_exists(), Ok(false)));
    }
    let mut changed = list.len() != previous;
    for path in paths {
        let path = std::path::absolute(path).map_err(|e| e.to_string())?;
        changed |= list.insert(path);
    }
    if changed {
        let bytes = serde_json::to_vec_pretty(&list).map_err(|e| e.to_string())?;
        if bytes.len() > MAX_HISTORY_BYTES {
            return Err("Skin list is too large.".into());
        }
        atomic(&root.join(HISTORY), &bytes)?;
    }
    Ok(())
}

pub(crate) fn select_skin(root: &Path, skin: Option<&Path>) -> Result<(), String> {
    let file = root.join("skin.txt");
    let previous = fs::read_to_string(&file).ok();
    let previous = previous
        .as_deref()
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .map(Path::new);
    let paths: Vec<_> = previous.into_iter().chain(skin).collect();
    remember(root, &paths, false)?;
    let value = skin
        .unwrap_or_else(|| Path::new(""))
        .to_str()
        .ok_or("Unsupported skin path.")?;
    atomic(&file, value.as_bytes())
}

#[derive(Default, Serialize, Deserialize)]
struct Label {
    name: Option<String>,
    hidden: bool,
    pinned: bool,
}
fn labels(root: &Path) -> Result<BTreeMap<String, Label>, String> {
    match fs::read(root.join("skin-labels.json")) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    }
}
pub(crate) fn edit_label(root: &Path, path: &Path, action: &Action) -> Result<(), String> {
    let mut labels = labels(root)?;
    let key = source_key(Some(path));
    if matches!(action, Action::Skin(_)) && !labels.get(&key).is_some_and(|s| s.hidden) {
        return Ok(());
    }
    let s = labels.entry(key).or_default();
    match action {
        Action::RenameSkin(name)
            if !name.trim().is_empty()
                && name.chars().count() <= 100
                && !name.chars().any(char::is_control) =>
        {
            s.name = Some(name.trim().to_owned())
        }
        Action::PinSkin => s.pinned = !s.pinned,
        Action::RemoveSkin => {
            s.hidden = true;
            s.pinned = false;
        }
        Action::Skin(_) => s.hidden = false,
        _ => return Err("Choose a valid name (1–100 characters)".into()),
    }
    atomic(
        &root.join("skin-labels.json"),
        &serde_json::to_vec_pretty(&labels).map_err(|e| e.to_string())?,
    )
}
pub(crate) fn choices(root: &Path, active: Option<&Path>) -> Vec<ritsu_contracts::SkinChoice> {
    let mut labels = labels(root).unwrap_or_default();
    catalogue(
        root,
        active,
        &Designs::read(root).unwrap_or_default(),
        &mut Panel::default(),
    )
    .into_iter()
    .map(|path| {
        let s = labels.remove(&source_key(Some(&path))).unwrap_or_default();
        ritsu_contracts::SkinChoice {
            active: Some(path.as_path()) == active,
            name: s.name.unwrap_or_else(|| {
                path.file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            }),
            path,
            pinned: s.pinned,
        }
    })
    .collect()
}
fn regular(path: &Path) -> bool {
    let Ok(meta) = path.symlink_metadata() else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    meta.is_file() || meta.is_dir()
}

fn extension(path: &Path, suffix: &str) -> bool {
    path.extension()
        .is_some_and(|s| s.eq_ignore_ascii_case(suffix))
}

fn is_sibling(path: &Path) -> bool {
    if !regular(path) {
        return false;
    }
    if path.is_file() {
        return extension(path, "osk");
    }
    [
        "skin.ini",
        "hitcircle.png",
        "hitcircle@2x.png",
        "cursor.png",
        "cursor@2x.png",
    ]
    .iter()
    .any(|name| path.join(name).is_file())
}

/// Register paths only. Neither selecting the first result nor changing a
/// linked osu! installation is part of adding the collection.
pub(crate) fn index_skins(profile: &Path, selected: &Path) -> Result<usize, String> {
    let child = selected.join("Skins");
    let dir = if child.is_dir() { &child } else { selected };
    if !regular(dir) || !dir.is_dir() {
        return Err("Choose your osu! installation or its Skins directory.".into());
    }
    let entries = fs::read_dir(dir).map_err(|e| format!("Cannot read skins. {e}"))?;
    let mut skins = vec![];
    for (n, entry) in entries.enumerate() {
        if n >= 4096 {
            return Err("Too many entries. Choose a smaller Skins directory.".into());
        }
        let path = entry
            .map_err(|e| format!("Cannot read skin entry. {e}"))?
            .path();
        if is_sibling(&path) {
            skins.push(path);
        }
    }
    if skins.is_empty() {
        return Err(
            "No skins found. Choose the folder containing the individual skins or .osk archives."
                .into(),
        );
    }
    let paths = skins.iter().map(PathBuf::as_path).collect::<Vec<_>>();
    remember(profile, &paths, false)?;
    Ok(paths.len())
}

pub(super) fn catalogue(
    root: &Path,
    active: Option<&Path>,
    saved: &Designs,
    panel: &mut Panel,
) -> Vec<PathBuf> {
    let known = history(root).unwrap_or_else(|e| {
        panel.message = e;
        Default::default()
    });
    let mut dirs = BTreeSet::new();
    let mut seen = HashSet::new();
    let mut result = vec![];
    let mut insert = |path: &Path| {
        if regular(path) && seen.insert(source_key(Some(path))) {
            result.push(path.to_owned());
        }
    };
    let previous = saved
        .skins
        .keys()
        .map(Path::new)
        .filter(|p| p.is_absolute());
    for path in active
        .into_iter()
        .chain(
            known
                .iter()
                .map(PathBuf::as_path)
                .filter(|p| p.is_absolute()),
        )
        .chain(previous)
    {
        insert(path);
        if let Some(parent) = path.parent().filter(|p| {
            p.file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("Skins"))
        }) {
            if regular(parent) {
                dirs.insert(parent.to_owned());
            }
        }
    }
    for dir in dirs {
        if let Ok(files) = fs::read_dir(dir) {
            for entry in files.flatten().take(4096) {
                let path = entry.path();
                if is_sibling(&path) {
                    insert(&path);
                }
            }
        }
    }
    if let Ok(labels) = labels(root) {
        result.retain(|p| {
            Some(p.as_path()) == active
                || !labels.get(&source_key(Some(p))).is_some_and(|s| s.hidden)
        });
    }
    result.sort_by_cached_key(|p| {
        (
            p.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase(),
            p.clone(),
        )
    });
    result
}

impl Session {
    pub(super) fn refresh_skins(&mut self, added: Option<&Path>) -> Result<(), String> {
        if let Some(path) = added {
            if !path.is_dir() && !extension(path, "osk") && !extension(path, "zip") {
                return Err("Choose a skin folder or a .osk archive.".into());
            }
            let archive = ritsu_client::SkinArchive::open(path)?;
            if !archive.files().any(|file| {
                let file = Path::new(file);
                file.file_name()
                    .is_some_and(|n| n.eq_ignore_ascii_case("skin.ini"))
                    || ["png", "wav", "ogg", "mp3"]
                        .iter()
                        .any(|ext| extension(file, ext))
            }) {
                return Err("No skin assets found.".into());
            }
        }
        remember(&self.root, added.as_slice(), true)?;
        self.skins = catalogue(
            &self.root,
            self.skin.as_deref(),
            &self.saved,
            &mut self.panel,
        );
        self.panel.message = format!("{} local skins available.", self.skins.len());
        Ok(())
    }
}

pub(crate) fn restore_hidden(root: &Path) -> Result<usize, String> {
    let mut list = labels(root)?;
    let mut count = 0;
    for label in list.values_mut().filter(|s| s.hidden) {
        label.hidden = false;
        count += 1;
    }
    if count > 0 {
        atomic(
            &root.join("skin-labels.json"),
            &serde_json::to_vec_pretty(&list).map_err(|e| e.to_string())?,
        )?;
    }
    Ok(count)
}
