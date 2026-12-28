//! One setting: its place, its name with what it says, and its control.
use super::{
    Host,
    tree::{Item, Kind, Press},
};
use crate::{finder::marked, theme::*};
use egui::{Align2, Color32, Context, Id, Key, Pos2, Rect, Ui, UiBuilder, pos2, vec2};
use ritsu_framework::ui::{
    Gradient, Label, Panel, Region,
    kit::{self, Button, Choice, Field, Kind as Tone, Select, Slider, Switch},
    motion,
};
use ritsu_lang::{fill, tr};
use std::sync::Arc;

/// In units, like every measure here.
const PAD: f32 = 1.6;
pub(super) const NAME: f32 = 1.6;
pub(super) const NOTE: f32 = 1.4;
const LEAST: f32 = 5.;
const CONTROL_HEIGHT: f32 = 3.6;
/// The widest control beside a name.
const WIDE: f32 = 25.;
/// The least left to the name.
const ROOM: f32 = 13.;
pub(super) const FIELD: Color32 = Color32::from_rgb(15, 14, 22);
pub(super) const ALERT: Color32 = Color32::from_rgb(74, 31, 44);
/// Of the row the search opened.
const LIT: Color32 = Color32::from_rgb(75, 68, 112);
/// Longer than this, a text has the whole row.
const SHORT: usize = 300;

type Lines = Arc<[String]>;

/// A text of the language file cut to this width, kept from frame to frame.
fn wrap(ctx: &Context, text: &'static str, label: Label, width: f32) -> Lines {
    let id = Id::new((
        "set-lines",
        text.as_ptr() as usize,
        text.len(),
        label.line_height().to_bits(),
        width.to_bits(),
    ));
    if let Some(lines) = ctx.data(|d| d.get_temp::<Lines>(id)) {
        return lines;
    }
    let lines: Lines = label.lines(ctx, text, width).into();
    ctx.data_mut(|d| d.insert_temp(id, lines.clone()));
    lines
}

/// Where its control is.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    /// On the right of the name, this wide.
    Side(f32),
    /// Under it, this high.
    Under(f32),
    /// No row at all: buttons, a text or a drawing.
    Bare(f32),
}

pub(super) struct Shape {
    pub height: f32,
    name: Lines,
    note: Lines,
    need: Lines,
    place: Place,
}

/// How it is shown for now.
pub(super) struct Look<'a> {
    pub u: f32,
    /// Of the search, underlined in the names.
    pub words: &'a [String],
    /// From 1 to 0 after the search opened it.
    pub lit: f32,
}

pub(super) fn id(item: &Item) -> Id {
    Id::new(("set", item.key))
}

fn names(pick: &'static [&'static str]) -> Vec<&'static str> {
    pick.iter().map(|key| tr(key)).collect()
}
fn button_width(ctx: &Context, text: &str, u: f32) -> f32 {
    Label::new(1.7 * u, TEXT).bold().measure(ctx, text).x / u + 3.4
}

