//! Per-attempt challenge rules based on osu! standard (ppy, MIT).
use super::{Chart, Frame, Stats};

#[derive(Default)]
pub(super) struct Rules {
    alternate: bool,
    single: bool,
    pub strict: bool,
    last_side: u8,
    held: u8,
    miss_limit: Option<u32>,
    minimum: Option<f64>,
    current: bool,
}

impl Rules {
    pub fn new(chart: &Chart) -> Self {
        let c = &chart.config;
        Self {
            alternate: c.active("AL"),
            single: c.active("SG"),
            strict: c.active("ST"),
            miss_limit: c.active("MC").then(|| c.value("MC", "max_misses") as u32),
            minimum: c.active("AC").then(|| c.value("AC", "minimum_accuracy")),
            current: c.value("AC", "accuracy_judge_mode") == 1.,
            ..Self::default()
        }
    }

    pub fn failed(&self, stats: &Stats, total: u64) -> bool {
        if self.miss_limit.is_some_and(|limit| stats.misses > limit) {
            return true;
        }
        self.minimum.is_some_and(|threshold| {
            let denominator = if self.current { stats.possible } else { total };
            let lost = stats.possible - stats.earned;
            denominator > 0 && 100. * (denominator - lost) as f64 / (denominator as f64) < threshold
        })
    }

