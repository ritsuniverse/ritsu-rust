use crate::{
    GameMods,
    any::difficulty::skills::strain_decay,
    osu::difficulty::{
        evaluators::{ReadingEvaluator, Visibility},
        object::OsuDifficultyObject,
    },
    util::difficulty::logistic,
};

use super::strain::harmonic;

pub struct Reading {
    evaluator: ReadingEvaluator,
    touch: bool,
    attraction: f64,
    relax: bool,
    autopilot: bool,
    current_strain: f64,
    reduced_until: Option<f64>,
    reduced_count: usize,
    strains: Vec<f64>,
}

impl Reading {
    pub fn new(mods: &GameMods, time_preempt: f64, time_fade_in: f64, clock_rate: f64) -> Self {
        let hidden = mods.hd() && !mods.hd_only_fade_approach_circles().unwrap_or(false);
        Self {
            evaluator: ReadingEvaluator::new(hidden, time_preempt, time_fade_in, clock_rate),
            touch: mods.td(),
            attraction: mods.attraction_strength().unwrap_or(0.0),
            relax: mods.rx(),
            autopilot: mods.ap(),
            current_strain: 0.0,
            reduced_until: None,
            reduced_count: 0,
            strains: Vec::new(),
        }
    }

    pub fn process(&mut self, curr: &OsuDifficultyObject<'_>, objects: &[OsuDifficultyObject<'_>]) {
        self.process_shared(curr, objects, &mut []);
    }

    pub fn process_shared(
        &mut self,
        curr: &OsuDifficultyObject<'_>,
        objects: &[OsuDifficultyObject<'_>],
        visibility: &mut [Visibility],
    ) {
        let end = self.reduced_until.get_or_insert(curr.start_time + 60_000.0);
        if curr.start_time <= *end {
            self.reduced_count += 1;
        }

        let mut local = Visibility::default();
        let entry = visibility.get_mut(curr.idx).unwrap_or(&mut local);
        let mut diff = self.evaluator.evaluate_diff_of(curr, objects, entry);
        if self.touch {
            diff = diff.powf(0.89);
        }
        diff *= 1.0 - self.attraction;
        if self.relax {
            diff *= 0.4;
        }
        if self.autopilot {
            diff *= 0.1;
        }

        let decay = strain_decay(curr.delta_time, 0.8);
        self.current_strain *= decay;
        self.current_strain += diff * (1.0 - decay) * 2.5;
        self.strains.push(self.current_strain);
    }

    pub fn evaluate(&self) -> (f64, f64) {
        // Count every object in the first minute, but transform only the
        // positive strains. The resulting zero still receives a harmonic weight.
        let mut positive: Vec<_> = self.strains.iter().copied().filter(|&v| v > 0.0).collect();
        for (i, strain) in positive.iter_mut().take(self.reduced_count).enumerate() {
            *strain *= (1.0 + 9.0 * (i as f64 / self.reduced_count as f64)).log10();
        }

        let (difficulty, weights) = harmonic(&mut positive, 1.0);
        if weights == 0.0 || difficulty == 0.0 {
            return (difficulty, 0.0);
        }
        let top = difficulty / weights;
        let count = self
            .strains
            .iter()
            .map(|&d| logistic(d / top, 1.15, 5.0, Some(1.1)))
            .sum();
        (difficulty, count)
    }
}

#[cfg(test)]
mod tests {
    use rosu_map::util::Pos;

    use super::*;
    use crate::{
        Difficulty,
        osu::{
            difficulty::{DifficultyValues, scaling_factor::ScalingFactor},
            object::{OsuObject, OsuObjectKind},
        },
    };

    #[test]
    fn hidden_reuses_density_but_keeps_its_own_strain() {
        let objects: Vec<_> = (0..24)
            .map(|i| OsuObject {
                pos: Pos::new((i % 3) as f32 * 180.0, 100.0),
                start_time: f64::from(i * 120),
                stack_height: 0,
                stack_offset: Pos::default(),
                kind: OsuObjectKind::Circle,
            })
            .collect();
        let diff = DifficultyValues::create_from_refs(
            &Difficulty::new().clock_rate(1.5),
            &ScalingFactor::new(4.0),
            objects.iter(),
        );
        let mut visibility = vec![Visibility::default(); diff.len()];
        let mut normal = Reading::new(&GameMods::default(), 600.0, 400.0, 1.5);
        let hidden = GameMods::from(rosu_mods::GameModsLegacy::Hidden);
        let mut shared = Reading::new(&hidden, 600.0, 240.0, 1.5);
        let mut independent = Reading::new(&hidden, 600.0, 240.0, 1.5);
        for curr in &diff {
            normal.process_shared(curr, &diff, &mut visibility);
            shared.process_shared(curr, &diff, &mut visibility);
            independent.process(curr, &diff);
        }

        assert_eq!(shared.evaluate(), independent.evaluate());
        assert!(shared.evaluate().0 > normal.evaluate().0);
    }

    #[test]
    fn reduction_filters_before_transform_and_preserves_raw_strains() {
        let mut reading = Reading::new(&GameMods::default(), 600.0, 400.0, 1.0);
        reading.strains = vec![0.0, 8.0, 0.0, 2.0];
        reading.reduced_count = 2;
        let result = reading.evaluate();
        assert!((result.0 - 2.0 * 5.5_f64.log10()).abs() < 1e-12);
        assert!(result.1 > 2.0);
        assert_eq!(reading.evaluate(), result);
    }
}
