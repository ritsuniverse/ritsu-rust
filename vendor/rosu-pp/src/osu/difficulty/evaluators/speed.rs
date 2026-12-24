use crate::{
    any::difficulty::object::IDifficultyObject,
    osu::difficulty::object::OsuDifficultyObject,
    util::difficulty::{bpm_to_milliseconds, milliseconds_to_bpm},
};
pub struct SpeedEvaluator;
impl SpeedEvaluator {
    pub fn evaluate_diff_of<'a>(
        curr: &OsuDifficultyObject<'a>,
        objects: &[OsuDifficultyObject<'a>],
        hit_window: f64,
        decay: f64,
    ) -> f64 {
        if curr.base.is_spinner() {
            return 0.0;
        }
        let mut t = curr.adjusted_delta_time;
        let precision = 1.0 - curr.get_doubletapness(curr.next(0, objects), hit_window);
        t /= (t / hit_window / 0.93).clamp(0.92, 1.0);
        let bonus = if milliseconds_to_bpm(t, None) > 200.0 {
            0.75 * ((bpm_to_milliseconds(200.0, None) - t) / 40.0).powf(2.0)
        } else {
            0.0
        };
        (1.0 + bonus) * 1000.0 / t * (1.0 - decay).recip() * precision
    }
}
