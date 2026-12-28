//! Where a colour is chosen: one for all of it, or several that follow each
//! other.
use super::*;
use crate::{
    bench::{Column, from_hex, hex},
    skin::look::{Gradient, Hue, MOST_STOPS, Paint, Spin, Way as Course},
};
use egui::{CursorIcon, Mesh, Shape, ecolor::hsv_from_rgb, ecolor::rgb_from_hsv};
use ritsu_framework::ui::{
    kit::{self, Button, Choice, Field, Slider},
    press, press_with,
};

/// The colour that is being changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Spot {
    Combo(usize),
    Hue(Hue),
}
impl Spot {
    fn hue(self) -> Hue {
        match self {
            // It can do what the approach circle does.
            Self::Combo(_) => Hue::Approach,
            Self::Hue(hue) => hue,
        }
    }
}

fn rgb(color: Color32) -> [u8; 3] {
    [color.r(), color.g(), color.b()]
}

/// Fills a rectangle with a colour or a gradient, as it is on a flat thing.
pub(super) fn fill(p: &egui::Painter, area: Rect, round: f32, paint: &Paint) {
    let Some(gradient) = paint.gradient() else {
        p.rect_filled(area, round, paint.flat());
        return;
    };
    let mut mesh = Mesh::default();
    const SIDE: u32 = 24;
    for y in 0..=SIDE {
        for x in 0..=SIDE {
            let at = vec2(x as f32, y as f32) / SIDE as f32;
            let color = gradient.color(at * 2. - egui::Vec2::splat(1.), 0.);
            mesh.colored_vertex(area.min + at * area.size(), color);
        }
    }
    for y in 0..SIDE {
        for x in 0..SIDE {
            let a = y * (SIDE + 1) + x;
            mesh.add_triangle(a, a + 1, a + SIDE + 1);
            mesh.add_triangle(a + 1, a + SIDE + 2, a + SIDE + 1);
        }
    }
    p.add(Shape::mesh(mesh));
}

/// The small rectangle that shows a colour and opens it.
pub(super) fn swatch(ui: &Ui, id: Id, cell: Rect, u: f32, paint: &Paint, open: bool) -> bool {
    let shape = Plate::new(CONTROL).rounded(0.7 * u);
    let hit = press(ui, id, &shape, cell);
    let p = ui.painter();
    fill(p, cell.shrink(0.2 * u), 0.6 * u, paint);
    let (width, ink) = if open {
        (0.3, PINK)
    } else {
        (
            0.2,
            Color32::from_white_alpha(56 + (100. * hit.hover) as u8),
        )
    };
    shape.ring(width * u, ink).paint(p, Region::new(cell));
    hit.ring(p, shape, cell, u);
    hit.clicked
}

/// Hue, saturation and brightness, from 0 to 1.
fn split(color: [u8; 3]) -> [f32; 3] {
    let (h, s, v) = hsv_from_rgb(color.map(|part| f32::from(part) / 255.));
    [h, s, v]
}
fn join([h, s, v]: [f32; 3]) -> [u8; 3] {
    rgb_from_hsv((h, s, v)).map(|part| (part * 255.).round().clamp(0., 255.) as u8)
}

