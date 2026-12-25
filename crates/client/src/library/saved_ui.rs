//! Recent, favorite and pinned searches, adapted from Ritsu's
//! SearchHistoryControls and FilterControl (MIT).
use super::*;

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

enum Choice {
    Query(String),
    Restore(usize),
    Pin,
    Unpin(usize),
    Clear,
}

impl Saved {
    pub(crate) fn queries(&self) -> impl Iterator<Item = &str> {
        let pinned = self
            .pins
            .iter()
            .map(|p| p.query.as_str())
            .filter(|q| !q.is_empty());
        pinned.chain(
            self.favorites
                .iter()
                .filter(|q| !self.pins.iter().any(|p| &p.query == *q))
                .map(String::as_str),
        )
    }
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

    fn list(&self, ui: &mut Ui) -> Option<Choice> {
        let mut choice = None;
        ui.spacing_mut().item_spacing.y = 2.;
        ui.spacing_mut().button_padding = vec2(6., 3.);
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);

        if heading(ui, "Pinned searches", Some("Pin current search")) {
            choice = Some(Choice::Pin);
        }
        for (i, pin) in self.pins.iter().enumerate() {
            let (open, remove) = row(ui, Some(("×", "Unpin search")), |ui| {
                ui.selectable_label(false, &pin.name)
                    .on_hover_text(&pin.name)
                    .clicked()
            });
            if remove {
                choice = Some(Choice::Unpin(i));
            } else if open {
                choice = Some(Choice::Restore(i));
            }
        }
        if self.pins.is_empty() {
            ui.weak("None yet");
        }

        let recent: Vec<_> = self
            .recent
            .iter()
            .filter(|q| !self.is_favorite(q))
            .collect();
        let clear = (!self.recent.is_empty()).then_some("Clear history");
        for (title, action, queries) in [
            ("Favorites", None, self.favorites.iter().collect()),
            ("Recent searches", clear, recent),
        ] {
            ui.add_space(5.);
            if heading(ui, title, action) {
                choice = Some(Choice::Clear);
            }
            if queries.is_empty() {
                ui.weak("None yet");
            }
            for query in queries {
                if ui
                    .selectable_label(false, query)
                    .on_hover_text(query)
                    .clicked()
                {
                    choice = Some(Choice::Query(query.clone()));
                }
            }
        }
        choice
    }
}

/// Text on the left, an optional small button on the right.
fn row(
    ui: &mut Ui,
    button: Option<(&str, &str)>,
    left: impl FnOnce(&mut Ui) -> bool,
) -> (bool, bool) {
    let size = vec2(ui.available_width(), 24.);
    let layout = egui::Layout::right_to_left(egui::Align::Center);
    ui.allocate_ui_with_layout(size, layout, |ui| {
        let pressed = button
            .is_some_and(|(label, hint)| ui.small_button(label).on_hover_text(hint).clicked());
        let layout = egui::Layout::top_down_justified(egui::Align::LEFT);
        (ui.with_layout(layout, left).inner, pressed)
    })
    .inner
}

fn heading(ui: &mut Ui, title: &str, action: Option<&str>) -> bool {
    let (_, pressed) = row(ui, action.map(|a| (a, a)), |ui| {
        ui.colored_label(BLUE, title);
        false
    });
    ui.separator();
    pressed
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
            "Remove search from favorites"
        } else {
            "Add search to favorites"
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
        button.on_hover_text(format!("{label} · Ctrl+Left Alt to complete a filter"));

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
        dropdown(ui, id, anchor, stable, |ui| {
            let available =
                (ui.ctx().screen_rect().bottom() - anchor.rect.bottom() - 24.).clamp(90., 320.);
            ui.set_max_height(available);
            egui::ScrollArea::vertical()
                .auto_shrink([false, true])
                .max_height(available)
                .show(ui, |ui| choice = saved.list(ui));
        });
        if let Some(choice) = choice {
            if !matches!(choice, Choice::Unpin(_)) {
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
                format!("{lo:.1}+ stars")
            } else {
                format!("{lo:.1}–{hi:.1} stars")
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
            Collection::Favorites => parts.push("Favorites".into()),
            Collection::Played => parts.push("Played".into()),
            Collection::Unplayed => parts.push("Unplayed".into()),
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
            parts.push("All beatmaps".into());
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
            self.frame(vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                self.frame(vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }]);
            }
            self.frame(vec![]);
        }

        fn find(&mut self, label: &str) -> Option<egui::Pos2> {
            fn search(shape: &egui::Shape, label: &str) -> Option<egui::Pos2> {
                match shape {
                    egui::Shape::Text(t) if t.galley.text() == label => {
                        Some(t.visual_bounding_rect().center())
                    }
                    egui::Shape::Vec(all) => all.iter().find_map(|s| search(s, label)),
                    _ => None,
                }
            }
            self.frame(vec![])
                .shapes
                .iter()
                .rev()
                .find_map(|s| search(&s.shape, label))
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
            assert!(bench.find("Favorites").is_some(), "wide {wide}");
            assert!(bench.find("camellia").is_some(), "wide {wide}");
            bench.index.filters.stars = [50, 100];
            bench.press("Pin current search");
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
            bench.press("×");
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
