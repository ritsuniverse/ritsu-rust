//! The veil with its holes, the frame around what is shown, and the cards.
use super::{
    Guide, Open, Place,
    place::{Other, card as beside},
    steps::{Facts, Shown, Step},
};
use crate::{footer, shortcuts::Command as Cmd};
use egui::{
    Align2, Area, Color32, Context, Id, Key, LayerId, Mesh, Modifiers, Order, Painter, Pos2, Rect,
    Sense, Shape, Ui, Vec2, pos2, vec2,
};
use ritsu_contracts::guide::Style;
use ritsu_framework::ui::{
    Grid, Label, Panel, Region, SLANT,
    colors::*,
    cue::{self, Voice},
    drawing,
    kit::{self, Button, Kind},
    motion, press,
    spot::{self, Form, Spot},
    turned,
};
use ritsu_lang::tr;

const VEIL: Color32 = Color32::from_rgba_premultiplied(9, 8, 14, 204);
const SOFT: Color32 = Color32::from_rgb(220, 216, 236);
/// Seconds to go from one step to the next.
const TRAVEL: f64 = 0.45;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Act {
    Off,
    End,
    Back,
    Next,
}

fn layer(name: &str) -> LayerId {
    LayerId::new(Order::Tooltip, Id::new(("guide", name)))
}

/// Around what is shown, with some air.
fn around(spot: Spot, u: f32) -> Rect {
    match spot.form {
        Form::Leaning => spot.rect.expand2(vec2(0.2 + 0.2 * SLANT, 0.2) * u),
        _ => spot.rect.expand(0.6 * u),
    }
}

/// Several parts make one frame.
fn found(ctx: &Context, step: &Step) -> Option<Spot> {
    let screen = ctx.screen_rect();
    let spots = step.at.iter().filter_map(|name| spot::find(ctx, name));
    let whole = spots.reduce(|a, b| Spot {
        rect: a.rect.union(b.rect),
        form: a.form,
    })?;
    // A circle stays one, even partly outside.
    let rect = if whole.form == Form::Upright {
        whole.rect.intersect(screen)
    } else {
        whole.rect
    };
    rect.is_positive().then_some(Spot { rect, ..whole })
}

/// Left and right ends of a hole at this height.
fn cut(rect: Rect, form: Form, u: f32, y: f32) -> Option<(f32, f32)> {
    if y < rect.top() || y > rect.bottom() {
        return None;
    }
    let (left, right) = (rect.left(), rect.right());
    let near = (y - rect.top()).min(rect.bottom() - y);
    let inset = |radius: f32| {
        let away = (radius - near).max(0.);
        radius - (radius * radius - away * away).max(0.).sqrt()
    };
    Some(match form {
        Form::Leaning => {
            let lean = SLANT * rect.height();
            let shift = SLANT * (rect.bottom() - y);
            (left + shift, right - lean + shift)
        }
        Form::Round => {
            let inset = inset(rect.width().min(rect.height()) * 0.5);
            (left + inset, right - inset)
        }
        Form::Upright => {
            let inset = inset((1.2 * u).min(rect.height() / 3.));
            (left + inset, right - inset)
        }
    })
}

/// Everything but the holes, one line of pixels at a time: they may overlap.
fn veil(p: &Painter, screen: Rect, u: f32, holes: &[(Rect, Form)], opacity: f32) {
    let pixel = 1. / p.pixels_per_point();
    let lines = (screen.height() / pixel).round() as usize;
    let mut mesh = Mesh::default();
    let color = VEIL.gamma_multiply(opacity);
    let mut add = |top: usize, bottom: usize, parts: &[(f32, f32)]| {
        let y = |line: usize| screen.top() + line as f32 * pixel;
        for &(left, right) in parts {
            let part = Rect::from_min_max(pos2(left, y(top)), pos2(right, y(bottom)));
            mesh.add_colored_rect(part, color);
        }
    };
    let mut same: (usize, Vec<(f32, f32)>) = (0, vec![]);
    for line in 0..lines {
        let y = screen.top() + (line as f32 + 0.5) * pixel;
        let mut open: Vec<_> = holes
            .iter()
            .filter_map(|&(rect, form)| cut(rect, form, u, y))
            .collect();
        open.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut parts = vec![];
        let mut x = screen.left();
        for (left, right) in open {
            if left > x {
                parts.push((x, left.min(screen.right())));
            }
            x = x.max(right);
        }
        if x < screen.right() {
            parts.push((x, screen.right()));
        }
        if line == 0 || parts != same.1 {
            add(same.0, line, &same.1);
            same = (line, parts);
        }
    }
    add(same.0, lines, &same.1);
    p.add(Shape::mesh(mesh));
}

