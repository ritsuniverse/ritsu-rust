//! What the numbers of a beatmap say, before anything is drawn.
use ritsu_contracts::{
    Difficulty,
    profiles::Ruleset,
    song_select::{Best, Changes, Score, ScoreSort},
};
use ritsu_framework::ui::colors::{BLUE, GOLD, SECONDARY, TEXT};
use ritsu_lang::{count, fill, tr};
use std::cmp::Ordering;

use egui::Color32;

pub(crate) const UP: Color32 = Color32::from_rgb(255, 138, 138);
pub(crate) const DOWN: Color32 = Color32::from_rgb(178, 255, 102);

/// A value of the beatmap, without mods and with them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Stat {
    pub kind: Kind,
    pub plain: f64,
    pub now: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Size,
    Approach,
    Accuracy,
    Drain,
    Keys,
}

impl Kind {
    pub fn short(self) -> &'static str {
        match self {
            Self::Size => "CS",
            Self::Approach => "AR",
            Self::Accuracy => "ACC",
            Self::Drain => "HP",
            Self::Keys => tr("select.keys"),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Size => tr("select.circle_size"),
            Self::Approach => tr("select.approach_rate"),
            Self::Accuracy => tr("select.accuracy"),
            Self::Drain => tr("select.drain"),
            Self::Keys => tr("select.keys"),
        }
    }
    pub fn most(self) -> f64 {
        match self {
            Self::Size | Self::Drain | Self::Keys => 10.,
            Self::Approach | Self::Accuracy => 11.,
        }
    }
}

/// Only what each mode uses.
pub(crate) fn stats(mode: Ruleset, plain: &Difficulty, now: &Difficulty) -> Vec<Stat> {
    let kinds: &[Kind] = match mode {
        Ruleset::Osu => &[Kind::Size, Kind::Approach, Kind::Accuracy, Kind::Drain],
        Ruleset::Taiko => &[Kind::Accuracy, Kind::Drain],
        Ruleset::Catch => &[Kind::Size, Kind::Approach, Kind::Drain],
        Ruleset::Mania => &[Kind::Keys, Kind::Accuracy, Kind::Drain],
    };
    let value = |d: &Difficulty, kind| match kind {
        Kind::Size | Kind::Keys => d.cs,
        Kind::Approach => d.ar,
        Kind::Accuracy => d.od,
        Kind::Drain => d.hp,
    };
    kinds
        .iter()
        .map(|&kind| Stat {
            kind,
            plain: value(plain, kind),
            now: value(now, kind),
        })
        .collect()
}

impl Stat {
    pub(super) fn tooltip(self, mode: Ruleset, rate: f64) -> String {
        let kind = self.kind;
        let short = if kind == Kind::Accuracy {
            "OD"
        } else {
            kind.short()
        };
        let mut text = format!("{} · {}", kind.name(), number(kind, self.now));
        if kind != Kind::Keys {
            text.push_str(&format!(" ({short})"));
        }
        let description = match kind {
            Kind::Size if mode == Ruleset::Catch => tr("select.catch_tip"),
            Kind::Size => tr("select.size_tip"),
            Kind::Approach => tr("select.approach_tip"),
            Kind::Accuracy => tr("select.od_tip"),
            Kind::Drain => tr("select.drain_tip"),
            Kind::Keys => tr("select.keys_tip"),
        };
        text.push_str(&format!("\n{description}"));
        match kind {
            Kind::Size if mode == Ruleset::Osu => {
                let radius = (54.4 - 4.48 * self.now.clamp(0., 10.)) * 1.00041;
                text.push_str(&format!(
                    "\n{} · {radius:.2} osu!px",
                    tr("select.radius_tip")
                ));
            }
            Kind::Approach => {
                // The displayed AR already incorporates the playback rate.
                let ms = 1200. - (self.now - 5.) * if self.now > 5. { 150. } else { 120. };
                text.push_str(&format!("\n{} · {ms:.0} ms", tr("select.preempt_tip")));
            }
            Kind::Accuracy if mode == Ruleset::Osu => {
                // Undo the rate on effective OD before applying Chart::windows rounding.
                let od = (80. - (80. - 6. * self.now) * rate) / 6.;
                for (score, base, slope) in [(300, 80., 6.), (100, 140., 8.), (50, 200., 10.)] {
                    let ms = ((base - slope * od + 1e-8).floor() - 0.5) / rate;
                    text.push_str(&format!("\n{score} · ±{ms:.2} ms"));
                }
            }
            _ => {}
        }
        if self.change() != Ordering::Equal {
            text.push_str(&format!(
                "\n{} · {} → {}",
                tr("select.adjusted_tip"),
                number(kind, self.plain),
                number(kind, self.now)
            ));
        }
        text
    }

