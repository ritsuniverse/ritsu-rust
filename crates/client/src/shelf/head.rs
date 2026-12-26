//! Above the lines: what the list is, what can be done with it, and its search.
use super::*;
use drawing::Drawing;
use egui::{
    Align2, Sense,
    text::{CCursor, CCursorRange},
    text_edit::TextEditState,
};
use menus::Subject;
use ritsu_framework::ui::{
    Label, Panel, Region,
    cue::{self, Cue},
    kit::{self, Button, Field, Kind},
    motion, press, press_with,
};

pub(super) const NAME_LIMIT: usize = 80;
const RULE_LIMIT: usize = 1024;
const DANGER: Color32 = Color32::from_rgb(255, 125, 140);

/// A line of controls that goes on below when it is full.
pub(super) struct Flow {
    area: Rect,
    x: f32,
    pub y: f32,
    height: f32,
    gap: f32,
}
impl Flow {
    pub fn new(area: Rect, height: f32, gap: f32) -> Self {
        Self {
            area,
            x: area.left(),
            y: area.top(),
            height,
            gap,
        }
    }
    pub fn next(&mut self, width: f32) -> Rect {
        if self.x > self.area.left() && self.x + width > self.area.right() + 0.5 {
            self.x = self.area.left();
            self.y += self.height + 0.8 * self.gap;
        }
        let rect = Rect::from_min_size(pos2(self.x, self.y), vec2(width, self.height));
        self.x = rect.right() + self.gap;
        rect
    }
    /// Against the right side, on this line or the next one.
    pub fn last(&mut self, width: f32) -> Rect {
        let rect = self.next(width);
        rect.translate(vec2((self.area.right() - rect.right()).max(0.), 0.))
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }
}

/// A small switch and its name, from the left. `width` says the room it needs.
pub(super) fn toggle(ui: &Ui, id: Id, rect: Rect, u: f32, name: &str, tip: &str, on: &mut bool) {
    let shape = Panel::new(SURFACE).rounded(0.6 * u);
    let hit = press(ui, id, &shape, rect.expand2(vec2(0.4 * u, 0.)));
    if hit.clicked {
        *on ^= true;
        cue::play(ui.ctx(), if *on { Cue::On } else { Cue::Off });
    }
    let lit = motion::toggle(ui.ctx(), id.with("on"), *on, 0.15);
    let track = Rect::from_min_size(
        pos2(rect.left(), rect.center().y - 0.75 * u),
        vec2(3., 1.5) * u,
    );
    let p = ui.painter();
    Panel::new(PINK.gamma_multiply(lit))
        .rounded(0.75 * u)
        .border(0.25 * u, PINK)
        .paint(p, Region::new(track));
    let ink = SECONDARY.lerp_to_gamma(TEXT, hit.hover);
    let at = pos2(track.right() + 0.7 * u, rect.center().y);
    let name = queue::line(p, at, rect.right() + u, Label::new(1.5 * u, ink), name);
    hit.ring(p, shape, rect.with_max_x(name + 0.4 * u), u);
    kit::tip(ui, &hit, u, tip);
}
pub(super) fn toggle_width(ctx: &Context, u: f32, name: &str) -> f32 {
    3.7 * u + Label::new(1.5 * u, TEXT).measure(ctx, name).x + 0.4 * u
}

/// The name of a list of choices, as wide as its longest one.
pub(super) fn select_width(ctx: &Context, u: f32, options: &[&str]) -> f32 {
    let label = Label::new(1.6 * u, TEXT);
    let widths = options.iter().map(|name| label.measure(ctx, name).x);
    widths.fold(0., f32::max) + 5.4 * u
}

/// Selects all of a field that has just opened.
pub(super) fn take_all(ctx: &Context, id: Id, text: &str) {
    ctx.memory_mut(|m| m.request_focus(id));
    let mut state = TextEditState::load(ctx, id).unwrap_or_default();
    let end = CCursor::new(text.chars().count());
    let range = CCursorRange::two(CCursor::new(0), end);
    state.cursor.set_char_range(Some(range));
    state.store(ctx, id);
}