/// Every colour: brightness upwards, saturation to the right, hue below.
fn wheel(ui: &Ui, id: Id, column: &mut Column, color: &mut [u8; 3]) {
    let u = column.u;
    // Grey has no hue: the last one is kept until the colour changes.
    let known = ui.data(|d| d.get_temp::<[f32; 3]>(id));
    let mut now = known
        .filter(|now| join(*now) == *color)
        .unwrap_or_else(|| split(*color));
    let before = now;
    let square = column.next(13., 1.);
    let line = column.next(2.2, 1.2);
    let p = ui.painter();
    let mut mesh = Mesh::default();
    let side = 12u32;
    for y in 0..=side {
        for x in 0..=side {
            let at = vec2(x as f32, y as f32) / side as f32;
            let [r, g, b] = join([now[0], at.x, 1. - at.y]);
            mesh.colored_vertex(square.min + at * square.size(), Color32::from_rgb(r, g, b));
        }
    }
    for y in 0..side {
        for x in 0..side {
            let a = y * (side + 1) + x;
            mesh.add_triangle(a, a + 1, a + side + 1);
            mesh.add_triangle(a + 1, a + side + 2, a + side + 1);
        }
    }
    p.add(Shape::mesh(mesh));
    let mut mesh = Mesh::default();
    for i in 0..=36u32 {
        let t = i as f32 / 36.;
        let [r, g, b] = join([t, 1., 1.]);
        let x = line.left() + t * line.width();
        for y in [line.top(), line.bottom()] {
            mesh.colored_vertex(pos2(x, y), Color32::from_rgb(r, g, b));
        }
        if i > 0 {
            let a = 2 * (i - 1);
            mesh.add_triangle(a, a + 1, a + 2);
            mesh.add_triangle(a + 1, a + 2, a + 3);
        }
    }
    p.add(Shape::mesh(mesh));
    let hit = ui.interact(square, id.with("square"), Sense::click_and_drag());
    if let Some(at) = hit
        .interact_pointer_pos()
        .filter(|_| hit.is_pointer_button_down_on())
    {
        let at = (at - square.min) / square.size();
        now[1] = at.x.clamp(0., 1.);
        now[2] = 1. - at.y.clamp(0., 1.);
    }
    let hit = ui.interact(
        line.expand2(vec2(0., 0.4 * u)),
        id.with("hue"),
        Sense::click_and_drag(),
    );
    if let Some(at) = hit
        .interact_pointer_pos()
        .filter(|_| hit.is_pointer_button_down_on())
    {
        now[0] = ((at.x - line.left()) / line.width()).clamp(0., 1.);
    }
    let ring = Stroke::new(0.3 * u, Color32::WHITE);
    let [r, g, b] = join(now);
    let at = square.min + vec2(now[1], 1. - now[2]) * square.size();
    p.circle(at, 0.9 * u, Color32::from_rgb(r, g, b), ring);
    let [r, g, b] = join([now[0], 1., 1.]);
    let at = pos2(line.left() + now[0] * line.width(), line.center().y);
    p.circle(at, 1.2 * u, Color32::from_rgb(r, g, b), ring);
    if now != before {
        *color = join(now);
    }
    ui.data_mut(|d| d.insert_temp(id, now));
}

/// The bar with its stops: a click adds one, a drag moves one.
fn stops(ui: &Ui, id: Id, column: &mut Column, gradient: &mut Gradient, chosen: &mut usize) {
    let u = column.u;
    let bar = column.next(4., 1.).shrink2(vec2(0.9 * u, 0.4 * u));
    let line = Paint::Gradient(Gradient {
        way: Course::Linear,
        angle: 0.,
        ..gradient.clone()
    });
    fill(ui.painter(), bar, 0., &line);
    let whole = ui.interact(bar, id.with("bar"), Sense::click());
    let place = |x: f32| (((x - bar.left()) / bar.width()).clamp(0., 1.) * 100.).round() / 100.;
    let mut added = None;
    if whole.hovered() && gradient.stops.len() < MOST_STOPS {
        ui.ctx().set_cursor_icon(CursorIcon::Copy);
        if whole.clicked()
            && let Some(at) = whole.interact_pointer_pos()
        {
            added = Some(place(at.x));
        }
    }
    for i in 0..gradient.stops.len() {
        let (at, [r, g, b]) = gradient.stops[i];
        let middle = pos2(bar.left() + at * bar.width(), bar.center().y);
        let cell = Rect::from_center_size(middle, vec2(1.8, 4.) * u);
        let hit = ui.interact(cell.expand(0.2 * u), id.with(i), Sense::click_and_drag());
        if hit.hovered() || hit.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        if hit.clicked() || hit.drag_started() {
            *chosen = i;
        }
        if hit.dragged()
            && let Some(at) = hit.interact_pointer_pos()
        {
            gradient.stops[i].0 = place(at.x);
        }
        let edge = if *chosen == i { PINK } else { Color32::WHITE };
        ui.painter().rect(
            cell,
            0.6 * u,
            Color32::from_rgb(r, g, b),
            Stroke::new(0.3 * u, edge),
            egui::StrokeKind::Inside,
        );
    }
    if let Some(at) = added {
        gradient.stops.push((at, rgb(gradient.at(at))));
        *chosen = gradient.stops.len() - 1;
    }
    let more = gradient.stops.len() < MOST_STOPS;
    column.note(
        ui,
        tr(if more {
            "skin.stops"
        } else {
            "skin.stops_full"
        }),
    );
    if gradient.stops.len() < 3 {
        return;
    }
    let button = Button::new(tr("skin.stop_away"), Tone::Normal);
    let cell = column.next(3.4, 1.);
    if button.show(ui, id.with("away"), cell, u).clicked {
        gradient.stops.remove(*chosen);
        *chosen = 0;
    }
}

