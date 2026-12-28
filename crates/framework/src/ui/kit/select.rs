use super::super::{
    Label, Panel, Region,
    colors::*,
    cue::{self, Cue, Voice},
    drawing, keyboard, motion, press,
    press::{escape, hold_keys, take_keys},
};
use super::{Field, chevron, scroll::Scroll};
use egui::{
    Align2, Area, Color32, EventFilter, Id, Key, Modifiers, Order, Rect, Sense, Ui, pos2, vec2,
};

/// A drop-down list. Shows the current value, opens under the control or above
/// it, and jumps to an entry when its first letters are typed.
#[must_use]
pub struct Select<'a> {
    options: &'a [&'a str],
    fallback: &'a str,
    disabled: &'a [usize],
    fill: Color32,
    /// The hint of the search, and what is said when nothing matches.
    search: Option<(&'a str, &'a str)>,
}

#[derive(Clone)]
struct Open {
    owner: Id,
    /// Highlighted, not chosen yet.
    row: usize,
    typed: String,
    typed_at: f64,
    /// Gives the focus back to the control when it closes.
    by_key: bool,
    since: f64,
    pass: u64,
}

fn key() -> Id {
    Id::new("ritsu-open-list")
}

fn current(ctx: &egui::Context) -> Option<Open> {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<Open>(key()))
        .filter(|open| open.pass + 1 >= pass)
}

