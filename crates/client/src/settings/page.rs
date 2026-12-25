//! The page: every category one under the other, their list on the left, and
//! the search above.
use super::{
    Host, Pane, Seen, find, row,
    tree::{self, Category, Item, Part},
};
use crate::{finder::fold, theme::*};
use egui::{Align2, Color32, Event, Id, Key, Modifiers, Rect, Sense, Ui, UiBuilder, pos2, vec2};
use ritsu_framework::ui::spot::{self, Form};
use ritsu_framework::ui::{
    Label, Panel, Region,
    cue::{self, Cue, Voice},
    drawing::{self, Drawing},
    escape, keyboard,
    kit::{self, Button, Field, Kind as Tone, Scroll, Select},
    motion, press_with,
};
use ritsu_lang::{count, fill, tr};
use std::collections::HashSet;

/// In units, like every measure here.
const LEFT: f32 = 2.8;
const RIGHT: f32 = 3.6;
const GAP: f32 = 0.6;
const INDENT: f32 = 1.8;
const CATEGORY: f32 = 4.;
const PART: f32 = 4.3;
/// The title of a part that opens.
const FOLD: f32 = 5.;
/// Drawn beyond the view, so Tab finds the next setting past a long text and
/// a title.
const BEYOND: f32 = 48.;
/// Seconds a setting stays lit once the search opened it.
const LIT: f64 = 1.3;
pub(super) const DANGER: Color32 = Color32::from_rgb(255, 128, 149);