fn outline(p: &Painter, rect: Rect, form: Form, u: f32, width: f32, color: Color32) {
    let out = rect.expand(width);
    if form == Form::Round {
        let radius = 0.5 * rect.width().min(rect.height()) + 0.5 * width;
        p.circle_stroke(rect.center(), radius, (width, color));
        return;
    }
    let shape = Panel::new(Color32::TRANSPARENT);
    let shape = if form == Form::Leaning {
        shape.rounded(0.6 * u).slanted()
    } else {
        shape.rounded((1.2 * u).min(rect.height() / 3.) + width)
    };
    shape.ring(width, color).paint(p, Region::new(out));
}

/// Writes down a card, or only measures it without a painter.
struct Pen<'a> {
    ctx: &'a Context,
    p: Option<&'a Painter>,
    left: f32,
    right: f32,
    y: f32,
    u: f32,
}
impl Pen<'_> {
    fn text(&mut self, label: Label, text: &str, height: f32, left: f32) {
        for line in label.lines(self.ctx, text, self.right - left) {
            if let Some(p) = self.p {
                let cell = Rect::from_min_size(
                    pos2(left, self.y),
                    vec2(self.right - left + self.u, height * self.u),
                );
                label.paint(p, Region::new(cell), Align2::LEFT_CENTER, &line);
            }
            self.y += height * self.u;
        }
    }

    fn key_width(&self, key: Shown, size: f32) -> f32 {
        let label = Label::new(size * self.u, TEXT).bold();
        match key {
            Shown::Arrow(_) => 3. * self.u,
            _ => label.measure(self.ctx, &key.text(self.ctx)).x + 1.6 * self.u,
        }
    }
    fn key(&self, key: Shown, size: f32, at: Pos2) {
        let Some(p) = self.p else { return };
        let u = self.u;
        let area = Rect::from_min_size(
            pos2(at.x, at.y - 0.75 * size * u),
            vec2(self.key_width(key, size), 1.5 * size * u),
        );
        Panel::new(CONTROL)
            .rounded(0.6 * u)
            .paint(p, Region::new(area));
        if let Shown::Arrow(turns) = key {
            let angle = f32::from(turns) * std::f32::consts::FRAC_PI_2;
            turned(p, area.center(), angle, |p| {
                drawing::UP.paint(p, area.center(), 1.1 * size * u, TEXT, 0.);
            });
            return;
        }
        let label = Label::new(size * u, TEXT).bold();
        label.at(p, area.center(), Align2::CENTER_CENTER, &key.text(self.ctx));
    }
    fn keys_width(&self, keys: &[Shown], size: f32) -> f32 {
        let widths = keys
            .iter()
            .map(|key| self.key_width(*key, size) + 0.6 * self.u);
        widths.sum()
    }
    fn keys(&self, keys: &[Shown], size: f32, mut at: Pos2) {
        for key in keys {
            self.key(*key, size, at);
            at.x += self.key_width(*key, size) + 0.6 * self.u;
        }
    }

    /// Keys on the left, what they do on the right.
    fn table(&mut self, step: &Step, size: f32, text: f32) {
        let u = self.u;
        let widths = step.table.iter().map(|(key, _)| self.key_width(*key, size));
        let widest = widths.fold(0., f32::max);
        let label = Label::new(text * u, SOFT);
        for (key, what) in step.table {
            self.y += 0.6 * u;
            let top = self.y;
            let x = self.left + widest - self.key_width(*key, size);
            self.key(*key, size, pos2(x, top + 1.1 * u));
            self.text(label, tr(what), 2.2, self.left + widest + 1.4 * u);
        }
    }
}

