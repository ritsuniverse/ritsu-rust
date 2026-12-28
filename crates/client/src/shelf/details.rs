//! What is selected: its difficulties, what can be done with it and where it
//! already is. In a column on the right, or under its row.
use super::*;
use drag::{Drag, What};
use egui::{Align2, PointerButton, Sense, Vec2};
use head::lasting;
use ritsu_framework::ui::{
    Label, Panel, Region,
    kit::{Button, Kind, Scroll},
    press, press_with,
};
use rows::{Info, paint_art, picture, star};

const UNDER: Color32 = Color32::from_rgb(20, 19, 28);
const DANGER: Color32 = Color32::from_rgb(255, 125, 140);
const BUTTON: f32 = 4.28;

/// One difficulty of the details.
struct Chart<'a> {
    name: &'a str,
    stars: Option<f64>,
    mode: Ruleset,
    /// In the library.
    row: Option<usize>,
}

impl Shelf {
    fn charts<'a>(&'a self, facts: &'a Facts<'_>, item: Item, info: &Info<'a>) -> Vec<Chart<'a>> {
        let rows = match item {
            Item::Map(row) => self
                .sets
                .of(row)
                .map_or(&[][..], |set| &self.sets.list[set]),
            _ => self.local(item),
        };
        if rows.is_empty() {
            let chart = |&(name, stars, mode): &(&'a str, _, _)| Chart {
                name,
                stars,
                mode,
                row: None,
            };
            return info.charts.iter().map(chart).collect();
        }
        let chart = |&row: &usize| {
            let map = &facts.maps[row];
            Chart {
                name: &map.version,
                stars: map.difficulty.map(|d| d.stars),
                mode: facts.mode,
                row: Some(row),
            }
        };
        rows.iter().map(chart).collect()
    }
    /// Where any of its difficulties is.
    fn homes<'a>(&self, facts: &'a Facts<'_>, item: Item) -> Vec<&'a Row> {
        let set = match item {
            Item::Map(row) => self.sets.of(row).map_or(item, Item::Set),
            _ => item,
        };
        items::homes(facts.nodes, self.local(set))
    }

    pub(super) fn details(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        u: f32,
        facts: &Facts<'_>,
    ) -> Option<Ask> {
        let shape = Panel::new(BACKGROUND);
        // Nothing behind it answers.
        ui.interact(area, Id::new("library-details-back"), Sense::click());
        shape.paint(ui.painter(), Region::new(area));
        spot::mark(ui.ctx(), "library.details", area, Form::Upright);
        let chosen = self.picked.of(&self.list);
        let id = Id::new("library-details");
        let mut scroll = Scroll::load(ui, id);
        let what = Id::new(&chosen);
        // Another selection starts from its top.
        let seen = id.with("what");
        if ui.data(|d| d.get_temp::<Id>(seen)) != Some(what) {
            scroll.set(0.);
            ui.data_mut(|d| d.insert_temp(seen, what));
        }
        scroll.update(ui, id, area, self.tall, u);
        let mut child = inside(ui, area);
        let origin = area.min - vec2(0., scroll.offset());
        scroll.save(ui, id);
        let (bottom, mut ask) = match chosen[..] {
            [] => {
                let label = Label::new(1.6 * u, SECONDARY);
                let mut at = pos2(area.center().x, area.top() + 8. * u);
                for line in label.lines(ui.ctx(), tr("lib.nothing"), 34. * u) {
                    label.at(ui.painter(), at, Align2::CENTER_CENTER, &line);
                    at.y += 2.4 * u;
                }
                (at.y, None)
            }
            [item] => self.alone(&mut child, origin, area.width(), u, facts, item),
            _ => self.several(&child, origin, area.width(), u, facts, &chosen),
        };
        self.tall = bottom - origin.y + 3. * u;
        let at = pos2(area.right() - 2.8 * u, area.top() + 2.8 * u);
        let back = Rect::from_center_size(at, Vec2::splat(3.6 * u));
        Panel::new(BACKGROUND.gamma_multiply(0.85))
            .rounded(0.8 * u)
            .paint(ui.painter(), Region::new(back));
        let shut = Id::new("library-shut");
        let tip = tr("lib.close");
        if queue::icon(ui, shut, at, u, drawing::CROSS, TEXT, tip).clicked {
            self.shut = true;
            self.picked.clear();
            ask = None;
        }
        ask
    }

