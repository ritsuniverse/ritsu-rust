use super::super::{
    Label, Panel, Region,
    colors::*,
    cue::{self, Cue},
    drawing::{self, Drawing},
    escape, motion,
};
use super::scroll::Scroll;
use egui::{
    Align2, Area, Color32, Context, Id, Key, Modifiers, Order, Pos2, Rect, Sense, Ui, pos2, vec2,
};

/// One action of a menu.
#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct Entry<'a> {
    name: &'a str,
    drawing: Drawing,
    danger: bool,
    apart: bool,
    level: u8,
    on: bool,
}

impl<'a> Entry<'a> {
    pub const fn new(name: &'a str, drawing: Drawing) -> Self {
        Self {
            name,
            drawing,
            danger: false,
            apart: false,
            level: 0,
            on: false,
        }
    }
    /// Below a line.
    pub const fn apart(mut self) -> Self {
        self.apart = true;
        self
    }
    /// Inside the one above, this many times.
    pub const fn level(mut self, level: u8) -> Self {
        self.level = level;
        self
    }
    /// With a check mark instead of its drawing.
    pub const fn checked(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
    fn indent(&self) -> f32 {
        1.8 * f32::from(self.level.min(6))
    }
    /// Removes something: in red, below a line.
    pub const fn danger(mut self) -> Self {
        self.danger = true;
        self.apart = true;
        self
    }
}

#[derive(Clone, Copy)]
struct Open {
    owner: Id,
    at: Pos2,
    row: Option<usize>,
    fresh: bool,
}

fn key() -> Id {
    Id::new("ritsu-context-menu")
}

/// Actions on one thing, opened by a right click. Only one is open at a time.
pub struct Menu;

impl Menu {
    pub fn open(ctx: &Context, owner: Id, at: Pos2) {
        let open = Open {
            owner,
            at,
            row: None,
            fresh: true,
        };
        ctx.data_mut(|d| d.insert_temp(key(), open));
        ctx.request_repaint();
    }

    /// The screen behind then ignores the pointer and the keyboard.
    pub fn is_open(ctx: &Context) -> bool {
        ctx.data(|d| d.get_temp::<Open>(key())).is_some()
    }

