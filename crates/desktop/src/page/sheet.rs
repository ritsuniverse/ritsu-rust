//! The file of a profile that says how it is played, next to its scores.
use super::atomic;
use ritsu_contracts::profiles::page::Sheet;
use std::path::Path;

const FILE: &str = "profile-sheet-v1.json";

/// A profile without one, or with one that cannot be read, has no rules.
pub(crate) fn read(dir: &Path) -> Sheet {
    let path = dir.join(FILE);
    let small = std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= 4096);
    let bytes = small.then(|| std::fs::read(path).ok()).flatten();
    let sheet = bytes.and_then(|bytes| serde_json::from_slice::<Sheet>(&bytes).ok());
    sheet.unwrap_or_default()
}
pub(crate) fn save(dir: &Path, sheet: &Sheet) -> Result<(), String> {
    let bytes = serde_json::to_vec(sheet).map_err(|e| e.to_string())?;
    atomic(&dir.join(FILE), &bytes)
}
