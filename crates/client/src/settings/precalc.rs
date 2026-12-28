//! Progress of the Max PP values worked out in advance.
use super::Host;
use crate::theme::*;
use egui::{Align2, Rect, Ui};
use ritsu_framework::ui::{Gradient, Label, Panel, Region};
use ritsu_lang::fill;

const BAR: f32 = 3.;
const LINE: f32 = 2.1;

pub(super) fn height(host: &Host, _: f32) -> f32 {
    let status = &host.precalc;
    let bar = if status.total > 0 { BAR + 0.4 } else { 0. };
    let said = !status.message.is_empty() || status.workers > 0;
    bar + if said { LINE } else { 0. }
}

pub(super) fn draw(host: &mut Host, ui: &mut Ui, rect: Rect, u: f32) {
    let status = &host.precalc;
    let p = ui.painter();
    let mut rest = rect;
    if status.total > 0 {
        let bar = Region::new(rect.with_max_y(rect.top() + BAR * u));
        let share = status.done as f32 / status.total as f32;
        let done = CONTROL.lerp_to_gamma(PINK, 0.7);
        let stops = [(0., done), (share, done), (share, CONTROL), (1., CONTROL)];
        Panel::new(CONTROL)
            .rounded(0.8 * u)
            .gradient(Gradient::horizontal(done, CONTROL).stops(&stops))
            .paint(p, bar);
        let text = format!("{} / {}", status.done, status.total);
        let label = Label::new(1.5 * u, TEXT).bold().tabular();
        label.paint(p, bar, Align2::CENTER_CENTER, &text);
        rest.min.y += (BAR + 0.4) * u;
    }
    let workers = (status.workers > 0).then(|| fill("set.workers.used", &[("n", &status.workers)]));
    let mut said: Vec<&str> = workers.as_deref().into_iter().collect();
    if !status.message.is_empty() {
        said.push(&status.message);
    }
    let text = said.join(" · ");
    if !text.is_empty() {
        let line = Region::new(rest.with_max_y(rest.top() + LINE * u)).pad_xy(1.6 * u, 0.);
        Label::new(1.4 * u, SECONDARY).paint(p, line, Align2::LEFT_CENTER, &text);
    }
}
