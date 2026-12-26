//! The lines of the list: comfortable, compact or as cards.
use super::*;
use drag::{Drag, What};
use egui::{Align2, Painter, PointerButton, Sense, Vec2};
use lazer::star_ink;
use ritsu_contracts::shelf::Spread;
use ritsu_framework::ui::{
    Gradient, Label, Panel, Picture, Press, Region,
    drawing::Drawing,
    kit::{self, Button, Kind, Scroll},
    press_with,
};

const NO_ART: Color32 = Color32::from_rgb(68, 68, 68);
const TAG: Color32 = Color32::from_rgba_premultiplied(15, 15, 15, 15);
/// Width of a card before another column fits.
const CARD: f32 = 40.;

/// What a line says about a beatmap or one of its difficulties.
pub(super) struct Info<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    pub creator: &'a str,
    /// Of a difficulty alone.
    pub version: Option<&'a str>,
    pub status: Option<i32>,
    pub ms: f64,
    pub bpm: Option<f64>,
    /// Name, stars and mode, the easiest first.
    pub charts: Vec<(&'a str, Option<f64>, Ruleset)>,
}

impl Info<'_> {
    pub fn stars(&self) -> Option<f64> {
        let stars = self.charts.iter().filter_map(|chart| chart.1);
        stars.reduce(f64::max)
    }
    pub fn length(&self) -> String {
        song_select::modern::stats::time(self.ms)
    }
    pub fn tempo(&self) -> String {
        let bpm = self.bpm.map_or("–".into(), |bpm| format!("{bpm:.0}"));
        format!("{bpm} BPM")
    }
}

/// One line on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Line {
    /// Items from this one, as many as there are columns.
    Items(usize),
    /// The beatmap of the difficulties below, and how many there are.
    Group(usize, usize),
    /// Under its row.
    Details(Item),
    Missing(usize),
    More,
}

/// Sizes in units.
#[derive(Clone, Copy)]
struct Sizes {
    height: f32,
    gap: f32,
}