    fn alone(
        &mut self,
        ui: &mut Ui,
        origin: Pos2,
        width: f32,
        u: f32,
        facts: &Facts<'_>,
        item: Item,
    ) -> (f32, Option<Ask>) {
        let cover = self.cover(ui.ctx(), facts, item);
        let art = Rect::from_min_size(origin, vec2(width, 19. * u));
        paint_art(ui.painter(), art, 0., cover);
        let Some(info) = self.info(facts, item) else {
            return (art.bottom(), None);
        };
        let (left, right) = (origin.x + 2. * u, origin.x + width - 2. * u);
        let p = ui.painter().clone();
        let mut y = art.bottom() + 1.4 * u;
        let title = Label::new(2.3 * u, TEXT).weight(800);
        for line in title
            .lines(ui.ctx(), info.title, right - left)
            .iter()
            .take(3)
        {
            y += 2.76 * u;
            queue::line(&p, pos2(left, y - 1.38 * u), right, title, line);
        }
        let small = Label::new(1.6 * u, SECONDARY);
        let by = fill(
            "lib.by",
            &[("artist", &info.artist), ("name", &info.creator)],
        );
        y += 0.3 * u;
        for line in small.lines(ui.ctx(), &by, right - left).iter().take(3) {
            y += 2.1 * u;
            queue::line(&p, pos2(left, y - 1.05 * u), right, small, line);
        }
        y += 2.2 * u;
        let mut x = left;
        if let Some(name) = status::label(info.status) {
            let (fill, ink) = status::colors(info.status);
            x = map_panel::pill(&p, pos2(x, y), u, name, 1.25, fill, ink) + 1.2 * u;
        }
        let plain = Label::new(1.6 * u, TEXT).tabular();
        x = queue::line(&p, pos2(x, y), right, plain, &info.length()) + 1.2 * u;
        if info.bpm.is_some() {
            queue::line(&p, pos2(x, y), right, plain, &info.tempo());
        }
        y += 2.4 * u;
        let charts = self.charts(facts, item, &info);
        let (next, picked) = self.difficulties(ui, pos2(left, y), right - left, u, facts, &charts);
        y = next + 1.2 * u;
        let mut ask = None;
        if let Some((next, wanted)) =
            self.saved_with(ui, pos2(left, y), right - left, u, facts, item)
        {
            y = next + 1.4 * u;
            ask = wanted;
        }
        let (next, wanted) = self.buttons(ui, pos2(left, y), right - left, u, facts, item);
        ask = wanted.or(ask);
        let (y, home) = self.links(ui, pos2(left, next), right, u, facts, item);
        self.follow_details(ui, picked, home);
        (y, ask)
    }

    /// Of what was drawn from a borrowed part of the list.
    fn follow_details(&mut self, ui: &Ui, picked: Option<Picking>, home: Option<u64>) {
        match picked {
            Some(Picking::Row(row)) => {
                self.row = Some(row);
                // In a collection, the lines are difficulties.
                let item = Item::Map(row);
                if self.list.contains(&item) {
                    self.pick(item, Pick::Only);
                }
            }
            Some(Picking::Drag(row)) => {
                self.drag = Some(Drag::new(What::Items(vec![Item::Map(row)])));
                ui.ctx().request_repaint();
            }
            Some(Picking::Menu(row, at)) => {
                self.ask(ui.ctx(), menus::Subject::Items(vec![Item::Map(row)]), at);
            }
            None => {}
        }
        if let Some(home) = home {
            let row = self.row;
            self.go(Place::Node(home));
            self.row = row;
        }
    }

