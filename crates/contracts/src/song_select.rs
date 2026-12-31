//! What Song Select shows about a beatmap, and how the player set it up.
use crate::Difficulty;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

/// What the Stats button does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum StatsView {
    /// The bars give way to the graph.
    #[default]
    Swap,
    /// The bars stay, the graph comes under them.
    Keep,
    /// No button.
    Open,
}
/// How a value raised or lowered by the mods is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Changes {
    #[default]
    Both,
    Difference,
    Colour,
}
/// Which score of the profile counts as its best.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Best {
    #[default]
    Follow,
    Accuracy,
    Pp,
    Score,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Panels {
    #[default]
    Slanted,
    Classic,
}
/// How the titles of the sorts stand out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Titles {
    #[default]
    Colour,
    Panel,
    Border,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScoreSort {
    #[default]
    Score,
    Accuracy,
    Combo,
    Misses,
    Date,
    Pp,
}
impl ScoreSort {
    pub const ALL: [Self; 6] = [
        Self::Score,
        Self::Accuracy,
        Self::Combo,
        Self::Misses,
        Self::Date,
        Self::Pp,
    ];
}

/// How much each mod shows in the mod screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModList {
    #[default]
    Detailed,
    Compact,
    Tiles,
}
/// What the label of a mod shows, wherever there is one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModBadges {
    #[default]
    Both,
    Icon,
    Text,
}
/// Which letters choose the mods.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ModKeys {
    /// Those of osu!stable.
    #[default]
    Classic,
    /// One row of the keyboard for each of three columns.
    Sequential,
}

/// Remembered per profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub stats: StatsView,
    /// Whether the graph is out.
    pub open: bool,
    pub changes: Changes,
    pub best: Best,
    pub panels: Panels,
    pub titles: Titles,
    pub sort: ScoreSort,
    pub reversed: bool,
    pub all_profiles: bool,
    /// Only the scores with the mods chosen now.
    pub same_mods: bool,
    /// Whether the advanced filters are out.
    pub advanced: bool,
    /// Size of a group when the beatmaps are grouped by pp.
    pub pp_step: u16,
    /// Work out what is missing for the chosen mods.
    pub pp_calc: bool,
    pub mod_list: ModList,
    pub mod_badges: ModBadges,
    pub mod_keys: ModKeys,
    /// The mod screen opens with its search ready to be typed in.
    pub mod_search: bool,
    /// The mod screen shows what the mods change.
    pub mod_effects: bool,
}
/// The sizes offered for these groups.
pub const PP_STEPS: [u16; 7] = [10, 20, 50, 100, 200, 500, 1000];
impl Default for Look {
    fn default() -> Self {
        Self {
            stats: StatsView::Swap,
            open: true,
            changes: Changes::Both,
            best: Best::Follow,
            panels: Panels::Slanted,
            titles: Titles::Colour,
            sort: ScoreSort::Score,
            reversed: false,
            all_profiles: true,
            same_mods: false,
            advanced: false,
            pp_step: 100,
            pp_calc: true,
            mod_list: ModList::Detailed,
            mod_badges: ModBadges::Both,
            mod_keys: ModKeys::Classic,
            mod_search: false,
            mod_effects: true,
        }
    }
}

/// Where the pp of a play come from. Each mode has its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skill {
    Aim,
    Speed,
    Reading,
    Flashlight,
    Difficulty,
    Accuracy,
}

pub const ACCURACIES: [f64; 4] = [95., 98., 99., 100.];
/// Points of a difficulty curve, spread over the whole beatmap.
pub const CURVE: usize = 160;
/// Slices of a beatmap in which its stopped plays are counted.
pub const SLICES: usize = 40;

