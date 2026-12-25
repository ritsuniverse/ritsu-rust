//! Pure osu!mania simulation. All timestamps are original beatmap milliseconds.
//! Windows, judgements and scoring adapted from osu.Game.Rulesets.Mania
//! (Copyright (c) ppy Pty Ltd, MIT licence).
use rosu_pp::{
    any::DifficultyAttributes,
    mania::{Mania, ManiaDifficultyAttributes, ManiaPerformance},
    model::mode::GameMode,
    Beatmap, Difficulty, GameMods,
};
use std::collections::VecDeque;

const NF: u32 = 1;
const EZ: u32 = 2;
const HD: u32 = 8;
const HR: u32 = 16;
const SD: u32 = 32;
const DT: u32 = 64;
const HT: u32 = 256;
const NC: u32 = 512;
const FL: u32 = 1024;
const PF: u32 = 16384;
const FI: u32 = 1 << 20;
const MR: u32 = 1 << 30;
pub const DS: u32 = 1 << 25;
pub const MAX_KEYS: u8 = 18;
/// Legacy flags for 1K through 9K in ascending key count order.
pub const KEY_FLAGS: [u32; 9] = [
    1 << 26,
    1 << 28,
    1 << 27,
    1 << 15,
    1 << 16,
    1 << 17,
    1 << 18,
    1 << 19,
    1 << 24,
];
pub const KEY_MODS: u32 = (7 << 26) | (31 << 15) | (1 << 24);
pub const SUPPORTED_MODS: u32 =
    NF | EZ | HD | HR | SD | DT | HT | NC | FL | PF | FI | MR | DS | KEY_MODS;

pub fn validate_mods(mods: u32) -> Result<(), String> {
    if mods & !SUPPORTED_MODS != 0 {
        return Err("Unsupported mania mods".into());
    }
    if (mods & KEY_MODS).count_ones() > 1
        || [(EZ, HR), (NF, SD | PF), (HT, DT | NC), (FI, HD)]
            .iter()
            .any(|&(a, b)| mods & a != 0 && mods & b != 0)
    {
        return Err("Incompatible mania mods".into());
    }
    Ok(())
}

pub fn score_multiplier(mods: u32, rate: f64) -> f64 {
    [
        (NF, 0.5),
        (EZ, 0.5),
        (HT, crate::score::native_speed_multiplier(rate)),
        (KEY_MODS, 0.9),
    ]
    .into_iter()
    .filter_map(|(flag, multiplier)| (mods & flag != 0).then_some(multiplier))
    .product()
}

fn combo_weight(combo: u32) -> f64 {
    f64::from(combo.clamp(2, 400)).log(4.)
}

const RELEASE: f64 = 1.5;

#[derive(Debug)]
struct Windows {
    perfect: f64,
    great: f64,
    good: f64,
    ok: f64,
    meh: f64,
    miss: f64,
}

impl Windows {
    fn new(od: f64, mods: u32, rate: f64) -> Self {
        // Unlike standard, mania compensates for clock rate in map time.
        let difficulty = if mods & HR != 0 {
            1.4
        } else if mods & EZ != 0 {
            1. / 1.4
        } else {
            1.
        };
        let window = |base: f64| (base * (rate / difficulty)).floor() + 0.5;
        let delta = 5. - od;
        Self {
            perfect: window(19.4 + delta / 5. * if od < 5. { 3. } else { 5.5 }),
            great: window(49. + 3. * delta),
            good: window(82. + 3. * delta),
            ok: window(112. + 3. * delta),
            meh: window(136. + 3. * delta),
            miss: window(173. + 3. * delta),
        }
    }

