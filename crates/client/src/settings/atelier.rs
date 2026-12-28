//! The Interface Workshop: every screen, its parts, and what they can change.
//! Nothing is kept before it is saved.
use super::{Host, Pane, Seen, parts, shortcuts};
use crate::{
    arrange,
    bench::{self, Answer, HeadDo, History, Listed, Question, Room, Row},
    footer::{self, Tile},
    kit::{Menu, Select},
    theme::*,
};
use egui::{
    Align2, Area, Color32, Context, CursorIcon, Id, Key, Modifiers, Order, Pos2, Rect, Sense,
    Stroke, StrokeKind, Ui, pos2, vec2,
};
use ritsu_contracts::{
    Settings,
    interface::{Group, InterfaceSettings, Placement, Slot},
};
use ritsu_framework::ui::{
    Grid, Label, Panel, Region, drawing, escape,
    kit::{Entry, Kind as Tone, Switch},
    spot::{self, Form},
};
use ritsu_lang::{count, fill, tr};

mod desk;
pub(crate) use desk::Desk;
mod inspector;
mod layers;
mod library;
#[cfg(test)]
mod tests;
mod transfer;

/// Width over height of the windows that can be tried.
const SHAPES: [(&str, f32); 4] = [
    ("4:3", 4. / 3.),
    ("16:10", 1.6),
    ("16:9", 16. / 9.),
    ("21:9", 64. / 27.),
];
const SCREENS: [Seen; 8] = [
    Seen::Select,
    Seen::Mods,
    Seen::Launch,
    Seen::Pause,
    Seen::Results,
    Seen::Library,
    Seen::Profile,
    Seen::Home,
];

enum Hold {
    /// Where the hand took them, and where each one was.
    Move(Pos2, Vec<(Slot, [f32; 2], Rect)>, bool),
    Size(f32, Pos2),
}

/// What is asked over the workshop.
enum Ask {
    /// Changes would be lost. True goes to the other workshop.
    Leave(bool),
    Name(Naming, String),
    Delete,
    Failed(String),
}
#[derive(Clone, Copy, PartialEq)]
enum Naming {
    New,
    Set,
    Group(usize),
}

/// What the player decided this frame.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub(super) struct Done {
    pub save: bool,
    /// What was not saved is dropped.
    pub leave: bool,
    pub other: bool,
}

pub(super) struct Atelier {
    /// Where the scene is, when something else decides it.
    place: Option<Rect>,
    /// The height of the bar above the workshop.
    pub top: f32,
    /// The screen to come back to.
    from: Option<Seen>,
    on: Seen,
    shape: usize,
    snap: bool,
    chosen: Vec<Slot>,
    seen: Vec<arrange::Seen>,
    history: History<Settings>,
    picker: bool,
    library: bool,
    /// A choice of the library under the pointer.
    tried: Option<Settings>,
    full: bool,
    test: bool,
    compare: bool,
    /// The bar above was used to go somewhere else.
    away: bool,
    ask: Option<Ask>,
    hold: Option<Hold>,
    lines: [Option<f32>; 2],
    /// A layer that is dragged.
    carried: Option<Slot>,
    said: Option<(String, f64)>,
}
impl Default for Atelier {
    fn default() -> Self {
        Self {
            place: None,
            top: 0.,
            from: None,
            on: Seen::Select,
            shape: 2,
            snap: true,
            chosen: vec![],
            seen: vec![],
            history: History::default(),
            picker: false,
            library: false,
            tried: None,
            full: false,
            test: false,
            compare: false,
            away: false,
            ask: None,
            hold: None,
            lines: [None; 2],
            carried: None,
            said: None,
        }
    }
}

impl Atelier {
    /// On the screen the player comes from.
    pub fn begin(&mut self, from: Option<Seen>, screen: Rect) {
        *self = Self::default();
        self.from = from;
        if let Some(from) = from.filter(|from| SCREENS.contains(from)) {
            self.on = from;
        }
        self.fit(screen);
    }
    /// The shape that is the closest to the window.
    fn fit(&mut self, screen: Rect) {
        let ratio = screen.width() / screen.height().max(1.);
        let near = |shape: &(&str, f32)| (shape.1 - ratio).abs();
        let all = SHAPES.iter().enumerate();
        self.shape = all
            .min_by(|a, b| near(a.1).total_cmp(&near(b.1)))
            .map_or(2, |(i, _)| i);
    }
    pub fn testing(&self) -> bool {
        self.test
    }
    /// The bar of the game is above it.
    pub fn barred(&self) -> bool {
        !self.test && !self.full
    }
    pub fn leave_for_bar(&mut self) {
        self.away = true;
    }
    /// Going away was not given up.
    pub fn asks_or_leaves(&self) -> bool {
        self.away || matches!(self.ask, Some(Ask::Leave(_)))
    }
    /// Nothing is in front of its parts.
    pub fn at_rest(&self) -> bool {
        !self.test && !self.full && self.ask.is_none()
    }

