//! What the chosen part can change, or the whole screen without one.
use super::{super::row, *};
use crate::bench::{Column, from_hex, hex};
use egui::UiBuilder;
use ritsu_contracts::interface::Alignment;
use ritsu_framework::ui::{
    kit::{self, Button, Field, Scroll, Slider},
    press_with,
};

/// None, then the ones a click gives.
const TINTS: [[u8; 3]; 8] = [
    [255, 102, 171],
    [255, 102, 102],
    [255, 153, 102],
    [255, 217, 102],
    [178, 255, 102],
    [102, 204, 255],
    [140, 102, 255],
    [205, 176, 251],
];

impl Atelier {
    pub(super) fn inspector(&mut self, ui: &mut Ui, host: &mut Host, area: Rect, u: f32) {
        spot::mark(ui.ctx(), "atelier.layers", area, Form::Upright);
        let id = Id::new(("atelier-inspector", self.on));
        let view = area.shrink2(vec2(1.6 * u, 0.));
        let mut scroll = Scroll::load(ui, id);
        let known = id.with("height");
        let content = ui.data(|d| d.get_temp::<f32>(known)).unwrap_or(0.);
        let around = view.with_max_x(view.right() + 1.2 * u);
        scroll.update(ui, id, around, content * u, u);
        let mut inner = ui.new_child(UiBuilder::new().max_rect(view));
        inner.set_clip_rect(area.with_max_y(area.bottom() - 2.6 * u));
        let ui = &mut inner;
        let top = view.top() - scroll.offset();
        let mut column = Column {
            left: view.left(),
            width: view.width(),
            y: top + 1.4 * u,
            u,
        };
        if self.compare {
            column.note(ui, tr("atelier.comparing"));
        } else {
            if self.on.page().is_some() {
                let cell = column.next(self.layers_height(host), 1.8);
                self.layers(ui, host, cell, u);
            }
            self.element(ui, host, &mut column);
        }
        let height = (column.y - top) / u + 5.;
        ui.data_mut(|d| d.insert_temp(known, height));
        scroll.save(ui, id);
    }

    fn element(&mut self, ui: &mut Ui, host: &mut Host, column: &mut Column) {
        let u = column.u;
        let slot = match self.chosen[..] {
            [] => None,
            [slot] => Some(slot),
            _ => return self.several(ui, host, column),
        };
        let title = slot.map_or(self.on.title(), parts::name);
        column.title(ui, title);
        let options = parts::options(host, self.on, slot);
        if options.is_empty() && slot.is_none() {
            let text = if self.on.page().is_some() {
                "atelier.choose"
            } else {
                "edit.nothing"
            };
            column.note(ui, tr(text));
        }
        if slot.is_none() && self.on == Seen::Pause {
            column.note(ui, tr("atelier.pause_note"));
        }
        for item in options {
            let shape = row::shape(host, ui.ctx(), item, column.width / u - 2.6, false);
            let mut cell = column.next(shape.height, 0.6);
            cell.set_right(cell.right() - 2.6 * u);
            let look = row::Look {
                u,
                words: &[],
                lit: 0.,
            };
            row::draw(host, ui, item, cell, &shape, &look);
        }
        let Some(slot) = slot else { return };
        if slot == Slot::TopBar {
            super::super::bar::order(ui, column.next(6.4, 0.6), u, &mut host.now.interface);
        }
        if !slot.pinned() {
            self.position(ui, host, slot, column);
        }
        self.look(ui, host, &[slot], column);
        let reset = Button::new(tr("edit.reset_part"), Tone::Normal);
        let cell = column.next(3.8, 0.6);
        if reset.show(ui, Id::new("atelier-reset"), cell, u).clicked {
            parts::reset(host, self.on, slot);
        }
    }

