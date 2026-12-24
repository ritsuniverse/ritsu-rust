//! Explicit preset transfers. Existing entries always win on import.
use super::*;
use crate::{
    presets,
    profiles::native::{History, Sources},
};
use ritsu_contracts::profiles::{Book, Ruleset};
const MODES: [Ruleset; 3] = [Ruleset::Taiko, Ruleset::Catch, Ruleset::Mania];

fn rebuild(dir: &Path, sources: [Sources; 3]) -> Result<String, String> {
    let mut rows = serde_json::Map::new();
    let mut total = 0;
    let mut record = |mode: Ruleset, book: Book| {
        let summary = book.summary();
        total += book.plays.len();
        rows.insert(format!("{mode:?}"),serde_json::json!({"scores":book.plays.len(),"pp":summary.pp,"accuracy":summary.accuracy}));
    };
    record(Ruleset::Osu, crate::profiles::read(dir)?);
    for (mode, source) in MODES.into_iter().zip(sources) {
        record(mode, History::load(dir, mode, source)?.book);
    }
    let file = dir.join("statistics-report.json");
    atomic(
        &file,
        &serde_json::to_vec_pretty(&rows).map_err(|e| e.to_string())?,
    )?;
    Ok(format!(
        "Rebuilt statistics for {total} scores across four modes. Report at {}",
        file.display()
    ))
}

#[test]
fn rebuild_preserves_scores_and_last_good_report() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path();
    rebuild(dir, Default::default()).unwrap();
    let file = dir.join("statistics-report.json");
    let bytes = fs::read(&file).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&bytes)
            .unwrap()
            .as_object()
            .unwrap()
            .len(),
        4
    );
    let scores = dir.join(crate::profiles::HISTORY);
    fs::write(&scores, b"bad").unwrap();
    assert!(rebuild(dir, Default::default()).is_err());
    assert_eq!(bytes, fs::read(file).unwrap());
    assert_eq!(fs::read(scores).unwrap(), b"bad");
}
use ritsu_contracts::presets::{Edit, Preset};

fn transfer(list: &[Preset]) -> Result<Vec<u8>, String> {
    let mut rows = vec![];
    for preset in list {
        let row: Vec<serde_json::Value> =
            serde_json::from_slice(&preset.export_json()?).map_err(|e| e.to_string())?;
        rows.extend(row);
    }
    serde_json::to_vec_pretty(&rows).map_err(|e| e.to_string())
}

impl App {
    pub(super) fn maintain(&mut self, cmd: LocalAction) -> Result<String, String> {
        if self.screen != Screen::Select || self.launch.is_some() || self.transfer.is_some() {
            return Err("Finish the current operation before maintenance".into());
        }
        let dir = &self.lib.dir;
        match cmd {
            LocalAction::RestoreSkins => {
                let count = crate::workshop::restore_hidden(dir)?;
                self.skins_ready = false;
                Ok(format!("Restored {count} hidden skin entries"))
            }
            LocalAction::RebuildStatistics => {
                let dir = dir.clone();
                self.load_profile_book()?;
                self.statistics = Default::default();
                let sources = MODES.map(|mode| Sources::for_total(self, mode));
                self.transfer = Some(std::thread::spawn(move || rebuild(&dir, sources)));
                Ok("Rebuilding play statistics…".into())
            }
            LocalAction::ExportPresets(path) => {
                if self.presets.is_empty() || presets::read(dir)? != self.presets {
                    return Err("No presets to export or presets changed on disk".into());
                }
                presets::export_bytes(&transfer(&self.presets)?, &path)?;
                Ok(format!(
                    "Exported {} presets to {}",
                    self.presets.len(),
                    path.display()
                ))
            }
            LocalAction::ImportPresets(path) => {
                let (list, message) = presets::update(dir, &self.presets, Edit::Import(path))?;
                self.presets = list;
                self.ui.set_presets(self.presets.clone(), None);
                Ok(message)
            }
            LocalAction::RestorePresets => {
                let count = presets::restore(dir, &self.presets)?;
                self.init_presets();
                Ok(format!(
                    "Restored {count} presets. Existing names were kept."
                ))
            }
            _ => Err("Unsupported maintenance action".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritsu_contracts::profiles::PlayConfig;

    #[test]
    fn maintenance_round_trip_keeps_duplicates_and_original_archives() {
        let temp = tempfile::tempdir().unwrap();
        let mut a = App::new(temp.path().join(FIRST), None).unwrap();
        for (name, bits) in [("A", 0), ("B", 8)] {
            a.edit_preset(Edit::Save(name.into(), PlayConfig::standard(bits)));
        }
        let file = temp.path().join("batch.json");
        a.maintain(LocalAction::ExportPresets(file.clone()))
            .unwrap();
        assert!(a
            .maintain(LocalAction::ExportPresets(file.clone()))
            .is_err());
        let mut b = App::new(temp.path().join("other"), None).unwrap();
        b.maintain(LocalAction::ImportPresets(file.clone()))
            .unwrap();
        b.maintain(LocalAction::ImportPresets(file)).unwrap();
        assert_eq!(a.presets, b.presets);
        assert_eq!(b.presets.len(), 2);
        b.edit_preset(Edit::Delete(0));
        b.maintain(LocalAction::RestorePresets).unwrap();
        assert_eq!(b.presets.len(), 2);
    }
}
