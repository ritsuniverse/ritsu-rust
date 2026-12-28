//! Recent, favorite and pinned searches, adapted from Ritsu's
//! SearchHistoryControls and FilterControl (MIT).
use super::*;
use ritsu_framework::ui::{
    Grid, Label, Panel, Region,
    drawing::{self, Drawing},
    kit::{Button, Kind, Scroll},
    press_with,
};

const SETTLE: f64 = 1.5;
const LIMIT: usize = 30;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Pin {
    name: String,
    query: String,
    filters: Filters,
}

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Saved {
    pub(crate) orders: std::collections::BTreeMap<String, crate::commands::MenuOrder>,
    #[serde(skip)]
    pub(crate) dirty: bool,
    /// What was chosen in the search of everything, newest first.
    pub(crate) found: Vec<String>,
    recent: Vec<String>,
    favorites: Vec<String>,
    pins: Vec<Pin>,
    #[serde(skip)]
    seen: Option<String>,
    #[serde(skip)]
    pending: Option<f64>,
}

/// A filter that is still being written: "length<".
fn unfinished(query: &str) -> bool {
    query.ends_with(['<', '>', '=', ':'])
}

enum Choice {
    /// Takes it out of the recent searches.
    Forget(String),
    /// A favourite, or no longer one.
    Star(String),
    Query(String),
    Restore(usize),
    Pin,
    Unpin(usize),
    Clear,
}

impl Choice {
    /// The panel stays open: there may be more to tidy.
    fn stays(&self) -> bool {
        matches!(self, Self::Unpin(_) | Self::Forget(_) | Self::Star(_))
    }
}

impl Saved {
    /// Records a query once typing settles. Returns the remaining delay.
    fn observe(&mut self, query: &str, now: f64) -> Option<f64> {
        let query = query.trim();
        if self.seen.as_deref() != Some(query) {
            let first = self.seen.replace(query.into()).is_none();
            self.pending = (!first && !query.is_empty()).then_some(now + SETTLE);
        }
        let due = self.pending?;
        if now < due {
            return Some(due - now);
        }
        self.pending = None;
        if unfinished(query) {
            return None;
        }
        // The same search, written a little further.
        if self
            .recent
            .first()
            .is_some_and(|q| query.starts_with(q.as_str()))
        {
            self.recent.remove(0);
        }
        self.recent.retain(|q| q != query);
        self.recent.insert(0, query.into());
        self.recent.truncate(LIMIT);
        self.dirty = true;
        None
    }

    fn is_favorite(&self, query: &str) -> bool {
        self.favorites.iter().any(|q| q == query.trim())
    }

    fn toggle(&mut self, query: &str) {
        let query = query.trim();
        self.dirty = true;
        if self.is_favorite(query) {
            self.favorites.retain(|q| q != query);
        } else if !query.is_empty() {
            self.favorites.push(query.into());
        }
    }

    fn clear(&mut self) {
        self.pending = None;
        self.recent.clear();
        self.dirty = true;
    }

