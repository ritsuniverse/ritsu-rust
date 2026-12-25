use super::super::{Label, Panel, Region, colors::*};
use egui::{
    Align, Align2, Color32, CursorIcon, FontId, Id, Layout, Rect, Response, Sense, TextEdit, Ui,
    UiBuilder, WidgetText, pos2,
    text::{CCursor, CCursorRange, Galley},
    vec2,
};
use std::sync::Arc;

/// Text on one line.
#[must_use]
pub struct Field<'a> {
    hint: &'a str,
    size: f32,
    bare: bool,
    most: usize,
    fill: Color32,
}

impl<'a> Field<'a> {
    pub const fn new(hint: &'a str) -> Self {
        Self {
            hint,
            size: 1.65,
            bare: false,
            most: usize::MAX,
            fill: SURFACE,
        }
    }

    /// Of the letters, in units.
    pub const fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// The text alone, for a panel that is itself the field. Tab stays in it.
    pub const fn bare(mut self) -> Self {
        self.bare = true;
        self
    }

    /// Of its background, for one that sits on a panel.
    pub const fn fill(mut self, fill: Color32) -> Self {
        self.fill = fill;
        self
    }

    /// Letters that can be typed.
    pub const fn most(mut self, letters: usize) -> Self {
        self.most = letters;
        self
    }

    pub fn show(self, ui: &mut Ui, id: Id, rect: Rect, u: f32, text: &mut String) -> Response {
        let shape = Panel::new(self.fill).rounded(0.8 * u);
        let inner = if self.bare {
            rect
        } else {
            shape.paint(ui.painter(), Region::new(rect));
            rect.shrink2(vec2(1.2 * u, 0.))
        };
        let size = self.size * u;
        let label = Label::new(size, TEXT);
        // egui sends a click under the letters to the end of the text. It only
        // gets their line, and the rest of the field finds the nearest letter.
        let around = ui
            .interact(rect, id.with("around"), Sense::CLICK)
            .on_hover_cursor(CursorIcon::Text);
        let line = Rect::from_center_size(
            inner.center(),
            vec2(inner.width(), label.line_height().min(inner.height())),
        );
        // egui edits, but its own letters stay invisible: they only take the
        // places of Ritsu's, which are drawn over them.
        let mut layout = |ui: &Ui, text: &str, _: f32| places(ui, label, size, text);
        let edit = TextEdit::singleline(text)
            .id(id)
            .frame(false)
            .margin(egui::Margin::ZERO)
            .vertical_align(Align::Center)
            .desired_width(inner.width())
            .char_limit(self.most)
            .lock_focus(self.bare)
            .hint_text(WidgetText::default())
            .layouter(&mut layout);
        let place = UiBuilder::new()
            .max_rect(line)
            .layout(Layout::centered_and_justified(egui::Direction::TopDown));
        let mut output = ui.scope_builder(place, |ui| edit.show(ui)).inner;
        let clip = ui.clip_rect().intersect(output.text_clip_rect.expand(1.));
        let p = ui.painter().with_clip_rect(clip);
        if text.is_empty() {
            let at = pos2(inner.left(), rect.center().y);
            let hint = label.ink(SECONDARY);
            hint.at(&p, at, Align2::LEFT_CENTER, self.hint);
        } else {
            let at = pos2(output.galley_pos.x, rect.center().y);
            label.at(&p, at, Align2::LEFT_CENTER, text);
        }
        if around.clicked()
            && let Some(at) = around.interact_pointer_pos()
        {
            let x = at.x - output.galley_pos.x;
            let columns = label.columns(ui.ctx(), text);
            let before = |edges: &&[f32]| x >= (edges[0] + edges[1]) * 0.5;
            let letter = columns.windows(2).take_while(before).count();
            let range = CCursorRange::one(CCursor::new(letter));
            output.state.cursor.set_char_range(Some(range));
            output.state.store(ui.ctx(), id);
            ui.memory_mut(|memory| memory.request_focus(id));
        }
        let response = output.response;
        if response.has_focus() && !self.bare {
            shape
                .ring(0.2 * u, LILAC)
                .paint(ui.painter(), Region::new(rect));
        }
        response
    }
}

/// What egui needs to place the caret, the selection and the clicks.
fn places(ui: &Ui, label: Label, size: f32, text: &str) -> Arc<Galley> {
    let font = FontId::proportional(size);
    let galley = ui.fonts(|f| f.layout_no_wrap(text.into(), font, Color32::TRANSPARENT));
    let columns = label.columns(ui.ctx(), text);
    let mut galley = Arc::unwrap_or_clone(galley);
    let Some(row) = galley.rows.first_mut() else {
        return Arc::new(galley);
    };
    for (glyph, edges) in row.glyphs.iter_mut().zip(columns.windows(2)) {
        glyph.pos.x = edges[0];
        glyph.advance_width = edges[1] - edges[0];
    }
    let end = columns.last().copied().unwrap_or_default();
    row.rect.max.x = row.rect.left() + end;
    galley.rect.max.x = galley.rect.left() + end;
    galley.mesh_bounds = galley.rect;
    Arc::new(galley)
}