    fn difficulties(
        &self,
        ui: &Ui,
        at: Pos2,
        width: f32,
        u: f32,
        facts: &Facts<'_>,
        charts: &[Chart<'_>],
    ) -> (f32, Option<Picking>) {
        let mut picked = None;
        let mut y = at.y;
        let one = self.picked.last.and_then(|item| match item {
            Item::Map(row) => Some(row),
            _ => self.row,
        });
        let modes = charts.windows(2).any(|pair| pair[0].mode != pair[1].mode);
        for (index, chart) in charts.iter().enumerate() {
            let rect = Rect::from_min_size(pos2(at.x - 0.8 * u, y), vec2(width + 1.6 * u, 4. * u));
            y += 4. * u;
            if !ui.is_rect_visible(rect) {
                continue;
            }
            let shape = Panel::new(SURFACE).rounded(0.6 * u);
            let p = ui.painter();
            let mut x = rect.left() + 0.8 * u;
            let right = rect.right() - 0.8 * u;
            let me = chart.row.is_some() && chart.row == one;
            if let Some(row) = chart.row {
                let id = Id::new(("library-chart", row));
                let hit = press_with(ui, id, &shape, rect, Sense::click_and_drag());
                if me {
                    let edge = ritsu_framework::ui::Gradient::start(PINK, RAISED, rect, 0.3 * u);
                    let panel = Panel::new(RAISED).rounded(0.6 * u).gradient(edge);
                    panel.paint(p, Region::new(rect));
                } else {
                    let fill = SURFACE.gamma_multiply(hit.hover);
                    Panel::new(fill)
                        .rounded(0.6 * u)
                        .paint(p, Region::new(rect));
                }
                hit.ring(p, shape, rect, u);
                if hit.clicked {
                    picked = Some(Picking::Row(row));
                }
                if hit.secondary {
                    let at = ui.input(|i| i.pointer.latest_pos());
                    picked = Some(Picking::Menu(row, at.unwrap_or(rect.center())));
                }
                if self.drag.is_none() && hit.response.drag_started_by(PointerButton::Primary) {
                    picked = Some(Picking::Drag(row));
                }
            }
            if index + 1 < charts.len() && !me {
                let line = rect.with_min_y(rect.bottom() - (0.1 * u).max(1.));
                p.rect_filled(line, 0., Color32::from_rgba_premultiplied(18, 18, 18, 18));
            }
            let middle = rect.center().y;
            if modes {
                topbar::mode_icon(
                    p,
                    pos2(x + 0.85 * u, middle),
                    1.7 * u,
                    chart.mode,
                    SECONDARY,
                );
                x += 2.5 * u;
            }
            if let Some(stars) = chart.stars {
                let text = format!("★ {stars:.2}");
                let wide = map_panel::pill_width(ui.ctx(), u, &text, 1.4);
                star(p, pos2(x + wide, middle), u, stars, 1.4);
                x += wide + u;
            }
            let mut end = right;
            let small = Label::new(1.45 * u, SECONDARY).tabular();
            match chart.row.map(|row| facts.best.get(&row)) {
                None => {}
                Some(None) => {
                    let drawn = small.at(
                        p,
                        pos2(right, middle),
                        Align2::RIGHT_CENTER,
                        tr("lib.not_played"),
                    );
                    end = drawn.left() - u;
                }
                Some(Some((grade, accuracy))) => {
                    let text = song_select::modern::stats::percent(*accuracy);
                    let drawn = small.at(p, pos2(right, middle), Align2::RIGHT_CENTER, &text);
                    let at = pos2(right - 11.6 * u, middle);
                    let at = pos2(at.x.min(drawn.left() - 4.6 * u), middle);
                    map_panel::grade_pill(p, at, u, grade);
                    end = at.x - u;
                }
            }
            queue::line(
                p,
                pos2(x, middle),
                end,
                Label::new(1.6 * u, TEXT),
                chart.name,
            );
        }
        (y, picked)
    }

    /// The mods kept with a difficulty of a collection.
    fn saved_with(
        &self,
        ui: &Ui,
        at: Pos2,
        width: f32,
        u: f32,
        facts: &Facts<'_>,
        item: Item,
    ) -> Option<(f32, Option<Ask>)> {
        let Item::Map(row) = item else { return None };
        let mods = self.saved(facts, row)?;
        let name = tr("lib.use_mods");
        let wide = Label::new(1.7 * u, TEXT).bold().measure(ui.ctx(), name).x + 2.6 * u;
        let button = Rect::from_min_size(pos2(at.x + width - wide, at.y), vec2(wide, 3.4 * u));
        let y = button.center().y;
        let small = Label::new(1.5 * u, SECONDARY);
        let x = queue::line(
            ui.painter(),
            pos2(at.x, y),
            button.left(),
            small,
            tr("lib.saved_with"),
        );
        let codes = mods::labels(mods);
        let room = button.left() - x - 1.8 * u;
        let chips = chips::Chips::new(ui.ctx(), u, &codes, room, usize::MAX);
        chips.paint(ui.painter(), x + 0.9 * u, y);
        let hit = Button::new(name, Kind::Normal).show(ui, Id::new("library-mods"), button, u);
        Some((
            button.bottom(),
            hit.clicked.then(|| Ask::Mods(mods.clone())),
        ))
    }

    fn buttons(
        &mut self,
        ui: &Ui,
        at: Pos2,
        width: f32,
        u: f32,
        facts: &Facts<'_>,
        item: Item,
    ) -> (f32, Option<Ask>) {
        let mut y = at.y;
        let mut button = |name: &str, button: Button<'_>| {
            let rect = Rect::from_min_size(pos2(at.x, y), vec2(width, BUTTON * u));
            y = rect.bottom() + 0.8 * u;
            let hit = button.show(ui, Id::new(("library-do", name)), rect, u);
            hit.clicked.then_some(rect)
        };
        let primary = |name| Button::new(name, Kind::Primary);
        let normal = |name| Button::new(name, Kind::Normal);
        let mut ask = None;
        let far = self.remote(&[item]);
        if let Some(id) = far.first() {
            let coming = facts.running.iter().any(|run| run.id == *id);
            let name = if coming {
                tr("get.coming")
            } else {
                tr("get.download")
            };
            if button("download", primary(name).enabled(!coming)).is_some() {
                ask = Some(Ask::Download(far));
            }
            let ear = self.media(item);
            let name = if ear.is_some() && self.shop.ear == ear {
                tr("get.stop")
            } else {
                tr("get.listen")
            };
            if button("listen", normal(name)).is_some() {
                ask = Some(Ask::Listen(ear));
            }
            return (y, ask);
        }
        if button("show", primary(tr("lib.show"))).is_some() {
            ask = self.one(item).map(Ask::Show);
        }
        if button("queue", normal(tr("lib.add_queue"))).is_some() {
            ask = Some(Ask::Queue(self.played(&[item])));
        }
        if let Some(rect) = button("collections", normal(tr("lib.collections_menu"))) {
            let rows = self.every(&[item]);
            self.ask(
                ui.ctx(),
                menus::Subject::Collections(rows),
                rect.left_bottom(),
            );
        }
        (y, ask)
    }