    fn points(&self, error: f64) -> u32 {
        if error <= self.perfect {
            305
        } else if error <= self.great {
            300
        } else if error <= self.good {
            200
        } else if error <= self.ok {
            100
        } else if error <= self.meh {
            50
        } else {
            0
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Note {
    divisor: u8,
    start: f64,
    end: f64,
}

#[derive(Debug)]
struct Tail {
    note: Note,
    held: bool,
    broken: bool,
}

#[derive(Debug, Default)]
struct Lane {
    notes: VecDeque<Note>,
    tails: VecDeque<Tail>,
}

#[derive(Debug)]
pub struct Engine {
    pub skips: crate::Breaks,
    first: f64,
    lanes: Vec<Lane>,
    attrs: ManiaDifficultyAttributes,
    dual: bool,
    mask: u32,
    mods: u32,
    pub rate: f64,
    windows: Windows,
    hp: f64,
    health: f64,
    lives: u8,
    failed: bool,
    max_combo: u32,
    combo_points: f64,
    max_points: f64,
    total: u32,
    end: f64,
    pub stars: f64,
    pub combo: u32,
    pub perfect: u32,
    pub great: u32,
    pub good: u32,
    pub ok: u32,
    pub meh: u32,
    pub miss: u32,
}

impl Engine {
    pub fn new(bytes: &[u8]) -> Result<Self, String> {
        Self::with_mods(bytes, 0)
    }

    pub fn with_mods(bytes: &[u8], mods: u32) -> Result<Self, String> {
        Self::with_rate(bytes, mods, ritsu_contracts::mods::native_rate(mods))
    }

    pub fn with_rate(bytes: &[u8], mods: u32, rate: f64) -> Result<Self, String> {
        validate_mods(mods)?;
        ritsu_contracts::mods::validate_native_rate(mods, rate)?;
        let mods = if mods & NC != 0 { mods | DT } else { mods };
        let map = Beatmap::from_bytes(bytes).map_err(|e| e.to_string())?;
        map.check_suspicion().map_err(|e| e.to_string())?;
        if map.mode != GameMode::Osu && mods & KEY_MODS != 0 {
            return Err("Key mods apply to standard conversions only".into());
        }
        let mut map = map
            .convert(GameMode::Mania, &GameMods::from(mods))
            .map_err(|e| e.to_string())?;
        // ManiaBeatmapConverter creates equal stages above ten keys, truncating
        // unofficial odd native counts (e.g. 13K becomes two groups of six).
        let dual = if map.is_convert {
            mods & DS != 0
        } else {
            map.cs.round_ties_even() > 10.
        };
        if dual && !map.is_convert {
            map.cs = (map.cs.round_ties_even() / 2.).floor() * 2.;
        }
        let keys = map.cs.round_ties_even() as u8;
        if !(1..=MAX_KEYS).contains(&keys) || map.hit_objects.is_empty() {
            return Err("No playable mania columns or objects".into());
        }
        let DifficultyAttributes::Mania(attrs) = Difficulty::new()
            .clock_rate(rate)
            .mods(mods)
            .checked_calculate(&map)
            .map_err(|e| e.to_string())?
        else {
            return Err("Expected mania difficulty".into());
        };
        let windows = Windows::new(f64::from(map.od), mods, rate);
        let mut lanes: Vec<_> = (0..keys).map(|_| Lane::default()).collect();
        let mut end = f64::NEG_INFINITY;
        let mut total = 0;
        for (start, finish, column) in Mania::notes(&map) {
            if !start.is_finite() || !finish.is_finite() || finish < start {
                return Err("Invalid mania note duration".into());
            }
            let column = if mods & MR != 0 {
                lanes.len() - 1 - column
            } else {
                column
            };
            let idx = map
                .timing_points
                .partition_point(|point| point.time <= start);
            let divisor = map
                .timing_points
                .get(idx.saturating_sub(1))
                .map_or(1, |point| {
                    closest_divisor(start - point.time, point.beat_len)
                });
            lanes[column].notes.push_back(Note {
                start,
                end: finish,
                divisor,
            });
            total += 1 + u32::from(finish > start);
            end = end.max(finish + windows.meh * if finish > start { RELEASE } else { 1. });
        }
        let hp = f64::from(map.hp);
        Ok(Self {
            skips: crate::Breaks::new(
                map.breaks.iter().map(|b| (b.start_time, b.end_time)),
                lanes
                    .iter()
                    .flat_map(|l| l.notes.iter().map(|n| (n.start, n.end))),
            ),
            first: lanes
                .iter()
                .filter_map(|l| l.notes.front().map(|n| n.start))
                .reduce(f64::min)
                .unwrap_or_default(),
            lanes,
            stars: attrs.stars,
            attrs,
            dual,
            mask: 0,
            mods,
            rate,
            windows,
            hp: if mods & EZ != 0 {
                hp * 0.5
            } else if mods & HR != 0 {
                (hp * 1.4).min(10.)
            } else {
                hp
            },
            health: 1.,
            lives: if mods & EZ != 0 { 2 } else { 0 },
            failed: false,
            max_combo: 0,
            combo_points: 0.,
            max_points: (1..=total).map(|combo| 300. * combo_weight(combo)).sum(),
            total,
            end,
            combo: 0,
            perfect: 0,
            great: 0,
            good: 0,
            ok: 0,
            meh: 0,
            miss: 0,
        })
    }

    fn break_combo(&mut self) {
        self.combo = 0;
        self.failed = self.mods & (SD | PF) != 0;
    }

    fn judge(&mut self, points: u32, hold: bool) {
        let hp = self.hp;
        // Direct judgement deltas. There is no passive drain in mania.
        let change = match points {
            305 => {
                self.perfect += 1;
                0.0055 - hp * 0.0005
            }
            300 => {
                self.great += 1;
                0.005 - hp * 0.0005
            }
            200 => {
                self.good += 1;
                0.004 - hp * 0.0004
            }
            100 => {
                self.ok += 1;
                0.
            }
            50 => {
                self.meh += 1;
                -(hp + 1.) * 0.0016
            }
            _ => {
                self.miss += 1;
                -(hp + 1.) * if hold { 0.00375 } else { 0.0075 }
            }
        };
        if points == 0 {
            self.break_combo();
        } else {
            self.combo += 1;
            self.max_combo = self.max_combo.max(self.combo);
            self.combo_points += f64::from(points.min(300)) * combo_weight(self.combo);
            self.failed = points < 300 && self.mods & PF != 0;
        }
        self.health = (self.health + change).clamp(0., 1.);
        if self.health <= 0. && self.mods & NF == 0 {
            if self.lives > 0 {
                self.lives -= 1;
                self.health = 1.;
            } else {
                self.failed = true;
            }
        }
    }

    fn head(&mut self, column: usize, points: u32, pressed: bool) {
        let lane = &mut self.lanes[column];
        let note = lane.notes.pop_front().unwrap();
        let hold = note.end > note.start;
        if hold {
            let at = lane.tails.partition_point(|t| t.note.end <= note.end);
            lane.tails.insert(
                at,
                Tail {
                    note,
                    held: pressed,
                    broken: points == 0,
                },
            );
        }
        self.judge(points, hold);
    }

    /// Expire heads and tails in timestamp order across lanes, even on a large seek.
    pub fn advance(&mut self, ms: f64) {
        if !ms.is_finite() {
            return;
        }
        while !self.failed {
            let mut deadline = ms;
            let mut pending = None;
            for (column, lane) in self.lanes.iter().enumerate() {
                if let Some(head) = lane.notes.front() {
                    let time = head.start + self.windows.meh;
                    if time < deadline {
                        deadline = time;
                        pending = Some((column, false));
                    }
                }
                if let Some(tail) = lane.tails.front() {
                    let time = tail.note.end + self.windows.meh * RELEASE;
                    if time < deadline {
                        deadline = time;
                        pending = Some((column, true));
                    }
                }
            }
            match pending {
                Some((column, true)) => {
                    self.lanes[column].tails.pop_front();
                    self.judge(0, true);
                }
                Some((column, false)) => self.head(column, 0, false),
                None => break,
            }
        }
    }

    /// Full held-key mask, bit zero is the leftmost column. Repeated states do not tap.
    pub fn input(&mut self, ms: f64, mask: u32) {
        if !ms.is_finite() || mask >> self.keys() != 0 {
            return;
        }
        self.advance(ms);
        let mut changes = self.mask ^ mask;
        self.mask = mask;
        while changes != 0 && !self.failed {
            let column = changes.trailing_zeros() as usize;
            changes &= changes - 1;
            let lane = &mut self.lanes[column];
            if mask & (1 << column) != 0 {
                if let Some(tail) = lane
                    .tails
                    .iter_mut()
                    .find(|t| !t.held && ms <= t.note.end + self.windows.meh)
                {
                    tail.held = true;
                }
                if let Some(note) = lane.notes.front() {
                    let error = (ms - note.start).abs();
                    if error <= self.windows.miss {
                        self.head(column, self.windows.points(error), true);
                    }
                }
            } else if let Some(i) = lane.tails.iter().position(|t| t.held) {
                let tail = &mut lane.tails[i];
                let error = (ms - tail.note.end).abs() / RELEASE;
                if error > self.windows.miss {
                    tail.held = false;
                    tail.broken = true;
                    self.break_combo();
                } else {
                    let points = self
                        .windows
                        .points(error)
                        .min(if tail.broken { 50 } else { 305 });
                    lane.tails.remove(i);
                    self.judge(points, true);
                }
            }
        }
    }

    pub fn dual(&self) -> bool {
        self.dual
    }

    pub fn keys(&self) -> u8 {
        self.lanes.len() as u8
    }
    pub fn health(&self) -> f64 {
        self.health
    }
    pub fn failed(&self) -> bool {
        self.failed
    }
    pub fn max_combo(&self) -> u32 {
        self.max_combo
    }
    fn judged(&self) -> u32 {
        self.perfect + self.great + self.good + self.ok + self.meh + self.miss
    }
    pub fn first_hit(&self) -> f64 {
        self.first
    }
    pub fn end(&self) -> f64 {
        self.end
    }
    pub fn finished(&self, ms: f64) -> bool {
        self.failed || (ms > self.end && self.judged() == self.total)
    }
    pub fn accuracy(&self) -> f64 {
        if self.judged() == 0 {
            return 100.;
        }
        let points = 305. * f64::from(self.perfect)
            + 300. * f64::from(self.great)
            + 200. * f64::from(self.good)
            + 100. * f64::from(self.ok)
            + 50. * f64::from(self.meh);
        100. * points / (305. * f64::from(self.judged()))
    }
    pub fn score(&self) -> u32 {
        let accuracy = self.accuracy() / 100.;
        let progress = f64::from(self.judged()) / f64::from(self.total);
        let base = 150_000. * self.combo_points / self.max_points
            + 850_000. * accuracy.powf(2. + 2. * accuracy) * progress;
        (base.round_ties_even() * score_multiplier(self.mods, self.rate)).round_ties_even() as u32
    }
    pub fn pp(&self) -> Option<f64> {
        if self.failed || self.judged() != self.total {
            return None;
        }
        let pp = ManiaPerformance::new(self.attrs.clone())
            .mods(self.mods)
            .clock_rate(self.rate)
            .lazer(true)
            .n320(self.perfect)
            .n300(self.great)
            .n200(self.good)
            .n100(self.ok)
            .n50(self.meh)
            .misses(self.miss)
            .calculate()
            .ok()?
            .pp;
        pp.is_finite().then_some(pp)
    }
    /// Start and end in absolute map time and zero-based column, grouped by lane.
    pub fn visible(&self, ms: f64) -> impl Iterator<Item = (f64, f64, u8)> + '_ {
        self.visible_until(ms + 2500.).map(|(a, b, k, _)| (a, b, k))
    }
    /// Include held tails and the head's beat subdivision for note colouring.
    pub fn visible_until(&self, end: f64) -> impl Iterator<Item = (f64, f64, u8, u8)> + '_ {
        self.lanes
            .iter()
            .enumerate()
            .flat_map(move |(column, lane)| {
                lane.tails
                    .iter()
                    .map(|t| &t.note)
                    .chain(lane.notes.iter().take_while(move |n| n.start <= end))
                    .map(move |n| (n.start, n.end, column as u8, n.divisor))
            })
    }
}

// Divisor order follows osu! ControlPointInfo.GetClosestBeatDivisor (ppy, MIT).
fn closest_divisor(time: f64, beat: f64) -> u8 {
    let mut best = (1, f64::INFINITY);
    for divisor in [1, 2, 3, 4, 5, 6, 7, 8, 9, 12, 16] {
        let step = beat / f64::from(divisor);
        let distance = (time - (time / step).round() * step).abs();
        if distance + 1e-6 < best.1 {
            best = (divisor, distance);
        }
    }
    best.0
}

#[cfg(test)]
mod tests {
    #[test]
    fn timing_colour_uses_simplest_nearest_subdivision() {
        for (time, divisor) in [(0., 1), (250., 2), (166.7, 3), (375., 4), (-62.5, 8)] {
            assert_eq!(super::closest_divisor(time, 500.), divisor);
        }
    }

