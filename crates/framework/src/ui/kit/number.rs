//! Numbers that can be typed: a click on the value, or Enter on its slider.
use super::super::{
    Label, Panel, Region,
    colors::*,
    cue::{self, Cue},
    keyboard,
    press::{escape, hold_keys, press, take_keys},
};
use super::text_cursor;
use egui::{
    Align, Align2, Color32, EventFilter, Id, Key, Modifiers, PointerButton, Pos2, Rect, Sense, Ui,
};
use egui::{pos2, vec2};

/// Longest number that can be typed.
const LENGTH: usize = 9;

/// Limits and format, in the units the player sees.
#[derive(Clone, Copy, Debug)]
pub(super) struct Format<'a> {
    pub min: f64,
    pub max: f64,
    pub decimals: usize,
    pub suffix: &'a str,
    /// Seconds, shown and typed as minutes too: "1:30".
    pub clock: bool,
}

impl Format<'_> {
    pub fn show(&self, value: f64) -> String {
        if self.clock {
            return self.bare(value);
        }
        let text = format!("{:.*}{}", self.decimals, value, self.suffix);
        // "-0.0" reads as a mistake.
        let zero = text.trim_start_matches(['-', '0', '.']).len() == self.suffix.len();
        if zero {
            text.trim_start_matches('-').to_owned()
        } else {
            text.replace('-', "\u{2212}")
        }
    }

    fn bare(&self, value: f64) -> String {
        if self.clock {
            let seconds = value.round().max(0.) as u64;
            return format!("{}:{:02}", seconds / 60, seconds % 60);
        }
        let text = format!("{:.*}", self.decimals, value);
        let text = if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.')
        } else {
            &text
        };
        if text == "-0" {
            "0".into()
        } else {
            text.into()
        }
    }

    pub fn parse(&self, text: &str) -> Option<f64> {
        let text: String = text
            .chars()
            .filter(|c| !c.is_whitespace())
            .map(|c| if c == ',' { '.' } else { c })
            .collect();
        let read = |text: &str| {
            (1..=text.len())
                .rev()
                .find_map(|end| text.get(..end)?.parse::<f64>().ok())
        };
        let value = match text.split_once(':').filter(|_| self.clock) {
            Some((minutes, seconds)) => {
                read(minutes).unwrap_or(0.) * 60. + read(seconds).unwrap_or(0.)
            }
            None => read(&text)?,
        };
        let value = Some(value).filter(|v| v.is_finite())?;
        let unit = 10_f64.powi(self.decimals as i32);
        // 1.005 is stored slightly below 1.005: round what was typed.
        let rounded = (value * unit * (1. + 1e-12)).round() / unit;
        Some(rounded.clamp(self.min, self.max))
    }
}

/// The text being typed, all ASCII, so positions count characters.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Entry {
    pub text: String,
    caret: usize,
    anchor: usize,
}

impl Entry {
    pub fn new(text: String) -> Self {
        Self {
            caret: text.len(),
            anchor: 0,
            text,
        }
    }

    fn selection(&self) -> std::ops::Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    pub fn insert(&mut self, typed: &str) {
        let typed: String = typed
            .chars()
            .map(|c| if c == '\u{2212}' { '-' } else { c })
            .filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+' | ':'))
            .collect();
        let range = self.selection();
        let room = LENGTH - (self.text.len() - range.len()).min(LENGTH);
        if typed.is_empty() {
            return;
        }
        let typed = &typed[..typed.len().min(room)];
        self.text.replace_range(range.clone(), typed);
        self.caret = range.start + typed.len();
        self.anchor = self.caret;
    }

    fn erase(&mut self, forward: bool) {
        if self.selection().is_empty() {
            self.anchor = if forward {
                (self.caret + 1).min(self.text.len())
            } else {
                self.caret.saturating_sub(1)
            };
        }
        let range = self.selection();
        self.text.replace_range(range.clone(), "");
        self.caret = range.start;
        self.anchor = range.start;
    }

