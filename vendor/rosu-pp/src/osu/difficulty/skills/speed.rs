use super::strain::{self, Samples};
use crate::{
    model::mods::GameMods,
    osu::difficulty::{
        evaluators::{RhythmEvaluator, SpeedEvaluator},
        object::OsuDifficultyObject,
    },
};

#[derive(Clone)]
pub struct Speed {
    current: f64,
    hit_window: f64,
    autopilot: bool,
    relax: bool,
    notes: Vec<f64>,
    sliders: Vec<f64>,
    samples: Samples,
}

impl Speed {
    pub fn new(hit_window: f64, mods: &GameMods) -> Self {
        Self {
            current: 0.0,
            hit_window,
            autopilot: mods.ap(),
            relax: mods.rx(),
            notes: Vec::new(),
            sliders: Vec::new(),
            samples: Samples::default(),
        }
    }
    pub fn process<'a>(
        &mut self,
        curr: &OsuDifficultyObject<'a>,
        objects: &[OsuDifficultyObject<'a>],
    ) {
        let total = if self.relax {
            0.0
        } else {
            let decay = 0.3_f64.powf(curr.adjusted_delta_time / 1000.0);
            let mut difficulty =
                SpeedEvaluator::evaluate_diff_of(curr, objects, self.hit_window, decay);
            if self.autopilot {
                difficulty *= 0.5;
            }
            self.current = self.current * decay + difficulty * (1.0 - decay) * 1.16;
            self.current * RhythmEvaluator::evaluate_diff_of(curr, objects, self.hit_window)
        };
        if curr.base.is_slider() && !self.relax {
            self.sliders.push(total);
        }
        self.notes.push(total);
        self.samples.push(curr.start_time, total);
    }
    pub fn evaluate(&self) -> (f64, f64, f64) {
        let mut positive: Vec<_> = self.notes.iter().copied().filter(|v| *v > 0.0).collect();
        let (difficulty, sum) = strain::harmonic(&mut positive, 20.0);
        let top = if sum > 0.0 { difficulty / sum } else { 0.0 };
        (
            difficulty,
            strain::top_count(&self.notes, top),
            strain::top_count(&self.sliders, top),
        )
    }
    pub fn relevant_note_count(&self) -> f64 {
        strain::relevant_count(&self.notes)
    }
    pub fn into_current_strain_peaks(self) -> Vec<f64> {
        self.samples.into_peaks()
    }
}
