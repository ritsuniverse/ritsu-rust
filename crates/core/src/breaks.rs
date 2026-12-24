//! Skip authored breaks and long empty gaps between playable objects.
#[derive(Clone, Debug, Default)]
pub struct Breaks(Vec<(f64, f64)>);
impl Breaks {
    pub(crate) fn new(
        periods: impl IntoIterator<Item = (f64, f64)>,
        objects: impl IntoIterator<Item = (f64, f64)>,
    ) -> Self {
        let mut periods: Vec<_> = periods
            .into_iter()
            .filter(|(a, b)| a.is_finite() && b.is_finite() && a < b)
            .collect();
        let mut spans: Vec<_> = objects.into_iter().collect();
        spans.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        periods.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut i = 0;
        let mut previous = f64::NEG_INFINITY;
        let mut until = f64::NEG_INFINITY;
        periods.retain(|&(a, b)| {
            while i < spans.len() && spans[i].0 <= a {
                previous = previous.max(spans[i].1);
                i += 1;
            }
            if i == 0 || i == spans.len() || previous > a || spans[i].0 < b + 300. || a < until {
                return false;
            }
            until = b;
            true
        });
        // Find gaps after the entire chord/hold, without changing health drain.
        let mut end = f64::NEG_INFINITY;
        let mut authored = 0;
        let count = periods.len();
        for (start, tail) in spans {
            if end.is_finite() && start - end >= 10000. {
                while authored < count && periods[authored].1 <= end {
                    authored += 1;
                }
                if authored == count || periods[authored].0 >= start {
                    periods.push((end + 500., start - 1000.));
                }
            }
            end = end.max(tail).max(start);
        }
        if periods.len() != count {
            periods.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        }
        Self(periods)
    }
    pub fn target(&self, now: f64, rate: f64, direct: bool) -> Option<f64> {
        let i = self.0.partition_point(|&(start, _)| start <= now);
        let &(start, end) = self.0.get(i.checked_sub(1)?)?;
        let target = if direct {
            end
        } else {
            end - 2000. * rate.max(1.)
        };
        (start <= now && target - now > if direct { 0. } else { 2000. }).then_some(target)
    }
}
#[test]
fn empty_gaps_respect_overlapping_holds() {
    let b = Breaks::new([], [(0., 13000.), (1500., 1600.), (25000., 26000.)]);
    assert_eq!(b.target(2000., 1., true), None);
    assert_eq!(b.target(14000., 1., false), Some(22000.));
    assert_eq!(b.target(14000., 1., true), Some(24000.));
    assert_eq!(b.target(27000., 1., true), None);
}
#[test]
fn guarded_break_targets() {
    let b = Breaks::new(
        [(20000., 24000.), (2000., 11000.), (15000., 19000.)],
        [(1000., 1200.), (13000., 16000.), (23000., 23000.)],
    );
    assert_eq!(b.target(1999., 1., true), None);
    assert_eq!(b.target(2000., 1.5, false), Some(8000.));
    assert_eq!(b.target(7000., 1., false), None);
    assert_eq!(b.target(7000., 1., true), Some(11000.));
    assert_eq!(b.target(11000., 1., true), None);
    assert_eq!(b.target(15500., 1., true), None);
    assert_eq!(b.target(20500., 1., true), None);
}
