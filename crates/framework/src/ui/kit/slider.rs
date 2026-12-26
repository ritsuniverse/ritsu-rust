use super::super::{
    Gradient, Label, Panel, Region, colors::*, cue, keyboard, motion, press::hold_keys,
};
use super::number::{Format, Number, is_typed};
use super::reset;
use egui::{Align, Align2, Color32, EventFilter, Id, Key, Modifiers, Rect, Response, Sense, Ui};
use egui::{pos2, vec2};

/// Position on the track, 0 to 1, for a value.
#[derive(Clone, Copy, Debug)]
struct Scale {
    min: f64,
    max: f64,
    step: f64,
    log: bool,
}

fn clean(value: f64) -> f64 {
    (value * 1e9).round() / 1e9
}

impl Scale {
    fn position(&self, value: f64) -> f32 {
        let t = if self.max <= self.min {
            0.
        } else if self.log {
            (value / self.min).ln() / (self.max / self.min).ln()
        } else {
            (value - self.min) / (self.max - self.min)
        };
        if t.is_finite() {
            t.clamp(0., 1.) as f32
        } else {
            0.
        }
    }

    fn value(&self, t: f32) -> f64 {
        let t = f64::from(t.clamp(0., 1.));
        let raw = if self.log {
            self.min * (self.max / self.min).powf(t)
        } else {
            self.min + t * (self.max - self.min)
        };
        let snapped = self.min + ((raw - self.min) / self.step).round() * self.step;
        clean(snapped.clamp(self.min, self.max))
    }

    /// A typed value between two steps first joins the next one.
    fn nudge(&self, value: f64, steps: f64) -> f64 {
        let at = (value - self.min) / self.step;
        let near = at.round();
        let from = if (at - near).abs() < 1e-6 {
            near
        } else if steps > 0. {
            at.floor()
        } else {
            at.ceil()
        };
        clean((self.min + (from + steps) * self.step).clamp(self.min, self.max))
    }

    /// The tick of a value that moved. Returns whether it did.
    fn heard(&self, ui: &Ui, before: f64, value: f64) -> bool {
        if value != before {
            cue::tick(ui.ctx(), self.position(value));
        }
        value != before
    }

    /// Arrows, Page and Home/End of a focused handle.
    fn keys(&self, ui: &Ui, value: f64) -> f64 {
        ui.input_mut(|i| {
            let mut value = value;
            let mut key = |key| i.count_and_consume_key(Modifiers::NONE, key) as f64;
            let steps = key(Key::ArrowRight) - key(Key::ArrowLeft)
                + 10. * (key(Key::PageUp) - key(Key::PageDown));
            if steps != 0. {
                value = self.nudge(value, steps);
            }
            if key(Key::Home) > 0. {
                value = self.min;
            }
            if key(Key::End) > 0. {
                value = self.max;
            }
            value
        })
    }
}

#[derive(Clone, Copy, Default)]
struct Grab {
    /// From the handle's centre to the pointer.
    offset: f32,
    start: f32,
    moved: bool,
    /// Whether the last two presses were on the handle.
    on_handle: [bool; 2],
}

/// Drag of one handle. Pressing the handle does not move it, so a double click
/// on it can restore the usual value. Returns the new centre.
fn drag(ui: &Ui, id: Id, hit: &Response, center: f32, reach: f32) -> (Option<f32>, bool) {
    let Some(at) = hit.interact_pointer_pos() else {
        return (None, false);
    };
    let mut grab: Grab = ui.data(|d| d.get_temp(id).unwrap_or_default());
    let mut to = None;
    if hit.is_pointer_button_down_on() {
        if ui.input(|i| i.pointer.primary_pressed()) {
            let on = (at.x - center).abs() <= reach;
            grab = Grab {
                offset: if on { at.x - center } else { 0. },
                start: at.x,
                moved: !on,
                on_handle: [on, grab.on_handle[0]],
            };
        }
        grab.moved |= (at.x - grab.start).abs() > 1.;
        if grab.moved && ui.input(|i| i.pointer.primary_down()) {
            to = Some(at.x - grab.offset);
        }
    }
    ui.data_mut(|d| d.insert_temp(id, grab));
    let twice = hit.double_clicked() && grab.on_handle == [true; 2];
    (to, twice)
}

