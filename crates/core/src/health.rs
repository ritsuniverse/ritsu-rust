//! Standard No Mod health, based on osu!framework's DrainingHealthProcessor
//! and osu.Game.Rulesets.Osu's OsuHealthProcessor (ppy, MIT).
use super::{Kind, Object};

fn range(hp: f64, low: f64, mid: f64, high: f64) -> f64 {
    mid + (hp - 5.) / 5. * if hp < 5. { mid - low } else { high - mid }
}

pub struct Drain {
    pub rate: f64,
    hp: f64,
    start: f64,
    end: f64,
    breaks: Vec<(f64, f64)>,
    input_breaks: Vec<(f64, f64)>,
    /// As the beatmap says them.
    pub(crate) rests: Vec<(f64, f64)>,
    pub gains: Vec<Vec<f64>>,
}

impl Drain {
    // InputBlockingMod resets on the actual break, until the next hit window opens.
    pub(super) fn unrestricted(&self, ms: f64, window: f64) -> bool {
        if ms < self.start - window {
            return true;
        }
        let idx = self.input_breaks.partition_point(|&(start, _)| start <= ms);
        idx > 0 && ms < self.input_breaks[idx - 1].1 - window
    }
    /// A short transition at either end keeps the playfield readable when a break ends.
    pub fn break_progress(&self, ms: f64) -> f32 {
        let next = self.breaks.partition_point(|&(_, end)| end <= ms);
        self.breaks.get(next).map_or(0., |&(start, end)| {
            (((ms - start).min(end - ms)) / 400.).clamp(0., 1.) as f32
        })
    }
    /// Those of the beatmap, in order.
    pub fn breaks(&self) -> &[(f64, f64)] {
        &self.breaks
    }
    pub fn new(
        objects: &[Object],
        gains: Vec<Vec<f64>>,
        checks: &[Vec<(f64, [f32; 2])>],
        hp: f64,
        mut breaks: Vec<(f64, f64)>,
    ) -> Self {
        let start = objects[0].start;
        let end = objects.last().unwrap().end.max(start);
        breaks.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut previous = start;
        let mut index = 0;
        let mut events = Vec::new();
        let mut push = |ms: f64, gain: f64| {
            while index < breaks.len() && breaks[index].1 <= ms {
                previous = ms;
                index += 1
            }
            events.push((ms - previous, gain));
            previous = ms;
        };
        for (i, o) in objects.iter().enumerate() {
            push(
                if matches!(o.kind, Kind::Spinner) {
                    o.end
                } else {
                    o.start
                },
                0.03,
            );
            for (j, &(time, _)) in checks[i].iter().enumerate() {
                push(time, gains[i][j])
            }
            if matches!(o.kind, Kind::Slider { .. }) {
                push(o.end, 0.)
            }
        }
        let target = range(hp, 0.99, 0.9, 0.4);
        let mut rate = 0.;
        if events.len() > 1 {
            rate = 1.;
            for bit in 1..=31 {
                let (mut value, mut minimum) = (1.0_f64, 1.0_f64);
                for &(ms, gain) in &events {
                    value -= ms * rate;
                    minimum = minimum.min(value);
                    if minimum < 0. {
                        break;
                    }
                    value = (value + gain).min(1.);
                }
                if (minimum - target).abs() <= 0.01 {
                    break;
                }
                rate += 2f64.powi(-bit) * (minimum - target).signum();
            }
        }
        // Drain pauses for the full inter-object gap around a break.
        let mut intervals: Vec<(f64, f64)> = Vec::new();
        let mut input_breaks = Vec::new();
        let rests = breaks.clone();
        for (a, b) in breaks {
            let left = objects.partition_point(|o| o.start <= a);
            let from = objects[..left]
                .iter()
                .rev()
                .find(|o| o.end <= a)
                .map_or(start, |o| o.end);
            let right = objects.partition_point(|o| o.start < b);
            let to = objects.get(right).map_or(end, |o| o.start);
            input_breaks.push((a, to));
            if let Some(last) = intervals.last_mut().filter(|last| last.1 >= from) {
                last.1 = last.1.max(to);
            } else if to > from {
                intervals.push((from, to))
            }
        }
        Self {
            rate,
            hp,
            start,
            end,
            breaks: intervals,
            rests,
            input_breaks,
            gains,
        }
    }
    fn active_ms(&self, a: f64, b: f64) -> f64 {
        let from = a.max(self.start);
        let to = b.min(self.end);
        if to <= from {
            return 0.;
        }
        let idx = self.breaks.partition_point(|v| v.1 <= from);
        let mut ms = to - from;
        for &(left, right) in &self.breaks[idx..] {
            if left >= to {
                break;
            }
            ms -= to.min(right) - from.max(left)
        }
        ms.max(0.)
    }
}

