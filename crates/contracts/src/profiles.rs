//! Local standard scores, separate from replay transfers and linked installations.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Ruleset {
    #[default]
    Osu,
    Taiko,
    Catch,
    Mania,
}

/// Replay identity in addition to the hash of the unmodified map.
/// Parameters are grouped by mod acronym and setting name in canonical order.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlayConfig {
    pub version: u32,
    pub source_ruleset: Ruleset,
    pub played_ruleset: Ruleset,
    pub mods: u32,
    pub parameters: BTreeMap<String, BTreeMap<String, String>>,
    pub seed: Option<u64>,
    pub transformation_version: u32,
}

impl PlayConfig {
    pub const fn standard(mods: u32) -> Self {
        Self {
            version: 1,
            source_ruleset: Ruleset::Osu,
            played_ruleset: Ruleset::Osu,
            mods,
            parameters: BTreeMap::new(),
            seed: None,
            transformation_version: 2,
        }
    }

    /// Reject changes to map geometry, scoring or timing the engine cannot reproduce.
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 || !matches!(self.transformation_version, 1 | 2) {
            return Err("Unsupported play configuration or transformation version".into());
        }
        if self.source_ruleset != Ruleset::Osu || self.played_ruleset != Ruleset::Osu {
            return Err("Only native osu!standard plays are supported".into());
        }
        self.validate_settings()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SwitchRule {
    pub target: String,
    pub required: u32,
    pub exact: bool,
}

impl SwitchRule {
    pub fn matches(&self, config: &PlayConfig) -> bool {
        use crate::mods;
        if !mods::valid(self.required) || config.played_ruleset != Ruleset::Osu {
            return false;
        }
        if self.exact || self.required == 0 {
            config.mods == self.required
                && config.parameters.keys().all(|key| {
                    mods::ALL
                        .iter()
                        .any(|&(bit, code, _)| code == key && mods::selected(config.mods, bit))
                })
        } else {
            mods::ALL.iter().all(|&(bit, _, _)| {
                !mods::selected(self.required, bit) || mods::selected(config.mods, bit)
            })
        }
    }
}

#[derive(Debug)]
pub enum Edit {
    RankedOnly(bool),
    IgnoreUnrankedMods(bool),
    ExcludeModified(bool),
    Assist(bool),
    Score(usize, bool),
    Map(usize, bool),
    Set(usize, bool),
    Country(String),
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    pub country: String,
    pub assist: bool,
    /// Opt-in restrictions preserve totals for books saved before status tracking.
    pub ranked_only: bool,
    pub ignore_unranked_mods: bool,
    pub exclude_modified: bool,
    pub plays: Vec<Play>,
    pub excluded_sets: BTreeSet<String>,
    pub excluded_maps: BTreeSet<String>,
    pub included_maps: BTreeSet<String>,
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Play {
    pub map: String,
    pub set: Option<String>,
    pub title: String,
    pub score: u64,
    pub mods: u32,
    /// Custom speed on projected Taiko, Catch and Mania plays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_rate: Option<f64>,
    /// Absent on legacy standard plays. Keep the existing mods index for display.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<PlayConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub score_multiplier: Option<f64>,
    pub accuracy: f64,
    pub combo: u32,
    pub misses: u32,
    pub pp: Option<f64>,
    /// Missing for historical estimates from the pre-rework calculator.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pp_version: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map_status: Option<i32>,
    pub excluded: bool,
    pub unix_seconds: u64,
    #[serde(default)]
    pub stats: Option<crate::Stats>,
    #[serde(default)]
    pub timing: Option<Timing>,
    /// Universal offset in real milliseconds for new plays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub universal_offset_ms: Option<i32>,
    /// Legacy delay in beatmap milliseconds, kept for existing histories.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_ms: Option<i32>,
    /// Content hash of the recorded inputs in this profile.
    #[serde(default)]
    pub replay: Option<String>,
    /// Linked map file name, used until the local difficulty ID is indexed.
    #[serde(default)]
    pub source: String,
}

/// Same calculator identity as the bundled rosu-pp rework.
pub const PP_VERSION: u32 = 20261109;

impl Play {
    pub fn needs_pp_update(&self) -> bool {
        self.pp_version.unwrap_or_default() < PP_VERSION
            || (self.pp_version == Some(PP_VERSION) && self.pp.is_none())
    }
    pub fn mods_label(&self) -> String {
        self.config
            .as_ref()
            .map_or_else(|| crate::mods::label(self.mods), PlayConfig::label)
    }
    pub fn replay_config(&self) -> Result<PlayConfig, String> {
        let config = self
            .config
            .clone()
            .unwrap_or_else(|| PlayConfig::standard(self.mods));
        config.validate()?;
        if self.mods != config.mods {
            return Err("Score and play configuration disagree".into());
        }
        Ok(config)
    }
}

#[derive(Default)]
pub struct Summary {
    pub pp: f64,
    pub accuracy: f64,
    pub best: Vec<usize>,
    pub history: Vec<f64>,
}
impl Summary {
    pub fn estimated_rank(&self) -> Option<u32> {
        ranks::estimate("osu", self.pp)
    }
}
pub mod achievements;
pub mod advice;
pub mod calendar;
pub mod mastery;
pub mod page;
pub mod ranks;
pub mod report;
pub mod skills;
impl Book {
    pub fn edit(&mut self, edit: Edit) -> Result<(), String> {
        match edit {
            Edit::RankedOnly(value) => self.ranked_only = value,
            Edit::IgnoreUnrankedMods(value) => self.ignore_unranked_mods = value,
            Edit::ExcludeModified(value) => self.exclude_modified = value,
            Edit::Assist(value) => self.assist = value,
            Edit::Country(code) => {
                let code = code.trim().to_ascii_uppercase();
                if !code.is_empty()
                    && (code.len() != 2 || !code.bytes().all(|b| b.is_ascii_uppercase()))
                {
                    return Err("Use two letters or leave the country blank".into());
                }
                self.country = code;
            }
            Edit::Score(i, include) => {
                self.plays.get_mut(i).ok_or("Unknown play")?.excluded = !include
            }
            Edit::Map(i, include) => {
                let id = self.plays.get(i).ok_or("Unknown play")?.map.clone();
                if include {
                    self.excluded_maps.remove(&id);
                    self.included_maps.insert(id);
                } else {
                    self.included_maps.remove(&id);
                    self.excluded_maps.insert(id);
                }
            }
            Edit::Set(i, include) => {
                let set = self
                    .plays
                    .get(i)
                    .and_then(|p| p.set.as_ref())
                    .ok_or("Unknown set")?;
                if include {
                    self.excluded_sets.remove(set);
                } else {
                    self.excluded_sets.insert(set.clone());
                }
                for p in &self.plays {
                    if p.set.as_ref() == Some(set) {
                        self.included_maps.remove(&p.map);
                        self.excluded_maps.remove(&p.map);
                    }
                }
            }
        }
        Ok(())
    }