/// The card of one step, over its buttons. Returns its height.
fn body(pen: &mut Pen<'_>, open: &Open) -> f32 {
    let (u, top) = (pen.u, pen.y);
    let step = open.step();
    let hands = open.style == Style::Try;
    pen.y += 1.8 * u;
    if let Some(p) = pen.p {
        let y = pen.y + 0.9 * u;
        let name = Label::new(1.5 * u, SECONDARY);
        name.at(p, pos2(pen.left, y), Align2::LEFT_CENTER, open.place.name());
        let mut x = pen.right;
        for i in (0..open.steps.len()).rev() {
            let (width, color) = match i.cmp(&open.at) {
                std::cmp::Ordering::Less => (0.8, LILAC),
                std::cmp::Ordering::Equal => (2.2, PINK),
                std::cmp::Ordering::Greater => (0.8, Color32::from_white_alpha(46)),
            };
            let dot = Rect::from_min_size(pos2(x - width * u, y - 0.4 * u), vec2(width, 0.8) * u);
            p.rect_filled(dot, 0.4 * u, color);
            x -= (width + 0.6) * u;
        }
    }
    pen.y += 2.8 * u;
    pen.text(
        Label::new(2.4 * u, TEXT).weight(800),
        step.title(),
        2.9,
        pen.left,
    );
    pen.y += 0.6 * u;
    if open.done.is_some() {
        if let Some(p) = pen.p {
            let lime = Color32::from_rgb(179, 255, 102);
            let y = pen.y + 1.2 * u;
            drawing::CHECK.paint(p, pos2(pen.left + 0.9 * u, y), 1.9 * u, lime, 0.);
            let at = pos2(pen.left + 2.6 * u, y);
            Label::new(1.7 * u, SOFT).at(p, at, Align2::LEFT_CENTER, tr("guide.done"));
        }
        pen.y += 2.4 * u;
    } else {
        let text = step.gesture().filter(|_| hands).unwrap_or(step.text());
        pen.text(Label::new(1.7 * u, SOFT), text, 2.4, pen.left);
    }
    if !hands && !step.table.is_empty() {
        pen.y += 0.8 * u;
        pen.table(step, 1.5, 1.7);
    }
    if !step.keys.is_empty() {
        pen.keys(step.keys, 1.5, pos2(pen.left, pen.y + 2.2 * u));
        pen.y += 3.4 * u;
    }
    pen.y += 1.6 * u;
    pen.y - top
}

/// The small card of the style that shows everything at once.
fn small(pen: &mut Pen<'_>, step: &Step) -> f32 {
    let (u, top) = (pen.u, pen.y);
    pen.y += 1.2 * u;
    let keys = pen.keys_width(step.keys, 1.35);
    let at = pos2(pen.right - keys + 0.6 * u, pen.y + 1.15 * u);
    pen.keys(step.keys, 1.35, at);
    let right = pen.right;
    pen.right -= keys;
    pen.text(
        Label::new(1.9 * u, TEXT).weight(800),
        step.title(),
        2.3,
        pen.left,
    );
    pen.right = right;
    pen.y += 0.3 * u;
    pen.text(Label::new(1.6 * u, SOFT), step.text(), 2.2, pen.left);
    if !step.table.is_empty() {
        pen.y += 0.3 * u;
        pen.table(step, 1.35, 1.6);
    }
    pen.y += 1.3 * u;
    pen.y - top
}

fn face(p: &Painter, rect: Rect, u: f32, radius: f32) {
    Panel::new(RAISED)
        .rounded(radius * u)
        .shadow(vec2(0., 1.6 * u), 5. * u, Color32::from_black_alpha(204))
        .paint(p, Region::new(rect));
}