    use super::*;

    fn map(mode: u8, keys: u8, objects: &str) -> Vec<u8> {
        format!("osu file format v14\n[General]\nMode:{mode}\n[Difficulty]\nCircleSize:{keys}\nOverallDifficulty:5\nHPDrainRate:5\n[TimingPoints]\n0,500,4,2,1,100,1,0\n[HitObjects]\n{objects}\n").into_bytes()
    }

    const HOLD: &str = "64,192,1000,128,0,2000:0:0:0:0:";
    const TAP: &str = "64,192,1000,1,0";

    #[test]
    fn chords_long_notes_and_repeated_masks() {
        let bytes = map(3, 4, &format!("{HOLD}\n448,192,1000,1,0\n448,192,1500,1,0"));
        let mut e = Engine::new(&bytes).unwrap();
        assert_eq!(e.keys(), 4);
        assert!(e.stars.is_finite() && e.stars > 0.);
        e.input(1000., 9);
        e.input(1500., 9);
        assert_eq!(e.perfect, 2);
        assert_eq!(e.pp(), None);
        e.input(1500., 1);
        e.input(1500., 9);
        assert_eq!(e.visible(1500.).collect::<Vec<_>>(), [(1000., 2000., 0)]);
        e.input(2029.25, 0);
        assert_eq!((e.perfect, e.max_combo(), e.score()), (4, 4, 1_000_000));
        assert_eq!(e.accuracy(), 100.);
        assert!(e.pp().is_some() && e.finished(2300.));
    }

