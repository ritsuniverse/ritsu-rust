use super::*;

/// The perfect play is a property of the map, independent of any attempt.
/// Preserve JudgementProcessor.SimulateAutoplay's nested-object order and
/// floating-point addition order (the final score rounds ties to even).
#[derive(Default, Clone, Copy)]
pub(super) struct Maximum {
    combo_weight: f64,
    count: u64,
}

impl Maximum {
    pub fn from_checks(checks: &[Vec<(f64, [f32; 2])>]) -> Self {
        let mut maximum = Self::default();
        for points in checks {
            maximum.include(300);
            for j in 0..points.len() {
                maximum.include(if j + 1 == points.len() { 150 } else { 30 });
            }
        }
        maximum
    }

    fn include(&mut self, max: u32) {
        self.count += 1;
        self.combo_weight += max as f64 * (self.count as f64).sqrt();
    }
}

#[derive(Default)]
pub(super) struct Score {
    maximum: Maximum,
    combo_weight: f64,
    count: u64,
}

impl Score {
    pub fn new(maximum: Maximum) -> Self {
        Self {
            maximum,
            ..Self::default()
        }
    }

    pub fn apply(&mut self, stats: &mut Stats, value: u32, max: u32) {
        self.count += 1;
        stats.earned += value as u64;
        stats.possible += max as u64;
        if value > 0 {
            stats.combo += 1;
            stats.max_combo = stats.max_combo.max(stats.combo)
        } else {
            stats.combo = 0
        }
        self.combo_weight += max as f64 * (stats.combo as f64).sqrt();
        match (max, value) {
            (30, 0) => stats.tick_misses += 1,
            (30, _) => stats.tick_hits += 1,
            (150, 0) => stats.tail_misses += 1,
            (150, _) => stats.tail_hits += 1,
            (_, 300) => stats.n300 += 1,
            (_, 100) => stats.n100 += 1,
            (_, 50) => stats.n50 += 1,
            _ => stats.misses += 1,
        }
        self.update(stats);
    }
    pub fn update(&self, s: &mut Stats) {
        let a = if s.possible == 0 {
            1.
        } else {
            s.earned as f64 / s.possible as f64
        };
        let combo = self.combo_weight / self.maximum.combo_weight;
        let progress = self.count as f64 / self.maximum.count as f64;
        s.score = (500000. * a * combo + 500000. * a.powi(5) * progress + s.bonus as f64)
            .round_ties_even() as u64
    }
}

#[derive(Default)]
pub(super) struct Spins {
    signed: f32,
    peak: f32,
    complete: u32,
}
impl Spins {
    pub fn advance(&mut self, delta: f32) {
        self.signed += delta;
        self.peak = self.peak.max(self.signed.abs());
        if self.peak >= 360. {
            self.complete += 1;
            self.signed -= 360. * self.signed.signum();
            self.peak = self.signed.abs()
        }
    }
    pub fn progress(&self, required: u32) -> f32 {
        if required == 0 {
            1.
        } else {
            ((self.complete as f32 + self.peak / 360.) / required as f32).min(1.)
        }
    }
    pub fn bonus(&self, required: u32, cap: u32) -> u32 {
        let small = required + 2;
        self.complete.min(small) * 10 + self.complete.min(cap).saturating_sub(small) * 50
    }
}
pub(super) fn spins(od: f64, ms: f64) -> (u32, u32) {
    let range = |low: f64, mid: f64, high: f64| {
        let rpm = mid + (od - 5.) / 5. * if od <= 5. { mid - low } else { high - mid };
        (rpm * ms / 60000. + 0.0001) as u32
    };
    (range(90., 150., 225.), range(250., 380., 430.))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_share_only_the_perfect_play() {
        let check = (100., [0., 0.]);
        let maximum = Maximum::from_checks(&[vec![], vec![check, check, check], vec![]]);
        let values = [300, 300, 30, 30, 150, 300];
        assert_eq!(maximum.count, values.len() as u64);
        for (miss, expected_combo) in [(Some(2), 3), (None, 6), (Some(5), 0)] {
            let mut score = Score::new(maximum);
            let mut stats = Stats::default();
            for (i, max) in values.into_iter().enumerate() {
                score.apply(&mut stats, if Some(i) == miss { 0 } else { max }, max);
            }
            assert_eq!(stats.combo, expected_combo);
            assert_eq!(stats.score == 1_000_000, miss.is_none());
            assert_eq!(stats.tick_misses, if miss == Some(2) { 1 } else { 0 });
        }
    }
}
