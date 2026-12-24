//! A display-only lead-in. Neither the simulation nor replay v2 sees negative
//! timestamps. After handoff, audio and live::time own the offset as usual.
use ritsu_core::Chart;
use std::time::Instant;

#[derive(Default)]
pub enum Intro {
    #[default]
    Off,
    Running {
        anchor: Instant,
        start: f64,
        rate: f64,
    },
    Paused(f64, f64),
}

impl Intro {
    pub fn new(chart: &Chart, now: Instant) -> Self {
        let start = (chart.objects[0].start - chart.preempt.max(2000.)).min(0.);
        if start < 0. {
            Self::Running {
                anchor: now,
                start,
                rate: chart.config.rate(),
            }
        } else {
            Self::Off
        }
    }

    pub fn active(&self) -> bool {
        !matches!(self, Self::Off)
    }

    pub fn pause(&mut self, now: Instant) {
        if let Self::Running {
            anchor,
            start,
            rate,
        } = *self
        {
            // If pause arrives just before the handoff frame, keep audio
            // stopped and perform the handoff on the first resumed tick.
            *self = Self::Paused((start + elapsed(anchor, now) * rate).min(0.), rate);
        }
    }

    pub fn resume(&mut self, now: Instant) {
        if let Self::Paused(start, rate) = *self {
            *self = Self::Running {
                anchor: now,
                start,
                rate,
            };
        }
    }

    pub fn tick(&mut self, now: Instant) -> Option<f64> {
        match *self {
            Self::Off => None,
            Self::Paused(ms, _) => Some(ms),
            Self::Running {
                anchor,
                start,
                rate,
            } => {
                let ms = start + elapsed(anchor, now) * rate;
                if ms < 0. {
                    Some(ms)
                } else {
                    *self = Self::Off;
                    None
                }
            }
        }
    }
}

fn elapsed(anchor: Instant, now: Instant) -> f64 {
    now.saturating_duration_since(anchor).as_secs_f64() * 1000.
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritsu_core::{Game, Settings};
    use std::{path::Path, time::Duration};

    #[test]
    fn approach_pause_retry_and_audio_handoff() {
        let mut chart = Chart::load_with_media(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/warmup.osu"),
            Some((Default::default(), None)),
        )
        .unwrap();
        let base = Instant::now();
        let at = |ms| base + Duration::from_millis(ms);
        assert!(!Intro::new(&chart, base).active());
        chart.objects[0].start = 300.;
        chart.objects[0].combo_start = 300.;
        chart.preempt = 1200.;
        let mut intro = Intro::new(&chart, base);
        let mut game = Game::prepared(&chart);
        assert_eq!(intro.tick(base), Some(-1700.));
        game.prepare_objects(&chart, intro.tick(at(799)).unwrap());
        assert!(game.visible_objects().is_empty());
        intro.pause(at(800));
        game.prepare_objects(&chart, intro.tick(at(3800)).unwrap());
        assert_eq!(game.visible_objects().len(), 1);
        assert!(game.trace.is_empty());
        assert_eq!(game.input.ms, 0.);
        intro.resume(at(3800));
        assert_eq!(intro.tick(at(4699)), Some(-1.));
        assert_eq!(intro.tick(at(4700)), None);
        assert!(!intro.active());
        for offset_ms in [-100, 0, 100] {
            let settings = Settings {
                offset_ms,
                ..Default::default()
            };
            assert_eq!(
                crate::live::time(&settings, 0., &chart, 1.),
                (-offset_ms).max(0) as f64
            );
        }
        let mut retry = Intro::new(&chart, at(5000));
        assert_eq!(retry.tick(at(5000)), Some(-1700.));
        retry.pause(at(6800));
        assert_eq!(retry.tick(at(7000)), Some(0.));
        retry.resume(at(7100));
        assert_eq!(retry.tick(at(7100)), None);
        chart.preempt = 2500.;
        assert_eq!(Intro::new(&chart, base).tick(base), Some(-2200.));
        chart.config.mods = ritsu_contracts::mods::DT;
        let mut fast = Intro::new(&chart, base);
        fast.pause(at(400));
        fast.resume(at(900));
        assert_eq!(fast.tick(at(1000)), Some(-1450.));
        chart.config.mods = ritsu_contracts::mods::HT;
        assert_eq!(Intro::new(&chart, base).tick(at(1000)), Some(-1450.));
    }
}