    /// Where the screen is drawn in the window.
    fn frame(&self, screen: Rect) -> Rect {
        if self.test {
            return screen;
        }
        if let Some(place) = self.place {
            return place;
        }
        let u = Grid::new(screen).unit;
        let room = if self.full {
            screen
        } else {
            let room = self.room(screen, u).stage;
            let room = if self.library {
                room.with_max_y(room.bottom() - library::share(room))
            } else {
                room
            };
            room.shrink(1.6 * u)
        };
        self.shaped(room)
    }
    /// Under the bar.
    fn room(&self, screen: Rect, u: f32) -> Room {
        Room::new(screen.with_min_y(screen.top() + self.top), u)
    }
    fn shaped(&self, room: Rect) -> Rect {
        let ratio = SHAPES[self.shape].1;
        let width = room.width().min(room.height() * ratio);
        Rect::from_center_size(room.center(), vec2(width, width / ratio))
    }
    pub fn scene(&self, screen: Rect) -> crate::stand_in::Scene {
        crate::stand_in::Scene {
            on: self.on,
            area: self.frame(screen),
            live: self.test,
        }
    }
    /// What the scene shows: a choice being tried, or how it was before.
    pub fn shown<'a>(&'a self, now: &'a Settings, saved: &'a Settings) -> &'a Settings {
        if self.compare && !self.test {
            return saved;
        }
        self.tried.as_ref().unwrap_or(now)
    }
    pub fn found(&mut self, seen: Vec<arrange::Seen>) {
        self.seen = seen;
    }

    fn go(&mut self, on: Seen, host: &mut Host) {
        self.on = on;
        self.chosen.clear();
        self.hold = None;
        self.tried = None;
        if matches!(
            on,
            Seen::Select | Seen::Mods | Seen::Library | Seen::Profile | Seen::Home
        ) {
            host.go = Some(on);
        }
    }

    /// The parts of this screen, from the back to the front.
    fn all(&self, host: &Host) -> Vec<Slot> {
        let Some(page) = self.on.page() else {
            return vec![];
        };
        if let Seen::Play = self.on {
            let layout = parts::layout(host);
            let elements = ritsu_contracts::run::Element::ALL.into_iter();
            return elements.map(|e| Slot::Hud(layout, e)).collect();
        }
        let usual: Vec<_> = Slot::FIXED
            .into_iter()
            .filter(|slot| slot.page() == page)
            .collect();
        host.now.interface.order(&usual)
    }
    /// Only where the order changes what is in front.
    fn stacks(&self) -> bool {
        self.on.page().is_some() && self.on != Seen::Play
    }
    fn rect(&self, slot: Slot) -> Option<Rect> {
        let seen = self.seen.iter().rev().find(|seen| seen.slot == slot);
        seen.filter(|seen| seen.shown).map(|seen| seen.rect)
    }
    /// The ones it goes with.
    fn with(&self, host: &Host, slot: Slot) -> Vec<Slot> {
        let groups = self.groups(host);
        let group = groups.iter().find(|group| group.parts.contains(&slot));
        group.map_or(vec![slot], |group| group.parts.clone())
    }
    /// The HUD has groups of its own.
    fn groups<'a>(&self, host: &'a Host) -> &'a [Group] {
        if self.on == Seen::Play {
            host.now.interface.hud_groups()
        } else {
            host.now.interface.groups()
        }
    }
    fn set_groups(&self, host: &mut Host, groups: Vec<Group>) -> bool {
        if self.on == Seen::Play {
            host.now.interface.set_hud_groups(groups)
        } else {
            host.now.interface.set_groups(groups)
        }
    }
    /// Before its layers are changed.
    fn own(&self, host: &mut Host) {
        match self.all(host).first() {
            Some(slot) => host.now.interface.make_part_editable(*slot),
            None => host.now.interface.make_editable(),
        }
    }
    fn take(&mut self, host: &Host, slot: Slot, more: bool, alone: bool) {
        let all = if alone {
            vec![slot]
        } else {
            self.with(host, slot)
        };
        if !more {
            self.chosen = all;
        } else if self.chosen.contains(&slot) {
            self.chosen.retain(|s| !all.contains(s));
        } else {
            self.chosen.extend(all);
        }
    }

    pub fn show(&mut self, ctx: &Context, host: &mut Host, saved: &Settings) -> Done {
        let screen = ctx.screen_rect();
        let u = Grid::new(screen).unit;
        let id = Id::new("interface-workshop");
        let area = self.frame(screen);
        let mut done = Done::default();
        if self.test {
            self.try_out(ctx, u);
            return done;
        }
        self.tried = None;
        let changed = host.now != *saved;
        if std::mem::take(&mut self.away) {
            self.picker = false;
            self.leave(changed, &mut done);
        }
        // Asked before what opens over it, which then closes first.
        let back = escape(ctx, id.with("escape"));
        let free = !self.busy(ctx) && !host.typing && !ctx.wants_keyboard_input();
        let tab = free && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
        Area::new(id)
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .constrain(false)
            .default_size(screen.size())
            .fade_in(false)
            .sense(Sense::hover())
            .show(ctx, |ui| {
                ui.set_min_size(screen.size());
                ui.set_clip_rect(screen);
                around(ui, screen, area);
                self.stage(ui, host, area, u);
                if self.full {
                    return;
                }
                let room = self.room(screen, u);
                ui.painter().rect_filled(room.left, 0., BACKGROUND);
                ui.painter().rect_filled(room.right, 0., BACKGROUND);
                self.screens(ui, host, room.left, u);
                self.bar(ui, room.bar, u);
                self.inspector(ui, host, room.right, u);
                if self.library {
                    let rest = room.stage.with_min_y(area.bottom() + 1.6 * u);
                    self.choices(ui, host, rest, u);
                }
                self.header(ui, host, changed, room.head, u, &mut done);
                self.foot(ui, host, changed, screen, u, &mut done);
            });
        self.sets(ctx, host, screen, u);
        self.menu(ctx, host, u);
        self.question(ctx, host, u, &mut done);
        if back {
            self.step_back(changed, &mut done);
        }
        if tab {
            // egui also moved the keyboard to a control.
            if let Some(id) = ctx.memory(|m| m.focused()) {
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
            if !library::choices(host, self.on).is_empty() {
                self.act(3, host, &mut done);
            }
        }
        self.keys(ctx, host, changed, &mut done);
        self.notice(ctx, screen, u);
        let held = ctx.input(|i| i.pointer.any_down()) || host.typing;
        self.history.follow(&host.now, held);
        done
    }

    fn screens(&mut self, ui: &Ui, host: &mut Host, area: Rect, u: f32) {
        let icon = |seen| match seen {
            Seen::Select => drawing::LIST,
            Seen::Mods => drawing::MODS,
            Seen::Launch => drawing::CLOCK,
            Seen::Pause => drawing::PAUSE,
            Seen::Results => drawing::TROPHY,
            Seen::Library => drawing::FOLDER,
            Seen::Profile => drawing::USER,
            _ => drawing::HOUSE,
        };
        let inner = area.shrink2(vec2(1.2 * u, u));
        spot::mark(
            ui.ctx(),
            "atelier.screens",
            inner.with_max_y(inner.top() + 5.4 * SCREENS.len() as f32 * u),
            Form::Upright,
        );
        let mut y = inner.top();
        for seen in SCREENS {
            let cell = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), 5. * u));
            y += 5.4 * u;
            if bench::category(ui, cell, u, icon(seen), seen.title(), 0, self.on == seen)
                && self.on != seen
            {
                self.go(seen, host);
            }
        }
        let note = Label::new(1.45 * u, SECONDARY);
        let lines = note.lines(ui.ctx(), tr("atelier.note"), inner.width() - 0.8 * u);
        let mut at = pos2(
            inner.left() + 0.4 * u,
            inner.bottom() - (4. + 1.95 * lines.len() as f32) * u,
        );
        if at.y < y {
            return;
        }
        for line in lines {
            note.at(ui.painter(), at, Align2::LEFT_TOP, &line);
            at.y += 1.95 * u;
        }
    }

    fn bar(&mut self, ui: &Ui, area: Rect, u: f32) {
        ui.painter().rect_filled(area, 0., BACKGROUND);
        let ctx = ui.ctx();
        let names = SHAPES.map(|(name, _)| name);
        let small = Label::new(1.5 * u, SECONDARY);
        let (window, snap) = (tr("atelier.window"), tr("atelier.snap"));
        let hint = if self.on.page().is_none() || self.chosen.is_empty() && self.library {
            ""
        } else if self.chosen.len() > 1 {
            tr("atelier.hint_group")
        } else {
            tr("atelier.hint")
        };
        let moves = self.on.page().is_some();
        let fixed = small.measure(ctx, window).x + bench::segment_width(ctx, u, &names) + 3.4 * u;
        let snaps = if moves {
            small.measure(ctx, snap).x + 5.8 * u + 2.4 * u
        } else {
            0.
        };
        let hints = small.measure(ctx, hint).x;
        let room = area.width() - 2. * u;
        let hints = if fixed + snaps + hints < room {
            hints
        } else {
            0.
        };
        let whole = fixed + snaps + hints;
        let start = area.center().x - whole * 0.5;
        let mut x = start;
        bench::segment(ui, &mut x, area, u, window, &names, &mut self.shape);
        let shapes = Rect::from_min_max(
            pos2(start, area.top() + 0.8 * u),
            pos2(x - 1.8 * u, area.bottom() - 0.8 * u),
        );
        spot::mark(ctx, "atelier.window", shapes, Form::Upright);
        if moves {
            let at = pos2(x, area.center().y);
            x = small
                .at(ui.painter(), at, Align2::LEFT_CENTER, snap)
                .right()
                + u;
            let cell =
                Rect::from_min_size(pos2(x, area.center().y - 1.4 * u), vec2(4.8 * u, 2.8 * u));
            Switch::bare().tip(tr("atelier.snap_tip")).show(
                ui,
                Id::new("atelier-snap"),
                cell,
                u,
                &mut self.snap,
            );
            x += 7.2 * u;
        }
        if hints > 0. {
            let at = pos2(x, area.center().y);
            small.at(ui.painter(), at, Align2::LEFT_CENTER, hint);
        }
    }

    fn header(
        &mut self,
        ui: &Ui,
        host: &mut Host,
        changed: bool,
        area: Rect,
        u: f32,
        done: &mut Done,
    ) {
        let sets = &host.now.interface;
        let own = sets.editable();
        let head = bench::Head {
            skin: false,
            icon: if own { drawing::LAYOUT } else { drawing::LOCK },
            name: sets.name(),
            note: tr(if own {
                "atelier.own"
            } else {
                "atelier.built_in"
            }),
            open: self.picker,
            changed,
            undo: self.history.can_undo(),
            redo: self.history.can_redo(),
            other: (!host.status.map_available).then(|| tr("atelier.no_map")),
        };
        match head.show(ui, area, u) {
            Some(HeadDo::Other) if changed => self.ask = Some(Ask::Leave(true)),
            Some(HeadDo::Other) => {
                done.leave = true;
                done.other = true;
            }
            Some(HeadDo::Picker) => self.picker = !self.picker,
            Some(HeadDo::Undo) => {
                self.history.undo(&mut host.now);
            }
            Some(HeadDo::Redo) => {
                self.history.redo(&mut host.now);
            }
            None => {}
        }
    }

    fn foot(
        &mut self,
        ui: &Ui,
        host: &mut Host,
        changed: bool,
        screen: Rect,
        u: f32,
        done: &mut Done,
    ) {
        footer::bar(ui, screen, u);
        let id = Id::new("atelier-foot");
        let rgb = Color32::from_rgb;
        let library = if self.library {
            ("atelier.hide_library", drawing::WINDOW)
        } else {
            ("atelier.library", drawing::BOOK)
        };
        let has_choices = !library::choices(host, self.on).is_empty();
        let tiles = [
            (
                "bench.reset",
                drawing::RETRY,
                rgb(102, 204, 255),
                "F2",
                true,
            ),
            (
                "bench.compare",
                drawing::EYE,
                rgb(140, 102, 255),
                "F3",
                changed || self.compare,
            ),
            (
                "bench.save",
                drawing::CHECK,
                rgb(255, 102, 171),
                "Ctrl+S",
                changed,
            ),
            (library.0, library.1, rgb(178, 255, 102), "Tab", has_choices),
            (
                "bench.full",
                drawing::MONITOR,
                rgb(255, 153, 102),
                "F4",
                true,
            ),
            (
                "atelier.test",
                drawing::PLAY,
                rgb(255, 217, 102),
                "F5",
                true,
            ),
        ];
        for (i, (name, icon, color, key, enabled)) in tiles.into_iter().enumerate() {
            let area = footer::place(screen, u, i, tiles.len());
            if i == 5 {
                spot::mark(ui.ctx(), "atelier.test", area, Form::Leaning);
            }
            let tile = Tile {
                key,
                enabled,
                strong: i == 2 && changed,
                open: i == 1 && self.compare || i == 3 && self.library,
                ..Tile::new(id.with(i), tr(name), icon, color)
            };
            if tile.show(ui, area, u).0 {
                self.act(i, host, done);
            }
        }
        if footer::back(ui, id.with("back"), footer::back_place(screen, u), u) {
            self.leave(changed, done);
        }
    }
    fn act(&mut self, what: usize, host: &mut Host, done: &mut Done) {
        match what {
            0 => {
                parts::reset_all(host, self.on);
                self.chosen.clear();
            }
            1 => self.compare = !self.compare,
            2 => {
                host.now.keep_looks();
                self.compare = false;
                done.save = true;
            }
            3 => self.library = !self.library,
            4 => self.full = !self.full,
            _ => {
                self.test = true;
                self.compare = false;
                self.chosen.clear();
            }
        }
    }
    fn leave(&mut self, changed: bool, done: &mut Done) {
        if changed {
            self.ask = Some(Ask::Leave(false));
        } else {
            done.leave = true;
        }
    }

    /// The screen is used for real: only this pill and two keys end it.
    fn try_out(&mut self, ctx: &Context, u: f32) {
        let text = fill("atelier.testing", &[("name", &self.on.title())]);
        let screen = ctx.screen_rect();
        let ink = Color32::from_rgb(35, 28, 4);
        let label = Label::new(1.65 * u, ink).bold();
        let size = vec2(label.measure(ctx, &text).x + 3.6 * u, 3.4 * u);
        let at = pos2(screen.center().x - size.x * 0.5, screen.top() + 5. * u);
        let mut end = false;
        Area::new(Id::new("atelier-test"))
            .order(Order::Tooltip)
            .fixed_pos(at)
            .fade_in(false)
            .show(ctx, |ui| {
                let (area, hit) = ui.allocate_exact_size(size, Sense::click());
                let shape = Panel::new(Color32::from_rgb(255, 217, 102)).rounded(0.6 * u);
                shape.paint(ui.painter(), Region::new(area));
                let middle = Align2::CENTER_CENTER;
                label.paint(ui.painter(), Region::new(area), middle, &text);
                if hit.hovered() {
                    ctx.set_cursor_icon(CursorIcon::PointingHand);
                }
                end = hit.clicked();
            });
        if end || ctx.input(|i| i.key_pressed(Key::F5)) {
            self.test = false;
        }
    }
    /// Before the screen that is tried reads the keys.
    pub fn stops(&mut self, ctx: &Context) {
        if self.test && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.test = false;
        }
    }

    fn stage(&mut self, ui: &Ui, host: &mut Host, area: Rect, u: f32) {
        let ctx = ui.ctx();
        let p = &ui.painter().with_clip_rect(area.expand(2.));
        let line = Stroke::new((0.2 * u).max(1.), Color32::from_white_alpha(46));
        p.rect_stroke(area, 0., line, StrokeKind::Outside);
        let moves = self.on.page().is_some() && !self.compare;
        // Everything of the screen waits.
        let empty = ui.interact(area, Id::new("atelier-empty"), Sense::click_and_drag());
        if self.compare {
            let tag = Rect::from_min_size(area.min + vec2(u, u), vec2(30. * u, 3. * u));
            bench::tag(p, tag, tr("atelier.before"), 1.3 * u, false, true);
        }
        if !moves {
            self.chosen.clear();
            return;
        }
        if empty.clicked() {
            self.chosen.clear();
        }
        let order = self.all(host);
        let mut all: Vec<_> = order
            .iter()
            .filter_map(|slot| Some((*slot, self.rect(*slot)?.intersect(area))))
            .filter(|(_, rect)| rect.width() > 2. && rect.height() > 2.)
            .collect();
        self.chosen.retain(|slot| order.contains(slot));
        // The largest first, so that what is inside it can be taken.
        all.sort_by(|a, b| b.1.area().total_cmp(&a.1.area()));
        let largest = all.iter().find(|(slot, _)| !slot.pinned());
        if let Some((_, rect)) = largest {
            spot::mark(ctx, "atelier.part", *rect, Form::Upright);
        }
        let held = self.hold.is_some();
        for &(slot, rect) in &all {
            let place = host.now.interface.placement(slot);
            let on = self.chosen.contains(&slot);
            if place.locked && !on {
                continue;
            }
            let id = Id::new(("atelier-part", slot));
            let hit = ui.interact(rect, id, Sense::click_and_drag());
            let still = place.locked || slot.pinned();
            if hit.hovered() && !still {
                ctx.set_cursor_icon(CursorIcon::Move);
            }
            let more = ctx.input(|i| i.modifiers.command);
            if hit.double_clicked() {
                self.take(host, slot, false, true);
            } else if hit.clicked() && (more || !on) || hit.drag_started() && !on {
                self.take(host, slot, more, false);
            }
            if hit.secondary_clicked()
                && let Some(at) = hit.interact_pointer_pos()
            {
                if !on {
                    self.take(host, slot, false, false);
                }
                Menu::open(ctx, Id::new("atelier-part-menu"), at);
            }
            if hit.drag_started()
                && !still
                && let Some(at) = ctx.input(|i| i.pointer.press_origin())
            {
                let sets = &host.now.interface;
                let moved = self.chosen.iter().filter_map(|slot| {
                    let place = sets.placement(*slot);
                    let free = !place.locked && !slot.pinned();
                    free.then_some((*slot, place.offset, self.rect(*slot)?))
                });
                self.hold = Some(Hold::Move(at, moved.collect(), false));
            }
            let over = !on && !held && hit.hovered();
            if !self.full || on || over {
                bench::frame(p, rect, u, on, over);
            }
            if on || over {
                bench::tag(p, rect, parts::name(slot), u, on, over);
            }
        }
        if let [slot] = self.chosen[..]
            && let Some(&(_, rect)) = all.iter().find(|part| part.0 == slot)
            && !host.now.interface.placement(slot).locked
        {
            let hit = bench::knob(ui, Id::new("atelier-size"), rect.max, area, u);
            if hit.drag_started()
                && let Some(at) = ctx.input(|i| i.pointer.press_origin())
            {
                let scale = host.now.interface.placement(slot).scale;
                self.hold = Some(Hold::Size(scale, at));
            }
        }
        self.pull(ctx, host, area, u, &all);
        for (axis, at) in self.lines.into_iter().enumerate() {
            let Some(at) = at else { continue };
            let line = Stroke::new((0.2 * u).max(1.), PINK);
            if axis == 0 {
                p.vline(at, area.y_range(), line);
            } else {
                p.hline(area.x_range(), at, line);
            }
        }
    }

    /// What the hand holds follows it.
    fn pull(&mut self, ctx: &Context, host: &mut Host, area: Rect, u: f32, all: &[(Slot, Rect)]) {
        self.lines = [None; 2];
        let (free, down) = ctx.input(|i| (i.modifiers.alt, i.pointer.primary_down()));
        let at = ctx.pointer_latest_pos().filter(|_| down);
        let (Some(hold), Some(at)) = (&mut self.hold, at) else {
            self.hold = None;
            return;
        };
        let unit = parts::unit(area);
        match hold {
            Hold::Move(from, moved, gone) => {
                *gone |= at.distance(*from) >= 0.4 * u;
                if !*gone {
                    return;
                }
                let mut by = at - *from;
                if self.snap && !free {
                    let bounds = moved.iter().map(|part| part.2);
                    let bounds = bounds.reduce(Rect::union).unwrap_or(area);
                    let near = all.iter().filter(|(slot, _)| {
                        !slot.pinned() && moved.iter().all(|part| part.0 != *slot)
                    });
                    let targets = near.map(|part| part.1).chain([area]);
                    let (more, lines) = crate::snap::snap(bounds.translate(by), targets, 0.45 * u);
                    by += more;
                    self.lines = lines;
                }
                for (slot, start, _) in moved.iter() {
                    let to = [start[0] + by.x / unit, start[1] + by.y / unit];
                    let to = to.map(|v| (v * 10.).round() / 10.);
                    parts::change(&mut host.now.interface, *slot, |place| place.offset = to);
                }
            }
            Hold::Size(start, from) => {
                let [slot] = self.chosen[..] else { return };
                let Some((_, rect)) = all.iter().find(|part| part.0 == slot) else {
                    return;
                };
                let scale = parts::resized(*start, rect.center(), *from, at, free);
                parts::change(&mut host.now.interface, slot, |place| place.scale = scale);
            }
        }
    }

    /// The sets, under the header.
    fn sets(&mut self, ctx: &Context, host: &mut Host, screen: Rect, u: f32) {
        const OWNER: &str = "atelier-set-menu";
        let names: Vec<_> = host.now.interface.names().map(str::to_owned).collect();
        let own = |sets: &InterfaceSettings, name: &str| {
            let mut one = sets.clone();
            one.select(name) && one.editable()
        };
        if self.picker {
            let sets = &host.now.interface;
            let mut rows: Vec<_> = names
                .iter()
                .map(|name| {
                    let own = own(sets, name);
                    Row {
                        icon: if own { drawing::LAYOUT } else { drawing::LOCK },
                        name,
                        note: if own {
                            tr("atelier.yours")
                        } else {
                            preset_note(name)
                        },
                        on: name == sets.name(),
                        new: false,
                    }
                })
                .collect();
            for (icon, name) in [
                (drawing::PLUS, tr("atelier.new")),
                (drawing::FOLDER, tr("atelier.import")),
            ] {
                rows.push(Row {
                    icon,
                    name,
                    note: "",
                    on: false,
                    new: true,
                });
            }
            let head = self.room(screen, u).head;
            let mut ui = Ui::new(
                ctx.clone(),
                Id::new("atelier-sets"),
                egui::UiBuilder::new().max_rect(screen),
            );
            match bench::list(&mut ui, head, u, &rows, tr("atelier.sets_note")) {
                Listed::Nothing => {}
                Listed::Close => self.picker = false,
                Listed::Pick(i) if i < names.len() => {
                    host.now.choose_interface(&names[i]);
                    self.picker = false;
                }
                Listed::Pick(i) => {
                    self.picker = false;
                    if i == names.len() {
                        self.ask = Some(Ask::Name(Naming::New, String::new()));
                    } else {
                        host.now.keep_looks();
                        match transfer::import(&mut host.now.interface) {
                            Ok(true) => host.now.interface.looks().apply(&mut host.now),
                            Ok(false) => {}
                            Err(why) => self.ask = Some(Ask::Failed(why)),
                        }
                    }
                }
                Listed::Menu(i, at) if i < names.len() => {
                    host.now.choose_interface(&names[i]);
                    self.picker = false;
                    Menu::open(ctx, Id::new(OWNER), at);
                }
                Listed::Menu(..) => {}
            }
        }
        let place = egui::UiBuilder::new().max_rect(screen);
        let ui = Ui::new(ctx.clone(), Id::new(OWNER), place);
        let name = host.now.interface.name().to_owned();
        let own = host.now.interface.editable();
        let mut entries = vec![
            Entry::new(tr("atelier.duplicate"), drawing::PLUS),
            Entry::new(tr("atelier.export"), drawing::OUTSIDE),
        ];
        if own {
            entries.push(Entry::new(tr("atelier.rename"), drawing::PENCIL));
            entries.push(Entry::new(tr("atelier.delete"), drawing::TRASH).danger());
        }
        match Menu::titled(&ui, Id::new(OWNER), u, &name, &entries) {
            Some(0) => {
                host.now.keep_looks();
                let free = host.now.interface.free_name(&name);
                host.now.interface.create(&free);
                host.now.keep_looks();
            }
            Some(1) => {
                host.now.keep_looks();
                if let Err(why) = transfer::export(&host.now.interface) {
                    self.ask = Some(Ask::Failed(why));
                }
            }
            Some(2) => self.ask = Some(Ask::Name(Naming::Set, name)),
            Some(_) => self.ask = Some(Ask::Delete),
            None => {}
        }
    }

    /// The right click on a part or on its layer.
    fn menu(&mut self, ctx: &Context, host: &mut Host, u: f32) {
        let owner = Id::new("atelier-part-menu");
        if !Menu::is_open(ctx) || self.chosen.is_empty() {
            return;
        }
        #[derive(Clone, Copy)]
        enum Do {
            Front,
            Back,
            Group,
            Ungroup,
            Lock,
            Hide,
            Reset,
        }
        let sets = &host.now.interface;
        let locked = self.chosen.iter().all(|s| sets.placement(*s).locked);
        let groups = self.groups(host);
        let group = |slot: &Slot| groups.iter().position(|g| g.parts.contains(slot));
        let grouped = self.chosen.iter().find_map(group);
        let pinned = self.chosen.iter().all(|slot| slot.pinned());
        let mut all = vec![];
        if self.stacks() && !pinned {
            all.push((Do::Front, Entry::new(tr("atelier.front"), drawing::UP)));
            all.push((Do::Back, Entry::new(tr("atelier.back"), drawing::DOWN)));
        }
        if self.chosen.len() > 1 && grouped.is_none() {
            all.push((Do::Group, Entry::new(tr("atelier.group"), drawing::GROUP)));
        }
        if grouped.is_some() {
            all.push((
                Do::Ungroup,
                Entry::new(tr("atelier.ungroup"), drawing::GROUP),
            ));
        }
        if !pinned {
            let name = if locked {
                "atelier.unlock"
            } else {
                "atelier.lock"
            };
            all.push((Do::Lock, Entry::new(tr(name), drawing::LOCK)));
        }
        all.push((
            Do::Hide,
            Entry::new(tr("atelier.hide"), drawing::EYE_CLOSED),
        ));
        all.push((
            Do::Reset,
            Entry::new(tr("edit.reset_part"), drawing::RETRY).apart(),
        ));
        let place = egui::UiBuilder::new().max_rect(ctx.screen_rect());
        let ui = Ui::new(ctx.clone(), owner.with("ui"), place);
        let title = match self.chosen[..] {
            [slot] => parts::name(slot).to_owned(),
            _ => count("atelier.elements", self.chosen.len()),
        };
        let entries: Vec<_> = all.iter().map(|(_, entry)| *entry).collect();
        let Some(row) = Menu::titled(&ui, owner, u, &title, &entries) else {
            return;
        };
        match all[row].0 {
            Do::Front => self.stack(host, true),
            Do::Back => self.stack(host, false),
            Do::Group => self.group(host),
            Do::Ungroup => {
                let mut groups = self.groups(host).to_vec();
                if let Some(at) = grouped {
                    groups.remove(at);
                }
                self.set_groups(host, groups);
            }
            Do::Lock => {
                for slot in &self.chosen {
                    parts::change(&mut host.now.interface, *slot, |p| p.locked = !locked);
                }
            }
            Do::Hide => self.hide(host),
            Do::Reset => {
                for slot in &self.chosen {
                    parts::reset(host, self.on, *slot);
                }
            }
        }
    }
    /// In front of the others, or behind them.
    fn stack(&mut self, host: &mut Host, front: bool) {
        let (mut chosen, mut rest): (Vec<_>, Vec<_>) = self
            .all(host)
            .into_iter()
            .partition(|slot| self.chosen.contains(slot));
        self.own(host);
        if front {
            rest.append(&mut chosen);
            host.now.interface.set_order(&rest);
        } else {
            chosen.append(&mut rest);
            host.now.interface.set_order(&chosen);
        }
    }
    fn group(&mut self, host: &mut Host) {
        if self.chosen.len() < 2 {
            return;
        }
        self.own(host);
        let mut groups = self.groups(host).to_vec();
        for group in &mut groups {
            group.parts.retain(|slot| !self.chosen.contains(slot));
        }
        groups.retain(|group| !group.parts.is_empty());
        let name = (1..)
            .map(|n| fill("atelier.group_name", &[("n", &n)]))
            .find(|name| groups.iter().all(|g| g.name != *name));
        groups.push(Group {
            name: name.unwrap_or_default(),
            parts: self.chosen.clone(),
        });
        self.set_groups(host, groups);
    }
    fn hide(&mut self, host: &mut Host) {
        for slot in std::mem::take(&mut self.chosen) {
            parts::hide(host, slot);
        }
    }

    fn question(&mut self, ctx: &Context, host: &mut Host, u: f32, done: &mut Done) {
        let Some(mut ask) = self.ask.take() else {
            return;
        };
        let cancel = (tr("bench.cancel"), Tone::Normal);
        let name = host.now.interface.name().to_owned();
        let title;
        let question = match &mut ask {
            Ask::Leave(_) => Question {
                title: tr("bench.leave"),
                note: tr("bench.leave_note"),
                text: None,
                buttons: &[
                    (tr("bench.save"), Tone::Primary),
                    (tr("bench.discard"), Tone::Danger),
                    cancel,
                ],
            },
            Ask::Name(what, text) => Question {
                title: tr(match what {
                    Naming::New => "atelier.new",
                    Naming::Set => "atelier.rename",
                    Naming::Group(_) => "atelier.rename_group",
                }),
                note: if *what == Naming::New {
                    tr("atelier.new_note")
                } else {
                    ""
                },
                text: Some(text),
                buttons: &[(tr("atelier.ok"), Tone::Primary), cancel],
            },
            Ask::Delete => {
                title = fill("atelier.delete_title", &[("name", &name)]);
                Question {
                    title: &title,
                    note: tr("atelier.delete_note"),
                    text: None,
                    buttons: &[(tr("atelier.delete"), Tone::Danger), cancel],
                }
            }
            Ask::Failed(why) => Question {
                title: tr("atelier.failed"),
                note: why,
                text: None,
                buttons: &[(tr("atelier.ok"), Tone::Primary)],
            },
        };
        let last = question.buttons.len() - 1;
        let chosen = match question.show(ctx, u) {
            Answer::Waits => {
                self.ask = Some(ask);
                return;
            }
            Answer::Cancel => return,
            Answer::Chosen(i) if i == last => return,
            Answer::Chosen(i) => i,
        };
        match ask {
            Ask::Leave(other) => {
                if chosen == 0 {
                    host.now.keep_looks();
                    done.save = true;
                }
                done.leave = true;
                done.other = other;
            }
            Ask::Name(what, text) => self.name(ctx, host, what, &text),
            Ask::Delete => {
                host.now.interface.delete();
                host.now.interface.looks().apply(&mut host.now);
            }
            Ask::Failed(_) => {}
        }
    }
    fn name(&mut self, ctx: &Context, host: &mut Host, what: Naming, text: &str) {
        let sets = &mut host.now.interface;
        let known = match what {
            Naming::New => sets.create(text),
            Naming::Set => text == sets.name() || sets.rename(text),
            Naming::Group(at) => {
                let mut groups = self.groups(host).to_vec();
                if let Some(group) = groups.get_mut(at) {
                    text.trim().clone_into(&mut group.name);
                }
                self.set_groups(host, groups)
            }
        };
        if known {
            host.now.keep_looks();
        } else {
            let until = ctx.input(|i| i.time) + 4.;
            self.said = Some((tr("atelier.taken").to_owned(), until));
            self.ask = Some(Ask::Name(what, text.to_owned()));
        }
    }

    fn notice(&mut self, ctx: &Context, screen: Rect, u: f32) {
        let now = ctx.input(|i| i.time);
        let Some((text, until)) = &self.said else {
            return;
        };
        if now >= *until {
            self.said = None;
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(until - now));
        bench::notice(ctx, screen, u, text);
    }

    pub fn busy(&self, ctx: &Context) -> bool {
        self.ask.is_some() || self.picker || Menu::is_open(ctx) || Select::is_open(ctx)
    }
    /// One press closes one thing.
    fn step_back(&mut self, changed: bool, done: &mut Done) {
        if self.full {
            self.full = false;
        } else if self.library {
            self.library = false;
        } else if !self.chosen.is_empty() {
            self.chosen.clear();
        } else {
            self.leave(changed, done);
        }
    }

    fn keys(&mut self, ctx: &Context, host: &mut Host, changed: bool, done: &mut Done) {
        if self.busy(ctx) || host.typing || ctx.wants_keyboard_input() {
            return;
        }
        let [undo, redo] = bench::history_keys(ctx);
        if undo {
            self.history.undo(&mut host.now);
        }
        if redo {
            self.history.redo(&mut host.now);
        }
        let once = |modifiers, key| ctx.input_mut(|i| i.consume_key(modifiers, key));
        for (i, modifiers, key) in [
            (0, Modifiers::NONE, Key::F2),
            (1, Modifiers::NONE, Key::F3),
            (2, Modifiers::COMMAND, Key::S),
            (4, Modifiers::NONE, Key::F4),
            (5, Modifiers::NONE, Key::F5),
        ] {
            let can = match i {
                1 => changed || self.compare,
                2 => changed,
                _ => true,
            };
            if once(modifiers, key) && can {
                self.act(i, host, done);
            }
        }
        if shortcuts::consume(ctx, shortcuts::Command::EditInterface) {
            self.leave(changed, done);
        }
        self.part_keys(ctx, host);
    }

    /// What the keys do to the parts.
    fn part_keys(&mut self, ctx: &Context, host: &mut Host) {
        let once = |modifiers, key| ctx.input_mut(|i| i.consume_key(modifiers, key));
        if once(Modifiers::COMMAND, Key::A) {
            let sets = &host.now.interface;
            let free = |slot: &Slot| {
                !slot.pinned() && !sets.placement(*slot).locked && self.rect(*slot).is_some()
            };
            let all = self.all(host).into_iter().filter(free).collect();
            self.chosen = all;
        }
        if once(Modifiers::COMMAND, Key::G) {
            self.group(host);
        }
        if self.chosen.is_empty() || ctx.memory(|m| m.focused()).is_some() {
            return;
        }
        if once(Modifiers::NONE, Key::Delete) {
            return self.hide(host);
        }
        let by = parts::arrows(ctx, 2., 20.);
        if by != egui::Vec2::ZERO {
            for slot in self.chosen.iter().filter(|slot| !slot.pinned()) {
                parts::change(&mut host.now.interface, *slot, |place| {
                    if !place.locked {
                        place.offset = [place.offset[0] + by.x, place.offset[1] + by.y];
                    }
                });
            }
        }
    }

    /// Back to what was behind the workshop.
    pub fn end(&mut self, host: &mut Host) {
        host.go = self.from.take();
        host.pane = Pane::None;
        *self = Self::default();
    }
}

/// Everything but the scene.
fn around(ui: &Ui, screen: Rect, area: Rect) {
    let p = ui.painter();
    for rect in [
        screen.with_max_y(area.top()),
        screen.with_min_y(area.bottom()),
        Rect::from_min_max(pos2(screen.left(), area.top()), area.left_bottom()),
        Rect::from_min_max(area.right_top(), pos2(screen.right(), area.bottom())),
    ] {
        p.rect_filled(rect, 0., bench::DARK);
    }
}
fn preset_note(name: &str) -> &'static str {
    tr(match name {
        "Lazer" => "atelier.lazer",
        "Stable" => "atelier.stable",
        _ => "atelier.ritsu",
    })
}
/// The percent that a slider shows, kept in the limits of a placement.
fn scales() -> (f64, f64) {
    let scales = Placement::SCALES;
    (f64::from(*scales.start()), f64::from(*scales.end()))
}
