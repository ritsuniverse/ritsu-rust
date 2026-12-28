use super::super::motion;
use super::super::{
    Label, Panel, Press, Region,
    colors::*,
    controls,
    cue::{self, Cue, Voice},
    press,
};
use egui::emath::TSTransform;
use egui::{Align2, Color32, Id, Rect, Ui, vec2};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Normal,
    /// The one expected next step.
    Primary,
    /// Removes something.
    Danger,
}

#[must_use]
pub struct Button<'a> {
    text: &'a str,
    fill: Color32,
    over: Color32,
    ink: Color32,
    icon: Option<controls::Icon>,
    slanted: bool,
    enabled: bool,
}

impl<'a> Button<'a> {
    pub fn new(text: &'a str, kind: Kind) -> Self {
        let (fill, over, ink) = match kind {
            Kind::Normal => (CONTROL, HOVER, TEXT),
            Kind::Primary => (PINK, Color32::from_rgb(255, 133, 188), INK),
            Kind::Danger => (
                Color32::from_rgb(184, 50, 79),
                Color32::from_rgb(210, 64, 92),
                TEXT,
            ),
        };
        Self {
            text,
            fill,
            over,
            ink,
            icon: None,
            slanted: false,
            enabled: true,
        }
    }

    /// Another colour, for the main action of a screen that has its own.
    pub fn color(mut self, fill: Color32, ink: Color32) -> Self {
        self.fill = fill;
        self.over = fill.lerp_to_gamma(Color32::WHITE, 0.22);
        self.ink = ink;
        self
    }

    pub fn icon(mut self, icon: controls::Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn slanted(mut self) -> Self {
        self.slanted = true;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn show(self, ui: &Ui, id: Id, rect: Rect, u: f32) -> Press {
        let shape = |fill| {
            let panel = Panel::new(fill).rounded(0.8 * u);
            if self.slanted { panel.slanted() } else { panel }
        };
        let sense = if self.enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        };
        let mut hit = press::press_with(ui, id, &shape(self.fill), rect, sense);
        if self.enabled {
            cue::voice(ui.ctx(), id, Voice::BUTTON);
        } else if hit.response.hovered() && ui.input(|i| i.pointer.primary_clicked()) {
            cue::play(ui.ctx(), Cue::Refused);
        }
        let (fade, hover) = if self.enabled {
            (1., hit.hover)
        } else {
            hit.clicked = false;
            (0.45, 0.)
        };
        let down = self.enabled && hit.response.is_pointer_button_down_on();
        let size = motion::squash(ui.ctx(), id, down, hover);
        let start = motion::mark(ui.ctx(), ui.layer_id());
        let p = ui.painter();
        let fill = self.fill.lerp_to_gamma(self.over, hover);
        shape(fill.gamma_multiply(fade)).paint(p, Region::new(rect));
        hit.ring(p, shape(fill), rect, u);
        let ink = self.ink.gamma_multiply(fade);
        let mut cell = Region::new(rect).pad_xy(1.2 * u, 0.).rect;
        let label = Label::new(1.7 * u, ink).bold();
        if let Some(icon) = self.icon {
            let width = label
                .measure(ui.ctx(), self.text)
                .x
                .min(cell.width() - 2.6 * u);
            let left = rect.center() - vec2((width + 2.6 * u) * 0.5, 0.);
            controls::icon_scaled(p, left + vec2(0.9 * u, 0.), icon, ink, 0.1 * u);
            cell.min.x = left.x + 2.6 * u;
            label.paint(p, Region::new(cell), Align2::LEFT_CENTER, self.text);
        } else {
            label.paint(p, Region::new(cell), Align2::CENTER_CENTER, self.text);
        }
        let by = TSTransform::new(rect.center().to_vec2() * (1. - size), size);
        motion::place(ui.ctx(), ui.layer_id(), start, by);
        hit
    }
}
