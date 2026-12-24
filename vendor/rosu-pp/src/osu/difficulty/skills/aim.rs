use super::strain::{self, Samples};
use crate::{
    model::mods::GameMods,
    osu::difficulty::{evaluators::AimEvaluator, object::OsuDifficultyObject},
};
use std::collections::VecDeque;

const SECTION: f64 = 400.0;
const DECAY: f64 = 0.9;

#[derive(Clone, Copy, Default)]
struct Peak {
    value: f64,
    length: f64,
}
impl Peak {
    fn new(value: f64, length: f64) -> Self {
        Self {
            value,
            length: length.round_ties_even(),
        }
    }
}

#[derive(Clone, Default)]
struct Sections {
    begin: f64,
    end: f64,
    current: f64,
    queued: VecDeque<(f64, f64)>,
    peaks: Vec<Peak>,
    length: f64,
}
impl Sections {
    fn save(&mut self, until: f64) {
        let peak = Peak::new(self.current, until - self.begin);
        let idx = self.peaks.partition_point(|p| p.value < peak.value);
        self.peaks.insert(idx, peak);
        // Ritsu tracks the unrounded elapsed duration on insertion, then subtracts
        // the stored, rounded duration when evicting the weakest peak.
        self.length += until - self.begin;
        while self.length > 11.0 / (1.0 - DECAY) * SECTION && !self.peaks.is_empty() {
            self.length -= self.peaks.remove(0).length;
        }
        self.begin = until;
    }
    fn backfill(&mut self, time: f64, prev: f64, strain: f64) {
        while time > self.end {
            self.save(self.end);
            let (queued, start) = self.queued.pop_front().unwrap_or((0.0, self.begin));
            self.end = start + SECTION;
            self.current = (strain * 0.2_f64.powf((self.begin - prev) / 1000.0)).max(queued);
        }
    }
    fn push(&mut self, time: f64, value: f64, first: bool) {
        if first || value > self.current {
            self.queued.clear();
            if !first {
                self.save(time);
            }
            self.begin = time;
            self.end = time + SECTION;
            self.current = value;
        } else {
            while self.queued.back().is_some_and(|(v, _)| *v < value) {
                self.queued.pop_back();
            }
            self.queued.push_back((value, time));
        }
    }

    fn difficulty(&self) -> f64 {
        let mut peaks: Vec<_> = self
            .peaks
            .iter()
            .copied()
            .chain([Peak::new(self.current, self.end - self.begin)])
            .filter(|p| p.value > 0.0)
            .collect();
        peaks.sort_by(|a, b| b.value.total_cmp(&a.value));
        // Reduce only the highest four seconds. Split the affected sections into
        // 20 ms pieces so the penalty varies smoothly across section boundaries.
        let mut elapsed = 0.0;
        let mut reduced = 0;
        while reduced < peaks.len() && elapsed < 4000.0 {
            let peak = peaks[reduced];
            let mut offset = 0.0;
            while offset < peak.length {
                let scale = (1.0 + 9.0 * ((elapsed + offset) / 4000.0).clamp(0.0, 1.0)).log10();
                peaks.push(Peak::new(
                    peak.value * (0.727 + (1.0 - 0.727) * scale),
                    (peak.length - offset).min(20.0),
                ));
                offset += 20.0;
            }
            elapsed += peak.length;
            reduced += 1;
        }
        let remaining = &mut peaks[reduced..];
        remaining.sort_by(|a, b| b.value.total_cmp(&a.value));
        let mut time = 0.0;
        let mut difficulty = 0.0;
        for peak in remaining {
            let end = time + peak.length / SECTION;
            difficulty += peak.value * (DECAY.powf(time) - DECAY.powf(end));
            time = end;
        }
        difficulty / (1.0 - DECAY)
    }
}

#[derive(Clone)]
pub struct Aim {
    evaluator: AimEvaluator,
    sliders: bool,
    autopilot: bool,
    current: f64,
    notes: Vec<f64>,
    slider_strains: Vec<f64>,
    sections: Sections,
    samples: Samples,
}
impl Aim {
    pub fn new(mods: &GameMods, sliders: bool) -> Self {
        Self {
            evaluator: AimEvaluator::new(mods),
            sliders,
            autopilot: mods.ap(),
            current: 0.0,
            notes: Vec::new(),
            slider_strains: Vec::new(),
            sections: Sections::default(),
            samples: Samples::default(),
        }
    }
    /// Both aim variants use identical object difficulty when no slider
    /// changes either jump. Their decaying strains remain independent.
    pub fn process_pair(
        &mut self,
        other: &mut Self,
        curr: &OsuDifficultyObject<'_>,
        objects: &[OsuDifficultyObject<'_>],
    ) {
        let decay = 0.2_f64.powf(curr.adjusted_delta_time / 1000.0);
        let with = if self.autopilot {
            0.0
        } else {
            self.evaluator.evaluate(curr, objects, self.sliders)
        };
        let affected = curr.base.is_slider()
            || curr.lazy_jump_dist != curr.jump_dist
            || objects[..curr.idx]
                .last()
                .is_some_and(|p| p.lazy_travel_dist > 0.0 || p.lazy_jump_dist != p.jump_dist);
        let without = if !self.autopilot && affected {
            other.evaluator.evaluate(curr, objects, other.sliders)
        } else {
            with
        };
        self.process(curr, objects, decay, with);
        other.process(curr, objects, decay, without);
    }
    fn process(
        &mut self,
        curr: &OsuDifficultyObject<'_>,
        objects: &[OsuDifficultyObject<'_>],
        decay: f64,
        difficulty: f64,
    ) {
        if curr.idx > 0 {
            self.sections.backfill(
                curr.start_time,
                objects[curr.idx - 1].start_time,
                self.current,
            );
        }
        if !self.autopilot {
            self.current = self.current * decay + difficulty * (1.0 - decay);
            if curr.base.is_slider() {
                self.slider_strains.push(self.current);
            }
        }
        self.sections
            .push(curr.start_time, self.current, curr.idx == 0);
        self.notes.push(self.current);
        self.samples.push(curr.start_time, self.current);
    }
    pub fn evaluate(&self) -> (f64, f64, f64) {
        let difficulty = self.sections.difficulty();
        let top = difficulty * (1.0 - DECAY);
        let count = if top == 0.0 {
            self.notes.len() as f64
        } else {
            strain::top_count(&self.notes, top)
        };
        (
            difficulty,
            count,
            strain::top_count(&self.slider_strains, top),
        )
    }
    pub fn get_difficult_sliders(&self) -> f64 {
        strain::relevant_count(&self.slider_strains)
    }
    pub fn into_current_strain_peaks(self) -> Vec<f64> {
        self.samples.into_peaks()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn queued_peaks_start_variable_sections() {
        let mut sections = Sections::default();
        sections.push(0.0, 10.0, true);
        sections.push(120.0, 4.0, false);
        sections.push(180.0, 8.0, false);
        sections.backfill(600.0, 180.0, 8.0);
        assert_eq!(sections.begin, 580.0);
        assert_eq!(sections.peaks[0].length, 180.0);
        assert_eq!(sections.peaks[0].value, 8.0);
        let value = sections.difficulty();
        assert!(value > 0.0);
        assert_eq!(value, sections.difficulty());
    }
}
