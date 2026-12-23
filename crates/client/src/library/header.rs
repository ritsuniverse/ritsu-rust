//! Song Select's three-row FilterControl, adapted from Ritsu / ppy (MIT).
use super::search::*;
use crate::{
    controls::{self, Icon, plate},
    theme::*,
};
use egui::{Align2, Color32, CursorIcon, FontId, Key, Modifiers, Rect, Sense, Stroke, Ui, vec2};
use ritsu_contracts::MapInfo;

const PANEL: Color32 = Color32::from_rgb(39, 44, 49);
const TAG: Color32 = Color32::from_rgb(48, 53, 58);
const BLUE: Color32 = Color32::from_rgb(104, 201, 253);

impl SearchIndex {
    pub(crate) fn header(
        &mut self,
        ui: &mut Ui,
        query: &mut String,
        maps: &[MapInfo],
        revision: u64,
    ) -> bool {
        let r = ui.max_rect();
        let s = (r.width() / 605.).min(r.height() / 115.);
        if s <= 0. {
            return self.update(maps, revision, query);
        }
        let origin = r.right_top() - vec2(605. * s, 0.);
        let rect = |x, y, w, h| Rect::from_min_size(origin + vec2(x, y) * s, vec2(w, h) * s);
        let p = ui.painter().clone();
        let box_rect = rect(9., 2., 568., 48.);
        plate(&p, box_rect, TAG, TAG);
        plate(&p, rect(9., 2., 525., 48.), PANEL, PANEL);
        let id = ui.id().with("local_search");
        let find = ui
            .interact(rect(534., 2., 43., 48.), id.with("find"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let c = find.rect.center();
        let pen = Stroke::new(2.4 * s, if find.hovered() { BLUE } else { TEXT });
        if query.is_empty() {
            p.circle_stroke(c - vec2(2., 2.) * s, 4.7 * s, pen);
            p.line_segment([c + vec2(1., 1.) * s, c + vec2(6., 6.) * s], pen);
        } else {
            for y in [-5., 5.] {
                let v = vec2(5., y) * s;
                p.line_segment([c - v, c + v], pen);
            }
        }
        if find.clicked() {
            query.clear();
        }
        if find.clicked()
            || ui.is_enabled()
                && crate::shortcuts::consume(ui.ctx(), crate::shortcuts::Command::Search)
        {
            ui.memory_mut(|m| m.request_focus(id));
        }
        let input = rect(22., 9., 498., 23.);
        let response = ui.put(
            input,
            egui::TextEdit::singleline(query)
                .id(id)
                .frame(false)
                .margin(0)
                .font(FontId::proportional(15. * s))
                .desired_width(input.width())
                .hint_text("Search..."),
        );
        self.complete(ui, query, &response);

        plate(&p, rect(3., 55., 91., 26.), PANEL, PANEL);
        text(
            &p,
            rect(4., 55., 91., 26.).center(),
            Align2::CENTER_CENTER,
            "Star Rating",
            12. * s,
            TEXT,
        );
        self.range(ui, rect(87., 55., 387., 26.), s);
        let fav = rect(477., 55., 115., 26.);
        let response = ui
            .interact(fav, id.with("favorites"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let active = self.filters.collection == Collection::Favorites;
        if response.clicked() {
            self.filters.collection = if active {
                Collection::All
            } else {
                Collection::Favorites
            };
        }
        let fill = if active {
            PINK
        } else if response.hovered() {
            TEXT
        } else {
            BLUE
        };
        plate(&p, fav, fill, fill);
        text(
            &p,
            fav.center(),
            Align2::CENTER_CENTER,
            if active { "Show all" } else { "Favorites" },
            12. * s,
            PANEL,
        );

        menu(
            ui,
            rect(0., 86., 162., 26.),
            "Sort",
            &mut self.filters.sort,
            &[
                (Sort::Title, "Title"),
                (Sort::Artist, "Artist"),
                (Sort::Mapper, "Mapper"),
                (Sort::Difficulty, "Difficulty"),
                (Sort::Bpm, "BPM"),
                (Sort::Length, "Length"),
                (Sort::Score, "Score"),
            ],
        );
        menu(
            ui,
            rect(165., 86., 161., 26.),
            "Group",
            &mut self.filters.group,
            &[
                (Group::None, "None"),
                (Group::Title, "Title"),
                (Group::Artist, "Artist"),
                (Group::Mapper, "Mapper"),
                (Group::Difficulty, "Difficulty"),
                (Group::Length, "Length"),
                (Group::Played, "Played"),
            ],
        );
        menu(
            ui,
            rect(329., 86., 257., 26.),
            "Collection",
            &mut self.filters.collection,
            &[
                (Collection::All, "All beatmaps"),
                (Collection::Favorites, "Favorites"),
                (Collection::Played, "Played"),
                (Collection::Unplayed, "Unplayed"),
            ],
        );
        // Background rating batches must not snap the scroll position back to selection.
        let changed = self.update(maps, revision, query);
        let n = self.matches.len();
        text(
            &p,
            origin + vec2(22., 38.) * s,
            Align2::LEFT_CENTER,
            format!("{n} {}", if n == 1 { "match" } else { "matches" }),
            10. * s,
            Color32::from_rgb(255, 214, 77),
        );
        changed
    }

    fn range(&mut self, ui: &Ui, r: Rect, s: f32) {
        let response = ui
            .interact(r, ui.id().with("star_range"), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::ResizeHorizontal);
        let width = 33. * s;
        let span = r.width() - 2. * width;
        let x = |i: usize, v: u8| r.left() + width * (i as f32 + 0.5) + span * f32::from(v) / 100.;
        let bounds = &mut self.filters.stars;
        if response.secondary_clicked() {
            *bounds = [0, 100];
        }
        if response.is_pointer_button_down_on()
            && ui.input(|i| i.pointer.primary_down())
            && let Some(pos) = response.interact_pointer_pos()
        {
            if ui.input(|i| i.pointer.primary_pressed()) {
                self.active_handle = usize::from(pos.x > (x(0, bounds[0]) + x(1, bounds[1])) / 2.);
            }
            let i = self.active_handle;
            let tick = ((pos.x - x(i, 0)) / span * 100.).round().clamp(0., 100.) as u8;
            bounds[i] = if i == 0 {
                tick.min(bounds[1])
            } else {
                tick.max(bounds[0])
            };
        }
        let p = ui.painter();
        plate(p, r, PANEL, PANEL);
        // Share interior vertices between spectrum stops, feather only the perimeter.
        let half = 0.5 / p.pixels_per_point();
        let mut mesh = egui::Mesh::default();
        for column in 0..SPECTRUM.len() + 2 {
            let i = column.saturating_sub(1).min(SPECTRUM.len() - 1);
            let (stop, rgb) = SPECTRUM[i];
            let x_offset = match column {
                0 => -half,
                1 => half,
                n if n == SPECTRUM.len() => -half,
                n if n > SPECTRUM.len() => half,
                _ => 0.,
            };
            let left = r.left() + width + span * stop / 10. + x_offset;
            for (row, y) in [
                r.top() - half,
                r.top() + half,
                r.bottom() - half,
                r.bottom() + half,
            ]
            .into_iter()
            .enumerate()
            {
                let color = if column == 0 || column > SPECTRUM.len() || row == 0 || row == 3 {
                    Color32::TRANSPARENT
                } else {
                    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
                };
                let dx = 4. * s * (r.center().y - y) / r.height();
                let j = mesh.vertices.len() as u32;
                mesh.colored_vertex(egui::pos2(left + dx, y), color);
                if column > 0 && row > 0 {
                    mesh.add_triangle(j - 5, j - 4, j - 1);
                    mesh.add_triangle(j - 4, j, j - 1);
                }
            }
        }
        p.add(egui::Shape::mesh(mesh));
        let a = x(0, bounds[0]);
        let b = x(1, bounds[1]);
        for region in [r.with_max_x(a), r.with_min_x(b)] {
            plate(
                p,
                region,
                Color32::from_black_alpha(170),
                Color32::from_black_alpha(170),
            );
        }
        let selected = r.with_min_x(a).with_max_x(b);
        p.rect_stroke(selected, 2, Stroke::new(s, BLUE), egui::StrokeKind::Inside);
        for (i, v) in bounds.iter().copied().enumerate() {
            let center = egui::pos2(x(i, v), r.center().y);
            let nub = Rect::from_center_size(center, vec2(width, r.height()));
            let infinity = i == 1 && v == 100;
            let bg = if infinity { TAG } else { BLUE };
            plate(p, nub, bg, bg);
            text(
                p,
                center,
                Align2::CENTER_CENTER,
                if infinity {
                    "∞".into()
                } else {
                    format!("{:.1}", f32::from(v) / 10.)
                },
                12. * s,
                if infinity { TEXT } else { PANEL },
            );
        }
        response.on_hover_text("Drag either limit · Right-click to reset");
    }

    fn complete(&mut self, ui: &Ui, query: &mut String, response: &egui::Response) {
        let id = response.id.with("suggest");
        let open = ui.memory(|m| m.is_popup_open(id));
        if !response.has_focus() && !open {
            return;
        }
        let caret = egui::TextEdit::load_state(ui.ctx(), response.id)
            .and_then(|state| state.cursor.char_range())
            .map_or_else(|| query.chars().count(), |range| range.primary.index);
        let (start, cursor, end) = token_range(query, caret);
        let token = &query[start..cursor];
        let items = completions(token);
        if response.changed() || response.clicked() {
            self.suggestion = 0;
            if !items.is_empty() {
                ui.memory_mut(|m| m.open_popup(id));
            }
        }
        if items.is_empty() {
            if open {
                ui.memory_mut(|m| m.close_popup());
            }
            return;
        }
        let mut pick = None;
        egui::popup_below_widget(
            ui,
            id,
            response,
            egui::PopupCloseBehavior::CloseOnClickOutside,
            |ui| {
                let count = items.len();
                self.suggestion %= count;
                ui.input_mut(|i| {
                    if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                        self.suggestion = (self.suggestion + 1) % count;
                    }
                    if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                        self.suggestion = (self.suggestion + count - 1) % count;
                    }
                    if i.consume_key(Modifiers::NONE, Key::Tab)
                        || i.consume_key(Modifiers::NONE, Key::Enter)
                    {
                        pick = Some(self.suggestion);
                    }
                });
                for (n, item) in items.iter().enumerate() {
                    if ui.selectable_label(n == self.suggestion, item).clicked() {
                        pick = Some(n);
                    }
                }
            },
        );
        if let Some(n) = pick {
            let mut insert = items[n].clone();
            if end == query.len() && !insert.ends_with(['=', '<', '>']) {
                insert.push(' ');
            }
            query.replace_range(start..end, &insert);
            let next_cursor = query[..start + insert.len()].chars().count();
            if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), response.id) {
                state
                    .cursor
                    .set_char_range(Some(egui::text::CCursorRange::one(
                        egui::text::CCursor::new(next_cursor),
                    )));
                state.store(ui.ctx(), response.id);
            }
            response.request_focus();
            self.suggestion = 0;
            ui.memory_mut(|m| m.close_popup());
        }
    }
}

