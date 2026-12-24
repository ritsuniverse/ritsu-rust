//! Beats and choruses of the song, for screens that move with the music.
use ritsu_contracts::home::Beat;

pub(crate) fn beat_at(beats: &[(f64, f64)], kiai: &[(f64, f64)], ms: f64) -> Option<Beat> {
    let next = beats.partition_point(|&(start, _)| start <= ms);
    let &(start, length) = beats.get(next.saturating_sub(1))?;
    if !length.is_normal() || length < 0. {
        return None;
    }
    let count = (ms - start) / length;
    let index = count.floor();
    Some(Beat {
        index: index as i64,
        phase: (count - index) as f32,
        length_ms: length as f32,
        kiai: kiai.iter().any(|&(from, to)| from <= ms && ms < to),
    })
}

/// Start and end of each chorus, from the points that turn it on or off.
pub(crate) fn sections(points: impl Iterator<Item = (f64, bool)>) -> Vec<(f64, f64)> {
    let mut all: Vec<(f64, f64)> = vec![];
    let mut on = false;
    for (ms, kiai) in points {
        match (on, kiai) {
            (false, true) => all.push((ms, f64::INFINITY)),
            (true, false) => all.last_mut().unwrap().1 = ms,
            _ => {}
        }
        on = kiai;
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beats_follow_the_timing_point_in_force() {
        let beats = [(1000., 500.), (3000., 250.)];
        let at = |ms| beat_at(&beats, &[], ms).unwrap();
        assert_eq!((at(1000.).index, at(1000.).phase), (0, 0.));
        assert_eq!((at(2125.).index, at(2125.).phase), (2, 0.25));
        assert_eq!((at(3375.).index, at(3375.).phase), (1, 0.5));
        assert_eq!(at(3375.).length_ms, 250.);
        // Count backwards during the introduction.
        assert_eq!((at(875.).index, at(875.).phase), (-1, 0.75));
    }

    #[test]
    fn unusable_timing_gives_no_beat() {
        assert_eq!(beat_at(&[], &[], 0.), None);
        for length in [0., -100., f64::NAN, f64::INFINITY] {
            assert_eq!(beat_at(&[(0., length)], &[], 10.), None);
        }
    }

    #[test]
    fn chorus_lasts_until_the_point_that_ends_it() {
        let points = [
            (0., false),
            (1000., true),
            (1500., true),
            (2000., false),
            (4000., true),
        ];
        let kiai = sections(points.into_iter());
        assert_eq!(kiai, [(1000., 2000.), (4000., f64::INFINITY)]);
        let on = |ms| beat_at(&[(0., 500.)], &kiai, ms).unwrap().kiai;
        assert_eq!(
            [999., 1000., 1999., 2000., 9000.].map(on),
            [false, true, true, false, true]
        );
    }
}
