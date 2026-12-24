use super::super::{Panel, Region, colors::*};
use egui::{FontId, Id, Rect, Response, Ui};

/// Text on one line.
#[must_use]
pub struct Field<'a> {
    hint: &'a str,
}

impl<'a> Field<'a> {
    pub const fn new(hint: &'a str) -> Self {
        Self { hint }
    }

    pub fn show(self, ui: &mut Ui, id: Id, rect: Rect, u: f32, text: &mut String) -> Response {
        let shape = Panel::new(SURFACE).rounded(0.8 * u);
        shape.paint(ui.painter(), Region::new(rect));
        let inner = rect.shrink2(egui::vec2(1.2 * u, 0.));
        let hint = egui::RichText::new(self.hint).color(SECONDARY);
        let response = ui.put(
            inner,
            egui::TextEdit::singleline(text)
                .id(id)
                .frame(false)
                .margin(egui::Margin::ZERO)
                .vertical_align(egui::Align::Center)
                .desired_width(inner.width())
                .font(FontId::proportional(1.65 * u))
                .text_color(TEXT)
                .hint_text(hint),
        );
        if response.has_focus() {
            shape
                .ring(0.2 * u, LILAC)
                .paint(ui.painter(), Region::new(rect));
        }
        response
    }
}