impl Shelf {
    pub(super) fn info<'a>(&'a self, facts: &'a Facts<'_>, item: Item) -> Option<Info<'a>> {
        if let Item::Online(id) = item {
            let set = self.shop.sets.iter().find(|set| set.id == id)?;
            let chart =
                |c: &'a ritsu_contracts::catalogue::Chart| (&c.name[..], Some(c.stars), c.mode);
            let mut charts: Vec<_> = set.charts.iter().map(chart).collect();
            charts.sort_by_key(|chart| chart.2 as u8);
            return Some(Info {
                title: &set.title,
                artist: &set.artist,
                creator: &set.creator,
                version: None,
                status: set.status,
                ms: f64::from(set.seconds) * 1000.,
                bpm: Some(set.bpm).filter(|bpm| *bpm > 0.),
                charts,
            });
        }
        let rows = self.local(item);
        let map = facts.maps.get(*rows.first()?)?;
        let maps = || rows.iter().filter_map(|row| facts.maps.get(*row));
        let bpm = maps().filter_map(|m| m.difficulty).map(|d| d.bpm);
        Some(Info {
            title: &map.title,
            artist: &map.artist,
            creator: &map.creator,
            version: matches!(item, Item::Map(_)).then_some(&map.version[..]),
            status: map.catalogue.status,
            ms: maps().map(|m| m.duration_ms).fold(0., f64::max),
            bpm: bpm.filter(|bpm| *bpm > 0.).reduce(f64::max),
            charts: maps()
                .map(|m| (&m.version[..], m.difficulty.map(|d| d.stars), facts.mode))
                .collect(),
        })
    }

    fn sizes(&self, facts: &Facts<'_>) -> Sizes {
        let (height, gap) = if cards(self, facts.look) {
            (11., 1.)
        } else if self.grouped(facts) {
            (3.8, 0.5)
        } else if !self.get() && facts.look.rows == Rows::Compact {
            (3.6, 0.3)
        } else {
            (5.2, 0.5)
        };
        Sizes { height, gap }
    }
    fn grouped(&self, facts: &Facts<'_>) -> bool {
        self.node().is_some() && facts.look.grouped && !cards(self, facts.look)
    }

    /// Every line with where it starts, then the end of the last one.
    fn lines(
        &self,
        facts: &Facts<'_>,
        columns: usize,
        under: bool,
        u: f32,
    ) -> (Vec<(Line, f32)>, f32) {
        let Sizes { height, gap } = self.sizes(facts);
        let mut lines = Vec::with_capacity(self.list.len() / columns + 4);
        let mut top = 0.;
        let mut push = |line, height: f32| {
            lines.push((line, top));
            top += height * u;
        };
        let opened = self.picked.single().filter(|_| under && !self.shut);
        let one = |push: &mut dyn FnMut(Line, f32), at: usize| {
            push(Line::Items(at), height + gap);
            let row = &self.list[at..(at + columns).min(self.list.len())];
            if let Some(item) = opened.filter(|item| row.contains(item)) {
                push(Line::Details(item), self.under_height(facts, item) + 0.8);
            }
        };
        if self.grouped(facts) {
            // Sets in the order of their first difficulty.
            let mut order = vec![];
            let mut members: HashMap<usize, Vec<usize>> = HashMap::new();
            for (at, item) in self.list.iter().enumerate() {
                let Item::Map(row) = item else { continue };
                let Some(set) = self.sets.of(*row) else {
                    continue;
                };
                let known = members.entry(set).or_default();
                if known.is_empty() {
                    order.push(set);
                }
                known.push(at);
            }
            for set in order {
                let known = &members[&set];
                push(Line::Group(set, known.len()), 4.4);
                for at in known {
                    one(&mut push, *at);
                }
            }
        } else {
            for at in (0..self.list.len()).step_by(columns) {
                one(&mut push, at);
            }
        }
        let missing = self.missing(facts);
        if missing > 0 {
            push(Line::Missing(missing), 5.7);
        }
        if self.get() && self.shop.can_go_on() {
            push(Line::More, 6.);
        }
        (lines, top)
    }

    /// Kept in the collection, absent from the library.
    fn missing(&self, facts: &Facts<'_>) -> usize {
        let node = self.node().and_then(|id| facts.node(id));
        let node = node.filter(|n| n.parent.is_none() && n.query.is_none());
        let node = node.filter(|_| self.text.trim().is_empty() && !facts.busy);
        node.map_or(0, |node| node.total.saturating_sub(node.maps.len()))
    }

    pub(super) fn rows(
        &mut self,
        ui: &mut Ui,
        frame: &Frame,
        under: bool,
        facts: &Facts<'_>,
    ) -> Option<Ask> {
        let u = frame.u;
        let area = frame.rows.shrink2(vec2(2. * u, 0.));
        let (top, mut ask) = self.head(ui, area.with_min_y(area.top() + 1.6 * u), u, facts);
        self.head_end = top;
        let view = Rect::from_min_max(pos2(area.left(), top), area.right_bottom());
        if !view.is_positive() {
            return ask;
        }
        spot::mark(
            ui.ctx(),
            "library.rows",
            view.shrink2(vec2(0., 0.3 * u)),
            Form::Upright,
        );
        let width = view.width() - 1.6 * u;
        let cards = cards(self, facts.look);
        let columns = if cards {
            ((width / u + 1.) / (CARD + 1.)).floor().max(1.) as usize
        } else {
            1
        };
        self.columns = columns;
        let (lines, content) = self.lines(facts, columns, under, u);
        let content = content + 2.3 * u;
        let id = Id::new("library-rows").with(self.place);
        let mut scroll = Scroll::load(ui, id);
        let sizes = self.sizes(facts);
        // Only in the new list, which comes with the next frame.
        if self.stamp.is_some()
            && let Some(fresh) = self.reveal.take()
        {
            let last = self.picked.last;
            let at = last.and_then(|item| self.list.iter().position(|&other| other == item));
            let here = |line: &&(Line, f32)| matches!(line.0, Line::Items(first) if at.is_some_and(|at| at >= first && at < first + columns));
            let line = lines.iter().position(|line| here(&line));
            match line {
                Some(line) => {
                    let start = lines[line].1;
                    let mut end = start + (sizes.height + 0.6) * u;
                    // With the details that open under it, as far as they fit.
                    if let Some((Line::Details(item), top)) = lines.get(line + 1) {
                        end = top + (self.under_height(facts, *item) + 1.) * u;
                    }
                    if fresh {
                        let middle = 0.5 * (start + end - view.height());
                        scroll.set(middle.clamp(0., (content - view.height()).max(0.)));
                    } else {
                        let end = end.min(start + view.height());
                        scroll.reveal((start - u).max(0.), end, view.height());
                    }
                }
                None if fresh => scroll.set(0.),
                None => {}
            }
        }
        scroll.update(ui, id, view, content, u);
        if lines.is_empty() {
            self.empty(ui, view, u, facts);
        }
        // Their outlines go a little outside.
        let mut child = ui.new_child(UiBuilder::new().max_rect(view));
        child.set_clip_rect(view.intersect(ui.clip_rect()));
        let ui = &mut child;
        let start = scroll.offset() - view.height();
        let first = lines
            .partition_point(|line| line.1 < start)
            .saturating_sub(1);
        let origin = view.min + vec2(0.3 * u, 0.3 * u - scroll.offset());
        let gap = u;
        let card = (width - gap * (columns - 1) as f32) / columns as f32;
        let mut near = false;
        for (line, top) in &lines[first..] {
            let y = origin.y + top;
            if y > view.bottom() {
                break;
            }
            let full =
                |height: f32| Rect::from_min_size(pos2(origin.x, y), vec2(width, height * u));
            match *line {
                Line::Items(at) => {
                    if y + sizes.height * u < view.top() {
                        continue;
                    }
                    for column in 0..columns.min(self.list.len() - at) {
                        let x = origin.x + column as f32 * (card + gap);
                        let size = vec2(card, sizes.height * u);
                        let rect = Rect::from_min_size(pos2(x, y), size);
                        let item = self.list[at + column];
                        ask = self.line(ui, rect, u, facts, item, cards).or(ask);
                        if self.get() && at + column == 0 {
                            spot::mark(ui.ctx(), "get.card", rect, Form::Upright);
                        }
                    }
                }
                Line::Group(set, many) => self.group(ui, full(3.8), u, facts, set, many),
                Line::Details(item) => {
                    let rect = full(self.under_height(facts, item));
                    if rect.bottom() > view.top() {
                        ask = self.under(ui, rect, u, facts, item).or(ask);
                    }
                }
                Line::Missing(many) => {
                    ask = self.absent(ui, full(5.2), u, many).or(ask);
                }
                Line::More => {
                    near = true;
                    let size = vec2(20., 4.3) * u;
                    let at = full(6.).center() + vec2(0., 0.4 * u);
                    let button = Button::new(tr("get.more"), Kind::Normal);
                    let rect = Rect::from_center_size(at, size);
                    let hit = button.show(ui, Id::new("library-more"), rect, u);
                    self.shop.onward |= hit.clicked;
                }
            }
        }
        // The next page comes before the end is reached, once the player scrolls.
        self.shop.onward |= near && scroll.offset() > view.height();
        scroll.save(ui, id);
        ask
    }

    fn empty(&mut self, ui: &Ui, view: Rect, u: f32, facts: &Facts<'_>) {
        let folder = self.node().and_then(|id| facts.node(id));
        let text = if facts.busy {
            tr("select.reading_library")
        } else if self.get() {
            match &self.shop.error {
                Some(_) => tr("get.failed"),
                None if self.shop.loading() => tr("get.searching"),
                None if self.shop.query.text.trim().is_empty() => tr("get.none_filters"),
                None => tr("get.none"),
            }
        } else if !self.text.trim().is_empty() {
            match folder {
                Some(_) => tr("lib.none_difficulty"),
                None => tr("get.none"),
            }
        } else {
            match folder {
                Some(node) if node.query.is_some() => tr("lib.none_difficulty"),
                Some(node) if node.parent.is_some() => tr("lib.empty_folder"),
                Some(_) => tr("lib.empty_collection"),
                None => tr("lib.empty_library"),
            }
        };
        let label = Label::new(1.6 * u, SECONDARY);
        let at = pos2(view.center().x, view.top() + 6. * u);
        let mut y = at.y;
        for line in label.lines(ui.ctx(), text, view.width() - 4. * u) {
            label.at(ui.painter(), pos2(at.x, y), Align2::CENTER_CENTER, &line);
            y += 2.4 * u;
        }
        if self.get() && self.shop.error.is_some() {
            let rect = Rect::from_center_size(pos2(at.x, y + 2. * u), vec2(16., 4.3) * u);
            let button = Button::new(tr("get.retry"), Kind::Primary);
            if button.show(ui, Id::new("library-again"), rect, u).clicked {
                self.shop.again();
            }
        }
    }

    fn absent(&mut self, ui: &Ui, rect: Rect, u: f32, many: usize) -> Option<Ask> {
        let node = self.node()?;
        let mut p = ui.painter().clone();
        p.multiply_opacity(0.55);
        Panel::new(SURFACE)
            .rounded(0.7 * u)
            .paint(&p, Region::new(rect));
        let art = Rect::from_center_size(super::left(rect, 2.6 * u), Vec2::splat(4. * u));
        Panel::new(NO_ART)
            .rounded(0.5 * u)
            .paint(&p, Region::new(art));
        let x = art.right() + 1.2 * u;
        let right = rect.right() - 5. * u;
        let title = Label::new(1.65 * u, TEXT).bold();
        let y = rect.center().y;
        queue::line(
            &p,
            pos2(x, y - 0.95 * u),
            right,
            title,
            &count("lib.missing", many),
        );
        let small = Label::new(1.4 * u, SECONDARY);
        queue::line(
            &p,
            pos2(x, y + 1.1 * u),
            right,
            small,
            tr("lib.missing_more"),
        );
        let at = pos2(rect.right() - 2.3 * u, y);
        let tip = tr("lib.remove_collection");
        let hit = queue::icon(
            ui,
            Id::new("library-gone"),
            at,
            u,
            drawing::CROSS,
            SECONDARY,
            tip,
        );
        let said = count("lib.said_removed", many);
        hit.clicked.then_some(Ask::Edit(Edit::Forget(node), said))
    }

    fn group(&mut self, ui: &Ui, rect: Rect, u: f32, facts: &Facts<'_>, set: usize, many: usize) {
        let cover = self.cover(ui.ctx(), facts, Item::Set(set));
        let Some(info) = self.info(facts, Item::Set(set)) else {
            return;
        };
        let p = ui.painter();
        let rect = rect.translate(vec2(0., 0.6 * u)).with_max_x(rect.right());
        let art = Rect::from_center_size(super::left(rect, 3.1 * u), vec2(4.6, 2.8) * u);
        paint_art(p, art, 0.4 * u, cover);
        let mut right = rect.right() - 0.8 * u;
        let small = Label::new(1.4 * u, SECONDARY);
        if many > 1 {
            let text = count("lib.difficulties", many);
            let drawn = small.at(p, pos2(right, rect.center().y), Align2::RIGHT_CENTER, &text);
            right = drawn.left() - u;
        }
        let title = Label::new(1.6 * u, TEXT).bold();
        let at = pos2(art.right() + u, rect.center().y);
        let end = queue::line(p, at, right, title, info.title);
        let text = format!("{} · {}", info.artist, info.creator);
        queue::line(p, pos2(end + u, at.y), right, small, &text);
    }

    fn line(
        &mut self,
        ui: &Ui,
        rect: Rect,
        u: f32,
        facts: &Facts<'_>,
        item: Item,
        card: bool,
    ) -> Option<Ask> {
        let id = Id::new(("library-row", self.place, item));
        let shape = Panel::new(SURFACE).rounded(0.7 * u);
        let hit = press_with(ui, id, &shape, rect, Sense::click_and_drag());
        let me = self.picked.has(item);
        let single = me && self.picked.items.len() == 1;
        let busy = self.drag.is_some() || Menu::is_open(ui.ctx());
        let keyed = hit.response.has_focus();
        let over = !busy && (ui.rect_contains_pointer(rect) || keyed) || single;
        let light = if me { 1. } else { hit.hover };
        let mut panel = Panel::new(SURFACE.lerp_to_gamma(RAISED, light)).rounded(0.7 * u);
        if me {
            panel = panel.ring(0.2 * u, PINK);
        }
        let p = ui.painter();
        panel.paint(p, Region::new(rect));
        let cover = self.cover(ui.ctx(), facts, item);
        let ask = if card {
            self.card(ui, rect, u, facts, item, over, cover, &hit)
        } else {
            self.row(ui, rect, u, facts, item, over, cover, &hit)
        };
        hit.ring(p, shape, rect, u);
        if hit.clicked {
            let held = ui.input(|i| i.modifiers);
            let how = if held.command {
                Pick::Toggle
            } else if held.shift {
                Pick::Range
            } else {
                Pick::Only
            };
            self.click(item, how);
        }
        if hit.secondary {
            if !me {
                self.pick(item, Pick::Only);
            }
            let at = ui.input(|i| i.pointer.latest_pos());
            let items = self.picked.of(&self.list);
            let at = at.unwrap_or(rect.center());
            self.ask(ui.ctx(), menus::Subject::Items(items), at);
        }
        if self.drag.is_none() && hit.response.drag_started_by(PointerButton::Primary) {
            if !me {
                self.pick(item, Pick::Only);
            }
            let items = self.picked.of(&self.list);
            self.drag = Some(Drag::new(What::Items(items)));
            ui.ctx().request_repaint();
        }
        ask
    }

    /// The buttons of a line, from the last one. Returns their left side.
    fn deeds(
        &self,
        ui: &Ui,
        right: Pos2,
        step: Vec2,
        u: f32,
        facts: &Facts<'_>,
        item: Item,
    ) -> (f32, Option<Ask>) {
        let id = Id::new(("library-deed", self.place, item));
        let mut at = right;
        let mut ask = None;
        let mut button = |name: &str, icon: Drawing, tip: &str| {
            let hit = queue::icon(ui, id.with(name), at, u, icon, SECONDARY, tip);
            at += step;
            hit.clicked
        };
        if self.get() {
            let ear = self.media(item);
            let on = ear.is_some() && self.shop.ear == ear;
            let (icon, tip) = if on {
                (drawing::PAUSE, tr("get.stop"))
            } else {
                (drawing::PLAY, tr("get.listen"))
            };
            if button("listen", icon, tip) {
                ask = Some(Ask::Listen(ear));
            }
            return (at.x + 1.5 * u, ask);
        }
        let node = self.node().and_then(|id| facts.node(id));
        if let Some(node) = node.filter(|node| node.query.is_none()) {
            let tip = if node.parent.is_some() {
                tr("lib.remove_folder")
            } else {
                tr("lib.remove_collection")
            };
            if button("remove", drawing::CROSS, tip) {
                ask = self.remove(facts, self.every(&[item]));
            }
        }
        if button("queue", drawing::PLUS, tr("lib.add_queue")) {
            ask = Some(Ask::Queue(self.played(&[item])));
        }
        if button("show", drawing::SHOW, tr("lib.show")) {
            ask = self.one(item).map(Ask::Show);
        }
        (at.x + 1.5 * u, ask)
    }
    pub(super) fn media(&self, item: Item) -> Option<Media> {
        let Item::Online(id) = item else { return None };
        self.shop.sets.iter().find(|s| s.id == id).map(|s| s.media)
    }

    /// Download, its progress, or that it is there. Returns its left side.
    fn state(
        &self,
        ui: &Ui,
        at: Pos2,
        wide: f32,
        u: f32,
        facts: &Facts<'_>,
        item: Item,
    ) -> (f32, Option<Ask>) {
        let Item::Online(id) = item else {
            return (at.x, None);
        };
        let p = ui.painter();
        if let Some(run) = facts.running.iter().find(|run| run.id == id) {
            let rect = Rect::from_min_max(
                pos2(at.x - wide * u, at.y - 0.4 * u),
                pos2(at.x, at.y + 0.4 * u),
            );
            let track = Panel::new(CONTROL).rounded(0.4 * u);
            track.progress(p, Region::new(rect), run.done.unwrap_or(0.), PINK);
            return (rect.left(), None);
        }
        let middle = at - vec2(1.5 * u, 0.);
        if !self.local(item).is_empty() {
            drawing::CHECK.paint(p, middle, 1.7 * u, tree::HELD, 0.);
            return (at.x - 3. * u, None);
        }
        let id = Id::new(("library-download", item));
        let tip = tr("get.download");
        let hit = queue::icon(ui, id, middle, u, drawing::DOWNLOAD, TEXT, tip);
        let ask = hit.clicked.then(|| match item {
            Item::Online(id) => Ask::Download(vec![id]),
            _ => Ask::Download(vec![]),
        });
        (at.x - 3. * u, ask)
    }

    #[allow(clippy::too_many_arguments)]
    fn row(
        &self,
        ui: &Ui,
        rect: Rect,
        u: f32,
        facts: &Facts<'_>,
        item: Item,
        over: bool,
        cover: Option<lazer::Cover>,
        hit: &Press,
    ) -> Option<Ask> {
        let info = self.info(facts, item)?;
        let p = ui.painter();
        let y = rect.center().y;
        let alone = info.version.is_some();
        let grouped = self.grouped(facts);
        let tight = !self.get() && facts.look.rows == Rows::Compact && !grouped;
        let mut x = rect.left() + if grouped { 3. } else { 0.6 } * u;
        if grouped {
            let line = rect.with_max_x(rect.left() + 2. * u);
            p.rect_filled(line.shrink2(vec2(0.9 * u, 0.6 * u)), 0.1 * u, CONTROL);
        } else {
            let size = match (alone, tight) {
                (true, false) => vec2(4., 4.),
                (false, false) => vec2(6.2, 4.),
                (true, true) => vec2(2.8, 2.8),
                (false, true) => vec2(4.4, 2.8),
            } * u;
            let art = Rect::from_min_size(pos2(x, y - size.y * 0.5), size);
            paint_art(p, art, 0.5 * u, cover);
            x = art.right() + 1.2 * u;
        }
        let mut right = rect.right() - 0.8 * u;
        let mut ask = None;
        if self.get() {
            let (left, wanted) = self.state(ui, pos2(right, y), 8., u, facts, item);
            ask = wanted;
            right = left - 1.2 * u;
        }
        // The least useful numbers leave first when there is little room.
        let room = rect.width() / u;
        let small = Label::new(1.45 * u, SECONDARY).tabular();
        if room > 74. {
            small.at(p, pos2(right, y), Align2::RIGHT_CENTER, &info.tempo());
            right -= 8.2 * u;
        }
        if room > 60. {
            small.at(p, pos2(right, y), Align2::RIGHT_CENTER, &info.length());
            right -= 5.8 * u;
        }
        if alone {
            if let Some(stars) = info.stars() {
                right = star(p, pos2(right, y), u, stars, 1.4);
            }
        } else if facts.look.spread == Spread::Range {
            right = range(p, pos2(right, y), u, &info, 1.3);
        } else {
            right -= 15.4 * u;
            self.marks(ui, pos2(right, y), 15.4 * u, u, 0.8, &info, hit);
        }
        right -= 1.2 * u;
        if over {
            let start = pos2(right - 1.5 * u, y);
            let step = vec2(-3.2 * u, 0.);
            let (left, wanted) = self.deeds(ui, start, step, u, facts, item);
            ask = wanted.or(ask);
            right = left + 0.2 * u;
        }
        if let Some(tag) = self.tag(facts, item).filter(|_| room > 66.) {
            let label = Label::new(1.35 * u, SECONDARY);
            let width = (label.measure(ui.ctx(), &tag).x + 4. * u).min(15. * u);
            let cell = Rect::from_min_size(pos2(right - width, y - 1.15 * u), vec2(width, 2.3 * u));
            Panel::new(TAG)
                .rounded(1.15 * u)
                .paint(p, Region::new(cell));
            drawing::FOLDER.paint(p, super::left(cell, 1.7 * u), 1.4 * u, SECONDARY, 0.);
            let at = super::left(cell, 3. * u);
            queue::line(p, at, cell.right() - 0.9 * u, label, &tag);
            right = cell.left() - 1.2 * u;
        }
        let saved = match item {
            Item::Map(row) => self.saved(facts, row).map(mods::labels),
            _ => None,
        };
        // A title keeps at least half of what is left.
        let chips = |at: Pos2, right: f32| {
            if let Some(codes) = &saved {
                let chips = chips::Chips::new(p.ctx(), u, codes, right - at.x, usize::MAX);
                chips.paint(p, at.x, at.y);
            }
        };
        let need = saved.as_ref().map_or(0., |codes| {
            let half = 0.5 * (right - x);
            chips::Chips::new(p.ctx(), u, codes, half, usize::MAX).width(p.ctx()) + 0.8 * u
        });
        let title = Label::new(if tight { 1.5 } else { 1.65 } * u, TEXT).bold();
        let under = Label::new(1.4 * u, SECONDARY);
        let by = format!("{} · {}", info.artist, info.creator);
        let reason = match item {
            Item::Map(row) => self.why.get(&row).map(|play| format!(" · {}", play.said())),
            _ => None,
        };
        let why = |at: Pos2, right: f32| {
            if let Some(text) = &reason {
                queue::line(p, at, right, under.ink(PINK), text);
            }
        };
        let version = |at: Pos2, right: f32| {
            let mut x = at.x;
            if let Some(version) = info.version {
                x = queue::line(p, at, right, under.ink(TEXT).weight(600), version);
                x = queue::line(p, pos2(x, at.y), right, under, " · ");
            }
            x = queue::line(p, pos2(x, at.y), right, under, &by);
            why(pos2(x, at.y), right);
        };
        if grouped {
            let name = Label::new(1.55 * u, TEXT).weight(600);
            let end = queue::line(p, pos2(x, y), right - need, name, info.version?);
            chips(pos2(end + u, y), right);
            why(pos2(end + need, y), right);
        } else if tight {
            let most = x + 0.6 * (right - x);
            let end = queue::line(p, pos2(x, y), most - need, title, info.title);
            chips(pos2(end + 0.8 * u, y), right);
            version(pos2(end + need + 1.2 * u, y), right);
        } else {
            let at = pos2(x, y - 1.05 * u);
            let end = queue::line(p, at, right - need, title, info.title);
            chips(pos2(end + 0.8 * u, at.y), right);
            version(pos2(x, y + 1.05 * u), right);
        }
        ask
    }

    #[allow(clippy::too_many_arguments)]
    fn card(
        &self,
        ui: &Ui,
        rect: Rect,
        u: f32,
        facts: &Facts<'_>,
        item: Item,
        over: bool,
        cover: Option<lazer::Cover>,
        hit: &Press,
    ) -> Option<Ask> {
        let info = self.info(facts, item)?;
        let p = ui.painter();
        let art = rect.with_max_x(rect.left() + 11. * u);
        let mut shape = Panel::new(NO_ART).corners([0.7 * u, 0., 0., 0.7 * u]);
        if let Some(cover) = cover {
            shape = shape.picture(picture(cover));
        }
        shape.paint(p, Region::new(art));
        let x = art.right() + 1.4 * u;
        let right = rect.right() - 4.8 * u;
        let row = |at: f32| pos2(x, rect.top() + at * u);
        let title = Label::new(1.65 * u, TEXT).bold();
        queue::line(p, row(2.05), right, title, info.title);
        let small = Label::new(1.45 * u, SECONDARY);
        queue::line(p, row(4.15), right, small, info.artist);
        let foot = 9.05;
        match info.version {
            Some(version) => queue::line(p, row(6.1), right, small.ink(TEXT).bold(), version),
            None => {
                let by = fill("lib.mapped", &[("name", &info.creator)]);
                queue::line(p, row(6.1), right, small, &by)
            }
        };
        let mut at = row(foot);
        if let Some(name) = status::label(info.status) {
            let (fill, ink) = status::colors(info.status);
            at.x = map_panel::pill(p, at, u, name, 1.1, fill, ink) + 0.9 * u;
        }
        let label = Label::new(1.35 * u, SECONDARY).tabular();
        let bpm = info.bpm.map_or(String::new(), |bpm| format!(" · {bpm:.0}"));
        let text = format!("{}{bpm}", info.length());
        let room = right - label.measure(ui.ctx(), &text).x - 0.9 * u;
        if let Some(stars) = info.stars().filter(|_| info.version.is_some()) {
            let width = star_width(ui.ctx(), u, stars, 1.25);
            star(p, at + vec2(width, 0.), u, stars, 1.25);
            at.x += width + 0.9 * u;
            if let Item::Map(row) = item
                && let Some(mods) = self.saved(facts, row)
            {
                let codes = mods::labels(mods);
                let chips = chips::Chips::new(ui.ctx(), u, &codes, room - at.x, 3);
                at.x = chips.paint(p, at.x, at.y) + 0.9 * u;
            }
        } else if facts.look.spread == Spread::Range {
            let width = range_width(ui.ctx(), u, &info, 1.25);
            range(p, at + vec2(width, 0.), u, &info, 1.25);
            at.x += width + 0.9 * u;
        } else {
            at.x = self.marks(ui, at, room - at.x, u, 0.7, &info, hit) + 0.9 * u;
        }
        queue::line(p, at, right + 0.4 * u, label, &text);
        // Its state above, what it can do below.
        let side = rect.right() - 0.8 * u;
        let up = pos2(side, rect.top() + 2.1 * u);
        let (_, mut ask) = self.state(ui, up, 3., u, facts, item);
        if over {
            let start = pos2(side - 1.5 * u, rect.bottom() - 2.1 * u);
            let step = vec2(0., -3.1 * u);
            ask = self.deeds(ui, start, step, u, facts, item).1.or(ask);
        }
        ask
    }

    /// One mark for each difficulty, or their number when there are many.
    /// Returns the right side.
    #[allow(clippy::too_many_arguments)]
    fn marks(
        &self,
        ui: &Ui,
        at: Pos2,
        room: f32,
        u: f32,
        wide: f32,
        info: &Info<'_>,
        hit: &Press,
    ) -> f32 {
        let p = ui.painter();
        let mut x = at.x;
        let step = (wide + 0.3) * u;
        let modes = info.charts.windows(2).filter(|w| w[0].2 != w[1].2).count() + 1;
        let whole = info.charts.len() as f32 * step + modes as f32 * 2.4 * u;
        let short = info.charts.len() > 12 || whole > room + 0.5 * u;
        let pointer = ui.ctx().pointer_hover_pos();
        let label = Label::new(1.4 * u, TEXT).bold().tabular();
        for part in info.charts.chunk_by(|a, b| a.2 == b.2) {
            topbar::mode_icon(p, pos2(x + 0.85 * u, at.y), 1.7 * u, part[0].2, SECONDARY);
            x += 2.2 * u;
            if short {
                let text = part.len().to_string();
                let drawn = label.at(p, pos2(x, at.y), Align2::LEFT_CENTER, &text);
                x = drawn.right() + 0.7 * u;
                continue;
            }
            for (name, stars, _) in part {
                let size = vec2(wide, wide + 1.) * u;
                let mark = Rect::from_min_size(pos2(x, at.y - size.y * 0.5), size);
                let fill = stars.map_or(NO_ART, carousel::star_color);
                Panel::new(fill)
                    .rounded(0.3 * u)
                    .paint(p, Region::new(mark));
                if pointer.is_some_and(|q| mark.expand(0.15 * u).contains(q)) {
                    let stars = stars.map_or(String::new(), |s| format!("  ★ {s:.2}"));
                    kit::tip(ui, hit, u, &format!("{name}{stars}"));
                }
                x += step;
            }
            x += 0.2 * u;
        }
        x
    }

    /// The other folders of the collection where it is.
    fn tag(&self, facts: &Facts<'_>, item: Item) -> Option<String> {
        let Item::Map(row) = item else { return None };
        let here = self.node()?;
        let root = items::root(facts.nodes, here)?.id;
        let mut folders = facts.nodes.iter().filter(|node| {
            node.parent.is_some()
                && node.id != here
                && node.own.contains(&row)
                && items::inside(facts.nodes, node.id, root)
        });
        let first = &folders.next()?.name;
        let rest = folders.count();
        Some(if rest > 0 {
            format!("{first} +{rest}")
        } else {
            first.clone()
        })
    }
}