    fn move_to(&mut self, caret: usize, select: bool) {
        self.caret = caret.min(self.text.len());
        if !select {
            self.anchor = self.caret;
        }
    }

    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.caret = self.text.len();
    }

    pub fn key(&mut self, key: Key, modifiers: Modifiers) {
        let (start, end) = (self.selection().start, self.selection().end);
        let picked = start != end && !modifiers.shift;
        match key {
            Key::Backspace => self.erase(false),
            Key::Delete => self.erase(true),
            Key::ArrowLeft if picked => self.move_to(start, false),
            Key::ArrowRight if picked => self.move_to(end, false),
            Key::ArrowLeft => self.move_to(self.caret.saturating_sub(1), modifiers.shift),
            Key::ArrowRight => self.move_to(self.caret + 1, modifiers.shift),
            Key::Home => self.move_to(0, modifiers.shift),
            Key::End => self.move_to(self.text.len(), modifiers.shift),
            Key::A if modifiers.command => self.select_all(),
            _ => {}
        }
    }
}

#[derive(Clone)]
struct Typing {
    owner: Id,
    entry: Entry,
    /// Leaving the text untouched keeps decimals that are not shown.
    was: String,
    by_key: bool,
    pass: u64,
}

fn key() -> Id {
    Id::new("ritsu-typed-number")
}

fn typing(ui: &Ui, owner: Id) -> Option<Typing> {
    let pass = ui.ctx().cumulative_pass_nr();
    ui.data(|d| d.get_temp::<Typing>(key()))
        .filter(|t| t.owner == owner && t.pass + 1 >= pass)
}

/// Whether this number is being typed.
pub(super) fn is_typed(ui: &Ui, id: Id) -> bool {
    typing(ui, id).is_some()
}

pub(super) struct Number<'a> {
    pub id: Id,
    /// Receives the focus back after a value typed from the keyboard.
    pub owner: Id,
    pub cell: Rect,
    pub align: Align,
    pub u: f32,
    pub size: f32,
    pub format: Format<'a>,
    pub shown: &'a str,
    pub value: f64,
    /// Free width before the number, for "0 to 100" while typing.
    pub room: f32,
    pub shadow: bool,
}

