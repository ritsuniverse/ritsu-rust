//! What the two workshops share: their header, their footer, the questions
//! they ask and the history of what was changed.
use crate::{footer, theme::*};
use egui::{
    Align2, Area, Color32, Context, CornerRadius, CursorIcon, Id, Key, Modifiers, Order, Pos2,
    Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2,
};
use ritsu_framework::ui::{
    Label, Panel, Region,
    drawing::{self, Drawing},
    escape,
    kit::{self, Button, Field, Kind as Tone, Scroll},
    press, press_with,
    spot::{self, Form},
};
use ritsu_lang::tr;

/// Of the header and of the bar over the scene, in units.
pub(crate) const HEAD: f32 = 7.2;
pub(crate) const BAR: f32 = 6.4;
pub(crate) const LEFT: f32 = 24.;
pub(crate) const RIGHT: f32 = 40.;
/// Behind the scene.
pub(crate) const DARK: Color32 = Color32::from_rgb(15, 14, 22);
/// Written on the pink.
pub(crate) const WINE: Color32 = Color32::from_rgb(43, 6, 22);

/// The parts of the window around the scene.
#[derive(Clone, Copy)]
pub(crate) struct Room {
    pub head: Rect,
    pub left: Rect,
    pub bar: Rect,
    pub stage: Rect,
    pub right: Rect,
}
impl Room {
    pub fn new(screen: Rect, u: f32) -> Self {
        let head = screen.with_max_y(screen.top() + HEAD * u);
        let foot = screen.bottom() - footer::HEIGHT * u;
        let under = Rect::from_min_max(
            pos2(screen.left(), head.bottom()),
            pos2(screen.right(), foot),
        );
        // On a narrow window the sides give way before the scene does.
        let part = (screen.width() / u / 160.).min(1.);
        let (left, right) = (LEFT * part * u, RIGHT * part.max(0.8) * u);
        let left = under.with_max_x(under.left() + left);
        let right = under.with_min_x(under.right() - right);
        let middle = Rect::from_min_max(left.right_top(), right.left_bottom());
        Self {
            head,
            left,
            bar: middle.with_max_y(middle.top() + BAR * u),
            stage: middle
                .with_min_y(middle.top() + BAR * u)
                .with_max_y(footer::place(screen, u, 0, 1).top() - 3.2 * u),
            right,
        }
    }
}

pub(crate) struct Head<'a> {
    /// Whether this is the Skin Workshop.
    pub skin: bool,
    pub icon: Drawing,
    pub name: &'a str,
    pub note: &'a str,
    pub open: bool,
    pub changed: bool,
    pub undo: bool,
    pub redo: bool,
    /// Why the other workshop cannot be opened now.
    pub other: Option<&'a str>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HeadDo {
    Other,
    Picker,
    Undo,
    Redo,
}