impl<'a> Select<'a> {
    pub const fn new(options: &'a [&'a str]) -> Self {
        Self {
            options,
            fallback: "",
            disabled: &[],
            fill: CONTROL,
            search: None,
        }
    }

    /// Display a custom value without making it a menu option.
    pub const fn fallback(mut self, text: &'a str) -> Self {
        self.fallback = text;
        self
    }

    /// A search at the top of the list, for one that can be long. Every word
    /// has to be in the name.
    pub const fn search(mut self, hint: &'a str, none: &'a str) -> Self {
        self.search = Some((hint, none));
        self
    }

    /// Of the closed control, for one that sits on a panel.
    pub const fn fill(mut self, fill: Color32) -> Self {
        self.fill = fill;
        self
    }

    /// Whether any of them shows its list, over everything else.
    pub fn is_open(ctx: &egui::Context) -> bool {
        current(ctx).is_some()
    }

    /// Shown but not selectable.
    pub const fn disabled(mut self, rows: &'a [usize]) -> Self {
        self.disabled = rows;
        self
    }

    fn step(&self, shown: &[usize], from: usize, down: bool) -> usize {
        let free = |row: &&usize| !self.disabled.contains(row);
        let next = if down {
            shown.iter().filter(free).find(|row| **row > from)
        } else {
            shown.iter().rev().filter(free).find(|row| **row < from)
        };
        next.copied().unwrap_or(from)
    }

    /// The rows that have what is searched for.
    fn shown(&self, typed: &str) -> Vec<usize> {
        let all = 0..self.options.len();
        if self.search.is_none() || typed.trim().is_empty() {
            return all.collect();
        }
        let typed = typed.to_lowercase();
        let has = |row: &usize| {
            let name = self.options[*row].to_lowercase();
            typed.split_whitespace().all(|word| name.contains(word))
        };
        all.filter(has).collect()
    }

    /// Repeating one letter walks through the entries that start with it.
    fn find(&self, typed: &str, from: usize) -> Option<usize> {
        let first = typed.chars().next()?;
        let single = typed.chars().all(|c| c == first);
        let wanted = if single {
            first.to_string()
        } else {
            typed.to_owned()
        };
        let count = self.options.len();
        (0..count)
            .map(|i| (from + i + usize::from(single)) % count)
            .find(|row| {
                !self.disabled.contains(row)
                    && self.options[*row].to_lowercase().starts_with(&wanted)
            })
    }

    pub fn show(self, ui: &Ui, id: Id, rect: Rect, u: f32, selected: &mut usize) -> bool {
        let ctx = ui.ctx();
        let before = *selected;
        let shape = |fill| Panel::new(fill).rounded(0.7 * u);
        let hit = press(ui, id, &shape(CONTROL), rect);
        let mut open = current(ctx).filter(|open| open.owner == id);
        let was = open.is_some();
        cue::voice(ctx, id, Voice(Some(Cue::HoverButton), None));
        let now = ctx.input(|i| i.time);
        if hit.focused {
            let down = ui.input_mut(|i| {
                i.consume_key(Modifiers::ALT, Key::ArrowDown)
                    || i.consume_key(Modifiers::NONE, Key::F4)
            });
            if down && open.is_none() {
                open = Some(self.open(id, *selected, now, true));
            }
        }
        if hit.clicked && !self.options.is_empty() {
            open = match open {
                Some(_) => None,
                None => Some(self.open(id, *selected, now, keyboard(ctx))),
            };
            if open.is_none() {
                ui.data_mut(|d| d.remove::<Open>(key()));
            }
        }
        if was != open.is_some() {
            cue::play(ctx, if was { Cue::Close } else { Cue::Open });
        }
        let p = ui.painter();
        let fill = self.fill.lerp_to_gamma(HOVER, hit.hover);
        shape(fill).paint(p, Region::new(rect));
        if open.is_some() {
            shape(fill).ring(0.2 * u, PINK).paint(p, Region::new(rect));
        } else {
            hit.ring(p, shape(fill), rect, u);
        }
        let cell = rect
            .with_min_x(rect.left() + 1.1 * u)
            .with_max_x(rect.right() - 3. * u);
        let name = self
            .options
            .get(*selected)
            .copied()
            .unwrap_or(self.fallback);
        let label = Label::new(1.6 * u, TEXT);
        label.paint(p, Region::new(cell), Align2::LEFT_CENTER, name);
        chevron(ui, rect.right_center(), u, TEXT);
        if let Some(open) = open {
            self.popup(ui, id, rect, u, selected, open);
        }
        *selected != before
    }

    fn open(&self, owner: Id, selected: usize, now: f64, by_key: bool) -> Open {
        Open {
            owner,
            row: selected.min(self.options.len().saturating_sub(1)),
            typed: String::new(),
            typed_at: 0.,
            by_key,
            since: now,
            pass: 0,
        }
    }

    fn popup(&self, ui: &Ui, id: Id, rect: Rect, u: f32, selected: &mut usize, mut open: Open) {
        let ctx = ui.ctx();
        let pass = ctx.cumulative_pass_nr();
        let fresh = open.pass == 0;
        open.pass = pass;
        let list = id.with("list");
        let (mut close, mut pick) = (escape(ctx, list), None);
        let searching = self.search.is_some();
        if close && searching && !open.typed.is_empty() {
            open.typed.clear();
            close = false;
        }
        let before = open.row;
        let mut shown = self.shown(&open.typed);

        // The list has the keyboard to itself, the screen behind sees nothing.
        let now = ctx.input(|i| i.time);
        if !searching && now - open.typed_at > 0.7 {
            open.typed.clear();
        }
        if !fresh {
            // A search reads the others itself.
            let keys = if searching {
                moves(ctx)
            } else {
                take_keys(ctx, |_, _| false)
            };
            let end = |last: bool| {
                let mut free = shown.iter().filter(|row| !self.disabled.contains(row));
                let row = if last { free.next_back() } else { free.next() };
                row.copied()
            };
            for (key, _) in keys.pressed {
                match key {
                    Key::ArrowDown => open.row = self.step(&shown, open.row, true),
                    Key::ArrowUp => open.row = self.step(&shown, open.row, false),
                    Key::Home | Key::PageUp => open.row = end(false).unwrap_or(open.row),
                    Key::End | Key::PageDown => open.row = end(true).unwrap_or(open.row),
                    Key::Enter | Key::Tab => pick = Some(open.row),
                    Key::Space if open.typed.is_empty() => pick = Some(open.row),
                    Key::F4 | Key::Escape => close = true,
                    _ => {}
                }
            }
            for text in keys.text {
                if open.typed.is_empty() && text.trim().is_empty() {
                    continue;
                }
                open.typed += &text.to_lowercase();
                open.typed_at = now;
                if let Some(row) = self.find(&open.typed, open.row) {
                    open.row = row;
                }
            }
        }

        let row = 3.4 * u;
        let pad = 0.5 * u;
        let label = Label::new(1.6 * u, TEXT);
        let widest = self
            .options
            .iter()
            .map(|name| label.bold().measure(ctx, name).x)
            .fold(0., f32::max);
        let screen = ctx.screen_rect();
        // The list keeps its size while it is searched.
        let whole = self.options.len() as f32 * row;
        let head = if searching { 4.4 * u } else { 0. };
        let area = place(
            screen,
            rect,
            vec2(
                (widest + 6.2 * u).max(rect.width()),
                whole + 2. * pad + head,
            ),
            u,
        );
        let fade = if motion::reduced(ctx) {
            1.
        } else {
            let t = ((now - open.since) / 0.14).clamp(0., 1.) as f32;
            if t < 1. {
                ctx.request_repaint();
            }
            motion::out_quint(t)
        };
        let mut moved = false;
        Area::new(list)
            .order(Order::Foreground)
            .fixed_pos(area.min)
            .constrain(false)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.set_clip_rect(screen);
                ui.set_opacity(fade);
                ui.allocate_rect(area, Sense::hover());
                // Holding the focus keeps arrows and Tab from leaving the list.
                let keys = list.with("keys");
                let hit = ui.interact(area, keys, Sense::click());
                cue::voice(ctx, keys, Voice::SILENT);
                let writes = if searching { list.with("search") } else { keys };
                ctx.memory_mut(|m| {
                    if !m.has_focus(writes) {
                        m.request_focus(writes);
                    }
                });
                hold_keys(
                    ctx,
                    writes,
                    EventFilter {
                        tab: true,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: true,
                    },
                );
                let panel = Panel::new(RAISED)
                    .rounded(u)
                    .border(0.1 * u, Color32::from_rgba_premultiplied(31, 31, 31, 31))
                    .shadow(vec2(0., u), 3. * u, Color32::from_black_alpha(187));
                panel.paint(ui.painter(), Region::new(area));
                let mut inner = area.shrink(pad);
                if let Some((hint, _)) = self.search {
                    let line = inner.with_max_y(inner.top() + 3.8 * u);
                    inner.min.y += head;
                    let field = Panel::new(FIELD).rounded(0.65 * u);
                    field.paint(ui.painter(), Region::new(line));
                    let at = pos2(line.left() + 1.7 * u, line.center().y);
                    drawing::SEARCH.paint(ui.painter(), at, 1.6 * u, SECONDARY, 0.);
                    let text = line
                        .with_min_x(line.left() + 3.2 * u)
                        .with_max_x(line.right() - u);
                    let was = open.typed.clone();
                    let field = Field::new(hint).bare().most(60);
                    field.show(ui, writes, text, u, &mut open.typed);
                    if open.typed != was {
                        shown = self.shown(&open.typed);
                        // The current one, or the first that is left.
                        if !shown.contains(&open.row) {
                            open.row = shown.first().copied().unwrap_or(open.row);
                        }
                    }
                }
                let content = shown.len() as f32 * row;
                let mut scroll = Scroll::load(ui, list);
                let place = shown.iter().position(|row| *row == open.row);
                let top = place.unwrap_or(0) as f32 * row;
                if fresh || open.row != before {
                    scroll.reveal(top, top + row, inner.height());
                    if fresh {
                        scroll.jump();
                    }
                }
                scroll.update(ui, list, inner, content, u);
                let at = |y: f32| ((y - inner.top() + scroll.offset()) / row) as usize;
                let pointer = hit.hover_pos().filter(|p| inner.contains(*p));
                moved = ctx.input(|i| i.pointer.is_moving());
                if let Some(&over) = pointer.and_then(|p| shown.get(at(p.y)))
                    && !self.disabled.contains(&over)
                {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    if moved {
                        open.row = over;
                    }
                    if hit.clicked_by(egui::PointerButton::Primary) {
                        pick = Some(over);
                    }
                }
                let clip = ui.painter().with_clip_rect(inner);
                if shown.is_empty()
                    && let Some((_, none)) = self.search
                {
                    let line = inner.with_max_y(inner.top() + row.min(inner.height()));
                    let line = line.with_min_x(line.left() + 1.1 * u);
                    let label = Label::new(1.5 * u, SECONDARY);
                    label.paint(&clip, Region::new(line), Align2::LEFT_CENTER, none);
                }
                for (place, &i) in shown.iter().enumerate() {
                    let name = self.options[i];
                    let y = inner.top() + place as f32 * row - scroll.offset();
                    if y > inner.bottom() || y + row < inner.top() {
                        continue;
                    }
                    let bar = if content > inner.height() {
                        1.1 * u
                    } else {
                        0.
                    };
                    let line =
                        Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width() - bar, row));
                    if i == open.row {
                        Panel::new(CONTROL)
                            .rounded(0.65 * u)
                            .paint(&clip, Region::new(line));
                    }
                    let chosen = i == *selected;
                    let ink = if self.disabled.contains(&i) {
                        TEXT.gamma_multiply(0.45)
                    } else if chosen {
                        PINK
                    } else {
                        TEXT
                    };
                    let text = Label::new(1.6 * u, ink).weight(if chosen { 800 } else { 600 });
                    let cell = line
                        .with_min_x(line.left() + 1.1 * u)
                        .with_max_x(line.right() - 3.2 * u);
                    text.paint(&clip, Region::new(cell), Align2::LEFT_CENTER, name);
                    if chosen {
                        check(&clip, pos2(line.right() - 1.8 * u, line.center().y), u);
                    }
                }
                scroll.save(ui, list);
            });

        // A click elsewhere, the wheel over the page or another window closes it.
        ctx.input(|i| {
            let outside = i
                .pointer
                .interact_pos()
                .is_none_or(|p| !area.contains(p) && !rect.contains(p));
            close |= i.pointer.any_pressed() && outside;
            close |= i.smooth_scroll_delta.y != 0. && outside;
            close |= !i.focused;
        });
        let can = |row: &usize| !self.disabled.contains(row) && shown.contains(row);
        if let Some(row) = pick.filter(can) {
            *selected = row;
            close = true;
            cue::play(ctx, Cue::Click);
        } else if open.row != before && !fresh {
            cue::play(ctx, Cue::Hover);
        }
        if close {
            cue::play(ctx, Cue::Close);
        }
        let by_key = open.by_key;
        ctx.data_mut(|d| {
            if close {
                d.remove::<Open>(key());
            } else {
                d.insert_temp(key(), open);
            }
        });
        if close {
            ctx.memory_mut(|m| {
                m.surrender_focus(list.with("keys"));
                m.surrender_focus(list.with("search"));
                if by_key {
                    m.request_focus(id);
                }
            });
        }
    }
}