/// Size of a handle, in units.
const HANDLE: egui::Vec2 = vec2(3.6, 1.6);

/// The line, filled up to its handle.
fn rail(ui: &Ui, id: Id, hit: &Response, track: Rect, x: f32, u: f32) {
    let p = ui.painter();
    let middle = track.center().y;
    let bar = |from: f32, to: f32, color| {
        let r = Rect::from_min_max(pos2(from, middle - 0.25 * u), pos2(to, middle + 0.25 * u));
        Panel::new(color).rounded(0.25 * u).paint(p, Region::new(r));
    };
    bar(track.left(), track.right(), CONTROL);
    bar(track.left(), x, PINK);
    let held = hit.is_pointer_button_down_on();
    if hit.hovered() || held {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let light = motion::toggle(ui.ctx(), id.with("light"), hit.hovered() || held, 0.12);
    let fill = PINK.lerp_to_gamma(Color32::from_rgb(255, 150, 199), light);
    let handle = Rect::from_center_size(pos2(x, middle), HANDLE * u);
    Panel::new(fill)
        .rounded(0.5 * HANDLE.y * u)
        .border(0.3 * u, Color32::from_rgb(255, 209, 230))
        .paint(p, Region::new(handle));
}

/// A value on a line. Its number can be typed, and a double click on the
/// handle or Delete restores the usual value.
#[derive(Clone, Copy)]
#[must_use]
pub struct Slider<'a> {
    name: &'a str,
    scale: Scale,
    decimals: usize,
    factor: f64,
    suffix: &'a str,
    usual: Option<f64>,
    word: Option<(f64, &'a str)>,
    within: Option<f32>,
    clock: bool,
}

impl<'a> Slider<'a> {
    pub const fn new(name: &'a str, min: f64, max: f64, step: f64) -> Self {
        Self {
            name,
            scale: Scale {
                min,
                max,
                step,
                log: false,
            },
            decimals: 0,
            factor: 1.,
            suffix: "",
            usual: None,
            word: None,
            within: None,
            clock: false,
        }
    }

    pub const fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    pub const fn suffix(mut self, suffix: &'a str) -> Self {
        self.suffix = suffix;
        self
    }

    /// Stored from 0 to 1, shown and typed as a percentage.
    pub const fn percent(mut self) -> Self {
        self.factor = 100.;
        self.suffix = "%";
        self
    }

    pub const fn usual(mut self, value: f64) -> Self {
        self.usual = Some(value);
        self
    }

    /// Said instead of the number when it has this value.
    pub const fn word(mut self, value: f64, word: &'a str) -> Self {
        self.word = Some((value, word));
        self
    }

    /// Its row is painted by the caller, with the name, which ends at `right`,
    /// and the reset arrow.
    pub const fn within(mut self, right: f32) -> Self {
        self.within = Some(right);
        self
    }

    /// Seconds, shown and typed as "1:30".
    pub const fn clock(mut self) -> Self {
        self.clock = true;
        self
    }

    fn format(&self) -> Format<'a> {
        Format {
            min: self.scale.min * self.factor,
            max: self.scale.max * self.factor,
            decimals: self.decimals,
            suffix: self.suffix,
            clock: self.clock,
        }
    }

    /// The value as it is shown.
    pub fn text(&self, value: f64) -> String {
        match self.word {
            Some((at, word)) if (at - value).abs() < 1e-9 => word.to_owned(),
            _ => self.format().show(value * self.factor),
        }
    }

    /// Equal distances multiply the value equally. Needs a minimum above zero.
    pub const fn log(mut self) -> Self {
        self.scale.log = true;
        self
    }

    /// The line and its handle alone, for a control that says the rest itself.
    pub fn bare(self, ui: &Ui, id: Id, rect: Rect, u: f32, value: &mut f64) -> bool {
        let before = *value;
        let shape = Panel::new(CONTROL).rounded(0.6 * u);
        let hit = ui.interact(rect, id, Sense::click_and_drag());
        let by_key = keyboard(ui.ctx());
        if hit.has_focus() && !by_key {
            hit.surrender_focus();
        }
        let run = (rect.width() - HANDLE.x * u).max(1.);
        let left = rect.left() + 0.5 * HANDLE.x * u;
        let center = |value: f64| left + run * self.scale.position(value);
        let reach = 0.5 * HANDLE.x * u;
        let (to, twice) = drag(ui, id.with("grab"), &hit, center(*value), reach);
        if let Some(x) = to {
            *value = self.scale.value((x - left) / run);
        }
        if hit.has_focus() && by_key {
            hold_keys(
                ui.ctx(),
                id,
                EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            );
            *value = self.scale.keys(ui, *value);
            let ring = Region::new(rect.expand2(vec2(0.6 * u, 0.)));
            shape.ring(0.25 * u, LILAC).paint(ui.painter(), ring);
        }
        if let Some(usual) = self.usual.filter(|_| twice) {
            *value = usual;
        }
        rail(ui, id, &hit, rect, center(*value), u);
        self.scale.heard(ui, before, *value)
    }

    /// Name and number above the line, or everything on one line when the
    /// rectangle is lower than four units.
    pub fn show(self, ui: &Ui, id: Id, rect: Rect, u: f32, value: &mut f64) -> bool {
        let before = *value;
        let ctx = ui.ctx();
        let p = ui.painter();
        let shape = Panel::new(SURFACE).rounded(0.8 * u);
        let row = ui.interact(rect, id, Sense::focusable_noninteractive());
        let by_key = keyboard(ctx);
        if row.has_focus() && !by_key {
            row.surrender_focus();
        }
        let focused = row.has_focus() && by_key;
        if self.within.is_none() {
            let over = motion::toggle(ctx, id.with("row"), ui.rect_contains_pointer(rect), 0.12);
            Panel::new(SURFACE.lerp_to_gamma(RAISED, over))
                .rounded(0.8 * u)
                .paint(p, Region::new(rect));
        }

        let format = self.format();
        let inner = rect.shrink2(vec2(1.6 * u, 0.));
        let flat = rect.height() < 4. * u;
        let line = if flat {
            inner
        } else {
            inner
                .with_min_y(rect.top() + 0.5 * u)
                .with_max_y(rect.top() + 0.5 * u + 2.8 * u)
        };
        let number = Label::new(1.6 * u, TEXT).bold().tabular();
        let widest = [format.min, format.max]
            .map(|v| number.measure(ctx, &format.show(v)).x)
            .into_iter()
            .fold(number.measure(ctx, &self.text(*value)).x, f32::max);
        let cell = line.with_min_x(line.right() - widest - 0.2 * u);
        let changed = self
            .usual
            .is_some_and(|usual| (usual - *value).abs() > 1e-9);
        let own_arrow = self.usual.is_some() && self.within.is_none();
        let arrow = if own_arrow { 2.8 * u } else { 0. };
        let text = Region::new(line.with_max_x(cell.left() - arrow - 0.6 * u));
        let label = Label::new(1.6 * u, TEXT);
        let named = if let Some(right) = self.within {
            line.with_max_x(right)
        } else if flat {
            let width = label.measure(ctx, self.name).x.min(text.rect.width() * 0.5);
            let part = Region::new(text.rect.with_max_x(text.rect.left() + width + 1.));
            label.paint(p, part, Align2::LEFT_CENTER, self.name)
        } else {
            label.paint(p, text, Align2::LEFT_CENTER, self.name)
        };

        let track = if flat {
            text.rect
                .with_min_x((named.right() + 1.2 * u).min(text.rect.right()))
        } else {
            inner
                .with_min_y(rect.bottom() - 0.5 * u - 2. * u)
                .with_max_y(rect.bottom() - 0.5 * u)
        };
        let handle = HANDLE * u;
        let run = (track.width() - handle.x).max(1.);
        let left = track.left() + handle.x * 0.5;
        let center = |value: f64| left + run * self.scale.position(value);
        let hit = ui.interact(track, id.with("track"), Sense::CLICK | Sense::DRAG);
        let grab = id.with("grab");
        let (to, twice) = drag(ui, grab, &hit, center(*value), handle.x * 0.5);
        if let Some(x) = to {
            *value = self.scale.value((x - left) / run);
        }
        if focused {
            hold_keys(
                ctx,
                id,
                EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            );
            *value = self.scale.keys(ui, *value);
        }
        let mut restore = twice;
        // The limits take the place of the arrow while typing.
        let arrow_shown = changed && !is_typed(ui, id.with("number"));
        if arrow_shown {
            restore |= own_arrow && reset(ui, id, cell.left_center() - vec2(0.4 * u, 0.), u);
            restore |= focused && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete));
        }
        if let Some(usual) = self.usual.filter(|_| restore) {
            *value = usual;
        }

        let shown = self.text(*value);
        let mut number = Number {
            id: id.with("number"),
            owner: id,
            cell,
            align: Align::Max,
            u,
            size: 1.6,
            format,
            shown: &shown,
            value: *value * self.factor,
            room: if flat {
                0.
            } else {
                cell.left() - named.right()
            },
            shadow: false,
        };
        if arrow_shown {
            number.room -= arrow;
        }
        let named_number = number.show(ui);
        if focused && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
            number.begin(ui, true);
        }
        if let Some(typed) = number.field(ui) {
            *value = clean(typed / self.factor).clamp(self.scale.min, self.scale.max);
        }
        super::tip::hint(ui, &named_number, u, "Click to type a value");

        rail(ui, id, &hit, track, center(*value), u);
        if focused {
            shape.ring(0.25 * u, LILAC).paint(p, Region::new(rect));
        }
        self.scale.heard(ui, before, *value)
    }
}