impl Head<'_> {
    pub fn show(self, ui: &Ui, area: Rect, u: f32) -> Option<HeadDo> {
        let mut asked = None;
        let p = ui.painter();
        p.rect_filled(area, 0., BACKGROUND);
        let label = Label::new(2. * u, TEXT).bold();
        let mut x = area.left() + 2.8 * u;
        let names = [(true, tr("bench.skin")), (false, tr("bench.interface"))];
        for (skin, name) in names {
            let on = skin == self.skin;
            let width = label.measure(ui.ctx(), name).x + 4. * u;
            let cell =
                Rect::from_min_size(pos2(x, area.center().y - 2.4 * u), vec2(width, 4.8 * u));
            x += width + 0.4 * u;
            let hit = tab(ui, Id::new(("bench-tab", skin)), cell, u, on, &label, name);
            let why = self.other.filter(|_| !on).unwrap_or_default();
            kit::tip(ui, &hit, u, why);
            if hit.clicked && !on && self.other.is_none() {
                asked = Some(HeadDo::Other);
            }
        }

        let cell = picker_place(area, u, x);
        spot::mark(ui.ctx(), "bench.picker", cell, Form::Upright);
        let shape = Panel::new(CONTROL).rounded(0.8 * u);
        let hit = press(ui, Id::new("bench-picker"), &shape, cell);
        let light = if self.open { 1. } else { hit.hover };
        Panel::new(CONTROL.lerp_to_gamma(HOVER, light))
            .rounded(0.8 * u)
            .paint(p, Region::new(cell));
        let at = pos2(cell.left() + 3.2 * u, cell.center().y);
        self.icon.paint(p, at, 2.4 * u, LILAC, 0.);
        let down = pos2(cell.right() - 2.6 * u, cell.center().y);
        drawing::DOWN.paint(p, down, 1.8 * u, TEXT, 0.);
        let text = Rect::from_min_max(
            pos2(cell.left() + 5.8 * u, cell.top() + 0.7 * u),
            pos2(cell.right() - 4.4 * u, cell.bottom() - 0.7 * u),
        );
        let name = Region::new(text.with_max_y(text.center().y + 0.2 * u));
        Label::new(1.9 * u, TEXT)
            .bold()
            .paint(p, name, Align2::LEFT_CENTER, self.name);
        let note = Region::new(text.with_min_y(text.center().y + 0.2 * u));
        Label::new(1.45 * u, SECONDARY).paint(p, note, Align2::LEFT_CENTER, self.note);
        hit.ring(p, shape, cell, u);
        if hit.clicked {
            asked = Some(HeadDo::Picker);
        }

        let mut x = area.right() - 2. * u;
        for (what, icon, name, on) in [
            (HeadDo::Redo, drawing::REDO, tr("bench.redo"), self.redo),
            (HeadDo::Undo, drawing::UNDO, tr("bench.undo"), self.undo),
        ] {
            let cell = Rect::from_min_size(
                pos2(x - 4.4 * u, area.center().y - 2.2 * u),
                vec2(4.4, 4.4) * u,
            );
            x -= 5. * u;
            if icon_button(
                ui,
                Id::new(("bench-head", what as u8)),
                cell,
                u,
                icon,
                name,
                on,
            ) {
                asked = Some(what);
            }
        }
        let (text, ink) = if self.changed {
            (tr("bench.unsaved"), TEXT)
        } else {
            (tr("bench.saved"), SECONDARY)
        };
        let label = Label::new(1.6 * u, ink).weight(if self.changed { 700 } else { 400 });
        let width = label.measure(ui.ctx(), text).x;
        // The dot is enough on a narrow window.
        if x - width - 2.4 * u > cell.right() {
            let at = pos2(x - u, area.center().y);
            label.at(p, at, Align2::RIGHT_CENTER, text);
            x -= width + 2.2 * u;
        }
        if self.changed {
            p.circle_filled(pos2(x - 0.4 * u, area.center().y), 0.5 * u, PINK);
        }
        asked
    }
}
/// In the middle, or after the tabs when they come that far.
fn picker_place(area: Rect, u: f32, tabs: f32) -> Rect {
    let width = (44. * u).min(area.width() - (tabs - area.left()) - 18. * u);
    let left = (area.center().x - width * 0.5).max(tabs + 1.4 * u);
    Rect::from_min_size(pos2(left, area.center().y - 2.9 * u), vec2(width, 5.8 * u))
}

pub(crate) fn icon_button(
    ui: &Ui,
    id: Id,
    cell: Rect,
    u: f32,
    icon: Drawing,
    name: &str,
    on: bool,
) -> bool {
    let shape = Panel::new(CONTROL).rounded(0.8 * u);
    let sense = if on { Sense::click() } else { Sense::hover() };
    let hit = press_with(ui, id, &shape, cell, sense);
    let p = ui.painter();
    if on && hit.hover > 0. {
        Panel::new(CONTROL.gamma_multiply(hit.hover))
            .rounded(0.8 * u)
            .paint(p, Region::new(cell));
    }
    let ink = if on { TEXT } else { TEXT.gamma_multiply(0.3) };
    icon.paint(p, cell.center(), 0.54 * cell.height(), ink, 0.);
    hit.ring(p, shape, cell, u);
    kit::tip(ui, &hit, u, name);
    on && hit.clicked
}

