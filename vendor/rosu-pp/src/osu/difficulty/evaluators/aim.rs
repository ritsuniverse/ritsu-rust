// Ritsu osu!standard snap, flow and agility evaluators (20261109).
use crate::{
    model::mods::GameMods,
    osu::difficulty::object::OsuDifficultyObject as Object,
    util::difficulty::{logistic_exp, norm, reverse_lerp, smootherstep, smoothstep},
};

#[derive(Clone)]
pub struct AimEvaluator {
    relax: bool,
    touch: bool,
    multiplier: f64,
}

impl AimEvaluator {
    pub fn new(mods: &GameMods) -> Self {
        let attraction = mods.attraction_strength().unwrap_or(0.0) as f32;
        Self {
            relax: mods.rx(),
            touch: mods.td(),
            multiplier: 1.0 - f64::from(attraction),
        }
    }

    pub fn evaluate(&self, curr: &Object<'_>, objects: &[Object<'_>], sliders: bool) -> f64 {
        if curr.base.is_spinner() {
            return 0.0;
        }
        let history = &objects[..curr.idx];
        let travel = history.last().map_or(0.0, |p| p.lazy_travel_dist);
        let t = curr.adjusted_delta_time;
        let agility = ((travel + curr.lazy_jump_dist).min(120.0) / 120.0 * 1000.0 / t)
            * curr.small_circle_bonus.powf(1.5)
            * (1.0 - 0.2_f64.powf(t / 1000.0)).recip()
            * 2.35;
        let (snap, flow) = if curr.idx > 1 && !history[curr.idx - 1].base.is_spinner() {
            self.snap_and_flow(curr, history, sliders)
        } else {
            (0.0, 0.0)
        };
        let snap = snap * 70.9;
        let mut flow = flow * 242.0;
        let mut combined = norm(1.2, [snap, agility]);
        let ratio = flow / combined;
        let p_snap = if ratio == 0.0 {
            0.0
        } else if ratio.is_nan() {
            1.0
        } else {
            logistic_exp(-7.27 * ratio.ln(), None)
        };
        if self.touch {
            combined = norm(1.2, [snap.powf(0.89), agility]);
        }
        if self.relax {
            combined *= 0.75;
            flow *= 0.6;
        }
        (combined * p_snap + flow * (1.0 - p_snap)) * 1.12 * self.multiplier
    }

    fn snap_and_flow(&self, c: &Object<'_>, history: &[Object<'_>], sliders: bool) -> (f64, f64) {
        let p = &history[c.idx - 1];
        let t = c.adjusted_delta_time;
        let last = p.adjusted_delta_time;
        let distance = |o: &Object<'_>| {
            if sliders {
                o.lazy_jump_dist
            } else {
                o.jump_dist
            }
        };
        let d = distance(c);
        let pd = distance(p);
        let extended = if sliders { d + p.lazy_travel_dist } else { d };
        let v = extended / t;
        let pv = pd / last;
        let mut snap = v;
        let mut flow = v;
        if !self.relax {
            flow *= c.small_circle_bonus.sqrt();
        }
        flow *= 1.0 + ((t - last).abs() / 50.0).powf(4.0).min(0.25);

        if let (Some(a), Some(b)) = (c.angle, p.angle) {
            snap *= repetition(c, history, a, b);
            let influence = v.min(pv);
            let mut acute = 0.0;
            if t.max(last) < 1.25 * t.min(last) {
                acute = acuteness(a);
                acute *= 0.08 + 0.92 * (1.0 - acute.min(acuteness(b).powf(3.0)));
                acute *= influence
                    * smootherstep(30000.0 / t, 300.0, 400.0)
                    * smootherstep(d, 0.0, 200.0);
            }
            let wideness = |a| smoothstep(a, 40_f64.to_radians(), 140_f64.to_radians());
            let mut wide = wideness(a);
            wide *= 0.25 + 0.75 * (1.0 - wide.min(wideness(b).powf(3.0)));
            wide *= (extended / t.powf(1.45)).min(pd / last.powf(1.45));
            if c.idx >= 3 {
                let separation = f64::from(
                    (history[c.idx - 3].base.stacked_pos() - p.base.stacked_pos()).length(),
                );
                if separation < 1.0 {
                    wide *= 1.0 - 0.55 * (1.0 - separation);
                }
            }
            snap += (acute * 2.41).max(wide * 9.67);
            let wiggle = |dist, angle| {
                smootherstep(dist, 50.0, 100.0)
                    * reverse_lerp(dist, 300.0, 100.0).powf(1.8)
                    * smootherstep(angle, 110_f64.to_radians(), 60_f64.to_radians())
            };
            snap += influence * wiggle(d, a) * wiggle(pd, b) * 1.02;

            let angular = ((a - b).abs() / 2.0).sin() * 180.0 / (t * 0.1);
            let mut factor = 0.8 + (angular / 270.0).sqrt();
            if self.relax && v > 1.2 {
                let keep = smoothstep(angular, 0.0, 200.0);
                factor *= keep + (1.0 - keep) * (1.2 / v).powf(2.0);
            }
            flow *= factor;
        }

        let weight = if c.idx > 2 {
            let pp = &history[c.idx - 2];
            1.0 - overlap(c, p) * overlap(c, pp) * overlap(p, pp)
        } else {
            1.0
        };
        if let Some(angle) = c.angle {
            flow += v * acuteness(angle) * weight;
        }

        // Slider travel contributes to velocity but not the acceleration term.
        let jump_v = d / t;
        if pv.max(jump_v) > 0.0 {
            let change = (pv - jump_v).abs();
            let ratio = smoothstep(change / pv.max(jump_v), 0.0, 1.0);
            let buff = (125.0 / t.min(last)).min(change);
            snap += buff * ratio * (t.min(last) / t.max(last)).powf(2.0) * 0.9;
            flow += buff * (if self.relax { 0.2 } else { 1.0 }) * ratio * weight * 0.52;
        }
        if sliders && c.base.is_slider() {
            let bonus = c.travel_dist / c.travel_time;
            snap += if bonus < 1.0 { bonus } else { bonus.powf(0.75) } * 1.5;
            flow += bonus;
        }
        snap *= c.small_circle_bonus;
        snap *= (1.0 - 0.03_f64.powf((t / 1000.0).powf(0.65))).recip();
        (snap, flow.powf(1.45) * smootherstep(d, 0.0, 50.0))
    }
}