    /// Call every frame. Returns the chosen entry, once.
    pub fn show(ui: &Ui, owner: Id, u: f32, entries: &[Entry<'_>]) -> Option<usize> {
        Self::titled(ui, owner, u, "", entries)
    }

    /// The same, saying first what it is about. A long one scrolls.
    pub fn titled(ui: &Ui, owner: Id, u: f32, title: &str, entries: &[Entry<'_>]) -> Option<usize> {
        let ctx = ui.ctx();
        let mut open = ctx
            .data(|d| d.get_temp::<Open>(key()))
            .filter(|open| open.owner == owner)?;
        let label = |color| Label::new(1.65 * u, color);
        let widest = entries
            .iter()
            .map(|e| label(TEXT).measure(ctx, e.name).x + e.indent() * u)
            .fold(0., f32::max);
        let lines = entries.iter().filter(|e| e.apart).count() as f32;
        let screen = ctx.screen_rect().shrink(0.8 * u);
        let head = if title.is_empty() { 0. } else { HEAD * u };
        let content = (entries.len() as f32 * ROW + lines * LINE) * u;
        let whole = content + head + 1.2 * u;
        // Even a short window shows all the entries of a usual menu.
        let most = if entries.len() > 12 { 0.7 } else { 1. };
        let size = vec2(
            (widest + 6.7 * u).clamp(26. * u, screen.width()),
            whole.min(most * screen.height()),
        );
        let corner = open.at.min(screen.max - size).max(screen.min);
        let come = motion::come(
            ctx,
            owner.with("menu-come"),
            (open.at.x as i32, open.at.y as i32),
            0.,
            0.28,
            0.3,
        );
        let panel = Rect::from_min_size(corner, size);
        // It unrolls from its top.
        let part = (1. - come.left).clamp(0., 1.08);
        let unrolled = panel.with_max_y(panel.top() + size.y * part);

        let row = open.row;
        let mut close = escape(ctx, owner.with("menu"));
        let mut chosen = None;
        ctx.input_mut(|i| {
            let count = entries.len();
            if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                open.row = Some(open.row.map_or(0, |row| (row + 1) % count));
            }
            if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                open.row = Some(open.row.map_or(count - 1, |row| (row + count - 1) % count));
            }
            if i.consume_key(Modifiers::NONE, Key::Enter)
                || i.consume_key(Modifiers::NONE, Key::Space)
            {
                chosen = open.row;
            }
        });
        Area::new(owner.with("menu-area"))
            .order(Order::Foreground)
            .fixed_pos(ctx.screen_rect().min)
            .constrain(false)
            .fade_in(false)
            .show(ctx, |ui| {
                // The whole window: a click outside only closes the menu.
                let hit = ui.allocate_rect(ctx.screen_rect(), Sense::click());
                ui.multiply_opacity(come.shown);
                let p = ui.painter();
                Panel::new(RAISED)
                    .rounded(u)
                    .shadow(vec2(0., 1.2 * u), 2.6 * u, Color32::from_black_alpha(187))
                    .paint(p, Region::new(unrolled));
                let p = &p.with_clip_rect(unrolled.intersect(p.clip_rect()));
                let moved = ctx.input(|i| i.pointer.delta() != egui::Vec2::ZERO);
                let view = Rect::from_min_max(
                    panel.min + vec2(0., head + 0.6 * u),
                    panel.max - vec2(0., 0.6 * u),
                );
                if head > 0. {
                    let cell = panel.with_max_y(view.top()).shrink2(vec2(1.8 * u, 0.));
                    Label::new(1.4 * u, SECONDARY).bold().paint(
                        p,
                        Region::new(cell),
                        Align2::LEFT_CENTER,
                        title,
                    );
                }
                let id = owner.with("menu-scroll");
                let mut scroll = if open.fresh {
                    Scroll::default()
                } else {
                    Scroll::load(ui, id)
                };
                if open.row != row
                    && let Some(row) = open.row
                {
                    let above = entries[..=row].iter().filter(|e| e.apart).count() as f32;
                    let top = (row as f32 * ROW + above * LINE) * u;
                    scroll.reveal(top, top + ROW * u, view.height());
                }
                scroll.update(ui, id, view, content, u);
                let p = &p.with_clip_rect(if content > view.height() + 0.5 {
                    view.intersect(p.clip_rect())
                } else {
                    p.clip_rect()
                });
                let mut y = view.top() - scroll.offset();
                scroll.save(ui, id);
                for (row, entry) in entries.iter().enumerate() {
                    if entry.apart {
                        let line = Rect::from_min_max(
                            pos2(panel.left() + 1.4 * u, y + 0.5 * u),
                            pos2(panel.right() - 1.4 * u, y + 0.6 * u),
                        );
                        p.rect_filled(line, 0., Color32::from_rgba_premultiplied(31, 31, 31, 31));
                        y += LINE * u;
                    }
                    let rect = Rect::from_min_max(
                        pos2(panel.left() + 0.6 * u, y),
                        pos2(panel.right() - 0.6 * u, y + ROW * u),
                    );
                    y = rect.bottom();
                    let over = |q: Pos2| rect.contains(q) && view.contains(q);
                    let over = hit.hover_pos().is_some_and(over);
                    if over && moved {
                        open.row = Some(row);
                    }
                    if over && hit.clicked() {
                        chosen = Some(row);
                    }
                    if open.row == Some(row) {
                        Panel::new(CONTROL)
                            .rounded(0.7 * u)
                            .paint(p, Region::new(rect));
                    }
                    let ink = if entry.danger { RED } else { TEXT };
                    let left = rect.left() + entry.indent() * u;
                    let at = pos2(left + 2.15 * u, rect.center().y);
                    let (drawing, tint) = if entry.on {
                        (drawing::CHECK, HELD)
                    } else {
                        (entry.drawing, ink)
                    };
                    drawing.paint(p, at, 1.9 * u, tint, 0.);
                    let cell = rect.with_min_x(left + 4.3 * u);
                    label(ink).paint(p, Region::new(cell), Align2::LEFT_CENTER, entry.name);
                }
                // The click that opened the menu may end on this layer.
                let pressed = hit.clicked() || hit.secondary_clicked();
                close |= pressed
                    && !open.fresh
                    && !panel.contains(hit.interact_pointer_pos().unwrap_or(panel.min));
            });
        let cue = match (chosen, close, open.fresh) {
            (Some(_), ..) => Some(Cue::Click),
            (_, true, _) => Some(Cue::Close),
            (.., true) => Some(Cue::Open),
            _ => (open.row != row).then_some(Cue::Hover),
        };
        if let Some(cue) = cue {
            cue::play(ctx, cue);
        }
        open.fresh = false;
        ctx.data_mut(|d| {
            if close || chosen.is_some() {
                d.remove::<Open>(key());
            } else {
                d.insert_temp(key(), open);
            }
        });
        if close || chosen.is_some() {
            ctx.request_repaint();
        }
        chosen
    }
}

/// Heights in grid units.
const ROW: f32 = 3.9;
const LINE: f32 = 1.1;
const HEAD: f32 = 3.;
/// Of the check mark.
const HELD: Color32 = Color32::from_rgb(159, 230, 182);