/// One line of the list under the picker.
pub(crate) struct Row<'a> {
    pub icon: Drawing,
    pub name: &'a str,
    pub note: &'a str,
    pub on: bool,
    /// Makes something new: in lilac, below a line.
    pub new: bool,
}
pub(crate) enum Listed {
    Nothing,
    Close,
    Pick(usize),
    Menu(usize, Pos2),
}
/// Under the header. `foot` explains the list.
pub(crate) fn list(ui: &mut Ui, head: Rect, u: f32, rows: &[Row<'_>], foot: &str) -> Listed {
    let ctx = &ui.ctx().clone();
    let screen = ctx.screen_rect();
    let note = Label::new(1.45 * u, SECONDARY);
    let width = 50. * u;
    let lines = if foot.is_empty() {
        vec![]
    } else {
        note.lines(ctx, foot, width - 4. * u)
    };
    let below = if lines.is_empty() {
        0.
    } else {
        (lines.len() as f32 * 1.9 + 1.4) * u
    };
    let lined = rows.first().is_some_and(|row| !row.new) && rows.iter().any(|row| row.new);
    let line = if lined { 0.8 * u } else { 0. };
    let content = rows.len() as f32 * 5.8 * u + line;
    let most = (72. * u).min(screen.bottom() - head.bottom() - 9. * u);
    let height = (content + below + 1.6 * u).min(most);
    let area = Rect::from_min_size(
        pos2(head.center().x - width * 0.5, head.bottom() - 0.4 * u),
        vec2(width, height),
    );
    let id = Id::new("bench-list");
    let mut answer = Listed::Nothing;
    if escape(ctx, id) {
        answer = Listed::Close;
    }
    Area::new(id)
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .constrain(false)
        .fade_in(false)
        .show(ctx, |ui| {
            let whole = ui.allocate_rect(screen, Sense::click());
            if whole.clicked() && !ctx.pointer_latest_pos().is_some_and(|at| area.contains(at)) {
                answer = Listed::Close;
            }
            Panel::new(RAISED)
                .rounded(u)
                .shadow(vec2(0., 1.6 * u), 5. * u, Color32::from_black_alpha(204))
                .paint(ui.painter(), Region::new(area));
            let view = area
                .shrink(0.8 * u)
                .with_max_y(area.bottom() - 0.8 * u - below);
            let mut scroll = Scroll::load(ui, id.with("scroll"));
            scroll.update(ui, id.with("scroll"), view, content, u);
            let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(view));
            inner.set_clip_rect(view);
            let mut y = view.top() - scroll.offset();
            let mut lined = false;
            for (i, row) in rows.iter().enumerate() {
                if row.new && !lined && i > 0 {
                    lined = true;
                    let at = y + 0.4 * u;
                    let line = Stroke::new(1f32, Color32::from_white_alpha(28));
                    inner.painter().hline(view.x_range(), at, line);
                    y += 0.8 * u;
                }
                let cell = Rect::from_min_size(pos2(view.left(), y), vec2(view.width(), 5.8 * u));
                y += 5.8 * u;
                if !cell.intersects(view) {
                    continue;
                }
                let shape = Panel::new(CONTROL).rounded(0.7 * u);
                let hit = press(&inner, id.with(i), &shape, cell);
                let p = inner.painter();
                Panel::new(CONTROL.gamma_multiply(hit.hover))
                    .rounded(0.7 * u)
                    .paint(p, Region::new(cell));
                if row.on {
                    let mark = cell
                        .with_max_x(cell.left() + 0.4 * u)
                        .shrink2(vec2(0., 0.7 * u));
                    p.rect_filled(mark, 0., PINK);
                }
                let at = pos2(cell.left() + 3.4 * u, cell.center().y);
                row.icon.paint(p, at, 2.4 * u, LILAC, 0.);
                let left = cell.left() + 7. * u;
                let text = Rect::from_min_max(
                    pos2(left, cell.top()),
                    pos2(cell.right() - 1.2 * u, cell.bottom()),
                );
                let ink = if row.new { LILAC } else { TEXT };
                let name = Label::new(1.65 * u, ink).bold();
                if row.note.is_empty() {
                    name.paint(p, Region::new(text), Align2::LEFT_CENTER, row.name);
                } else {
                    let (up, down) = text
                        .shrink2(vec2(0., 0.7 * u))
                        .split_top_bottom_at_fraction(0.54);
                    name.paint(p, Region::new(up), Align2::LEFT_CENTER, row.name);
                    let small = Label::new(1.45 * u, SECONDARY);
                    small.paint(p, Region::new(down), Align2::LEFT_CENTER, row.note);
                }
                hit.ring(p, shape, cell, u);
                if hit.clicked {
                    answer = Listed::Pick(i);
                }
                if hit.secondary
                    && let Some(at) = ctx.pointer_latest_pos()
                {
                    answer = Listed::Menu(i, at);
                }
            }
            scroll.save(ui, id.with("scroll"));
            for (i, text) in lines.iter().enumerate() {
                let at = pos2(
                    area.left() + 2. * u,
                    view.bottom() + (1. + i as f32 * 1.9) * u,
                );
                note.at(ui.painter(), at, Align2::LEFT_TOP, text);
            }
        });
    answer
}