/// Everything about one colour. `near` are the ones of the skin.
pub(super) fn editor(
    ui: &mut Ui,
    column: &mut Column,
    spot: Spot,
    chosen: &mut usize,
    paint: &mut Paint,
    near: &[Color32],
) {
    let u = column.u;
    let id = Id::new(("skin-paint", spot));
    let known = id.with("height");
    let height = ui.data(|d| d.get_temp::<f32>(known)).unwrap_or(30. * u);
    let card = Rect::from_min_size(pos2(column.left, column.y), vec2(column.width, height));
    Plate::new(SURFACE)
        .rounded(0.9 * u)
        .paint(ui.painter(), Region::new(card));
    let mut inner = Column {
        left: column.left + 1.2 * u,
        width: column.width - 2.4 * u,
        y: column.y + 1.2 * u,
        u,
    };
    let hue = spot.hue();
    let mut kind = usize::from(paint.gradient().is_some());
    let kinds = [tr("skin.fixed"), tr("skin.gradient")];
    if Choice::new(&kinds).show(ui, id.with("kind"), inner.next(3.8, 1.2), u, &mut kind) {
        *paint = if kind == 0 {
            Paint::fixed(paint.flat())
        } else {
            Paint::Gradient(paint.graded(hue.ways()[0]))
        };
        *chosen = 0;
    }
    if let Paint::Gradient(gradient) = paint {
        *chosen = (*chosen).min(gradient.stops.len() - 1);
        stops(ui, id.with("stops"), &mut inner, gradient, chosen);
    }
    let mut color = match paint {
        Paint::Fixed(color) => *color,
        Paint::Gradient(gradient) => gradient.stops[*chosen].1,
    };
    let before = color;
    wheel(ui, id.with(("wheel", *chosen)), &mut inner, &mut color);
    let row = inner.next(4., 1.2);
    let field = id.with("hex");
    let typed = ui.memory(|m| m.has_focus(field));
    let mut text = if typed {
        ui.data(|d| d.get_temp::<String>(field)).unwrap_or_default()
    } else {
        hex(color)
    };
    let was = text.clone();
    let cell = row.with_max_x(row.left() + 11. * u);
    let hit = Field::new("")
        .fill(CONTROL)
        .most(7)
        .show(ui, field, cell, u, &mut text);
    if hit.has_focus() {
        if text != was
            && let Some(new) = from_hex(&text)
        {
            color = new;
        }
        ui.data_mut(|d| d.insert_temp(field, text));
    }
    let mut x = cell.right() + 1.4 * u;
    for (i, near) in near.iter().enumerate().take(6) {
        let cell = Rect::from_min_size(pos2(x, row.center().y - 1.2 * u), vec2(2.4, 2.4) * u);
        x += 3.1 * u;
        let shape = Plate::new(*near).rounded(1.2 * u);
        let hit = press_with(ui, id.with(("near", i)), &shape, cell, Sense::click());
        let p = ui.painter();
        p.circle(
            cell.center(),
            (1.1 + 0.2 * hit.hover) * u,
            *near,
            Stroke::new(0.2 * u, Color32::from_white_alpha(64)),
        );
        hit.ring(p, shape, cell, u);
        if hit.clicked {
            color = rgb(*near);
        }
    }
    if color != before {
        match paint {
            Paint::Fixed(now) => *now = color,
            Paint::Gradient(gradient) => gradient.stops[*chosen].1 = color,
        }
    }
    if let Paint::Gradient(gradient) = paint {
        shape(ui, id, &mut inner, hue, gradient);
    }
    let height = inner.y - card.top() + 0.4 * u;
    if (height - card.height()).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(known, height));
        ui.ctx().request_repaint();
    }
    column.y = card.top() + height + 1.2 * u;
}

