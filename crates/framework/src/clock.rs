// Inspired by Torii's InterpolatingFramedClock and DecouplingFramedClock
// (ppy Pty Ltd, MIT: docs/LICENCE-ppy.txt). The source is a submitted-sample
// position rather than a hardware playhead, so compensation is estimated.
use std::time::Instant;

#[derive(Clone, Copy, Default)]
pub(super) struct PlaybackClock {
    pub(super) tick: Option<Instant>,
    position_ms: f64,
    last_source_ms: f64,
    last_source_update: Option<Instant>,
    started: bool,
    ended: bool,
}

impl PlaybackClock {
    pub(super) fn restart(&mut self, now: Instant) {
        *self = Self {
            tick: Some(now),
            ..Self::default()
        };
    }

    pub(super) fn pause(&mut self) {
        self.tick = None;
    }

    pub(super) fn resume(&mut self, now: Instant) {
        self.tick = Some(now);
        self.last_source_update = self.started.then_some(now);
    }

    pub(super) fn sample(
        &mut self,
        now: Instant,
        source_ms: f64,
        drained: bool,
        duration_ms: f64,
        buffer_ms: f64,
    ) -> f64 {
        let Some(previous) = self.tick.replace(now) else {
            // Merely reading the paused position must not resume the clock.
            self.tick = None;
            return self.position_ms;
        };
        let interval = now.saturating_duration_since(previous).as_secs_f64() * 1000.0;

        if drained && !self.ended {
            // The final buffer may still be playing even though the source
            // queue is empty. Continue in real time through the post-roll.
            self.position_ms = (self.position_ms + interval).max(duration_ms - buffer_ms);
            self.ended = true;
        } else if self.ended {
            self.position_ms += interval;
        } else {
            if source_ms > self.last_source_ms {
                self.last_source_ms = source_ms.min(duration_ms);
                self.last_source_update = Some(now);
                if !self.started {
                    // Start on the audio thread's first progress, excluding
                    // the estimated queued audio rather than the file load.
                    self.position_ms = (source_ms - buffer_ms).max(0.0);
                    self.started = true;
                    return self.position_ms;
                }
            }

            // A source position usually changes only once per output buffer.
            // Extrapolate between observations without treating repeated
            // samples as a stalled hardware clock.
            if let Some(last_update) = self.last_source_update {
                let age = now.saturating_duration_since(last_update).as_secs_f64() * 1000.0;
                let measured = (self.last_source_ms - buffer_ms + age.min(buffer_ms)).max(0.0);
                let predicted = self.position_ms + interval;
                let error = measured - predicted;
                let corrected = if error.abs() > (1000.0 / 30.0_f64).max(buffer_ms * 2.0) {
                    measured
                } else {
                    // Torii uses a 50 ms recovery half-life to remove drift.
                    predicted + error * (1.0 - 2.0_f64.powf(-interval / 50.0))
                };
                self.position_ms = self.position_ms.max(corrected);
            }
        }
        self.position_ms
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn smooth_clock_follows_quantized_audio_without_reversing() {
        let start = Instant::now();
        let mut clock = PlaybackClock::default();
        clock.restart(start);
        let mut previous = 0.0;
        for t in (0..1000).step_by(2) {
            let time = start + Duration::from_millis(t);
            // Audio callback submits a buffer every 20 ms, starting at t=20.
            let source = (t / 20) as f64 * 20.0;
            let position = clock.sample(time, source, false, 2000.0, 20.0);
            assert!(position >= previous, "t={t}: {position} < {previous}");
            if t > 100 {
                assert!((position - (t as f64 - 20.0)).abs() < 5.0);
            }
            previous = position;
        }
    }

    #[test]
    fn pause_resume_retry_and_tail_keep_a_monotonic_clock() {
        let start = Instant::now();
        let mut clock = PlaybackClock::default();
        clock.restart(start);
        let sample = |clock: &mut PlaybackClock, t, source, drained| {
            clock.sample(
                start + Duration::from_millis(t),
                source,
                drained,
                100.0,
                10.0,
            )
        };
        assert_eq!(sample(&mut clock, 10, 10.0, false), 0.0);
        let paused = sample(&mut clock, 50, 50.0, false);
        clock.pause();
        assert_eq!(sample(&mut clock, 300, 50.0, false), paused);
        clock.resume(start + Duration::from_millis(300));
        assert!(sample(&mut clock, 320, 70.0, false) > paused);
        let tail = sample(&mut clock, 350, 100.0, true);
        assert!(tail >= 90.0);
        assert_eq!(sample(&mut clock, 450, 100.0, true), tail + 100.0);
        clock.restart(start + Duration::from_millis(450));
        assert_eq!(sample(&mut clock, 450, 0.0, false), 0.0);
    }

    #[test]
    fn large_audio_stalls_do_not_run_the_game_clock_indefinitely() {
        let start = Instant::now();
        let mut clock = PlaybackClock::default();
        clock.restart(start);
        for t in (0..1000).step_by(10) {
            let source = (t.min(100) / 10) as f64 * 10.0;
            let position = clock.sample(
                start + Duration::from_millis(t),
                source,
                false,
                2000.0,
                10.0,
            );
            assert!(position < 140.0);
        }
    }
}