/// A choice in the column on the left.
pub(crate) fn category(
    ui: &Ui,
    area: Rect,
    u: f32,
    icon: Drawing,
    name: &str,
    count: usize,
    on: bool,
) -> bool {
    let shape = Panel::new(SURFACE).rounded(0.8 * u);
    let hit = press(ui, Id::new(("bench-category", name)), &shape, area);
    let p = ui.painter();
    let fill = if on {
        CONTROL
    } else {
        SURFACE.gamma_multiply(hit.hover)
    };
    Panel::new(fill)
        .rounded(0.8 * u)
        .paint(p, Region::new(area));
    if on {
        let mark = area
            .with_max_x(area.left() + 0.4 * u)
            .shrink2(vec2(0., 0.8 * u));
        p.rect_filled(mark, 0., PINK);
    }
    let at = pos2(area.left() + 2.6 * u, area.center().y);
    icon.paint(p, at, 2.2 * u, TEXT, 0.);
    let mut right = area.right() - 1.2 * u;
    if count > 0 {
        let text = count.to_string();
        let label = Label::new(1.4 * u, WINE).weight(800).tabular();
        let width = (label.measure(ui.ctx(), &text).x + 1.2 * u).max(2.4 * u);
        let cell = Rect::from_min_size(
            pos2(right - width, area.center().y - 1.2 * u),
            vec2(width, 2.4 * u),
        );
        Panel::new(PINK)
            .rounded(1.2 * u)
            .paint(p, Region::new(cell));
        label.at(p, cell.center(), Align2::CENTER_CENTER, &text);
        right -= width + 0.6 * u;
    }
    let text = Rect::from_min_max(
        pos2(area.left() + 5. * u, area.top()),
        pos2(right, area.bottom()),
    );
    Label::new(1.65 * u, TEXT)
        .weight(600)
        .paint(p, Region::new(text), Align2::LEFT_CENTER, name);
    hit.ring(p, shape, area, u);
    hit.clicked
}

