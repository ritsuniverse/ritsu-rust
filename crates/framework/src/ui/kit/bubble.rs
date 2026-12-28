use super::super::{Panel, Region, colors::*, press::escape};
use super::{Menu, Select};
use egui::{Area, Color32, Context, Id, Order, Rect, Sense, Ui, Vec2, pos2, vec2};

/// A small panel under the control that opened it, over the rest. The caller
/// keeps whether it is open, and draws what it holds.
pub struct Bubble;

impl Bubble {
    /// Returns true when it should close: Escape, or a press anywhere else. A
    /// press on `anchor` is left to the control itself.
    pub fn show(
        ctx: &Context,
        id: Id,
        anchor: Rect,
        size: Vec2,
        u: f32,
        content: impl FnOnce(&mut Ui, Rect),
    ) -> bool {
        let screen = ctx.screen_rect().shrink(0.8 * u);
        let size = size.min(screen.size());
        let below = anchor.bottom() + 0.6 * u;
        let above = anchor.top() - 0.6 * u - size.y;
        let y = if below + size.y > screen.bottom() && above >= screen.top() {
            above
        } else {
            below.min(screen.bottom() - size.y)
        };
        let x = anchor
            .left()
            .min(screen.right() - size.x)
            .max(screen.left());
        let panel = Rect::from_min_size(pos2(x, y), size);
        // What it opened itself comes first.
        let inner = Select::is_open(ctx) || Menu::is_open(ctx);
        let close = escape(ctx, id);
        Area::new(id.with("bubble"))
            .order(Order::Middle)
            .fixed_pos(panel.min)
            .constrain(false)
            .fade_in(false)
            .show(ctx, |ui| {
                // Nothing under it answers.
                ui.allocate_rect(panel, Sense::click_and_drag());
                Panel::new(RAISED)
                    .rounded(u)
                    .shadow(vec2(0., 1.2 * u), 2.6 * u, Color32::from_black_alpha(187))
                    .paint(ui.painter(), Region::new(panel));
                content(ui, panel);
            });
        let outside = ctx.input(|i| {
            let at = i.pointer.interact_pos();
            i.pointer.any_pressed()
                && at.is_some_and(|at| !panel.contains(at) && !anchor.contains(at))
        });
        close || outside && !inner
    }
}
