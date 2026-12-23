use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameplayInputKind {
    Move,
    Pen { pressed: bool },
    PenLeave,
    Button { mask: u8, pressed: bool },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GameplayInput {
    pub ms: f64,
    pub pos: [f32; 2],
    pub kind: GameplayInputKind,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct RawEvent {
    pub at: Instant,
    pub physical_pos: [i32; 2],
    pub kind: GameplayInputKind,
}

#[derive(Default)]
pub(super) struct InputTimeMapping {
    previous: Option<(Instant, f64)>,
}

impl InputTimeMapping {
    pub(super) fn reset(&mut self, now: Instant, ms: f64) {
        self.previous = Some((now, ms));
    }

    /// Interpolate between actual audio-clock observations, preserving event
    /// order and timing across a render stall without extrapolating beyond the
    /// current audio clock.
    pub(super) fn map(
        &mut self,
        events: Vec<RawEvent>,
        now: Instant,
        ms: f64,
        scale: f32,
    ) -> Vec<GameplayInput> {
        let scale = scale.max(f32::EPSILON);
        let (previous, previous_ms) = self.previous.unwrap_or((now, ms));
        let interval = now.saturating_duration_since(previous).as_secs_f64();
        self.reset(now, ms);
        let mut last_ms = previous_ms.min(ms);
        events
            .into_iter()
            .map(|event| {
                let elapsed = event.at.saturating_duration_since(previous).as_secs_f64();
                let fraction = if interval == 0.0 {
                    1.0
                } else {
                    (elapsed / interval).clamp(0.0, 1.0)
                };
                let mapped = (previous_ms + (ms - previous_ms) * fraction)
                    .max(last_ms)
                    .min(ms);
                last_ms = mapped;
                GameplayInput {
                    ms: mapped,
                    pos: [
                        event.physical_pos[0] as f32 / scale,
                        event.physical_pos[1] as f32 / scale,
                    ],
                    kind: event.kind,
                }
            })
            .collect()
    }
}

/// A repeated key-down (including keyboard autorepeat) must not produce an
/// extra hit. Beginning with held keys blocked also protects retry/resume.
#[derive(Default)]
pub(super) struct HeldButtons(u8);

impl HeldButtons {
    pub(super) fn reset(&mut self, held: u8) {
        self.0 = held;
    }

    pub(super) fn transition(&mut self, mask: u8, pressed: bool) -> Option<GameplayInputKind> {
        if (self.0 & mask != 0) == pressed {
            return None;
        }
        if pressed {
            self.0 |= mask;
        } else {
            self.0 &= !mask;
        }
        Some(GameplayInputKind::Button { mask, pressed })
    }
}

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub(super) use windows::{Capture, pen_message};

/// Last Windows Ink surface aspect ratio and optional tip pressure in percent.
pub fn tablet_status() -> Option<(f32, Option<f32>)> {
    #[cfg(windows)]
    return windows::tablet_status();
    #[cfg(not(windows))]
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn long_render_frame_preserves_press_and_release_times() {
        let start = Instant::now();
        let mut mapping = InputTimeMapping::default();
        mapping.reset(start, 1000.0);
        let events = [(7, true), (15, false), (103, true), (108, false)]
            .into_iter()
            .map(|(elapsed, pressed)| RawEvent {
                at: start + Duration::from_millis(elapsed),
                physical_pos: [160, 280],
                kind: GameplayInputKind::Button { mask: 1, pressed },
            })
            .collect();
        let mapped = mapping.map(events, start + Duration::from_millis(120), 1120.0, 2.0);
        let expected = [1007.0, 1015.0, 1103.0, 1108.0];
        for (event, time) in mapped.iter().zip(expected) {
            assert!((event.ms - time).abs() < 0.001);
            assert_eq!(event.pos, [80.0, 140.0]);
        }
    }

    #[test]
    fn stalled_and_reset_audio_clocks_do_not_create_future_events() {
        let start = Instant::now();
        let mut mapping = InputTimeMapping::default();
        mapping.reset(start, 900.0);
        let event = RawEvent {
            at: start + Duration::from_millis(10),
            physical_pos: [0, 0],
            kind: GameplayInputKind::Move,
        };
        let mapped = mapping.map(vec![event], start + Duration::from_millis(30), 900.0, 1.0);
        assert_eq!(mapped[0].ms, 900.0);
        mapping.reset(start + Duration::from_millis(40), 0.0);
        let mapped = mapping.map(vec![event], start + Duration::from_millis(50), 10.0, 1.0);
        assert_eq!(mapped[0].ms, 0.0);
    }

    #[test]
    fn held_keys_and_autorepeat_do_not_create_extra_presses() {
        let mut buttons = HeldButtons::default();
        buttons.reset(1);
        assert_eq!(buttons.transition(1, true), None);
        assert!(buttons.transition(1, false).is_some());
        assert!(buttons.transition(1, true).is_some());
        assert_eq!(buttons.transition(1, true), None);
        assert!(buttons.transition(2, true).is_some());
        assert!(buttons.transition(1, false).is_some());
        assert!(buttons.transition(2, false).is_some());
    }
}