pub struct Health {
    pub value: f64,
    pub failed: bool,
    quality: u8,
    lives_used: u8,
}
impl Default for Health {
    fn default() -> Self {
        Self {
            value: 1.,
            failed: false,
            quality: 2,
            lives_used: 0,
        }
    }
}
impl Health {
    /// Apply failure overrides immediately, before the next nested judgement.
    pub(super) fn check_mods(&mut self, bits: u32, value: u32, max: u32) {
        use ritsu_contracts::mods;
        if bits & mods::NF != 0 {
            self.failed = false;
        } else if (mods::selected(bits, mods::PF) && value != max)
            || (bits & mods::SD != 0 && value == 0 && max != 150)
        {
            // Default Sudden Death exempts slider tails. Perfect does not.
            self.failed = true;
        } else if self.failed && bits & mods::EZ != 0 && self.lives_used < 2 {
            self.lives_used += 1;
            self.value = 1.;
            self.failed = false;
        }
    }

    pub fn advance(&mut self, drain: &Drain, from: f64, to: f64) {
        self.value = (self.value - drain.active_ms(from, to) * drain.rate).max(0.);
    }
    pub fn recover(&mut self, amount: f64) {
        self.value = (self.value + amount).clamp(0., 1.)
    }
    fn apply(&mut self, amount: f64) {
        self.recover(amount);
        // The reference checks for failure after a non-bonus judgement.
        if self.value <= 1e-7 {
            self.failed = true
        }
    }
    pub fn head(&mut self, drain: &Drain, value: u32, new_combo: bool, last: bool) {
        if new_combo {
            self.quality = 2
        }
        let amount = match value {
            300 => 0.03,
            100 => {
                self.quality = self.quality.min(1);
                0.011
            }
            50 => {
                self.quality = 0;
                0.002
            }
            _ => {
                self.quality = 0;
                range(drain.hp, -0.03, -0.125, -0.2)
            }
        };
        self.apply(
            amount
                + if last && value > 0 {
                    self.combo_bonus()
                } else {
                    0.
                },
        );
    }
    pub fn tick(&mut self, drain: &Drain, gain: f64, hit: bool) {
        if hit {
            self.apply(gain)
        } else {
            self.quality = self.quality.min(1);
            self.apply(range(drain.hp, -0.02, -0.075, -0.14))
        }
    }
    pub fn combo_bonus(&self) -> f64 {
        [0.03, 0.05, 0.07][self.quality as usize]
    }
}

#[test]
fn failure_overrides_are_per_attempt() {
    use ritsu_contracts::mods::*;
    let mut health = Health::default();
    for _ in 0..2 {
        health.apply(-1.);
        health.check_mods(EZ, 0, 300);
        assert!(!health.failed);
        assert_eq!(health.value, 1.);
    }
    health.apply(-1.);
    health.check_mods(EZ, 0, 300);
    assert!(health.failed);
    health.check_mods(NF, 0, 300);
    assert!(!health.failed);
    let mut health = Health::default();
    health.check_mods(SD, 0, 150);
    assert!(!health.failed);
    health.check_mods(SD, 0, 30);
    assert!(health.failed);
    let mut health = Health::default();
    health.check_mods(PF, 0, 150);
    assert!(health.failed);
}
