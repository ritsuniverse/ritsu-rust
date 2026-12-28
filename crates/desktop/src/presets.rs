//! One local preset book per active profile. External files are explicit transfers only.
use crate::{library::atomic, App};
use ritsu_contracts::presets::{import_json, Edit, Preset};
use std::{
    collections::HashSet,
    fs,
    io::{Read, Write},
    path::Path,
};

pub(super) const BOOK: &str = "mod-presets-v1.json";
const LIMIT: u64 = 4 * 1024 * 1024;

fn bytes(file: fs::File) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() as u64 > LIMIT {
        return Err("Preset file exceeds 4 MiB".into());
    }
    Ok(data)
}
fn validate(list: &[Preset]) -> Result<(), String> {
    let mut names = HashSet::new();
    for preset in list {
        preset.validate()?;
        if !names.insert(preset.name.trim().to_lowercase()) {
            return Err("A preset with that name already exists".into());
        }
    }
    Ok(())
}

const ARCHIVE: &str = "archived-mod-presets-v1.json";

pub(super) fn read(dir: &Path) -> Result<Vec<Preset>, String> {
    read_path(&dir.join(BOOK))
}

fn read_path(path: &Path) -> Result<Vec<Preset>, String> {
    let file = match fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.to_string()),
    };
    let list: Vec<Preset> = serde_json::from_slice(&bytes(file)?).map_err(|e| e.to_string())?;
    validate(&list)?;
    Ok(list)
}

fn export(preset: &Preset, path: &Path) -> Result<(), String> {
    export_bytes(&preset.export_json()?, path)
}

pub(super) fn export_bytes(data: &[u8], path: &Path) -> Result<(), String> {
    if data.len() as u64 > LIMIT {
        return Err("Preset export exceeds the 4 MiB import limit".into());
    }
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
    {
        return Err("Choose a .json filename".into());
    }
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Missing directory")?)
        .map_err(|e| e.to_string())?;
    tmp.write_all(data)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    tmp.persist_noclobber(path)
        .map_err(|e| format!("Choose a new file ({e})"))?;
    Ok(())
}

pub(super) fn update(
    dir: &Path,
    current: &[Preset],
    edit: Edit,
) -> Result<(Vec<Preset>, String), String> {
    let mut list = read(dir)?;
    if list != current {
        return Err("Presets changed on disk. Reload this profile first.".into());
    }
    let message = match edit {
        Edit::Save(name, config) => {
            let name = name.trim().to_owned();
            if let Some(preset) = list.iter_mut().find(|p| p.name == name) {
                preset.config = config;
                "Preset replaced".into()
            } else {
                list.push(Preset {
                    name,
                    description: String::new(),
                    config,
                });
                "Preset saved".into()
            }
        }
        Edit::Rename(i, name) => {
            list.get_mut(i).ok_or("Unknown preset")?.name = name.trim().to_owned();
            "Preset renamed".into()
        }
        Edit::Delete(i) => {
            if i >= list.len() {
                return Err("Unknown preset".into());
            }
            let mut archived = read_path(&dir.join(ARCHIVE))?;
            archived.retain(|p| !p.name.eq_ignore_ascii_case(&list[i].name));
            archived.push(list[i].clone());
            save_list(&dir.join(ARCHIVE), &archived)?;
            list.remove(i);
            "Preset deleted".into()
        }
        Edit::Import(path) => {
            let data = bytes(fs::File::open(path).map_err(|e| e.to_string())?)?;
            let (added, skipped) = import_json(&data, &list)?;
            let msg = format!(
                "Imported {} presets, skipped {skipped} duplicates or unsupported entries",
                added.len()
            );
            list.extend(added);
            msg
        }
        Edit::Export(i, path) => {
            export(list.get(i).ok_or("Unknown preset")?, &path)?;
            return Ok((list, format!("Exported to {}", path.display())));
        }
    };
    if list != current {
        save_list(&dir.join(BOOK), &list)?;
    }
    Ok((list, message))
}

fn save_list(path: &Path, list: &[Preset]) -> Result<(), String> {
    validate(list)?;
    let data = serde_json::to_vec(list).map_err(|e| e.to_string())?;
    if data.len() as u64 > LIMIT {
        return Err("Preset library exceeds 4 MiB".into());
    }
    atomic(path, &data)
}

pub(super) fn restore(dir: &Path, current: &[Preset]) -> Result<usize, String> {
    let mut list = read(dir)?;
    if list != current {
        return Err("Presets changed on disk. Reload this profile first.".into());
    }
    let old = read_path(&dir.join(ARCHIVE))?;
    let mut names: HashSet<_> = list.iter().map(|p| p.name.trim().to_lowercase()).collect();
    list.extend(
        old.into_iter()
            .filter(|p| names.insert(p.name.trim().to_lowercase())),
    );
    if list.len() != current.len() {
        save_list(&dir.join(BOOK), &list)?;
    }
    Ok(list.len() - current.len())
}

impl App {
    pub(super) fn init_presets(&mut self) {
        let (list, msg) = match read(&self.lib.dir) {
            Ok(list) => (list, None),
            Err(e) => (vec![], Some(format!("Cannot load presets: {e}"))),
        };
        self.presets = list;
        self.ui.set_presets(self.presets.clone(), msg);
    }
    pub(super) fn edit_preset(&mut self, edit: Edit) {
        match update(&self.lib.dir, &self.presets, edit) {
            Ok((list, msg)) => {
                self.presets = list;
                self.ui.set_presets(self.presets.clone(), Some(msg));
            }
            Err(e) => self.ui.preset_message(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritsu_contracts::{mods, profiles::PlayConfig};
    #[test]
    fn edit_and_transfer_are_profile_local() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let save = |name: &str, bits| Edit::Save(name.into(), PlayConfig::standard(bits));
        let (one, _) = update(a.path(), &[], save("First", mods::HD)).unwrap();
        assert!(read(b.path()).unwrap().is_empty());
        assert!(update(a.path(), &[], save("Stale", 0)).is_err());
        assert!(update(a.path(), &one, save("first", mods::DT)).is_err());
        let (two, _) = update(a.path(), &one, save("First", mods::NC)).unwrap();
        assert_eq!(two.len(), 1);
        let (named, _) = update(a.path(), &two, Edit::Rename(0, "Second".into())).unwrap();
        assert_eq!(named, read(a.path()).unwrap());
        let path = a.path().join("transfer.json");
        update(a.path(), &named, Edit::Export(0, path.clone())).unwrap();
        assert!(update(a.path(), &named, Edit::Export(0, path.clone())).is_err());
        let (imported, _) = update(b.path(), &[], Edit::Import(path)).unwrap();
        assert_eq!(imported, named);
        update(a.path(), &named, Edit::Delete(0)).unwrap();
        assert!(read(a.path()).unwrap().is_empty());
        assert_eq!(read(b.path()).unwrap(), named);
    }
    #[test]
    fn damaged_book_is_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(BOOK);
        fs::write(&path, b"broken").unwrap();
        assert!(update(
            dir.path(),
            &[],
            Edit::Save("New".into(), PlayConfig::standard(mods::HD))
        )
        .is_err());
        assert_eq!(fs::read(path).unwrap(), b"broken");
    }
}