    fn links(
        &self,
        ui: &Ui,
        at: Pos2,
        right: f32,
        u: f32,
        facts: &Facts<'_>,
        item: Item,
    ) -> (f32, Option<u64>) {
        let homes = self.homes(facts, item);
        if homes.is_empty() {
            return (at.y, None);
        }
        let p = ui.painter();
        let title = Label::new(1.4 * u, SECONDARY).weight(800);
        title.at(
            p,
            pos2(at.x, at.y + 1.9 * u),
            Align2::LEFT_CENTER,
            tr("lib.in"),
        );
        let mut y = at.y + 3.4 * u;
        let mut go = None;
        for node in homes {
            let text = facts.path(node);
            let label = Label::new(1.6 * u, LILAC);
            let wide = label.measure(ui.ctx(), &text).x.min(right - at.x);
            let rect = Rect::from_min_size(pos2(at.x, y), vec2(wide, 2.6 * u));
            y = rect.bottom() + 0.2 * u;
            let shape = Panel::new(SURFACE).rounded(0.4 * u);
            let hit = press(ui, Id::new(("library-home", node.id)), &shape, rect);
            queue::line(p, rect.left_center(), rect.right() + 0.1 * u, label, &text);
            if hit.hover > 0. {
                let y = rect.center().y + 0.95 * u;
                let ink = LILAC.gamma_multiply(hit.hover);
                p.hline(rect.x_range(), y, egui::Stroke::new(0.12 * u, ink));
            }
            hit.ring(p, shape, rect, u);
            if hit.clicked {
                go = Some(node.id);
            }
        }
        (y, go)
    }

