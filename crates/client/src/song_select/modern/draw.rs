//! Panels and text shared by the parts of the screen.
use egui::{Align2, Color32, Painter, Pos2, Rect, Ui, pos2, vec2};
use ritsu_framework::ui::{Label, Panel, Region, SLANT};

pub(crate) const HEAD: Color32 = Color32::from_rgba_premultiplied(23, 22, 31, 235);
pub(crate) const NAMED: Color32 = Color32::from_rgba_premultiplied(45, 42, 61, 245);
pub(crate) const BLOCK: Color32 = Color32::from_rgba_premultiplied(33, 31, 44, 240);
pub(crate) const DARK: Color32 = Color32::from_rgba_premultiplied(22, 21, 30, 224);
/// Text that supports a title.
pub(crate) const SOFT: Color32 = Color32::from_rgb(201, 197, 221);
pub(crate) const ARTIST: Color32 = Color32::from_rgb(217, 212, 238);

/// White over what is behind, like the page: egui's own takes light as linear.
pub(crate) const fn white(alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(alpha, alpha, alpha, alpha)
}

/// The bottom of the area stays in place, the rest leans to the right.
pub(crate) fn leaning(area: Rect) -> Rect {
    area.with_max_x(area.right() + SLANT * area.height())
}

/// Leans around its middle.
pub(crate) fn slanted(area: Rect) -> Rect {
    area.expand2(vec2(0.5 * SLANT * area.height(), 0.))
}

/// A block of the left column. The first ones come from outside the window.
pub(crate) fn block(p: &Painter, area: Rect, fill: Color32, u: f32) {
    let first = area.left() <= p.clip_rect().left() + 0.1;
    let area = if first {
        area.with_min_x(area.left() - 6. * u)
    } else {
        area
    };
    Panel::new(fill)
        .rounded(0.6 * u)
        .slanted()
        .paint(p, Region::new(leaning(area)));
}

/// Text from a point to a limit, on its middle line. Returns its right side.
pub(crate) fn line(p: &Painter, at: Pos2, right: f32, label: Label, text: &str) -> f32 {
    if right <= at.x || text.is_empty() {
        return at.x;
    }
    let half = label.line_height();
    let cell = Rect::from_min_max(pos2(at.x, at.y - half), pos2(right, at.y + half));
    label
        .paint(p, Region::new(cell), Align2::LEFT_CENTER, text)
        .right()
}

/// Pieces of one value side by side.
pub(crate) fn pieces(
    p: &Painter,
    at: Pos2,
    right: f32,
    label: Label,
    gap: f32,
    list: &[(String, Color32)],
) -> f32 {
    let mut x = at.x;
    for (text, ink) in list {
        x = line(p, pos2(x, at.y), right, label.ink(*ink), text) + gap;
    }
    x - gap
}

/// The same screen, fainter.
pub(crate) fn faded(ui: &mut Ui, opacity: f32) -> Ui {
    let area = egui::UiBuilder::new().max_rect(ui.max_rect());
    let mut child = ui.new_child(area);
    child.set_clip_rect(ui.clip_rect());
    child.multiply_opacity(opacity);
    child
}
