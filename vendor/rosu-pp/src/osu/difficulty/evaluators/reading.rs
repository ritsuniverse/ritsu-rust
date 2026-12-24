use std::f64::consts::{FRAC_PI_6, PI};

use crate::{
    osu::difficulty::object::OsuDifficultyObject,
    util::difficulty::{norm, reverse_lerp, smootherstep},
};

// Shared only within one geometry and clock rate. HD never affects the density
// passes, and the true angle factor is always positive.
#[derive(Clone, Copy, Default)]
pub struct Visibility {
    density: f64,
    past_influence: f64,
    angle_factor: f64,
}

pub struct ReadingEvaluator {
    hidden: bool,
    time_preempt: f64,
    time_fade_in: f64,
    preempt: f64,
}

impl ReadingEvaluator {
    const WINDOW: f64 = 3000.0;
    const DISTANCE: f64 = OsuDifficultyObject::NORMALIZED_DIAMETER as f64 * 1.5;

    pub const fn new(hidden: bool, time_preempt: f64, time_fade_in: f64, clock_rate: f64) -> Self {
        Self {
            hidden,
            time_preempt,
            time_fade_in,
            preempt: time_preempt / clock_rate,
        }
    }

    pub fn evaluate_diff_of(
        &self,
        curr: &OsuDifficultyObject<'_>,
        objects: &[OsuDifficultyObject<'_>],
        visibility: &mut Visibility,
    ) -> f64 {
        if curr.idx == 0 || curr.base.is_spinner() {
            return 0.0;
        }

        let past = &objects[..curr.idx];
        let future = &objects[curr.idx + 1..];
        if visibility.angle_factor == 0.0 {
            *visibility = self.visibility(curr, past, future);
        }

        let Visibility {
            density,
            past_influence,
            angle_factor,
        } = *visibility;
        let velocity = (curr.lazy_jump_dist / curr.adjusted_delta_time).max(1.0);

        let mut future_influence = density.sqrt();
        if let Some(next) = future.first() {
            future_influence *= smootherstep(next.lazy_jump_dist, 15.0, Self::DISTANCE);
        }

        let density_diff =
            (past_influence + future_influence).powf(1.7) * 0.4 * angle_factor * velocity;
        let density_diff = (density_diff - 2.5).max(0.0).powf(0.45) * 2.4;

        let mut hidden_diff = 0.0;
        if self.hidden {
            let time_factor = self.preempt.powf(2.2) * 0.01;
            let density_factor = (density + past_influence).powf(3.3) * 3.0;
            hidden_diff =
                ((time_factor + density_factor) * angle_factor * velocity * 0.01).powf(0.4) * 0.28;

            let prev = &past[curr.idx - 1];
            if curr.lazy_jump_dist == 0.0
                && curr.opacity_at(
                    prev.base.start_time,
                    true,
                    self.time_preempt,
                    self.time_fade_in,
                ) == 0.0
                && prev.start_time > curr.start_time - self.preempt
            {
                hidden_diff += 0.28 * 2500.0 / curr.adjusted_delta_time.powf(1.5);
            }
        }

        let mut preempt_diff = (500.0 - self.preempt).max(0.0).powf(2.5) / 140_000.0;
        preempt_diff *= angle_factor * velocity;

        norm(1.5, [preempt_diff, hidden_diff, density_diff])
            * (1.0 - 0.8_f64.powf(curr.adjusted_delta_time / 1000.0)).recip()
    }

    fn visibility(
        &self,
        curr: &OsuDifficultyObject<'_>,
        past: &[OsuDifficultyObject<'_>],
        future: &[OsuDifficultyObject<'_>],
    ) -> Visibility {
        // Time windows use rate-adjusted times. Opacity is evaluated against
        // original hitobject times, including the original fade duration.
        let mut density = 0.0;
        for next in future {
            let gap = next.start_time - curr.start_time;
            if gap > Self::WINDOW || curr.start_time < next.start_time - self.preempt {
                break;
            }
            density += next.opacity_at(
                curr.base.start_time,
                false,
                self.time_preempt,
                self.time_fade_in,
            ) * time_factor(gap);
        }

        let mut past_influence = 0.0;
        for prev in past.iter().rev() {
            let gap = curr.start_time - prev.start_time;
            if gap > Self::WINDOW || prev.start_time < curr.start_time - self.preempt {
                break;
            }
            past_influence += curr.opacity_at(
                prev.base.start_time,
                false,
                self.time_preempt,
                self.time_fade_in,
            ) * smootherstep(prev.lazy_jump_dist, 15.0, Self::DISTANCE)
                * time_factor(gap);
        }

        Visibility {
            density,
            past_influence,
            angle_factor: angle_factor(curr, past),
        }
    }
}

fn time_factor(gap: f64) -> f64 {
    (2.0 - gap / (ReadingEvaluator::WINDOW / 2.0)).clamp(0.0, 1.0)
}

fn angle_factor(curr: &OsuDifficultyObject<'_>, past: &[OsuDifficultyObject<'_>]) -> f64 {
    let Some(angle) = curr.angle else { return 1.0 };
    let mut count = 0.0;
    let mut recent = [Some(angle), None, None];

    for prev in past.iter().rev() {
        if let Some(a) = prev.angle {
            let interval = 1.0 - reverse_lerp(prev.adjusted_delta_time, 200.0, 2000.0);
            let mut alternating = PI;
            if let [Some(a0), Some(a1), Some(a2)] = recent {
                let difference = (a1 - a).abs() + (a2 - a0).abs();
                let weight = reverse_lerp(a.min(a0) * 180.0 / PI, 20.0, 5.0)
                    * reverse_lerp(a.max(a0) * 180.0 / PI, 60.0, 120.0);
                alternating = PI * (1.0 - weight) + 0.1 * difference * weight;
            }
            let stack = smootherstep(
                prev.lazy_jump_dist,
                0.0,
                f64::from(OsuDifficultyObject::NORMALIZED_RADIUS),
            );
            count +=
                (3.0 * FRAC_PI_6.min((angle - a).abs().min(alternating) * stack)).cos() * interval;
        }
        // The reference checks the gap after including this object.
        if curr.start_time - prev.start_time >= 2000.0 {
            break;
        }
        recent = [prev.angle, recent[0], recent[1]];
    }

    (2.0 / count).clamp(0.2, 1.0)
}