// egui addresses characters. Rust replaces byte ranges.
fn token_range(query: &str, caret: usize) -> (usize, usize, usize) {
    let cursor = query
        .char_indices()
        .nth(caret)
        .map_or(query.len(), |(i, _)| i);
    let start = query[..cursor]
        .rfind(char::is_whitespace)
        .map_or(0, |i| i + query[i..].chars().next().unwrap().len_utf8());
    let end = query[cursor..]
        .find(char::is_whitespace)
        .map_or(query.len(), |i| i + cursor);
    (start, cursor, end)
}

fn completions(token: &str) -> Vec<String> {
    let lower = token.to_lowercase();
    let token = lower.as_str();
    if token.is_empty() {
        return vec![];
    }
    if let Some((key, op, value)) = split(token) {
        let choices: &[&str] = match key {
            "status" => &[
                "ranked",
                "approved",
                "loved",
                "qualified",
                "pending",
                "wip",
                "graveyard",
                "modified",
            ],
            "played" | "favorite" => &["yes", "no"],
            "length" => &["30s", "1m", "2m", "5m"],
            _ => &[],
        };
        return choices
            .iter()
            .filter(|&&s| s.starts_with(value) && s != value)
            .map(|s| format!("{key}{op}{s}"))
            .collect();
    }
    let operators: &[&str] = if NUMERIC.contains(&token) {
        &["=", "<", "<=", ">", ">="]
    } else if FIELDS.contains(&token) || FLAGS.contains(&token) || token == "status" {
        &["=", "!="]
    } else {
        return NUMERIC
            .iter()
            .chain(FIELDS)
            .chain(FLAGS)
            .chain(["status"].iter())
            .filter(|s| s.starts_with(token))
            .take(8)
            .map(|s| format!("{s}="))
            .collect();
    };
    operators.iter().map(|op| format!("{token}{op}")).collect()
}