fn overlap(first: &Object<'_>, second: &Object<'_>) -> f64 {
    let d = f64::from((first.base.stacked_pos() - second.base.stacked_pos()).length());
    (1.0 - ((d - first.radius).max(0.0) / first.radius).powf(2.0)).clamp(0.0, 1.0)
}
fn acuteness(angle: f64) -> f64 {
    smoothstep(angle, 140_f64.to_radians(), 40_f64.to_radians())
}

fn repetition(c: &Object<'_>, history: &[Object<'_>], a: f64, b: f64) -> f64 {
    let t = c.adjusted_delta_time;
    let mut count = 0.0;
    for prior in history.iter().rev().take(6) {
        let u = prior.adjusted_delta_time;
        if t.max(u) > 1.1 * t.min(u) {
            break;
        }
        if let (Some(x), Some(y)) = (c.vector_angle, prior.vector_angle) {
            count += (8.0 * 11.25_f64.to_radians().min((x - y).abs())).cos();
        }
    }
    let vector = (0.5 / count).min(1.0).powf(2.0);
    let stack = smootherstep(c.lazy_jump_dist, 0.0, 100.0);
    let diff = (2.0 * 45_f64.to_radians().min((a - b).abs() * stack)).cos();
    let base = 1.0 - 0.15 * acuteness(b) * diff;
    (base + (1.0 - base) * vector * 0.5 * stack).powf(2.0)
}