    pub fn includes_map(&self, p: &Play) -> bool {
        self.included_maps.contains(&p.map)
            || (!self.excluded_maps.contains(&p.map)
                && !p
                    .set
                    .as_ref()
                    .is_some_and(|s| self.excluded_sets.contains(s)))
    }
    /// The chosen mods that keep a play out of the local pp.
    pub fn mods_without_pp(&self, config: &PlayConfig) -> Vec<&'static str> {
        let strict = self.ranked_only && !self.ignore_unranked_mods;
        let usual = if config.active("DC") {
            0.75
        } else {
            crate::mods::rate(config.mods)
        };
        let unknown: Vec<_> = config.without_pp().collect();
        let mut codes = config.codes();
        codes.retain(|code| {
            let speed = ["DT", "NC", "HT", "DC"].contains(code);
            unknown.contains(code)
                || ["AT", "CN"].contains(code)
                || strict && (["DA", "MR"].contains(code) || speed && config.rate() != usual)
        });
        codes
    }
    /// Reasons are shared by statistics and the management panel. Explicit
    /// exclusions always win, even with permissive local ranking settings.
    pub fn pp_reason(&self, p: &Play) -> Option<&'static str> {
        if p.excluded {
            return Some("Play excluded");
        }
        if !self.includes_map(p) {
            return Some(if self.excluded_maps.contains(&p.map) {
                "Difficulty excluded"
            } else {
                "Set excluded"
            });
        }
        let cfg = p.config.as_ref();
        if p.score == 0
            || p.mods & 2048 != 0
            || cfg.is_some_and(|c| c.active("AT") || c.active("CN"))
        {
            return Some("Practice play");
        }
        if cfg.is_some_and(|c| c.mods != p.mods || c.validate().is_err()) {
            return Some("Invalid play settings");
        }
        if !self.assist
            && (p.mods & (128 | 8192) != 0 || cfg.is_some_and(|c| c.active("RX") || c.active("AP")))
        {
            return Some("Relax / Autopilot disabled");
        }
        if self.exclude_modified && p.map_status == Some(-4) {
            return Some("Locally modified map");
        }
        if self.ranked_only {
            match p.map_status {
                Some(1 | 2) => (),
                None => return Some("Unknown map status"),
                _ => return Some("Unranked map"),
            }
            if !self.ignore_unranked_mods
                && cfg.is_some_and(|c| {
                    c.active("DA")
                        || c.active("MR")
                        || c.rate()
                            != if c.active("DC") {
                                0.75
                            } else {
                                crate::mods::rate(c.mods)
                            }
                })
            {
                return Some("Unranked mods");
            }
        }
        if !p.pp.is_some_and(|v| v.is_finite() && v >= 0.) {
            return Some("No PP estimate");
        }
        None
    }