    /// Only what can be read on one decimal counts as a change.
    pub fn change(&self) -> Ordering {
        let gap = self.now - self.plain;
        if gap.abs() < 0.05 {
            Ordering::Equal
        } else {
            gap.total_cmp(&0.)
        }
    }
    pub fn pieces(&self, changes: Changes) -> Vec<(String, Color32)> {
        let kind = self.kind;
        let write = |value| number(kind, value);
        pieces(self.plain, self.now, self.change(), changes, write)
    }
}

fn number(kind: Kind, value: f64) -> String {
    if kind == Kind::Keys {
        format!("{value:.0}K")
    } else {
        format!("{value:.1}")
    }
}

pub(crate) fn hue(change: Ordering) -> Color32 {
    match change {
        Ordering::Greater => UP,
        Ordering::Less => DOWN,
        Ordering::Equal => TEXT,
    }
}

/// Text and colour of a value the mods may have changed.
pub(crate) fn pieces(
    plain: f64,
    now: f64,
    change: Ordering,
    changes: Changes,
    write: impl Fn(f64) -> String,
) -> Vec<(String, Color32)> {
    let ink = hue(change);
    if change == Ordering::Equal || changes == Changes::Colour {
        return vec![(write(now), ink)];
    }
    if changes == Changes::Both {
        return vec![
            (write(plain), SECONDARY),
            ("→".into(), SECONDARY),
            (write(now), ink),
        ];
    }
    let arrow = if change == Ordering::Greater {
        "▲"
    } else {
        "▼"
    };
    let gap = (now - plain).abs();
    vec![(write(now), ink), (format!("{arrow} {}", write(gap)), ink)]
}