    #[test]
    fn release_breaks_combo_and_recovery_is_capped() {
        let bytes = map(3, 4, HOLD);
        let mut e = Engine::new(&bytes).unwrap();
        e.input(1000., 1);
        e.input(1200., 0);
        assert_eq!((e.combo, e.miss), (0, 0));
        e.input(1600., 1);
        e.input(2000., 0);
        assert_eq!((e.perfect, e.meh, e.miss), (1, 1, 0));
        assert!((e.accuracy() - 35500. / 610.).abs() < 1e-8);
        let mut e = Engine::with_mods(&bytes, SD).unwrap();
        e.input(1000., 1);
        e.input(1100., 0);
        assert!(e.failed());
        assert_eq!(e.pp(), None);
    }

    #[test]
    fn missed_heads_missing_releases_and_clock_jumps() {
        let bytes = map(3, 4, HOLD);
        let mut e = Engine::new(&bytes).unwrap();
        e.input(1400., 1);
        e.input(2000., 0);
        assert_eq!((e.miss, e.meh), (1, 1));
        let mut e = Engine::new(&bytes).unwrap();
        e.input(1000., 1);
        e.advance(2204.75);
        assert_eq!(e.miss, 0);
        e.advance(2204.751);
        assert_eq!((e.perfect, e.miss), (1, 1));
        let mut e = Engine::new(&bytes).unwrap();
        e.advance(5000.);
        assert_eq!(e.miss, 2);
        assert!((e.health() - 0.955).abs() < 1e-8);
    }