impl Shelf {
    /// Returns where the lines start.
    pub(super) fn head(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        u: f32,
        facts: &Facts<'_>,
    ) -> (f32, Option<Ask>) {
        let bar = Rect::from_min_size(
            area.min + vec2(0.5 * u, 0.),
            vec2(area.width() - u, 4.8 * u),
        );
        let mut ask = self.title(ui, bar, u, facts);
        let mut y = bar.bottom() + 0.9 * u;
        if !self.get() {
            let line = Rect::from_min_size(
                pos2(area.left() + 0.4 * u, y),
                vec2(area.width() - 0.8 * u, 3.2 * u),
            );
            ask = self.deeds_line(ui, line, u, facts).or(ask);
            y = line.bottom() + 0.8 * u;
        }
        if self.rule.is_some() {
            let line = area.with_min_y(y).with_max_y(y + 4. * u);
            ask = self
                .rule_line(ui, line.shrink2(vec2(0.3 * u, 0.)), u, facts)
                .or(ask);
            y = line.bottom() + 0.9 * u;
        }
        let line = area.with_min_y(y).with_max_y(y + 4. * u);
        y = self.search_line(ui, line.shrink2(vec2(0.3 * u, 0.)), u, facts, &mut ask) + 0.9 * u;
        if self.get() {
            let line = area.with_min_y(y).shrink2(vec2(0.3 * u, 0.));
            y = self.filters(ui, line, u, facts) + 0.9 * u;
        }
        (y, ask)
    }

    fn title(&mut self, ui: &mut Ui, bar: Rect, u: f32, facts: &Facts<'_>) -> Option<Ask> {
        let shape = Panel::new(RAISED).rounded(0.7 * u).slanted();
        let shown = song_select::modern::draw::slanted(bar);
        let node = self.node().and_then(|id| facts.node(id));
        let id = Id::new("library-title");
        let hit = press_with(ui, id, &shape, shown, Sense::click());
        cue::voice(ui.ctx(), id, cue::Voice(None, None));
        shape.paint(ui.painter(), Region::new(shown));
        let y = bar.center().y;
        let (icon, name) = match (node, self.get()) {
            (_, true) => (drawing::DOWNLOAD, tr("bar.get")),
            (None, _) => (drawing::LIST, tr("lib.installed")),
            (Some(node), _) => (
                match (&node.query, node.parent) {
                    (Some(_), _) => drawing::SMART,
                    (_, Some(_)) => drawing::FOLDER,
                    _ => drawing::NOTE,
                },
                node.name.as_str(),
            ),
        };
        let p = ui.painter().clone();
        icon.paint(&p, pos2(bar.left() + 3. * u, y), 2. * u, PINK, 0.);
        let mut x = bar.left() + 5. * u;
        let right = bar.right() - 2. * u;
        if let Some(parent) = node.and_then(|n| n.parent).and_then(|id| facts.node(id)) {
            let label = Label::new(1.65 * u, SECONDARY);
            let crumb = format!("{} › ", facts.path(parent));
            x = queue::line(&p, pos2(x, y), x + 0.35 * (right - x), label, &crumb) + 0.4 * u;
        }
        let naming = self
            .naming
            .as_ref()
            .is_some_and(|n| Some(n.node) == self.node());
        if let Some(node) = node.filter(|_| naming) {
            let field = Rect::from_min_size(
                pos2(x, y - 1.7 * u),
                vec2((32. * u).min(right - x), 3.4 * u),
            );
            return self.name_field(ui, field, u, &node.name, node.id);
        }
        let label = Label::new(2.1 * u, TEXT).weight(800);
        x = queue::line(&p, pos2(x, y), x + 0.6 * (right - x), label, name) + 1.6 * u;
        let info = Label::new(1.5 * u, SECONDARY);
        if self.get() {
            let health = self.shop.health;
            for (name, there) in [("Torii", health.torii), ("hinai", health.hinai)] {
                let color = match there {
                    Some(true) => Color32::from_rgb(111, 220, 140),
                    Some(false) => DANGER,
                    None => SECONDARY.gamma_multiply(0.5),
                };
                p.circle_filled(pos2(x + 0.45 * u, y), 0.45 * u, color);
                x = queue::line(&p, pos2(x + 1.5 * u, y), right, info, name) + 1.4 * u;
            }
            return None;
        }
        let count = match node {
            Some(node) => count(
                "lib.difficulties",
                self.counts.get(&node.id).copied().unwrap_or(0),
            ),
            None => count("lib.beatmaps", self.sets.list.len()),
        };
        let more = match node {
            Some(node) => {
                let rows = node.maps.iter().filter(|row| self.sets.of(**row).is_some());
                let length = rows.map(|row| facts.maps[*row].duration_ms).sum::<f64>();
                let mut text = if length > 0. {
                    format!(" · {}", lasting(length))
                } else {
                    String::new()
                };
                if let Some(rule) = &node.query {
                    text += &format!(" · {rule}");
                }
                text
            }
            None if facts.linked => format!(" · {}", tr("lib.linked")),
            None => String::new(),
        };
        queue::line(&p, pos2(x, y), right, info, &format!("{count}{more}"));
        if let Some(node) = node {
            if hit.response.double_clicked() {
                self.rename(node.id);
            }
            if hit.secondary {
                let at = ui.input(|i| i.pointer.latest_pos());
                self.ask(ui.ctx(), Subject::Node(node.id), at.unwrap_or(bar.min));
            }
            hit.ring(&p, shape, shown, u);
            kit::tip(ui, &hit, u, tr("lib.rename_tip"));
        }
        None
    }

