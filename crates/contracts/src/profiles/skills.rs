//! Where a profile stands in each skill, from its best plays alone. The levels
//! are Ritsu's own estimate, not a rating given by a server.
use crate::song_select::Skill;

/// Best plays that are read.
pub const PLAYS: usize = 100;
/// In the order of `Worth::parts`, with the pp of a skill that gives 63 of 100.
pub const SKILLS: [(Skill, f64); 4] = [
    (Skill::Aim, 150.),
    (Skill::Speed, 120.),
    (Skill::Accuracy, 80.),
    (Skill::Reading, 110.),
];

/// What one play is worth.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Worth {
    /// Its place in the book.
    pub play: usize,
    pub pp: f64,
    /// The pp of each of `SKILLS`.
    pub parts: [f64; 4],
    pub stars: f64,
    pub bpm: f64,
    pub seconds: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub skill: Skill,
    /// From 0 to 100, which is never reached.
    pub level: f64,
    /// Weighted mean of the skill in the plays.
    pub pp: f64,
    /// The play where it is the highest.
    pub best: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkillCard {
    pub levels: Vec<Level>,
    pub level: f64,
    pub stars: f64,
    pub bpm: f64,
    pub seconds: f64,
    /// Plays that could be read, those that could not, and all of them.
    pub read: usize,
    pub missing: usize,
    pub of: usize,
}

/// How the skills compare.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Balanced,
    /// Clearly above the others.
    Best(Skill),
}

impl SkillCard {
    pub fn new(plays: &[Worth], missing: usize, of: usize) -> Self {
        let mut plays = plays.to_vec();
        plays.sort_by(|a, b| b.pp.total_cmp(&a.pp).then(a.play.cmp(&b.play)));
        let weights = |i: usize| 0.95_f64.powi(i as i32);
        let whole: f64 = (0..plays.len()).map(weights).sum::<f64>().max(1e-9);
        let mean = |of: &dyn Fn(&Worth) -> f64| {
            let sum = plays.iter().enumerate().map(|(i, p)| weights(i) * of(p));
            sum.sum::<f64>() / whole
        };
        let level = |(i, (skill, scale)): (usize, (Skill, f64))| {
            let pp = mean(&|p| p.parts[i]);
            let best = plays
                .iter()
                .max_by(|a, b| a.parts[i].total_cmp(&b.parts[i]))?;
            Some(Level {
                skill,
                level: 100. * (1. - (-pp / scale).exp()),
                pp,
                best: best.play,
            })
        };
        let levels: Vec<_> = SKILLS.into_iter().enumerate().filter_map(level).collect();
        let count = levels.len().max(1) as f64;
        Self {
            level: levels.iter().map(|l| l.level).sum::<f64>() / count,
            levels,
            stars: mean(&|p| p.stars),
            bpm: mean(&|p| p.bpm),
            seconds: mean(&|p| p.seconds),
            read: plays.len(),
            missing,
            of,
        }
    }
    pub fn reading(&self) -> bool {
        self.read + self.missing < self.of
    }
    pub fn strongest(&self) -> Option<Level> {
        let levels = self.levels.iter().copied();
        levels.max_by(|a, b| a.level.total_cmp(&b.level))
    }
    pub fn weakest(&self) -> Option<Level> {
        let levels = self.levels.iter().copied();
        levels.min_by(|a, b| a.level.total_cmp(&b.level))
    }
    pub fn style(&self) -> Option<Style> {
        let best = self.strongest()?;
        let others = self.levels.iter().filter(|l| l.skill != best.skill);
        let next = others.map(|l| l.level).fold(0., f64::max);
        Some(if best.level - next < 4. {
            Style::Balanced
        } else {
            Style::Best(best.skill)
        })
    }
    /// From 0 to 7, for the name of the level.
    pub fn rung(&self) -> usize {
        [10., 25., 40., 55., 70., 82., 92.].partition_point(|from| *from <= self.level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worth(play: usize, pp: f64, parts: [f64; 4]) -> Worth {
        Worth {
            play,
            pp,
            parts,
            stars: 5.,
            bpm: 180.,
            seconds: 120.,
        }
    }

    #[test]
    fn a_higher_skill_gives_a_higher_level_below_a_hundred() {
        let card = |aim| SkillCard::new(&[worth(0, 200., [aim, 50., 50., 50.])], 0, 1);
        let levels = [0., 50., 200., 2000.].map(|aim| card(aim).levels[0].level);
        assert!(levels.is_sorted() && levels[0] == 0. && levels[3] < 100.01);
        assert_eq!(card(150.).levels[0].level.round(), 63.);
    }

    #[test]
    fn the_best_plays_weigh_more_whatever_their_order() {
        let (a, b) = (
            worth(4, 300., [200., 40., 40., 40.]),
            worth(7, 100., [20., 90., 40., 40.]),
        );
        let card = SkillCard::new(&[b, a], 1, 5);
        assert_eq!(card, SkillCard::new(&[a, b], 1, 5));
        assert!(card.levels[0].pp > 110.);
        assert_eq!((card.levels[0].best, card.levels[1].best), (4, 7));
        assert!(card.reading());
    }

    #[test]
    fn the_style_names_a_skill_only_when_it_stands_out() {
        let style = |parts| SkillCard::new(&[worth(0, 1., parts)], 0, 1).style();
        assert_eq!(style([200., 60., 40., 50.]), Some(Style::Best(Skill::Aim)));
        assert_eq!(style([150., 120., 80., 110.]), Some(Style::Balanced));
        assert_eq!(SkillCard::new(&[], 0, 0).style(), None);
    }
}
