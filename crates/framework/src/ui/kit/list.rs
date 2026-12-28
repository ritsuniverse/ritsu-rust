use super::super::{
    Panel, Region,
    colors::*,
    cue::{self, Cue, Voice},
    keyboard,
    press::hold_keys,
};
use super::scroll::Scroll;
use egui::{EventFilter, Id, Key, Modifiers, PointerButton, Rect, Sense, Ui, Vec2, vec2};

/// Rows of one height that scroll. Only the visible ones are drawn, whatever
/// their number. The caller paints them.
#[must_use]
pub struct List {
    rows: usize,
    height: f32,
    gap: f32,
    reveal: Option<usize>,
}

/// How a row should look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Listed {
    pub index: usize,
    pub selected: bool,
    pub hovered: bool,
}

/// What the player did with the list this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Picked {
    pub clicked: Option<usize>,
    /// Enter or a double click.
    pub opened: Option<usize>,
    /// Right click, for a menu.
    pub secondary: Option<usize>,
    pub moved: bool,
}

impl List {
    pub const fn new(rows: usize, height: f32, gap: f32) -> Self {
        Self {
            rows,
            height,
            gap,
            reveal: None,
        }
    }

    /// Bring this row to the middle, for the frame where it matters.
    pub const fn reveal(mut self, row: Option<usize>) -> Self {
        self.reveal = row;
        self
    }

    pub fn show(
        self,
        ui: &mut Ui,
        id: Id,
        rect: Rect,
        u: f32,
        selected: &mut usize,
        mut paint: impl FnMut(&Ui, Rect, Listed),
    ) -> Picked {
        let mut picked = Picked::default();
        let before = *selected;
        let step = self.height + self.gap;
        let hit = ui.interact(rect, id, Sense::click());
        let by_key = keyboard(ui.ctx());
        if hit.has_focus() && !by_key {
            hit.surrender_focus();
        }
        let mut scroll = Scroll::load(ui, id);
        let last = self.rows.saturating_sub(1);
        if hit.has_focus() && by_key && self.rows > 0 {
            hold_keys(
                ui.ctx(),
                id,
                EventFilter {
                    vertical_arrows: true,
                    ..Default::default()
                },
            );
            let page = ((rect.height() / step) as usize).max(1);
            ui.input_mut(|i| {
                let mut key = |key| i.consume_key(Modifiers::NONE, key);
                if key(Key::ArrowUp) {
                    *selected = selected.saturating_sub(1);
                }
                if key(Key::ArrowDown) {
                    *selected += 1;
                }
                if key(Key::PageUp) {
                    *selected = selected.saturating_sub(page);
                }
                if key(Key::PageDown) {
                    *selected += page;
                }
                if key(Key::Home) {
                    *selected = 0;
                }
                if key(Key::End) {
                    *selected = last;
                }
                if key(Key::Enter) {
                    picked.opened = Some((*selected).min(last));
                }
            });
            *selected = (*selected).min(last);
            if *selected != before {
                let top = *selected as f32 * step;
                scroll.reveal(top, top + self.height, rect.height());
            }
        }
        let content = (self.rows as f32 * step - self.gap).max(0.);
        if let Some(row) = self.reveal {
            let top = row as f32 * step + 0.5 * (self.height - rect.height());
            scroll.set(top.clamp(0., (content - rect.height()).max(0.)));
        }
        scroll.update(ui, id, rect, content, u);
        let top = rect.top() - scroll.offset();
        let at = |pointer: egui::Pos2| {
            let y = pointer.y - top;
            let row = (y / step) as usize;
            let inside = y >= 0. && y - row as f32 * step <= self.height;
            (rect.contains(pointer) && inside && row < self.rows).then_some(row)
        };
        let over = hit.hover_pos().and_then(at);
        // The rows answer, not the list as a whole.
        cue::voice(ui.ctx(), id, Voice(None, Some(Cue::Click)));
        let was = ui.data_mut(|d| {
            let last = d.get_temp_mut_or_default::<Option<usize>>(id.with("over"));
            std::mem::replace(last, over)
        });
        if over.is_some() && over != was || *selected != before {
            cue::play(ui.ctx(), Cue::Hover);
        }
        if let Some(row) = hit.interact_pointer_pos().and_then(at) {
            if hit.clicked_by(PointerButton::Primary) {
                *selected = row;
                picked.clicked = Some(row);
            }
            if hit.double_clicked() {
                picked.opened = Some(row);
            }
            if hit.secondary_clicked() {
                picked.secondary = Some(row);
            }
        }
        let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        inner.set_clip_rect(rect.intersect(ui.clip_rect()));
        let first = (scroll.offset() / step) as usize;
        for index in first..self.rows {
            let y = top + index as f32 * step;
            if y >= rect.bottom() {
                break;
            }
            let bar = if content > rect.height() { 1.2 * u } else { 0. };
            let size: Vec2 = vec2(rect.width() - bar, self.height);
            let row = Rect::from_min_size(egui::pos2(rect.left(), y), size);
            paint(
                &inner,
                row,
                Listed {
                    index,
                    selected: index == *selected,
                    hovered: over == Some(index),
                },
            );
        }
        if hit.has_focus() && by_key {
            Panel::new(SURFACE)
                .rounded(0.9 * u)
                .ring(0.25 * u, LILAC)
                .paint(ui.painter(), Region::new(rect));
        }
        scroll.save(ui, id);
        picked.moved = *selected != before;
        picked
    }
}