/// The keys that move in the list while its search is written in.
fn moves(ctx: &egui::Context) -> press::Keys {
    const MOVES: [Key; 7] = [
        Key::ArrowDown,
        Key::ArrowUp,
        Key::PageDown,
        Key::PageUp,
        Key::Enter,
        Key::Tab,
        Key::F4,
    ];
    let mut keys = press::Keys::default();
    ctx.input_mut(|i| {
        for key in MOVES {
            for _ in 0..i.count_and_consume_key(Modifiers::NONE, key) {
                keys.pressed.push((key, Modifiers::NONE));
            }
        }
    });
    keys
}

fn check(p: &egui::Painter, c: egui::Pos2, u: f32) {
    let points = [(-0.65, 0.02), (-0.2, 0.47), (0.65, -0.48)]
        .map(|(x, y)| c + vec2(x, y) * u)
        .to_vec();
    p.add(egui::Shape::line(points, egui::Stroke::new(0.25 * u, PINK)));
}

fn place(screen: Rect, control: Rect, size: egui::Vec2, u: f32) -> Rect {
    let (gap, margin) = (0.6 * u, u);
    let below = screen.bottom() - control.bottom() - gap - margin;
    let above = control.top() - screen.top() - gap - margin;
    let up = size.y > below && above > below;
    let room = if up { above } else { below };
    let height = size.y.min(room.min(screen.height() * 0.6)).max(0.);
    let width = size.x.min(screen.width() - 2. * margin);
    // Lined up with the control, on its right edge when the left would overflow.
    let mut x = control.left();
    if x + width > screen.right() - margin {
        x = control.right() - width;
    }
    let last = (screen.right() - margin - width).max(screen.left() + margin);
    let x = x.clamp(screen.left() + margin, last);
    let y = if up {
        control.top() - gap - height
    } else {
        control.bottom() + gap
    };
    Rect::from_min_size(pos2(x, y), vec2(width, height))
}