impl Number<'_> {
    fn align(&self) -> Align2 {
        Align2([self.align, Align::Center])
    }

    fn label(&self) -> Label {
        let label = Label::new(self.size * self.u, TEXT).bold().tabular();
        if self.shadow {
            label.shadow(
                vec2(0., 0.12 * self.u),
                egui::Color32::from_black_alpha(200),
            )
        } else {
            label
        }
    }

    pub fn begin(&self, ui: &Ui, by_key: bool) {
        let was = self.format.bare(self.value);
        let typing = Typing {
            owner: self.id,
            entry: Entry::new(was.clone()),
            was,
            by_key,
            pass: ui.ctx().cumulative_pass_nr(),
        };
        ui.data_mut(|d| d.insert_temp(key(), typing));
        ui.memory_mut(|m| m.request_focus(self.id.with("field")));
    }

    /// The value as text. A click opens the field.
    pub fn show(&self, ui: &Ui) -> egui::Response {
        let hit = ui.interact(self.cell, self.id, Sense::CLICK);
        self.draw(ui, &hit, self.shown);
        hit
    }

    /// For a caller that puts something between the click area and the text.
    pub fn draw(&self, ui: &Ui, hit: &egui::Response, shown: &str) {
        if typing(ui, self.id).is_some() {
            return;
        }
        if hit.hovered() {
            text_cursor(ui);
        }
        self.label()
            .paint(ui.painter(), Region::new(self.cell), self.align(), shown);
        if hit.clicked_by(PointerButton::Primary) {
            self.begin(ui, false);
        }
    }

    /// The open field, drawn over its surroundings. Returns the typed value.
    pub fn field(&self, ui: &Ui) -> Option<f64> {
        let ctx = ui.ctx();
        let mut typing = typing(ui, self.id)?;
        typing.pass = ctx.cumulative_pass_nr();
        let u = self.u;
        let label = Label::new(self.size * u, TEXT).bold().tabular();
        let measure = |text: &str| label.measure(ctx, text).x;
        let suffix = measure(self.format.suffix);
        let width = (self.cell.width() + 1.4 * u)
            .max(measure(&typing.entry.text) + suffix + 1.8 * u)
            .max(6. * u);
        // A big number needs a higher field.
        let most = 3.4_f32.max(1.35 * self.size) * u;
        let size = vec2(width, self.cell.height().clamp(2.6 * u, most));
        let cell = self.cell.expand2(vec2(0.7 * u, 0.));
        let mut rect = self.align().align_size_within_rect(size, cell);
        if self.align == Align::Min {
            rect = Rect::from_min_size(pos2(cell.left(), rect.top()), size);
        } else if self.align == Align::Max {
            rect = Rect::from_min_size(pos2(cell.right() - size.x, rect.top()), size);
        }

        let limits = format!(
            "{} to {}",
            self.format.bare(self.format.min),
            self.format.bare(self.format.max)
        );
        let small = Label::new(1.45 * u, SECONDARY);
        let limits_width = small.measure(ctx, &limits).x;
        let grown = rect.width() - self.cell.width();
        let fits = limits_width + 1.6 * u + grown.max(0.) <= self.room;
        let mut own = rect;
        if fits {
            let right = rect.left() - 0.8 * u;
            let hint = rect
                .with_max_x(right)
                .with_min_x(right - limits_width - 0.2 * u);
            small.paint(
                ui.painter(),
                Region::new(hint),
                Align2::RIGHT_CENTER,
                &limits,
            );
            own = own.union(hint);
        }

        let field = self.id.with("field");
        let hit = ui.interact(own, field, Sense::click_and_drag());
        hold_keys(
            ctx,
            field,
            EventFilter {
                tab: true,
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
            },
        );

        // Shortcuts with Ctrl and function keys apply the value, then go on.
        let editing = |key: Key, m: Modifiers| {
            use Key::*;
            let moves = matches!(key, ArrowLeft | ArrowRight | Backspace | Delete);
            (m.command && !moves && !matches!(key, A | C | V | X | Z | Y))
                || (F1..=F20).contains(&key)
        };
        let mut done = None;
        if escape(ctx, field) {
            done = Some(false);
        }
        let keys = take_keys(ctx, editing);
        if !keys.text.is_empty() {
            cue::play(ctx, Cue::Letter);
        }
        for (key, modifiers) in keys.pressed {
            let sound = match key {
                Key::Backspace | Key::Delete => Some(Cue::Erase),
                Key::Enter => Some(Cue::Submit),
                Key::ArrowLeft | Key::ArrowRight => Some(Cue::Caret),
                _ => None,
            };
            if let Some(sound) = sound {
                cue::play(ctx, sound);
            }
            match key {
                Key::Escape => done = Some(false),
                Key::Enter | Key::Tab | Key::ArrowUp | Key::ArrowDown => {
                    done = done.or(Some(true));
                }
                _ if editing(key, modifiers) => done = done.or(Some(true)),
                _ => typing.entry.key(key, modifiers),
            }
        }
        if keys.copy || keys.cut {
            let range = typing.entry.selection();
            if !range.is_empty() {
                ctx.copy_text(typing.entry.text[range].to_owned());
                if keys.cut {
                    typing.entry.erase(true);
                }
            }
        }
        for text in keys.text {
            typing.entry.insert(&text);
        }

        let right = rect.right() - 0.7 * u - suffix;
        let text_width = measure(&typing.entry.text);
        let start = match self.align {
            Align::Min => rect.left() + 0.7 * u,
            Align::Center => rect.center().x - 0.5 * (text_width + suffix),
            Align::Max => right - text_width,
        };
        let edges: Vec<f32> = (0..=typing.entry.text.len())
            .map(|i| start + measure(&typing.entry.text[..i]))
            .collect();
        if hit.hovered() {
            text_cursor(ui);
        }
        if let Some(at) = hit.interact_pointer_pos() {
            let near = nearest(&edges, at);
            if hit.double_clicked() {
                typing.entry.select_all();
            } else if hit.is_pointer_button_down_on() && !ctx.input(|i| i.pointer.any_pressed()) {
                if hit.dragged() {
                    typing.entry.move_to(near, true);
                }
            } else if hit.is_pointer_button_down_on() {
                typing.entry.move_to(near, false);
            }
        }
        let outside = ctx.input(|i| {
            i.pointer.any_pressed() && i.pointer.interact_pos().is_none_or(|p| !own.contains(p))
                || !i.focused
        });
        if outside {
            done = done.or(Some(true));
        }

        let p = ui.painter();
        Panel::new(FIELD)
            .rounded(0.5 * u)
            .border(0.2 * u, LILAC)
            .paint(p, Region::new(rect));
        let (from, to) = (typing.entry.selection().start, typing.entry.selection().end);
        let middle = rect.center().y;
        let mark = |a: f32, b: f32, color| {
            let h = 0.72 * self.size * u;
            p.rect_filled(
                Rect::from_min_max(pos2(a, middle - h), pos2(b, middle + h)),
                0.,
                color,
            );
        };
        if from == to {
            mark(edges[from] - 0.05 * u, edges[from] + 0.1 * u, TEXT);
        } else {
            mark(edges[from], edges[to], PINK.gamma_multiply(0.45));
        }
        let line = |left: f32, w: f32| {
            Region::new(Rect::from_min_max(
                pos2(left, rect.top()),
                pos2(left + w + 1., rect.bottom()),
            ))
        };
        label.paint(
            p,
            line(start, text_width),
            Align2::LEFT_CENTER,
            &typing.entry.text,
        );
        let end = start + text_width;
        label.paint(
            p,
            line(end, suffix),
            Align2::LEFT_CENTER,
            self.format.suffix,
        );

        let Some(keep) = done else {
            ctx.memory_mut(|m| {
                if !m.has_focus(field) {
                    m.request_focus(field);
                }
            });
            ctx.data_mut(|d| d.insert_temp(key(), typing));
            return None;
        };
        ctx.data_mut(|d| d.remove::<Typing>(key()));
        let give_back = typing.by_key && !outside && keyboard(ctx);
        ctx.memory_mut(|m| {
            m.surrender_focus(field);
            if give_back {
                m.request_focus(self.owner);
            }
        });
        if keep && typing.entry.text != typing.was {
            self.format.parse(&typing.entry.text)
        } else {
            None
        }
    }
}

