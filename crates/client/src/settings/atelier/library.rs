//! Every choice of the screen, side by side. The scene shows the one under the
//! pointer; a click keeps it.
use super::{
    super::tree::{Item, Kind},
    *,
};
use egui::UiBuilder;
use ritsu_framework::ui::{kit::Scroll, press};

const CARD: f32 = 21.;
const HIGH: f32 = 5.6;
const TITLE: f32 = 3.4;

/// Of the stage, for the cards.
pub(super) fn share(stage: Rect) -> f32 {
    stage.height() * 0.42
}

pub(super) fn choices(host: &Host, on: Seen) -> Vec<&'static Item> {
    let mut all = parts::options(host, on, None);
    all.retain(|item| matches!(item.kind, Kind::Pick(_)));
    all
}

impl Atelier {
    pub(super) fn choices(&mut self, ui: &mut Ui, host: &mut Host, area: Rect, u: f32) {
        ui.painter().rect_filled(area, 0., BACKGROUND);
        let view = area.shrink2(vec2(2. * u, 1. * u));
        let columns = ((view.width() / u + 1.) / (CARD + 1.)).floor().max(1.);
        let width = (view.width() - (columns - 1.) * u) / columns;
        let all = choices(host, self.on);
        let lines = |n: usize| (n as f32 / columns).ceil();
        let of = |item: &Item| match &item.kind {
            Kind::Pick(pick) => pick.options.len(),
            _ => 0,
        };
        let block = |n: usize| TITLE + lines(n) * (HIGH + 1.) + 0.6;
        let content: f32 = all.iter().map(|item| block(of(item))).sum();
        let id = Id::new(("atelier-library", self.on));
        let mut scroll = Scroll::load(ui, id);
        scroll.update(ui, id, view, content * u, u);
        let mut inner = ui.new_child(UiBuilder::new().max_rect(view));
        inner.set_clip_rect(view.expand2(vec2(u, 0.)));
        let ui = &inner;
        let mut y = view.top() - scroll.offset();
        let mut kept = None;
        for item in all {
            let Kind::Pick(pick) = &item.kind else {
                continue;
            };
            let head = Rect::from_min_size(pos2(view.left(), y), vec2(view.width(), 2.8 * u));
            let label = Label::new(1.8 * u, TEXT).bold();
            let name = item.name().unwrap_or_default();
            label.paint(ui.painter(), Region::new(head), Align2::LEFT_CENTER, name);
            let now = (pick.at)(&host.now);
            for (n, option) in pick.options.iter().enumerate() {
                let (row, column) = (n / columns as usize, n % columns as usize);
                let at = pos2(
                    view.left() + column as f32 * (width + u),
                    y + (TITLE + row as f32 * (HIGH + 1.)) * u,
                );
                let cell = Rect::from_min_size(at, vec2(width, HIGH * u));
                if !cell.intersects(view) {
                    continue;
                }
                let on = n == now;
                let shape = Panel::new(SURFACE).rounded(u);
                let hit = press(ui, id.with((item.key, n)), &shape, cell);
                let p = ui.painter();
                Panel::new(SURFACE.lerp_to_gamma(CONTROL, hit.hover))
                    .rounded(u)
                    .paint(p, Region::new(cell));
                if on {
                    shape.ring(0.3 * u, PINK).paint(p, Region::new(cell));
                }
                let text = Region::new(cell).pad_xy(u, 0.);
                let label = Label::new(1.65 * u, TEXT).weight(600);
                label.paint(p, text, Align2::CENTER_CENTER, tr(option));
                hit.ring(p, shape, cell, u);
                if (hit.response.hovered() || hit.focused) && !on {
                    let mut tried = host.now.clone();
                    (pick.to)(&mut tried, n);
                    self.tried = Some(tried);
                }
                if hit.clicked {
                    kept = Some((pick, n));
                }
            }
            y += block(pick.options.len()) * u;
        }
        scroll.save(ui, id);
        if let Some((pick, n)) = kept {
            (pick.to)(&mut host.now, n);
            self.tried = None;
        }
    }
}
