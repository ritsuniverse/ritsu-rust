//! Slanted labels of the mods, wherever a play is listed.
use crate::mod_picker;
use egui::{Align2, Color32, Context, Painter, Rect, pos2, vec2};
use ritsu_framework::ui::{Label, Panel, Region, colors::TEXT};

const GAP: f32 = 0.4;

fn label(u: f32) -> Label {
    Label::new(1.4 * u, Color32::from_rgb(23, 19, 31)).weight(800)
}
fn rest(u: f32) -> Label {
    Label::new(1.5 * u, TEXT).bold()
}

/// The mods that fit in a width, and how many do not.
pub(crate) struct Chips<'a> {
    codes: &'a [String],
    widths: Vec<f32>,
    more: usize,
    u: f32,
}

impl<'a> Chips<'a> {
    /// `most` is a number of chips, whatever the room.
    pub fn new(ctx: &Context, u: f32, codes: &'a [String], room: f32, most: usize) -> Self {
        let mut widths: Vec<_> = codes
            .iter()
            .map(|code| label(u).measure(ctx, code).x + 1.6 * u)
            .collect();
        let count = rest(u).measure(ctx, &format!("+{}", codes.len())).x;
        let shown = fit(&widths, GAP * u, count, room).min(most);
        widths.truncate(shown);
        Self {
            codes,
            more: codes.len() - shown,
            widths,
            u,
        }
    }

    pub fn width(&self, ctx: &Context) -> f32 {
        let chips: f32 = self.widths.iter().map(|w| w + GAP * self.u).sum();
        let more = if self.more > 0 {
            rest(self.u).measure(ctx, &format!("+{}", self.more)).x
        } else {
            -GAP * self.u
        };
        (chips + more).max(0.)
    }

    /// From the middle of the left side.
    pub fn paint(&self, p: &Painter, mut x: f32, y: f32) -> f32 {
        let u = self.u;
        for (code, width) in self.codes.iter().zip(&self.widths) {
            let chip = Rect::from_min_size(pos2(x, y - 1.1 * u), vec2(*width, 2.2 * u));
            Panel::new(mod_picker::color(code))
                .rounded(0.6 * u)
                .slanted()
                .paint(p, Region::new(chip));
            label(u).at(p, chip.center(), Align2::CENTER_CENTER, code);
            x += width + GAP * u;
        }
        if self.more > 0 {
            let more = format!("+{}", self.more);
            x = rest(u)
                .at(p, pos2(x, y), Align2::LEFT_CENTER, &more)
                .right();
        }
        x
    }
}

/// How many chips to show in a width. The others need room for their count.
pub(crate) fn fit(widths: &[f32], gap: f32, count: f32, room: f32) -> usize {
    let (mut used, mut shown) = (0., 0);
    for (i, width) in widths.iter().enumerate() {
        used += width;
        if used <= room && i + 1 == widths.len() {
            return widths.len();
        }
        used += gap;
        if used + count > room {
            break;
        }
        shown = i + 1;
    }
    shown
}