/// `alone` says why it is here although it does not apply: a search found it.
pub(super) fn shape(
    host: &Host,
    ctx: &Context,
    item: &'static Item,
    width: f32,
    alone: bool,
) -> Shape {
    // Letters round differently at each size: the lines are cut at this one, so
    // that another window size never moves the page.
    let u = 10.;
    let inner = width - 2. * PAD;
    let asking = host.asking == Some(item.key);
    let place = match &item.kind {
        Kind::Switch(..) | Kind::Flag(_) => Place::Side(4.8),
        Kind::Number(_) => Place::Under(2.),
        Kind::Pick(pick) => {
            let names = names(pick.options);
            let label = Label::new(1.6 * u, TEXT).bold();
            let widest = names
                .iter()
                .map(|name| label.measure(ctx, name).x / u)
                .fold(0., f32::max);
            let whole = (widest + 2.4) * names.len() as f32;
            if whole <= WIDE && whole + ROOM <= inner {
                Place::Side(whole)
            } else {
                Place::Under(CONTROL_HEIGHT)
            }
        }
        Kind::List(_) => Place::Side((inner - ROOM - 1.).min(22.)),
        Kind::Text(_, _, most) if *most < SHORT => Place::Side((inner - ROOM - 1.).min(24.)),
        Kind::Text(..) | Kind::Draft(..) => Place::Under(CONTROL_HEIGHT),
        Kind::Ask { .. } if asking => Place::Under(4.),
        Kind::Ask { button, .. } => Place::Side(button_width(ctx, tr(button), u)),
        Kind::Buttons(all) if item.name().is_some() => {
            let widths = all.iter().map(|(key, _)| button_width(ctx, tr(key), u));
            let whole = widths.sum::<f32>() + 0.8 * (all.len() - 1) as f32;
            if whole + ROOM <= inner {
                Place::Side(whole)
            } else {
                Place::Under(4.)
            }
        }
        Kind::Buttons(_) => Place::Bare(4.4),
        Kind::Say(text) => {
            let label = Label::new(NOTE * u, SECONDARY);
            let lines: Lines = label.lines(ctx, &text(host), inner * u).into();
            let height = lines.len() as f32 * 1.9;
            return Shape {
                height: if lines.is_empty() { 0. } else { height + 0.4 },
                name: Arc::new([]),
                note: lines,
                need: Arc::new([]),
                place: Place::Bare(0.),
            };
        }
        Kind::Drawn(drawn) => Place::Bare((drawn.height)(host, width)),
    };
    let room = match (&item.kind, place) {
        (Kind::Number(_), _) => inner - 10.,
        (_, Place::Side(side)) => inner - side - 1.6,
        _ => inner,
    };
    let text = |text: Option<&'static str>, size: f32| -> Lines {
        let label = Label::new(size * u, TEXT);
        text.map_or_else(
            || Arc::new([]) as Lines,
            |text| wrap(ctx, text, label, room * u),
        )
    };
    let name = match place {
        Place::Bare(_) => Arc::new([]),
        _ => text(item.name(), NAME),
    };
    let note = if asking && let Kind::Ask { question, .. } = &item.kind {
        Label::new(NOTE * u, TEXT)
            .lines(ctx, &question(host), room * u)
            .into()
    } else {
        text(item.note(), NOTE)
    };
    let need: Lines = if alone {
        let need = fill("set.only_with", &[("name", &item.need())]);
        Label::new(NOTE * u, GOLD)
            .lines(ctx, &need, room * u)
            .into()
    } else {
        Arc::new([])
    };
    let mut shape = Shape {
        height: 0.,
        name,
        note,
        need,
        place,
    };
    let said = shape.said();
    shape.height = match place {
        Place::Side(_) => (said + 1.2).max(LEAST),
        Place::Under(_) if matches!(item.kind, Kind::Number(_)) => said.max(2.6) + 3.4,
        Place::Under(control) => said + control + if said > 0. { 1.9 } else { 1.4 },
        Place::Bare(control) if said > 0. => control + 0.4 + said,
        Place::Bare(control) => control,
    };
    shape
}

impl Shape {
    /// Height of its texts.
    fn said(&self) -> f32 {
        let small = self.note.len() + self.need.len();
        self.name.len() as f32 * 2.2 + small as f32 * 1.9
    }

    fn texts(&self, ui: &Ui, rect: Rect, u: f32, words: &[String]) {
        let p = ui.painter();
        let mut y = rect.top();
        let mut say = |lines: &Lines, label: Label, height: f32| {
            for line in lines.iter() {
                let at = Rect::from_min_max(
                    pos2(rect.left(), y),
                    pos2(rect.right() + u, y + height * u),
                );
                marked(p, label, Region::new(at), line, words);
                y += height * u;
            }
        };
        say(&self.name, Label::new(NAME * u, TEXT), 2.2);
        say(&self.note, Label::new(NOTE * u, SECONDARY), 1.9);
        say(&self.need, Label::new(NOTE * u, GOLD), 1.9);
    }
}