    #[test]
    fn custom_rate_windows_validate_before_simulation() {
        let bytes = map(3, 4, TAP);
        let e = Engine::with_rate(&bytes, DT, 1.25).unwrap();
        assert_eq!((e.windows.perfect, e.windows.great), (24.5, 61.5));
        for (bits, rate) in [
            (HT, 1.25),
            (DT, 1.001),
            (DT, 2.01),
            (0, 0.75),
            (DT, f64::NAN),
        ] {
            assert!(Engine::with_rate(&bytes, bits, rate).is_err());
        }
    }

    #[test]
    fn all_windows_and_clock_rate() {
        let bytes = map(3, 4, TAP);
        for (error, mods, points) in [
            (19.5, 0, 305),
            (19.501, PF, 300),
            (49.501, PF, 200),
            (82.501, 0, 100),
            (112.501, 0, 50),
            (136.501, 0, 0),
            (-160., SD, 0),
            (29., DT, 305),
            (29., NC, 305),
            (15., HT, 300),
            (14., HR, 300),
            (27., EZ, 305),
        ] {
            let mut e = Engine::with_mods(&bytes, mods).unwrap();
            e.input(1000. + error, 1);
            assert!(
                (e.accuracy() - f64::from(points) * 100. / 305.).abs() < 1e-8,
                "{error} {mods}"
            );
            assert_eq!(
                e.failed(),
                (mods & PF != 0 && points < 300) || mods & SD != 0
            );
        }
    }