    // Keep raw frames for playback. A rejected button remains blocked until release.
    pub fn filter(&mut self, c: &Chart, previous: Frame, now: Frame) -> (Frame, Frame) {
        if !(self.alternate || self.single) {
            return (previous, now);
        }
        let before = Frame {
            keys: self.held,
            ..previous
        };
        self.held &= now.keys;
        if c.drain.unrestricted(now.ms, c.windows()[2]) {
            self.last_side = 0;
            self.held = now.keys;
        } else {
            // Keyboard and mouse bindings represent the same left/right actions.
            for bit in [1, 2, 4, 8] {
                if now.keys & !previous.keys & bit == 0 {
                    continue;
                }
                let side = if bit & 5 != 0 { 1 } else { 2 };
                if self.last_side == 0 || (self.last_side == side) == self.single {
                    self.last_side = side;
                    self.held |= bit;
                }
            }
        }
        (
            before,
            Frame {
                keys: self.held,
                ..now
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{mods, profiles::PlayConfig, slider_position, Game};
    use std::path::{Path, PathBuf};

    fn chart(config: &PlayConfig, objects: &str) -> Chart {
        let map=format!("osu file format v14\n[Difficulty]\nOverallDifficulty:5\nHPDrainRate:2\n[HitObjects]\n{objects}\n");
        Chart::parse_with_config(
            Path::new("practice.osu"),
            map.as_bytes(),
            Some((PathBuf::new(), None)),
            config,
        )
        .unwrap()
    }
    const CIRCLES: &str = "64,64,1000,1,0\n128,64,1500,1,0\n192,64,2000,1,0";

    #[test]
    fn classic_slider_uses_parts_and_one_eye_extends_preempt() {
        let mut cfg = PlayConfig::standard(0);
        cfg.toggle("CL");
        let slider = "64,64,1000,2,0,L|104:64,1,40";
        let c = chart(&cfg, slider);
        assert_eq!(c.checks[0].len(), 1);
        for (held, grade) in [(true, 300), (false, 100)] {
            let mut g = Game::prepared(&c);
            g.step(
                &c,
                Frame {
                    ms: 1000.,
                    keys: 1,
                    pos: [64., 64.],
                },
            );
            assert_eq!(g.stats.n300, 0);
            g.step(
                &c,
                Frame {
                    ms: 1001.,
                    keys: u8::from(held),
                    pos: [64., 64.],
                },
            );
            g.step(
                &c,
                Frame {
                    ms: c.objects[0].end + 5.,
                    ..g.input
                },
            );
            assert_eq!(g.trace, vec![(0, grade)]);
            assert_eq!(g.stats.possible, c.maximum.points);
            if held {
                assert_eq!(g.stats.score, 985000);
            }
        }
        cfg.toggle("HFR");
        assert!(chart(&cfg, slider).preempt > c.preempt);
    }
    #[test]
    fn classic_blocks_skipping_an_unjudged_note() {
        let mut cfg = PlayConfig::standard(0);
        cfg.toggle("CL");
        for lock in [true, false] {
            cfg.set_value("CL", "classic_note_lock", if lock { 1. } else { 0. });
            let c = chart(&cfg, "64,64,1000,1,0\n250,64,1080,1,0");
            let mut g = Game::prepared(&c);
            g.step(
                &c,
                Frame {
                    ms: 1080.,
                    keys: 1,
                    pos: [250., 64.],
                },
            );
            assert_eq!(g.stats.n300, u32::from(!lock));
        }
    }
    #[test]
    fn a_spinner_turns_with_the_speed_of_the_play() {
        // SpinnerRotationTracker multiplies the turns by the rate, so that the
        // same hand clears a spinner that lasts less with Double Time.
        let turned = |code: Option<&str>, turns: f32| {
            let mut cfg = PlayConfig::standard(0);
            if let Some(code) = code {
                cfg.toggle(code);
            }
            let c = chart(&cfg, "256,192,1000,12,0,4000");
            let mut g = Game::prepared(&c);
            for i in 0..=3000 {
                let a = std::f32::consts::TAU * turns * i as f32 / 3000.;
                g.step(
                    &c,
                    Frame {
                        ms: 1000. + f64::from(i),
                        keys: 1,
                        pos: [256. + 90. * a.cos(), 192. + 90. * a.sin()],
                    },
                );
            }
            g.states[0].spins.progress(100) * 100.
        };
        assert!((turned(None, 6.) - 6.).abs() < 0.02);
        assert!((turned(Some("DT"), 6.) - 9.).abs() < 0.02);
        assert!((turned(Some("HT"), 6.) - 4.5).abs() < 0.02);
    }
    #[test]
    fn classic_misses_a_note_pressed_far_too_early() {
        // LegacyHitPolicy: a press within 400 ms counts, and past the window
        // of a 50 it is a miss. Earlier than that, it does nothing.
        let mut cfg = PlayConfig::standard(0);
        for classic in [false, true] {
            if classic {
                cfg.toggle("CL");
            }
            for note in ["64,64,1000,1,0", "64,64,1000,2,0,L|264:64,1,200"] {
                for (early, missed) in [(250., true), (399., true), (450., false)] {
                    let c = chart(&cfg, note);
                    let mut g = Game::prepared(&c);
                    g.step(
                        &c,
                        Frame {
                            ms: 1000. - early,
                            keys: 1,
                            pos: [64., 64.],
                        },
                    );
                    let head = g.states[0].marks.head;
                    assert_eq!(
                        head.map(|h| h.result),
                        missed.then_some(0),
                        "{note} {early}"
                    );
                }
            }
        }
    }
    #[test]
    fn tapping_filters_edges_including_mouse_bindings_and_preserves_raw_frames() {
        for (code, wrong, right) in [("AL", 4, 2), ("SG", 8, 1)] {
            let mut cfg = PlayConfig::standard(0);
            cfg.toggle(code);
            let c = chart(&cfg, CIRCLES);
            let mut g = Game::prepared(&c);
            for (ms, keys, x) in [
                (100., 2, 64.),
                (200., 0, 64.),
                (1000., 1, 64.),
                (1050., 0, 64.),
                (1500., wrong, 128.),
            ] {
                g.step(
                    &c,
                    Frame {
                        ms,
                        keys,
                        pos: [x, 64.],
                    },
                );
            }
            assert_eq!(g.input.keys, wrong);
            assert_eq!(g.stats.n300, 1);
            g.step(
                &c,
                Frame {
                    ms: 1510.,
                    keys: wrong | right,
                    pos: [128., 64.],
                },
            );
            assert_eq!(g.stats.n300, 2);
        }
    }

    #[test]
    fn alternate_resets_for_break_until_the_next_window() {
        let mut cfg = PlayConfig::standard(0);
        cfg.toggle("AL");
        let c=Chart::parse_with_config(Path::new("break.osu"),b"osu file format v14\n[Events]\n2,1500,4500\n[HitObjects]\n64,64,1000,1,0\n128,64,5000,1,0\n",Some((PathBuf::new(),None)),&cfg).unwrap();
        let mut g = Game::prepared(&c);
        for (ms, keys, x) in [
            (1000., 1, 64.),
            (1100., 0, 64.),
            (4700., 1, 32.),
            (4800., 0, 32.),
            (5000., 1, 128.),
        ] {
            g.step(
                &c,
                Frame {
                    ms,
                    keys,
                    pos: [x, 64.],
                },
            );
        }
        assert_eq!(g.stats.n300, 2);
    }

    #[test]
    fn score_combines_difficulty_and_visibility_once() {
        let mut cfg = PlayConfig::standard(0);
        cfg.toggle("DA");
        cfg.set_value("DA", "OD", 6.);
        cfg.toggle("TC");
        let c = chart(&cfg, "64,64,1000,1,0");
        let mut g = Game::prepared(&c);
        g.step(
            &c,
            Frame {
                ms: 1000.,
                keys: 1,
                pos: [64., 64.],
            },
        );
        assert_eq!(g.stats.score, 510_000);
    }

    #[test]
    fn spun_out_completes_at_multiple_rates_without_input() {
        for bits in [0, mods::DT, mods::HT] {
            let c = chart(
                &PlayConfig::standard(mods::SO | bits),
                "256,192,1000,8,0,3000",
            );
            let mut g = Game::prepared(&c);
            g.step(
                &c,
                Frame {
                    ms: 2000.,
                    ..Frame::default()
                },
            );
            assert!((g.spinner_progress - 0.505).abs() < 0.001);
            g.step(
                &c,
                Frame {
                    ms: 3000.,
                    ..Frame::default()
                },
            );
            assert_eq!((g.stats.n300, g.stats.bonus), (1, 50));
        }
    }

    #[test]
    fn strict_tracking_loses_tail_once_but_allows_later_ticks() {
        let mut cfg = PlayConfig::standard(0);
        cfg.toggle("ST");
        let c = Chart::load_with_config(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/turns.osu"),
            Some((PathBuf::new(), None)),
            &cfg,
        )
        .unwrap();
        let o = &c.objects[0];
        let mut g = Game::prepared(&c);
        let mut ms = o.start;
        while ms <= o.end {
            g.step(
                &c,
                Frame {
                    ms,
                    keys: u8::from(ms != o.start + 50.),
                    pos: slider_position(o, ms),
                },
            );
            if ms == o.start + 50. {
                assert_eq!(g.stats.tail_misses, 1);
                assert_eq!(g.stats.combo, 0);
            }
            ms += 10.;
        }
        assert_eq!((g.stats.tail_misses, g.stats.tail_hits), (1, 0));
        assert_eq!(g.stats.tick_hits as usize + 1, c.checks[0].len());
    }

    #[test]
    fn challenge_limits_use_strict_comparisons_and_head_misses_only() {
        let mut cfg = PlayConfig::standard(0);
        cfg.toggle("MC");
        cfg.set_value("MC", "max_misses", 1.);
        let c = chart(&cfg, CIRCLES);
        let mut g = Game::prepared(&c);
        g.step(
            &c,
            Frame {
                ms: 1200.,
                ..Default::default()
            },
        );
        assert!(!g.health.failed);
        g.step(
            &c,
            Frame {
                ms: 1700.,
                ..Default::default()
            },
        );
        assert!(g.health.failed);
        assert_eq!(g.stats.misses, 2);
        let stats = Stats {
            misses: 1,
            tail_misses: 2,
            tick_misses: 4,
            ..Default::default()
        };
        assert!(!g.challenges.failed(&stats, 900));
        cfg.toggle("MC");
        cfg.toggle("AC");
        let stats = Stats {
            earned: 0,
            possible: 300,
            ..Default::default()
        };
        let r = Rules::new(&chart(&cfg, CIRCLES));
        assert!(!r.failed(&stats, 3000));
        assert!(r.failed(&stats, 2999));
        cfg.set_value("AC", "accuracy_judge_mode", 1.);
        assert!(Rules::new(&chart(&cfg, CIRCLES)).failed(&stats, 3000));
    }
}