/// One difficulty worked out with the chosen mods.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Insight {
    /// Without mods.
    pub plain: Difficulty,
    pub now: Difficulty,
    /// What the mods make of a score: 1 changes nothing.
    pub multiplier: f64,
    /// For each of `ACCURACIES`, without a miss. Absent when the mods give no pp.
    pub pp: Option<[f64; 4]>,
    /// The same without mods.
    pub plain_pp: Option<[f64; 4]>,
    pub skills: Vec<(Skill, f64)>,
    /// One is the hardest moment without mods.
    pub curve: Vec<f32>,
    pub plain_curve: Vec<f32>,
    pub source: String,
    pub tags: Vec<String>,
}

/// A play listed in the ranking.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Score {
    pub player: Arc<str>,
    /// Its identifier, that keeps its picture.
    pub profile: Arc<str>,
    /// From the profile in use.
    pub own: bool,
    pub points: u64,
    pub accuracy: f64,
    pub combo: u32,
    pub misses: u32,
    pub pp: Option<f64>,
    pub grade: &'static str,
    pub unix_seconds: u64,
    pub mods: Vec<String>,
    /// Only when it is not the usual one of the mods.
    pub rate: Option<f64>,
    /// Place in the score book of the profile in use.
    pub index: Option<usize>,
    /// Replay of the profile in use, outside osu!standard.
    pub replay: Option<String>,
}

/// Plays of every local profile in one mode, by difficulty.
#[derive(Debug, Default)]
pub struct Scores {
    pub maps: HashMap<String, Vec<Score>>,
    /// Plays by file name, for a difficulty whose content was not read yet.
    pub files: HashMap<String, String>,
}
impl Scores {
    pub fn of(&self, id: &str, file: &str) -> &[Score] {
        let id = if id.is_empty() {
            self.files.get(file).map_or("", String::as_str)
        } else {
            id
        };
        self.maps.get(id).map_or(&[], Vec::as_slice)
    }
}

/// What is known about the selected difficulty.
#[derive(Clone, Debug, Default)]
pub struct Song {
    pub insight: Option<Arc<Insight>>,
    pub scores: Arc<[Score]>,
    /// Plays left or failed in each slice. Absent where they are not recorded.
    pub ends: Option<[u32; SLICES]>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_profile_without_these_choices_gets_the_approved_ones() {
        let look: Look = serde_json::from_str("{}").unwrap();
        assert_eq!(look, Look::default());
        assert!(look.open && look.all_profiles && !look.same_mods);
        assert!(!look.advanced && look.pp_calc && look.pp_step == 100);
        assert_eq!(
            (look.mod_list, look.mod_badges, look.mod_keys),
            (ModList::Detailed, ModBadges::Both, ModKeys::Classic)
        );
        assert!(look.mod_effects && !look.mod_search);
        assert_eq!(
            (look.stats, look.changes, look.best),
            (StatsView::Swap, Changes::Both, Best::Follow)
        );
        assert_eq!(
            (look.panels, look.titles),
            (Panels::Slanted, Titles::Colour)
        );
        let old: crate::Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(old.song_select, Look::default());
    }

    #[test]
    fn a_difficulty_not_read_yet_finds_its_plays_by_file_name() {
        let mut all = Scores::default();
        all.maps.insert("id".into(), vec![Score::default()]);
        all.files.insert("name".into(), "id".into());
        assert_eq!(all.of("id", "").len(), 1);
        assert_eq!(all.of("", "name").len(), 1);
        assert!(all.of("other", "name").is_empty());
        assert!(all.of("", "").is_empty());
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MapSort {
    LastPlayed,
    #[default]
    Title,
    Artist,
    Mapper,
    Difficulty,
    Length,
    Bpm,
    MaxPp,
    Farmability,
    Score,
    Added,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MapGroup {
    #[default]
    None,
    Title,
    Artist,
    Mapper,
    Difficulty,
    Length,
    Played,
    Status,
    MaxPp,
}

/// Persistent order, independent of temporary searches and filter ranges.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MapOrder {
    pub sort: MapSort,
    pub reverse: bool,
    pub group: MapGroup,
    pub reverse_groups: bool,
    pub reverse_collection: bool,
}
