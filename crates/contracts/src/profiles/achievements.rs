//! What a profile reached, step by step, and the day of each step. Everything
//! comes from its own plays: nothing is kept apart.
use super::{
    mastery,
    report::{Input, Report},
};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Plays,
    Hours,
    /// Beatmaps passed at least once.
    Beatmaps,
    Pp,
    BestPp,
    /// Whole stars of a beatmap that was passed.
    Passed,
    /// The same, without a miss.
    Clean,
    /// Beatmaps without a miss.
    FullCombos,
    /// Beatmaps with an S or better.
    Great,
    Perfect,
    Combo,
    /// Days in a row.
    Streak,
    /// Mod mastery badges with a tier.
    Badges,
}
impl Kind {
    pub const ALL: [Self; 13] = [
        Self::Plays,
        Self::Hours,
        Self::Streak,
        Self::Beatmaps,
        Self::Pp,
        Self::BestPp,
        Self::Passed,
        Self::Clean,
        Self::FullCombos,
        Self::Great,
        Self::Perfect,
        Self::Combo,
        Self::Badges,
    ];
    pub const fn steps(self) -> &'static [u32] {
        match self {
            Self::Plays => &[1, 50, 100, 500, 1000, 2500, 5000, 10000, 25000, 50000],
            Self::Hours => &[1, 5, 10, 25, 50, 100, 250, 500, 1000, 2000],
            Self::Streak => &[3, 7, 14, 30, 60, 100, 200, 365],
            Self::Beatmaps => &[10, 50, 100, 250, 500, 1000, 2500, 5000, 10000],
            Self::Pp => &[
                100, 500, 1000, 2000, 3000, 4000, 5000, 6000, 8000, 10000, 12500, 15000,
            ],
            Self::BestPp => &[25, 50, 100, 200, 300, 400, 500, 600, 800, 1000],
            Self::Passed | Self::Clean => &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
            Self::FullCombos => &[1, 10, 50, 100, 250, 500, 1000, 2500],
            Self::Great => &[1, 10, 50, 100, 250, 500, 1000, 2500],
            Self::Perfect => &[1, 5, 10, 25, 50, 100, 250, 500],
            Self::Combo => &[100, 250, 500, 1000, 1500, 2000, 3000, 5000],
            Self::Badges => &[1, 5, 10, 15, 20, 25, 30],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Achievement {
    pub kind: Kind,
    /// Where it is now, in the unit of its steps.
    pub value: f64,
    /// The day of each step that was reached, in their order.
    pub days: Vec<u64>,
}
impl Achievement {
    /// The next step, unless all are done.
    pub fn next(&self) -> Option<u32> {
        self.kind.steps().get(self.days.len()).copied()
    }
    /// Part of the way from the last step to the next one.
    pub fn progress(&self) -> f32 {
        let steps = self.kind.steps();
        let done = self.days.len();
        let from = done.checked_sub(1).map_or(0., |i| f64::from(steps[i]));
        let part = |to| ((self.value - from) / (f64::from(to) - from)).clamp(0., 1.);
        self.next().map_or(1., part) as f32
    }
    fn raise(&mut self, value: f64, day: u64) {
        self.value = self.value.max(value);
        while self.next().is_some_and(|step| self.value >= step.into()) {
            self.days.push(day);
        }
    }
}

/// Goes through the plays once more, from the first one.
pub(super) fn read(report: &Report, input: &Input<'_>) -> Vec<Achievement> {
    let start = |kind| Achievement {
        kind,
        value: 0.,
        days: vec![],
    };
    let mut all = Kind::ALL.map(start);
    let mut passed = HashSet::new();
    let mut clean = HashSet::new();
    // The best place of each beatmap among the grades.
    let mut places = HashMap::<&str, usize>::new();
    let mut badges = [0; mastery::KEYS.len()];
    let (mut great, mut perfect, mut tiers) = (0, 0, 0);
    let (mut seconds, mut pp) = (0., 0.);
    let (mut last, mut streak) = (None, 0);
    for (i, entry) in report.entries.iter().enumerate() {
        let day = entry.day;
        if last != Some(day) {
            let follows = last.is_some_and(|last: u64| last + 1 == day);
            streak = if follows { streak + 1 } else { 1 };
            last = Some(day);
        }
        seconds += entry.seconds;
        pp += entry.gain;
        let map = entry.map.as_str();
        let mut stars = None;
        if !entry.failed {
            passed.insert(map);
            stars = input.maps.get(map).and_then(|map| map.stars);
            if entry.full_combo() {
                clean.insert(map);
            }
            let place = entry.place();
            let best = places.entry(map).or_insert(usize::MAX);
            great += u32::from(place <= 5 && *best > 5);
            perfect += u32::from(place <= 3 && *best > 3);
            *best = place.min(*best);
            if entry.mastered() {
                for key in mastery::badges(entry.mods.iter().map(String::as_str)) {
                    badges[key] += 1;
                    tiers += u32::from(badges[key] == mastery::STEPS[1]);
                }
            }
        }
        for one in &mut all {
            let value = match one.kind {
                Kind::Plays => (i + 1) as f64,
                Kind::Hours => seconds / 3600.,
                Kind::Beatmaps => passed.len() as f64,
                Kind::Pp => pp,
                Kind::BestPp => entry.pp.unwrap_or(0.),
                Kind::Passed => stars.unwrap_or(0.),
                Kind::Clean => stars.filter(|_| entry.full_combo()).unwrap_or(0.),
                Kind::FullCombos => clean.len() as f64,
                Kind::Great => great.into(),
                Kind::Perfect => perfect.into(),
                Kind::Combo => entry.combo.into(),
                Kind::Streak => streak.into(),
                Kind::Badges => tiers.into(),
            };
            one.raise(value, day);
        }
    }
    all.into()
}

impl Report {
    /// Steps that were reached, and all of them.
    pub fn reached(&self) -> (usize, usize) {
        let done = self.achievements.iter().map(|one| one.days.len()).sum();
        (done, Kind::ALL.iter().map(|kind| kind.steps().len()).sum())
    }
    /// The last steps, the newest first: which one, and its place in the steps.
    pub fn latest(&self, most: usize) -> Vec<(&Achievement, usize)> {
        let mut all: Vec<_> = vec![];
        for one in &self.achievements {
            all.extend((0..one.days.len()).map(|step| (one, step)));
        }
        all.sort_by_key(|(one, step)| std::cmp::Reverse((one.days[*step], *step)));
        // Only the highest step of a kind on the same day.
        let mut seen = HashSet::new();
        all.retain(|(one, step)| seen.insert((one.kind, one.days[*step])));
        all.truncate(most);
        all
    }
}
#[cfg(test)]
mod tests {
    use super::super::{report::Map, Book, Play, Ruleset};
    use super::*;

    const DAY: u64 = 86400;

    fn play(map: &str, day: u64, accuracy: f64, misses: u32) -> Play {
        Play {
            map: map.into(),
            unix_seconds: day * DAY + 60,
            accuracy,
            misses,
            combo: 300,
            pp: Some(60.),
            score: 1000,
            pp_version: Some(super::super::PP_VERSION),
            map_status: Some(1),
            ..Default::default()
        }
    }
    fn report(plays: Vec<Play>) -> Report {
        let map = |stars| Map {
            ms: 1_800_000.,
            stars: Some(stars),
        };
        let maps = [("one".to_owned(), map(4.9)), ("two".to_owned(), map(6.2))];
        Report::new(&Input {
            book: &Book {
                plays,
                ..Default::default()
            },
            mode: Ruleset::Osu,
            native: &[],
            maps: &maps.into(),
            now: 40 * DAY,
            zone: 0,
        })
    }
    fn of(report: &Report, kind: Kind) -> &Achievement {
        report.achievements.iter().find(|a| a.kind == kind).unwrap()
    }

    #[test]
    fn each_step_keeps_the_day_it_was_reached() {
        let report = report(vec![
            play("one", 10, 97., 3),
            play("one", 11, 99., 0),
            play("two", 12, 100., 0),
        ]);
        assert_eq!(of(&report, Kind::Plays).days, [10]);
        assert_eq!(of(&report, Kind::Hours).days, [11]);
        assert_eq!(of(&report, Kind::Streak).days, [12]);
        assert_eq!(of(&report, Kind::Passed).days, [10, 10, 10, 10, 12, 12]);
        assert_eq!(of(&report, Kind::Clean).days, [11, 11, 11, 11, 12, 12]);
        assert_eq!(of(&report, Kind::FullCombos).value, 2.);
        assert_eq!(of(&report, Kind::Perfect).days, [12]);
        assert_eq!(of(&report, Kind::Combo).days, [10, 10]);
        assert_eq!(of(&report, Kind::BestPp).days, [10, 10]);
    }

    #[test]
    fn a_day_without_a_play_ends_the_streak() {
        let days = [1, 2, 4, 5];
        let report = report(days.map(|day| play("one", day, 95., 1)).into());
        assert_eq!(of(&report, Kind::Streak).value, 2.);
        assert!(of(&report, Kind::Streak).days.is_empty());
    }

    #[test]
    fn the_same_beatmap_counts_once() {
        let report = report(vec![play("one", 1, 100., 0); 12]);
        assert_eq!(of(&report, Kind::Beatmaps).value, 1.);
        assert_eq!(of(&report, Kind::Great).value, 1.);
        assert_eq!(of(&report, Kind::Badges).value, 1.);
        assert_eq!(of(&report, Kind::Beatmaps).progress(), 0.1);
    }

    #[test]
    fn the_latest_steps_come_first_and_nothing_is_done_at_the_start() {
        let report = report(vec![play("one", 10, 97., 3), play("two", 12, 97., 1)]);
        let latest = report.latest(2);
        assert_eq!(latest[0].0.kind, Kind::Passed);
        assert_eq!(latest[0].1, 5);
        let empty = super::tests::report(vec![]);
        assert_eq!(empty.reached().0, 0);
        assert!(empty.latest(5).is_empty());
        for kind in Kind::ALL {
            assert!(kind.steps().is_sorted());
        }
    }
}