    fn several(
        &mut self,
        ui: &Ui,
        origin: Pos2,
        width: f32,
        u: f32,
        facts: &Facts<'_>,
        chosen: &[Item],
    ) -> (f32, Option<Ask>) {
        // Up to four covers, each beatmap once.
        let mut seen = vec![];
        let mut arts = vec![];
        for item in chosen {
            let of = match item {
                Item::Map(row) => self.sets.of(*row).map_or(*item, Item::Set),
                _ => *item,
            };
            if !seen.contains(&of) {
                seen.push(of);
                arts.push(*item);
                if arts.len() == 4 {
                    break;
                }
            }
        }
        let gap = 0.4 * u;
        let whole = Rect::from_min_size(origin, vec2(width, 19. * u));
        let half = (whole.size() - Vec2::splat(gap)) * 0.5;
        let corner = |x: usize, y: usize, size: Vec2| {
            let step = vec2(x as f32, y as f32) * (half + Vec2::splat(gap));
            Rect::from_min_size(origin + step, size)
        };
        let tall = vec2(half.x, whole.height());
        let long = vec2(whole.width(), half.y);
        let places = match arts.len() {
            0 | 1 => vec![whole],
            2 => vec![corner(0, 0, tall), corner(1, 0, tall)],
            3 => vec![corner(0, 0, long), corner(0, 1, half), corner(1, 1, half)],
            _ => (0..4).map(|i| corner(i % 2, i / 2, half)).collect(),
        };
        for (item, rect) in arts.into_iter().zip(places) {
            let cover = self.cover(ui.ctx(), facts, item);
            let mut shape = Panel::new(Color32::from_rgb(68, 68, 68));
            if let Some(cover) = cover {
                shape = shape.picture(picture(cover));
            }
            shape.paint(ui.painter(), Region::new(rect));
        }
        let (left, right) = (origin.x + 2. * u, origin.x + width - 2. * u);
        let p = ui.painter();
        let mut y = whole.bottom() + 2.8 * u;
        let title = Label::new(2.3 * u, TEXT).weight(800);
        let name = if matches!(chosen[0], Item::Map(_)) {
            count("lib.selected_difficulties", chosen.len())
        } else {
            count("lib.selected_beatmaps", chosen.len())
        };
        queue::line(p, pos2(left, y), right, title, &name);
        y += 2.7 * u;
        let infos: Vec<_> = chosen
            .iter()
            .filter_map(|item| self.info(facts, *item))
            .collect();
        // A beatmap is played one difficulty at a time.
        let length: f64 = infos.iter().map(|info| info.ms).sum();
        let stars = || {
            infos
                .iter()
                .flat_map(|info| info.charts.iter().filter_map(|c| c.1))
        };
        let mut text = lasting(length);
        if let (Some(low), Some(high)) = (stars().reduce(f64::min), stars().reduce(f64::max)) {
            let (low, high) = (format!("{low:.2}"), format!("{high:.2}"));
            text += &format!(
                " · ★ {}",
                fill("lib.from_to", &[("low", &low), ("high", &high)])
            );
        }
        drop(infos);
        queue::line(
            p,
            pos2(left, y),
            right,
            Label::new(1.6 * u, SECONDARY),
            &text,
        );
        y += 2.1 * u;
        let mut ask = None;
        let far = self.remote(chosen);
        let near = self.every(chosen);
        let mut button = |name: &str, kind, ink: Option<Color32>, key: &str| {
            let rect = Rect::from_min_size(pos2(left, y), vec2(right - left, BUTTON * u));
            y = rect.bottom() + 0.8 * u;
            let mut button = Button::new(name, kind);
            if let Some(ink) = ink {
                button = button.color(CONTROL, ink);
            }
            let hit = button.show(ui, Id::new(("library-do", key)), rect, u);
            hit.clicked.then_some(rect)
        };
        if !far.is_empty()
            && button(
                &count("get.download_many", far.len()),
                Kind::Primary,
                None,
                "download",
            )
            .is_some()
        {
            ask = Some(Ask::Download(far.clone()));
        }
        if !near.is_empty() {
            let kind = if far.is_empty() {
                Kind::Primary
            } else {
                Kind::Normal
            };
            if button(tr("lib.add_queue"), kind, None, "queue").is_some() {
                ask = Some(Ask::Queue(self.played(chosen)));
            }
            let menu = button(
                tr("lib.collections_menu"),
                Kind::Normal,
                None,
                "collections",
            );
            let node = self.node().and_then(|id| facts.node(id));
            if let Some(node) = node.filter(|node| node.query.is_none()) {
                let name = if node.parent.is_some() {
                    tr("lib.remove_folder")
                } else {
                    tr("lib.remove_collection")
                };
                if button(name, Kind::Normal, Some(DANGER), "remove").is_some() {
                    ask = self.remove(facts, near.clone());
                }
            }
            if let Some(rect) = menu {
                self.ask(
                    ui.ctx(),
                    menus::Subject::Collections(near),
                    rect.left_bottom(),
                );
            }
        }
        y += 1.9 * u;
        let small = Label::new(1.6 * u, SECONDARY);
        for line in small.lines(ui.ctx(), tr("lib.drag"), right - left) {
            small.at(p, pos2(left, y), Align2::LEFT_CENTER, &line);
            y += 2.1 * u;
        }
        (y, ask)
    }

