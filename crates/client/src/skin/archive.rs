//! Shared read-only inventory. File names never become extraction targets.
use super::*;

pub(crate) fn safe_name(value: &str) -> Option<String> {
    let path = value.replace('\\', "/").to_lowercase();
    if path.len() > 1024
        || path
            .chars()
            .any(|c| c.is_control() || "<>:\"|?*".contains(c))
    {
        return None;
    }
    for part in path.split('/') {
        let stem = part.split('.').next()?.trim_end();
        if part.is_empty()
            || part.ends_with(['.', ' '])
            || part.len() > 255
            || matches!(stem, "con" | "prn" | "aux" | "nul" | "conin$" | "conout$")
            || stem
                .strip_prefix("com")
                .or_else(|| stem.strip_prefix("lpt"))
                .is_some_and(|s| s.chars().count() == 1 && "0123456789¹²³".contains(s))
        {
            return None;
        }
    }
    Some(path)
}

/// A skin that osu!lazer keeps. Its files stay there, under their hash. The
/// first line holds the name and the store, so a list reads nothing else.
pub struct LinkedSkin {
    pub name: String,
    pub store: PathBuf,
    pub files: BTreeMap<String, String>,
}

impl LinkedSkin {
    pub const EXTENSION: &str = "lazerskin";

    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        let mut bytes =
            serde_json::to_vec(&(&self.name, &self.store)).map_err(|e| e.to_string())?;
        bytes.push(b'\n');
        serde_json::to_writer(&mut bytes, &self.files).map_err(|e| e.to_string())?;
        Ok(bytes)
    }
    pub fn is(path: &Path) -> bool {
        path.extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(Self::EXTENSION))
    }
    fn open(path: &Path) -> std::io::Result<(String, PathBuf, impl BufRead)> {
        let mut file = BufReader::new(File::open(path)?.take(MAX_LINK));
        let mut line = String::new();
        file.read_line(&mut line)?;
        let (name, store) = serde_json::from_str(&line)?;
        Ok((name, store, file))
    }
    fn read(path: &Path) -> Result<Self, String> {
        let (name, store, file) = Self::open(path).map_err(|e| format!("Cannot open skin: {e}"))?;
        let files =
            serde_json::from_reader(file).map_err(|e| format!("Cannot read skin list: {e}"))?;
        Ok(Self { name, store, files })
    }
    /// The only place where a hash becomes a path.
    fn stored(&self, hash: &str) -> Option<PathBuf> {
        (hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit()))
            .then(|| self.store.join(&hash[..1]).join(&hash[..2]).join(hash))
    }
}

/// What the player calls a skin, whatever its path looks like.
pub fn skin_name(path: &Path) -> String {
    if LinkedSkin::is(path)
        && let Ok((name, ..)) = LinkedSkin::open(path)
    {
        return name;
    }
    // A folder such as "WhiteCat 2.1" has no extension to lose.
    let archive = !path.is_dir()
        && ["osk", "zip", LinkedSkin::EXTENSION]
            .iter()
            .any(|e| path.extension().is_some_and(|p| p.eq_ignore_ascii_case(e)));
    let name = if archive {
        path.file_stem()
    } else {
        path.file_name()
    };
    name.unwrap_or_default().to_string_lossy().into_owned()
}

enum Origin {
    File(PathBuf),
    Zip(usize),
}
struct Entry {
    name: String,
    origin: Origin,
    size: u64,
    stamp: u128,
}

#[derive(Default)]
pub struct SkinArchive {
    entries: BTreeMap<String, Entry>,
    archive: Option<zip::ZipArchive<File>>,
    read_bytes: usize,
    visited: usize,
    prefix: String,
    pub(super) warnings: Vec<String>,
}

pub(super) fn linked(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    meta.is_symlink()
}

impl SkinArchive {
    /// Export must fail closed if an entry would be dropped.
    pub fn open(path: &Path) -> Result<Self, String> {
        let archive = Self::inventory(path, true)?;
        if let Some(error) = archive.warnings.first() {
            return Err(error.clone());
        }
        Ok(archive)
    }

    pub(crate) fn inventory(path: &Path, detect_root: bool) -> Result<Self, String> {
        let mut source = Self::default();
        let meta = path
            .symlink_metadata()
            .map_err(|e| format!("Cannot open skin: {e}"))?;
        if linked(&meta) {
            return Err("Skin source is a link".into());
        }
        if meta.is_dir() {
            source.scan_dir(path, path, 0)?;
        } else if LinkedSkin::is(path) {
            source.add_linked(&LinkedSkin::read(path)?)?;
        } else {
            if !meta.is_file() || meta.len() > MAX_ARCHIVE {
                return Err("Invalid skin archive or larger than 512 MiB.".into());
            }
            let file = File::open(path).map_err(|e| format!("Cannot open skin: {e}"))?;
            let archive =
                zip::ZipArchive::new(file).map_err(|e| format!("Cannot read .osk: {e}"))?;
            if archive.len() > MAX_FILES {
                return Err("Skin archive has too many files.".into());
            }
            for i in 0..archive.len() {
                let file = archive
                    .by_index_data(i)
                    .map_err(|e| format!("Skin archive: {e}"))?;
                if file.is_dir() && !file.is_symlink() && file.enclosed_name().is_some() {
                    continue;
                }
                if !file.is_file() || file.enclosed_name().is_none() {
                    source.warnings.push(format!("Unsafe archive entry {i}"));
                    continue;
                }
                source.add(Entry {
                    name: file.name().map_err(|e| e.to_string())?.replace('\\', "/"),
                    origin: Origin::Zip(i),
                    size: file.size(),
                    stamp: file.crc32() as u128,
                })?;
            }
            source.archive = Some(archive);
        }
        if detect_root && !source.entries.contains_key("skin.ini") {
            let mut roots = source
                .entries
                .iter()
                .filter(|(k, _)| k.ends_with("/skin.ini"));
            if let Some((_, entry)) = roots.next()
                && roots.next().is_none()
            {
                source.prefix = entry.name[..entry.name.len() - 8].to_owned();
            } else if let Some(dir) = source
                .entries
                .values()
                .next()
                .and_then(|e| e.name.split_once('/'))
                .map(|(d, _)| d.to_owned())
            {
                let prefix = format!("{dir}/");
                if source.files().all(|n| n.starts_with(&prefix)) {
                    source.prefix = prefix;
                }
            }
        }
        Ok(source)
    }

