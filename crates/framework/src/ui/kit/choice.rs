use super::super::{
    Label, Panel, Region,
    colors::*,
    cue::{self, Cue, Voice},
    keyboard, motion,
    press::{hold_keys, press_with},
};
use egui::{Align2, EventFilter, Id, Key, Modifiers, Rect, Sense, Ui, vec2};

/// A few options side by side, all visible. One stop for Tab, then the left
/// and right arrows choose.
#[must_use]
pub struct Choice<'a> {
    options: &'a [&'a str],
}

impl<'a> Choice<'a> {
    pub const fn new(options: &'a [&'a str]) -> Self {
        Self { options }
    }

    pub fn show(self, ui: &Ui, id: Id, rect: Rect, u: f32, selected: &mut usize) -> bool {
        let before = *selected;
        let last = self.options.len().saturating_sub(1);
        let p = ui.painter();
        let row = Panel::new(CONTROL).rounded(0.8 * u);
        let whole = ui.interact(rect, id, Sense::focusable_noninteractive());
        if whole.has_focus() {
            hold_keys(
                ui.ctx(),
                id,
                EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            );
            ui.input_mut(|i| {
                if i.consume_key(Modifiers::NONE, Key::ArrowLeft) {
                    *selected = selected.saturating_sub(1);
                }
                if i.consume_key(Modifiers::NONE, Key::ArrowRight) {
                    *selected = (*selected + 1).min(last);
                }
            });
        }
        row.paint(p, Region::new(rect));
        let width = rect.width() / self.options.len().max(1) as f32;
        for (i, name) in self.options.iter().enumerate() {
            let cell = Rect::from_min_size(
                rect.min + vec2(width * i as f32, 0.),
                vec2(width, rect.height()),
            );
            let r = 0.8 * u;
            let left = if i == 0 { r } else { 0. };
            let right = if i == last { r } else { 0. };
            let shape = Panel::new(PINK).corners([left, right, right, left]);
            let hit = press_with(ui, id.with(i), &shape, cell, Sense::CLICK);
            cue::voice(ui.ctx(), id.with(i), Voice(Some(Cue::HoverButton), None));
            if hit.clicked {
                *selected = i;
            }
            let on = motion::toggle(ui.ctx(), id.with(("on", i)), *selected == i, 0.12);
            let fill = CONTROL
                .lerp_to_gamma(HOVER, hit.hover)
                .lerp_to_gamma(PINK, on);
            Panel::new(fill)
                .corners([left, right, right, left])
                .paint(p, Region::new(cell));
            Label::new(1.6 * u, TEXT.lerp_to_gamma(INK, on))
                .bold()
                .paint(
                    p,
                    Region::new(cell).pad_xy(0.6 * u, 0.),
                    Align2::CENTER_CENTER,
                    name,
                );
        }
        if whole.has_focus() && keyboard(ui.ctx()) {
            row.ring(0.25 * u, LILAC).paint(p, Region::new(rect));
        }
        if *selected != before {
            cue::play(ui.ctx(), Cue::Tab);
        }
        *selected != before
    }
}
