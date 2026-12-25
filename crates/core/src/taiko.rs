//! Pure Taiko simulation in original beatmap milliseconds.
//! Judgements, health and scoring adapted from osu.Game.Rulesets.Taiko
//! (Copyright (c) ppy Pty Ltd, MIT licence).
use rosu_pp::{
    any::DifficultyAttributes,
    model::{
        control_point::TimingPoint,
        hit_object::{HitObjectKind, HitSoundType, Slider},
        mode::GameMode,
    },
    taiko::{TaikoDifficultyAttributes, TaikoPerformance},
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
/// Local extension. Strip before passing legacy flags to rosu-pp.
pub const SWAP: u32 = 1 << 31;
pub const SUPPORTED_MODS: u32 = NF | EZ | HD | HR | SD | DT | HT | NC | FL | PF | SWAP;

pub fn validate_mods(mods: u32) -> Result<(), String> {
    if mods & !SUPPORTED_MODS != 0 {
        return Err("Unsupported Taiko mods".into());
    }
    for (a, b) in [(EZ, HR), (NF, SD | PF), (HT, DT | NC)] {
        if mods & a != 0 && mods & b != 0 {
            return Err("Incompatible Taiko mods".into());
        }
    }
    Ok(())
}

pub fn score_multiplier(mods: u32, rate: f64) -> f64 {
    [
        (NF, 0.5),
        (EZ, 0.5),
        (HT, crate::score::native_speed_multiplier(rate)),
        (HR, 1.06),
        (DT | NC, crate::score::native_speed_multiplier(rate)),
        (HD, 1.06),
        (FL, 1.12),
    ]
    .into_iter()
    .filter_map(|(flag, value)| (mods & flag != 0).then_some(value))
    .product()
}

fn combo_weight(combo: u32) -> f64 {
    f64::from(combo.clamp(2, 400)).log(4.)
}

fn range(d: f64, easy: f64, normal: f64, hard: f64) -> f64 {
    normal + (d - 5.) / 5. * if d < 5. { normal - easy } else { hard - normal }
}

#[derive(Debug)]
struct Note {
    time: f64,
    rim: bool,
    strong: bool,
}

#[derive(Debug)]
struct Bonus {
    start: f64,
    end: f64,
    swell: bool,
    strong: bool,
    spacing: f64,
    last_tick: Option<f64>,
    last_rim: Option<bool>,
    remaining: u32,
}

#[derive(Debug)]
pub struct Engine {
    pub skips: crate::Breaks,
    notes: Vec<Note>,
    next: usize,
    bonuses: Vec<Bonus>,
    next_bonus: usize,
    last_press: Option<f64>,
    second_hand: Option<(f64, u8)>,
    attrs: TaikoDifficultyAttributes,
    mods: u32,
    pub rate: f64,
    miss_window: f64,
    health: f64,
    gain: f64,
    loss: f64,
    failed: bool,
    max_combo: u32,
    combo_points: f64,
    max_points: f64,
    bonus_points: f64,
    great_window: f64,
    ok_window: f64,
    end: f64,
    pub stars: f64,
    pub combo: u32,
    pub great: u32,
    pub ok: u32,
    pub miss: u32,
    pub strong_hits: u32,
    pub bonus_hits: u32,
}

fn beat_length(map: &Beatmap, start: f64) -> f64 {
    let timing = map.timing_points.partition_point(|p| p.time <= start);
    map.timing_points
        .get(timing.saturating_sub(1))
        .map_or(TimingPoint::DEFAULT_BEAT_LEN, |p| p.beat_len)
}
fn roll_duration(map: &Beatmap, start: f64, slider: &Slider) -> f64 {
    let beat = beat_length(map, start);
    let velocity = map
        .difficulty_points
        .partition_point(|p| p.time <= start)
        .checked_sub(1)
        .map_or(1., |i| map.difficulty_points[i].slider_velocity);
    slider.expected_dist.unwrap_or_default() * slider.span_count() as f64 * beat
        / (100. * map.slider_multiplier * velocity)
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
        let map = map
            .convert(GameMode::Taiko, &GameMods::from(mods & !SWAP))
            .map_err(|e| e.to_string())?;
        let DifficultyAttributes::Taiko(attrs) = Difficulty::new()
            .clock_rate(rate)
            .mods(mods & !SWAP)
            .checked_calculate(&map)
            .map_err(|e| e.to_string())?
        else {
            return Err("Expected Taiko difficulty".into());
        };

        let adjust = |v: f32| {
            f64::from(if mods & EZ != 0 {
                v * 0.5
            } else if mods & HR != 0 {
                (v * 1.4).min(10.)
            } else {
                v
            })
        };
        let od = adjust(map.od);
        let hp = adjust(map.hp);
        // rosu-pp attributes include clock rate. Input timestamps already include it.
        let great_window = range(od, 50., 35., 20.).floor() - 0.5;
        let ok_window = range(od, 120., 80., 50.).floor() - 0.5;
        let miss_window = range(od, 135., 95., 70.).floor() - 0.5;
        let mut notes = Vec::new();
        let mut bonuses = Vec::new();
        let mut end = f64::NEG_INFINITY;
        for (obj, sound) in map.hit_objects.iter().zip(&map.hit_sounds) {
            let time = obj.start_time;
            let duration = match &obj.kind {
                HitObjectKind::Circle => {
                    notes.push(Note {
                        time,
                        rim: sound.has_flag(HitSoundType::WHISTLE | HitSoundType::CLAP)
                            ^ (mods & SWAP != 0),
                        strong: sound.has_flag(HitSoundType::FINISH),
                    });
                    end = end.max(time + ok_window);
                    continue;
                }
                HitObjectKind::Slider(s) => roll_duration(&map, time, s),
                HitObjectKind::Spinner(s) => s.duration,
                HitObjectKind::Hold(s) => s.duration,
            };
            if duration > 0. && duration.is_finite() {
                bonuses.push(Bonus {
                    start: time,
                    end: time + duration,
                    swell: !obj.is_slider(),
                    last_rim: None,
                    remaining: (duration / 1000. * range(f64::from(map.od), 3., 5., 7.5) * 1.65)
                        .max(1.) as u32,
                    spacing: beat_length(&map, time)
                        / if map.slider_tick_rate == 3. { 3. } else { 4. },
                    last_tick: None,
                    strong: sound.has_flag(HitSoundType::FINISH),
                });
                end = end.max(time + duration);
            }
        }
        if notes.is_empty() && bonuses.is_empty() {
            return Err("No playable Taiko objects".into());
        }
        Ok(Self {
            skips: crate::Breaks::new(
                map.breaks.iter().map(|b| (b.start_time, b.end_time)),
                notes
                    .iter()
                    .map(|n| (n.time, n.time))
                    .chain(bonuses.iter().map(|b| (b.start, b.end))),
            ),
            gain: 1. / (3. * notes.len().max(1) as f64 * range(hp, 0.5, 0.75, 0.98)),
            loss: range(hp, 0.0018, 0.0075, 0.012),
            health: if notes.is_empty() { 1. } else { 0. },
            max_points: (1..=notes.len() as u32)
                .map(|c| 300. * combo_weight(c))
                .sum(),
            combo_points: 0.,
            bonus_points: 0.,
            failed: false,
            max_combo: 0,
            mods,
            rate,
            miss_window,
            notes,
            next: 0,
            bonuses,
            next_bonus: 0,
            last_press: None,
            second_hand: None,
            great_window,
            ok_window,
            end,
            stars: attrs.stars,
            attrs,
            combo: 0,
            great: 0,
            ok: 0,
            miss: 0,
            strong_hits: 0,
            bonus_hits: 0,
        })
    }

    fn miss_note(&mut self) {
        self.next += 1;
        self.combo = 0;
        self.miss += 1;
        self.health = (self.health - self.loss).max(0.);
        self.failed = self.mods & (SD | PF) != 0;
    }

    pub fn advance(&mut self, ms: f64) {
        if !ms.is_finite() || self.failed {
            return;
        }
        loop {
            let note_end = self
                .notes
                .get(self.next)
                .map_or(f64::INFINITY, |n| n.time + self.ok_window);
            let bonus_end = self
                .bonuses
                .get(self.next_bonus)
                .map_or(f64::INFINITY, |b| b.end);
            if ms <= note_end.min(bonus_end) {
                break;
            }
            if note_end <= bonus_end {
                self.miss_note();
                if self.failed {
                    return;
                }
            } else {
                let b = &self.bonuses[self.next_bonus];
                if b.swell && b.remaining > 0 {
                    self.health = (self.health - 0.65 * self.loss).max(0.);
                }
                self.next_bonus += 1;
            }
        }
        if ms > self.end && self.mods & NF == 0 && self.health < 0.5 {
            self.failed = true;
        }
    }

    pub fn release(&mut self, key: u8) {
        if self.second_hand.is_some_and(|(_, other)| key == 3 - other) {
            self.second_hand = None;
        }
    }

    pub fn hit(&mut self, ms: f64, key: u8) {
        if key > 3 || !ms.is_finite() {
            return;
        }
        self.advance(ms);
        if self.failed {
            return;
        }
        let rim = matches!(key, 0 | 3);
        if self
            .second_hand
            .is_some_and(|(first, other)| key == other && (0.0..=30.0).contains(&(ms - first)))
        {
            self.second_hand = None;
            self.strong_hits += 1;
            self.bonus_points += 350.;
            return;
        }
        // A simultaneous second press may complete a strong hit, but must
        // never consume the next regular note.
        if self.last_press == Some(ms) {
            return;
        }
        if let Some(note) = self
            .notes
            .get(self.next)
            .filter(|n| ms >= n.time - self.miss_window)
        {
            self.second_hand = None;
            self.last_press = Some(ms);
            if rim != note.rim || ms < note.time - self.ok_window {
                self.miss_note();
                return;
            }
            self.next += 1;
            self.combo += 1;
            self.max_combo = self.max_combo.max(self.combo);
            let (points, hp) = if (ms - note.time).abs() <= self.great_window {
                self.great += 1;
                (300., 3.)
            } else {
                self.ok += 1;
                self.failed = self.mods & PF != 0;
                (150., 1.1)
            };
            self.health = (self.health + hp * self.gain).min(1.);
            self.combo_points += points * combo_weight(self.combo);
            if note.strong {
                self.end = self.end.max(ms + 30.);
                self.second_hand = Some((ms, 3 - key));
            }
        } else if let Some(b) = self.bonuses.get_mut(self.next_bonus) {
            if b.swell {
                if ms < b.start
                    || b.remaining == 0
                    || b.last_rim == Some(rim)
                    || b.last_tick == Some(ms)
                {
                    return;
                }
                b.last_tick = Some(ms);
                b.last_rim = Some(rim);
                b.remaining -= 1;
                if b.remaining == 0 {
                    self.bonus_points += 50.;
                }
            } else {
                // At most one award per tick, without expanding long rolls into objects.
                let tick = ((ms - b.start) / b.spacing).round().max(0.);
                let time = b.start + tick * b.spacing;
                if (time - ms).abs() > b.spacing / 2.
                    || time >= b.end + b.spacing / 2.
                    || b.last_tick.is_some_and(|prev| prev >= tick)
                {
                    return;
                }
                b.last_tick = Some(tick);
                self.bonus_points += if b.strong { 160. } else { 10. };
            }
            self.bonus_hits += 1;
        }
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
    pub fn score(&self) -> u32 {
        let (combo, progress) = if self.notes.is_empty() {
            (1., 1.)
        } else {
            (
                self.combo_points / self.max_points,
                self.next as f64 / self.notes.len() as f64,
            )
        };
        let base = 250_000. * combo
            + 750_000. * (self.accuracy() / 100.).powf(3.6) * progress
            + self.bonus_points;
        (base.round_ties_even() * score_multiplier(self.mods, self.rate)).round_ties_even() as u32
    }

    /// Full-map local estimate only. A partial play has no final PP.
    pub fn pp(&self) -> Option<f64> {
        if self.failed || self.next != self.notes.len() || self.notes.is_empty() {
            return None;
        }
        let pp = TaikoPerformance::new(self.attrs.clone())
            .mods(self.mods & !SWAP)
            .clock_rate(self.rate)
            .combo(self.max_combo)
            .n300(self.great)
            .n100(self.ok)
            .misses(self.miss)
            .calculate()
            .ok()?
            .pp;
        pp.is_finite().then_some(pp)
    }

    pub fn first_hit(&self) -> f64 {
        self.notes
            .first()
            .map(|n| n.time)
            .into_iter()
            .chain(self.bonuses.first().map(|n| n.start))
            .reduce(f64::min)
            .unwrap_or_default()
    }
    pub fn end(&self) -> f64 {
        self.end
    }
    pub fn finished(&self, ms: f64) -> bool {
        self.failed || (ms > self.end && self.next == self.notes.len())
    }

    pub fn accuracy(&self) -> f64 {
        let total = self.great + self.ok + self.miss;
        if total == 0 {
            100.
        } else {
            (100. * f64::from(self.great) + 50. * f64::from(self.ok)) / f64::from(total)
        }
    }

    pub fn visible(&self, ms: f64) -> impl Iterator<Item = (f64, bool, bool)> + '_ {
        self.notes[self.next..]
            .iter()
            .take_while(move |n| n.time <= ms + if self.mods & EZ != 0 { 2500. } else { 2000. })
            .map(|n| (n.time, n.rim, n.strong))
    }

    pub fn bonuses(&self, ms: f64) -> impl Iterator<Item = (f64, f64, bool)> + '_ {
        self.bonuses[self.next_bonus..]
            .iter()
            .take_while(move |b| b.start <= ms + if self.mods & EZ != 0 { 2500. } else { 2000. })
            .filter(move |b| b.end >= ms)
            .map(|b| (b.start, b.end, b.swell))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(mode: u8, objects: &str) -> Result<Engine, String> {
        Engine::new(format!("osu file format v14\n[General]\nMode:{mode}\n[Difficulty]\nOverallDifficulty:5\nSliderMultiplier:1.4\nSliderTickRate:1\n[TimingPoints]\n0,500,4,2,1,50,1,0\n[HitObjects]\n{objects}\n").as_bytes())
    }

    #[test]
    fn native_colours_windows_and_strong_hits() {
        let mut e = map(
            1,
            "64,96,1000,1,4\n64,96,1500,1,2\n64,96,2000,1,8\n64,96,2500,1,0",
        )
        .unwrap();
        assert_eq!(
            e.visible(0.).collect::<Vec<_>>(),
            vec![
                (1000., false, true),
                (1500., true, false),
                (2000., true, false)
            ]
        );
        e.hit(800., 1);
        e.hit(1000., 1);
        e.hit(1030., 2);
        e.hit(1500. + (e.great_window + e.ok_window) / 2., 3);
        assert_eq!((e.strong_hits, e.great, e.ok, e.combo), (1, 1, 1, 2));
        e.hit(2000., 2);
        assert_eq!((e.miss, e.combo), (1, 0));
        e.advance(3000.);
        e.advance(4000.);
        assert_eq!(e.miss, 2);
        assert_eq!(e.accuracy(), 37.5);
        assert!(e.finished(4000.));
    }

    #[test]
    fn standard_conversion_and_invalid_modes() {
        let mut e = map(0, "64,96,1000,2,0,L|204:96,1,140").unwrap();
        assert!(e.stars.is_finite());
        assert_eq!(e.visible(0.).count(), 2);
        e.hit(1000., 1);
        assert_eq!(e.great, 1);
        assert!(map(3, "64,96,1000,1,0").is_err());
        assert!(map(1, "").is_err());
    }

    #[test]
    fn rolls_and_alternating_swells_preserve_accuracy() {
        let mut e = map(
            1,
            "64,96,500,1,0\n64,96,1000,2,0,L|344:96,2,280\n64,96,3500,8,0,4500",
        )
        .unwrap();
        e.hit(500., 2);
        assert_eq!(
            e.bonuses(1500.).collect::<Vec<_>>(),
            vec![(1000., 3000., false), (3500., 4500., true)]
        );
        e.hit(1100., 0);
        e.hit(1200., 0);
        e.hit(3600., 0);
        e.hit(3700., 3);
        e.hit(3800., 1);
        assert_eq!((e.combo, e.bonus_hits, e.accuracy()), (1, 4, 100.));
        assert!(!e.finished(4200.));
        assert!(e.finished(4501.));
    }

    #[test]
    fn simultaneous_second_hand_does_not_consume_next_note() {
        let mut e = map(1, "64,96,1000,1,0\n64,96,1070,1,4").unwrap();
        e.hit(1000., 1);
        e.hit(1000., 2);
        assert_eq!((e.great, e.miss), (1, 0));
        e.hit(1140., 2);
        assert!(!e.finished(1150.));
        e.hit(1170., 1);
        assert_eq!(e.strong_hits, 1);
        assert!(e.finished(1171.));
    }

    fn variant(mods: u32) -> Engine {
        Engine::with_mods(b"osu file format v14\n[General]\nMode:1\n[Difficulty]\nOverallDifficulty:5\nHPDrainRate:5\n[HitObjects]\n64,96,1000,1,0\n64,96,1500,1,2\n64,96,2000,1,4\n",mods).unwrap()
    }

    #[test]
    fn original_clock_and_early_miss() {
        for flag in [0, DT, DT | NC, HT] {
            let mut e = variant(flag);
            e.hit(965.5, 1);
            e.hit(1535., 0);
            e.hit(1905., 1);
            assert_eq!((e.great, e.ok, e.miss), (1, 1, 0));
            e.hit(1905.5, 1);
            assert_eq!((e.miss, e.max_combo()), (1, 2));
        }
        assert_eq!(variant(HR).great_window, 28.5);
        assert_eq!(variant(EZ).great_window, 41.5);
    }

    #[test]
    fn full_play_score_and_swap() {
        for (flag, total) in [
            (0, 1_000_000),
            (SWAP, 1_000_000),
            (HD | HR, 1_123_600),
            (HT, 300_000),
            (NF, 500_000),
            (DT | NC, 1_100_000),
        ] {
            let mut e = variant(flag);
            assert!(e.pp().is_none());
            let centre = if flag == SWAP { 0 } else { 1 };
            e.hit(1000., centre);
            e.hit(1500., 1 - centre);
            e.hit(2000., centre);
            assert_eq!(e.score(), total);
            assert!(e.pp().is_some());
            e.release(centre);
            e.hit(2010., 3 - centre);
            assert_eq!(e.strong_hits, 0);
        }
    }

    #[test]
    fn fail_conditions_and_conflicts() {
        for mods in [NF | PF, SD | NF, EZ | HR, NC | HT, 128] {
            assert!(validate_mods(mods).is_err());
        }
        let mut e = variant(SD);
        e.hit(1000., 0);
        assert!(e.failed());
        let mut e = variant(PF);
        e.hit(1040., 1);
        assert!(e.failed());
        for flag in [0, NF] {
            let mut e = variant(flag);
            e.advance(1600.);
            assert!(!e.failed());
            e.advance(2200.);
            assert_eq!(e.failed(), flag == 0);
            assert_eq!(e.health(), 0.);
        }
    }

    #[test]
    fn bonus_score_caps_roll_ticks_and_swell() {
        let mut e = map(
            1,
            "64,96,500,1,4\n64,96,1000,2,0,L|344:96,1,280\n64,96,2500,8,0,3500",
        )
        .unwrap();
        e.hit(500., 1);
        e.hit(530., 2);
        e.hit(1000., 1);
        e.hit(1010., 2);
        assert_eq!(e.score(), 1_000_360);
        for i in 0..10 {
            e.hit(2500. + 100. * f64::from(i), i % 2);
        }
        assert_eq!(e.score(), 1_000_410);
        assert_eq!(e.bonus_hits, 9);
    }
}