/// `rect` is as wide as the page. The reset arrow is outside, on its right.
pub(super) fn draw(
    host: &mut Host,
    ui: &mut Ui,
    item: &'static Item,
    rect: Rect,
    shape: &Shape,
    look: &Look<'_>,
) {
    let u = look.u;
    let id = id(item);
    if let Kind::Say(_) = item.kind {
        shape.texts(ui, rect.shrink2(vec2(PAD * u, 0.)), u, look.words);
        return;
    }
    // What can be typed stays open, only its buttons wait.
    let ready = (item.ready)(host);
    if !ready && !matches!(item.kind, Kind::Draft(..)) {
        let mut off = ui.new_child(UiBuilder::new().max_rect(rect).disabled());
        off.set_clip_rect(ui.clip_rect());
        control(host, &mut off, item, rect, shape, look, id, false);
        return;
    }
    control(host, ui, item, rect, shape, look, id, ready);
    if item.changed(host) && kit::reset(ui, id, rect.right_center() + vec2(2.9 * u, 0.), u) {
        item.restore(host);
    }
}

/// The surface under a row, gold at its start when it was changed.
pub(super) fn surface(ui: &Ui, id: Id, rect: Rect, u: f32, fill: Color32, edge: Option<Color32>) {
    let over = motion::toggle(
        ui.ctx(),
        id.with("row"),
        ui.is_enabled() && ui.rect_contains_pointer(rect),
        0.12,
    );
    let fill = fill.lerp_to_gamma(RAISED, over);
    let panel = Panel::new(fill).rounded(0.8 * u);
    let panel = match edge {
        Some(edge) => {
            let share = 0.3 * u / rect.width().max(1.);
            let stops = [(0., edge), (share, edge), (share, fill), (1., fill)];
            panel.gradient(Gradient::horizontal(edge, fill).stops(&stops))
        }
        None => panel,
    };
    panel.paint(ui.painter(), Region::new(rect));
}

