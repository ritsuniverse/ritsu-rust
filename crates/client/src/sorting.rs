//! A list with its title. The title of a sort turns it the other way round.
use egui::{Align2, Color32, Id, PointerButton, Rect, Sense, Ui, pos2, vec2};
use ritsu_contracts::song_select::Titles;
use ritsu_framework::ui::{
    Label, Panel, Region,
    colors::*,
    drawing,
    kit::{self, Select},
    press_with,
};
use ritsu_lang::fill;

#[must_use]
pub(crate) struct Sorting<'a> {
    pub title: &'a str,
    /// Which end comes first now, for the tip.
    pub order: &'a str,
    pub options: &'a [&'a str],
    pub style: Titles,
    /// Behind the list, for the style that keeps it plain.
    pub fill: Color32,
}

const SIZE: f32 = 1.5;

impl Sorting<'_> {
    /// Under this width only the arrow is left of the title.
    fn title(&self, ui: &Ui, width: f32, u: f32) -> f32 {
        let text = Label::new(SIZE * u, TEXT)
            .bold()
            .measure(ui.ctx(), self.title)
            .x;
        if width - text < 12.5 * u {
            0.
        } else {
            text + 0.4 * u
        }
    }

    /// `reversed` is absent when there is nothing to turn, with the reason
    /// in `order`. True when something changed.
    pub fn show(
        self,
        ui: &Ui,
        id: Id,
        rect: Rect,
        u: f32,
        selected: &mut usize,
        reversed: Option<&mut bool>,
    ) -> bool {
        let p = ui.painter();
        let text = self.title(ui, rect.width(), u);
        let on = reversed.as_ref().is_some_and(|r| **r);
        let enabled = reversed.is_some();
        let pad = if self.style == Titles::Colour {
            0.6
        } else {
            1.
        } * u;
        let head = rect.with_max_x(rect.left() + 2. * pad + text + 1.7 * u);
        let list = rect.with_min_x(head.right());
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let shape = Panel::new(RAISED).rounded(0.6 * u);
        let hit = press_with(ui, id.with("turn"), &shape, head, sense);
        let light = if enabled { hit.hover } else { 0. };
        let lean = 0.1 * rect.height();
        let whole = rect.expand2(vec2(lean, 0.));
        let ink = match (self.style, on) {
            _ if !enabled => SECONDARY,
            (Titles::Colour, true) => PINK,
            (Titles::Panel, true) => INK,
            (Titles::Colour, false) => LILAC.lerp_to_gamma(TEXT, light),
            _ => TEXT,
        };
        match self.style {
            Titles::Colour => {
                if self.fill != Color32::TRANSPARENT {
                    Panel::new(self.fill)
                        .rounded(0.6 * u)
                        .paint(p, Region::new(rect));
                }
                if light > 0. {
                    let fill = CONTROL.gamma_multiply(light);
                    Panel::new(fill)
                        .rounded(0.6 * u)
                        .paint(p, Region::new(head));
                }
            }
            Titles::Panel => {
                shape.slanted().paint(p, Region::new(whole));
                let idle = Color32::from_rgb(75, 71, 105);
                let fill = match (enabled, on) {
                    (_, true) => PINK,
                    (false, _) => Color32::from_rgb(53, 50, 74),
                    _ => idle.lerp_to_gamma(Color32::from_rgb(93, 88, 128), light),
                };
                let cut = head.expand2(vec2(lean, 0.));
                Panel::new(BACKGROUND)
                    .slanted()
                    .paint(p, Region::new(cut.with_max_x(cut.right() + 0.4 * u)));
                Panel::new(fill)
                    .corners([0.6 * u, 0., 0., 0.6 * u])
                    .slanted()
                    .paint(p, Region::new(cut));
            }
            Titles::Border => {
                let edge = if on { PINK } else { TEXT.gamma_multiply(0.2) };
                shape
                    .slanted()
                    .border(0.2 * u, edge)
                    .paint(p, Region::new(whole));
                if light > 0. {
                    Panel::new(TEXT.gamma_multiply(0.08 * light))
                        .corners([0.6 * u, 0., 0., 0.6 * u])
                        .slanted()
                        .paint(p, Region::new(head.expand2(vec2(lean, 0.))));
                }
                let at = |y: f32, x: f32| pos2(head.right() + x, y);
                let pen = egui::Stroke::new((0.2 * u).max(1.), edge);
                p.line_segment([at(rect.top(), lean), at(rect.bottom(), -lean)], pen);
            }
        }
        let middle = head.center().y;
        let mut x = head.left() + pad;
        if text > 0. {
            Label::new(SIZE * u, ink).bold().at(
                p,
                pos2(x, middle),
                Align2::LEFT_CENTER,
                self.title,
            );
            x += text;
        }
        let arrow = if on { drawing::UP } else { drawing::DOWN };
        let faint = if enabled {
            ink
        } else {
            ink.gamma_multiply(0.35)
        };
        arrow.paint(p, pos2(x + 0.85 * u, middle), 1.7 * u, faint, 0.);
        hit.ring(p, shape, head, u);
        let tip = if enabled {
            fill("select.turn", &[("order", &self.order)])
        } else {
            self.order.to_owned()
        };
        kit::tip(ui, &hit, u, &tip);

        let mut changed = false;
        // The wheel button turns the sort from anywhere on it.
        let middle = ui.rect_contains_pointer(rect)
            && ui.input(|i| i.pointer.button_clicked(PointerButton::Middle));
        if let Some(reversed) = reversed
            && (hit.clicked || middle)
        {
            *reversed = !*reversed;
            changed = true;
        }
        let select = match self.style {
            Titles::Colour if self.fill == Color32::TRANSPARENT => {
                Select::new(self.options).fill(RAISED)
            }
            _ => Select::new(self.options).fill(Color32::TRANSPARENT),
        };
        changed | select.show(ui, id.with("list"), list, u, selected)
    }
}