pub(crate) fn time(ms: f64) -> String {
    let seconds = (ms.max(0.) / 1000.).round() as u64;
    if seconds >= 3600 {
        let (hours, rest) = (seconds / 3600, seconds % 3600);
        return format!("{hours}:{:02}:{:02}", rest / 60, rest % 60);
    }
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// Seconds between the marks of a graph, never more than seven of them.
pub(crate) fn step(seconds: f64) -> f64 {
    let steps = [15., 30., 60., 120., 300.];
    let fits = |step: &f64| seconds / step <= 7.;
    steps.into_iter().find(fits).unwrap_or(600.)
}

/// 1234567 becomes 1,234,567.
pub(crate) fn thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut text = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

pub(crate) fn percent(value: f64) -> String {
    format!("{value:.2}%")
}

pub(crate) fn misses(score: &Score) -> String {
    if score.misses == 0 {
        "FC".into()
    } else {
        count("select.misses", score.misses as usize)
    }
}

/// The first is the one the player looks for.
pub(crate) fn order(sort: ScoreSort, reversed: bool, a: &Score, b: &Score) -> Ordering {
    let best = match sort {
        ScoreSort::Score => b.points.cmp(&a.points),
        ScoreSort::Accuracy => b.accuracy.total_cmp(&a.accuracy),
        ScoreSort::Combo => b.combo.cmp(&a.combo),
        ScoreSort::Misses => a.misses.cmp(&b.misses),
        ScoreSort::Date => b.unix_seconds.cmp(&a.unix_seconds),
        ScoreSort::Pp => {
            let pp = |s: &Score| s.pp.unwrap_or(-1.);
            pp(b).total_cmp(&pp(a))
        }
    };
    let best = if reversed { best.reverse() } else { best };
    best.then(b.points.cmp(&a.points))
        .then(b.unix_seconds.cmp(&a.unix_seconds))
}

/// Mods in any order, at the same speed.
pub(crate) fn same_mods(score: &Score, mods: &[String], rate: f64) -> bool {
    let usual = |codes: &[String]| {
        let has = |code: &str| codes.iter().any(|c| c == code);
        if has("DT") || has("NC") {
            1.5
        } else if has("HT") || has("DC") {
            0.75
        } else {
            1.
        }
    };
    score.mods.len() == mods.len()
        && mods.iter().all(|m| score.mods.contains(m))
        && (score.rate.unwrap_or(usual(&score.mods)) - rate).abs() < 0.005
}

/// Name and value of the best score of the player.
pub(crate) fn best(
    scores: &[&Score],
    best: Best,
    sort: ScoreSort,
) -> Option<(usize, &'static str, String)> {
    let by = match best {
        Best::Follow => sort,
        Best::Accuracy => ScoreSort::Accuracy,
        Best::Pp => ScoreSort::Pp,
        Best::Score => ScoreSort::Score,
    };
    let first = (0..scores.len()).min_by(|&a, &b| order(by, false, scores[a], scores[b]))?;
    let score = scores[first];
    let (name, value) = match by {
        ScoreSort::Score => (tr("select.best_score"), thousands(score.points)),
        ScoreSort::Accuracy => (tr("select.best_accuracy"), percent(score.accuracy)),
        ScoreSort::Combo => (tr("select.best_combo"), format!("{}x", score.combo)),
        ScoreSort::Misses if score.misses == 0 => {
            (tr("select.fewest_misses"), tr("select.full_combo").into())
        }
        ScoreSort::Misses => (tr("select.fewest_misses"), misses(score)),
        ScoreSort::Date => (tr("select.last_score"), percent(score.accuracy)),
        ScoreSort::Pp => (
            tr("select.best_pp"),
            score.pp.map_or("—".into(), |pp| format!("{pp:.0}pp")),
        ),
    };
    Some((first, name, value))
}

pub(crate) fn sum_up(score: &Score, now: u64) -> String {
    let mut parts = vec![
        thousands(score.points),
        percent(score.accuracy),
        format!("{}x", score.combo),
    ];
    if let Some(pp) = score.pp {
        parts.push(format!("{pp:.0}pp"));
    }
    if !score.mods.is_empty() {
        parts.push(score.mods.join(" "));
    }
    parts.push(ago(score, now));
    parts.join(" · ")
}

pub(crate) fn ago(score: &Score, now: u64) -> String {
    crate::menu::ago(now.saturating_sub(score.unix_seconds))
}

pub(crate) fn sort_name(sort: ScoreSort) -> &'static str {
    match sort {
        ScoreSort::Score => tr("select.score"),
        ScoreSort::Accuracy => tr("select.accuracy"),
        ScoreSort::Combo => tr("select.max_combo"),
        ScoreSort::Misses => tr("select.sort_misses"),
        ScoreSort::Date => tr("select.date"),
        ScoreSort::Pp => "PP",
    }
}

/// "366 circles, 219 sliders, 0 spinners", in the words of the mode.
pub(crate) fn counts(mode: Ruleset, d: &Difficulty) -> Vec<String> {
    match mode {
        Ruleset::Osu => vec![
            count("select.circles", d.circles),
            count("select.sliders", d.sliders),
            count("select.spinners", d.spinners),
        ],
        Ruleset::Taiko => vec![
            count("select.hits", d.circles),
            count("select.rolls", d.sliders),
            count("select.swells", d.spinners),
        ],
        Ruleset::Catch => vec![
            count("select.fruits", d.circles),
            count("select.streams", d.sliders),
            count("select.bananas", d.spinners),
        ],
        Ruleset::Mania => vec![
            count("select.notes", d.circles),
            count("select.holds", d.sliders),
        ],
    }
}