#[allow(clippy::too_many_arguments)]
fn control(
    host: &mut Host,
    ui: &mut Ui,
    item: &'static Item,
    rect: Rect,
    shape: &Shape,
    look: &Look<'_>,
    id: Id,
    ready: bool,
) {
    let u = look.u;
    let changed = item.changed(host);
    let inner = rect.shrink2(vec2(PAD * u, 0.));
    let said = shape.said() * u;
    // The part its control has, and the top of its texts.
    let (free, top) = match shape.place {
        Place::Side(side) => {
            let height = match item.kind {
                Kind::Switch(..) | Kind::Flag(_) => 2.2,
                _ => CONTROL_HEIGHT,
            };
            let size = vec2(side, height) * u;
            let free = Align2::RIGHT_CENTER.align_size_within_rect(size, inner);
            (free, rect.center().y - said * 0.5)
        }
        Place::Under(height) => {
            let bottom = rect.bottom() - 0.7 * u;
            let free = Rect::from_min_max(
                pos2(inner.left(), bottom - height * u),
                pos2(inner.right(), bottom),
            );
            let top = if matches!(item.kind, Kind::Number(_)) {
                let line = 2.6_f32.max(shape.said()) * u;
                rect.top() + 0.5 * u + (line - said) * 0.5
            } else {
                rect.top() + 0.6 * u
            };
            (free, top)
        }
        Place::Bare(height) => {
            let free = rect.with_max_y(rect.top() + height * u);
            (free, free.bottom() + 0.4 * u)
        }
    };
    if !matches!(shape.place, Place::Bare(_)) {
        let fill = match &item.kind {
            Kind::Ask { .. } => ALERT,
            _ => SURFACE.lerp_to_gamma(LIT, look.lit),
        };
        surface(ui, id, rect, u, fill, changed.then_some(GOLD));
    }
    let texts = inner.with_min_y(top).with_max_x(match shape.place {
        Place::Side(_) => free.left() - u,
        _ => inner.right(),
    });
    shape.texts(ui, texts, u, look.words);
    match &item.kind {
        Kind::Switch(get, field) => {
            let mut on = *get(&host.now);
            let usual = *get(&host.usual);
            if Switch::within().usual(usual).show(ui, id, rect, u, &mut on) {
                *field(&mut host.now) = on;
            }
        }
        Kind::Flag((get, set)) => {
            let mut on = get(host);
            if Switch::within().show(ui, id, rect, u, &mut on) {
                set(host, on);
            }
        }
        Kind::Number(number) => {
            let mut value = (number.at)(&host.now);
            let slider = number.slider().usual((number.at)(&host.usual));
            if within(slider, inner.left() + 1.2 * u, ui, id, rect, u, &mut value) {
                (number.to)(&mut host.now, value);
            }
        }
        Kind::Pick(pick) => {
            let names = names(pick.options);
            let mut row = (pick.at)(&host.now);
            if Choice::new(&names).show(ui, id, free, u, &mut row) {
                (pick.to)(&mut host.now, row);
            }
        }
        Kind::List(list) => {
            let options = (list.options)(host);
            let names: Vec<_> = options.iter().map(String::as_str).collect();
            let mut row = (list.at)(host);
            let select = match list.search {
                Some((hint, none)) => Select::new(&names).search(tr(hint), tr(none)),
                None => Select::new(&names),
            };
            let custom = (row >= names.len()).then(|| item.value(host));
            if select
                .fallback(custom.as_deref().unwrap_or_default())
                .show(ui, id, free, u, &mut row)
            {
                (list.to)(host, row);
            }
        }
        Kind::Text(_, field, most) => {
            let hint = tr(item.hint());
            let field = Field::new(hint).fill(FIELD).most(*most).show(
                ui,
                id,
                free,
                u,
                field(&mut host.now),
            );
            host.typing |= field.has_focus();
        }
        Kind::Draft(field, most, all) => {
            let widths: Vec<_> = all
                .iter()
                .map(|(key, _)| button_width(ui.ctx(), tr(key), u) * u)
                .collect();
            let taken = widths.iter().map(|w| w + 0.8 * u).sum::<f32>();
            let cell = free.with_max_x(free.right() - taken);
            let typed = Field::new(tr(item.hint())).fill(FIELD).most(*most).show(
                ui,
                id,
                cell,
                u,
                field(host),
            );
            let enter = typed.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let mut left = cell.right() + 0.8 * u;
            for (n, ((key, go), width)) in all.iter().zip(widths).enumerate() {
                let at = Rect::from_min_size(pos2(left, free.top()), vec2(width, free.height()));
                left += width + 0.8 * u;
                let hit =
                    Button::new(tr(key), Tone::Normal)
                        .enabled(ready)
                        .show(ui, id.with(n), at, u);
                if ready && (hit.clicked || n == 0 && enter) {
                    go(host);
                }
            }
        }
        Kind::Buttons(all) => buttons(host, ui, id, all, free, u),
        Kind::Ask {
            button, yes, go, ..
        } => {
            if host.asking != Some(item.key) {
                let hit = Button::new(tr(button), Tone::Danger).show(ui, id, free, u);
                if hit.clicked {
                    host.asking = Some(item.key);
                }
                return;
            }
            let half = (free.width() - 0.8 * u) * 0.5;
            let no = free.with_max_x(free.left() + half);
            if Button::new(tr("set.cancel"), Tone::Normal)
                .show(ui, id.with("no"), no, u)
                .clicked
            {
                host.asking = None;
            }
            let sure = free.with_min_x(free.right() - half);
            if Button::new(tr(yes), Tone::Danger)
                .show(ui, id.with("yes"), sure, u)
                .clicked
            {
                host.asking = None;
                go(host);
            }
        }
        Kind::Drawn(drawn) => (drawn.draw)(host, ui, free, u),
        Kind::Say(_) => {}
    }
}

fn within(
    slider: Slider<'_>,
    right: f32,
    ui: &Ui,
    id: Id,
    rect: Rect,
    u: f32,
    value: &mut f64,
) -> bool {
    slider.within(right).show(ui, id, rect, u, value)
}

/// As wide as their place, with the same width each.
pub(super) fn buttons(host: &mut Host, ui: &Ui, id: Id, all: &'static [Press], free: Rect, u: f32) {
    let gap = 0.8 * u;
    let width = (free.width() - gap * (all.len() - 1) as f32) / all.len() as f32;
    for (n, (key, go)) in all.iter().enumerate() {
        let left: Pos2 = free.min + vec2(n as f32 * (width + gap), 0.);
        let at = Rect::from_min_size(left, vec2(width, free.height()));
        let hit = Button::new(tr(key), Tone::Normal).show(ui, id.with(n), at, u);
        if hit.clicked {
            go(host);
        }
    }
}
