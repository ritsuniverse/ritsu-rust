//! Last actual start per profile, ruleset and difficulty. Independent of scores.
use crate::{
    library::{atomic, Library},
    App,
};
use ritsu_contracts::profiles::Ruleset;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::SystemTime,
};

type Starts = BTreeMap<String, SystemTime>;

fn file(dir: &Path, mode: Ruleset) -> PathBuf {
    dir.join(format!("recent-{}.json", mode as u8))
}

fn read(dir: &Path, mode: Ruleset) -> Result<Starts, String> {
    match std::fs::read(file(dir, mode)) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Starts::new()),
        Err(e) => Err(e.to_string()),
    }
}

pub(super) fn record(dir: &Path, mode: Ruleset, key: &str, time: SystemTime) -> Result<(), String> {
    let mut starts = read(dir, mode)?;
    starts.insert(key.to_owned(), time);
    atomic(
        &file(dir, mode),
        &serde_json::to_vec(&starts).map_err(|e| e.to_string())?,
    )
}

pub(super) fn apply_native(
    dir: &Path,
    mode: Ruleset,
    maps: &mut [ritsu_contracts::MapInfo],
    ids: &[String],
) {
    if let Ok(starts) = read(dir, mode) {
        for (map, id) in maps.iter_mut().zip(ids) {
            map.catalogue.last_played = map.catalogue.last_played.max(starts.get(id).copied());
        }
    }
}

// Linked filenames are content hashes, available before the rating worker
// has computed the local replay ID. Local maps already have that ID.
fn key(lib: &Library, row: usize) -> Option<&str> {
    if lib.linked_for(row).is_some() {
        lib.files.get(row)?.file_name()?.to_str()
    } else {
        lib.ids
            .get(row)
            .map(String::as_str)
            .filter(|id| !id.is_empty())
    }
}

impl App {
    pub(super) fn record_start(&mut self) {
        if self.synthetic || self.playback.is_some() || self.screen != crate::Screen::Playing {
            return;
        }
        let Some(id) = key(&self.lib, self.selected) else {
            return;
        };
        let now = SystemTime::now();
        if let Err(e) = record(&self.lib.dir, Ruleset::Osu, id, now) {
            self.ui.warn(format!("Could not save last played. {e}"));
        }
        self.lib.maps[self.selected].catalogue.last_played = Some(now);
        self.filter_revision = self.filter_revision.wrapping_add(1);
    }

    pub(super) fn sync_starts(&mut self, revision: u64) {
        if self.recent_revision == Some(revision) {
            return;
        }
        self.recent_revision = Some(revision);
        let mut starts = read(&self.lib.dir, Ruleset::Osu).unwrap_or_default();
        if let Some((id, source, time)) = crate::home::previous_attempt(&self.lib.dir) {
            starts.entry(id).or_insert(time);
            if source.len() == 64 && source.bytes().all(|b| b.is_ascii_hexdigit()) {
                starts.entry(source).or_insert(time);
            }
        }
        if starts.is_empty() {
            return;
        }
        for row in 0..self.lib.maps.len() {
            if let Some(&time) = key(&self.lib, row).and_then(|id| starts.get(id)) {
                let last = &mut self.lib.maps[row].catalogue.last_played;
                *last = (*last).max(Some(time));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn starts_without_scores_survive_reopening_and_previews_are_ignored() {
        let temp = tempfile::tempdir().unwrap();
        let open = || App::new(temp.path().to_owned(), None).unwrap();
        let mut app = open();
        app.record_start();
        assert!(!file(temp.path(), Ruleset::Osu).exists());
        app.screen = crate::Screen::Playing;
        app.playback = Some((0, 0));
        app.record_start();
        assert!(!file(temp.path(), Ruleset::Osu).exists());
        app.playback = None;
        for row in [0, 1] {
            app.selected = row;
            app.record_start();
        }
        let mut fresh = open();
        fresh.sync_starts(1);
        assert!(fresh.lib.maps[0].catalogue.last_played.is_some());
        assert!(fresh.lib.maps[1].catalogue.last_played >= fresh.lib.maps[0].catalogue.last_played);
        assert_eq!(fresh.lib.maps[1].best, 0);
        assert!(!fresh.lib.has(1));
        assert!(read(temp.path(), Ruleset::Catch).unwrap().is_empty());
    }
}
