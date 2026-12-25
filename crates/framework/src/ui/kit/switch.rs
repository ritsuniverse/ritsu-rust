use super::super::{
    Panel, Region,
    colors::*,
    cue::{self, Cue, Voice},
    motion, press,
};
use super::{reset, row};
use egui::{Align2, Id, Key, Modifiers, Rect, Ui, vec2};

/// On or off. The whole row reacts, not just the small shape.
#[must_use]
pub struct Switch<'a> {
    name: &'a str,
    usual: Option<bool>,
    tip: &'a str,
    bare: bool,
    within: bool,
}

impl<'a> Switch<'a> {
    pub const fn new(name: &'a str) -> Self {
        Self {
            name,
            usual: None,
            tip: "",
            bare: false,
            within: false,
        }
    }

    /// Only the small shape, for a line that already names it. `rect` is
    /// 4.8 × 2.2 units.
    pub const fn bare() -> Self {
        let mut switch = Self::new("");
        switch.bare = true;
        switch
    }

    /// Its row is painted by the caller, with the name and the reset arrow.
    /// The whole of it still reacts, and Delete restores the usual value.
    pub const fn within() -> Self {
        let mut switch = Self::new("");
        switch.within = true;
        switch
    }

    /// Explains it after a short pause.
    pub const fn tip(mut self, tip: &'a str) -> Self {
        self.tip = tip;
        self
    }

    /// Shows a reset arrow when the value differs.
    pub const fn usual(mut self, value: bool) -> Self {
        self.usual = Some(value);
        self
    }

    pub fn show(self, ui: &Ui, id: Id, rect: Rect, u: f32, value: &mut bool) -> bool {
        let before = *value;
        let round = if self.bare { 1.1 } else { 0.8 };
        let shape = Panel::new(SURFACE).rounded(round * u);
        let hit = press(ui, id, &shape, rect);
        cue::voice(ui.ctx(), id, Voice(Some(Cue::Hover), None));
        *value ^= hit.clicked;
        let free = if self.bare {
            Region::new(rect)
        } else if self.within {
            Region::new(rect).pad_xy(1.6 * u, 0.)
        } else {
            row(ui, id, rect, u, self.name)
        };
        let track = free.anchor(Align2::RIGHT_CENTER, vec2(4.8, 2.2) * u);
        if let Some(usual) = self.usual
            && *value != usual
        {
            let delete =
                hit.focused && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete));
            let arrow = track.rect.left_center() - vec2(0.8 * u, 0.);
            if delete || !self.within && reset(ui, id, arrow, u) {
                *value = usual;
            }
        }
        let on = motion::animate(
            ui.ctx(),
            id.with("on"),
            f32::from(*value),
            0.,
            0.2,
            motion::out_quint,
        );
        let edge = LILAC.lerp_to_gamma(TEXT, 0.35 * hit.hover);
        Panel::new(edge.gamma_multiply(on))
            .rounded(1.1 * u)
            .border(0.3 * u, edge)
            .paint(ui.painter(), track);
        hit.ring(ui.painter(), shape, rect, u);
        super::tip(ui, &hit, u, self.tip);
        if *value != before {
            cue::play(ui.ctx(), if *value { Cue::On } else { Cue::Off });
        }
        *value != before
    }
}
