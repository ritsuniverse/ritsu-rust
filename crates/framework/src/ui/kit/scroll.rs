use super::super::{Panel, Region, colors::*, motion};
use egui::{Color32, Context, Id, Rect, Sense, Ui, pos2, vec2};

/// Slows a pulled content down, and where it stops: like egui's own areas,
/// which the list of beatmaps uses.
const FRICTION: f32 = 1000.;
const STOP: f32 = 20.;

/// Scroll position that glides to its target, with a thin bar to drag. The
/// content itself can also be pulled with the left button.
#[derive(Clone, Copy, Default)]
pub struct Scroll {
    offset: f32,
    target: f32,
    grab: f32,
    /// The size of a unit when it was last drawn, 0 before that.
    unit: f32,
    /// Where the pointer was, while the button is held on the content.
    pull: Option<f32>,
    /// Points a second, once it was let go.
    speed: f32,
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

    /// Where it stops, once it has glided there.
    pub fn target(&self) -> f32 {
        self.target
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

    /// Bring a part of the content to the start of the view.
    pub fn lead(&mut self, start: f32) {
        self.target = start;
    }

    /// Handles the wheel and the bar, then moves towards the target.
    pub fn update(&mut self, ui: &Ui, id: Id, rect: Rect, content: f32, u: f32) {
        self.leaning(ui, id, rect, content, u, 0.);
    }

    /// The same for a column that leans to the right: `rect` is where it would
    /// be upright on its lower side.
    pub fn leaning(&mut self, ui: &Ui, id: Id, rect: Rect, content: f32, u: f32, slant: f32) {
        let ctx = ui.ctx();
        // The window or the size of the interface changed.
        if self.unit > 0. && self.unit != u {
            self.offset *= u / self.unit;
            self.target *= u / self.unit;
        }
        self.unit = u;
        // Less than half a point is only a rounding.
        let max = Some(content - rect.height())
            .filter(|&max| max > 0.5)
            .unwrap_or(0.);
        let lean = |y: f32| slant * (rect.bottom() - y);
        let whole = rect.with_max_x(rect.right() + slant * rect.height());
        let over = ui.rect_contains_pointer(whole)
            && ctx
                .pointer_latest_pos()
                .is_some_and(|at| rect.contains(at - vec2(lean(at.y), 0.)));
        if max > 0. && over {
            // egui already smooths the wheel, the glide below would double it.
            let wheel = ctx.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y));
            self.turn(wheel, max);
        }
        self.pulled(ctx, over, max);
        if max > 0. {
            let height = (rect.height() * rect.height() / content).max(3. * u);
            let run = rect.height() - height;
            let top = rect.top() + run * (self.offset / max).clamp(0., 1.);
            let right = |y: f32| rect.right() - 0.2 * u + lean(y);
            // Only what is under the bar at this height: the rows on both sides
            // of a leaning one still answer.
            let pointer = ctx.pointer_latest_pos().map_or(top, |at| at.y);
            let y = pointer.clamp(top, top + height);
            let near = if slant == 0. {
                Rect::from_min_size(pos2(right(top) - u, top), vec2(1.5 * u, height))
            } else {
                Rect::from_center_size(pos2(right(y) - 0.25 * u, y), vec2(1.5, 1.5) * u)
            };
            let hit = ui.interact(near, id.with("bar"), Sense::DRAG);
            if let Some(at) = hit.interact_pointer_pos() {
                self.drag(&hit, at.y - rect.top(), top - rect.top(), run, max);
            }
            let color = TEXT.gamma_multiply_u8(ink(&hit));
            if slant == 0. {
                let bar = near.with_min_x(right(top) - 0.5 * u).with_max_x(right(top));
                Panel::new(color)
                    .rounded(0.25 * u)
                    .paint(ui.painter(), Region::new(bar));
            } else {
                let (up, down) = (right(top), right(top + height));
                let corners = vec![
                    pos2(up - 0.5 * u, top),
                    pos2(up, top),
                    pos2(down, top + height),
                    pos2(down - 0.5 * u, top + height),
                ];
                let bar = egui::Shape::convex_polygon(corners, color, egui::Stroke::NONE);
                ui.painter().add(bar);
            }
        }
        self.glide(ctx, max);
    }

    /// For a content wider than its view. The bar is `u` high, under the rest,
    /// and the wheel turns it when nothing above has taken it.
    pub fn across(&mut self, ui: &Ui, id: Id, rect: Rect, content: f32, u: f32) {
        let ctx = ui.ctx();
        let max = Some(content - rect.width())
            .filter(|&max| max > 0.5)
            .unwrap_or(0.);
        if max > 0. && ui.rect_contains_pointer(rect) {
            let wheel = ctx.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta));
            self.turn(wheel.x + wheel.y, max);
        }
        if max > 0. {
            let line = rect.with_min_y(rect.bottom() - u);
            Panel::new(Color32::from_black_alpha(51))
                .rounded(0.5 * u)
                .paint(ui.painter(), Region::new(line));
            let width = (rect.width() * rect.width() / content).max(4. * u);
            let run = rect.width() - width;
            let left = rect.left() + run * (self.offset / max).clamp(0., 1.);
            let bar = Rect::from_min_size(pos2(left, line.top()), vec2(width, u));
            let hit = ui.interact(bar.expand2(vec2(0., 0.3 * u)), id.with("bar"), Sense::DRAG);
            if let Some(at) = hit.interact_pointer_pos() {
                self.drag(&hit, at.x - rect.left(), left - rect.left(), run, max);
            }
            let light = if hit.hovered() || hit.dragged() {
                0.25
            } else {
                0.
            };
            Panel::new(PINK.lerp_to_gamma(TEXT, light))
                .rounded(0.3 * u)
                .paint(
                    ui.painter(),
                    Region::new(bar.shrink2(vec2(0.2 * u, 0.2 * u))),
                );
        }
        self.glide(ctx, max);
    }

    /// Whatever has a gesture of its own keeps it. A pull starts where a click
    /// stops being one, so the control under it does nothing.
    fn pulled(&mut self, ctx: &Context, over: bool, max: f32) {
        let own = ctx.dragged_id().is_some();
        let (pressed, down, moving, at, speed) = ctx.input(|i| {
            let p = &i.pointer;
            let at = p.latest_pos().map(|at| at.y);
            let moving = p.is_decidedly_dragging();
            let speed = p.velocity().y;
            (p.primary_pressed(), p.primary_down(), moving, at, speed)
        });
        if pressed && over {
            self.speed = 0.;
            self.pull = at.filter(|_| max > 0. && !own);
        }
        if !down || own {
            self.pull = None;
        }
        if let (Some(last), Some(at)) = (self.pull, at) {
            if moving {
                self.offset = (self.offset + last - at).clamp(0., max);
                self.target = self.offset;
                self.speed = speed;
            }
            self.pull = Some(at);
        } else if self.speed != 0. {
            self.coast(ctx, max);
        }
    }

    fn coast(&mut self, ctx: &Context, max: f32) {
        let dt = ctx.input(|i| i.stable_dt).min(0.1);
        let less = FRICTION * dt;
        let sent = self.target != self.offset;
        if sent || motion::reduced(ctx) || self.speed.abs() < less.max(STOP) {
            self.speed = 0.;
            return;
        }
        self.speed -= less * self.speed.signum();
        self.offset = (self.offset - self.speed * dt).clamp(0., max);
        self.target = self.offset;
        ctx.request_repaint();
    }

    fn turn(&mut self, wheel: f32, max: f32) {
        if wheel != 0. {
            self.speed = 0.;
            self.target -= wheel;
            self.offset = (self.offset - wheel).clamp(0., max);
        }
    }

    /// `at` and `start`, where the bar starts, are from the start of the view.
    fn drag(&mut self, hit: &egui::Response, at: f32, start: f32, run: f32, max: f32) {
        if hit.drag_started() {
            self.grab = at - start;
        }
        if hit.dragged() && run > 0. {
            self.target = (at - self.grab) / run * max;
            self.offset = self.target;
        }
    }

    fn glide(&mut self, ctx: &Context, max: f32) {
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

fn ink(hit: &egui::Response) -> u8 {
    if hit.hovered() || hit.dragged() {
        120
    } else {
        56
    }
}