    /// Of the details under a row, in units.
    pub(super) fn under_height(&self, facts: &Facts<'_>, item: Item) -> f32 {
        let set = match item {
            Item::Map(row) => self.sets.of(row).map_or(item, Item::Set),
            _ => item,
        };
        let count = match self.local(set).len() {
            0 => self.info(facts, item).map_or(0, |info| info.charts.len()),
            count => count,
        };
        let left = 1.8 + 4. * count as f32 + 1.2;
        let far = !self.remote(&[item]).is_empty();
        let mut right = 1.6 + (BUTTON + 0.8) * if far { 2. } else { 3. };
        if let Item::Map(row) = item
            && self.saved(facts, row).is_some()
        {
            right += 4.6;
        }
        let homes = self.homes(facts, item).len();
        if homes > 0 {
            right += 3.4 + 2.8 * homes as f32;
        }
        left.max(right) + 1.4
    }

    pub(super) fn under(
        &mut self,
        ui: &Ui,
        rect: Rect,
        u: f32,
        facts: &Facts<'_>,
        item: Item,
    ) -> Option<Ask> {
        ui.interact(rect, Id::new("library-under"), Sense::click());
        Panel::new(UNDER)
            .rounded(0.7 * u)
            .paint(ui.painter(), Region::new(rect));
        spot::mark(ui.ctx(), "library.details", rect, Form::Upright);
        let info = self.info(facts, item)?;
        let charts = self.charts(facts, item, &info);
        let side = (30. * u).min(rect.width() * 0.45);
        let x = rect.right() - 1.6 * u - side;
        let start = rect.min + vec2(1.6 * u, 1.8 * u);
        let wide = x - 3. * u - start.x;
        let (_, picked) = self.difficulties(ui, start, wide, u, facts, &charts);
        let mut at = pos2(x, rect.top() + 1.6 * u);
        let mut ask = None;
        if let Some((next, wanted)) = self.saved_with(ui, at, side, u, facts, item) {
            at.y = next + 1.2 * u;
            ask = wanted;
        }
        let (y, wanted) = self.buttons(ui, at, side, u, facts, item);
        ask = wanted.or(ask);
        let (_, home) = self.links(ui, pos2(x, y), x + side, u, facts, item);
        self.follow_details(ui, picked, home);
        ask
    }
}

/// What was done with one difficulty.
enum Picking {
    Row(usize),
    Drag(usize),
    Menu(usize, Pos2),
}