/// A name, then its choices side by side.
pub(crate) fn segment(
    ui: &Ui,
    x: &mut f32,
    bar: Rect,
    u: f32,
    name: &str,
    options: &[&str],
    selected: &mut usize,
) -> bool {
    segment_as(
        ui,
        Id::new(("bench-bar", name)),
        x,
        bar,
        u,
        name,
        options,
        selected,
    )
}
/// The same under a name of its own, for a bar that may hide the titles.
#[allow(clippy::too_many_arguments)]
pub(crate) fn segment_as(
    ui: &Ui,
    id: Id,
    x: &mut f32,
    bar: Rect,
    u: f32,
    name: &str,
    options: &[&str],
    selected: &mut usize,
) -> bool {
    let small = Label::new(1.5 * u, SECONDARY);
    let at = pos2(*x, bar.center().y);
    if !name.is_empty() {
        *x = small
            .at(ui.painter(), at, Align2::LEFT_CENTER, name)
            .right()
            + u;
    }
    let width = segment_width(ui.ctx(), u, options);
    let cell = Rect::from_min_size(pos2(*x, bar.center().y - 1.8 * u), vec2(width, 3.6 * u));
    *x += width + 2.4 * u;
    kit::Choice::new(options).show(ui, id, cell, u, selected)
}
pub(crate) fn segment_width(ctx: &Context, u: f32, options: &[&str]) -> f32 {
    let label = Label::new(1.6 * u, TEXT).bold();
    let widest = options.iter().map(|o| label.measure(ctx, o).x);
    (widest.fold(0., f32::max) + 2.6 * u) * options.len() as f32
}

/// A question over everything. One that names something has a text.
pub(crate) struct Question<'a> {
    pub title: &'a str,
    pub note: &'a str,
    pub text: Option<&'a mut String>,
    pub buttons: &'a [(&'a str, Tone)],
}
pub(crate) enum Answer {
    Waits,
    Cancel,
    Chosen(usize),
}
impl Question<'_> {
    pub fn show(self, ctx: &Context, u: f32) -> Answer {
        let id = Id::new("bench-question");
        let screen = ctx.screen_rect();
        let mut answer = Answer::Waits;
        if escape(ctx, id) {
            answer = Answer::Cancel;
        }
        let width = (58. * u).min(screen.width() * 0.9);
        let note = Label::new(1.65 * u, SECONDARY);
        let lines = note.lines(ctx, self.note, width - 5.6 * u);
        let field = if self.text.is_some() { 6.4 } else { 0. };
        let height = 5.2 + 3. + 0.8 + lines.len() as f32 * 2.3 + field + 2.4 + 4.2;
        let area = Rect::from_center_size(screen.center(), vec2(width, height * u));
        Area::new(id)
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .constrain(false)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.allocate_rect(screen, Sense::click());
                ui.painter()
                    .rect_filled(screen, 0., Color32::from_black_alpha(150));
                Panel::new(RAISED)
                    .rounded(1.2 * u)
                    .paint(ui.painter(), Region::new(area));
                let left = area.left() + 2.8 * u;
                let mut y = area.top() + 2.6 * u;
                let title = Label::new(2.4 * u, TEXT).weight(800);
                title.at(ui.painter(), pos2(left, y), Align2::LEFT_TOP, self.title);
                y += 3.8 * u;
                for line in &lines {
                    note.at(ui.painter(), pos2(left, y), Align2::LEFT_TOP, line);
                    y += 2.3 * u;
                }
                let enter = ctx.input(|i| i.key_pressed(Key::Enter));
                let mut ready = true;
                if let Some(text) = self.text {
                    let cell = Rect::from_min_size(
                        pos2(left, y + 1.6 * u),
                        vec2(area.width() - 5.6 * u, 4.8 * u),
                    );
                    let field = id.with("text");
                    if !ctx.memory(|m| m.has_focus(field)) {
                        ctx.memory_mut(|m| m.request_focus(field));
                    }
                    Field::new("")
                        .fill(CONTROL)
                        .most(40)
                        .show(ui, field, cell, u, text);
                    ready = !text.trim().is_empty();
                    if enter && ready {
                        answer = Answer::Chosen(0);
                    }
                }
                let mut right = area.right() - 2.8 * u;
                let label = Label::new(1.7 * u, TEXT).bold();
                for (i, (name, tone)) in self.buttons.iter().enumerate().rev() {
                    let width = label.measure(ctx, name).x + 4. * u;
                    let cell = Rect::from_min_size(
                        pos2(right - width, area.bottom() - 6.6 * u),
                        vec2(width, 4.2 * u),
                    );
                    right -= width + u;
                    let button = Button::new(name, *tone).enabled(ready || i > 0);
                    if button.show(ui, id.with(i), cell, u).clicked {
                        answer = Answer::Chosen(i);
                    }
                }
            });
        answer
    }
}