/// Where the screen has no bar with the button. True once clicked.
pub(super) fn button(ctx: &Context, place: Place, lit: bool) -> bool {
    let screen = ctx.screen_rect();
    let u = Grid::new(screen).unit;
    let square = |at: Pos2, side: f32| Rect::from_min_size(at, Vec2::splat(side * u));
    let bar = spot::find(ctx, "bar.guide");
    let area = match place {
        // Their bar has it, unless the player put it away.
        Place::Skin | Place::Interface if bar.is_some() => None,
        Place::Results | Place::Analysis => {
            let at = spot::find(ctx, "results.close").map_or_else(
                || screen.right_top() + vec2(-6.2, 2.) * u,
                |close| close.rect.left_center() - vec2(5.2, 2.1) * u,
            );
            Some(square(at, 4.2))
        }
        Place::Launch | Place::Skin | Place::Interface => {
            let corner = screen.right_bottom() - vec2(2., 0.5 * (footer::HEIGHT - 4.2)) * u;
            Some(square(corner - Vec2::splat(4.2 * u), 4.2))
        }
        // The bar is there, but it does not react behind the mods.
        Place::Mods => bar.map(|spot| spot.rect),
        Place::Settings => Some(square(screen.min + vec2(70.6, 1.7) * u, 3.8)),
        Place::Replay => spot::find(ctx, "replay.bar")
            .map(|spot| square(spot.rect.right_center() + vec2(1., -2.1) * u, 4.2)),
        // The bar of the editor has its own.
        Place::Edit
        | Place::EditOptions
        | Place::Home
        | Place::Select
        | Place::Queue
        | Place::Library
        | Place::Get
        | Place::Profile => None,
    };
    let Some(area) = area.filter(|area| screen.contains_rect(*area)) else {
        return false;
    };
    let id = Id::new("guide-button");
    let over = place == Place::Mods;
    Area::new(layer("button").id)
        .order(Order::Tooltip)
        .fixed_pos(area.min)
        .constrain(false)
        .default_size(area.size())
        .fade_in(false)
        .show(ctx, |ui| {
            ui.set_min_size(area.size());
            let shape = Panel::new(CONTROL).rounded(0.8 * u);
            let hit = press(ui, id, &shape, area);
            cue::voice(ctx, id, Voice::BUTTON);
            if !over {
                let light = hit.hover.max(f32::from(lit));
                Panel::new(CONTROL.lerp_to_gamma(HOVER, light))
                    .rounded(0.8 * u)
                    .paint(ui.painter(), Region::new(area));
                let ink = if lit { PINK } else { TEXT };
                drawing::HELP.paint(ui.painter(), area.center(), 2.2 * u, ink, 0.);
            } else if hit.hover > 0. {
                let light = Color32::from_white_alpha((31. * hit.hover) as u8);
                ui.painter().rect_filled(area, 0., light);
            }
            hit.ring(ui.painter(), shape, area, u);
            kit::tip(ui, &hit, u, &tip(ctx));
            hit.clicked
        })
        .inner
}
/// Its name and its key.
pub(crate) fn tip(ctx: &Context) -> String {
    format!("{}  {}", tr("guide.show"), Cmd::Guide.active(ctx).label())
}

impl Guide {
    pub(super) fn show(&mut self, ctx: &Context, facts: &Facts) {
        let Some(open) = &mut self.open else { return };
        let screen = ctx.screen_rect();
        let u = Grid::new(screen).unit;
        let waits = open.waits();
        let mut act = None;
        if waits {
            // Tab also moved the keyboard behind.
            let focused = ctx.memory(|m| m.focused());
            if focused != self.focus {
                ctx.memory_mut(|m| match (self.focus, focused) {
                    (Some(id), _) => m.request_focus(id),
                    (None, Some(id)) => m.surrender_focus(id),
                    _ => {}
                });
            }
            act = keys(ctx, open);
        }
        if open.style == Style::All {
            if all(ctx, screen, u, open) || act.is_some() {
                self.finish(ctx);
            }
            return;
        }
        act = act.or(one(ctx, screen, u, open));
        match act {
            None => {}
            Some(Act::Next) => self.go(ctx, 1, facts),
            Some(Act::Back) => self.go(ctx, -1, facts),
            Some(Act::End) => self.finish(ctx),
            Some(Act::Off) => {
                self.finish(ctx);
                self.off = true;
            }
        }
    }
}

