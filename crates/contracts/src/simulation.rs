//! A play that is made up, or a real one that is changed, to see what it
//! would give. Nothing of it is saved.
use crate::{
    profiles::{PlayConfig, Timing},
    Stats,
};

/// What the difficulty has.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Limits {
    pub objects: u32,
    pub combo: u32,
    /// Slider ticks and reversals.
    pub ticks: u32,
    /// Slider ends.
    pub ends: u32,
}

/// A value the player can change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// In percent. The other values follow.
    Accuracy,
    Combo,
    /// What it loses or takes comes from the hits at 100, then at 50.
    N300,
    N100,
    N50,
    Misses,
    /// Missed ones.
    Ticks,
    /// Missed ones.
    Ends,
}

/// What the player asked for on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Close,
    Set(Part, f64),
    /// A mod, on or off.
    Mod(u32),
    NoMods,
    /// Back to the play it started from.
    Reset,
    Perfect,
    /// Starts from this play of the book.
    From(usize),
}

#[derive(Clone, Debug)]
pub struct Simulation {
    pub stats: Stats,
    pub config: PlayConfig,
    pub limits: Limits,
    pub stars: f64,
    pub pp: Option<f64>,
    /// Of a perfect play.
    pub full: Option<f64>,
    /// The real play it starts from, and its pp.
    pub from: Option<(Stats, Option<f64>)>,
    /// Of the clicks of that play.
    pub timing: Option<Timing>,
    /// The score is worked out, not played.
    pub changed: bool,
}

impl Default for Simulation {
    fn default() -> Self {
        Self {
            stats: Stats::default(),
            config: PlayConfig::standard(0),
            limits: Limits::default(),
            stars: 0.,
            pp: None,
            full: None,
            from: None,
            timing: None,
            changed: false,
        }
    }
}

impl Simulation {
    pub fn perfect(&mut self) {
        let of = self.limits;
        self.stats = Stats {
            max_combo: of.combo,
            combo: of.combo,
            n300: of.objects,
            tick_hits: of.ticks,
            tail_hits: of.ends,
            ..Default::default()
        };
        self.settle();
    }

    /// Back to the real play, or to a perfect one.
    pub fn reset(&mut self) {
        match &self.from {
            Some((stats, _)) => {
                self.stats = stats.clone();
                self.changed = false;
            }
            None => self.perfect(),
        }
    }

    pub fn get(&self, part: Part) -> f64 {
        let s = &self.stats;
        match part {
            Part::Accuracy => return f64::from(s.accuracy()),
            Part::Combo => s.max_combo,
            Part::N300 => s.n300,
            Part::N100 => s.n100,
            Part::N50 => s.n50,
            Part::Misses => s.misses,
            Part::Ticks => s.tick_misses,
            Part::Ends => s.tail_misses,
        }
        .into()
    }

    /// The highest value it can have with the others.
    pub fn most(&self, part: Part) -> f64 {
        let (s, of) = (&self.stats, self.limits);
        match part {
            Part::Accuracy => {
                let whole = self.whole().max(1) as f64;
                let lost = 300 * u64::from(s.misses)
                    + 30 * u64::from(s.tick_misses)
                    + 150 * u64::from(s.tail_misses);
                return 100. * (1. - lost as f64 / whole);
            }
            Part::Combo => of.combo.saturating_sub(s.misses + s.tick_misses),
            Part::N300 => of.objects.saturating_sub(s.misses),
            Part::N100 => of.objects.saturating_sub(s.misses + s.n50),
            Part::N50 => of.objects.saturating_sub(s.misses + s.n100),
            Part::Misses => of.objects,
            Part::Ticks => of.ticks,
            Part::Ends => of.ends,
        }
        .into()
    }