/// What can be undone. A change is one step once the hand is off it.
pub(crate) struct History<T> {
    past: Vec<T>,
    next: Vec<T>,
    last: Option<T>,
}
impl<T> Default for History<T> {
    fn default() -> Self {
        Self {
            past: vec![],
            next: vec![],
            last: None,
        }
    }
}
impl<T: Clone + PartialEq> History<T> {
    const MOST: usize = 100;
    /// Call every frame. `held` says that the change goes on.
    pub fn follow(&mut self, now: &T, held: bool) {
        let Some(last) = &mut self.last else {
            self.last = Some(now.clone());
            return;
        };
        if held || last == now {
            return;
        }
        self.past.push(std::mem::replace(last, now.clone()));
        if self.past.len() > Self::MOST {
            self.past.remove(0);
        }
        self.next.clear();
    }
    pub fn undo(&mut self, now: &mut T) -> bool {
        self.follow(now, false);
        Self::turn(&mut self.past, &mut self.next, &mut self.last, now)
    }
    pub fn redo(&mut self, now: &mut T) -> bool {
        self.follow(now, false);
        Self::turn(&mut self.next, &mut self.past, &mut self.last, now)
    }
    fn turn(from: &mut Vec<T>, to: &mut Vec<T>, last: &mut Option<T>, now: &mut T) -> bool {
        let Some(next) = from.pop() else { return false };
        to.push(std::mem::replace(now, next));
        *last = Some(now.clone());
        true
    }
    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.next.is_empty()
    }
}
/// Ctrl+Z, then Ctrl+Y or Ctrl+Shift+Z.
pub(crate) fn history_keys(ctx: &Context) -> [bool; 2] {
    if ctx.wants_keyboard_input() {
        return [false; 2];
    }
    ctx.input_mut(|i| {
        let again = Modifiers::COMMAND | Modifiers::SHIFT;
        let redo = i.consume_key(again, Key::Z) | i.consume_key(Modifiers::COMMAND, Key::Y);
        [i.consume_key(Modifiers::COMMAND, Key::Z), redo]
    })
}

/// Goes down the column, in units.
pub(crate) struct Column {
    pub left: f32,
    pub width: f32,
    pub y: f32,
    pub u: f32,
}
impl Column {
    pub fn next(&mut self, high: f32, gap: f32) -> Rect {
        let at = pos2(self.left, self.y);
        self.y += (high + gap) * self.u;
        Rect::from_min_size(at, vec2(self.width, high * self.u))
    }
    pub fn title(&mut self, ui: &Ui, text: &str) {
        let cell = self.next(3.6, 0.6);
        let label = Label::new(2.2 * self.u, TEXT).bold();
        label.paint(ui.painter(), Region::new(cell), Align2::LEFT_CENTER, text);
    }
    pub fn note(&mut self, ui: &Ui, text: &str) {
        let label = Label::new(1.5 * self.u, SECONDARY);
        for line in label.lines(ui.ctx(), text, self.width) {
            let cell = self.next(2.1, 0.);
            label.paint(ui.painter(), Region::new(cell), Align2::LEFT_CENTER, &line);
        }
        self.y += 0.8 * self.u;
    }
}

