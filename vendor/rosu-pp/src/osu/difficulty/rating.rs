//! Ritsu OsuRatingCalculator 20261109, derived from ppy/osu (MIT).
pub struct OsuRatingCalculator {
    hits: f64,
    od: f64,
}

impl OsuRatingCalculator {
    pub fn new(total_hits: u32, overall_difficulty: f64) -> Self {
        Self {
            hits: f64::from(total_hits),
            od: overall_difficulty.max(0.),
        }
    }
    fn accuracy_multiplier(&self) -> f64 {
        0.98 + self.od.powi(2) / 2500.
    }
    pub fn compute_aim_rating(&self, value: f64) -> f64 {
        value.powf(0.63) * 0.02275 * self.accuracy_multiplier().cbrt()
    }
    pub fn compute_reading_rating(&self, value: f64) -> f64 {
        Self::calculate_difficulty_rating(value) * (0.75 + self.od.powf(2.2) / 800.).cbrt()
    }
    pub fn compute_flashlight_rating(&self, value: f64) -> f64 {
        let length = 0.7
            + 0.1 * (self.hits / 200.).min(1.)
            + 0.2 * ((self.hits - 200.) / 200.).clamp(0., 1.);
        Self::calculate_difficulty_rating(value) * (length * self.accuracy_multiplier()).sqrt()
    }
    pub fn calculate_difficulty_rating(value: f64) -> f64 {
        value.sqrt() * 0.0675
    }
}