    /// The points that hold it, then how far it is from there.
    fn position(&mut self, ui: &Ui, host: &mut Host, slot: Slot, column: &mut Column) {
        let u = column.u;
        let area = self.frame(ui.ctx().screen_rect());
        let rect = self.rect(slot);
        let set = host.now.interface.alignment(slot);
        let near = rect.map_or(4, |rect| nearest(area, rect));
        let now = set.unwrap_or(Alignment {
            anchor: near,
            origin: near,
        });
        let cell = column.next(12.6, 0.8);
        let mut next = now;
        let mut left = cell.left();
        for (name, tip, at) in [
            ("atelier.anchor", "atelier.anchor_tip", &mut next.anchor),
            ("atelier.origin", "atelier.origin_tip", &mut next.origin),
        ] {
            let box_ = Rect::from_min_size(pos2(left, cell.top()), vec2(9.2 * u, 12. * u));
            left += 11.4 * u;
            points(ui, name, tr(tip), box_, u, set.is_some(), at);
        }
        if (next != now)
            && let Some(rect) = rect
        {
            parts::attach(&mut host.now.interface, area, slot, rect, next);
        }
        let place = host.now.interface.placement(slot);
        let mut offset = place.offset;
        let wide = Rect::from_min_max(pos2(left, cell.top() + 0.6 * u), cell.max);
        for (axis, name) in ["X", "Y"].into_iter().enumerate() {
            let top = wide.top() + 6. * u * axis as f32;
            let line = Rect::from_min_size(pos2(left, top), vec2(wide.width(), 5.4 * u));
            let mut value = f64::from(offset[axis]);
            let most = if axis == 0 { 1400. } else { 800. };
            let slider = Slider::new(name, -most, most, 1.).suffix(" px").usual(0.);
            if slider.show(
                ui,
                Id::new(("atelier-offset", slot, axis)),
                line,
                u,
                &mut value,
            ) {
                offset[axis] = value as f32;
            }
        }
        if offset != place.offset {
            parts::change(&mut host.now.interface, slot, |place| place.offset = offset);
        }
    }

    /// Size, angle and colour, of one part or of several.
    fn look(&mut self, ui: &mut Ui, host: &mut Host, slots: &[Slot], column: &mut Column) {
        let u = column.u;
        let first = slots[0];
        let place = host.now.interface.placement(first);
        let id = Id::new(("atelier-look", first, slots.len()));
        let mut next = place;
        let mut line = |name, min, max, percent: bool, usual, value: &mut f32| {
            let mut now = f64::from(*value);
            let slider = Slider::new(tr(name), min, max, if percent { 0.01 } else { 1. });
            let slider = if percent {
                slider.percent()
            } else {
                slider.suffix("°")
            };
            let cell = column.next(5.4, 0.6);
            if slider
                .usual(usual)
                .show(ui, id.with(name), cell, u, &mut now)
            {
                *value = now as f32;
            }
        };
        if slots.len() == 1 {
            let (min, max) = scales();
            line("edit.scale", min, max, true, 1., &mut next.scale);
        }
        if slots.iter().all(|slot| matches!(slot, Slot::Hud(..))) {
            line(
                "atelier.rotation",
                -180.,
                180.,
                false,
                0.,
                &mut next.rotation,
            );
        }
        if slots.iter().all(|slot| !slot.pinned()) {
            line("edit.opacity", 0., 1., true, 1., &mut next.opacity);
            let cell = column.next(8.6, 1.);
            tints(ui, cell, u, first, &mut next.tint, &mut host.typing);
        }
        if next != place {
            for slot in slots {
                parts::change(&mut host.now.interface, *slot, |place| {
                    if slots.len() == 1 {
                        place.scale = next.scale;
                    }
                    place.rotation = next.rotation;
                    place.opacity = next.opacity;
                    place.tint = next.tint;
                });
            }
        }
    }

    fn several(&mut self, ui: &mut Ui, host: &mut Host, column: &mut Column) {
        let u = column.u;
        column.title(ui, &count("atelier.elements", self.chosen.len()));
        let small = Label::new(1.6 * u, LILAC).bold();
        let cell = Region::new(column.next(2.4, 0.6));
        small.paint(ui.painter(), cell, Align2::LEFT_CENTER, tr("atelier.align"));
        for row in 0..2 {
            let line = column.next(3.6, 0.7);
            let width = (line.width() - 1.4 * u) / 3.;
            for at in 0..3 {
                let name = [
                    ["atelier.lefts", "atelier.centres", "atelier.rights"],
                    ["atelier.tops", "atelier.middles", "atelier.bottoms"],
                ][row][at];
                let left = line.left() + at as f32 * (width + 0.7 * u);
                let cell = Rect::from_min_size(pos2(left, line.top()), vec2(width, line.height()));
                let button = Button::new(tr(name), Tone::Normal);
                if button.show(ui, Id::new(name), cell, u).clicked {
                    self.align(host, ui.ctx().screen_rect(), row, at);
                }
            }
        }
        column.y += 0.8 * u;
        let slots = self.chosen.clone();
        self.look(ui, host, &slots, column);
    }

    /// On one line: at the edge or at the middle of all of them together.
    pub(super) fn align(&mut self, host: &mut Host, screen: Rect, axis: usize, at: usize) {
        let unit = parts::unit(self.frame(screen));
        let all: Vec<_> = self
            .chosen
            .iter()
            .filter(|slot| !slot.pinned() && !host.now.interface.placement(**slot).locked)
            .filter_map(|slot| Some((*slot, self.rect(*slot)?)))
            .collect();
        let Some(whole) = all.iter().map(|part| part.1).reduce(Rect::union) else {
            return;
        };
        let edge = |rect: Rect| [rect.min, rect.center(), rect.max][at][axis];
        for (slot, rect) in all {
            let by = (edge(whole) - edge(rect)) / unit;
            parts::change(&mut host.now.interface, slot, |place| {
                place.offset[axis] += by
            });
        }
    }
}

