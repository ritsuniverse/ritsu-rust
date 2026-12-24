use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Bindings {
    Standard([u16; 2]),
    Taiko([u16; 4]),
    Catch([u16; 6]),
    Mania([u16; ritsu_contracts::mania_keys::MAX_COLUMNS]),
}

impl Bindings {
    #[cfg(any(windows, test))]
    fn key_mask(self, code: u16) -> Option<u32> {
        let keys: &[u16] = match &self {
            Self::Standard(keys) => keys,
            Self::Taiko(keys) => keys,
            Self::Catch(keys) => keys,
            Self::Mania(keys) => keys,
        };
        keys.iter()
            .position(|key| code != 0 && *key == code)
            .map(|i| 1 << i)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameplayInputKind {
    Move,
    Pen { pressed: bool },
    PenLeave,
    Button { mask: u32, pressed: bool },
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
pub(super) struct HeldButtons(u32);

impl HeldButtons {
    pub(super) fn reset(&mut self, held: u32) {
        self.0 = held;
    }

    pub(super) fn transition(&mut self, mask: u32, pressed: bool) -> Option<GameplayInputKind> {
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
    fn mania_high_bits_are_independent_across_a_render_stall() {
        let start = Instant::now();
        let mut mapping = InputTimeMapping::default();
        mapping.reset(start, 100.);
        let keys = crate::keyboard::ManiaKeys::default();
        let bindings = Bindings::Mania(keys.keys(18).try_into().unwrap());
        let mut held = HeldButtons::default();
        held.reset(1 << 17);
        let events = [
            (0, 186, true),
            (1, 186, false),
            (2, 81, true),
            (2, 186, true),
            (3, 81, false),
            (4, 186, true),
            (5, 186, false),
        ]
        .into_iter()
        .filter_map(|(elapsed, code, pressed)| {
            Some(RawEvent {
                at: start + Duration::from_millis(elapsed),
                physical_pos: [0; 2],
                kind: held.transition(bindings.key_mask(code)?, pressed)?,
            })
        })
        .collect();
        let mapped = mapping.map(events, start + Duration::from_millis(100), 200., 1.);
        let mut mask = 0;
        let mut states = Vec::new();
        for event in mapped {
            let GameplayInputKind::Button {
                mask: edge,
                pressed,
            } = event.kind
            else {
                panic!()
            };
            if pressed {
                mask |= edge;
            } else {
                mask &= !edge;
            }
            states.push((event.ms, mask));
        }
        assert_eq!(
            states,
            [
                (101., 0),
                (102., 1),
                (102., 131073),
                (103., 131072),
                (105., 0)
            ]
        );
    }

    #[test]
    fn taiko_chord_and_repress_keep_lane_and_rate_across_audio_zero() {
        let start = Instant::now();
        let mut mapping = InputTimeMapping::default();
        let mut playback = crate::Playback::new(None);
        playback.origin_ms = -90.;
        playback.rate = 1.5;
        mapping.reset(start, playback.map_ms(0.));
        let bindings = Bindings::Taiko([68, 70, 74, 75]);
        let mut held = HeldButtons::default();
        held.reset(8);
        let events = [
            (0, 75, true),
            (10, 68, true),
            (20, 70, true),
            (20, 74, true),
            (30, 70, true),
            (40, 75, false),
            (60, 75, true),
            (70, 74, false),
            (80, 74, true),
            (100, 90, true),
        ]
        .into_iter()
        .filter_map(|(elapsed, key, pressed)| {
            Some(RawEvent {
                at: start + Duration::from_millis(elapsed),
                physical_pos: [0; 2],
                kind: held.transition(bindings.key_mask(key)?, pressed)?,
            })
        })
        .collect();
        let mapped = mapping.map(
            events,
            start + Duration::from_millis(120),
            playback.map_ms(120.),
            1.,
        );
        let expected = [
            (-75., 1, true),
            (-60., 2, true),
            (-60., 4, true),
            (-30., 8, false),
            (0., 8, true),
            (15., 4, false),
            (30., 4, true),
        ];
        assert_eq!(mapped.len(), expected.len());
        for (event, (time, mask, pressed)) in mapped.iter().zip(expected) {
            assert!((event.ms - time).abs() < 0.001);
            assert_eq!(event.kind, GameplayInputKind::Button { mask, pressed });
        }
        assert_eq!(Bindings::Taiko([75, 74, 70, 68]).key_mask(68), Some(8));
        assert_eq!(Bindings::Standard([90, 88]).key_mask(74), None);
    }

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
