use super::super::{Label, Panel, Press, Region, colors::*, motion};
use egui::{Align2, Color32, Id, LayerId, Order, Rect, Response, Ui, pos2, vec2};

const DELAY: f64 = 0.5;
/// Longest line, in units.
const WIDTH: f32 = 44.;

#[derive(Clone, Copy)]
struct Shown {
    id: Id,
    since: f64,
    pass: u64,
    /// Pressing the control hides its tip until the pointer leaves.
    dismissed: bool,
}

/// Explains a control after a short pause, or as soon as the keyboard reaches it.
pub fn tip(ui: &Ui, hit: &Press, u: f32, text: &str) {
    show(ui, &hit.response, hit.focused, u, text);
}

/// For a part of a control that Tab does not reach.
pub(super) fn hint(ui: &Ui, response: &Response, u: f32, text: &str) {
    show(ui, response, false, u, text);
}

fn show(ui: &Ui, response: &Response, focused: bool, u: f32, text: &str) {
    let ctx = ui.ctx();
    if text.is_empty() || !(response.hovered() || focused) {
        return;
    }
    let key = Id::new("ritsu-tip");
    let pass = ctx.cumulative_pass_nr();
    let now = ctx.input(|i| i.time);
    let mut shown = ctx
        .data(|d| d.get_temp::<Shown>(key))
        .filter(|s| s.id == response.id && s.pass + 1 >= pass)
        .unwrap_or(Shown {
            id: response.id,
            since: now,
            pass,
            dismissed: false,
        });
    shown.pass = pass;
    shown.dismissed |= response.clicked() || ctx.input(|i| i.pointer.any_down());
    ctx.data_mut(|d| d.insert_temp(key, shown));
    if shown.dismissed {
        return;
    }
    let wait = if focused { 0. } else { DELAY };
    let left = wait - (now - shown.since);
    if left > 0. {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
        return;
    }
    let fade = if motion::reduced(ctx) {
        1.
    } else {
        ((-left / 0.12) as f32).min(1.)
    };
    if fade < 1. {
        ctx.request_repaint();
    }
    let label = Label::new(1.5 * u, TEXT);
    let lines = wrap(text, |line| label.measure(ctx, line).x <= WIDTH * u);
    let widths = lines.iter().map(|line| label.measure(ctx, line).x);
    let size = vec2(
        widths.fold(0., f32::max).min(WIDTH * u) + 2.2 * u,
        lines.len() as f32 * 2. * u + 1. * u,
    );
    let rect = place(ctx.screen_rect(), response.rect, size, u);
    let mut p = ctx.layer_painter(LayerId::new(Order::Tooltip, key));
    p.set_opacity(fade);
    Panel::new(RAISED)
        .rounded(0.7 * u)
        .border(0.1 * u, Color32::from_rgba_premultiplied(31, 31, 31, 31))
        .shadow(vec2(0., 0.6 * u), 1.6 * u, Color32::from_black_alpha(150))
        .paint(&p, Region::new(rect));
    for (i, line) in lines.iter().enumerate() {
        let top = rect.top() + (0.5 + 2. * i as f32) * u;
        let cell = Rect::from_min_max(
            pos2(rect.left() + 1.1 * u, top),
            pos2(rect.right() - 1. * u, top + 2. * u),
        );
        label.paint(&p, Region::new(cell), Align2::LEFT_CENTER, line);
    }
}

/// Under the control, or above when there is no room, and inside the window.
pub(super) fn place(screen: Rect, control: Rect, size: egui::Vec2, u: f32) -> Rect {
    let gap = 0.8 * u;
    let edge = screen.shrink(gap);
    let below = control.bottom() + gap;
    let y = if below + size.y > edge.bottom() && control.top() - gap - size.y >= edge.top() {
        control.top() - gap - size.y
    } else {
        below
    };
    let last = (edge.right() - size.x).max(edge.left());
    let x = (control.center().x - size.x * 0.5).clamp(edge.left(), last);
    Rect::from_min_size(pos2(x, y), size)
}

pub(in super::super) fn wrap(text: &str, fits: impl Fn(&str) -> bool) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let longer = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if line.is_empty() || fits(&longer) {
                line = longer;
            } else {
                lines.push(std::mem::replace(&mut line, word.to_owned()));
            }
        }
        lines.push(line);
    }
    lines
}
