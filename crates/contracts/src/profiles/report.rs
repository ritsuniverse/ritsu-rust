//! Everything the profile page says, from the list of plays alone: totals, what
//! each play brought, what changed since then and what is close.
use super::{
    badge, calendar, mastery,
    page::{Counting, Period},
    ranks, Book, Ruleset,
};
use std::collections::{BTreeMap, HashMap};

/// From the best to the worst. H is the same with Hidden.
pub const GRADES: [&str; 12] = [
    "X", "SSS", "SSH", "SS", "SH", "S", "A", "B", "C", "D", "E", "F",
];
/// Between two milestones.
const MILESTONE: f64 = 500.;
/// Best performances that are news.
const TOP: usize = 5;

/// What is known of a beatmap without reading it again.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Map {
    pub ms: f64,
    pub stars: Option<f64>,
}
/// Of the plays of the other modes, which their book does not hold.
#[derive(Clone, Debug, Default)]
pub struct Native {
    pub mods: Vec<String>,
    pub grade: &'static str,
    pub failed: bool,
}
pub struct Input<'a> {
    pub book: &'a Book,
    pub mode: Ruleset,
    /// One for each play, or none at all.
    pub native: &'a [Native],
    pub maps: &'a HashMap<String, Map>,
    pub now: u64,
    /// Seconds that the clock of the player is ahead of UTC.
    pub zone: i64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    /// Its place in the book.
    pub play: usize,
    pub map: String,
    /// File name, while the beatmap is not indexed.
    pub source: String,
    pub title: String,
    pub mods: Vec<String>,
    pub time: u64,
    pub day: u64,
    pub score: u64,
    pub combo: u32,
    pub misses: u32,
    pub accuracy: f64,
    pub grade: &'static str,
    pub failed: bool,
    /// Only when it counts.
    pub pp: Option<f64>,
    /// Why it gives no pp.
    pub reason: Option<&'static str>,
    pub excluded: bool,
    /// Its set is known.
    pub set: bool,
    pub seconds: f64,
    pub hits: Option<[u32; 4]>,
    /// What it added to the total.
    pub gain: f64,
    pub replay: Option<String>,
}
impl Entry {
    pub fn full_combo(&self) -> bool {
        !self.failed && self.misses == 0
    }
    /// Its place in `GRADES`.
    pub fn place(&self) -> usize {
        let hidden = self.mods.iter().any(|m| m == "HD") && ["S", "SS"].contains(&self.grade);
        let plain = GRADES.iter().position(|g| *g == self.grade);
        plain.unwrap_or(GRADES.len() - 1) - usize::from(hidden)
    }
    /// A or better.
    pub(super) fn mastered(&self) -> bool {
        !self.failed && self.place() <= 6
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// A new best performance, at this place from 1.
    Top { place: usize, gain: f64 },
    /// The total passed this many pp.
    Milestone(u32),
    /// The badge and its new tier.
    Mastery { key: usize, tier: usize },
    /// The hardest S so far.
    Hardest(f64),
}
impl News {
    /// Only the last news of a kind is told.
    fn subject(&self, map: &str) -> (u8, usize, String) {
        match self {
            Self::Top { .. } => (0, 0, map.to_owned()),
            Self::Milestone(pp) => (1, *pp as usize, String::new()),
            Self::Mastery { key, .. } => (2, *key, String::new()),
            Self::Hardest(_) => (3, 0, String::new()),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub entry: usize,
    pub day: u64,
    pub news: News,
}

/// A day with plays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Day {
    pub day: u64,
    pub entries: std::ops::Range<usize>,
    pub seconds: f64,
    pub gain: f64,
    /// The total in the evening.
    pub pp: f64,
    /// Mean of the last 60 plays that passed, in the evening.
    pub accuracy: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goal {
    /// The best play of this beatmap without its misses, and an estimate of what
    /// it would add.
    Combo {
        entry: usize,
        gain: f64,
    },
    Badge {
        key: usize,
        plays: u32,
        tier: usize,
    },
    /// The next round total, and the estimated rank there.
    Total {
        pp: u32,
        rank: Option<u32>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Metric {
    Pp,
    Rank,
    Accuracy,
    Plays,
    Time,
}
impl Metric {
    pub const ALL: [Self; 5] = [
        Self::Pp,
        Self::Rank,
        Self::Accuracy,
        Self::Plays,
        Self::Time,
    ];
}
/// Against the start of the period, or against the period before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    /// Too new to be compared.
    Unknown,
    None,
    /// Above 0 is better. A rank that goes up is above 0 too.
    By(f64),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub mode: Ruleset,
    /// The first play comes first.
    pub entries: Vec<Entry>,
    /// One for each beatmap that counts, the most pp first.
    pub best: Vec<usize>,
    /// The best of the beatmaps that give nothing.
    pub without_pp: Vec<usize>,
    pub pp: f64,
    pub accuracy: f64,
    /// Of every judgement of every play.
    pub judged: Option<f64>,
    pub hits: [u64; 4],
    /// Notes that were hit, whatever the judgement.
    pub struck: u64,
    /// What gives pp on this profile, in this mode.
    pub counting: Counting,
    /// Of all the plays, those without details included.
    pub total_score: u128,
    pub ranked_score: u128,
    pub seconds: f64,
    /// Plays whose length is not known.
    pub untimed: usize,
    pub combo: u32,
    /// By place in `mastery::KEYS`.
    pub mastery: [u32; 30],
    /// By place in `GRADES`, one for each beatmap.
    pub grades: [usize; 12],
    pub days: Vec<Day>,
    pub events: Vec<Event>,
    /// One of its plays, and how many there are.
    pub most: Vec<(usize, usize)>,
    pub today: u64,
    /// One of each kind.
    pub achievements: Vec<super::achievements::Achievement>,
}

/// The pp of a set of bests, from the highest, and of how many beatmaps.
fn total(top: &[f64], maps: usize) -> f64 {
    top.iter().rev().fold(0., |sum, pp| sum * 0.95 + pp)
        + (417. - 1. / 3.) * (1. - 0.995_f64.powf(maps as f64))
}
fn insert(top: &mut Vec<f64>, old: Option<f64>, new: f64) -> usize {
    if let Some(at) = old.and_then(|old| top.iter().position(|pp| *pp == old)) {
        top.remove(at);
    }
    let at = top.partition_point(|pp| *pp > new);
    top.insert(at, new);
    top.truncate(1024);
    at
}

impl Report {
    pub fn new(input: &Input<'_>) -> Self {
        let mut report = Self {
            mode: input.mode,
            today: calendar::day(input.now, input.zone),
            counting: Counting {
                assist: input.book.assist,
                unranked_mods: input.book.ignore_unranked_mods,
                every_map: !input.book.ranked_only,
                skip_modified: input.book.exclude_modified,
            },
            ..Default::default()
        };
        let plays = input.book.plays.iter().enumerate();
        let native = |i: usize| input.native.get(i);
        report.entries = plays
            .map(|(i, p)| {
                let known = input.maps.get(&p.map).filter(|map| map.ms > 0.);
                let config = p.config.as_ref();
                let mods: Vec<String> = match (native(i), config) {
                    (Some(native), _) => native.mods.clone(),
                    (_, Some(config)) => config.codes().iter().map(|c| c.to_string()).collect(),
                    _ => {
                        let config = super::PlayConfig::standard(p.mods);
                        config.codes().iter().map(|c| c.to_string()).collect()
                    }
                };
                let failed = native(i).is_some_and(|n| n.failed);
                let grade = match native(i) {
                    Some(native) => native.grade,
                    None => badge(p.accuracy, p.misses, failed, &mods),
                };
                let reason = if failed {
                    Some("Failed")
                } else {
                    input.book.pp_reason(p)
                };
                let rate = match (p.native_rate, config) {
                    (Some(rate), _) => rate,
                    (None, _) if !input.native.is_empty() => crate::mods::native_rate(p.mods),
                    (None, Some(config)) => config.rate(),
                    _ => crate::mods::rate(p.mods),
                };
                let ms = known.map_or(0., |map| map.ms / rate.max(0.01));
                Entry {
                    play: i,
                    map: p.map.clone(),
                    source: p.source.clone(),
                    title: p.title.clone(),
                    mods,
                    time: p.unix_seconds,
                    day: calendar::day(p.unix_seconds, input.zone).min(report.today),
                    score: p.score,
                    combo: p.combo,
                    misses: p.misses,
                    accuracy: p.accuracy,
                    grade,
                    failed,
                    pp: p.pp.filter(|_| reason.is_none()),
                    reason,
                    excluded: p.excluded,
                    set: p.set.is_some(),
                    seconds: ms / 1000.,
                    hits: p.stats.as_ref().map(|s| [s.n300, s.n100, s.n50, s.misses]),
                    gain: 0.,
                    replay: p.replay.clone(),
                }
            })
            .collect();
        report.entries.sort_by_key(|e| (e.time, e.play));
        report.walk(input);
        report.achievements = super::achievements::read(&report, input);
        report
    }

    /// Every play in its order, as it changed the profile.
    fn walk(&mut self, input: &Input<'_>) {
        let mut personal = HashMap::<String, (f64, usize)>::new();
        let mut none = HashMap::<String, usize>::new();
        let mut shown = HashMap::<String, usize>::new();
        let mut ranked = HashMap::<String, u64>::new();
        let mut counts = HashMap::<String, (usize, usize)>::new();
        let mut top = vec![];
        let mut recent = std::collections::VecDeque::new();
        let (mut hardest, mut milestone) = (0., 0);
        for i in 0..self.entries.len() {
            let entry = &self.entries[i];
            let mut news = vec![];
            let before = self.pp;
            let map = &entry.map;
            self.total_score += u128::from(entry.score);
            self.combo = self.combo.max(entry.combo);
            self.seconds += entry.seconds;
            self.untimed += usize::from(entry.seconds == 0.);
            for (sum, n) in self.hits.iter_mut().zip(entry.hits.unwrap_or_default()) {
                *sum += u64::from(n);
            }
            let count = counts.entry(map.clone()).or_insert((i, 0));
            *count = (i, count.1 + 1);
            if !entry.failed {
                recent.push_back(entry.accuracy);
                if recent.len() > 60 {
                    recent.pop_front();
                }
            }
            match shown.get_mut(map) {
                Some(old) if entry.place() < self.entries[*old].place() => *old = i,
                Some(_) => {}
                None => {
                    shown.insert(map.clone(), i);
                }
            }
            if entry.reason.is_none() {
                let best = ranked.entry(map.clone()).or_default();
                *best = (*best).max(entry.score);
            } else if !entry.failed {
                let better = |old: &usize| entry.accuracy > self.entries[*old].accuracy;
                if none.get(map).is_none_or(better) {
                    none.insert(map.clone(), i);
                }
            }
            if let Some(pp) = entry.pp {
                let old = personal.get(map).map(|(pp, _)| *pp);
                if old.is_none_or(|old| pp > old) {
                    personal.insert(map.clone(), (pp, i));
                    let place = insert(&mut top, old, pp) + 1;
                    self.pp = total(&top, personal.len());
                    let gain = self.pp - before;
                    if place <= TOP && personal.len() > 24 && gain >= 1. {
                        news.push(News::Top { place, gain });
                    }
                    let passed = (self.pp / MILESTONE) as u32;
                    if passed > milestone {
                        milestone = passed;
                        news.push(News::Milestone(passed * MILESTONE as u32));
                    }
                }
            }
            if entry.mastered() {
                for key in mastery::badges(entry.mods.iter().map(String::as_str)) {
                    let was = mastery::tier(self.mastery[key]);
                    self.mastery[key] += 1;
                    let tier = mastery::tier(self.mastery[key]);
                    if tier > was && tier > 1 {
                        news.push(News::Mastery { key, tier });
                    }
                }
            }
            let stars = input.maps.get(map).and_then(|map| map.stars);
            if let Some(stars) = stars.filter(|_| !entry.failed && entry.place() <= 5) {
                if stars > hardest + 0.04 {
                    if hardest > 0. && personal.len() > 20 {
                        news.push(News::Hardest(stars));
                    }
                    hardest = stars;
                }
            }
            let day = entry.day;
            let (seconds, gain) = (entry.seconds, self.pp - before);
            self.entries[i].gain = gain;
            let event = |news| Event {
                entry: i,
                day,
                news,
            };
            self.events.extend(news.into_iter().map(event));
            if self.days.last().is_none_or(|last| last.day != day) {
                self.days.push(Day {
                    day,
                    entries: i..i,
                    ..Default::default()
                });
            }
            let today = self.days.last_mut().unwrap();
            today.entries.end = i + 1;
            today.seconds += seconds;
            today.gain += gain;
            today.pp = self.pp;
            today.accuracy = recent.iter().sum::<f64>() / recent.len().max(1) as f64;
        }
        for &i in shown.values() {
            self.grades[self.entries[i].place()] += 1;
        }
        self.ranked_score = ranked.values().map(|score| u128::from(*score)).sum();
        let order = |list: &mut Vec<usize>, value: &dyn Fn(usize) -> f64| {
            list.sort_by(|&a, &b| value(b).total_cmp(&value(a)).then(a.cmp(&b)));
        };
        let mut best: Vec<_> = personal.values().map(|(_, i)| *i).collect();
        order(&mut best, &|i| self.entries[i].pp.unwrap_or_default());
        none.retain(|map, _| !personal.contains_key(map));
        let mut without: Vec<_> = none.into_values().collect();
        order(&mut without, &|i| self.entries[i].accuracy);
        let (mut sum, mut weight, mut weights) = (0., 1., 0.);
        for &i in &best {
            sum += self.entries[i].accuracy * weight;
            weights += weight;
            weight *= 0.95;
        }
        self.accuracy = if weights > 0. { sum / weights } else { 0. };
        self.best = best;
        self.without_pp = without;
        self.most = counts.into_values().collect();
        self.most.sort_by_key(|&(i, n)| std::cmp::Reverse((n, i)));
        let [a, b, c, miss] = self.hits.map(|n| n as f64);
        self.struck = self.hits[..3].iter().sum();
        let objects = a + b + c + miss;
        self.judged = (objects > 0.).then(|| (300. * a + 100. * b + 50. * c) / (3. * objects));
    }

    pub fn rank_name(&self) -> &'static str {
        match self.mode {
            Ruleset::Osu => "osu",
            Ruleset::Taiko => "taiko",
            Ruleset::Catch => "fruits",
            Ruleset::Mania => "mania",
        }
    }
    /// Offline estimate of the place of this many pp in the world.
    pub fn rank(&self, pp: f64) -> Option<u32> {
        ranks::estimate(self.rank_name(), pp)
    }
    /// Days since the first play, at least 1.
    pub fn age(&self) -> u64 {
        let first = self.days.first().map_or(self.today, |day| day.day);
        (self.today - first).max(1)
    }
    /// Days that a period covers here.
    pub fn span(&self, period: Period) -> u64 {
        period
            .days()
            .map_or(self.age(), |days| days.min(self.age()))
    }
    /// The last day with plays, up to this one.
    fn until(&self, day: u64) -> Option<&Day> {
        let next = self.days.partition_point(|d| d.day <= day);
        next.checked_sub(1).map(|i| &self.days[i])
    }
    /// Pp in the evening of a day.
    pub fn pp_on(&self, day: u64) -> f64 {
        self.until(day).map_or(0., |day| day.pp)
    }
    /// Days whose plays are in a period, and in the same time before it.
    fn window(&self, period: Period, back: u64) -> &[Day] {
        let length = period.days().unwrap_or(self.age() + 1);
        let end = (self.today + 1).saturating_sub(length * back);
        let start = end.saturating_sub(length);
        let at = |day| self.days.partition_point(|d: &Day| d.day < day);
        &self.days[at(start)..at(end)]
    }
    fn plays(days: &[Day]) -> usize {
        days.iter().map(|day| day.entries.len()).sum()
    }
    fn mean(&self, days: &[Day]) -> Option<f64> {
        let entries = days.iter().flat_map(|d| &self.entries[d.entries.clone()]);
        let passed: Vec<_> = entries.filter(|e| !e.failed).map(|e| e.accuracy).collect();
        (!passed.is_empty()).then(|| passed.iter().sum::<f64>() / passed.len() as f64)
    }
    /// The value of a period. Totals and ranks are those of now.
    pub fn value(&self, metric: Metric, period: Period) -> Option<f64> {
        let days = self.window(period, 0);
        match metric {
            Metric::Pp => Some(self.pp),
            Metric::Rank => self.rank(self.pp).map(f64::from),
            Metric::Accuracy => self.mean(days),
            Metric::Plays => Some(Self::plays(days) as f64),
            Metric::Time => Some(days.iter().map(|day| day.seconds).sum()),
        }
    }
    /// Whether the time before the period was already played in full.
    pub fn compares(&self, period: Period) -> bool {
        period.days().is_some_and(|days| self.age() >= 2 * days)
    }
    pub fn change(&self, metric: Metric, period: Period) -> Change {
        let start = self.pp_on(self.today.saturating_sub(self.span(period)));
        let by = match metric {
            Metric::Pp => self.pp - start,
            Metric::Rank => match (self.rank(start), self.rank(self.pp)) {
                (Some(old), Some(new)) => f64::from(old) - f64::from(new),
                _ => 0.,
            },
            _ if !self.compares(period) => return Change::Unknown,
            Metric::Accuracy => {
                match (
                    self.mean(self.window(period, 0)),
                    self.mean(self.window(period, 1)),
                ) {
                    (Some(now), Some(old)) => now - old,
                    _ => 0.,
                }
            }
            Metric::Plays => {
                Self::plays(self.window(period, 0)) as f64
                    - Self::plays(self.window(period, 1)) as f64
            }
            Metric::Time => {
                let sum = |days: &[Day]| days.iter().map(|day| day.seconds).sum::<f64>();
                sum(self.window(period, 0)) - sum(self.window(period, 1))
            }
        };
        let least = if metric == Metric::Accuracy {
            0.005
        } else {
            0.5
        };
        if by.abs() < least {
            Change::None
        } else {
            Change::By(by)
        }
    }
    /// One point for each day of a period, the oldest first. None before the
    /// first value.
    pub fn curve(&self, metric: Metric, period: Period) -> Vec<(u64, f64)> {
        let span = self.span(period);
        let days = self.today.saturating_sub(span)..=self.today;
        days.filter_map(|day| {
            let known = self.until(day)?;
            let value = match metric {
                Metric::Rank => f64::from(self.rank(known.pp)?),
                Metric::Accuracy => known.accuracy,
                _ => known.pp,
            };
            (value > 0.).then_some((day, value))
        })
        .collect()
    }
    /// Plays and seconds between two days, the last one left out.
    pub fn between(&self, from: u64, to: u64) -> (usize, f64) {
        let at = |day| self.days.partition_point(|d| d.day < day);
        let days = &self.days[at(from)..at(to).max(at(from))];
        (Self::plays(days), days.iter().map(|day| day.seconds).sum())
    }
    /// The newest first, and only the last one about the same thing.
    pub fn news(&self, period: Period) -> Vec<&Event> {
        let start = self.today.saturating_sub(self.span(period));
        let mut seen = std::collections::HashSet::new();
        let recent = self.events.iter().rev().filter(|e| e.day >= start);
        recent
            .filter(|e| seen.insert(e.news.subject(&self.entries[e.entry].map)))
            .collect()
    }
    pub fn goals(&self) -> Vec<Goal> {
        if self.entries.is_empty() {
            return vec![];
        }
        let top: Vec<_> = self
            .best
            .iter()
            .map(|&i| self.entries[i].pp.unwrap_or(0.))
            .collect();
        let mut combos: Vec<_> = self
            .best
            .iter()
            .take(50)
            .filter(|&&i| self.entries[i].misses > 0)
            .filter_map(|&i| {
                let entry = &self.entries[i];
                let pp = entry.pp?;
                // A miss costs about 3 %, and the combo about as much again.
                let whole = pp / 0.97_f64.powi(entry.misses.min(40) as i32) * 1.03;
                let mut top = top.clone();
                insert(&mut top, Some(pp), whole);
                let gain = total(&top, self.best.len()) - self.pp;
                (gain >= 1.).then_some((i, gain))
            })
            .collect();
        combos.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut goals: Vec<_> = combos
            .into_iter()
            .take(2)
            .map(|(entry, gain)| Goal::Combo { entry, gain })
            .collect();
        goals.extend(self.closest().into_iter().take(2).map(|key| Goal::Badge {
            key,
            plays: self.mastery[key],
            tier: mastery::tier(self.mastery[key]) + 1,
        }));
        if self.pp > 0. {
            let pp = ((self.pp / 250.) as u32 + 1) * 250;
            goals.push(Goal::Total {
                pp,
                rank: self.rank(f64::from(pp)),
            });
        }
        goals
    }
    /// Badges by the plays missing until their next tier.
    pub fn closest(&self) -> Vec<usize> {
        let left =
            |key: &usize| mastery::next(self.mastery[*key]).map(|to| to - self.mastery[*key]);
        let mut keys: Vec<_> = (0..self.mastery.len())
            .filter(|key| self.mastery[*key] > 0 && left(key).is_some())
            .collect();
        keys.sort_by_key(left);
        keys
    }
    /// Badges by tier, then by what they already have towards the next one.
    pub fn highest(&self) -> Vec<usize> {
        let mut keys: Vec<_> = (0..self.mastery.len()).collect();
        let order = |key: usize| {
            let plays = self.mastery[key];
            (mastery::tier(plays), mastery::progress(plays), plays)
        };
        keys.sort_by(|&a, &b| {
            order(b)
                .partial_cmp(&order(a))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        keys
    }
    /// Days in a row until today, or until yesterday when nothing was played yet.
    pub fn streak(&self) -> usize {
        let days: BTreeMap<u64, ()> = self.days.iter().map(|day| (day.day, ())).collect();
        let last = self.today - u64::from(!days.contains_key(&self.today)).min(self.today);
        let back = (0..=last).rev();
        back.take_while(|day| days.contains_key(day)).count()
    }
    /// What a play counts for in the total, from 0 to 1.
    pub fn share(place: usize) -> f64 {
        0.95_f64.powi(place as i32)
    }
}

#[cfg(test)]
#[path = "report_tests.rs"]
mod tests;