    pub fn set(&mut self, part: Part, value: f64) {
        if !value.is_finite() {
            return;
        }
        if part == Part::Accuracy {
            self.aim_at(value);
            return self.settle();
        }
        let value = value.clamp(0., self.most(part)).round() as u32;
        let s = &mut self.stats;
        match part {
            Part::Accuracy => {}
            Part::Combo => s.max_combo = value,
            Part::N300 => {
                let rest = self.limits.objects - s.misses.min(self.limits.objects) - value;
                s.n50 = s.n50.min(rest);
                s.n100 = rest - s.n50;
            }
            Part::N100 => s.n100 = value,
            Part::N50 => s.n50 = value,
            Part::Misses => s.misses = value,
            Part::Ticks => s.tick_misses = value,
            Part::Ends => s.tail_misses = value,
        }
        self.settle();
    }

    fn whole(&self) -> u64 {
        let of = self.limits;
        300 * u64::from(of.objects) + 30 * u64::from(of.ticks) + 150 * u64::from(of.ends)
    }

    /// The misses stay. Hits at 100 come first, then at 50 when they are not
    /// enough.
    fn aim_at(&mut self, accuracy: f64) {
        let most = self.most(Part::Accuracy);
        let lost = (most - accuracy.clamp(0., most)) / 100. * self.whole() as f64;
        let left = self.limits.objects.saturating_sub(self.stats.misses);
        let hundreds = ((lost / 200.).round() as u32).min(left);
        let rest = (lost - 200. * f64::from(hundreds)).max(0.);
        let fifties = ((rest / 50.).round() as u32).min(hundreds);
        (self.stats.n100, self.stats.n50) = (hundreds - fifties, fifties);
    }

    /// Makes the values agree with each other again.
    fn settle(&mut self) {
        let of = self.limits;
        let combo = self.most(Part::Combo) as u32;
        let s = &mut self.stats;
        s.misses = s.misses.min(of.objects);
        s.n50 = s.n50.min(of.objects - s.misses);
        s.n100 = s.n100.min(of.objects - s.misses - s.n50);
        s.n300 = of.objects - s.misses - s.n50 - s.n100;
        s.tick_misses = s.tick_misses.min(of.ticks);
        s.tick_hits = of.ticks - s.tick_misses;
        s.tail_misses = s.tail_misses.min(of.ends);
        s.tail_hits = of.ends - s.tail_misses;
        s.max_combo = s.max_combo.min(combo);
        s.combo = s.max_combo;
        s.earned = 300 * u64::from(s.n300)
            + 100 * u64::from(s.n100)
            + 50 * u64::from(s.n50)
            + 30 * u64::from(s.tick_hits)
            + 150 * u64::from(s.tail_hits);
        s.possible =
            300 * u64::from(of.objects) + 30 * u64::from(of.ticks) + 150 * u64::from(of.ends);
        self.changed = true;
        self.stats.score = self.score();
    }

    /// The formula of the game, when the misses cut what is outside the best
    /// combo into equal parts.
    fn score(&self) -> u64 {
        let (s, of) = (&self.stats, self.limits);
        let weight = |combo: f64| combo.max(0.).powf(1.5);
        let whole = weight(of.combo.into());
        let part = if whole == 0. {
            1.
        } else {
            let breaks = s.misses + s.tick_misses;
            let best = f64::from(s.max_combo);
            let rest = (f64::from(of.combo) - f64::from(breaks) - best).max(0.);
            let runs = f64::from(breaks.max(u32::from(rest > 0.))).max(1.);
            let runs = runs.max((rest / best.max(1.)).ceil());
            ((weight(best) + runs * weight(rest / runs)) / whole).min(1.)
        };
        let accuracy = if s.possible == 0 {
            1.
        } else {
            s.earned as f64 / s.possible as f64
        };
        let base = 500_000. * accuracy * part + 500_000. * accuracy.powi(5) + f64::from(s.bonus);
        (base * self.config.multiplier()).round() as u64
    }

    /// Changes one of the usual mods.
    pub fn toggle(&mut self, choice: u32) {
        self.config = PlayConfig::standard(crate::mods::toggle(self.config.mods, choice));
        self.settle();
    }