/// The point of the screen that is the closest to it.
pub(super) fn nearest(area: Rect, rect: Rect) -> u8 {
    let at = (rect.center() - area.min) / area.size();
    let third = |v: f32| (v * 3.).floor().clamp(0., 2.) as u8;
    third(at.x) + 3 * third(at.y)
}

fn points(ui: &Ui, name: &'static str, tip: &str, area: Rect, u: f32, set: bool, at: &mut u8) {
    let p = ui.painter();
    let label = Label::new(1.5 * u, SECONDARY);
    let head = Region::new(area.with_max_y(area.top() + 2. * u));
    label.paint(p, head, Align2::LEFT_CENTER, tr(name));
    for n in 0..9u8 {
        let min = area.min + vec2(f32::from(n % 3) * 3.1, 2.7 + f32::from(n / 3) * 3.1) * u;
        let cell = Rect::from_min_size(min, vec2(2.8, 2.8) * u);
        let on = *at == n;
        let shape = Panel::new(SURFACE).rounded(0.4 * u);
        let hit = press_with(ui, Id::new((name, n)), &shape, cell, Sense::click());
        let fill = match on {
            // One that nobody chose is only what it is closest to.
            true if set => PINK,
            true => PINK.gamma_multiply(0.45),
            false => SURFACE.lerp_to_gamma(CONTROL, hit.hover),
        };
        Panel::new(fill)
            .rounded(0.4 * u)
            .paint(p, Region::new(cell));
        let ink = if on {
            bench::WINE
        } else {
            SECONDARY.gamma_multiply(0.6)
        };
        p.circle_filled(cell.center(), 0.35 * u, ink);
        hit.ring(p, shape, cell, u);
        kit::tip(ui, &hit, u, tip);
        if hit.clicked {
            *at = n;
        }
    }
}

fn tints(
    ui: &mut Ui,
    area: Rect,
    u: f32,
    slot: Slot,
    tint: &mut Option<[u8; 3]>,
    typing: &mut bool,
) {
    let id = Id::new(("atelier-tint", slot));
    Panel::new(SURFACE)
        .rounded(0.8 * u)
        .paint(ui.painter(), Region::new(area));
    let inner = area.shrink2(vec2(1.6 * u, 0.));
    let head = inner.with_max_y(area.top() + 4.4 * u);
    let label = Label::new(1.6 * u, TEXT);
    label.paint(
        ui.painter(),
        Region::new(head),
        Align2::LEFT_CENTER,
        tr("atelier.tint"),
    );
    // What is typed becomes a colour once it is one.
    let cell = Rect::from_min_size(
        pos2(inner.right() - 10. * u, area.top() + 0.6 * u),
        vec2(10. * u, 3.2 * u),
    );
    let field = id.with("hex");
    let focused = ui.ctx().memory(|m| m.has_focus(field));
    let mut text = if focused {
        ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default()
    } else {
        tint.map(hex).unwrap_or_default()
    };
    let before = text.clone();
    let hit = Field::new(tr("atelier.no_tint"))
        .fill(CONTROL)
        .most(7)
        .show(ui, field, cell, u, &mut text);
    if hit.has_focus() {
        *typing = true;
        if text != before
            && let Some(color) = from_hex(&text)
        {
            *tint = Some(color);
        }
        ui.data_mut(|d| d.insert_temp(id, text));
    }
    let step = inner.width() / 9.;
    for n in 0..9usize {
        let middle = pos2(inner.left() + step * (n as f32 + 0.5), area.top() + 6.3 * u);
        let cell = Rect::from_center_size(middle, vec2(2.8, 2.8) * u);
        let color = n.checked_sub(1).map(|n| TINTS[n]);
        let shape = Panel::new(CONTROL).rounded(1.4 * u);
        let hit = press_with(ui, id.with(n), &shape, cell, Sense::click());
        let p = ui.painter();
        let radius = (1.2 + 0.2 * hit.hover) * u;
        match color {
            Some([r, g, b]) => {
                p.circle_filled(middle, radius, Color32::from_rgb(r, g, b));
            }
            None => {
                p.circle_stroke(middle, radius, Stroke::new(0.2 * u, SECONDARY));
                drawing::CROSS.paint(p, middle, 1.4 * u, SECONDARY, 0.);
            }
        }
        if *tint == color {
            p.circle_stroke(middle, 1.65 * u, Stroke::new(0.25 * u, Color32::WHITE));
        }
        hit.ring(p, shape, cell, u);
        if hit.clicked {
            *tint = color;
        }
    }
}
