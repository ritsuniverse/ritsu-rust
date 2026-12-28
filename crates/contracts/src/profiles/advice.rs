//! The audio offset the last plays ask for.
use super::Play;

/// Hits that are regularly early or late, and the offset that corrects them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Advice {
    /// Negative when the hits are early.
    pub ms: i32,
    pub offset: i32,
}

impl Advice {
    pub const PLAYS: usize = 10;
    /// Less than this is as good as on time.
    const LEAST: i32 = 4;

    /// From the last plays that kept what is needed, with the offset in use now.
    pub fn new(plays: &[Play], offset: i32) -> Option<Self> {
        let used = plays.iter().rev().filter_map(|play| {
            let mean = play.timing.as_ref()?.mean_ms;
            // Each one was played with its own offset.
            Some(f64::from(play.offset_ms?) + mean - f64::from(offset))
        });
        let used: Vec<_> = used.filter(|ms| ms.is_finite()).take(Self::PLAYS).collect();
        if used.len() < Self::PLAYS {
            return None;
        }
        let mean = used.iter().sum::<f64>() / used.len() as f64;
        // One very bad play is not a habit.
        let same = used.iter().filter(|ms| ms.signum() == mean.signum());
        let to = (offset + mean.round() as i32).clamp(-300, 300);
        let ms = to - offset;
        (ms.abs() >= Self::LEAST && same.count() * 10 >= used.len() * 8)
            .then_some(Self { ms, offset: to })
    }
}

#[cfg(test)]
mod tests {
    use super::{super::Timing, *};

    fn played(mean_ms: f64, offset: Option<i32>) -> Play {
        Play {
            timing: Some(Timing { mean_ms, ur: 90. }),
            offset_ms: offset,
            ..Default::default()
        }
    }

    #[test]
    fn ten_early_plays_ask_for_an_earlier_offset() {
        let mut plays = vec![played(-6., Some(0)); 9];
        assert_eq!(Advice::new(&plays, 0), None);
        plays.push(played(-6., Some(0)));
        let asked = Advice { ms: -6, offset: -6 };
        assert_eq!(Advice::new(&plays, 0), Some(asked));
        // Once applied, the same plays ask for nothing more.
        assert_eq!(Advice::new(&plays, -6), None);
        // On time with -6 still means -6.
        plays.extend(vec![played(0., Some(-6)); 10]);
        assert_eq!(Advice::new(&plays, -6), None);
        assert_eq!(Advice::new(&plays, 0), Some(asked));
    }

    #[test]
    fn a_small_or_changing_error_asks_for_nothing() {
        assert_eq!(Advice::new(&vec![played(3., Some(0)); 10], 0), None);
        let mut plays = vec![played(1., Some(0)); 9];
        plays.push(played(-90., Some(0)));
        assert_eq!(Advice::new(&plays, 0), None);
        // Older plays did not keep their offset.
        assert_eq!(Advice::new(&vec![played(20., None); 10], 0), None);
    }
}
