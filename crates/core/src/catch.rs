//! Offline osu!catch simulation in original beatmap milliseconds.
//! Adapted from osu.Game.Rulesets.Catch (ppy Pty Ltd, MIT licence).
pub use rosu_pp::catch::{CatchItem as Item, CatchItemKind as Kind};
use rosu_pp::{
    any::DifficultyAttributes,
    catch::{gameplay_items, CatchDifficultyAttributes},
    model::{control_point::TimingPoint, hit_object::HitObjectKind, mode::GameMode},
    Beatmap, Difficulty, GameMods,
};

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
pub const MIRROR: u32 = 1 << 30;

pub fn score_multiplier(mods: u32, rate: f64) -> f64 {
    [
        (NF, 0.5),
        (EZ, 0.5),
        (HT, crate::score::native_speed_multiplier(rate)),
        (HR, 1.12),
        (DT | NC, crate::score::native_speed_multiplier(rate)),
        (HD, 1.06),
        (FL, 1.12),
    ]
    .into_iter()
    .filter_map(|(flag, x)| (mods & flag != 0).then_some(x))
    .product()
}
pub const SUPPORTED_MODS: u32 = NF | EZ | HD | HR | SD | DT | HT | NC | FL | PF | MIRROR;

pub fn validate_mods(mods: u32) -> Result<(), String> {
    if mods & !SUPPORTED_MODS != 0 {
        return Err("Unsupported Catch mods".into());
    }
    for (a, b) in [(EZ, HR), (NF, SD | PF), (HT, DT | NC)] {
        if mods & a != 0 && mods & b != 0 {
            return Err("Incompatible Catch mods".into());
        }
    }
    Ok(())
}

fn range(hp: f64, low: f64, mid: f64, high: f64) -> f64 {
    mid + (hp - 5.) / 5. * if hp < 5. { mid - low } else { high - mid }
}

fn weight(kind: Kind, combo: u32) -> f64 {
    let base = match kind {
        Kind::Fruit => 300.,
        Kind::Droplet => 100.,
        _ => 0.,
    };
    base * f64::from(combo.clamp(2, 200)).log(4.)
}

fn gain(kind: Kind) -> f64 {
    match kind {
        Kind::Fruit => 0.03,
        Kind::Droplet => 0.015,
        Kind::Tiny => 0.0015,
        Kind::Banana => 0.0025,
    }
}