    /// What the panel says, from top to bottom.
    fn lines(&self) -> Vec<Line<'_>> {
        let mut lines = vec![];
        if !self.pins.is_empty() {
            lines.push(Line::Head(ritsu_lang::tr("saved.pinned"), false));
            let pins = self.pins.iter().enumerate();
            lines.extend(pins.map(|(i, pin)| Line::Pin(i, &pin.name)));
        }
        if !self.favorites.is_empty() {
            lines.push(Line::Head(ritsu_lang::tr("select.favourites"), false));
            lines.extend(self.favorites.iter().map(|q| Line::Search(q, true)));
        }
        let recent = self.recent.iter();
        let recent = recent.filter(|q| !unfinished(q) && !self.is_favorite(q));
        let recent: Vec<_> = recent.map(|q| Line::Search(q, false)).collect();
        if !recent.is_empty() {
            lines.push(Line::Head(ritsu_lang::tr("saved.recent"), true));
            lines.extend(recent);
        }
        lines
    }

    /// `room` is the height it can have. `keep` is whether there is something
    /// to pin.
    fn list(&self, ui: &mut Ui, room: f32, keep: bool) -> Option<Choice> {
        let u = Grid::new(ui.ctx().screen_rect()).unit;
        let lines = self.lines();
        let foot = if keep { 4.4 * u } else { 0. };
        let content = lines.iter().map(Line::height).sum::<f32>() * u;
        let none = lines.is_empty();
        let list = if none {
            5. * u
        } else {
            content.min(room - foot)
        };
        let (_, all) = ui.allocate_space(vec2(ui.available_width(), list + foot));
        let mut choice = None;
        if none {
            let cell = Region::new(all.with_max_y(all.top() + list));
            let label = Label::new(1.55 * u, SECONDARY);
            let text = ritsu_lang::tr("saved.nothing");
            label.paint(ui.painter(), cell, Align2::CENTER_CENTER, text);
        }
        let view = all.with_max_y(all.top() + list);
        let id = ui.id().with("searches");
        let mut scroll = Scroll::load(ui, id);
        scroll.update(ui, id, view, content, u);
        let bar = if content > list + 0.5 { 1.2 * u } else { 0. };
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(view));
        inside.set_clip_rect(view.intersect(ui.clip_rect()));
        let mut y = view.top() - scroll.offset();
        for (n, line) in lines.iter().enumerate() {
            let height = line.height() * u;
            let size = vec2(view.width() - bar, height);
            let rect = Rect::from_min_size(egui::pos2(view.left(), y), size);
            y += height;
            if rect.intersects(view) {
                choice = line.show(&inside, id.with(n), rect, u).or(choice);
            }
        }
        scroll.save(ui, id);
        if keep {
            let button = all.with_min_y(all.bottom() - 3.6 * u);
            let text = ritsu_lang::tr("saved.pin");
            let hit = Button::new(text, Kind::Normal).show(ui, id.with("pin"), button, u);
            if hit.clicked {
                choice = Some(Choice::Pin);
            }
        }
        choice
    }
}