    #[test]
    fn mirror_key_mods_and_standard_conversions() {
        let mut e = Engine::with_mods(&map(3, 18, "0,192,1000,1,0"), MR).unwrap();
        e.input(1000., 1 << 17);
        assert_eq!(e.perfect, 1);
        let bytes = map(
            0,
            4,
            "64,192,1000,1,0\n448,192,1500,1,0\n192,192,2000,2,0,L|320:192,1,240",
        );
        for (index, flag) in KEY_FLAGS.iter().enumerate() {
            let e = Engine::with_mods(&bytes, *flag).unwrap();
            assert_eq!(e.keys() as usize, index + 1);
            assert!(e.visible(0.).all(|(_, _, c)| c < e.keys()));
        }
        assert!(Engine::new(&bytes).is_ok());
        assert!(Engine::with_mods(&map(3, 4, TAP), KEY_FLAGS[3]).is_err());
        assert!(Engine::new(&map(1, 4, TAP)).is_err());
        assert!(Engine::new(&map(3, 4, "")).is_err());
        for mods in [
            1 << 31,
            HD | FI,
            DT | HT,
            EZ | HR,
            NF | SD,
            KEY_FLAGS[0] | KEY_FLAGS[1],
        ] {
            assert!(validate_mods(mods).is_err());
        }
    }

    #[test]
    fn dual_stages_double_the_conversion_target_only() {
        let bytes = map(
            0,
            4,
            "0,192,1000,1,0\n511,192,1500,1,0\n448,192,2000,2,0,L|320:192,1,240",
        );
        for (index, flag) in KEY_FLAGS.iter().enumerate() {
            let e = Engine::with_mods(&bytes, DS | flag).unwrap();
            assert!(e.dual());
            assert_eq!(e.keys() as usize, 2 * (index + 1));
            assert!(e.visible(0.).all(|(_, _, c)| c < e.keys()));
        }
        for (native, expected) in [(10, 10), (11, 10), (13, 12), (18, 18)] {
            let e = Engine::new(&map(3, native, TAP)).unwrap();
            assert_eq!(e.dual(), native > 10);
            assert_eq!(e.keys(), expected);
        }
    }

    #[test]
    fn csharp_score_and_windows_examples() {
        // Hand-calculated from ManiaScoreProcessor and ManiaHitWindows, OD5.
        let objects = (1..=6)
            .map(|i| format!("64,192,{},1,0", i * 500))
            .collect::<Vec<_>>()
            .join("\n");
        let mut e = Engine::new(&map(3, 4, &objects)).unwrap();
        for (i, error) in [0., 30., 60., 90., 120., 150.].into_iter().enumerate() {
            let time = 500. * (i + 1) as f64 + error;
            e.input(time, 1);
            e.input(time + 1., 0);
        }
        assert_eq!(
            (e.perfect, e.great, e.good, e.ok, e.meh, e.miss),
            (1, 1, 1, 1, 1, 1)
        );
        assert_eq!((e.max_combo(), e.score()), (5, 176_180));
        assert!((e.accuracy() - 52.18579234972678).abs() < 1e-10);
        for (mods, perfect, great, score) in [
            (0, 19.5, 49.5, 1_000_000),
            (HR, 13.5, 35.5, 1_000_000),
            (EZ, 27.5, 68.5, 500_000),
            (DT, 29.5, 73.5, 1_000_000),
            (HT, 14.5, 36.5, 300_000),
        ] {
            let mut e = Engine::with_mods(&map(3, 4, TAP), mods).unwrap();
            assert_eq!((e.windows.perfect, e.windows.great), (perfect, great));
            e.input(1000., 1);
            assert_eq!(e.score(), score);
        }
    }

    #[test]
    fn drain_failure_and_no_fail() {
        let objects = (1..=30)
            .map(|i| format!("64,192,{},1,0", i * 500))
            .collect::<Vec<_>>()
            .join("\n");
        let bytes = map(3, 4, &objects);
        let mut e = Engine::new(&bytes).unwrap();
        e.advance(16000.);
        assert!(e.failed() && e.miss < 30);
        let mut e = Engine::with_mods(&bytes, NF).unwrap();
        e.advance(16000.);
        assert_eq!((e.failed(), e.miss, e.score()), (false, 30, 0));
    }
}