/// Lowest and highest value on one bar, with both numbers inside it.
#[must_use]
pub struct Range<'a> {
    scale: Scale,
    decimals: usize,
    fill: &'a [(f32, Color32)],
    endless: bool,
}

impl<'a> Range<'a> {
    pub const fn new(min: f64, max: f64, step: f64, fill: &'a [(f32, Color32)]) -> Self {
        Self {
            scale: Scale {
                min,
                max,
                step,
                log: false,
            },
            decimals: 0,
            fill,
            endless: false,
        }
    }

    pub const fn decimals(mut self, decimals: usize) -> Self {
        self.decimals = decimals;
        self
    }

    /// The highest position means no limit, shown as an infinity sign.
    pub const fn endless(mut self) -> Self {
        self.endless = true;
        self
    }

    pub fn show(self, ui: &Ui, id: Id, rect: Rect, u: f32, value: &mut [f64; 2]) -> bool {
        let before = *value;
        let ctx = ui.ctx();
        let p = ui.painter();
        let shape = Panel::new(RAISED).rounded(0.7 * u);
        shape.paint(p, Region::new(rect));
        let handle = 0.9 * u;
        let run = (rect.width() - handle).max(1.);
        let left = rect.left() + handle * 0.5;
        let center = |value: f64| left + run * self.scale.position(value);
        let colours = Panel::new(PINK)
            .gradient(Gradient::horizontal(PINK, PINK).stops(self.fill))
            .rounded(0.7 * u);
        let format = Format {
            min: self.scale.min,
            max: self.scale.max,
            decimals: self.decimals,
            suffix: "",
            clock: false,
        };
        let text = |i: usize, value: f64| {
            if i == 1 && self.endless && value >= self.scale.max {
                "∞".to_owned()
            } else {
                format.show(value)
            }
        };
        let label = Label::new(1.5 * u, TEXT).bold().tabular();
        let width = label.measure(ctx, &format.show(self.scale.max)).x + 0.4 * u;
        let cells = [
            Rect::from_min_size(rect.min + vec2(1.6 * u, 0.), vec2(width, rect.height())),
            Rect::from_min_size(
                pos2(rect.right() - 1.6 * u - width, rect.top()),
                vec2(width, rect.height()),
            ),
        ];
        let shown = [text(0, value[0]), text(1, value[1])];
        let numbers = [0, 1].map(|i| Number {
            id: id.with(("number", i)),
            owner: id.with(i),
            cell: cells[i],
            align: [Align::Min, Align::Max][i],
            u,
            size: 1.5,
            format,
            shown: &shown[i],
            value: value[i],
            room: 0.,
            shadow: true,
        });
        let hits = [0, 1].map(|i| ui.interact(cells[i], numbers[i].id, Sense::CLICK));

        // When both handles meet, the one that can still move comes last, on top.
        let order = if self.scale.position(value[0]) > 0.5 {
            [1, 0]
        } else {
            [0, 1]
        };
        let mut focused = None;
        for i in order {
            let x = center(value[i]);
            let grip =
                Rect::from_center_size(pos2(x, rect.center().y), vec2(handle, rect.height()));
            let hit = ui.interact(grip, id.with(i), Sense::click_and_drag());
            if hit.has_focus() && !keyboard(ctx) {
                hit.surrender_focus();
            }
            if hit.hovered() || hit.dragged() {
                ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            let end = [self.scale.min, self.scale.max][i];
            let (to, twice) = drag(ui, id.with(("grab", i)), &hit, x, handle);
            let mut next = to.map_or(value[i], |x| self.scale.value((x - left) / run));
            if twice {
                next = end;
            }
            if hit.has_focus() && keyboard(ctx) {
                focused = Some(i);
                hold_keys(
                    ctx,
                    id.with(i),
                    EventFilter {
                        horizontal_arrows: true,
                        ..Default::default()
                    },
                );
                next = self.scale.keys(ui, next);
                ui.input_mut(|k| {
                    if k.consume_key(Modifiers::NONE, Key::Delete) {
                        next = end;
                    }
                    k.consume_key(Modifiers::NONE, Key::Space);
                });
                if ui.input_mut(|k| k.consume_key(Modifiers::NONE, Key::Enter)) {
                    numbers[i].begin(ui, true);
                }
            }
            value[i] = if i == 0 {
                next.min(value[1])
            } else {
                next.max(value[0])
            };
        }

        let (from, to) = (center(value[0]), center(value[1]));
        let clip = Rect::from_x_y_ranges(from..=to, rect.y_range());
        let inside = p.with_clip_rect(clip.intersect(p.clip_rect()));
        colours.paint(&inside, Region::new(rect));
        for i in [0, 1] {
            let grip = Rect::from_center_size(
                pos2([from, to][i], rect.center().y),
                vec2(handle, rect.height()),
            );
            let grip_shape = Panel::new(Color32::WHITE).rounded(0.4 * u);
            grip_shape.paint(p, Region::new(grip));
            if focused == Some(i) {
                grip_shape.ring(0.3 * u, LILAC).paint(p, Region::new(grip));
            }
        }
        for i in [0, 1] {
            numbers[i].draw(ui, &hits[i], &text(i, value[i]));
            if let Some(typed) = numbers[i].field(ui) {
                value[i] = if i == 0 {
                    typed.min(value[1])
                } else {
                    typed.max(value[0])
                };
            }
            super::tip::hint(ui, &hits[i], u, "Click to type a value");
        }
        let moved = usize::from(before[0] == value[0]);
        self.scale.heard(ui, before[moved], value[moved])
    }
}