/// The buttons of a card: links on the left, then the others.
fn acts(open: &Open) -> Vec<(Act, &'static str)> {
    let end = open.at + 1 == open.steps.len();
    if open.style == Style::Try {
        let skip = (!end).then_some((Act::Next, tr("guide.skip_step")));
        let close = Some((Act::End, tr("guide.close")));
        return close.into_iter().chain(skip).collect();
    }
    let off = open.auto && open.at == 0;
    let next = if end {
        tr("guide.finish")
    } else {
        tr("guide.next")
    };
    [
        off.then_some((Act::Off, tr("guide.turn_off"))),
        (!end).then_some((Act::End, tr("guide.skip"))),
        (open.at > 0).then_some((Act::Back, tr("guide.back"))),
        Some((Act::Next, next)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// While the screen waits, every key is for the guide.
fn keys(ctx: &Context, open: &mut Open) -> Option<Act> {
    let pressed: Vec<(Key, Modifiers)> = ctx.input_mut(|i| {
        let mut keys = vec![];
        i.events.retain(|event| match event {
            egui::Event::Key {
                key,
                pressed: true,
                repeat,
                modifiers,
                ..
            } => {
                if !repeat && !matches!(key, Key::F5 | Key::F11 | Key::F12) {
                    keys.push((*key, *modifiers));
                }
                false
            }
            egui::Event::Text(_) => false,
            _ => true,
        });
        keys
    });
    for (key, modifiers) in pressed {
        if open.style == Style::All {
            return Some(Act::End);
        }
        match key {
            Key::Escape => return Some(Act::End),
            Key::Tab => {
                let acts = acts(open);
                let now = open.chosen.unwrap_or(Act::Next);
                let at = acts.iter().position(|(act, _)| *act == now).unwrap_or(0);
                let by = if modifiers.shift { acts.len() - 1 } else { 1 };
                open.chosen = Some(acts[(at + by) % acts.len()].0);
            }
            Key::Enter | Key::Space => return Some(open.chosen.unwrap_or(Act::Next)),
            Key::ArrowRight | Key::ArrowDown => return Some(Act::Next),
            Key::ArrowLeft | Key::ArrowUp | Key::Backspace if open.at > 0 => {
                return Some(Act::Back);
            }
            _ => {}
        }
    }
    None
}

fn sheet(ctx: &Context, area: Rect, name: &str, draw: impl FnOnce(&mut Ui)) {
    let layer = layer(name);
    Area::new(layer.id)
        .order(layer.order)
        .fixed_pos(area.min)
        .constrain(false)
        .default_size(area.size())
        .fade_in(false)
        .sense(Sense::click())
        .show(ctx, |ui| {
            ui.set_min_size(area.size());
            ui.set_clip_rect(ctx.screen_rect());
            draw(ui);
        });
    ctx.move_to_top(layer);
}

/// One step: the frame goes to what it shows, and its card next to it.
fn one(ctx: &Context, screen: Rect, u: f32, open: &mut Open) -> Option<Act> {
    let step = open.step();
    let shown = found(ctx, step);
    let waits = open.waits();
    if !waits && shown.is_none() {
        // What it asks for is not on the screen now.
        return None;
    }
    let now = ctx.input(|i| i.time);
    let t = if motion::reduced(ctx) {
        1.
    } else {
        ((now - open.moved) / TRAVEL).clamp(0., 1.) as f32
    };
    if t < 1. {
        ctx.request_repaint();
    }
    let come = motion::out_quint(t);
    let width = (44. * u).min(screen.width() - 2.8 * u);
    let pad = 2.2 * u;
    let mut pen = Pen {
        ctx,
        p: None,
        left: 0.,
        right: width - 2. * pad,
        y: 0.,
        u,
    };
    let height = body(&mut pen, open) + 5.6 * u;
    let hole = shown.map_or(
        Rect::from_center_size(screen.center(), Vec2::ZERO),
        |spot| around(spot, u),
    );
    let place = beside(shown.map(|s| s.rect), vec2(width, height), screen, u, &[]);
    let (hole, place) = match open.from {
        Some((old, was)) => {
            let corner = was.min.lerp(place.min, come);
            (
                old.lerp_towards(&hole, come),
                Rect::from_min_size(corner, place.size()),
            )
        }
        None => (hole, place),
    };
    open.last = Some((hole, place));
    let form = shown.map_or(Form::Upright, |spot| spot.form);
    let first = open.from.is_none();
    let fade = if first { (t * 2.).min(1.) } else { 1. };
    let area = if waits { screen } else { place };
    if !waits {
        // Nothing to click there: the screen behind keeps its pointer.
        let p = &mut ctx.layer_painter(layer("frame"));
        p.set_clip_rect(screen);
        let beat = if motion::reduced(ctx) {
            0.
        } else {
            ctx.request_repaint();
            0.5 - 0.5 * (now * std::f64::consts::TAU / 1.6).cos() as f32
        };
        let halo = PINK.gamma_multiply(0.25 * beat * fade);
        outline(p, hole.expand(0.3 * u), form, u, 0.8 * u * beat, halo);
        outline(p, hole, form, u, 0.3 * u, PINK.gamma_multiply(fade));
    }
    let mut act = None;
    sheet(ctx, area, "card", |ui| {
        if waits {
            let id = Id::new("guide-behind");
            let hit = ui.interact(screen, id, Sense::click());
            let at = hit.interact_pointer_pos();
            if hit.clicked() && at.is_some_and(|at| hole.contains(at)) {
                act = Some(Act::Next);
            }
            let holes: Vec<_> = shown.map(|_| (hole, form)).into_iter().collect();
            veil(ui.painter(), screen, u, &holes, fade);
            if shown.is_some() {
                let p = ui.painter();
                outline(p, hole, form, u, 0.3 * u, PINK.gamma_multiply(fade));
            }
        }
        // A click on the card itself does nothing.
        ui.interact(place, Id::new("guide-card"), Sense::click());
        ui.multiply_opacity(fade);
        face(ui.painter(), place, u, 1.2);
        let p = &mut ui.painter().clone();
        p.multiply_opacity((t * 2.).min(1.));
        let mut pen = Pen {
            ctx,
            p: Some(p),
            left: place.left() + pad,
            right: place.right() - pad,
            y: place.top(),
            u,
        };
        body(&mut pen, open);
        act = foot(ui, place, u, pad, open).or(act);
    });
    act
}

fn foot(ui: &Ui, card: Rect, u: f32, pad: f32, open: &Open) -> Option<Act> {
    let mut done = None;
    let y = card.bottom() - 3.7 * u;
    let (mut left, mut right) = (card.left() + pad, card.right() - pad);
    let acts = acts(open);
    let link = |act: &Act| matches!(act, Act::Off | Act::End);
    let ring = |rect: Rect, act: Act| {
        if open.chosen == Some(act) {
            let shape = Panel::new(Color32::TRANSPARENT).rounded(0.8 * u);
            let shape = shape.ring(0.25 * u, LILAC);
            shape.paint(ui.painter(), Region::new(rect.expand(0.4 * u)));
        }
    };
    for (act, name) in acts.iter().rev().filter(|(act, _)| !link(act)) {
        let id = Id::new(("guide", *act));
        let width = Label::new(1.7 * u, TEXT).bold().measure(ui.ctx(), name).x + 4. * u;
        let rect = Rect::from_min_max(pos2(right - width, y - 1.9 * u), pos2(right, y + 1.9 * u));
        let strong = *act == Act::Next && open.style != Style::Try;
        let kind = if strong { Kind::Primary } else { Kind::Normal };
        if Button::new(name, kind).show(ui, id, rect, u).clicked {
            done = Some(*act);
        }
        ring(rect, *act);
        right = rect.left() - u;
    }
    for (act, name) in acts.iter().filter(|(act, _)| link(act)) {
        let id = Id::new(("guide", *act));
        let label = Label::new(1.6 * u, SECONDARY);
        let width = label.measure(ui.ctx(), name).x;
        let rect = Rect::from_min_size(pos2(left, y - 1.6 * u), vec2(width, 3.2 * u));
        let hit = press(ui, id, &Panel::new(RAISED), rect);
        cue::voice(ui.ctx(), id, Voice::BUTTON);
        let label = label.ink(SECONDARY.lerp_to_gamma(TEXT, hit.hover));
        let line = label.at(ui.painter(), rect.left_center(), Align2::LEFT_CENTER, name);
        if hit.hover > 0. {
            let pen = ((0.1 * u).max(1.), TEXT.gamma_multiply(hit.hover));
            ui.painter().hline(line.x_range(), y + u, pen);
        }
        ring(rect, *act);
        if hit.clicked {
            done = Some(*act);
        }
        left = rect.right() + 1.8 * u;
    }
    done
}

/// Everything at once. True when it closes.
fn all(ctx: &Context, screen: Rect, u: f32, open: &Open) -> bool {
    let now = ctx.input(|i| i.time);
    let fade = if motion::reduced(ctx) {
        1.
    } else {
        ((now - open.moved) / 0.22).clamp(0., 1.) as f32
    };
    if fade < 1. {
        ctx.request_repaint();
    }
    let ok = tr("guide.ok");
    let width = Label::new(1.7 * u, TEXT).bold().measure(ctx, ok).x + 7.2 * u;
    let end = Rect::from_min_size(
        pos2(screen.center().x - 0.5 * width, screen.bottom() - 6.6 * u),
        vec2(width, 4.4 * u),
    );
    let spots: Vec<_> = open.steps.iter().map(|step| found(ctx, step)).collect();
    let mut put = vec![Other {
        rect: end,
        card: true,
    }];
    let wide = (screen.width() / screen.height() - 16. / 9.).abs() < 0.06;
    // The places that were chosen by hand, then the smallest parts.
    let mut order: Vec<usize> = (0..open.steps.len()).collect();
    let size_of = |i: usize| spots[i].map_or(0., |spot| spot.rect.area());
    let chosen = |i: usize| wide && open.steps[i].card.is_some();
    order.sort_by(|&a, &b| {
        let by_hand = chosen(b).cmp(&chosen(a));
        by_hand.then(size_of(a).total_cmp(&size_of(b)))
    });
    let mut cards = vec![Rect::NOTHING; open.steps.len()];
    let width = (32. * u).min(screen.width() - 2.8 * u);
    let pad = 1.5 * u;
    for i in order {
        let mut pen = Pen {
            ctx,
            p: None,
            left: 0.,
            right: width - 2. * pad,
            y: 0.,
            u,
        };
        let size = vec2(width, small(&mut pen, open.steps[i]));
        let hint = open.steps[i].card.filter(|_| wide);
        cards[i] = if let Some([x, y]) = hint {
            let most = screen.max - size - Vec2::splat(u);
            let at = (screen.min + vec2(x, y) * u).min(most);
            Rect::from_min_size(at, size)
        } else {
            let others = spots.iter().enumerate().filter(|(j, _)| *j != i);
            let others = others.filter_map(|(_, spot)| {
                spot.map(|spot| Other {
                    rect: spot.rect,
                    card: false,
                })
            });
            let others: Vec<_> = put.iter().copied().chain(others).collect();
            beside(spots[i].map(|spot| spot.rect), size, screen, u, &others)
        };
        put.push(Other {
            rect: cards[i],
            card: true,
        });
    }
    let mut close = false;
    sheet(ctx, screen, "card", |ui| {
        let hit = ui.interact(screen, Id::new("guide-behind"), Sense::click());
        close = hit.clicked() || hit.secondary_clicked();
        let holes: Vec<_> = spots
            .iter()
            .flatten()
            .map(|spot| (around(*spot, u), spot.form))
            .collect();
        veil(ui.painter(), screen, u, &holes, fade);
        ui.multiply_opacity(fade);
        for (rect, form) in &holes {
            outline(ui.painter(), *rect, *form, u, 0.3 * u, PINK);
        }
        for (step, rect) in open.steps.iter().zip(&cards) {
            face(ui.painter(), *rect, u, 1.);
            let mut pen = Pen {
                ctx,
                p: Some(ui.painter()),
                left: rect.left() + pad,
                right: rect.right() - pad,
                y: rect.top(),
                u,
            };
            small(&mut pen, step);
        }
        let id = Id::new("guide-ok");
        close |= Button::new(ok, Kind::Primary).show(ui, id, end, u).clicked;
    });
    close
}