    fn add(&mut self, entry: Entry) -> Result<(), String> {
        let Some(key) = safe_name(&entry.name) else {
            self.warnings.push("Skipped unsafe skin file name".into());
            return Ok(());
        };
        if self.entries.insert(key.clone(), entry).is_some() {
            return Err(format!("Duplicate skin file: {key}"));
        }
        Ok(())
    }

    fn add_linked(&mut self, skin: &LinkedSkin) -> Result<(), String> {
        if skin.files.len() > MAX_FILES {
            return Err("Skin has too many files.".into());
        }
        let mut missing = 0;
        for (name, hash) in &skin.files {
            let file = skin.stored(hash);
            let found = file.and_then(|p| Some((p.symlink_metadata().ok()?, p)));
            let Some((meta, path)) = found.filter(|(m, _)| m.is_file() && !linked(m)) else {
                missing += 1;
                continue;
            };
            self.add(Entry {
                name: name.clone(),
                origin: Origin::File(path),
                size: meta.len(),
                // The hash is the content.
                stamp: u128::from_str_radix(&hash[..32], 16).unwrap_or_default(),
            })?;
        }
        if missing == skin.files.len() {
            return Err("Its files are no longer in osu!lazer.".into());
        }
        if missing > 0 {
            self.warnings
                .push(format!("{missing} file(s) are no longer in osu!lazer"));
        }
        Ok(())
    }

    fn scan_dir(&mut self, root: &Path, path: &Path, depth: usize) -> Result<(), String> {
        if depth > 16 {
            return Err("Skin folder tree too deep".into());
        }
        for item in fs::read_dir(path).map_err(|e| format!("Cannot read skin folder: {e}"))? {
            self.visited += 1;
            if self.visited > MAX_FILES {
                return Err("Skin folder has too many entries".into());
            }
            let path = item.map_err(|e| e.to_string())?.path();
            let meta = path.symlink_metadata().map_err(|e| e.to_string())?;
            if linked(&meta) {
                self.warnings.push("Skipped link in skin directory".into());
                continue;
            }
            if meta.is_dir() {
                self.scan_dir(root, &path, depth + 1)?;
            } else if meta.is_file() {
                let name = path
                    .strip_prefix(root)
                    .ok()
                    .and_then(Path::to_str)
                    .ok_or("Invalid skin path")?
                    .replace('\\', "/");
                let stamp = meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |t| t.as_nanos());
                self.add(Entry {
                    name,
                    origin: Origin::File(path),
                    size: meta.len(),
                    stamp,
                })?;
            }
        }
        Ok(())
    }

    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.entries.values().map(|e| e.name.as_str())
    }
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    pub(crate) fn manifest(&self) -> (String, BTreeMap<String, u64>) {
        // Inventory revision is cheap for large archives. Selected assets have separate content digests.
        let mut hash = blake3::Hasher::new();
        let files = self
            .entries
            .values()
            .map(|entry| {
                hash.update(entry.name.as_bytes())
                    .update(&[0])
                    .update(&entry.size.to_le_bytes())
                    .update(&entry.stamp.to_le_bytes());
                (entry.name.clone(), entry.size)
            })
            .collect();
        (hash.finalize().to_string(), files)
    }

    pub(super) fn original(&self, name: &str) -> Option<&str> {
        self.entries
            .get(&format!("{}{name}", self.prefix).to_lowercase())
            .map(|e| e.name.as_str())
    }
    pub fn read_relative(&mut self, name: &str, max: u64) -> Result<Option<Vec<u8>>, String> {
        self.original(name)
            .map(str::to_owned)
            .map(|name| self.read(&name, max))
            .transpose()
    }
    pub fn read(&mut self, original: &str, max: u64) -> Result<Vec<u8>, String> {
        let entry = self
            .entries
            .get(&original.to_lowercase())
            .ok_or("Unknown skin file")?;
        let limit = max.min((MAX_TOTAL - self.read_bytes) as u64);
        if entry.size > limit {
            return Err(format!("Skin file or total budget exceeded: {original}"));
        }
        let mut data = Vec::new();
        let reader: Box<dyn Read + '_> = match &entry.origin {
            Origin::File(path) => {
                if linked(&path.symlink_metadata().map_err(|e| e.to_string())?) {
                    return Err("Linked skin file".into());
                }
                Box::new(File::open(path).map_err(|e| e.to_string())?)
            }
            Origin::Zip(i) => Box::new(
                self.archive
                    .as_mut()
                    .expect("archive")
                    .by_index(*i)
                    .map_err(|e| e.to_string())?,
            ),
        };
        let result = reader.take(limit + 1).read_to_end(&mut data);
        self.read_bytes = (self.read_bytes + data.len()).min(MAX_TOTAL);
        result.map_err(|e| e.to_string())?;
        if data.len() as u64 != entry.size {
            return Err(format!("Changed skin file: {original}"));
        }
        Ok(data)
    }
}