/// One line of the panel.
enum Line<'a> {
    /// The recent ones can be cleared from there.
    Head(&'a str, bool),
    Pin(usize, &'a str),
    /// A favourite, or a recent one.
    Search(&'a str, bool),
}

impl Line<'_> {
    /// In units.
    fn height(&self) -> f32 {
        if matches!(self, Self::Head(..)) {
            3.
        } else {
            3.5
        }
    }

    fn show(&self, ui: &Ui, id: egui::Id, rect: Rect, u: f32) -> Option<Choice> {
        let p = ui.painter();
        let y = rect.center().y;
        let (icon, text) = match self {
            Self::Head(title, clears) => {
                let cell = Region::new(rect.with_min_x(rect.left() + 0.8 * u));
                let label = Label::new(1.4 * u, SECONDARY).bold();
                label.paint(p, cell, Align2::LEFT_CENTER, title);
                if !clears {
                    return None;
                }
                let name = ritsu_lang::tr("saved.clear");
                let wide = label.measure(ui.ctx(), name).x + 1.6 * u;
                let place = rect.with_min_x(rect.right() - wide);
                let shape = Panel::new(CONTROL).rounded(0.6 * u);
                let hit = press_with(ui, id, &shape, place, Sense::click());
                let ink = SECONDARY.lerp_to_gamma(TEXT, hit.hover);
                let label = Label::new(1.4 * u, ink).bold();
                label.paint(p, Region::new(place), Align2::CENTER_CENTER, name);
                hit.ring(p, shape, place, u);
                return hit.clicked.then_some(Choice::Clear);
            }
            Self::Pin(_, name) => (drawing::PIN, *name),
            Self::Search(query, true) => (drawing::STAR, *query),
            Self::Search(query, false) => (drawing::CLOCK, *query),
        };
        let back = rect.shrink2(vec2(0., 0.15 * u));
        let shape = Panel::new(CONTROL).rounded(0.7 * u);
        let hit = press_with(ui, id, &shape, back, Sense::click());
        Panel::new(CONTROL.gamma_multiply(hit.hover))
            .rounded(0.7 * u)
            .paint(p, Region::new(back));
        hit.ring(p, shape, back, u);
        let ink = if matches!(self, Self::Search(_, true)) {
            GOLD
        } else {
            SECONDARY
        };
        icon.paint(p, egui::pos2(rect.left() + 2. * u, y), 1.7 * u, ink, 0.);

        let small = |name: &str, x: f32, icon: Drawing, ink, tip| {
            let at = egui::pos2(rect.right() - x * u, y);
            crate::queue::icon(ui, id.with(name), at, u, icon, ink, tip).clicked
        };
        let tip = match self {
            Self::Pin(..) => ritsu_lang::tr("saved.unpin"),
            Self::Search(_, true) => ritsu_lang::tr("saved.remove"),
            _ => ritsu_lang::tr("saved.forget"),
        };
        let removes = small("remove", 1.8, drawing::CROSS, SECONDARY, tip) || hit.secondary;
        let mut right = rect.right() - 3.6 * u;
        if let Self::Search(query, false) = self {
            right -= 3.2 * u;
            let tip = ritsu_lang::tr("saved.add");
            if small("star", 5., drawing::STAR, SECONDARY, tip) {
                return Some(Choice::Star((*query).into()));
            }
        }
        let cell = rect.with_min_x(rect.left() + 4. * u).with_max_x(right);
        let label = Label::new(1.6 * u, TEXT);
        label.paint(p, Region::new(cell), Align2::LEFT_CENTER, text);
        // The right click undoes what put it there.
        match self {
            Self::Pin(i, _) if removes => Some(Choice::Unpin(*i)),
            Self::Pin(i, _) => hit.clicked.then_some(Choice::Restore(*i)),
            Self::Search(query, true) if removes => Some(Choice::Star((*query).into())),
            Self::Search(query, false) if removes => Some(Choice::Forget((*query).into())),
            Self::Search(query, _) => hit.clicked.then(|| Choice::Query((*query).into())),
            Self::Head(..) => None,
        }
    }
}

fn paint_star(p: &egui::Painter, center: egui::Pos2, s: f32, filled: bool, color: Color32) {
    let points: Vec<_> = (0..10)
        .map(|i| {
            let angle = (i as f32 / 5. - 0.5) * std::f32::consts::PI;
            let radius = if i % 2 == 0 { 7.5 } else { 3.4 };
            center + egui::Vec2::angled(angle) * radius * s
        })
        .collect();
    if filled {
        // A star is concave, so fill it as a fan around its center.
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(center, color);
        for &point in &points {
            mesh.colored_vertex(point, color);
        }
        for i in 0..10 {
            mesh.add_triangle(0, i + 1, (i + 1) % 10 + 1);
        }
        p.add(egui::Shape::mesh(mesh));
    }
    p.add(egui::Shape::closed_line(
        points,
        Stroke::new(1.3 * s, color),
    ));
}

impl SearchIndex {
    /// The favorite star and the searches listed below the field. `anchor` is the
    /// field, joined with its caption when that also opens the list.
    pub(super) fn saved_searches(
        &mut self,
        ui: &Ui,
        query: &mut String,
        anchor: &egui::Response,
        star: Rect,
        stable: bool,
        s: f32,
    ) {
        let mut saved = std::mem::take(&mut self.saved);
        if let Some(wait) = saved.observe(query, ui.input(|i| i.time)) {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(wait));
        }

        let blank = query.trim().is_empty();
        let sense = if blank {
            Sense::hover()
        } else {
            Sense::click()
        };
        let mut button = ui.interact(star, anchor.id.with("favorite"), sense);
        if !blank {
            button = button.on_hover_cursor(CursorIcon::PointingHand);
        }
        if button.clicked() {
            saved.toggle(query);
        }
        let favorite = saved.is_favorite(query);
        let label = if favorite {
            ritsu_lang::tr("saved.remove")
        } else {
            ritsu_lang::tr("saved.add")
        };
        button.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled() && !blank, label)
        });
        // Stable has no star there: it shows under the mouse or keyboard focus only.
        let shown =
            !stable || button.has_focus() || ui.rect_contains_pointer(anchor.rect.union(star));
        let alpha =
            ritsu_framework::ui::motion::toggle(ui.ctx(), button.id.with("shown"), shown, 0.15);
        if alpha > 0. {
            let color = if blank {
                TEXT.gamma_multiply(0.35)
            } else if favorite {
                Color32::from_rgb(255, 214, 77)
            } else if button.hovered() || button.has_focus() {
                BLUE
            } else {
                TEXT
            };
            let color = color.gamma_multiply(alpha);
            paint_star(ui.painter(), star.center(), s, favorite, color);
        }
        button.on_hover_text(ritsu_lang::fill("saved.complete", &[("what", &label)]));

        let id = anchor.id.with("saved");
        let suggesting = ui.memory(|m| m.is_popup_open(anchor.id.with("suggest")));
        if anchor.changed() {
            if ui.memory(|m| m.is_popup_open(id)) {
                ui.memory_mut(|m| m.close_popup());
            }
        } else if anchor.clicked() && !suggesting {
            ui.memory_mut(|m| m.open_popup(id));
        }
        let mut choice = None;
        let keep = !blank || self.filters != Filters::default();
        dropdown(ui, id, anchor, stable, |ui| {
            let screen = ui.ctx().screen_rect();
            let u = Grid::new(screen).unit;
            let room = (screen.bottom() - anchor.rect.bottom() - 3. * u).clamp(12. * u, 46. * u);
            choice = saved.list(ui, room, keep);
        });
        if let Some(choice) = choice {
            if !choice.stays() {
                ui.memory_mut(|m| m.close_popup());
            }
            match choice {
                Choice::Query(value) => *query = value,
                Choice::Restore(i) => self.restore(&saved.pins[i], query),
                Choice::Pin => self.pin(&mut saved, query),
                Choice::Unpin(i) => {
                    saved.pins.remove(i);
                    saved.dirty = true;
                }
                Choice::Clear => saved.clear(),
                Choice::Star(value) => saved.toggle(&value),
                Choice::Forget(value) => {
                    saved.recent.retain(|q| *q != value);
                    saved.dirty = true;
                }
            }
        }
        self.saved = saved;
    }

    fn pin(&self, saved: &mut Saved, query: &str) {
        let query = query.trim();
        let filters = self.filters;
        if saved
            .pins
            .iter()
            .any(|p| p.query == query && p.filters == filters)
        {
            return;
        }
        let mut parts = Vec::new();
        if !query.is_empty() {
            parts.push(query.to_owned());
        }
        let [lo, hi] = filters.stars.map(|v| f32::from(v) / 10.);
        if filters.stars != [0, 100] {
            parts.push(if filters.stars[1] == 100 {
                ritsu_lang::fill("saved.stars_from", &[("n", &format!("{lo:.1}"))])
            } else {
                ritsu_lang::fill(
                    "saved.stars",
                    &[("a", &format!("{lo:.1}")), ("b", &format!("{hi:.1}"))],
                )
            });
        }
        let [lo, hi] = filters.pp;
        if filters.pp != PP {
            parts.push(if hi == PP[1] {
                format!("{lo}+ pp")
            } else {
                format!("{lo}–{hi} pp")
            });
        }
        match filters.collection {
            Collection::Favorites => parts.push(ritsu_lang::tr("select.favourites").into()),
            Collection::Played => parts.push(ritsu_lang::tr("select.played").into()),
            Collection::Unplayed => parts.push(ritsu_lang::tr("select.unplayed").into()),
            Collection::Named(id) => {
                parts.extend(
                    self.named
                        .iter()
                        .find(|row| row.id == id)
                        .map(|row| row.path.clone()),
                );
            }
            Collection::All | Collection::Manage => {}
        }
        if parts.is_empty() {
            parts.push(ritsu_lang::tr("music.all").into());
        }
        saved.dirty = true;
        saved.pins.push(Pin {
            name: parts.join(" · "),
            query: query.into(),
            filters,
        });
    }

    fn restore(&mut self, pin: &Pin, query: &mut String) {
        let current = self.filters.collection;
        query.clone_from(&pin.query);
        self.filters = pin.filters;
        // As in Ritsu, a deleted collection leaves the current one selected.
        if let Collection::Named(id) = pin.filters.collection
            && !self.named.iter().any(|row| row.id == id)
        {
            self.filters.collection = current;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_searches_wait_for_typing_to_settle() {
        let mut saved = Saved::default();
        saved.observe("initial", 0.);
        saved.observe("initial", 9.);
        assert!(saved.recent.is_empty());
        saved.observe("a", 10.);
        saved.observe("ab ", 11.);
        assert_eq!(saved.observe("ab ", 12.), Some(0.5));
        assert!(saved.recent.is_empty());
        assert_eq!(saved.observe("ab ", 12.5), None);
        assert_eq!(saved.recent, ["ab"]);
    }

    #[test]
    fn recent_searches_are_unique_newest_first_and_bounded() {
        let mut saved = Saved::default();
        saved.observe("", 0.);
        for i in 0..32 {
            let now = f64::from(i) * 10. + 10.;
            saved.observe(&format!("q{i}"), now);
            saved.observe(&format!("q{i}"), now + 2.);
        }
        assert_eq!(saved.recent.len(), LIMIT);
        saved.observe("q20", 1000.);
        saved.observe("q20", 1002.);
        assert_eq!(saved.recent[..2], ["q20", "q31"]);
        assert_eq!(saved.recent.len(), LIMIT);
    }

    #[test]
    fn clearing_history_cancels_pending_and_keeps_favorites() {
        let mut saved = Saved::default();
        saved.toggle(" keep ");
        saved.toggle("  ");
        saved.observe("", 0.);
        saved.observe("old", 1.);
        saved.observe("old", 3.);
        saved.observe("new", 4.);
        assert_eq!(saved.recent, ["old"]);
        saved.clear();
        saved.observe("new", 9.);
        assert!(saved.recent.is_empty());
        assert_eq!(saved.favorites, ["keep"]);
        saved.toggle("keep");
        assert!(saved.favorites.is_empty());
    }

    #[test]
    fn pins_restore_filters_but_ignore_a_deleted_collection() {
        let mut index = SearchIndex::default();
        let mut saved = Saved::default();
        index.named = vec![ritsu_contracts::collections::Row {
            id: 7,
            path: "Farm".into(),
            ..Default::default()
        }];
        index.filters.stars = [40, 65];
        index.filters.sort = Sort::Bpm;
        index.filters.collection = Collection::Named(7);
        index.pin(&mut saved, " ar=9 ");
        index.pin(&mut saved, "ar=9");
        assert_eq!(saved.pins.len(), 1);
        assert_eq!(saved.pins[0].name, "ar=9 · 4.0–6.5 stars · Farm");
        let wanted = index.filters;
        index.filters = Filters::default();
        let mut query = String::new();
        index.restore(&saved.pins[0], &mut query);
        assert_eq!(query, "ar=9");
        assert!(index.filters == wanted);
        index.named.clear();
        index.filters = Filters::default();
        index.restore(&saved.pins[0], &mut query);
        assert!(index.filters.collection == Collection::All);
        assert_eq!(index.filters.stars, [40, 65]);
    }

    struct Bench {
        ctx: egui::Context,
        index: SearchIndex,
        query: String,
        wide: bool,
        time: f64,
    }

    impl Bench {
        fn frame(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
            self.time += 0.1;
            let ctx = self.ctx.clone();
            let size = if self.wide {
                vec2(1280., 720.)
            } else {
                vec2(700., 900.)
            };
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        let width = if self.wide { 640. } else { 605. };
                        let area = Rect::from_min_size(egui::Pos2::ZERO, vec2(width, 115.));
                        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(area));
                        self.index.header(&mut ui, &mut self.query, &[], 1, None);
                    });
            })
        }

        fn click(&mut self, pos: egui::Pos2) {
            self.click_with(pos, egui::PointerButton::Primary);
        }
        fn click_with(&mut self, pos: egui::Pos2, button: egui::PointerButton) {
            self.frame(vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                self.frame(vec![egui::Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    modifiers: Modifiers::NONE,
                }]);
            }
            self.frame(vec![]);
        }

        fn find(&mut self, label: &str) -> Option<egui::Pos2> {
            ritsu_framework::ui::painted(&self.ctx);
            self.frame(vec![]);
            let texts = ritsu_framework::ui::painted(&self.ctx);
            let shown = texts.iter().filter(|t| t.clip.contains(t.rect.center()));
            let found = shown.rev().find(|t| t.text == label)?;
            Some(found.rect.center())
        }

        fn press(&mut self, label: &str) {
            let pos = self
                .find(label)
                .unwrap_or_else(|| panic!("no {label}, wide={}", self.wide));
            self.click(pos);
        }
    }

    #[test]
    fn wide_and_narrow_windows_star_pin_recall_and_clear_searches() {
        for wide in [false, true] {
            let mut bench = Bench {
                ctx: egui::Context::default(),
                index: SearchIndex::default(),
                query: String::new(),
                wide,
                time: 0.,
            };
            let (field, star) = if wide {
                (egui::pos2(400., 93.), egui::pos2(619., 93.))
            } else {
                (egui::pos2(200., 20.), egui::pos2(519., 26.))
            };
            bench.frame(vec![]);
            bench.query = "camellia ".into();
            bench.click(star);
            for _ in 0..20 {
                bench.frame(vec![]);
            }
            bench.click(field);
            assert!(bench.find("Favourites").is_some(), "wide {wide}");
            assert!(bench.find("camellia").is_some(), "wide {wide}");
            bench.index.filters.stars = [50, 100];
            bench.press("Pin this search and its filters");
            bench.index.filters.stars = [0, 100];
            bench.query.clear();
            bench.click(field);
            bench.press("camellia · 5.0+ stars");
            assert_eq!(bench.query, "camellia");
            assert_eq!(bench.index.filters.stars, [50, 100]);

            // Removing the star reveals the same query among recent searches.
            bench.click(star);
            bench.query.clear();
            bench.click(field);
            bench.press("camellia");
            assert_eq!(bench.query, "camellia");
            bench.query.clear();
            bench.click(field);
            bench.press("Clear history");
            bench.click(field);
            assert!(bench.find("camellia").is_none());
            let pin = bench.find("camellia · 5.0+ stars").unwrap();
            bench.click_with(pin, egui::PointerButton::Secondary);
            assert!(bench.find("camellia · 5.0+ stars").is_none());
        }
    }
}

#[test]
fn saved_filters_roundtrip_per_profile() {
    let mut client = crate::Client::default();
    let mut state = Saved::default();
    state.toggle("Artist");
    state.observe("", 0.);
    state.observe("stars>5", 0.1);
    state.observe("stars>5", 2.);
    client.search_index.filters.reverse = true;
    client.search_index.pin(&mut state, "stars>5");
    client.set_searches(state);
    let bytes = serde_json::to_vec(client.take_search_changes().unwrap()).unwrap();
    assert!(client.take_search_changes().is_none());
    let saved: Saved = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(saved.recent, ["stars>5"]);
    assert_eq!(saved.favorites, ["Artist"]);
    assert!(saved.pins[0].filters.reverse);
    assert!(!saved.dirty && saved.seen.is_none());
}