fn menu<T: Copy + PartialEq>(ui: &Ui, r: Rect, label: &str, value: &mut T, options: &[(T, &str)]) {
    let response = ui
        .interact(r, ui.id().with(label), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let id = response.id.with("menu");
    if response.clicked() {
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    let s = r.height() / 26.;
    let p = ui.painter();
    let fill = if response.hovered() || ui.memory(|m| m.is_popup_open(id)) {
        CONTROL
    } else {
        PANEL
    };
    plate(p, r, fill, fill);
    let tag = r.with_max_x(
        r.left()
            + s * match label {
                "Collection" => 79.,
                "Group" => 57.,
                _ => 49.,
            },
    );
    plate(p, tag, TAG, TAG);
    text(p, tag.center(), Align2::CENTER_CENTER, label, 12. * s, TEXT);
    let current = options
        .iter()
        .find(|(k, _)| k == value)
        .map_or("", |(_, name)| *name);
    controls::caption(
        ui,
        r.with_min_x(tag.right() + 7. * s)
            .with_max_x(r.right() - 25. * s),
        current,
        12. * s,
        TEXT,
    );
    controls::icon_scaled(
        p,
        r.right_center() - vec2(15. * s, 0.),
        Icon::Down,
        TEXT,
        s * 0.8,
    );
    egui::popup_below_widget(
        ui,
        id,
        &response,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            for &(item, name) in options {
                if ui.selectable_value(value, item, name).clicked() {
                    ui.memory_mut(|m| m.close_popup());
                }
            }
        },
    );
}

// OsuColour.STAR_DIFFICULTY_SPECTRUM, with the slider's blue zero stop.
const SPECTRUM: &[(f32, [u8; 3])] = &[
    (0., [66, 144, 251]),
    (1.25, [79, 192, 255]),
    (2., [79, 255, 213]),
    (2.5, [124, 255, 79]),
    (3.3, [246, 240, 92]),
    (4.2, [255, 128, 104]),
    (4.9, [255, 78, 111]),
    (5.8, [198, 69, 184]),
    (6.7, [101, 99, 222]),
    (7.7, [24, 21, 142]),
    (9., [0, 0, 0]),
    (10., [0, 0, 0]),
];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn completion_tracks_unicode_and_preserves_surrounding_terms() {
        let query = "été　played=no artist=x";
        let (start, cursor, end) = token_range(query, 8);
        assert_eq!(&query[start..cursor], "play");
        assert_eq!(&query[start..end], "played=no");
        assert_eq!(&query[end..], " artist=x");
    }

    #[test]
    fn completions_offer_supported_fields_and_values() {
        assert_eq!(completions("Sta"), ["stars=", "status="]);
        assert_eq!(completions("status=lo"), ["status=loved"]);
        assert_eq!(completions("PLAYED=n"), ["played=no"]);
        assert_eq!(completions("length>2"), ["length>2m"]);
        assert!(completions("stars").contains(&"stars>=".to_string()));
    }
}
