//! The four volumes on the left of the screen, from Ritsu's own volume overlay
//! (osu!, ppy Pty Ltd, MIT). They appear on the first turn of the wheel, which
//! changes nothing yet, and leave after a second.
mod draw;
#[cfg(test)]
mod tests;

use crate::shortcuts::{Command as Cmd, consume, repeat};
use egui::Context;
use ritsu_contracts::volume::{Meter, Mutes};
use ritsu_framework::ui::cue::{self, Cue};

/// In the order of `Meter::ALL`.
pub type Volumes = [f32; 4];

/// Seconds without a move before they leave.
const STAYS: f64 = 1.;
const STEP: f32 = 0.01;
/// Turning on without a pause goes faster and faster.
const FASTER: f32 = 1.8;
const FASTEST: f32 = 5.;
const PAUSE: f64 = 0.15;

/// One turn of the wheel or press of a key, up when it is positive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    pub amount: f32,
    /// From a touchpad: small steps add up.
    pub precise: bool,
}

#[derive(Default)]
struct Knob {
    factor: f32,
    last: Option<f64>,
    /// Asked for, but still less than one percent.
    rest: f32,
    shown: Option<i32>,
}
impl Knob {
    fn turn(&mut self, value: &mut f32, turn: Turn, now: f64) {
        if turn.amount == 0. || !turn.amount.is_finite() {
            return;
        }
        if self.last.is_none_or(|last| now - last >= PAUSE) {
            self.factor = 1.;
        }
        self.last = Some(now);
        let delta = turn.amount * self.factor * STEP;
        self.factor = (self.factor * FASTER).min(FASTEST);
        if turn.precise {
            self.add(value, delta);
        } else {
            set(value, *value + delta.signum() * delta.abs().max(STEP));
        }
    }
    fn add(&mut self, value: &mut f32, delta: f32) {
        self.rest += delta;
        // A hair more than a percent, for sums that fall just short of one.
        let steps = (self.rest / STEP + 0.001 * self.rest.signum()).trunc();
        if steps != 0. {
            self.rest -= steps * STEP;
            set(value, *value + steps * STEP);
        }
    }
}
fn set(value: &mut f32, to: f32) {
    *value = (to.clamp(0., 1.) * 100.).round() / 100.;
}

#[derive(Default)]
pub struct VolumePanel {
    pub mutes: Mutes,
    selected: usize,
    /// Leaves at this time. None: hidden.
    until: Option<f64>,
    hovered: Option<usize>,
    knobs: [Knob; 4],
    ticks: Vec<f32>,
    /// The one selected when its sound was last played.
    heard: Option<usize>,
}

impl VolumePanel {
    pub fn visible(&self) -> bool {
        self.until.is_some()
    }
    pub fn selected(&self) -> Meter {
        Meter::ALL[self.selected]
    }
    /// Shows them, or keeps them a little longer.
    pub fn reveal(&mut self, now: f64) {
        if self.until.is_none() {
            self.selected = 0;
            self.heard = None;
        }
        self.until = Some(now + STAYS);
    }
    /// The next turns are for this volume.
    pub fn select(&mut self, meter: Meter) {
        self.selected = meter as usize;
    }
    /// The one under the pointer, or the selected one.
    pub fn turn(&mut self, volumes: &mut Volumes, turn: Turn, now: f64) {
        if self.until.is_some() {
            let at = self.hovered.unwrap_or(self.selected);
            self.knobs[at].turn(&mut volumes[at], turn, now);
        }
        self.reveal(now);
    }
    pub fn mute(&mut self, meter: Meter, now: f64) {
        let muted = &mut self.mutes[meter as usize];
        *muted = !*muted;
        self.reveal(now);
    }
    /// The shortcuts of the volume.
    pub fn keys(&mut self, ctx: &Context, volumes: &mut Volumes) {
        let now = ctx.input(|i| i.time);
        for (cmd, amount) in [(Cmd::VolumeUp, 1.), (Cmd::VolumeDown, -1.)] {
            if repeat(ctx, cmd) {
                let at = self.hovered.take();
                let precise = false;
                self.turn(volumes, Turn { amount, precise }, now);
                self.hovered = at;
            }
        }
        // Other screens keep these keys while the meters are away.
        if self.visible() {
            for (cmd, step) in [(Cmd::NextMeter, 1), (Cmd::PreviousMeter, 3)] {
                if consume(ctx, cmd) {
                    self.selected = (self.selected + step) % 4;
                    self.reveal(now);
                }
            }
        }
        if consume(ctx, Cmd::Mute) {
            self.mute(Meter::Master, now);
            let muted = self.mutes[Meter::Master as usize];
            cue::play(ctx, if muted { Cue::Off } else { Cue::On });
        }
    }
    /// Loudness of each tick to play since the last call.
    pub fn take_ticks(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.ticks)
    }
}