    pub fn eligible(&self, p: &Play) -> bool {
        self.pp_reason(p).is_none()
    }
    // RitsuProfileManager.GetStatistics and CalculateWeightedPP.
    pub fn summary(&self) -> Summary {
        let mut best: Vec<_> = (0..self.plays.len())
            .filter(|&i| self.eligible(&self.plays[i]))
            .collect();
        best.sort_by(|&a, &b| self.plays[b].pp.partial_cmp(&self.plays[a].pp).unwrap());
        let mut seen = HashSet::new();
        best.retain(|&i| seen.insert(&self.plays[i].map));
        let (mut pp, mut accuracy, mut weight, mut sum) = (0., 0., 1., 0.);
        for &i in &best {
            let play = &self.plays[i];
            pp += play.pp.unwrap() * weight;
            accuracy += play.accuracy * weight;
            sum += weight;
            weight *= 0.95;
        }
        if sum > 0. {
            accuracy /= sum;
        }
        pp += (417. - 1. / 3.) * (1. - 0.995_f64.powf(best.len() as f64));
        // Maintain a sorted set of personal bests as the history advances.
        // Entries below the first 1024 weigh less than 2e-23, but still count for the bonus.
        let mut order: Vec<_> = self.plays.iter().filter(|p| self.eligible(p)).collect();
        order.sort_by_key(|p| p.unix_seconds);
        let mut history = Vec::with_capacity(order.len());
        let mut personal = std::collections::HashMap::<&str, f64>::new();
        let mut top = Vec::<f64>::new();
        let mut total = 0.;
        for play in order {
            let value = play.pp.unwrap();
            let previous = personal.get(play.map.as_str()).copied();
            if previous.is_none_or(|old| value > old) {
                personal.insert(&play.map, value);
                if let Some(index) = previous.and_then(|old| top.iter().position(|v| *v == old)) {
                    top.remove(index);
                }
                top.insert(top.partition_point(|v| *v > value), value);
                top.truncate(1024);
                total = top.iter().rev().fold(0., |sum, v| sum * 0.95 + v)
                    + (417. - 1. / 3.) * (1. - 0.995_f64.powf(personal.len() as f64));
            }
            history.push(total);
        }
        Summary {
            pp,
            accuracy,
            best,
            history,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mods_that_give_no_pp_are_named() {
        let mut book = Book {
            ranked_only: true,
            ..Default::default()
        };
        let mut config = PlayConfig::standard(crate::mods::HD | crate::mods::DT);
        assert!(book.mods_without_pp(&config).is_empty());
        config.toggle("MR");
        config.set_value("DT", "speed_change", 1.3);
        assert_eq!(book.mods_without_pp(&config), ["DT", "MR"]);
        book.ranked_only = false;
        assert!(book.mods_without_pp(&config).is_empty());
        // A setting that the calculation does not know.
        config.set_value("HD", "only_fade_approach_circles", 1.);
        config.toggle("BL");
        assert_eq!(book.mods_without_pp(&config), ["HD", "BL"]);
        assert!(!config.supports_pp());
        // Relax has no calculation, even when stored estimates count.
        let with = |code| {
            let mut config = PlayConfig::standard(0);
            config.toggle(code);
            config
        };
        assert_eq!(book.mods_without_pp(&with("AT")), ["AT"]);
        let relax = with("RX");
        assert_eq!(book.mods_without_pp(&relax), ["RX"]);
        book.assist = true;
        assert_eq!(book.mods_without_pp(&relax), ["RX"]);
    }

    #[test]
    fn a_finished_play_has_ten_grades() {
        let badge = |accuracy, misses, mods: &[&str]| {
            let mods: Vec<_> = mods.iter().map(|m| m.to_string()).collect();
            badge(accuracy, misses, false, &mods)
        };
        assert_eq!(badge(49.9, 9, &[]), "F");
        assert_eq!(badge(55., 9, &[]), "E");
        assert_eq!(badge(60., 9, &[]), "D");
        assert_eq!(badge(96., 0, &[]), "S");
        assert_eq!(badge(100., 0, &["HD", "HR"]), "SS");
        assert_eq!(badge(100., 0, &["HD", "HR", "NC"]), "SSS");
        assert_eq!(badge(100., 0, &["HD", "HR", "DT", "FL"]), "X");
    }
    #[test]
    fn grades_follow_each_played_mode() {
        assert_eq!(mode_grade(Ruleset::Catch, 97.99, 0, false), "A");
        assert_eq!(mode_grade(Ruleset::Catch, 98., 1, false), "S");
        assert_eq!(mode_grade(Ruleset::Mania, 95., 1, false), "S");
        assert_eq!(mode_grade(Ruleset::Taiko, 95., 1, false), "A");
        assert_eq!(mode_grade(Ruleset::Catch, 100., 0, true), "F");
    }
    #[test]
    fn profile_rank_and_progression_use_local_personal_bests() {
        let mut b = Book::default();
        for (unix_seconds, pp) in [(3, 120.), (2, 80.), (1, 100.)] {
            b.plays.push(Play {
                unix_seconds,
                pp: Some(pp),
                score: 1,
                ..Default::default()
            });
        }
        let s = b.summary();
        assert_eq!(s.history[0], s.history[1]);
        assert!(s.history[2] > s.history[1]);
        assert!((s.history[2] - s.pp).abs() < 0.001);
        assert_eq!(Summary::default().estimated_rank(), None);
        assert_eq!(
            Summary {
                pp: 9604.45,
                ..Default::default()
            }
            .estimated_rank(),
            Some(10000)
        );
    }
    #[test]
    fn best_per_map_and_exclusions_recalculate_weighted_accuracy() {
        let mut b = Book::default();
        for (map, pp, accuracy, mods) in [
            ("a", 90., 70., 0),
            ("a", 100., 100., 0),
            ("b", 60., 80., 0),
            ("c", 120., 95., 128),
            ("d", 300., 99., 2048),
        ] {
            b.plays.push(Play {
                map: map.into(),
                score: 1,
                pp: Some(pp),
                accuracy,
                mods,
                set: Some("set".into()),
                ..Default::default()
            });
        }
        let s = b.summary();
        assert_eq!(s.best, [1, 2]);
        assert!((s.accuracy - 176. / 1.95).abs() < 1e-8);
        assert!((s.pp - (157. + (417. - 1. / 3.) * (1. - 0.995 * 0.995))).abs() < 1e-8);
        b.edit(Edit::Score(1, false)).unwrap();
        assert_eq!(b.summary().best, [0, 2]);
        b.edit(Edit::Set(2, false)).unwrap();
        assert_eq!(b.summary().pp, 0.);
        b.edit(Edit::Map(0, true)).unwrap();
        assert_eq!(b.summary().best, [0]);
        b.edit(Edit::Set(0, true)).unwrap();
        b.edit(Edit::Assist(true)).unwrap();
        assert_eq!(b.summary().best, [3, 0, 2]);
    }
}

pub fn mode_grade(mode: Ruleset, accuracy: f64, misses: u32, failed: bool) -> &'static str {
    match mode {
        Ruleset::Osu | Ruleset::Taiko => grade(accuracy, misses, failed),
        Ruleset::Mania => grade(accuracy, 0, failed),
        Ruleset::Catch if failed => "F",
        Ruleset::Catch if accuracy == 100. => "SS",
        Ruleset::Catch if accuracy >= 98. => "S",
        Ruleset::Catch if accuracy >= 94. => "A",
        Ruleset::Catch if accuracy >= 90. => "B",
        Ruleset::Catch if accuracy >= 85. => "C",
        Ruleset::Catch => "D",
    }
}

pub fn grade(accuracy: f64, misses: u32, failed: bool) -> &'static str {
    if failed {
        "F"
    } else if accuracy == 100. && misses == 0 {
        "SS"
    } else if accuracy >= 95. && misses == 0 {
        "S"
    } else if accuracy >= 90. {
        "A"
    } else if accuracy >= 80. {
        "B"
    } else if accuracy >= 70. {
        "C"
    } else {
        "D"
    }
}