/// A number that is already painted somewhere, that a click opens to type
/// another one. A right click asks for the usual value.
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct Typed<'a> {
    pub value: f64,
    pub usual: f64,
    pub max: f64,
    pub decimals: usize,
    pub suffix: &'a str,
    /// Of the painted text, in units.
    pub size: f32,
    pub align: Align,
    pub tip: &'a str,
}

impl Typed<'_> {
    /// `text`: where the number is. Returns the new value.
    pub fn show(&self, ui: &Ui, id: Id, text: Rect, u: f32) -> Option<f64> {
        let number = Number {
            id,
            owner: id,
            cell: text,
            align: self.align,
            u,
            size: self.size,
            format: Format {
                min: 0.,
                max: self.max,
                decimals: self.decimals,
                suffix: self.suffix,
                clock: false,
            },
            shown: "",
            value: self.value,
            room: 0.,
            shadow: false,
        };
        if is_typed(ui, id) {
            return number.field(ui).filter(|new| *new != self.value);
        }
        let shape = Panel::new(Color32::TRANSPARENT).rounded(0.5 * u);
        let area = text.expand2(vec2(0.6, 0.1) * u);
        let hit = press(ui, id, &shape, area);
        let p = ui.painter();
        let face = TEXT.gamma_multiply(0.12 * hit.hover);
        p.rect_filled(area, 0.5 * u, face);
        // Says without the pointer that it can be changed.
        let line = Rect::from_min_max(
            pos2(text.left(), text.bottom() - 0.15 * u),
            text.right_bottom(),
        );
        let ink = LILAC.gamma_multiply(0.45 + 0.55 * hit.hover);
        p.rect_filled(line, 0., ink);
        hit.ring(p, shape, area, u);
        if hit.response.hovered() {
            text_cursor(ui);
        }
        super::tip(ui, &hit, u, self.tip);
        if hit.clicked {
            number.begin(ui, hit.focused);
            ui.ctx().request_repaint();
        }
        let back = hit.response.secondary_clicked() && self.usual != self.value;
        back.then_some(self.usual)
    }
}

fn nearest(edges: &[f32], at: Pos2) -> usize {
    (0..edges.len())
        .min_by(|a, b| {
            (edges[*a] - at.x)
                .abs()
                .total_cmp(&(edges[*b] - at.x).abs())
        })
        .unwrap_or(0)
}