    pub fn no_mods(&mut self) {
        self.config = PlayConfig::standard(0);
        self.settle();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet() -> Simulation {
        let mut all = Simulation {
            limits: Limits {
                objects: 500,
                combo: 800,
                ticks: 100,
                ends: 200,
            },
            ..Default::default()
        };
        all.perfect();
        all
    }

    #[test]
    fn a_perfect_play_has_everything() {
        let all = sheet();
        assert_eq!(all.stats.score, 1_000_000);
        assert_eq!(all.stats.accuracy(), 100.);
        assert_eq!(all.stats.max_combo, 800);
    }

    #[test]
    fn fewer_300_are_hits_at_100() {
        let mut all = sheet();
        all.set(Part::N50, 4.);
        all.set(Part::N300, 480.);
        let s = &all.stats;
        assert_eq!((s.n300, s.n100, s.n50), (480, 16, 4));
        all.set(Part::N300, 498.);
        let s = &all.stats;
        assert_eq!((s.n300, s.n100, s.n50), (498, 0, 2));
        all.set(Part::N300, 9_999.);
        assert_eq!(all.stats.accuracy(), 100.);
    }

    #[test]
    fn values_follow_each_other() {
        let mut all = sheet();
        all.set(Part::Misses, 10.);
        assert_eq!(all.stats.n300, 490);
        assert_eq!(all.stats.max_combo, 790);
        all.set(Part::N100, 600.);
        assert_eq!((all.stats.n100, all.stats.n300), (490, 0));
        all.set(Part::Misses, 500.);
        assert_eq!((all.stats.n100, all.stats.misses), (0, 500));
        all.set(Part::Combo, f64::NAN);
        all.set(Part::Ends, 999.);
        assert_eq!((all.stats.tail_hits, all.stats.tail_misses), (0, 200));
    }

    #[test]
    fn an_accuracy_is_reached_with_the_nearest_hits() {
        let mut all = sheet();
        for wanted in [99.5, 97., 80., 50.] {
            all.set(Part::Accuracy, wanted);
            let got = f64::from(all.stats.accuracy());
            assert!((got - wanted).abs() < 0.06, "{wanted}: {got}");
        }
        assert_eq!(all.stats.misses, 0);
        all.set(Part::Misses, 50.);
        all.set(Part::Accuracy, 100.);
        assert_eq!((all.stats.n100, all.stats.n50), (0, 0));
        assert!((f64::from(all.stats.accuracy()) - all.most(Part::Accuracy)).abs() < 0.001);
    }

    #[test]
    fn fewer_combo_and_more_misses_give_less() {
        let mut all = sheet();
        let mut last = all.stats.score;
        for misses in 1..20 {
            all.set(Part::Misses, misses.into());
            assert!(all.stats.score < last);
            last = all.stats.score;
        }
        all.set(Part::Combo, 200.);
        assert!(all.stats.score < last);
    }

    #[test]
    fn a_real_play_keeps_its_score_until_it_changes() {
        let mut all = sheet();
        let real = Stats {
            score: 654_321,
            n300: 450,
            n100: 40,
            misses: 10,
            max_combo: 300,
            tick_hits: 100,
            tail_hits: 200,
            ..Default::default()
        };
        all.from = Some((real.clone(), Some(123.)));
        all.reset();
        assert_eq!((all.stats.score, all.changed), (654_321, false));
        all.set(Part::Misses, 0.);
        assert!(all.changed && all.stats.score > 654_321);
        all.reset();
        assert_eq!(all.stats, real);
    }

    #[test]
    fn a_mod_changes_the_score() {
        let mut all = sheet();
        all.toggle(crate::mods::HR);
        assert!(all.stats.score > 1_000_000);
        all.toggle(crate::mods::HR);
        assert_eq!(all.stats.score, 1_000_000);
    }
}
