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
    /// Needs the calculator: see `aim_pp`.
    Pp,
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
            Part::Pp => return self.pp.unwrap_or(0.),
        }
        .into()
    }

    /// The highest value the difficulty allows. The others make room for it.
    pub fn most(&self, part: Part) -> f64 {
        let of = self.limits;
        match part {
            Part::Accuracy => return 100.,
            Part::Pp => return self.full.unwrap_or(0.).max(self.pp.unwrap_or(0.)).ceil(),
            Part::Combo => of.combo,
            Part::N300 | Part::N100 | Part::N50 | Part::Misses => of.objects,
            Part::Ticks => of.ticks,
            Part::Ends => of.ends,
        }
        .into()
    }

    /// The value is kept, and the others change until the play is possible.
    pub fn set(&mut self, part: Part, value: f64) {
        if !value.is_finite() || part == Part::Pp {
            return;
        }
        let value = value.clamp(0., self.most(part));
        if part == Part::Accuracy {
            self.aim_at(value);
            return self.settle();
        }
        let value = value.round() as u32;
        let of = self.limits;
        let s = &mut self.stats;
        // What the other judgements have left.
        let rest = of.objects.saturating_sub(value);
        if matches!(part, Part::N300 | Part::N100 | Part::N50) {
            s.misses = s.misses.min(rest);
        }
        let rest = rest - s.misses.min(rest);
        match part {
            Part::Accuracy | Part::Pp => {}
            Part::Combo => {
                self.make_combo(value);
            }
            Part::N300 => {
                s.n50 = s.n50.min(rest);
                s.n100 = rest - s.n50;
            }
            Part::N100 => (s.n100, s.n50) = (value, s.n50.min(rest)),
            Part::N50 => (s.n50, s.n100) = (value, s.n100.min(rest)),
            Part::Misses => s.misses = value,
            Part::Ticks => s.tick_misses = value,
            Part::Ends => s.tail_misses = value,
        }
        self.settle();
    }

    /// A long combo leaves room for few errors, and a short one needs misses
    /// that cut the rest into pieces that are not longer.
    fn make_combo(&mut self, value: u32) {
        let of = self.limits;
        let room = of.combo.saturating_sub(value);
        let s = &mut self.stats;
        s.misses = s.misses.min(room);
        s.tick_misses = s.tick_misses.min(room - s.misses);
        s.tail_misses = s.tail_misses.min(room - s.misses - s.tick_misses);
        s.max_combo = value;
        while self.least_combo() > value {
            let s = &mut self.stats;
            if s.misses < of.objects {
                s.misses += 1;
            } else if s.tick_misses < of.ticks {
                s.tick_misses += 1;
            } else if s.tail_misses < of.ends {
                s.tail_misses += 1;
            } else {
                break;
            }
        }
    }

    /// Everything that is hit, when no error cuts it.
    fn hit_combo(&self) -> u32 {
        let s = &self.stats;
        let lost = s.misses + s.tick_misses + s.tail_misses;
        self.limits.combo.saturating_sub(lost)
    }
    /// The longest piece cannot be shorter than equal ones. A missed slider end
    /// does not cut the combo.
    fn least_combo(&self) -> u32 {
        let s = &self.stats;
        self.hit_combo().div_ceil(s.misses + s.tick_misses + 1)
    }

    /// Finds the nearest possible play for these pp. The hits at 100 and 50
    /// change first. When they would not be enough, or would leave an odd
    /// accuracy, all the errors grow or shrink together.
    pub fn aim_pp(&mut self, wanted: f64, pp: impl Fn(&Stats) -> Option<f64>) {
        let with = |change: &dyn Fn(&mut Self)| {
            let mut next = self.clone();
            change(&mut next);
            next.settle();
            next
        };
        let far = |sim: &Self| pp(&sim.stats).map_or(f64::MAX, |pp| (pp - wanted).abs());
        let under = |sim: &Self| pp(&sim.stats).is_some_and(|pp| pp <= wanted);
        let best = with(&Self::perfect);
        if !wanted.is_finite() || pp(&best.stats).is_none() {
            return;
        }
        if under(&best) {
            *self = best;
            return;
        }
        // First the hits alone.
        let floor = self.stats.accuracy().min(90.);
        let hits = |base: &Self| {
            let mut found = base.clone();
            for fifties in 0..=12 {
                let next = |hundreds| base.with_hits(hundreds, fifties);
                let left = base.limits.objects.saturating_sub(base.stats.misses);
                let (mut low, mut high) = (0, left);
                while low < high {
                    let middle = (low + high) / 2;
                    if under(&next(middle)) {
                        high = middle;
                    } else {
                        low = middle + 1;
                    }
                }
                for near in [low, low.saturating_sub(1)].map(next) {
                    if far(&near) < far(&found) {
                        found = near;
                    }
                }
                // It would be written the same.
                if far(&found) < 0.5 {
                    break;
                }
            }
            found
        };
        let alone = hits(self);
        if far(&alone) < 0.5 && alone.stats.accuracy() >= floor {
            *self = alone;
            self.settle();
            return;
        }
        // Then everything, from this play to a perfect one or to nothing.
        let up = under(self);
        let along = |t: f64| {
            with(&|sim| {
                let of = sim.limits;
                let s = &mut sim.stats;
                let go = |from: u32, most: u32, t: f64| {
                    let to = if up { 0. } else { f64::from(most) };
                    (f64::from(from) + (to - f64::from(from)) * t).round() as u32
                };
                s.misses = go(s.misses, of.objects, t * t);
                s.tick_misses = go(s.tick_misses, of.ticks, t * t);
                s.tail_misses = go(s.tail_misses, of.ends, t);
                s.n50 = go(s.n50, of.objects, t * t);
                s.n100 = go(s.n100, of.objects, t);
                let to = if up { f64::from(of.combo) } else { 0. };
                let combo = f64::from(s.max_combo);
                s.max_combo = (combo + (to - combo) * t).round() as u32;
            })
        };
        let (mut low, mut high) = (0., 1.);
        for _ in 0..24 {
            let middle = (low + high) * 0.5;
            if under(&along(middle)) == up {
                low = middle;
            } else {
                high = middle;
            }
        }
        let mut found = self.clone();
        for near in [along(low), along(high)] {
            if far(&near) < far(&found) {
                found = near.clone();
            }
            // One or two misses more or less may come closer.
            for misses in [0, 1, -1, 2, -2] {
                if far(&found) < 0.5 {
                    break;
                }
                let near = hits(&with(&|sim| {
                    sim.stats = near.stats.clone();
                    sim.stats.misses = sim.stats.misses.saturating_add_signed(misses);
                }));
                if far(&near) < far(&found) {
                    found = near;
                }
            }
        }
        *self = found;
        self.settle();
    }

    fn with_hits(&self, hundreds: u32, fifties: u32) -> Self {
        let mut next = self.clone();
        next.stats.n50 = fifties;
        next.stats.n100 = hundreds;
        next.settle();
        next
    }

    fn whole(&self) -> u64 {
        let of = self.limits;
        300 * u64::from(of.objects) + 30 * u64::from(of.ticks) + 150 * u64::from(of.ends)
    }

    /// The misses stay as long as this accuracy allows them. Hits at 100 come
    /// first, then at 50 when they are not enough.
    fn aim_at(&mut self, accuracy: f64) {
        let whole = self.whole() as f64;
        let lost = (100. - accuracy) / 100. * whole;
        // What is written has two decimals.
        let mut room = lost + 0.00005 * whole;
        let s = &mut self.stats;
        for (errors, cost) in [
            (&mut s.misses, 300.),
            (&mut s.tail_misses, 150.),
            (&mut s.tick_misses, 30.),
        ] {
            *errors = (*errors).min((room / cost) as u32);
            room -= f64::from(*errors) * cost;
        }
        let errors = 300 * u64::from(s.misses)
            + 150 * u64::from(s.tail_misses)
            + 30 * u64::from(s.tick_misses);
        let lost = (lost - errors as f64).max(0.);
        let left = self.limits.objects.saturating_sub(self.stats.misses);
        let hundreds = ((lost / 200.).round() as u32).min(left);
        let rest = (lost - 200. * f64::from(hundreds)).max(0.);
        let fifties = ((rest / 50.).round() as u32).min(hundreds);
        (self.stats.n100, self.stats.n50) = (hundreds - fifties, fifties);
    }

    /// Makes the values agree with each other again.
    fn settle(&mut self) {
        let of = self.limits;
        let s = &mut self.stats;
        s.misses = s.misses.min(of.objects);
        s.n50 = s.n50.min(of.objects - s.misses);
        s.n100 = s.n100.min(of.objects - s.misses - s.n50);
        s.n300 = of.objects - s.misses - s.n50 - s.n100;
        s.tick_misses = s.tick_misses.min(of.ticks);
        s.tick_hits = of.ticks - s.tick_misses;
        s.tail_misses = s.tail_misses.min(of.ends);
        s.tail_hits = of.ends - s.tail_misses;
        s.earned = 300 * u64::from(s.n300)
            + 100 * u64::from(s.n100)
            + 50 * u64::from(s.n50)
            + 30 * u64::from(s.tick_hits)
            + 150 * u64::from(s.tail_hits);
        s.possible =
            300 * u64::from(of.objects) + 30 * u64::from(of.ticks) + 150 * u64::from(of.ends);
        let (least, most) = (self.least_combo(), self.hit_combo());
        let s = &mut self.stats;
        s.max_combo = s.max_combo.clamp(least, most);
        s.combo = s.max_combo;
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
            let rest = (f64::from(self.hit_combo()) - best).max(0.);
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
        assert_eq!((all.stats.n100, all.stats.misses), (500, 0));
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
        all.set(Part::Accuracy, 85.);
        assert_eq!(all.stats.misses, 50);
        // Only as many misses as it allows.
        all.set(Part::Accuracy, 99.);
        assert!((1..50).contains(&all.stats.misses));
        all.set(Part::Accuracy, 100.);
        assert_eq!((all.stats.misses, all.stats.accuracy()), (0, 100.));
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

    /// A combo between what the errors leave whole and what they must cut.
    fn possible(sim: &Simulation) -> bool {
        let (s, of) = (&sim.stats, sim.limits);
        let hit = of.combo - s.misses - s.tick_misses - s.tail_misses;
        let pieces = s.misses + s.tick_misses + 1;
        s.n300 + s.n100 + s.n50 + s.misses == of.objects
            && s.max_combo <= hit
            && s.max_combo * pieces >= hit
    }

    #[test]
    fn a_typed_value_stays_and_the_play_is_possible() {
        for part in [
            Part::Accuracy,
            Part::Combo,
            Part::N300,
            Part::N100,
            Part::N50,
            Part::Misses,
            Part::Ticks,
            Part::Ends,
        ] {
            for share in [0., 0.1, 0.5, 0.97, 1.] {
                let mut all = sheet();
                all.set(Part::Misses, 6.);
                all.set(Part::Ends, 9.);
                all.set(Part::Combo, 300.);
                let value = (all.most(part) * share).round();
                all.set(part, value);
                assert!(possible(&all), "{part:?} {value}: {:?}", all.stats);
                // The slider ends that are hit keep some of the accuracy.
                if part != Part::Accuracy || share >= 0.5 {
                    let got = all.get(part);
                    assert!((got - value).abs() < 0.06, "{part:?} {value}: {got}");
                }
            }
        }
        // Without a miss, nothing cuts the combo.
        let mut all = sheet();
        all.set(Part::Combo, 400.);
        assert_eq!(all.stats.misses, 1);
        all.set(Part::Misses, 0.);
        assert_eq!(all.stats.max_combo, 800);
    }

    #[test]
    fn pp_are_reached_with_a_possible_play() {
        let pp = |s: &Stats| {
            let errors = f64::from(s.misses + s.tick_misses);
            let accuracy = f64::from(s.accuracy()) / 100.;
            Some(500. * accuracy.powi(12) * 0.97_f64.powf(errors))
        };
        for misses in [0, 8, 60] {
            for wanted in [499., 450., 400., 250., 100., 10.] {
                let mut all = sheet();
                all.set(Part::Misses, misses.into());
                all.aim_pp(wanted, pp);
                let got = pp(&all.stats).unwrap();
                assert!((got - wanted).abs() < 1.5, "{misses} {wanted}: {got}");
                assert!(possible(&all), "{misses} {wanted}: {:?}", all.stats);
            }
        }
        // A small change hardly touches the misses.
        let mut all = sheet();
        all.set(Part::Misses, 8.);
        let before = pp(&all.stats).unwrap();
        all.aim_pp(before - 20., pp);
        assert!(all.stats.misses.abs_diff(8) <= 2);
        // More than the difficulty gives is a perfect play.
        all.aim_pp(9_999., pp);
        assert_eq!(all.stats.accuracy(), 100.);
        // Without a calculator, nothing changes.
        let same = all.stats.clone();
        all.aim_pp(100., |_| None);
        assert_eq!(all.stats, same);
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