/// Date of a file, without a clock library: days since 1970 to year, month, day.
pub(crate) fn date(time: std::time::SystemTime) -> Option<String> {
    let seconds = time.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    let days = (seconds / 86_400) as i64 + 719_468;
    let era = days / 146_097;
    let of_era = days % 146_097;
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let shifted = (5 * of_year + 2) / 153;
    let day = of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    };
    let year = year + era * 400 + i64::from(month <= 2);
    let (day, month) = (format!("{day:02}"), format!("{month:02}"));
    Some(fill(
        "select.day",
        &[("day", &day), ("month", &month), ("year", &year)],
    ))
}

/// The length says nothing about how hard it is: gold when longer, blue when
/// shorter.
pub(crate) fn length_hue(rate: f64) -> Color32 {
    if rate > 1.005 {
        BLUE
    } else if rate < 0.995 {
        GOLD
    } else {
        TEXT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(points: u64, accuracy: f64, misses: u32, mods: &[&str]) -> Score {
        Score {
            points,
            accuracy,
            misses,
            combo: 100,
            unix_seconds: points,
            mods: mods.iter().map(|m| (*m).into()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn a_change_too_small_to_read_is_not_one() {
        let stat = |now| Stat {
            kind: Kind::Approach,
            plain: 8.2,
            now,
        };
        let text = |now, changes| {
            let list = stat(now).pieces(changes);
            list.into_iter().map(|p| p.0).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(text(8.24, Changes::Both), "8.2");
        assert_eq!(text(9.33, Changes::Both), "8.2 → 9.3");
        assert_eq!(text(9.3, Changes::Difference), "9.3 ▲ 1.1");
        assert_eq!(text(7.2, Changes::Difference), "7.2 ▼ 1.0");
        assert_eq!(text(9.3, Changes::Colour), "9.3");
        assert_eq!(stat(9.3).pieces(Changes::Colour)[0].1, UP);
    }

    #[test]
    fn each_mode_shows_its_own_values() {
        let d = Difficulty::default();
        let count = |mode| stats(mode, &d, &d).len();
        assert_eq!(
            [Ruleset::Osu, Ruleset::Taiko, Ruleset::Catch, Ruleset::Mania].map(count),
            [4, 2, 3, 3]
        );
    }

    #[test]
    fn my_best_follows_the_sort_unless_i_chose_otherwise() {
        let a = score(900, 91., 3, &[]);
        let b = score(500, 99.5, 0, &[]);
        let list = [&a, &b];
        let get = |how, sort| best(&list, how, sort).map(|b| (b.0, b.2)).unwrap();
        assert_eq!(get(Best::Follow, ScoreSort::Score), (0, "900".into()));
        assert_eq!(get(Best::Follow, ScoreSort::Accuracy), (1, "99.50%".into()));
        assert_eq!(get(Best::Follow, ScoreSort::Misses).0, 1);
        assert_eq!(get(Best::Score, ScoreSort::Misses).0, 0);
        assert!(best(&[], Best::Follow, ScoreSort::Score).is_none());
    }

    #[test]
    fn scores_are_compared_with_their_mods_and_speed() {
        let mods = |list: &[&str]| -> Vec<String> { list.iter().map(|m| (*m).into()).collect() };
        let mut played = score(1, 90., 0, &["HD", "DT"]);
        assert!(same_mods(&played, &mods(&["DT", "HD"]), 1.5));
        assert!(!same_mods(&played, &mods(&["DT", "HD"]), 1.3));
        assert!(!same_mods(&played, &mods(&["DT"]), 1.5));
        played.rate = Some(1.3);
        assert!(same_mods(&played, &mods(&["DT", "HD"]), 1.3));
        assert!(same_mods(&score(1, 90., 0, &[]), &[], 1.));
    }

    #[test]
    fn numbers_and_dates_read_well() {
        assert_eq!(thousands(1_234_567), "1,234,567");
        assert_eq!(thousands(12), "12");
        assert_eq!(time(134_400.), "2:14");
        assert_eq!(time(3_700_000.), "1:01:40");
        assert_eq!((step(89.), step(134.), step(1500.)), (15., 30., 300.));
        let day = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_798_156_800);
        assert_eq!(date(day).unwrap(), "2026-12-25");
    }
}
