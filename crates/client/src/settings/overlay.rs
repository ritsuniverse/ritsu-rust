//! egui's own controls in the colours of the settings, for the Interface
//! Workshop until it has its 4.0 screen. Its lengths are in a 768-unit-high
//! space, converted to points by `unit`.
use crate::presentation::lazer::{BOLD, REGULAR};
use crate::theme::*;
use egui::{Color32, Context, FontFamily, FontId, Rect, TextStyle, Ui, vec2};

const POPUP: Color32 = Color32::from_rgb(34, 32, 45);
pub(super) const ROW: Color32 = SURFACE;
pub(super) const VIOLET: Color32 = Color32::from_rgb(140, 102, 255);
pub(super) const BUTTON: Color32 = Color32::from_rgb(89, 51, 204);
const SIDE: Color32 = Color32::from_rgb(15, 14, 22);
const STRONG: &str = "settings-strong";

/// Points per C# unit: 1.406 on a 1080-point-high window.
pub(super) fn unit(ctx: &Context) -> f32 {
    let size = ctx.screen_rect().size();
    (size.y / 768.).min(size.x / 760.).clamp(0.9, 2.5)
}

/// Shared by the drawer and its popups, which start from the global style.
pub(super) fn style(ui: &mut Ui, width: f32) {
    let u = unit(ui.ctx());
    let families = ui.ctx().fonts(|f| f.families());
    let pick = |name: &'static str| {
        let family = FontFamily::Name(name.into());
        if families.contains(&family) {
            family
        } else {
            FontFamily::Proportional
        }
    };
    let (regular, bold) = (pick(REGULAR), pick(BOLD));
    let style = ui.style_mut();
    for (kind, size, least, family) in [
        (TextStyle::Small, 9.5, 10., &regular),
        (TextStyle::Body, 11.8, 12.5, &regular),
        (TextStyle::Button, 11.8, 12.5, &regular),
        (TextStyle::Name(STRONG.into()), 11.8, 12.5, &bold),
    ] {
        style
            .text_styles
            .insert(kind, FontId::new((size * u).max(least), family.clone()));
    }
    style.spacing.item_spacing = vec2(5., 5.) * u;
    style.spacing.button_padding = vec2(9., 5.) * u;
    style.spacing.interact_size.y = (20. * u).max(25.);
    style.spacing.slider_width = (width - 190. * u.max(1.)).clamp(72., 230. * u.max(1.));
    let visuals = &mut style.visuals;
    visuals.override_text_color = Some(TEXT);
    visuals.window_fill = POPUP;
    visuals.selection.bg_fill = BUTTON;
    visuals.selection.stroke = egui::Stroke::new(2_f32, TEXT);
    visuals.extreme_bg_color = SIDE;
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(63, 58, 81);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(111, 97, 180);
    visuals.widgets.hovered.bg_fill = VIOLET;
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(85, 75, 135);
    visuals.widgets.active.bg_fill = VIOLET;
    visuals.slider_trailing_fill = true;
}

pub(super) fn child(ui: &mut Ui, bounds: Rect, name: &str) -> Ui {
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(name)
            .max_rect(bounds)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.shrink_clip_rect(bounds);
    child
}

/// A switch of egui's own layout.
pub(super) fn toggle(ui: &mut Ui, on: &mut bool, label: &str) -> egui::Response {
    ritsu_framework::ui::controls::checkbox(ui, on, label)
}

/// A box around related controls.
pub(super) fn frame(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    let u = unit(ui.ctx());
    egui::Frame::NONE
        .fill(ROW)
        .corner_radius(5. * u)
        .inner_margin(8.5 * u)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui);
        });
}