    fn name_field(&mut self, ui: &mut Ui, rect: Rect, u: f32, old: &str, node: u64) -> Option<Ask> {
        let mut naming = self.naming.take()?;
        let id = Id::new("library-name");
        let first = std::mem::take(&mut naming.fresh);
        if first {
            naming.text = old.to_owned();
            take_all(ui.ctx(), id, old);
        }
        let edit = Field::new(tr("lib.name"))
            .size(1.9)
            .fill(FIELD)
            .most(NAME_LIMIT)
            .show(ui, id, rect, u, &mut naming.text);
        if first || edit.has_focus() {
            self.naming = Some(naming);
            return None;
        }
        // Escape leaves it as it was, anything else keeps what was typed.
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            return None;
        }
        let name = naming.text.trim();
        (!name.is_empty() && name != old)
            .then(|| Ask::Edit(Edit::Rename(node, name.to_owned()), String::new()))
    }

    fn deeds_line(&mut self, ui: &Ui, line: Rect, u: f32, facts: &Facts<'_>) -> Option<Ask> {
        let node = self.node().and_then(|id| facts.node(id));
        let mut x = line.left();
        let mut ask = None;
        let mut next = |name: &str, icon: Drawing, ink: Color32, tip: &str| {
            let (hit, right) = deed(
                ui,
                Id::new(("library-act", name)),
                pos2(x, line.center().y),
                u,
                icon,
                name,
                ink,
                tip,
            );
            x = right + 0.4 * u;
            hit
        };
        let Some(node) = node else {
            if !self.list.is_empty() && next(tr("select.random"), drawing::SHUFFLE, SECONDARY, "") {
                let pick = ui.input(|i| (i.time * 1e6) as usize) % self.list.len();
                self.shut = false;
                self.pick(self.list[pick], Pick::Only);
                self.reveal = Some(true);
            }
            if facts.undo && next(tr("lib.undo"), drawing::UNDO, SECONDARY, "Ctrl+Z") {
                ask = Some(Ask::Edit(Edit::Undo, tr("lib.said_undone").into()));
            }
            return ask;
        };
        if let Some(rule) = &node.query {
            if next(tr("lib.edit_rule"), drawing::SEARCH, PINK, "") {
                self.rule = Some(Naming {
                    node: node.id,
                    text: rule.clone(),
                    fresh: true,
                });
            }
        } else {
            let name = if node.parent.is_some() {
                tr("lib.new_subfolder")
            } else {
                tr("lib.new_folder")
            };
            if next(name, drawing::FOLDER, PINK, "") {
                ask = Some(self.new_folder(facts, Some(node.id)));
            }
        }
        if !self.list.is_empty()
            && next(
                tr("lib.add_queue"),
                drawing::QUEUE,
                SECONDARY,
                tr("lib.queue_all"),
            )
        {
            ask = Some(Ask::Queue(self.played(&self.list)));
        }
        if facts.undo && next(tr("lib.undo"), drawing::UNDO, SECONDARY, "Ctrl+Z") {
            ask = Some(Ask::Edit(Edit::Undo, tr("lib.said_undone").into()));
        }
        let name = tr("lib.delete");
        let width = deed_width(ui.ctx(), u, name);
        let start = pos2((line.right() - width).max(x), line.center().y);
        let id = Id::new("library-delete");
        let (hit, _) = deed(ui, id, start, u, drawing::TRASH, name, DANGER, "");
        if hit {
            ask = self
                .delete(ui.ctx(), facts, node, start + vec2(0., 1.8 * u))
                .or(ask);
        }
        ask
    }

    /// At once, or after a choice when a folder holds something.
    pub(super) fn delete(
        &mut self,
        ctx: &Context,
        facts: &Facts<'_>,
        node: &Row,
        at: Pos2,
    ) -> Option<Ask> {
        let holds = facts.nodes.iter().any(|row| row.parent == Some(node.id));
        if node.parent.is_some() && (holds || !node.own.is_empty()) {
            self.ask(ctx, Subject::Delete(node.id), at);
            return None;
        }
        let said = if node.parent.is_some() {
            tr("lib.said_folder").to_owned()
        } else {
            fill("lib.said_deleted", &[("name", &node.name)])
        };
        self.leave(facts, node);
        Some(Ask::Edit(Edit::Delete(node.id), said))
    }
    /// What holds this one shows instead.
    pub(super) fn leave(&mut self, facts: &Facts<'_>, node: &Row) {
        if self
            .node()
            .is_some_and(|id| items::inside(facts.nodes, id, node.id))
        {
            self.go(node.parent.map_or(Place::Installed, Place::Node));
        }
    }

    /// The search that fills a smart collection.
    fn rule_line(&mut self, ui: &mut Ui, line: Rect, u: f32, facts: &Facts<'_>) -> Option<Ask> {
        let mut rule = self.rule.take()?;
        let id = Id::new("library-rule");
        if std::mem::take(&mut rule.fresh) {
            take_all(ui.ctx(), id, &rule.text);
        }
        let ctx = ui.ctx().clone();
        let save = tr("lib.save");
        let width = Label::new(1.7 * u, TEXT).bold().measure(&ctx, save).x + 4. * u;
        let cross = pos2(line.right() - 1.5 * u, line.center().y);
        let button = Rect::from_min_max(
            pos2(cross.x - 2. * u - width, line.top()),
            pos2(cross.x - 2. * u, line.bottom()),
        );
        let mut right = button.left() - 0.8 * u;
        if !facts.saved.is_empty() {
            let at = pos2(right - 1.5 * u, line.center().y);
            let tip = tr("lib.saved_searches");
            let hit = queue::icon(
                ui,
                Id::new("library-saved"),
                at,
                u,
                drawing::BOOK,
                SECONDARY,
                tip,
            );
            if hit.clicked {
                self.ask(&ctx, Subject::Searches, at + vec2(0., 2. * u));
            }
            right -= 3.6 * u;
        }
        let field = line.with_max_x(right);
        let edit = Field::new(tr("lib.rule_hint"))
            .fill(FIELD)
            .most(RULE_LIMIT)
            .show(ui, id, field, u, &mut rule.text);
        let entered = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        let ready = !rule.text.trim().is_empty();
        let hit = Button::new(save, Kind::Primary).enabled(ready);
        let clicked = hit
            .show(ui, Id::new("library-rule-save"), button, u)
            .clicked;
        let tip = tr("lib.cancel");
        let id = Id::new("library-rule-no");
        let left = queue::icon(ui, id, cross, u, drawing::CROSS, SECONDARY, tip).clicked;
        if ready && (entered || clicked) {
            let query = rule.text.trim().to_owned();
            return Some(match rule.node {
                0 => {
                    self.christen = true;
                    let name = items::free_name(facts.nodes, None, tr("lib.new_smart_name"));
                    Ask::Edit(Edit::CreateSmart { name, query }, String::new())
                }
                node => Ask::Edit(Edit::SetQuery(node, query), String::new()),
            });
        }
        if !left {
            self.rule = Some(rule);
        }
        None
    }

    fn search_line(
        &mut self,
        ui: &mut Ui,
        line: Rect,
        u: f32,
        facts: &Facts<'_>,
        ask: &mut Option<Ask>,
    ) -> f32 {
        let ctx = ui.ctx().clone();
        let get = self.get();
        let names: Vec<&str> = if get {
            get::sorts()
        } else {
            Sort::ALL.map(sort_name).into()
        };
        let wide = select_width(&ctx, u, &names);
        let sort = tr("lib.sort");
        let sort_width = Label::new(1.5 * u, TEXT).bold().measure(&ctx, sort).x + 2.2 * u;
        // From the right: the options, the order, then what is left to type in.
        let node = self.node().and_then(|id| facts.node(id));
        let node = node.filter(|node| node.query.is_none());
        let root = node.and_then(|node| items::root(facts.nodes, node.id));
        let holds = |id: u64| facts.nodes.iter().any(|row| row.parent == Some(id));
        let deep = node.is_some_and(|node| node.parent.is_some() && holds(node.id));
        let single = root.is_some_and(|root| holds(root.id));
        let sources = [Source::Auto, Source::Torii, Source::Hinai];
        let source_names = sources.map(catalogue_name);
        let source_wide = select_width(&ctx, u, &source_names);
        let source_label = Label::new(1.5 * u, SECONDARY);
        let source_text = tr("get.catalogue");
        let mut options = 0.;
        if get {
            options += source_label.measure(&ctx, source_text).x + source_wide + 2.4 * u;
        }
        for (on, name) in [(deep, tr("lib.deep")), (single, tr("lib.single"))] {
            if on {
                options += toggle_width(&ctx, u, name) + 1.4 * u;
            }
        }
        let fixed = sort_width + wide + 2.2 * u;
        // On two lines when the field would be too short.
        let two = line.width() - fixed - options < 24. * u;
        let field_right = line.right() - fixed - if two { 0. } else { options };
        let field = line.with_max_x(field_right - 0.2 * u);
        self.search_field(ui, field, u);

        let y = line.center().y;
        let place = Rect::from_min_size(
            pos2(field.right() + 1.4 * u, line.top()),
            vec2(sort_width, line.height()),
        );
        let reverse = if get {
            !self.shop.query.ascending
        } else {
            self.reverse
        };
        let shape = Panel::new(SURFACE).rounded(0.6 * u);
        let hit = press(
            ui,
            Id::new("library-order"),
            &shape,
            place.expand2(vec2(0.4 * u, 0.)),
        );
        let ink = LILAC.lerp_to_gamma(TEXT, 0.5 * hit.hover);
        let p = ui.painter();
        let end = queue::line(
            p,
            pos2(place.left(), y),
            line.right(),
            Label::new(1.5 * u, ink).bold(),
            sort,
        );
        let arrow = if reverse { drawing::DOWN } else { drawing::UP };
        arrow.paint(p, pos2(end + 1.3 * u, y), 1.5 * u, ink, 0.);
        hit.ring(p, shape, place, u);
        kit::tip(ui, &hit, u, tr("lib.reverse"));
        if hit.clicked {
            if get {
                self.shop.query.ascending ^= true;
            } else {
                self.reverse ^= true;
            }
        }
        let rect = Rect::from_min_size(
            pos2(place.right() + 0.8 * u, line.top()),
            vec2(wide, line.height()),
        );
        let select = Select::new(&names).fill(RAISED);
        let id = Id::new("library-sort");
        if get {
            let query = &mut self.shop.query;
            let sorts = ritsu_contracts::catalogue::SORTS;
            let mut at = sorts.iter().position(|s| *s == query.sort).unwrap_or(0);
            if select.show(ui, id, rect, u, &mut at) {
                query.sort = sorts[at];
                // Names go from A to Z, everything else from the most.
                query.ascending = matches!(query.sort, "title" | "artist");
            }
        } else {
            let mut at = Sort::ALL.iter().position(|s| *s == self.sort).unwrap_or(0);
            if select.show(ui, id, rect, u, &mut at) {
                self.sort = Sort::ALL[at];
            }
        }
        let mut rest = if two {
            let below = line.translate(vec2(0., line.height() + 0.8 * u));
            Flow::new(below, line.height(), 1.4 * u)
        } else {
            let start = line.with_min_x(rect.right() + 1.4 * u);
            Flow::new(start.with_max_x(line.right() + u), line.height(), 1.4 * u)
        };
        if get {
            let width = source_label.measure(&ctx, source_text).x;
            let place = rest.next(width);
            source_label.at(
                ui.painter(),
                place.left_center(),
                Align2::LEFT_CENTER,
                source_text,
            );
            let rect = rest.next(source_wide);
            let query = &mut self.shop.query;
            let mut at = sources.iter().position(|s| *s == query.source).unwrap_or(0);
            let select = Select::new(&source_names).fill(RAISED);
            if select.show(ui, Id::new("library-source"), rect, u, &mut at) {
                query.source = sources[at];
            }
        }
        if deep {
            let name = tr("lib.deep");
            let rect = rest.next(toggle_width(&ctx, u, name));
            toggle(
                ui,
                Id::new("library-deep"),
                rect,
                u,
                name,
                "",
                &mut self.deep,
            );
        }
        if let (Some(node), true) = (node, single) {
            let name = tr("lib.single");
            let rect = rest.next(toggle_width(&ctx, u, name));
            let mut on = node.single;
            toggle(
                ui,
                Id::new("library-single"),
                rect,
                u,
                name,
                tr("lib.single_tip"),
                &mut on,
            );
            if on != node.single {
                *ask = Some(Ask::Edit(Edit::Single(node.id, on), String::new()));
            }
        }
        if two && options > 0. {
            rest.bottom()
        } else {
            line.bottom()
        }
    }

    fn search_field(&mut self, ui: &mut Ui, rect: Rect, u: f32) {
        let id = Id::new("library-search");
        let get = self.get();
        spot::mark(
            ui.ctx(),
            if get { "get.search" } else { "library.search" },
            rect,
            Form::Upright,
        );
        let hint = match self.place {
            Place::Get => tr("get.search"),
            Place::Node(_) => tr("lib.find"),
            Place::Installed => tr("lib.search"),
        };
        if std::mem::take(&mut self.focus) {
            ui.memory_mut(|m| m.request_focus(id));
        }
        let shape = Panel::new(FIELD).rounded(0.8 * u);
        shape.paint(ui.painter(), Region::new(rect));
        drawing::SEARCH.paint(
            ui.painter(),
            super::left(rect, 2.1 * u),
            1.8 * u,
            SECONDARY,
            0.,
        );
        let mut text = if get {
            self.shop.query.text.clone()
        } else {
            self.text.clone()
        };
        let mut right = rect.right() - 1.2 * u;
        if !text.is_empty() {
            let at = pos2(rect.right() - 1.9 * u, rect.center().y);
            let tip = tr("lib.clear");
            let id = Id::new("library-search-clear");
            if queue::icon(ui, id, at, u, drawing::CROSS, SECONDARY, tip).clicked {
                text.clear();
                self.shop.hurry();
            }
            right = at.x - 1.9 * u;
            if !get || !self.shop.loading() && self.shop.error.is_none() {
                let mut label = count("lib.results", self.list.len());
                if get && self.shop.can_go_on() {
                    label.push('+');
                }
                let small = Label::new(1.4 * u, SECONDARY);
                let at = pos2(right, rect.center().y);
                right = small
                    .at(ui.painter(), at, Align2::RIGHT_CENTER, &label)
                    .left()
                    - u;
            }
        }
        let inner = Rect::from_min_max(
            pos2(rect.left() + 4. * u, rect.top()),
            pos2(right, rect.bottom()),
        );
        let edit = Field::new(hint)
            .size(1.6)
            .bare()
            .show(ui, id, inner, u, &mut text);
        if edit.has_focus() {
            shape
                .ring(0.2 * u, LILAC)
                .paint(ui.painter(), Region::new(rect));
            // On to the list without the mouse.
            if ui.input_mut(|i| {
                i.consume_key(Modifiers::NONE, Key::ArrowDown)
                    || i.consume_key(Modifiers::NONE, Key::Tab)
            }) {
                ui.memory_mut(|m| m.surrender_focus(id));
            }
        }
        let now = ui.input(|i| i.time);
        if get {
            self.shop.type_text(&text, now);
            if edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                self.shop.hurry();
            }
        } else {
            self.text = text;
        }
    }
}

