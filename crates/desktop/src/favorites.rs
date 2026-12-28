//! Profile-owned favorites survive source switches and row reordering.
use crate::library::{atomic, Library};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(crate) struct Favorites {
    synced: Option<(PathBuf, u64)>,
}

pub(super) fn read(profile: &Path) -> Result<BTreeSet<PathBuf>, String> {
    match std::fs::read(profile.join("favorites.json")) {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).map_err(|e| format!("Cannot parse favorites.json: {e}"))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeSet::new()),
        Err(e) => Err(format!("Cannot read favorites.json: {e}")),
    }
}

impl Favorites {
    pub(crate) fn sync(&mut self, lib: &mut Library, revision: u64) {
        if self
            .synced
            .as_ref()
            .is_some_and(|(dir, rev)| dir == &lib.dir && *rev == revision)
        {
            return;
        }
        let paths = read(&lib.dir).unwrap_or_default();
        for (map, file) in lib.maps.iter_mut().zip(&lib.files) {
            map.favorite = paths.contains(file);
        }
        self.synced = Some((lib.dir.clone(), revision));
    }

    pub(crate) fn toggle(&mut self, lib: &mut Library, i: usize) -> Result<(), String> {
        let file = lib.files.get(i).ok_or("Select a difficulty")?;
        let map = lib.maps.get_mut(i).ok_or("Select a difficulty")?;
        map.favorite = toggle_path(&lib.dir, file)?;
        Ok(())
    }
}
pub(super) fn toggle_path(dir: &Path, file: &Path) -> Result<bool, String> {
    // Never overwrite unreadable data or discard paths from inactive sources.
    let mut paths = read(dir)?;
    let favorite = !paths.remove(file);
    if favorite {
        paths.insert(file.to_owned());
    }
    let bytes = serde_json::to_vec_pretty(&paths).map_err(|e| e.to_string())?;
    atomic(&dir.join("favorites.json"), &bytes)
        .map_err(|e| format!("Cannot save favorites.json: {e}"))?;
    Ok(favorite)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::demo;

    #[test]
    fn favorites_follow_paths_across_reloads_and_stay_in_the_profile() {
        let dir = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let mut lib = Library::new(dir.path().into());
        lib.scan(&demo(dir.path()).unwrap()).unwrap();
        let mut favorites = Favorites::default();
        favorites.sync(&mut lib, 0);
        favorites.toggle(&mut lib, 2).unwrap();
        favorites.toggle(&mut lib, 0).unwrap();
        let saved: Vec<PathBuf> =
            serde_json::from_slice(&std::fs::read(dir.path().join("favorites.json")).unwrap())
                .unwrap();
        assert_eq!(saved, [lib.files[0].clone(), lib.files[2].clone()]);
        lib.maps.swap(0, 1);
        lib.files.swap(0, 1);
        lib.dir = other.path().into();
        favorites.sync(&mut lib, 0);
        assert!(lib.maps.iter().all(|map| !map.favorite));
        lib.dir = dir.path().into();
        let mut reopened = Favorites::default();
        reopened.sync(&mut lib, 1);
        assert!(!lib.maps[0].favorite && lib.maps[1].favorite && lib.maps[2].favorite);
        reopened.toggle(&mut lib, 1).unwrap();
        assert!(!lib.maps[1].favorite);
        assert_eq!(
            read(dir.path()).unwrap(),
            BTreeSet::from([lib.files[2].clone()])
        );
    }

    #[test]
    fn invalid_file_and_missing_selection_leave_the_profile_intact() {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::new(dir.path().into());
        lib.scan(&demo(dir.path()).unwrap()).unwrap();
        let path = dir.path().join("favorites.json");
        std::fs::write(&path, b"[").unwrap();
        let mut favorites = Favorites::default();
        favorites.sync(&mut lib, 1);
        assert!(favorites.toggle(&mut lib, 0).is_err());
        assert!(favorites.toggle(&mut lib, usize::MAX).is_err());
        assert!(!lib.maps[0].favorite);
        assert_eq!(std::fs::read(path).unwrap(), b"[");
    }
}