/// LegacyDrainingHealthProcessor calibrates the drain against a perfect play.
/// Breaks suspend the entire inter-object interval. Precompute those intervals
/// once so the simulation and its calibration use the same event timeline.
#[derive(Debug)]
struct Drain {
    intervals: Vec<f64>,
    rate: f64,
    multiplier: f64,
    loss: f64,
}
impl Drain {
    fn new(map: &Beatmap, items: &[Item], hp: f64) -> Self {
        let mut previous = items[0].time;
        let mut breaks = map.breaks.iter().peekable();
        let intervals = items
            .iter()
            .map(|item| {
                while breaks.next_if(|b| b.end_time <= item.time).is_some() {
                    previous = item.time;
                }
                let delta = item.time - previous;
                previous = item.time;
                delta
            })
            .collect::<Vec<_>>();
        let mut rate = 0.00025;
        let mut multiplier = 1.;
        let minimum = range(hp, 0.975, 0.8, 0.3);
        let end = range(hp, 0.99, 0.9, 0.4);
        let recovery = range(hp, 0.04, 0.02, 0.);
        'calibrate: for _ in 0..1024 {
            let mut health = 1.;
            let mut uncapped = 1.;
            for (&dt, item) in intervals.iter().zip(items) {
                let decay = dt * rate;
                health -= decay;
                if health <= minimum {
                    rate *= 0.96;
                    continue 'calibrate;
                }
                let increase = multiplier * gain(item.kind);
                health = (health + increase).min(1.);
                uncapped = (uncapped - decay).max(0.) + increase;
            }
            if health < end {
                rate *= 0.94;
            } else if (uncapped - 1.) < recovery * items.len() as f64 {
                rate *= 0.96;
            } else {
                break;
            }
            multiplier *= 1.01;
        }
        Self {
            intervals,
            rate,
            multiplier,
            loss: range(hp, 0.03, 0.125, 0.2),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Hyper {
    target: f64,
    multiplier: f64,
    started: f64,
}

#[derive(Debug)]
pub struct Engine {
    pub skips: crate::Breaks,
    items: Vec<Item>,
    attrs: CatchDifficultyAttributes,
    mods: u32,
    pub rate: f64,
    next: usize,
    half_width: f64,
    preempt: f64,
    keys: [bool; 3],
    presses: [u32; 3],
    // Only commit movement at input or judgement boundaries. Extra render
    // frames must never change rounding at the edge of a fruit.
    anchor: f64,
    position: f64,
    now: f64,
    boost: Option<Hyper>,
    drain: Drain,
    health: f64,
    lives: u8,
    failed: bool,
    max_combo: u32,
    points: f64,
    possible: f64,
    pub stars: f64,
    pub combo: u32,
    pub fruits: u32,
    pub droplets: u32,
    pub tiny: u32,
    pub tiny_miss: u32,
    pub miss: u32,
    pub bananas: u32,
}

/// All the sliders and spinners of a beatmap together, in milliseconds. Far
/// beyond any marathon, and few enough droplets and bananas for the memory.
const LONGEST: f64 = 6. * 3_600_000.;
/// And the ticks of its sliders.
const MOST: f64 = 300_000.;

/// Whether the droplets and the bananas of a beatmap can be made. A slider that
/// repeats for days fills the memory, which ends the game.
pub fn within_reason(map: &Beatmap) -> bool {
    let mut ticks = 0.;
    let long = map.hit_objects.iter().map(|o| match &o.kind {
        HitObjectKind::Circle => 0.,
        HitObjectKind::Spinner(s) => s.duration,
        HitObjectKind::Hold(s) => s.duration,
        HitObjectKind::Slider(s) => {
            // Without a length, its points are further apart than its path is long.
            let points = s.control_points.windows(2);
            let path = || {
                points
                    .map(|p| f64::from((p[1].pos - p[0].pos).length()))
                    .sum()
            };
            let length = s.expected_dist.unwrap_or_else(path);
            let timing = map
                .timing_points
                .partition_point(|p| p.time <= o.start_time);
            let beat = map.timing_points.get(timing.saturating_sub(1));
            let beat = beat.map_or(TimingPoint::DEFAULT_BEAT_LEN, |p| p.beat_len);
            let speed = map
                .difficulty_points
                .partition_point(|p| p.time <= o.start_time)
                .checked_sub(1)
                .map_or(1., |i| map.difficulty_points[i].slider_velocity);
            let beats = length * s.span_count() as f64 / (100. * map.slider_multiplier * speed);
            ticks += (beats * map.slider_tick_rate).max(0.);
            beats * beat
        }
    });
    long.map(|ms| ms.max(0.)).sum::<f64>() <= LONGEST && ticks <= MOST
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
        let flags = mods & !MIRROR;
        let map = Beatmap::from_bytes(bytes).map_err(|e| e.to_string())?;
        if !within_reason(&map) {
            return Err("This beatmap has sliders or spinners that last for hours".into());
        }
        let map = map
            .convert(GameMode::Catch, &GameMods::from(flags))
            .map_err(|e| e.to_string())?;
        let difficulty = Difficulty::new().clock_rate(rate).mods(flags);
        let DifficultyAttributes::Catch(attrs) = difficulty
            .checked_calculate(&map)
            .map_err(|e| e.to_string())?
        else {
            return Err("Expected Catch difficulty".into());
        };
        let (items, half_width) = gameplay_items(&map, &difficulty, mods & MIRROR != 0);
        if items.is_empty() {
            return Err("Empty Catch map".into());
        }
        let settings = map.attributes().difficulty(&difficulty).build();
        let drain = Drain::new(&map, &items, f64::from(settings.hp()));
        let preempt = range(f64::from(settings.ar()), 1800., 1200., 450.)
            .trunc()
            .max(1.);
        let possible = items
            .iter()
            .filter(|i| matches!(i.kind, Kind::Fruit | Kind::Droplet))
            .enumerate()
            .map(|(index, i)| weight(i.kind, index as u32 + 1))
            .sum();
        Ok(Self {
            skips: crate::Breaks::new(
                map.breaks.iter().map(|b| (b.start_time, b.end_time)),
                items.iter().map(|i| (i.time, i.time)),
            ),
            items,
            stars: attrs.stars,
            attrs,
            mods,
            rate,
            next: 0,
            half_width,
            preempt,
            keys: [false; 3],
            presses: [0; 3],
            anchor: 0.,
            position: 256.,
            now: f64::NEG_INFINITY,
            boost: None,
            drain,
            health: 1.,
            lives: if mods & EZ != 0 { 2 } else { 0 },
            failed: false,
            max_combo: 0,
            points: 0.,
            possible,
            combo: 0,
            fruits: 0,
            droplets: 0,
            tiny: 0,
            tiny_miss: 0,
            miss: 0,
            bananas: 0,
        })
    }

    fn movement(&self, ms: f64) -> (f64, Option<Hyper>) {
        let dir = (self.keys[1] as i8 - self.keys[0] as i8) as f64;
        if dir == 0. {
            return (self.position, self.boost);
        }
        let distance = dir * (ms - self.anchor) * if self.dashing() { 1. } else { 0.5 };
        if let Some(boost) = self.boost {
            let to_target = boost.target - self.position;
            if to_target.signum() == dir && distance.abs() * boost.multiplier >= to_target.abs() {
                // Move normally during any time remaining after crossing the target.
                let x = boost.target + (distance - to_target / boost.multiplier);
                return (x.clamp(0., 512.), None);
            }
            return (
                (self.position + distance * boost.multiplier).clamp(0., 512.),
                self.boost,
            );
        }
        ((self.position + distance).clamp(0., 512.), None)
    }

    fn commit(&mut self, ms: f64) {
        (self.position, self.boost) = self.movement(ms);
        self.anchor = ms;
    }

    pub fn input(&mut self, ms: f64, key: u8, pressed: bool) {
        if !ms.is_finite() || ms < self.now || key > 2 {
            return;
        }
        self.advance(ms);
        if !self.failed && self.keys[key as usize] != pressed {
            self.commit(ms);
            self.keys[key as usize] = pressed;
            self.presses[key as usize] += u32::from(pressed);
        }
    }

    pub fn advance(&mut self, ms: f64) {
        if !ms.is_finite() || ms < self.now || self.failed {
            return;
        }
        while let Some(&item) = self.items.get(self.next).filter(|i| i.time <= ms) {
            self.commit(item.time);
            self.judge(item);
            if self.failed {
                return;
            }
        }
        self.now = ms;
    }

    /// Absolute catcher frames from legacy replays. Resolve intermediate items
    /// on the line segment, independently of the playback frame rate.
    pub fn replay_position(&mut self, ms: f64, x: f64) {
        if !ms.is_finite() || !x.is_finite() || ms < self.now || self.failed {
            return;
        }
        let x = x.clamp(0., 512.);
        let from = self.x();
        let start = self.now;
        while let Some(&item) = self.items.get(self.next).filter(|i| i.time <= ms) {
            self.position = if start.is_finite() && ms > start {
                from + (x - from) * ((item.time - start) / (ms - start))
            } else {
                x
            };
            self.anchor = item.time;
            self.judge(item);
            if self.failed {
                return;
            }
        }
        self.position = x;
        self.anchor = ms;
        self.now = ms;
    }

    fn judge(&mut self, item: Item) {
        self.now = item.time;
        self.health = (self.health - self.drain.rate * self.drain.intervals[self.next]).max(0.);
        self.next += 1;
        let hit = (self.position - item.x).abs() <= self.half_width;
        if hit {
            self.health = (self.health + self.drain.multiplier * gain(item.kind)).min(1.);
        }
        match item.kind {
            Kind::Banana => self.bananas += u32::from(hit),
            Kind::Tiny if hit => self.tiny += 1,
            Kind::Tiny => {
                self.tiny_miss += 1;
                self.failed = self.mods & PF != 0;
                return;
            }
            Kind::Fruit | Kind::Droplet if hit => {
                if item.kind == Kind::Fruit {
                    self.fruits += 1;
                } else {
                    self.droplets += 1;
                }
                self.combo += 1;
                self.max_combo = self.max_combo.max(self.combo);
                self.points += weight(item.kind, self.combo);
            }
            _ => {
                self.miss += 1;
                self.combo = 0;
                self.health = (self.health - self.drain.loss).max(0.);
                self.failed = self.mods & (SD | PF) != 0;
            }
        }
        if item.kind != Kind::Tiny && !self.boost.is_some_and(|b| b.started == item.time) {
            self.boost = None;
            if hit && item.hyper {
                if let Some(target) = self.items[self.next..]
                    .iter()
                    .find(|i| matches!(i.kind, Kind::Fruit | Kind::Droplet))
                {
                    let multiplier = (target.x - self.position).abs()
                        / (target.time - item.time - 1000. / 60.).max(1.);
                    if multiplier > 1. {
                        self.boost = Some(Hyper {
                            target: target.x,
                            multiplier,
                            started: item.time,
                        });
                    }
                }
            }
        }
        if !self.failed && self.health <= 0. && self.mods & NF == 0 {
            if self.lives > 0 {
                self.lives -= 1;
                self.health = 1.;
            } else {
                self.failed = true;
            }
        }
    }

    pub fn x(&self) -> f64 {
        self.movement(self.now).0
    }
    pub fn hyper(&self) -> bool {
        self.movement(self.now).1.is_some()
    }
    pub fn dashing(&self) -> bool {
        self.keys[2]
    }
    pub fn half_width(&self) -> f64 {
        self.half_width
    }
    pub fn preempt(&self) -> f64 {
        self.preempt
    }
    pub fn items(&self) -> &[Item] {
        &self.items
    }
    pub fn visible(&self, ms: f64) -> &[Item] {
        let remaining = &self.items[self.next..];
        &remaining[..remaining.partition_point(|i| i.time <= ms + self.preempt)]
    }
    pub fn first_hit(&self) -> f64 {
        self.items.first().map_or(0., |n| n.time)
    }
    pub fn end(&self) -> f64 {
        self.items.last().unwrap().time
    }
    pub fn presses(&self) -> [u32; 3] {
        self.presses
    }
    pub fn pressed_keys(&self) -> [bool; 3] {
        self.keys
    }
    pub fn finished(&self, ms: f64) -> bool {
        self.failed || (self.next == self.items.len() && ms >= self.end())
    }
    pub fn failed(&self) -> bool {
        self.failed
    }
    pub fn max_combo(&self) -> u32 {
        self.max_combo
    }
    pub fn health(&self) -> f64 {
        if self.next == 0
            || self.failed
            || self.next == self.items.len()
            || self.drain.intervals[self.next] == 0.
        {
            return self.health;
        }
        (self.health - self.drain.rate * (self.now - self.items[self.next - 1].time)).max(0.)
    }
    pub fn accuracy(&self) -> f64 {
        let hits = self.fruits + self.droplets + self.tiny;
        let total = hits + self.miss + self.tiny_miss;
        if total == 0 {
            100.
        } else {
            100. * f64::from(hits) / f64::from(total)
        }
    }
    pub fn score(&self) -> u32 {
        let tiny = self.attrs.n_tiny_droplets;
        let share = 400_000. / f64::from((self.attrs.n_fruits + tiny).max(1));
        let base = (1_000_000. - share * f64::from(tiny)) * self.points / self.possible.max(1.)
            + share * f64::from(self.tiny)
            + 200. * f64::from(self.bananas);
        let multiplier = score_multiplier(self.mods, self.rate);
        (base.round_ties_even() * multiplier).round_ties_even() as u32
    }
    pub fn pp(&self) -> Option<f64> {
        if self.failed || self.next != self.items.len() || self.attrs.max_combo() == 0 {
            return None;
        }
        let pp = self
            .attrs
            .clone()
            .performance()
            .mods(self.mods & !MIRROR)
            .clock_rate(self.rate)
            .combo(self.max_combo)
            .fruits(self.fruits)
            .droplets(self.droplets)
            .tiny_droplets(self.tiny)
            .tiny_droplet_misses(self.tiny_miss)
            .misses(self.miss)
            .calculate()
            .ok()?
            .pp;
        pp.is_finite().then_some(pp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const STREAM: &str = "64,96,1000,2,0,L|344:96,1,280\n256,96,2500,8,0,2900";
    fn map(mode: u8, objects: &str, mods: u32) -> Result<Engine, String> {
        Engine::with_mods(format!("osu file format v14\n[General]\nMode:{mode}\n[Difficulty]\nHPDrainRate:5\nCircleSize:5\nApproachRate:5\nOverallDifficulty:5\nSliderMultiplier:1.4\nSliderTickRate:1\n[TimingPoints]\n0,500,4,2,1,50,1,0\n[HitObjects]\n{objects}\n").as_bytes(),mods)
    }
    #[test]
    fn objects_that_last_for_days_are_refused_before_they_fill_the_memory() {
        let slider = |slides: u32| format!("64,96,1000,2,0,L|344:96,{slides},100");
        for objects in [
            "256,96,2500,12,0,2000000000".to_owned(),
            [slider(9000), slider(9000), slider(9000), slider(9000)]
                .join("\n")
                .replace(",100", ",1000"),
        ] {
            for mode in [0, 2] {
                assert!(map(mode, &objects, 0).is_err(), "{objects}");
            }
        }
        // An hour of bananas is only a strange idea.
        assert!(map(0, "256,96,2500,12,0,3602500", 0).is_ok());
        assert!(map(0, &slider(500), 0).is_ok());
    }
    #[test]
    fn native_and_standard_share_the_full_stream() {
        let mut e = map(2, STREAM, 0).unwrap();
        let converted = map(0, STREAM, 0).unwrap();
        assert_eq!(e.items(), converted.items());
        assert_eq!(e.preempt(), 1200.);
        assert_eq!(e.visible(-201.).len(), 0);
        assert_eq!(e.visible(-200.).len(), 1);
        assert_eq!(e.attrs.max_combo(), 3);
        assert_eq!(e.attrs.n_tiny_droplets, 14);
        assert_eq!(e.items()[1].time, 1062.5);
        assert!((61.5..=101.5).contains(&e.items()[1].x));
        assert_eq!(e.items()[8].kind, Kind::Droplet);
        assert_eq!(e.items()[8].x, 204.);
        assert_eq!(e.items()[17].time, 2500.);
        assert_eq!(e.end(), 2900.);
        assert_eq!(e.pp(), None);
        for item in e.items().to_vec() {
            e.replay_position(item.time, item.x);
        }
        assert_eq!((e.fruits, e.droplets, e.tiny, e.bananas), (2, 1, 14, 5));
        assert_eq!(e.max_combo(), 3);
        assert_eq!(e.accuracy(), 100.);
        assert_eq!(e.score(), 1_001_000);
        assert!(e.pp().unwrap().is_finite());
        assert!(e.finished(e.end()));
    }
    #[test]
    fn dash_and_hyper_crossing_are_independent_of_frame_count() {
        let mut results = Vec::new();
        for render in [false, true] {
            let mut e = map(2, "256,96,1000,1,0\n500,96,1100,1,0\n256,96,1500,1,0", 0).unwrap();
            assert!(e.items()[0].hyper);
            e.input(1000., 1, true);
            e.input(1000., 2, true);
            assert!(e.hyper());
            if render {
                for i in 1..1000 {
                    e.advance(1000. + f64::from(i) / 10.);
                }
            }
            e.input(1100., 1, false);
            assert_eq!(e.x(), 512.);
            assert!(!e.hyper());
            e.input(1200., 0, true);
            e.input(1456., 0, false);
            e.advance(1550.);
            assert_eq!(e.x(), 256.);
            assert_eq!(e.combo, 3);
            results.push((e.score(), e.health(), e.pp()));
        }
        assert_eq!(results[0], results[1]);
    }
    #[test]
    fn walk_opposing_keys_and_replay_interpolation() {
        let mut e = map(2, "206,96,100,1,0\n206,96,200,1,0", 0).unwrap();
        e.input(0., 0, true);
        e.input(100., 1, true);
        e.advance(200.);
        assert_eq!((e.combo, e.x()), (2, 206.));
        let mut e = map(2, "256,96,100,1,0\n512,96,200,1,0", 0).unwrap();
        e.replay_position(0., 0.);
        e.replay_position(200., 512.);
        assert_eq!(e.combo, 2);
    }
    #[test]
    fn tiny_miss_only_breaks_perfect() {
        for flags in [0, SD, PF] {
            let mut e = map(2, STREAM, flags).unwrap();
            e.replay_position(1000., 64.);
            e.replay_position(1062.5, 512.);
            assert_eq!(e.tiny_miss, 1);
            assert_eq!(e.combo, 1);
            assert_eq!(e.accuracy(), 50.);
            assert_eq!(e.failed(), flags == PF);
        }
    }
    #[test]
    fn mods_and_invalid_maps() {
        for flags in [EZ | HR, NF | SD, NF | PF, HT | NC, 128] {
            assert!(validate_mods(flags).is_err());
        }
        for mode in [1, 3] {
            assert!(map(mode, STREAM, 0).is_err());
        }
        assert!(map(2, "", 0).is_err());
        let normal = map(2, STREAM, 0).unwrap();
        let mirror = map(2, STREAM, MIRROR).unwrap();
        for (a, b) in normal.items().iter().zip(mirror.items()) {
            assert!((a.x + b.x - 512.).abs() < 0.0001);
        }
        assert!(map(2, STREAM, EZ).unwrap().half_width() > normal.half_width());
        assert!(map(2, STREAM, HR).unwrap().half_width() < normal.half_width());
        assert_eq!(map(2, STREAM, DT).unwrap().preempt(), normal.preempt());
        let mut sd = map(2, STREAM, SD).unwrap();
        sd.advance(2000.);
        assert!(sd.failed());
        assert_eq!(sd.miss, 1);
    }
    #[test]
    fn no_fail_and_extra_lives() {
        let objects = (0..60)
            .map(|i| format!("0,96,{},1,0", i * 500))
            .collect::<Vec<_>>()
            .join("\n");
        for flags in [0, NF, EZ] {
            let mut e = map(2, &objects, flags).unwrap();
            e.advance(30000.);
            assert_eq!(e.failed(), flags != NF);
            if flags == NF {
                assert_eq!(e.miss, 60);
            }
            if flags == EZ {
                assert_eq!(e.lives, 0);
            }
        }
    }
}
