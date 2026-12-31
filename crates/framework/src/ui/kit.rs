//! Ritsu 4.0 controls. The caller gives a rectangle and the grid unit, the
//! control draws itself and reports what changed. Every one works with the
//! pointer and the keyboard, and none knows about the game.
mod bubble;
mod button;
mod choice;
mod field;
mod list;
mod menu;
mod number;
mod scroll;
mod select;
mod slider;
mod switch;
mod tip;

pub use bubble::Bubble;
pub use button::{Button, Kind};
pub use choice::Choice;
pub use field::Field;
pub use list::{List, Listed, Picked};
pub use menu::{Entry, Menu};
pub use number::Typed;
pub use scroll::Scroll;
pub use select::Select;
pub use slider::{Range, Slider};
pub use switch::Switch;
pub(super) use tip::wrap;
pub use tip::{hint, tip};

use super::{Label, Panel, Region, colors::*, controls, motion, press::press_with};
use egui::{Align2, CursorIcon, Id, Rect, Sense, Ui, pos2, vec2};

/// Background and name of a settings row. Returns the free part on the right.
pub fn row(ui: &Ui, id: Id, rect: Rect, u: f32, name: &str) -> Region {
    let over = motion::toggle(
        ui.ctx(),
        id.with("row"),
        ui.rect_contains_pointer(rect),
        0.12,
    );
    Panel::new(SURFACE.lerp_to_gamma(RAISED, over))
        .rounded(0.8 * u)
        .paint(ui.painter(), Region::new(rect));
    let inner = Region::new(rect).pad_xy(1.6 * u, 0.);
    let named = Label::new(1.7 * u, TEXT).paint(ui.painter(), inner, Align2::LEFT_CENTER, name);
    Region::new(
        inner
            .rect
            .with_min_x((named.right() + 1.2 * u).min(inner.rect.right())),
    )
}

/// Gold arrow next to a changed value. Clicking it restores the usual one.
pub fn reset(ui: &Ui, id: Id, right: egui::Pos2, u: f32) -> bool {
    let rect = Rect::from_center_size(right - vec2(1.2 * u, 0.), vec2(2.4, 2.4) * u);
    let shape = Panel::new(HOVER).rounded(0.5 * u);
    // Not a stop of its own for Tab: the control resets with Delete.
    let hit = press_with(ui, id.with("reset"), &shape, rect, Sense::CLICK);
    let p = ui.painter();
    if hit.hover > 0. {
        Panel::new(HOVER.gamma_multiply(hit.hover))
            .rounded(0.5 * u)
            .paint(p, Region::new(rect));
    }
    controls::icon_scaled(p, rect.center(), controls::Icon::Reset, GOLD, 0.085 * u);
    tip(ui, &hit, u, "Reset");
    hit.clicked
}

fn chevron(ui: &Ui, right: egui::Pos2, u: f32, color: egui::Color32) {
    let at = pos2(right.x - 1.6 * u, right.y);
    controls::icon_scaled(ui.painter(), at, controls::Icon::Down, color, 0.09 * u);
}

fn text_cursor(ui: &Ui) {
    ui.ctx().set_cursor_icon(CursorIcon::Text);
}

#[cfg(test)]
mod tests;
