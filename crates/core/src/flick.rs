//! Directional Flicks from Ritsu's OsuModDirectionalFlicks, OsuInputManager
//! and DrawableHitCircle (ppy Pty Ltd, MIT).
use super::{slider_position, Chart, Frame, Kind, Object};
use ritsu_contracts::visual_mods::Flick;
use rosu_map::section::timing_points::ControlPoints;
use std::collections::VecDeque;

/// Select at most one qualifying circle per musical phrase, after stacking.
pub(super) fn assign(objects: &mut [Object], points: &ControlPoints, radius: f32) {
    let mut start = 0;
    let mut used = false;
    for i in 1..objects.len() {
        let previous = &objects[i - 1];
        let o = &objects[i];
        if matches!(o.kind, Kind::Spinner) || matches!(previous.kind, Kind::Spinner) {
            start = i;
            used = false;
            continue;
        }
        let (origin, beat, meter) = points.timing_point_at(o.start).map_or((0., 500., 4.), |p| {
            (
                p.time,
                p.beat_len,
                f64::from(p.time_signature.numerator.get()),
            )
        });
        let gap = o.start - previous.end;
        let downbeat = (o.start - origin + 1.).abs() % (beat * meter) < 2.;
        if gap >= beat * 1.25
            || (i - start >= 4 && gap + 1. >= beat / 2. && (o.number == 1 || downbeat))
        {
            start = i;
            used = false;
        }
        if used || !matches!(o.kind, Kind::Circle) || gap + 1. < beat / 2. {
            continue;
        }
        let end = slider_position(previous, previous.end);
        let dx = o.pos[0] - end[0];
        let dy = o.pos[1] - end[1];
        let norm = dx.hypot(dy);
        if norm >= radius * 2. {
            objects[i].flick = Some(Flick {
                direction: [dx / norm, dy / norm],
                rejected_at: None,
            });
            used = true;
        }
    }
}

#[derive(Default)]
pub(super) struct History(VecDeque<Frame>);
impl History {
    pub fn record(&mut self, frame: Frame) {
        if let Some(last) = self.0.back() {
            if frame.ms < last.ms || frame.ms - last.ms > 100. {
                self.0.clear();
            } else if frame.ms == last.ms && frame.pos == last.pos {
                return;
            }
        }
        self.0.push_back(frame);
        while self.0.len() > 256 || self.0.get(1).is_some_and(|p| p.ms <= frame.ms - 40.) {
            self.0.pop_front();
        }
    }
    pub fn accepts(&self, chart: &Chart, current: Frame, direction: [f32; 2]) -> bool {
        let (Some(first), Some(second)) = (self.0.front(), self.0.get(1)) else {
            return false;
        };
        let cutoff = current.ms - 40.;
        let mut origin = first.pos;
        if first.ms < cutoff && second.ms > cutoff {
            let t = ((cutoff - first.ms) / (second.ms - first.ms)) as f32;
            origin = std::array::from_fn(|i| first.pos[i] + t * (second.pos[i] - first.pos[i]));
        }
        // Both endpoints must use the current field orientation. Rotating a stationary
        // cursor with the playfield would otherwise count as a flick.
        let origin = chart
            .field_frame(Frame {
                pos: origin,
                ..current
            })
            .pos;
        let dx = current.pos[0] - origin[0];
        let dy = current.pos[1] - origin[1];
        let norm = dx.hypot(dy);
        norm >= chart.radius * 0.5
            && dx * direction[0] + dy * direction[1] >= norm * std::f32::consts::FRAC_1_SQRT_2
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Game, Path, PathBuf, PlayConfig};
    fn chart() -> Chart {
        let mut c = PlayConfig::standard(0);
        c.toggle("DFK");
        let source=b"osu file format v14\n[General]\nAudioFilename: test.mp3\n[Difficulty]\nHPDrainRate:5\nCircleSize:5\nOverallDifficulty:5\nApproachRate:5\n[TimingPoints]\n0,500,4,2,0,100,1,0\n[HitObjects]\n100,192,1000,1,0\n300,192,1500,1,0\n150,192,1800,1,0\n150,292,2800,1,0\n";
        Chart::parse_with_config(Path::new("x.osu"), source, Some((PathBuf::new(), None)), &c)
            .unwrap()
    }
    #[test]
    fn first_jump_per_phrase_uses_incoming_direction() {
        let c = chart();
        let directions: Vec<_> = c
            .objects
            .iter()
            .map(|o| o.flick.map(|f| f.direction))
            .collect();
        assert_eq!(directions, [None, Some([1., 0.]), None, Some([0., 1.])]);
    }
    #[test]
    fn rejected_press_can_be_retried_inside_the_same_hit_window() {
        let c = chart();
        let mut g = Game::prepared(&c);
        let tap = |g: &mut Game, ms, x, keys| {
            g.step(
                &c,
                Frame {
                    ms,
                    pos: [x, 192.],
                    keys,
                },
            )
        };
        tap(&mut g, 1000., 100., 1);
        tap(&mut g, 1420., 340., 0);
        tap(&mut g, 1480., 260., 0);
        tap(&mut g, 1500., 300., 1);
        assert_eq!(g.stats.n300, 1);
        assert_eq!(g.stats.misses, 0);
        assert_eq!(
            g.render_objects(&c, 1500.)[0].flick.unwrap().rejected_at,
            Some(1500.)
        );
        tap(&mut g, 1501., 300., 0);
        tap(&mut g, 1521., 300., 1);
        assert_eq!(g.stats.n300, 2);
    }
    #[test]
    fn motion_requires_half_a_radius_within_forty_ms() {
        let c = chart();
        let mut h = History::default();
        let frame = |ms, x, y| Frame {
            ms,
            pos: [x, y],
            keys: 0,
        };
        h.record(frame(0., 100., 192.));
        h.record(frame(80., 128., 192.));
        assert!(!h.accepts(&c, frame(80., 128., 192.), [1., 0.]));
        h.record(frame(90., 145., 192.));
        assert!(h.accepts(&c, frame(90., 145., 192.), [1., 0.]));
        assert!(!h.accepts(&c, frame(90., 145., 192.), [0., 1.]));
        h.record(frame(210., 245., 192.));
        assert!(!h.accepts(&c, frame(210., 245., 192.), [1., 0.]));
    }
}
