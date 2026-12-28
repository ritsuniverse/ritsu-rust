use crate::util::difficulty::logistic;
use std::sync::OnceLock;

pub fn difficulty_to_performance(difficulty: f64) -> f64 {
    4.0 * difficulty.powf(3.0)
}

/// Input contains the positive, transformed note difficulties. The divisor is
/// local to this evaluation so gradual calculations never accumulate weights.
pub fn harmonic(values: &mut [f64], scale: f64) -> (f64, f64) {
    static DEFAULT: OnceLock<Vec<f64>> = OnceLock::new();
    static SPEED: OnceLock<Vec<f64>> = OnceLock::new();
    let weight = |rank: usize| {
        let harmonic = scale / (1.0 + rank as f64);
        (1.0 + harmonic) / ((rank as f64).powf(0.9) + 1.0 + harmonic)
    };
    let table = match scale {
        1.0 => Some(&DEFAULT),
        20.0 => Some(&SPEED),
        _ => None,
    };
    let cached = table.map_or(&[][..], |t| {
        t.get_or_init(|| (0..8192).map(weight).collect()).as_slice()
    });
    values.sort_unstable_by(f64::total_cmp);
    let mut difficulty = 0.0;
    let mut weight_sum = 0.0;
    for (rank, value) in values.iter().rev().enumerate() {
        let w = cached.get(rank).copied().unwrap_or_else(|| weight(rank));
        difficulty += value * w;
        weight_sum += w;
    }
    (difficulty, weight_sum)
}

pub fn top_count(strains: &[f64], top: f64) -> f64 {
    if top == 0.0 {
        return 0.0;
    }
    strains
        .iter()
        .map(|s| logistic(s / top, 0.88, 10.0, Some(1.1)))
        .sum()
}

pub fn relevant_count(strains: &[f64]) -> f64 {
    let max = strains.iter().copied().fold(0.0, f64::max);
    if max == 0.0 {
        return 0.0;
    }
    strains
        .iter()
        .map(|s| (1.0 + (-(s / max * 12.0 - 6.0)).exp()).recip())
        .sum()
}

/// Fixed-width samples for the public strains plot only. These sections
/// are independent of both harmonic ranking and variable aim peaks.
#[derive(Clone, Default)]
pub struct Samples {
    end: f64,
    peaks: Vec<f64>,
}

impl Samples {
    pub fn push(&mut self, time: f64, value: f64) {
        if self.peaks.is_empty() {
            self.end = (time / 400.0).ceil() * 400.0;
            self.peaks.push(0.0);
        }
        while time > self.end {
            self.peaks.push(0.0);
            self.end += 400.0;
        }
        if let Some(last) = self.peaks.last_mut() {
            *last = last.max(value);
        }
    }
    pub fn into_peaks(self) -> Vec<f64> {
        self.peaks
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn harmonic_weights_are_local_to_each_evaluation() {
        let mut values = [2.0, 4.0, 3.0];
        let expected = 4.0
            + 3.0 * 11.0 / 12.0
            + 2.0 * (1.0 + 20.0 / 3.0) / (2.0_f64.powf(0.9) + 1.0 + 20.0 / 3.0);
        let first = harmonic(&mut values, 20.0);
        assert!((first.0 - expected).abs() < 1e-12);
        assert_eq!(first, harmonic(&mut values, 20.0));
        assert_eq!(harmonic(&mut [], 20.0), (0.0, 0.0));
    }
}