/// How the gradient lies, and whether it turns.
fn shape(ui: &Ui, id: Id, inner: &mut Column, hue: Hue, gradient: &mut Gradient) {
    let u = inner.u;
    let list = |name: &str, key: &str, options: &[&str], now: usize, inner: &mut Column| {
        let cell = inner.next(4.4, 0.6);
        let label = Label::new(1.6 * u, TEXT);
        label.paint(ui.painter(), Region::new(cell), Align2::LEFT_CENTER, name);
        let mut chosen = now;
        let cell = cell
            .with_min_x(cell.right() - 18. * u)
            .shrink2(vec2(0., 0.3 * u));
        kit::Select::new(options).show(ui, id.with(key), cell, u, &mut chosen);
        chosen
    };
    let ways = hue.ways();
    if ways.len() > 1 {
        let names: Vec<_> = ways
            .iter()
            .map(|way| {
                tr(match way {
                    Course::Linear => "skin.linear",
                    Course::Radial => "skin.radial",
                    Course::Conic => "skin.conic",
                    Course::Along => "skin.along",
                })
            })
            .collect();
        let now = ways
            .iter()
            .position(|way| *way == gradient.way)
            .unwrap_or(0);
        gradient.way = ways[list(tr("skin.type"), "way", &names, now, inner)];
    }
    let slider = |name, max: f64, step, inner: &mut Column, value: &mut f32| {
        let mut now = f64::from(*value);
        let least = if step < 1. { step } else { 0. };
        let slider = Slider::new(name, least, max, step);
        let slider = if step < 1. {
            slider.decimals(2)
        } else {
            slider.suffix("°")
        };
        if slider.show(ui, id.with(name), inner.next(5.4, 0.6), u, &mut now) {
            *value = now as f32;
        }
    };
    let turns = hue.turns() && gradient.way != Course::Radial;
    if matches!(gradient.way, Course::Linear | Course::Conic) {
        slider(tr("skin.angle"), 360., 5., inner, &mut gradient.angle);
    }
    if turns {
        let spins = [Spin::Still, Spin::Beat, Spin::Free];
        let names = [tr("skin.still"), tr("skin.beat"), tr("skin.free")];
        let now = spins
            .iter()
            .position(|spin| *spin == gradient.spin)
            .unwrap_or(0);
        gradient.spin = spins[list(tr("skin.rotation"), "spin", &names, now, inner)];
        if gradient.spin != Spin::Still {
            let name = if gradient.spin == Spin::Beat {
                tr("skin.per_beat")
            } else {
                tr("skin.per_second")
            };
            slider(name, 2., 0.05, inner, &mut gradient.turns);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_survives_its_place_on_the_wheel() {
        for color in [[255, 102, 171], [0, 0, 0], [255; 3], [12, 200, 77]] {
            assert_eq!(join(split(color)), color);
        }
    }
}