/// Where to go.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum To {
    Category(&'static str),
    Part(&'static str, &'static str),
    Item(&'static str),
}

type Place = (&'static str, &'static str);

enum What {
    Category(&'static Category),
    Part(&'static Category, &'static Part, bool),
    Item(&'static Item, row::Shape),
    Nothing,
    Foot,
}
struct Line {
    what: What,
    top: f32,
    height: f32,
}

#[derive(Default)]
pub(super) struct Page {
    pub search: String,
    /// The search as it was looked for, its words, and what they found.
    asked: String,
    words: Vec<String>,
    found: HashSet<&'static str>,
    index: find::Index,
    /// Only what is not as usual.
    changed: bool,
    /// Asks before everything goes back to usual.
    sure: bool,
    to: Option<To>,
    lit: Option<(&'static str, f64)>,
    /// The part in view.
    at: Place,
    /// Where it was asked to go, until the player scrolls: a short part at
    /// the top does not fill the view.
    led: Option<(f32, Place)>,
    /// The part of the screens that is open, and since when.
    unfolded: Option<(&'static str, f64)>,
    /// The part that was just opened or closed, and where its title was: it
    /// stays under the pointer.
    kept: Option<(&'static str, f32)>,
    /// The setting that has the pointer or the keyboard.
    over: Option<Seen>,
    focused: Option<Id>,
    begin: bool,
}

fn search_id() -> Id {
    Id::new("settings-search")
}
fn scroll_id() -> Id {
    Id::new("settings-scroll")
}

impl Page {
    pub fn open(&mut self) {
        self.search.clear();
        self.changed = false;
        self.sure = false;
        self.to = None;
        self.lit = None;
        self.over = None;
        self.unfolded = None;
        self.kept = None;
        self.begin = true;
    }
    pub fn go(&mut self, to: To) {
        self.search.clear();
        self.changed = false;
        self.to = Some(to);
    }
    /// The same by the names of a row of the search.
    pub fn go_to(&mut self, page: &str, key: &str) {
        for (category, part, item) in tree::items() {
            if category.id == page && item.key == key {
                return self.go(To::Item(item.key));
            }
            if category.id == page && part.id == key {
                return self.go(To::Part(category.id, part.id));
            }
        }
    }
    /// Whether the setting in hand shows on the screen behind.
    pub fn sees(&self, host: &Host) -> bool {
        host.pane == Pane::Interface || self.over.is_some() && self.over == host.behind
    }
    #[cfg(test)]
    pub fn place(&self) -> (&'static str, &'static str) {
        self.at
    }
    /// Whether this part opens and closes, and whether it is open.
    fn fold(&self, category: &Category, part: &Part) -> Option<bool> {
        let folds = folds(category, part) && !self.filters();
        folds.then(|| self.unfolded.is_some_and(|(id, _)| id == part.id))
    }
    fn unfold(&mut self, part: &'static str, now: f64) {
        if self.unfolded.is_none_or(|(id, _)| id != part) {
            self.unfolded = Some((part, now));
        }
    }
    fn filters(&self) -> bool {
        self.changed || !self.words.is_empty()
    }

    fn look_up(&mut self) {
        if self.asked == self.search {
            return;
        }
        self.asked.clone_from(&self.search);
        let words = fold(&self.search);
        self.words = words.split_whitespace().map(str::to_owned).collect();
        self.found = if self.words.is_empty() {
            HashSet::new()
        } else {
            self.index.find(&self.words)
        };
    }

    /// Whether it shows, and whether that is only because of the search.
    fn shows(&self, host: &Host, item: &Item) -> Option<bool> {
        if !(item.there)(host) {
            return None;
        }
        let applies = item.applies(host);
        if self.changed && !item.changed(host) {
            return None;
        }
        if self.words.is_empty() {
            return applies.then_some(false);
        }
        self.found.contains(item.key).then_some(!applies)
    }

    /// Everything that shows, with its place from the top of the page.
    fn lines(&self, host: &Host, ctx: &egui::Context) -> Vec<Line> {
        let mut lines = vec![];
        let mut y = 0.;
        let mut push = |what, before: f32, height: f32| {
            y += before;
            let line = Line {
                what,
                top: y,
                height,
            };
            y += height;
            line
        };
        for category in tree::ALL {
            let mut titled = false;
            for part in category.parts {
                let items = part.items.iter();
                let mut items = items
                    .filter_map(|item| self.shows(host, item).map(|alone| (item, alone)))
                    .peekable();
                if items.peek().is_none() {
                    continue;
                }
                if !titled {
                    titled = true;
                    let before = if lines.is_empty() { 0. } else { 3. };
                    lines.push(push(What::Category(category), before, CATEGORY));
                }
                let changed = part.items.iter().any(|item| item.changed(host));
                let fold = self.fold(category, part);
                let height = if fold.is_some() { FOLD } else { PART };
                lines.push(push(What::Part(category, part, changed), 0., height));
                if fold.is_some() {
                    push(What::Nothing, 0., GAP);
                }
                if fold == Some(false) {
                    continue;
                }
                for (item, alone) in items {
                    let width = PANE_WIDTH - indent(item);
                    let shape = row::shape(host, ctx, item, width, alone);
                    let height = shape.height;
                    if height > 0. {
                        lines.push(push(What::Item(item, shape), 0., height));
                        // The gap belongs to what follows.
                        push(What::Nothing, 0., GAP);
                    }
                }
            }
        }
        if lines.is_empty() {
            lines.push(push(What::Nothing, 0., 12.));
        } else if !self.filters() {
            lines.push(push(What::Foot, 2.4, 5.));
        }
        lines
    }

    pub fn show(
        &mut self,
        host: &mut Host,
        ui: &mut Ui,
        rect: Rect,
        u: f32,
        error: Option<&str>,
        first: bool,
    ) {
        // Behind the keys or the workshop, it is only there to leave.
        let here = host.pane == Pane::None;
        if here {
            self.keys(host, ui, first);
        }
        self.look_up();
        let top = self.head(host, ui, rect, u, error);
        let body = rect.with_min_y(top);
        let view = body.height() / u;
        spot::mark(
            ui.ctx(),
            "settings.page",
            body.shrink(0.9 * u),
            Form::Upright,
        );
        // What it goes to has to be open.
        let now = ui.input(|i| i.time);
        let part = self.to.as_ref().and_then(To::folded);
        if let Some(part) = part {
            self.unfold(part, now);
        }
        let lines = self.lines(host, ui.ctx());
        let mut height = lines.last().map_or(0., |line| line.top + line.height) + 3.;
        let last = lines.iter().rev();
        let last = last.filter_map(|line| match line.what {
            What::Category(_) => Some(line.top),
            _ => None,
        });
        if let Some(last) = last.take(1).next().filter(|_| !self.filters()) {
            // The last category can come to the top like the others.
            height = height.max(last + view);
        }
        let mut scroll = Scroll::load(ui, scroll_id());
        let led = self
            .keep_title(&mut scroll, &lines, view, u)
            .or_else(|| self.land(&mut scroll, &lines, host, view, u, first));
        if here {
            self.page_keys(ui, &mut scroll, body.height());
        }
        scroll.update(ui, scroll_id(), body, height * u, u);
        let offset = scroll.offset();
        if let Some(place) = led {
            self.led = Some((scroll.target() / u, place));
        }
        // In units: the window may change size.
        let near = |at: f32| (at - scroll.target() / u).abs() < 0.01;
        self.led = self.led.filter(|(at, _)| near(*at));
        self.at = match self.led {
            Some((_, place)) if !self.filters() => place,
            _ => spy(&lines, offset / u + 0.3 * view),
        };
        self.over = None;
        let mut rows = ui.new_child(UiBuilder::new().max_rect(body));
        rows.shrink_clip_rect(body);
        let left = body.left() + LEFT * u;
        let opened = self.unfolded.map_or(0., |(_, since)| since);
        let fade = ((now - opened) / 0.2).clamp(0., 1.) as f32;
        let fade = if motion::reduced(ui.ctx()) { 1. } else { fade };
        if fade < 1. {
            ui.ctx().request_repaint();
        }
        let mut part = "";
        for line in &lines {
            if let What::Part(category, shown, _) = line.what {
                let open = self.fold(category, shown) == Some(true);
                part = if open { shown.id } else { "" };
            }
            let inside = !part.is_empty() && matches!(line.what, What::Item(..));
            rows.set_opacity(if inside { fade } else { 1. });
            let y = body.top() + line.top * u - offset;
            let place = Rect::from_min_size(pos2(left, y), vec2(PANE_WIDTH, line.height) * u);
            if place.bottom() < body.top() - BEYOND * u || y > body.bottom() + BEYOND * u {
                continue;
            }
            self.line(host, &mut rows, line, place, u);
        }
        self.follow_focus(ui, &mut scroll, body);
        scroll.save(ui, scroll_id());
    }

    fn line(&mut self, host: &mut Host, ui: &mut Ui, line: &Line, place: Rect, u: f32) {
        let p = ui.painter();
        match &line.what {
            What::Category(category) => {
                let label = Label::new(2.6 * u, TEXT).bold();
                let cell = place.with_max_y(place.top() + 3.6 * u);
                label.paint(p, Region::new(cell), Align2::LEFT_CENTER, category.name());
            }
            What::Part(category, part, changed) if self.fold(category, part).is_some() => {
                self.folded(host, ui, category, part, *changed, place, u);
            }
            What::Part(category, part, changed) => {
                let cell = place.with_min_y(place.top() + 1.4 * u);
                let cell = cell.with_max_y(cell.top() + 2.2 * u);
                let ink = if part.danger() { DANGER } else { LILAC };
                let label = Label::new(1.6 * u, ink);
                label.paint(p, Region::new(cell), Align2::LEFT_CENTER, part.name());
                self.links(host, ui, category, part, *changed, cell, u);
            }
            What::Item(item, shape) => {
                let item: &'static Item = item;
                let indent = indent(item) * u;
                if indent > 0. {
                    // On whole pixels, so one row's line meets the next.
                    let left = place.left() + 0.6 * u;
                    let bar = Rect::from_min_max(
                        pos2(left, (place.top() - GAP * u).round()),
                        pos2(left + 0.2 * u, place.bottom().round()),
                    );
                    p.rect_filled(bar, 0, CONTROL);
                }
                let at = place.with_min_x(place.left() + indent);
                let now = ui.input(|i| i.time);
                let lit = self.lit.filter(|(key, _)| *key == item.key);
                let lit = lit.map_or(0., |(_, since)| 1. - ((now - since) / LIT) as f32);
                if lit > 0. {
                    ui.ctx().request_repaint();
                }
                let look = row::Look {
                    u,
                    words: &self.words,
                    lit: lit.clamp(0., 1.),
                };
                if item.key == "output" {
                    host.devices.poll();
                }
                let held = ui.memory(|m| m.has_focus(row::id(item))) && keyboard(ui.ctx());
                if item.screen.is_some() && (held || ui.rect_contains_pointer(at)) {
                    self.over = item.screen;
                }
                row::draw(host, ui, item, at, shape, &look);
            }
            What::Nothing => {
                let text = if self.words.is_empty() {
                    tr("set.all_usual").to_owned()
                } else {
                    fill("set.nothing", &[("text", &self.search.trim())])
                };
                let label = Label::new(1.6 * u, SECONDARY);
                let cell = place.with_max_y(place.top() + 3. * u);
                label.paint(p, Region::new(cell), Align2::LEFT_CENTER, &text);
                if self.words.is_empty() {
                    return;
                }
                let button =
                    Rect::from_min_size(pos2(place.left(), cell.bottom() + u), vec2(24., 4.) * u);
                let id = Id::new("settings-everywhere");
                let hit = Button::new(tr("set.everywhere"), Tone::Normal).show(ui, id, button, u);
                if hit.clicked {
                    host.leave(ritsu_contracts::Action::Palette);
                }
            }
            What::Foot => {
                let label = Label::new(1.5 * u, SECONDARY);
                let text = format!("Ritsu {}", env!("CARGO_PKG_VERSION"));
                label.paint(p, Region::new(place), Align2::CENTER_CENTER, &text);
            }
        }
    }

    /// What can be done with a part, at the end of its title.
    #[allow(clippy::too_many_arguments)]
    fn links(
        &mut self,
        host: &mut Host,
        ui: &Ui,
        category: &Category,
        part: &Part,
        changed: bool,
        cell: Rect,
        u: f32,
    ) {
        let mut right = cell.right();
        if changed {
            let id = Id::new(("set-part", category.id, part.id));
            if link(ui, id, &mut right, cell, u, tr("set.reset_part")) {
                for item in part.items {
                    if item.changed(host) {
                        item.restore(host);
                    }
                }
            }
        }
        if category.id == "screens" && matches!(part.id, "select" | "mods") {
            let id = Id::new(("set-open", part.id));
            if link(ui, id, &mut right, cell, u, tr("set.open_workshop")) {
                host.pane = Pane::Interface;
            }
        }
    }

    /// A part behind its title. Opening it also shows the screen it changes.
    #[allow(clippy::too_many_arguments)]
    fn folded(
        &mut self,
        host: &mut Host,
        ui: &Ui,
        category: &'static Category,
        part: &'static Part,
        changed: bool,
        place: Rect,
        u: f32,
    ) {
        let open = self.fold(category, part) == Some(true);
        let id = Id::new(("set-fold", part.id));
        let shape = Panel::new(SURFACE).rounded(0.8 * u);
        let hit = press_with(ui, id, &shape, place, Sense::click());
        cue::voice(
            ui.ctx(),
            id,
            Voice(
                Some(Cue::Hover),
                Some(if open { Cue::Close } else { Cue::Open }),
            ),
        );
        row::surface(ui, id, place, u, SURFACE, changed.then_some(GOLD));
        let p = ui.painter();
        hit.ring(p, shape, place, u);
        let inner = place.shrink2(vec2(1.6 * u, 0.));
        if open && ui.rect_contains_pointer(place) {
            // What it just brought is easier to see.
            self.over = part.items.iter().find_map(|item| item.screen);
        }
        let turn = motion::toggle(ui.ctx(), id.with("open"), open, 0.2);
        let at = pos2(inner.right() - 0.8 * u, inner.center().y);
        let ink = SECONDARY.lerp_to_gamma(TEXT, hit.hover);
        // To the right, then down.
        let angle = std::f32::consts::FRAC_PI_2 * (2. + turn);
        drawing::BACK.paint(p, at, 1.6 * u, ink, angle);
        let label = Label::new(1.6 * u, LILAC);
        label.paint(p, Region::new(inner), Align2::LEFT_CENTER, part.name());
        if open {
            let cell = inner.with_max_x(inner.right() - 2.4 * u);
            self.links(host, ui, category, part, changed, cell, u);
        }
        if hit.clicked {
            let top = ui.clip_rect().top();
            self.kept = Some((part.id, (place.top() - top) / u));
            if open {
                self.unfolded = None;
            } else {
                self.unfold(part.id, ui.input(|i| i.time));
                host.visit(part);
            }
            ui.ctx().request_repaint();
        }
    }

    /// The title that was clicked does not move, unless what it opened would
    /// be out of sight.
    fn keep_title(
        &mut self,
        scroll: &mut Scroll,
        lines: &[Line],
        view: f32,
        u: f32,
    ) -> Option<Place> {
        let (id, was) = self.kept.take()?;
        let at = lines
            .iter()
            .position(|line| matches!(line.what, What::Part(_, part, _) if part.id == id))?;
        let top = lines[at].top;
        scroll.set((top - was).max(0.) * u);
        let inside = lines[at + 1..].iter();
        let inside = inside.take_while(|line| matches!(line.what, What::Item(..)));
        let end = inside.last().map_or(top, |line| line.top + line.height);
        let end = (end + 1.).min(top + view);
        scroll.reveal(top * u, end * u, view * u);
        Some(spy(lines, top))
    }

    /// Goes where it was asked to, once that is on the page.
    fn land(
        &mut self,
        scroll: &mut Scroll,
        lines: &[Line],
        host: &Host,
        view: f32,
        u: f32,
        first: bool,
    ) -> Option<Place> {
        let to = self.to.take()?;
        let place = lines.iter().find(|line| match (&line.what, &to) {
            (What::Category(category), To::Category(id)) => category.id == *id,
            (What::Part(category, part, _), To::Part(id, name)) => {
                category.id == *id && part.id == *name
            }
            (What::Item(item, _), To::Item(key)) => item.key == *key,
            _ => false,
        });
        match (place, &to) {
            (Some(line), To::Item(key)) => {
                scroll.lead((line.top - 0.3 * view) * u);
                self.lit = Some((key, host.ctx.input(|i| i.time)));
            }
            (Some(line), _) => scroll.lead(line.top * u),
            // Left out for now: the search shows it, with what it waits for.
            (None, To::Item(key)) => {
                let item = tree::items().find(|(_, _, item)| item.key == *key);
                if let Some(name) = item.and_then(|(_, _, item)| item.name()) {
                    self.search = name.into();
                    host.ctx.request_repaint();
                }
            }
            _ => {}
        }
        if first {
            scroll.jump();
        }
        place.map(|line| spy(lines, line.top))
    }

    /// Title, what changed, the search, then what the player has to know.
    fn head(
        &mut self,
        host: &mut Host,
        ui: &mut Ui,
        rect: Rect,
        u: f32,
        error: Option<&str>,
    ) -> f32 {
        let left = rect.left() + LEFT * u;
        let right = left + PANE_WIDTH * u;
        let mut y = rect.top() + 1.6 * u;
        let mut take = |height: f32, after: f32| {
            let line = Rect::from_min_max(pos2(left, y), pos2(right, y + height * u));
            y += (height + after) * u;
            line
        };
        let title = take(4., 0.8);
        let label = Label::new(2.8 * u, TEXT).bold();
        label.paint(
            ui.painter(),
            Region::new(title),
            Align2::LEFT_CENTER,
            tr("set.title"),
        );
        let changed = tree::items().filter(|(_, _, item)| (item.there)(host) && item.changed(host));
        let changed = changed.count();
        if changed > 0 || self.changed {
            // The button of the guide is on its right.
            self.pill(ui, title.with_max_x(title.right() - 5. * u), u, changed);
        }
        let field = take(4.4, 1.2);
        let hint = tr("set.search");
        if std::mem::take(&mut self.begin) && host.pane == Pane::None {
            ui.memory_mut(|m| m.request_focus(search_id()));
            let end = self.search.chars().count();
            select_all(ui.ctx(), search_id(), end, end);
        }
        Field::new(hint).fill(row::FIELD).most(80).show(
            ui,
            search_id(),
            field,
            u,
            &mut self.search,
        );
        spot::mark(ui.ctx(), "settings.search", field, Form::Upright);
        let mut say = |ui: &Ui, text: &str, fill: Color32| {
            let label = Label::new(1.45 * u, TEXT);
            let lines = label.lines(ui.ctx(), text, (PANE_WIDTH - 3.2) * u);
            let box_of = take(lines.len() as f32 * 2. + 1.2, 0.8);
            let shape = Panel::new(fill).rounded(0.8 * u);
            shape.paint(ui.painter(), Region::new(box_of));
            for (n, line) in lines.iter().enumerate() {
                let at = Rect::from_min_size(
                    box_of.min + vec2(1.6, 0.6 + n as f32 * 2.) * u,
                    vec2(PANE_WIDTH - 3.2, 2.) * u,
                );
                label.paint(ui.painter(), Region::new(at), Align2::LEFT_CENTER, line);
            }
        };
        if let Some(error) = error {
            say(ui, error, row::ALERT);
        }
        if !host.local.manage {
            say(ui, tr("set.from_menu"), SURFACE);
        }
        if self.changed && changed > 0 {
            self.all_back(host, ui, take(4., 0.8), u);
        }
        y
    }

    /// How many settings are not as usual. A click only shows these.
    fn pill(&mut self, ui: &Ui, title: Rect, u: f32, changed: usize) {
        let text = count("set.changed", changed);
        let label = Label::new(1.45 * u, if self.changed { INK } else { GOLD }).bold();
        let width = label.measure(ui.ctx(), &text).x + 2.4 * u;
        let size = vec2(width, 2.8 * u);
        let rect = Align2::RIGHT_CENTER.align_size_within_rect(size, title);
        let shape = Panel::new(GOLD).rounded(1.4 * u);
        let id = Id::new("settings-changed");
        let hit = press_with(ui, id, &shape, rect, Sense::click());
        let fill = if self.changed {
            GOLD
        } else {
            GOLD.gamma_multiply(0.14 + 0.1 * hit.hover)
        };
        Panel::new(fill)
            .rounded(1.4 * u)
            .paint(ui.painter(), Region::new(rect));
        label.paint(
            ui.painter(),
            Region::new(rect),
            Align2::CENTER_CENTER,
            &text,
        );
        hit.ring(ui.painter(), shape, rect, u);
        kit::tip(ui, &hit, u, tr("set.changed_tip"));
        if hit.clicked {
            self.changed = !self.changed;
            self.sure = false;
            self.search.clear();
            self.to = tree::ALL.first().map(|first| To::Category(first.id));
        }
    }

    fn all_back(&mut self, host: &mut Host, ui: &Ui, rect: Rect, u: f32) {
        let button = |name: &'static str, tone, at: Rect| {
            let id = Id::new(("settings-back-to-usual", name));
            Button::new(tr(name), tone).show(ui, id, at, u).clicked
        };
        if !self.sure {
            self.sure = button("set.reset_all", Tone::Normal, rect);
            return;
        }
        let part = (rect.width() - 0.8 * u) * 0.5;
        if button(
            "set.cancel",
            Tone::Normal,
            rect.with_max_x(rect.left() + part),
        ) {
            self.sure = false;
        }
        if button(
            "set.reset_sure",
            Tone::Danger,
            rect.with_min_x(rect.right() - part),
        ) {
            for (_, _, item) in tree::items() {
                if (item.there)(host) && item.changed(host) {
                    item.restore(host);
                }
            }
            self.sure = false;
            self.changed = false;
        }
    }

    /// Escape, what is typed anywhere, and the ways in and out of the search.
    fn keys(&mut self, host: &mut Host, ui: &Ui, first: bool) {
        let ctx = ui.ctx();
        let busy = ctx.memory(|m| m.any_popup_open());
        if self.filters() && !busy && escape(ctx, Id::new("settings-filter")) {
            self.search.clear();
            self.changed = false;
            self.sure = false;
        }
        if (host.asking.is_some() || self.sure) && escape(ctx, Id::new("settings-ask")) {
            host.asking = None;
            host.local.archive = None;
            self.sure = false;
        }
        let field = search_id();
        let searching = ctx.memory(|m| m.has_focus(field));
        if super::shortcuts::consume(ctx, super::shortcuts::Command::FindSettings) {
            ctx.memory_mut(|m| m.request_focus(field));
            select_all(ctx, field, self.search.chars().count(), 0);
        } else if searching {
            let down = |i: &mut egui::InputState| i.consume_key(Modifiers::NONE, Key::ArrowDown);
            if ctx.input_mut(down) {
                self.enter(host, ctx);
            }
        } else if ctx.memory(|m| m.focused().is_none()) && !Select::is_open(ctx) && !first {
            // Nothing else reads the letters.
            let typed: String = ctx.input_mut(|i| {
                let mut typed = String::new();
                i.events.retain(|event| match event {
                    Event::Text(text) => {
                        typed += text;
                        false
                    }
                    _ => true,
                });
                typed
            });
            if !typed.trim().is_empty() {
                self.search += typed.trim_start();
                ctx.memory_mut(|m| m.request_focus(field));
                let end = self.search.chars().count();
                select_all(ctx, field, end, end);
            }
        }
    }
    /// From the search to the first setting under it.
    fn enter(&self, host: &Host, ctx: &egui::Context) {
        // What is closed cannot be reached.
        let open = |(category, part, _): &(&Category, &Part, &Item)| {
            self.fold(category, part) != Some(false)
        };
        let mut all = tree::items().filter(open).map(|(_, _, item)| item);
        let shown = |item: &&Item| {
            self.shows(host, item).is_some() && !matches!(item.kind, tree::Kind::Say(_))
        };
        let start = if self.filters() { "" } else { self.at.0 };
        let first = tree::items()
            .filter(|(category, _, _)| category.id == start)
            .filter(open)
            .map(|(_, _, item)| item)
            .find(shown)
            .or_else(|| all.find(shown));
        if let Some(item) = first {
            let id = row::id(item);
            let id = match item.kind {
                tree::Kind::Buttons(_) => id.with(0_usize),
                _ => id,
            };
            ctx.memory_mut(|m| m.request_focus(id));
        }
    }

    fn page_keys(&self, ui: &Ui, scroll: &mut Scroll, view: f32) {
        // A slider moves with these too.
        let free = ui.memory(|m| m.focused().is_none_or(|id| id == search_id()));
        if !free || Select::is_open(ui.ctx()) {
            return;
        }
        let by = ui.input_mut(|i| {
            let mut key = |key| i.count_and_consume_key(Modifiers::NONE, key) as f32;
            key(Key::PageDown) - key(Key::PageUp)
        });
        if by != 0. {
            scroll.lead(scroll.offset() + by * 0.8 * view);
        }
    }

    /// The control reached with the keyboard comes into view.
    fn follow_focus(&mut self, ui: &Ui, scroll: &mut Scroll, body: Rect) {
        let focused = ui.memory(|m| m.focused());
        if focused == self.focused {
            return;
        }
        self.focused = focused;
        let Some(id) = focused.filter(|id| *id != search_id() && keyboard(ui.ctx())) else {
            return;
        };
        if let Some(hit) = ui.ctx().read_response(id)
            && body.x_range().contains(hit.rect.center().x)
        {
            let top = hit.rect.top() - body.top() + scroll.offset();
            let around = hit.rect.height() * 0.6;
            scroll.reveal(
                top - around,
                top + hit.rect.height() + around,
                body.height(),
            );
            ui.ctx().request_repaint();
        }
    }

    /// The categories, with the parts of the one in view.
    pub fn nav(&mut self, host: &mut Host, ui: &mut Ui, rect: Rect, u: f32) {
        let id = Id::new("settings-nav");
        spot::mark(
            ui.ctx(),
            "settings.nav",
            rect.shrink(0.9 * u),
            Form::Upright,
        );
        let mut lines = vec![];
        let mut y = 1.2;
        let mut group = "";
        for category in tree::ALL {
            if category.group != group {
                group = category.group;
                lines.push((y, None, category, None));
                y += 3.6;
            }
            let found = if self.filters() {
                let items = category.parts.iter().flat_map(|part| part.items);
                Some(
                    items
                        .filter(|item| self.shows(host, item).is_some())
                        .count(),
                )
            } else {
                None
            };
            lines.push((y, found, category, None));
            y += 3.95;
            if category.id == self.at.0 && !self.filters() {
                for part in category.parts {
                    lines.push((y, None, category, Some(part)));
                    y += 2.85;
                }
                y += 0.8;
            }
        }
        let mut scroll = Scroll::load(ui, id);
        scroll.update(ui, id, rect, (y + 1.) * u, u);
        let top = rect.top() - scroll.offset();
        scroll.save(ui, id);
        let mut titled = "";
        for (y, found, category, part) in lines {
            let row = |height: f32| {
                Rect::from_min_size(
                    pos2(rect.left(), top + y * u),
                    vec2(rect.width(), height * u),
                )
            };
            if let Some(part) = part {
                let id = Id::new(("settings-nav-part", category.id, part.id));
                let on = self.at.1 == part.id;
                if nav_part(ui, id, row(2.85), u, part.name(), on) {
                    self.to = Some(To::Part(category.id, part.id));
                    if folds(category, part) {
                        host.visit(part);
                    }
                }
            } else if titled != category.group {
                titled = category.group;
                nav_title(ui, row(3.6), u, tr(category.group));
            } else {
                let id = Id::new(("settings-nav", category.id));
                let nav = Nav {
                    icon: Mark::Drawing(category.icon),
                    name: category.name(),
                    on: category.id == self.at.0,
                    found,
                    indent: 0.,
                };
                if nav.show(ui, id, row(3.95), u) {
                    self.to = Some(To::Category(category.id));
                }
            }
        }
    }
}

/// Width of a setting: the pane without its margins.
const PANE_WIDTH: f32 = 55. - LEFT - RIGHT;

/// The parts of the screens each stay closed until they are asked for.
fn folds(category: &Category, part: &Part) -> bool {
    category.id == "screens" && part.id != "later"
}
impl To {
    /// The part that has to be open for this.
    fn folded(&self) -> Option<&'static str> {
        let screens = tree::ALL.iter().filter(|c| c.id == "screens");
        let mut parts = screens.flat_map(|c| c.parts.iter().map(move |part| (c, part)));
        let found = parts.find(|(category, part)| match self {
            Self::Category(_) => false,
            Self::Part(id, name) => category.id == *id && part.id == *name,
            Self::Item(key) => part.items.iter().any(|item| item.key == *key),
        });
        let found = found.filter(|(category, part)| folds(category, part));
        found.map(|(_, part)| part.id)
    }
}

fn indent(item: &Item) -> f32 {
    if item.needs.is_some() { INDENT } else { 0. }
}
fn select_all(ctx: &egui::Context, id: Id, from: usize, to: usize) {
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    let range =
        egui::text::CCursorRange::two(egui::text::CCursor::new(from), egui::text::CCursor::new(to));
    state.cursor.set_char_range(Some(range));
    state.store(ctx, id);
}

/// The part at this height.
fn spy(lines: &[Line], y: f32) -> (&'static str, &'static str) {
    let mut at = ("", "");
    for line in lines {
        if line.top > y && !at.1.is_empty() {
            break;
        }
        match line.what {
            What::Category(category) => at = (category.id, ""),
            What::Part(category, part, _) => at = (category.id, part.id),
            _ => {}
        }
    }
    at
}

/// A small action at the end of a title. `right` moves to its start.
pub(super) fn link(ui: &Ui, id: Id, right: &mut f32, line: Rect, u: f32, text: &str) -> bool {
    let label = Label::new(1.4 * u, SECONDARY);
    let width = label.measure(ui.ctx(), text).x + 1.2 * u;
    let rect = Rect::from_min_max(
        pos2(*right - width, line.top()),
        pos2(*right, line.bottom()),
    );
    *right = rect.left() - 0.4 * u;
    let shape = Panel::new(CONTROL).rounded(0.5 * u);
    let hit = press_with(ui, id, &shape, rect, Sense::click());
    let p = ui.painter();
    if hit.hover > 0. {
        let fill = CONTROL.gamma_multiply(hit.hover);
        Panel::new(fill)
            .rounded(0.5 * u)
            .paint(p, Region::new(rect));
    }
    let ink = SECONDARY.lerp_to_gamma(TEXT, hit.hover);
    label
        .ink(ink)
        .paint(p, Region::new(rect), Align2::CENTER_CENTER, text);
    hit.ring(p, shape, rect, u);
    hit.clicked
}

pub(super) enum Mark {
    Drawing(Drawing),
    Mode(ritsu_contracts::profiles::Ruleset),
}
/// One entry of the list on the left.
pub(super) struct Nav<'a> {
    pub icon: Mark,
    pub name: &'a str,
    pub on: bool,
    /// What the search found in it.
    pub found: Option<usize>,
    pub indent: f32,
}
impl Nav<'_> {
    pub fn show(self, ui: &Ui, id: Id, rect: Rect, u: f32) -> bool {
        let empty = self.found == Some(0);
        let shape = Panel::new(SURFACE);
        let hit = press_with(ui, id, &shape, rect, Sense::CLICK);
        cue::voice(ui.ctx(), id, Voice(Some(Cue::Hover), Some(Cue::Tab)));
        let on = motion::toggle(ui.ctx(), id.with("on"), self.on, 0.15);
        let p = ui.painter();
        let light = Color32::from_white_alpha((20. * hit.hover) as u8);
        p.rect_filled(rect, 0, SURFACE.gamma_multiply(on));
        p.rect_filled(rect, 0, light);
        if on > 0. {
            let bar = rect.with_max_x(rect.left() + 0.4 * u);
            p.rect_filled(bar, 0, PINK.gamma_multiply(on));
        }
        let ink = Color32::from_rgb(214, 210, 230).lerp_to_gamma(TEXT, on);
        let ink = if empty { ink.gamma_multiply(0.35) } else { ink };
        let at = pos2(rect.left() + (3.1 + self.indent) * u, rect.center().y);
        match self.icon {
            Mark::Drawing(icon) => icon.paint(p, at, 1.9 * u, ink, 0.),
            Mark::Mode(mode) => crate::topbar::mode_icon(p, at, 1.8 * u, mode, ink),
        }
        let cell = rect
            .with_min_x(at.x + 2.2 * u)
            .with_max_x(rect.right() - 1.4 * u);
        let label = Label::new(1.65 * u, ink).weight(if self.on { 700 } else { 600 });
        label.paint(p, Region::new(cell), Align2::LEFT_CENTER, self.name);
        if let Some(found) = self.found.filter(|found| *found > 0) {
            let label = Label::new(1.4 * u, GOLD).bold();
            let text = found.to_string();
            label.paint(p, Region::new(cell), Align2::RIGHT_CENTER, &text);
        }
        hit.clicked
    }
}
fn nav_title(ui: &Ui, rect: Rect, u: f32, text: &str) {
    let cell = rect
        .with_min_x(rect.left() + 1.8 * u)
        .with_min_y(rect.top() + 1.1 * u);
    let label = Label::new(1.3 * u, SECONDARY).bold();
    let text = text.to_uppercase();
    label.paint(ui.painter(), Region::new(cell), Align2::LEFT_CENTER, &text);
}
fn nav_part(ui: &Ui, id: Id, rect: Rect, u: f32, text: &str, on: bool) -> bool {
    let hit = press_with(ui, id, &Panel::new(SURFACE), rect, Sense::CLICK);
    cue::voice(ui.ctx(), id, Voice(Some(Cue::Hover), Some(Cue::Tab)));
    let light = if on { 1. } else { hit.hover };
    let ink = SECONDARY.lerp_to_gamma(TEXT, light);
    let cell = rect
        .with_min_x(rect.left() + 5.3 * u)
        .with_max_x(rect.right() - u);
    let label = Label::new(1.5 * u, ink).weight(if on { 700 } else { 600 });
    label.paint(ui.painter(), Region::new(cell), Align2::LEFT_CENTER, text);
    hit.clicked
}