/// The ten grades shown on a finished play, as in RitsuGrade.cs: the stored one
/// stays the usual one. SSS and X are perfect plays with every hard mod.
pub fn badge(accuracy: f64, misses: u32, failed: bool, mods: &[String]) -> &'static str {
    let has = |code: &str| mods.iter().any(|m| m == code);
    match grade(accuracy, misses, failed) {
        _ if accuracy < 50. => "F",
        "SS" if (has("DT") || has("NC")) && has("HD") && has("HR") => {
            if has("FL") {
                "X"
            } else {
                "SSS"
            }
        }
        "D" if accuracy < 60. => "E",
        usual => usual,
    }
}

/// Mean signed hit offset and ten standard deviations in real milliseconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Timing {
    pub mean_ms: f64,
    pub ur: f64,
}
impl Timing {
    pub fn from_hits(events: &[(f64, f64)], rate: f64) -> Option<Self> {
        if events.is_empty() || rate <= 0. {
            return None;
        }
        let n = events.len() as f64;
        let mean = events.iter().map(|e| e.1).sum::<f64>() / n;
        let variance = events.iter().map(|e| (e.1 - mean).powi(2)).sum::<f64>() / n;
        Some(Self {
            mean_ms: mean / rate,
            ur: 10. * variance.sqrt() / rate,
        })
    }
}