/// Said for a moment above the buttons.
pub(crate) fn notice(ctx: &Context, screen: Rect, u: f32, text: &str) {
    let p = ctx.layer_painter(egui::LayerId::new(Order::Tooltip, Id::new("bench-said")));
    let label = Label::new(1.65 * u, TEXT).bold();
    let width = (label.measure(ctx, text).x + 4. * u).min(screen.width() * 0.8);
    let at = pos2(screen.center().x, screen.bottom() - 13. * u);
    let area = Rect::from_center_size(at, vec2(width, 4.4 * u));
    Panel::new(RAISED)
        .rounded(0.8 * u)
        .paint(&p, Region::new(area));
    let inside = Region::new(area).pad_xy(2. * u, 0.);
    label.paint(&p, inside, Align2::CENTER_CENTER, text);
}

pub(crate) fn hex(color: [u8; 3]) -> String {
    let [r, g, b] = color;
    format!("{r:02X}{g:02X}{b:02X}")
}
/// What was typed, once it is a colour.
pub(crate) fn from_hex(text: &str) -> Option<[u8; 3]> {
    let text = text.trim().trim_start_matches('#');
    if text.len() != 6 || !text.is_ascii() {
        return None;
    }
    let part = |at: usize| u8::from_str_radix(&text[at..at + 2], 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

/// What a list shows, over it. Returns the one that was clicked.
pub(crate) fn tabs(
    ui: &Ui,
    id: &str,
    area: Rect,
    u: f32,
    names: &[&str],
    on: usize,
) -> Option<usize> {
    let ctx = ui.ctx();
    let wide = |size: f32, pad: f32| -> f32 {
        let label = Label::new(size * u, TEXT).bold();
        names
            .iter()
            .map(|n| label.measure(ctx, n).x + pad * u)
            .sum()
    };
    let (size, pad) = [(2., 4.), (1.7, 3.), (1.5, 2.)]
        .into_iter()
        .find(|(size, pad)| wide(*size, *pad) <= area.width())
        .unwrap_or((1.35, 1.6));
    let label = Label::new(size * u, TEXT).bold();
    let mut asked = None;
    let mut x = area.left() + 0.8 * u;
    for (i, name) in names.iter().enumerate() {
        let width = label.measure(ctx, name).x + pad * u;
        let cell = Rect::from_min_size(pos2(x, area.top()), vec2(width, area.height()));
        x += width + 0.4 * u;
        let hit = tab(ui, Id::new((id, i)), cell, u, on == i, &label, name);
        if hit.clicked && on != i {
            asked = Some(i);
        }
    }
    asked
}
fn tab(
    ui: &Ui,
    id: Id,
    cell: Rect,
    u: f32,
    on: bool,
    label: &Label,
    name: &str,
) -> ritsu_framework::ui::Press {
    let p = ui.painter();
    let shape = Panel::new(CONTROL).rounded(0.6 * u).slanted();
    let hit = press(ui, id, &shape, cell);
    let (fill, ink) = if on {
        (CONTROL, TEXT)
    } else {
        (
            RAISED.gamma_multiply(hit.hover),
            SECONDARY.lerp_to_gamma(TEXT, hit.hover),
        )
    };
    Panel::new(fill)
        .rounded(0.6 * u)
        .slanted()
        .paint(p, Region::new(cell));
    if on {
        let line = cell.with_min_y(cell.bottom() - 0.4 * u);
        let line = line
            .translate(vec2(-0.9 * u, 0.))
            .shrink2(vec2(0.6 * u, 0.));
        p.rect_filled(line, 0., PINK);
    }
    label
        .ink(ink)
        .paint(p, Region::new(cell), Align2::CENTER_CENTER, name);
    hit.ring(p, shape, cell, u);
    hit
}

/// The name of a part, in the corner of its frame.
pub(crate) fn tag(p: &egui::Painter, rect: Rect, name: &str, u: f32, on: bool, over: bool) {
    let label = Label::new(1.35 * u, LILAC).weight(700);
    let width = label.measure(p.ctx(), name).x + 1.8 * u;
    let cell = Rect::from_min_size(rect.min, vec2(width.min(rect.width()), 2.2 * u));
    let (fill, ink) = if on {
        (PINK, WINE)
    } else if over {
        (Color32::WHITE, BACKGROUND)
    } else {
        (Color32::from_rgba_unmultiplied(25, 24, 34, 230), LILAC)
    };
    let round = |v: f32| (v * u) as u8;
    let corners = CornerRadius {
        nw: round(0.5),
        ne: 0,
        sw: 0,
        se: round(0.6),
    };
    p.rect_filled(cell, corners, fill);
    let inside = Region::new(cell).pad_xy(0.9 * u, 0.);
    label.ink(ink).paint(p, inside, Align2::LEFT_CENTER, name);
}
/// Around a part: dashed, white under the pointer, pink once chosen.
pub(crate) fn frame(p: &egui::Painter, rect: Rect, u: f32, on: bool, over: bool) {
    let (width, ink, fill) = if on {
        (0.3, PINK, PINK.gamma_multiply(0.08))
    } else if over {
        (0.3, Color32::WHITE, Color32::WHITE.gamma_multiply(0.12))
    } else {
        let lilac = Color32::from_rgba_unmultiplied(169, 139, 224, 176);
        (0.2, lilac, Color32::TRANSPARENT)
    };
    let line = Stroke::new((width * u).max(1.), ink);
    if on || over {
        p.rect(rect, 0.6 * u, fill, line, StrokeKind::Inside);
        return;
    }
    let rect = rect.shrink(0.1 * u);
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
        rect.left_top(),
    ];
    let dash = 0.7 * u;
    p.extend(egui::Shape::dashed_line(&corners, line, dash, dash * 0.7));
}
/// The round handle in the corner of a part, and whether it is taken.
pub(crate) fn knob(ui: &Ui, id: Id, corner: Pos2, limit: Rect, u: f32) -> egui::Response {
    let cell = Rect::from_center_size(corner, vec2(2., 2.) * u);
    let inside = limit.max - cell.max - vec2(0.4, 0.4) * u;
    let cell = cell.translate(inside.min(egui::Vec2::ZERO));
    let hit = ui.interact(cell.expand(0.4 * u), id, Sense::drag());
    if hit.hovered() || hit.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeNwSe);
    }
    let line = Stroke::new(0.4 * u, PINK);
    ui.painter().circle(cell.center(), u, Color32::WHITE, line);
    hit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_that_goes_on_is_one_step() {
        let mut history = History::default();
        let mut now = 1;
        history.follow(&now, false);
        assert!(!history.undo(&mut now));
        for value in 2..6 {
            now = value;
            history.follow(&now, true);
        }
        history.follow(&now, false);
        now = 9;
        assert!(history.undo(&mut now) && now == 5, "even before it settled");
        assert!(history.undo(&mut now) && now == 1);
        assert!(!history.can_undo() && !history.undo(&mut now));
        assert!(history.redo(&mut now) && now == 5);
        now = 7;
        history.follow(&now, false);
        assert!(!history.can_redo(), "another way was taken");
        assert!(history.undo(&mut now) && now == 5);
    }

    #[test]
    fn the_scene_keeps_the_most_room_in_every_window() {
        for size in [[1920., 1080.], [1440., 1080.], [2560., 1080.], [960., 720.]] {
            let screen = Rect::from_min_size(Pos2::ZERO, size.into());
            let u = ritsu_framework::ui::Grid::new(screen).unit;
            let room = Room::new(screen, u);
            assert!(room.stage.width() > room.left.width() + 20. * u, "{size:?}");
            assert!(room.stage.width() > 0.45 * screen.width(), "{size:?}");
            assert!(room.right.right() <= screen.right() + 0.01);
            let picker = picker_place(room.head, u, room.head.left() + 46. * u);
            assert!(picker.right() < screen.right() - 12. * u, "{size:?}");
        }
    }
}
