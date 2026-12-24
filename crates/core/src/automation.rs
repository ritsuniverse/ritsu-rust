//! Local input synthesis inspired by ppy's OsuModRelax and OsuAutoGenerator (MIT).
use super::{active::Active, distance, slider_position, spins, Chart, Frame, Kind, Object, State};

#[derive(Default)]
pub(super) struct Automation {
    aim: bool,
    tap: bool,
    linear: f32,
    next: usize,
    button: u8,
    release: f64,
}

impl Automation {
    pub fn new(chart: &Chart) -> Self {
        let c = &chart.config;
        let watch = c.active("AT") || c.active("CN");
        Self {
            aim: watch || c.active("AP"),
            tap: watch || c.active("RX"),
            linear: if c.active("AP") {
                c.value("AP", "linearisation") as f32 / 100.
            } else {
                0.
            },
            ..Self::default()
        }
    }

    // Only physical channels still in use may insert sub-millisecond samples.
    pub fn changed(&self, before: Frame, now: Frame) -> bool {
        (!self.tap && before.keys != now.keys) || (!self.aim && before.pos != now.pos)
    }

    pub fn apply(&mut self, c: &Chart, active: &Active, states: &[State], mut f: Frame) -> Frame {
        if self.aim {
            while c.objects.get(self.next).is_some_and(|o| o.start <= f.ms) {
                self.next += 1;
            }
            f.pos = self.position(c, f.ms);
            if let Some(roll) = ritsu_contracts::visual_mods::Roll::at(&c.config, f.ms) {
                f.pos = roll.map(f.pos, false);
            }
        }
        if !self.tap {
            return f;
        }
        let cursor = c.field_frame(f).pos;
        let mut tap = false;
        let mut hold = false;
        let early = if self.aim { 0. } else { 12. };
        for i in active.indices(c.objects.len()) {
            let o = &c.objects[i];
            if o.start > f.ms + early {
                break;
            }
            let s = &states[i];
            if s.done {
                continue;
            }
            if matches!(o.kind, Kind::Spinner) {
                hold |= f.ms <= o.end && spins(c.od, o.end - o.start).0 > 0;
                continue;
            }
            let projection = c.project(o, f);
            tap |= !s.head
                && f.ms <= o.start + c.windows()[2]
                && distance(cursor, projection.point(o.pos)) <= c.radius * projection.scale;
            if matches!(o.kind, Kind::Slider { .. }) && f.ms <= o.end {
                let reach = if s.tracking { 2.4 } else { 1. };
                hold |= distance(
                    cursor,
                    projection.point(slider_position(o, f.ms.max(o.start))),
                ) <= c.radius * projection.scale * reach;
            }
        }
        if tap || (hold && f.ms >= self.release) {
            self.button = if self.button == 1 { 2 } else { 1 };
        }
        if tap || hold {
            self.release = f.ms + 50.;
        }
        f.keys = if f.ms < self.release { self.button } else { 0 };
        f
    }

    fn position(&self, c: &Chart, ms: f64) -> [f32; 2] {
        let (from, end) = match c.objects[..self.next].last() {
            Some(o) if ms <= o.end => return on_object(o, ms),
            Some(o) => (on_object(o, o.end), o.end),
            None => ([256., 192.], 0.),
        };
        let Some(next) = c.objects.get(self.next) else {
            return from;
        };
        let to = on_object(next, next.start);
        let start = end.max(next.start - c.preempt.min(600.));
        let t = ((ms - start) / (next.start - start)).clamp(0., 1.) as f32;
        let eased = t * (2. - t);
        let progress = eased + (t - eased) * self.linear;
        std::array::from_fn(|i| from[i] + (to[i] - from[i]) * progress)
    }
}

fn on_object(o: &Object, ms: f64) -> [f32; 2] {
    if matches!(o.kind, Kind::Spinner) {
        let (sin, cos) = ((ms - o.start) * 0.05).sin_cos();
        [256. + 50. * sin as f32, 192. - 50. * cos as f32]
    } else {
        slider_position(o, ms)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{profiles::PlayConfig, Game};
    use std::path::Path;

    fn chart(code: &str) -> Chart {
        let mut cfg = PlayConfig::standard(0);
        cfg.toggle(code);
        let map = b"osu file format v14\n[Difficulty]\nOverallDifficulty:5\nSliderMultiplier:1.4\nSliderTickRate:1\n[TimingPoints]\n0,500,4,1,0,80,1,0\n[HitObjects]\n64,64,1000,1,0\n128,128,1500,2,0,L|408:128,2,280\n256,192,4000,8,0,6000\n";
        Chart::parse_with_config(
            Path::new("auto.osu"),
            map,
            Some((Default::default(), None)),
            &cfg,
        )
        .unwrap()
    }

    #[test]
    fn watch_uses_real_judgements_independent_of_physical_inputs() {
        for code in ["AT", "CN"] {
            let c = chart(code);
            let mut idle = Game::default();
            let mut noisy = Game::prepared(&c);
            idle.audit = Some(Vec::new());
            noisy.audit = Some(Vec::new());
            for n in (0..6100).step_by(13) {
                noisy.step(
                    &c,
                    Frame {
                        ms: n as f64 + 0.125,
                        pos: [n as f32, 0.],
                        keys: (n % 4) as u8,
                    },
                );
            }
            for game in [&mut idle, &mut noisy] {
                game.step(
                    &c,
                    Frame {
                        ms: 6100.,
                        ..Frame::default()
                    },
                );
                assert_eq!(game.stats.n300, 3);
                assert!(game.stats.bonus > 0);
                assert!(!game.nested.is_empty());
                assert!(game.nested.iter().all(|(_, max, value)| max == value));
                assert!(game.sounds.contains(&(0, 0)));
                assert_eq!(game.input.keys, 0);
            }
            assert_eq!(idle.audit, noisy.audit);
        }
    }

    #[test]
    fn cinema_continues_after_an_unreachable_head_at_zero_health() {
        let c = chart("CN");
        let mut g = Game::prepared(&c);
        g.input.ms = 1300.;
        g.health.value = 0.;
        g.step(
            &c,
            Frame {
                ms: 1600.,
                ..Frame::default()
            },
        );
        assert_eq!(g.trace, vec![(0, 0), (1, 300)]);
        assert!(!g.health.failed);
    }

    #[test]
    fn relax_needs_aim_and_ignores_physical_taps() {
        let c = chart("RX");
        let mut g = Game::prepared(&c);
        let mut frame = Frame {
            ms: 987.,
            pos: [64., 64.],
            keys: 1,
        };
        g.step(&c, frame);
        assert!(g.trace.is_empty());
        frame.ms = 988.;
        g.step(&c, frame);
        assert_eq!(g.result_timing, vec![(988., -12.)]);
        frame.ms = 1750.;
        frame.pos = [0., 0.];
        g.step(&c, frame);
        assert_eq!(g.input.keys, 0);
        assert_eq!(g.trace[1], (1, 0));
    }

    #[test]
    fn autopilot_needs_taps_and_follows_reversals() {
        let c = chart("AP");
        let mut g = Game::prepared(&c);
        for ms in [1000., 1500., 2250., 2500., 2750.] {
            g.step(
                &c,
                Frame {
                    ms,
                    pos: [42., 13.],
                    keys: u8::from(ms >= 1500.),
                },
            );
            if ms >= 1500. {
                assert_eq!(g.input.pos, slider_position(&c.objects[1], ms));
            }
        }
        assert_eq!(g.trace, vec![(0, 0), (1, 300)]);
    }
}
