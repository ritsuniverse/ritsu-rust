//! Back, then what can be done with the selected beatmap.
use super::draw::slanted;
use crate::chips::Chips;
use egui::{Align2, Color32, Id, Rect, Sense, Ui, pos2, vec2};
use ritsu_framework::ui::{
    Gradient, Label, Panel, Region,
    colors::*,
    cue::{self, Voice},
    drawing::{self, Drawing},
    kit, press, press_with,
};
use ritsu_lang::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Module {
    Mods,
    Random,
    Queue,
    Collections,
    Options,
    Edit,
    /// In place of the others while the mods are chosen.
    Reset,
    Done,
}

impl Module {
    pub const ALL: [Self; 6] = [
        Self::Mods,
        Self::Random,
        Self::Queue,
        Self::Collections,
        Self::Options,
        Self::Edit,
    ];
    fn look(self) -> (&'static str, Drawing, u32) {
        match self {
            Self::Mods => (tr("select.mods"), drawing::MODS, 0xb2ff66),
            Self::Random => (tr("select.random"), drawing::SHUFFLE, 0x66ccff),
            Self::Queue => (tr("select.queue"), drawing::QUEUE, 0xffd966),
            Self::Collections => (tr("select.collections"), drawing::BOOK, 0xff9966),
            Self::Options => (tr("select.options"), drawing::GEAR, 0x8c66ff),
            Self::Edit => (tr("select.edit"), drawing::WINDOW, 0xcdb0fb),
            Self::Reset => (tr("mods.reset"), drawing::UNDO, 0xff6666),
            Self::Done => (tr("mods.done"), drawing::CHECK, 0xb2ff66),
        }
    }
    fn hint(self) -> &'static str {
        match self {
            Self::Mods => tr("select.mods_tip"),
            Self::Collections => tr("select.collections_tip"),
            Self::Edit => tr("select.edit_tip"),
            Self::Random => tr("select.random_tip"),
            Self::Reset => tr("mods.reset_mods"),
            _ => "",
        }
    }
    /// Left and right click, for this frame.
    pub fn show(
        self,
        ui: &Ui,
        area: Rect,
        u: f32,
        key: &str,
        badge: usize,
        enabled: bool,
    ) -> (bool, bool) {
        let (name, icon, hex) = self.look();
        let color = Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8);
        let id = Id::new(("song-footer", self as u8));
        let shape = Panel::new(RAISED).corners([u, u, 0., 0.]).slanted();
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let hit = press_with(ui, id, &shape, slanted(area), sense);
        if enabled {
            cue::voice(ui.ctx(), id, Voice::BUTTON);
        }
        let light = if enabled { hit.hover } else { 0. };
        let area = area.with_min_y(area.top() - 0.8 * u * light);
        let shown = slanted(area);
        let mut p = ui.painter().clone();
        if !enabled {
            p.multiply_opacity(0.45);
        }
        let fill = RAISED.lerp_to_gamma(CONTROL, light);
        shape
            .shadow(vec2(0., 0.), u, Color32::from_black_alpha(80))
            .paint(&p, Region::new(shown));
        // The line in its colour, then the rest of the same shape above it.
        let line = (0.6 * u).max(2.);
        Panel::new(color)
            .corners([u, u, 0., 0.])
            .slanted()
            .paint(&p, Region::new(shown));
        let above = shown.with_max_y(shown.bottom() - line);
        let inner = p.with_clip_rect(above.intersect(p.clip_rect()));
        Panel::new(fill)
            .corners([u, u, 0., 0.])
            .slanted()
            .paint(&inner, Region::new(shown));

        let label = Label::new(1.6 * u, TEXT);
        let middle = area.center().y - 0.4 * u;
        let wide = area.width() > 7. * u;
        let at = if wide {
            pos2(area.center().x + 0.3 * u, middle - 1.75 * u)
        } else {
            pos2(area.center().x, middle)
        };
        icon.paint(&p, at, 2.6 * u, color, 0.);
        if wide {
            let cell = Rect::from_center_size(
                pos2(area.center().x, middle + 1.25 * u),
                vec2(area.width() - 0.6 * u, 2.6 * u),
            );
            label.paint(&p, Region::new(cell), Align2::CENTER_CENTER, name);
        }
        if badge > 0 {
            let label = Label::new(1.4 * u, Color32::from_rgb(29, 24, 4))
                .weight(800)
                .tabular();
            let text = badge.to_string();
            let width = (label.measure(ui.ctx(), &text).x + 1.2 * u).max(2.4 * u);
            let cell = Rect::from_min_size(
                pos2(area.right() - 0.6 * u - width, area.top() - 0.8 * u),
                vec2(width, 2.4 * u),
            );
            Panel::new(color)
                .rounded(1.2 * u)
                .paint(&p, Region::new(cell));
            label.at(&p, cell.center(), Align2::CENTER_CENTER, &text);
        }
        hit.ring(&p, shape, shown, u);
        let hint = self.hint();
        let text = match (hint.is_empty(), key.is_empty()) {
            (true, _) => format!("{name}  {key}"),
            (_, true) => hint.to_owned(),
            _ => format!("{key}  {hint}"),
        };
        kit::tip(ui, &hit, u, &text);
        (enabled && hit.clicked, enabled && hit.secondary)
    }
}

/// The chosen mods, over their button.
pub(super) fn bubble(ui: &Ui, button: Rect, u: f32, mods: &[String]) {
    if mods.is_empty() {
        return;
    }
    let p = ui.painter();
    let chips = Chips::new(ui.ctx(), u, mods, 60. * u, 5);
    let width = chips.width(ui.ctx()) + 1.8 * u;
    let cell = Rect::from_min_size(
        pos2(button.left() + 1. * u, button.top() - 3.7 * u),
        vec2(width.max(8. * u), 3.2 * u),
    );
    Panel::new(RAISED)
        .rounded(0.7 * u)
        .slanted()
        .shadow(vec2(0., 0.2 * u), 0.8 * u, Color32::from_black_alpha(110))
        .paint(p, Region::new(slanted(cell)));
    chips.paint(p, cell.left() + 0.9 * u, cell.center().y);
}

pub(super) fn back(ui: &Ui, area: Rect, u: f32) -> bool {
    let p = ui.painter();
    let shape = Panel::new(PINK).rounded(u).slanted();
    let shown = slanted(area);
    let hit = press(ui, Id::new("song-back"), &shape, shown);
    cue::voice(ui.ctx(), hit.response.id, Voice::BUTTON);
    let lit = |r: u8, g: u8, b: u8| {
        let gain = 1. + 0.15 * hit.hover;
        let up = |c: u8| (f32::from(c) * gain).min(255.) as u8;
        Color32::from_rgb(up(r), up(g), up(b))
    };
    shape
        .gradient(Gradient::horizontal(lit(222, 49, 174), lit(255, 102, 196)))
        .paint(p, Region::new(shown));
    let label = Label::new(2. * u, TEXT).bold();
    let name = tr("select.back");
    let width = label.measure(ui.ctx(), name).x;
    let start = area.center().x - (width + 3.7 * u) * 0.5;
    let y = area.center().y;
    drawing::BACK.paint(p, pos2(start + 1.15 * u, y), 2.3 * u, TEXT, 0.);
    label.at(p, pos2(start + 3.7 * u, y), Align2::LEFT_CENTER, name);
    hit.ring(p, shape, shown, u);
    kit::tip(ui, &hit, u, &format!("{name}  Esc"));
    hit.clicked
}