fn sort_name(sort: Sort) -> &'static str {
    match sort {
        Sort::Title => tr("lib.by_title"),
        Sort::Artist => tr("lib.by_artist"),
        Sort::Difficulty => tr("lib.by_difficulty"),
        Sort::Length => tr("lib.by_length"),
        Sort::Bpm => "BPM",
        Sort::Added => tr("lib.by_added"),
        Sort::Status => tr("lib.by_status"),
    }
}

/// How long it takes to play them all.
pub(super) fn lasting(ms: f64) -> String {
    let minutes = (ms / 60_000.).round() as u64;
    if minutes < 60 {
        format!("{minutes} min")
    } else {
        format!("{} h {:02}", minutes / 60, minutes % 60)
    }
}

fn deed_width(ctx: &Context, u: f32, name: &str) -> f32 {
    Label::new(1.55 * u, TEXT).bold().measure(ctx, name).x + 4.7 * u
}
/// A word that acts, from its left side. Whether it was clicked, and its right.
#[allow(clippy::too_many_arguments)]
fn deed(
    ui: &Ui,
    id: Id,
    at: Pos2,
    u: f32,
    icon: Drawing,
    name: &str,
    ink: Color32,
    tip: &str,
) -> (bool, f32) {
    let width = deed_width(ui.ctx(), u, name);
    let rect = Rect::from_min_size(at - vec2(0., 1.6 * u), vec2(width, 3.2 * u));
    let shape = Panel::new(RAISED).rounded(0.7 * u);
    let hit = press(ui, id, &shape, rect);
    let p = ui.painter();
    Panel::new(RAISED.gamma_multiply(hit.hover))
        .rounded(0.7 * u)
        .paint(p, Region::new(rect));
    let ink = if ink == SECONDARY {
        ink.lerp_to_gamma(TEXT, hit.hover)
    } else {
        ink
    };
    icon.paint(p, super::left(rect, 1.95 * u), 1.7 * u, ink, 0.);
    let label = Label::new(1.55 * u, ink).bold();
    label.at(p, super::left(rect, 3.6 * u), Align2::LEFT_CENTER, name);
    hit.ring(p, shape, rect, u);
    kit::tip(ui, &hit, u, tip);
    (hit.clicked, rect.right())
}
