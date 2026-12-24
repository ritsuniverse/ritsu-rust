use crate::native_maps::{self, Mode};
use rosu_map::section::general::GameMode;
use std::path::Path;

pub use native_maps::Entry;

pub(super) const MODE: Mode = Mode {
    game: GameMode::Taiko,
    short_name: "taiko",
    flag: "--taiko",
};

pub(super) fn single(path: &Path) -> Option<Entry> {
    native_maps::single(path, MODE)
}

pub fn scan(
    profile: &Path,
    link: Option<&Path>,
    folder: Option<&Path>,
) -> Result<Vec<Entry>, String> {
    native_maps::scan(MODE, profile, link, folder)
}
