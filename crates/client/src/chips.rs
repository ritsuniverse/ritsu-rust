//! Slanted labels of the mods, wherever a play is listed. The text of one may
//! say more than its code: "HT 0.85×".
use crate::mods::{family, icons};
use egui::{Align2, Color32, Context, Id, Painter, Rect, pos2, vec2};
use ritsu_contracts::song_select::ModBadges;
use ritsu_framework::ui::{Label, Panel, Region, colors::TEXT};

const GAP: f32 = 0.4;
const INK: Color32 = Color32::from_rgb(23, 19, 31);

/// What they show, everywhere. Call it every frame, before drawing.
pub(crate) fn set_badges(ctx: &Context, badges: ModBadges) {
    ctx.data_mut(|d| d.insert_temp(Id::new("mod-badges"), badges));
}
pub(crate) fn badges(ctx: &Context) -> ModBadges {
    let id = Id::new("mod-badges");
    ctx.data(|d| d.get_temp(id)).unwrap_or_default()
}

fn label(u: f32) -> Label {
    Label::new(1.35 * u, INK).weight(800)
}
fn rest(u: f32) -> Label {
    Label::new(1.5 * u, TEXT).bold()
}

/// One of them, 2.2 units high.
pub(crate) struct Chip<'a> {
    text: &'a str,
    badges: ModBadges,
    u: f32,
}

impl<'a> Chip<'a> {
    pub fn new(ctx: &Context, u: f32, text: &'a str) -> Self {
        let badges = badges(ctx);
        Self { text, badges, u }
    }
    /// Without its text, when there is little room.
    pub fn small(mut self) -> Self {
        if self.badges == ModBadges::Both {
            self.badges = ModBadges::Icon;
        }
        self
    }
    fn code(&self) -> &'a str {
        self.text.split(' ').next().unwrap_or_default()
    }
    /// An icon alone still says the speed.
    fn words(&self) -> &'a str {
        if self.badges == ModBadges::Icon {
            self.text[self.code().len()..].trim_start()
        } else {
            self.text
        }
    }
    fn parts(&self, ctx: &Context) -> (f32, f32) {
        let icon = match self.badges {
            ModBadges::Both => 1.9,
            ModBadges::Icon => 2.2,
            ModBadges::Text => 0.,
        };
        (icon * self.u, label(self.u).measure(ctx, self.words()).x)
    }
    pub fn width(&self, ctx: &Context) -> f32 {
        let (icon, text) = self.parts(ctx);
        let gap = if icon > 0. && text > 0. { GAP } else { 0. };
        let least = if self.badges == ModBadges::Icon {
            3.4
        } else {
            3.8
        };
        (icon + text + (gap + 1.4) * self.u).max(least * self.u)
    }
    /// From the middle of the left side. Returns its right side.
    pub fn paint(&self, p: &Painter, x: f32, y: f32) -> f32 {
        let u = self.u;
        let area = Rect::from_min_size(pos2(x, y - 1.1 * u), vec2(self.width(p.ctx()), 2.2 * u));
        Panel::new(family(self.code()).color())
            .rounded(0.6 * u)
            .slanted()
            .paint(p, Region::new(area));
        let (icon, text) = self.parts(p.ctx());
        let gap = if icon > 0. && text > 0. { GAP * u } else { 0. };
        let left = area.center().x - (icon + gap + text) * 0.5;
        if icon > 0. {
            let at = pos2(left + icon * 0.5, y);
            icons::paint(p, self.code(), at, 2.07 * u, INK);
        }
        let at = pos2(left + icon + gap, y);
        label(u).at(p, at, Align2::LEFT_CENTER, self.words());
        area.right()
    }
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
        let width = |code: &String| Chip::new(ctx, u, code).width(ctx);
        let mut widths: Vec<_> = codes.iter().map(width).collect();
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

    pub fn paint_with_tips(
        &self,
        ui: &egui::Ui,
        id: Id,
        mut x: f32,
        y: f32,
        describe: impl Fn(&str) -> String,
    ) {
        self.paint(ui.painter(), x, y);
        let shown = self.widths.len();
        for i in 0..shown + usize::from(self.more > 0) {
            let width =
                self.widths.get(i).copied().unwrap_or_else(|| {
                    rest(self.u).measure(ui.ctx(), &format!("+{}", self.more)).x
                });
            let area = Rect::from_min_size(pos2(x, y - 1.1 * self.u), vec2(width, 2.2 * self.u));
            let hit = ui.interact(area, id.with(i), egui::Sense::hover());
            if hit.hovered() {
                let text = if i < shown {
                    describe(&self.codes[i])
                } else {
                    self.codes[shown..]
                        .iter()
                        .map(|c| describe(c))
                        .collect::<Vec<_>>()
                        .join("\n")
                };
                ritsu_framework::ui::kit::hint(ui, &hit, self.u, &text);
            }
            x += width + GAP * self.u;
        }
    }

    /// From the middle of the left side.
    pub fn paint(&self, p: &Painter, mut x: f32, y: f32) -> f32 {
        let u = self.u;
        for code in &self.codes[..self.widths.len()] {
            x = Chip::new(p.ctx(), u, code).paint(p, x, y) + GAP * u;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chip_shows_what_the_player_chose() {
        let ctx = Context::default();
        let mut widths = vec![];
        for badges in [ModBadges::Both, ModBadges::Icon, ModBadges::Text] {
            let _ = ctx.run(Default::default(), |ctx| {
                set_badges(ctx, badges);
                let chip = Chip::new(ctx, 10., "RDV2");
                let slow = Chip::new(ctx, 10., "HT 0.85×");
                assert_eq!(slow.code(), "HT");
                assert_eq!(
                    (chip.words(), slow.words()),
                    match badges {
                        ModBadges::Icon => ("", "0.85×"),
                        _ => ("RDV2", "HT 0.85×"),
                    }
                );
                widths.push((chip.width(ctx), chip.small().width(ctx)));
            });
        }
        assert!(widths[0].0 > widths[2].0 && widths[2].0 > widths[1].0);
        assert_eq!(widths[0].1, widths[1].0);
        assert_eq!(widths[2].1, widths[2].0);
    }
}