pub(super) fn picture(cover: lazer::Cover) -> Picture {
    Picture {
        texture: cover.texture,
        size: cover.size,
        tint: Gradient::vertical(Color32::WHITE, Color32::WHITE),
    }
}
pub(super) fn paint_art(p: &Painter, rect: Rect, round: f32, cover: Option<lazer::Cover>) {
    let mut shape = Panel::new(NO_ART).rounded(round);
    if let Some(cover) = cover {
        shape = shape.picture(picture(cover));
    }
    shape.paint(p, Region::new(rect));
}

fn star_width(ctx: &Context, u: f32, stars: f64, size: f32) -> f32 {
    map_panel::pill_width(ctx, u, &format!("★ {stars:.2}"), size)
}
/// From its right side. Returns its left side.
pub(super) fn star(p: &Painter, at: Pos2, u: f32, stars: f64, size: f32) -> f32 {
    let text = format!("★ {stars:.2}");
    let left = at.x - map_panel::pill_width(p.ctx(), u, &text, size);
    let (fill, ink) = (carousel::star_color(stars), star_ink(stars));
    map_panel::pill(p, pos2(left, at.y), u, &text, size, fill, ink);
    left
}
/// The easiest and the hardest.
fn ends(info: &Info<'_>) -> Option<(f64, f64)> {
    let stars = || info.charts.iter().filter_map(|chart| chart.1);
    Some((stars().reduce(f64::min)?, stars().reduce(f64::max)?))
}
fn range_width(ctx: &Context, u: f32, info: &Info<'_>, size: f32) -> f32 {
    match ends(info) {
        None => 0.,
        Some((low, high)) if high - low < 0.005 => star_width(ctx, u, high, size),
        Some((low, high)) => {
            star_width(ctx, u, low, size) + star_width(ctx, u, high, size) + 1.8 * u
        }
    }
}
fn range(p: &Painter, at: Pos2, u: f32, info: &Info<'_>, size: f32) -> f32 {
    let Some((low, high)) = ends(info) else {
        return at.x;
    };
    let left = star(p, at, u, high, size);
    if high - low < 0.005 {
        return left;
    }
    let dash = Label::new(1.4 * u, SECONDARY);
    dash.at(p, pos2(left - 0.9 * u, at.y), Align2::CENTER_CENTER, "–");
    star(p, pos2(left - 1.8 * u, at.y), u, low, size)
}
