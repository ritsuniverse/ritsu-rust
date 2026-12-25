use super::super::{Panel, Region, colors::*, motion};
use egui::{Id, Rect, Sense, Ui, vec2};

/// Scroll position that glides to its target, with a thin bar to drag.
#[derive(Clone, Copy, Default)]
pub struct Scroll {
    offset: f32,
    target: f32,
    grab: f32,
}

impl Scroll {
    pub fn load(ui: &Ui, id: Id) -> Self {
        ui.data(|d| d.get_temp(id).unwrap_or_default())
    }

    pub fn save(self, ui: &Ui, id: Id) {
        ui.data_mut(|d| d.insert_temp(id, self));
    }

    pub fn offset(&self) -> f32 {
        self.offset
    }

    /// Bring a part of the content into view.
    pub fn reveal(&mut self, top: f32, bottom: f32, view: f32) {
        self.target = self.target.min(top).max(bottom - view);
    }

    /// There at once.
    pub fn set(&mut self, offset: f32) {
        self.target = offset;
        self.offset = offset;
    }

    pub fn jump(&mut self) {
        self.offset = self.target;
    }

    /// Handles the wheel and the bar, then moves towards the target.
    pub fn update(&mut self, ui: &Ui, id: Id, rect: Rect, content: f32, u: f32) {
        let ctx = ui.ctx();
        // Less than half a point is only a rounding.
        let max = Some(content - rect.height())
            .filter(|&max| max > 0.5)
            .unwrap_or(0.);
        if max > 0. && ui.rect_contains_pointer(rect) {
            // egui already smooths the wheel, the glide below would double it.
            let wheel = ctx.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y));
            if wheel != 0. {
                self.target -= wheel;
                self.offset = (self.offset - wheel).clamp(0., max);
            }
        }
        if max > 0. {
            let height = (rect.height() * rect.height() / content).max(3. * u);
            let run = rect.height() - height;
            let top = rect.top() + run * (self.offset / max).clamp(0., 1.);
            let bar = Rect::from_min_size(
                egui::pos2(rect.right() - 0.7 * u, top),
                vec2(0.5 * u, height),
            );
            let hit = ui.interact(bar.expand2(vec2(0.5 * u, 0.)), id.with("bar"), Sense::DRAG);
            if let Some(at) = hit.interact_pointer_pos() {
                if hit.drag_started() {
                    self.grab = at.y - top;
                }
                if hit.dragged() && run > 0. {
                    self.target = (at.y - self.grab - rect.top()) / run * max;
                    self.offset = self.target;
                }
            }
            let ink = if hit.hovered() || hit.dragged() {
                120
            } else {
                56
            };
            Panel::new(TEXT.gamma_multiply_u8(ink))
                .rounded(0.25 * u)
                .paint(ui.painter(), Region::new(bar));
        }
        self.target = self.target.clamp(0., max);
        self.offset = self.offset.clamp(0., max);
        let dt = ctx.input(|i| i.stable_dt).min(0.1);
        if motion::reduced(ctx) || (self.target - self.offset).abs() < 0.3 {
            self.offset = self.target;
        } else {
            self.offset += (self.target - self.offset) * (1. - (-dt / 0.075).exp());
            ctx.request_repaint();
        }
    }
}
