//! Hidden rows are a Song Select preference, never a library mutation.
use super::{App, Screen};
use ritsu_contracts::profiles::Ruleset;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

const FILE: &str = "hidden-difficulties-v1.json";
type Rows = BTreeSet<(String, PathBuf)>;
#[derive(Default)]
pub(super) struct State {
    synced: Option<(PathBuf, Ruleset, u64, usize)>,
}
fn read(root: &Path) -> Result<Rows, String> {
    match std::fs::read(root.join(FILE)) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|e| format!("Cannot read hidden difficulties: {e}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Rows::new()),
        Err(e) => Err(e.to_string()),
    }
}
fn edit(dir: &Path, entry: Option<(String, PathBuf)>) -> Result<String, String> {
    let mut rows = read(dir)?;
    let message = if let Some(row) = entry {
        rows.insert(row);
        "Hidden from Song Select · /restore maps to undo".into()
    } else {
        let n = rows.len();
        rows.clear();
        format!("Restored {n} hidden difficulties")
    };
    crate::library::atomic(
        &dir.join(FILE),
        &serde_json::to_vec_pretty(&rows).map_err(|e| e.to_string())?,
    )?;
    Ok(message)
}
impl App {
    pub(super) fn sync_hidden(&mut self) {
        if self.modes.active() && self.modes.projection.is_none() {
            return;
        }
        let mode = self.modes.mode.unwrap_or(Ruleset::Osu);
        let rev = self.browser_revision();
        let lib = self.browser_library();
        if self.hidden.synced.as_ref().is_some_and(|(dir, m, r, len)| {
            dir == &lib.dir && *m == mode && *r == rev && *len == lib.files.len()
        }) {
            return;
        }
        let key = (lib.dir.clone(), mode, rev, lib.files.len());
        let rows = read(&lib.dir).map(|paths| {
            let label = format!("{mode:?}");
            let files: BTreeSet<_> = paths
                .into_iter()
                .filter_map(|(m, p)| (m == label).then_some(p))
                .collect();
            if files.is_empty() {
                return BTreeSet::new();
            }
            lib.files
                .iter()
                .enumerate()
                .filter_map(|(i, f)| files.contains(f).then_some(i))
                .collect()
        });
        self.hidden.synced = Some(key);
        if let Err(e) = &rows {
            self.ui.notify(e.clone())
        }
        self.ui.hidden_difficulties(rows.unwrap_or_default());
    }
    pub(super) fn change_hidden(&mut self, hide: bool) -> Result<String, String> {
        if self.screen != Screen::Select || self.link.busy() || self.launch.is_some() {
            return Err("Wait for Song Select".into());
        }
        let entry = if hide {
            if self.modes.active() && self.modes.projection.is_none() {
                return Err("Wait for the mode library".into());
            }
            let mode = self.modes.mode.unwrap_or(Ruleset::Osu);
            let path = self
                .browser_library()
                .files
                .get(self.browser_selected())
                .ok_or("Select a difficulty")?;
            Some((format!("{mode:?}"), path.clone()))
        } else {
            None
        };
        let msg = edit(&self.lib.dir, entry)?;
        self.hidden.synced = None;
        self.sync_hidden();
        Ok(msg)
    }
}
#[test]
fn same_source_can_be_hidden_per_mode_without_touching_files() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    let file = dir.join("map.osu");
    std::fs::write(&file, b"map").unwrap();
    for mode in ["Taiko", "Osu", "Taiko"] {
        edit(dir, Some((mode.into(), file.clone()))).unwrap();
    }
    assert_eq!(read(dir).unwrap().len(), 2);
    edit(dir, None).unwrap();
    assert!(read(dir).unwrap().is_empty());
    assert_eq!(std::fs::read(file).unwrap(), b"map");
    std::fs::write(dir.join(FILE), b"invalid").unwrap();
    assert!(edit(dir, None).is_err());
    assert_eq!(std::fs::read(dir.join(FILE)).unwrap(), b"invalid");
}
