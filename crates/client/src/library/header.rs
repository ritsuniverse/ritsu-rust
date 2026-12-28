//! Song Select's three-row FilterControl, adapted from Ritsu / ppy (MIT).
use super::search::*;
use crate::presentation::stable::{Chrome, motion};
use crate::{
    controls::{self, Icon, plate},
    theme::*,
};
use egui::{Align2, Color32, CursorIcon, FontId, Key, Modifiers, Rect, Sense, Stroke, Ui, vec2};
use ritsu_contracts::MapInfo;

#[path = "panel.rs"]
pub(crate) mod panel;
#[path = "saved_ui.rs"]
pub(super) mod saved_ui;

const PANEL: Color32 = Color32::from_rgb(39, 44, 49);
const TAG: Color32 = Color32::from_rgb(48, 53, 58);
const BLUE: Color32 = Color32::from_rgb(104, 201, 253);

// LegacySongSelectTop and LegacyStableDropdown.
const GLASS: Color32 = Color32::from_black_alpha(115);
const GROUP_BLUE: Color32 = Color32::from_rgb(146, 195, 230);
const SORT_GREEN: Color32 = Color32::from_rgb(174, 210, 139);
const LABEL: Color32 = Color32::from_rgb(173, 255, 47);

/// Same areas in both presentations: a slanted plate or Stable's outlined box.
fn field(p: &egui::Painter, r: Rect, fill: Color32, edge: Option<Color32>) {
    if let Some(edge) = edge {
        let s = r.height() / 26.;
        p.rect_filled(r, 5. * s, fill);
        let pen = Stroke::new(1.5 * s, edge);
        p.rect_stroke(r, 5. * s, pen, egui::StrokeKind::Inside);
    } else {
        plate(p, r, fill, fill);
    }
}

fn hint(size: f32) -> egui::WidgetText {
    let mut job = egui::text::LayoutJob::default();
    let title = format!("{}  ", ritsu_lang::tr("classic.search"));
    for (text, color) in [
        (&*title, LABEL),
        (ritsu_lang::tr("classic.open_search"), Color32::WHITE),
    ] {
        let format = egui::TextFormat::simple(FontId::proportional(size), color);
        job.append(text, 0., format);
    }
    job.into()
}

impl SearchIndex {
    pub(crate) fn header(
        &mut self,
        ui: &mut Ui,
        query: &mut String,
        maps: &[MapInfo],
        revision: u64,
        chrome: Option<&Chrome>,
    ) -> bool {
        let r = ui.max_rect();
        let s = (r.width() / 605.).min(r.height() / 115.);
        if s <= 0. {
            return self.update(maps, revision, query);
        }
        if ui.ctx().screen_rect().aspect_ratio() >= 1.14 {
            let baked = chrome.is_some_and(Chrome::baked_tabs);
            let s = r.width() / 640.;
            let rect = |x, y, w, h| Rect::from_min_size(r.min + vec2(x, y) * s, vec2(w, h) * s);
            menu(
                &mut self.saved,
                ui,
                rect(163., 26., 193., 26.),
                "Group",
                &mut self.filters.group,
                &[
                    (Group::None, ritsu_lang::tr("select.none")),
                    (Group::Artist, ritsu_lang::tr("select.artist")),
                    (Group::Title, ritsu_lang::tr("select.title")),
                    (Group::Difficulty, ritsu_lang::tr("select.difficulty")),
                    (Group::MaxPp, ritsu_lang::tr("select.max_pp")),
                    (Group::Played, ritsu_lang::tr("select.last_played")),
                    (Group::Length, ritsu_lang::tr("select.length")),
                    (Group::Mapper, ritsu_lang::tr("select.mapper")),
                    (Group::Status, ritsu_lang::tr("select.status")),
                ],
                Some(GROUP_BLUE),
            );
            menu(
                &mut self.saved,
                ui,
                rect(432., 26., 193., 26.),
                "Sort",
                &mut self.filters.sort,
                &[
                    (Sort::Title, ritsu_lang::tr("select.title")),
                    (Sort::Artist, ritsu_lang::tr("select.artist")),
                    (Sort::Mapper, ritsu_lang::tr("select.mapper")),
                    (Sort::Difficulty, ritsu_lang::tr("select.difficulty")),
                    (Sort::MaxPp, ritsu_lang::tr("select.max_pp")),
                    (Sort::Farmability, ritsu_lang::tr("select.farm")),
                    (Sort::Length, ritsu_lang::tr("select.length")),
                    (Sort::Bpm, "BPM"),
                    (Sort::Score, ritsu_lang::tr("select.score")),
                    (Sort::LastPlayed, ritsu_lang::tr("select.last_played")),
                    (Sort::Added, ritsu_lang::tr("select.date_added")),
                ],
                Some(SORT_GREEN),
            );
            let more = ui
                .interact(
                    rect(356., 26., 76., 26.),
                    ui.id().with("more"),
                    Sense::click(),
                )
                .on_hover_cursor(CursorIcon::PointingHand);
            let id = more.id.with("extra");
            if more.clicked() {
                ui.memory_mut(|m| m.toggle_popup(id));
            }
            more.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::WidgetType::Button,
                    ui.is_enabled(),
                    ritsu_lang::tr("classic.more_filters"),
                )
            });
            let active = ui.memory(|m| m.is_popup_open(id))
                || self.filters.stars != [0, 100]
                || self.filters.pp != PP
                || self.filters.collection != Collection::All;
            let intensity = motion::tween(
                ui.ctx(),
                more.id.with("focus"),
                f32::from(active || more.hovered()),
                0.12,
                ritsu_framework::ui::motion::out_quint,
            );
            if chrome.is_some_and(Chrome::printed_more) {
                if intensity > 0. {
                    let centre = more.rect.center_bottom() - vec2(0., 4. * s);
                    let edge = vec2(28. * s * intensity, 0.);
                    ui.painter().line_segment(
                        [centre - edge, centre + edge],
                        Stroke::new(1.8 * s, if active { BLUE } else { PANEL }),
                    );
                }
            } else {
                ui.painter().rect_filled(
                    more.rect,
                    3. * s,
                    if active {
                        BLUE
                    } else {
                        Color32::from_white_alpha((205. + 50. * intensity) as u8)
                    },
                );
                text(
                    ui.painter(),
                    more.rect.center(),
                    Align2::CENTER_CENTER,
                    ritsu_lang::tr("classic.more"),
                    11. * s,
                    PANEL,
                );
            }
            dropdown(ui, id, &more, true, |ui| {
                ui.set_width(268. * s);
                ui.label(ritsu_lang::tr("select.star_rating"));
                let (_, r) = ui.allocate_space(vec2(268., 27.) * s);
                self.range(ui, r, s);
                let mut options = vec![
                    (Collection::All, ritsu_lang::tr("music.all")),
                    (Collection::Favorites, ritsu_lang::tr("select.favourites")),
                    (Collection::Played, ritsu_lang::tr("select.played")),
                    (Collection::Unplayed, ritsu_lang::tr("select.unplayed")),
                ];
                options.extend(
                    self.named
                        .iter()
                        .map(|row| (Collection::Named(row.id), row.path.as_str())),
                );
                self.saved.dirty |= self
                    .saved
                    .orders
                    .entry("Collection".into())
                    .or_default()
                    .show(ui, &mut self.filters.collection, &options);
                if ui.button(ritsu_lang::tr("select.manage")).clicked() {
                    self.manage = true;
                    ui.memory_mut(|m| m.close_popup());
                }
                ui.separator();
                if ui.button(ritsu_lang::tr("classic.clear_filters")).clicked() {
                    self.mode_filter.clear();
                    self.filters.show_all();
                }
            });
            for (n, (label, group)) in [
                (ritsu_lang::tr("classic.tab_collection"), None),
                (ritsu_lang::tr("classic.tab_recent"), Some(Group::Played)),
                (ritsu_lang::tr("classic.tab_artist"), Some(Group::Artist)),
                (
                    ritsu_lang::tr("classic.tab_difficulty"),
                    Some(Group::Difficulty),
                ),
                (ritsu_lang::tr("classic.tab_none"), Some(Group::None)),
            ]
            .into_iter()
            .enumerate()
            {
                let area = rect(6. + n as f32 * 121., 52., 120., 25.);
                let resp = ui
                    .interact(area, ui.id().with(label), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                let active = group.map_or(self.filters.collection != Collection::All, |g| {
                    self.filters.group == g
                });
                let t = motion::tab(ui.ctx(), resp.id, resp.hovered() || active);
                if !baked {
                    ui.painter().rect_filled(
                        area,
                        9. * s,
                        Color32::from_white_alpha((155. * t) as u8),
                    );
                    text(
                        ui.painter(),
                        area.center(),
                        Align2::CENTER_CENTER,
                        label,
                        13. * s,
                        if t > 0.6 { PANEL } else { TEXT },
                    );
                }
                if resp.clicked() {
                    if let Some(group) = group {
                        self.filters.group = group;
                    } else {
                        ui.memory_mut(|m| m.toggle_popup(id));
                    }
                }
            }
            let id = ui.id().with("local_search");
            if ui.is_enabled()
                && crate::shortcuts::consume(ui.ctx(), crate::shortcuts::Command::Search)
            {
                ui.memory_mut(|m| m.request_focus(id));
            }
            let input = rect(277., 80., 356., 26.);
            if !baked {
                field(ui.painter(), input, GLASS, Some(TEXT));
                text(
                    ui.painter(),
                    input.left_center() + vec2(8. * s, 0.),
                    Align2::LEFT_CENTER,
                    ritsu_lang::tr("find.search"),
                    16. * s,
                    TEXT,
                );
            }
            let caption = ui.interact(
                input.with_max_x(input.left() + 79. * s),
                id.with("focus"),
                Sense::click(),
            );
            if caption.clicked() {
                ui.memory_mut(|m| m.request_focus(id));
            }
            let star = input.with_min_x(input.right() - 28. * s);
            let accept = self.suggestion_key(ui, id);
            let response = ui.put(
                input
                    .with_min_x(input.left() + 79. * s)
                    .with_max_x(star.left() - 2. * s),
                egui::TextEdit::singleline(query)
                    .id(id)
                    .frame(false)
                    .font(FontId::proportional(17. * s))
                    .hint_text(ritsu_lang::tr("classic.open_search"))
                    .desired_width(247. * s),
            );
            self.complete(ui, query, &response, accept);
            self.saved_searches(ui, query, &response.union(caption), star, true, s);
            return self.update(maps, revision, query);
        }
        let origin = r.right_top() - vec2(605. * s, 0.);
        let rect = |x, y, w, h| Rect::from_min_size(origin + vec2(x, y) * s, vec2(w, h) * s);
        let p = ui.painter().clone();
        let box_rect = rect(9., 2., 568., 48.);
        p.rect_filled(box_rect, 5. * s, GLASS);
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
        let input = rect(22., 9., 480., 23.);
        let accept = self.suggestion_key(ui, id);
        let response = ui.put(
            input,
            egui::TextEdit::singleline(query)
                .id(id)
                .frame(false)
                .margin(0)
                .font(FontId::proportional(15. * s))
                .desired_width(input.width())
                .hint_text(hint(15. * s)),
        );
        self.complete(ui, query, &response, accept);
        let star = rect(505., 2., 28., 48.);
        self.saved_searches(ui, query, &response, star, true, s);

        // Stable has no rating filter. It keeps the control in the same boxes.
        text(
            &p,
            rect(4., 55., 91., 26.).center(),
            Align2::CENTER_CENTER,
            ritsu_lang::tr("select.star_rating"),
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
            GLASS
        };
        field(&p, fav, fill, Some(PINK));
        text(
            &p,
            fav.center(),
            Align2::CENTER_CENTER,
            if active {
                ritsu_lang::tr("classic.show_all")
            } else {
                ritsu_lang::tr("select.favourites")
            },
            12. * s,
            if fill == GLASS { TEXT } else { PANEL },
        );

        menu(
            &mut self.saved,
            ui,
            rect(0., 86., 162., 26.),
            "Sort",
            &mut self.filters.sort,
            &[
                (Sort::Title, ritsu_lang::tr("select.title")),
                (Sort::Artist, ritsu_lang::tr("select.artist")),
                (Sort::Mapper, ritsu_lang::tr("select.mapper")),
                (Sort::Difficulty, ritsu_lang::tr("select.difficulty")),
                (Sort::MaxPp, ritsu_lang::tr("select.max_pp")),
                (Sort::Farmability, ritsu_lang::tr("select.farm")),
                (Sort::Bpm, "BPM"),
                (Sort::Length, ritsu_lang::tr("select.length")),
                (Sort::Score, ritsu_lang::tr("select.score")),
                (Sort::LastPlayed, ritsu_lang::tr("select.last_played")),
                (Sort::Added, ritsu_lang::tr("select.date_added")),
            ],
            Some(SORT_GREEN),
        );
        menu(
            &mut self.saved,
            ui,
            rect(165., 86., 161., 26.),
            "Group",
            &mut self.filters.group,
            &[
                (Group::None, ritsu_lang::tr("select.none")),
                (Group::Title, ritsu_lang::tr("select.title")),
                (Group::Artist, ritsu_lang::tr("select.artist")),
                (Group::Mapper, ritsu_lang::tr("select.mapper")),
                (Group::Difficulty, ritsu_lang::tr("select.difficulty")),
                (Group::MaxPp, ritsu_lang::tr("select.max_pp")),
                (Group::Length, ritsu_lang::tr("select.length")),
                (Group::Played, ritsu_lang::tr("select.last_played")),
                (Group::Status, ritsu_lang::tr("select.status")),
            ],
            Some(GROUP_BLUE),
        );
        let previous = self.filters.collection;
        let mut options = vec![
            (Collection::All, ritsu_lang::tr("music.all")),
            (Collection::Favorites, ritsu_lang::tr("select.favourites")),
            (Collection::Played, ritsu_lang::tr("select.played")),
            (Collection::Unplayed, ritsu_lang::tr("select.unplayed")),
        ];
        options.push((Collection::Manage, ritsu_lang::tr("select.manage")));
        options.extend(
            self.named
                .iter()
                .map(|row| (Collection::Named(row.id), row.path.as_str())),
        );
        menu(
            &mut self.saved,
            ui,
            rect(329., 86., 257., 26.),
            "Collection",
            &mut self.filters.collection,
            &options,
            Some(TEXT),
        );
        if self.filters.collection == Collection::Manage {
            self.filters.collection = previous;
            self.manage = true;
        }
        // Background rating batches must not snap the scroll position back to selection.
        let changed = self.update(maps, revision, query);
        let n = self.match_count();
        text(
            &p,
            origin + vec2(22., 38.) * s,
            Align2::LEFT_CENTER,
            ritsu_lang::count("classic.matches", n),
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
        // Stable's boxes are straight. The handles and their reach do not move.
        let shape = |r: Rect, fill: Color32| p.rect_filled(r, 3. * s, fill);
        shape(r, PANEL);
        let slant = 0.;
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
                let dx = slant * (r.center().y - y) / r.height();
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
            shape(region, Color32::from_black_alpha(170));
        }
        let selected = r.with_min_x(a).with_max_x(b);
        p.rect_stroke(selected, 2, Stroke::new(s, BLUE), egui::StrokeKind::Inside);
        for (i, v) in bounds.iter().copied().enumerate() {
            let center = egui::pos2(x(i, v), r.center().y);
            let nub = Rect::from_center_size(center, vec2(width, r.height()));
            let infinity = i == 1 && v == 100;
            let bg = if infinity { TAG } else { BLUE };
            shape(nub, bg);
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
        response.on_hover_text(ritsu_lang::tr("classic.range"));
    }

    // Consume navigation before TextEdit handles Enter, Tab or caret movement.
    fn suggestion_key(&mut self, ui: &Ui, field: egui::Id) -> bool {
        let popup = field.with("suggest");
        if !ui.is_enabled() || !ui.memory(|m| m.is_popup_open(popup)) {
            return false;
        }
        let mut close = false;
        let accept = ui.input_mut(|i| {
            if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                self.suggestion += 1;
            }
            if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                self.suggestion = self.suggestion.wrapping_sub(1);
            }
            close = i.consume_key(Modifiers::NONE, Key::Escape);
            i.consume_key(Modifiers::NONE, Key::Tab) || i.consume_key(Modifiers::NONE, Key::Enter)
        });
        if close {
            ui.memory_mut(|m| {
                m.close_popup();
                m.request_focus(field);
            });
        }
        accept
    }

    fn complete(&mut self, ui: &Ui, query: &mut String, response: &egui::Response, accept: bool) {
        let id = response.id.with("suggest");
        let open = ui.memory(|m| m.is_popup_open(id));
        if !ui.is_enabled() {
            if open {
                ui.memory_mut(|m| m.close_popup());
            }
            return;
        }
        let held = ui.input(|i| i.modifiers.ctrl && i.modifiers.alt && left_alt_pressed());
        let pressed = ui.data_mut(|d| {
            let previous = d.get_temp::<bool>(id.with("held")).unwrap_or(false);
            d.insert_temp(id.with("held"), held);
            held && !previous
        });
        if !response.has_focus() && !open {
            return;
        }
        let caret = egui::TextEdit::load_state(ui.ctx(), response.id)
            .and_then(|state| state.cursor.char_range())
            .map_or_else(|| query.chars().count(), |range| range.primary.index);
        let (start, cursor, end) = token_range(query, caret);
        let token = &query[start..cursor];
        let items = completions(token);
        if pressed && response.has_focus() || open && response.changed() {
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
                self.suggestion = if self.suggestion == usize::MAX {
                    count - 1
                } else {
                    self.suggestion % count
                };
                if accept {
                    pick = Some(self.suggestion);
                }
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

// egui merges both Alt keys. On Windows, exclude AltGr while typing.
#[cfg(windows)]
fn left_alt_pressed() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_LMENU};
    // SAFETY: VK_LMENU is a documented virtual key, no pointers are involved.
    unsafe { GetKeyState(i32::from(VK_LMENU)) < 0 }
}

#[cfg(not(windows))]
fn left_alt_pressed() -> bool {
    true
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
            "mode" | "ruleset" => &["osu", "taiko", "catch", "mania"],
            "mod" => &["nm", "hd", "hr", "dt", "fl", "ez", "ht"],
            "grade" => &["ss", "s", "a", "b", "c", "d"],
            "keys" => &["4", "5", "6", "7", "8", "9"],
            key if FLAGS.contains(&key) => &["yes", "no"],
            "length" => &["30s", "1m", "2m", "5m"],
            "lastplayed" => &["1d", "7d", "30d", "365d"],
            _ => &[],
        };
        return choices
            .iter()
            .filter(|&&s| s.starts_with(value) && s != value)
            .map(|s| format!("{key}{op}{s}"))
            .collect();
    }
    let operators: &[&str] = if token == "lastplayed" {
        &["<", "<=", ">", ">="]
    } else if NUMERIC.contains(&token) {
        &["=", "<", "<=", ">", ">="]
    } else if FIELDS.contains(&token)
        || FLAGS.contains(&token)
        || matches!(token, "status" | "mode" | "ruleset" | "mod" | "grade")
    {
        &["=", "!="]
    } else {
        return NUMERIC
            .iter()
            .chain(FIELDS)
            .chain(FLAGS)
            .chain(["status", "mode", "mod", "grade"].iter())
            .filter(|s| s.starts_with(token))
            .take(8)
            .map(|&s| {
                if s == "lastplayed" {
                    format!("{s}>")
                } else {
                    format!("{s}=")
                }
            })
            .collect();
    };
    operators.iter().map(|op| format!("{token}{op}")).collect()
}

fn dropdown(
    ui: &Ui,
    id: egui::Id,
    response: &egui::Response,
    stable: bool,
    draw: impl FnOnce(&mut Ui),
) {
    if !ui.is_enabled() {
        ui.memory_mut(|m| {
            if m.is_popup_open(id) {
                m.close_popup();
            }
        });
        return;
    }
    let shown = egui::popup_below_widget(
        ui,
        id,
        response,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        draw,
    )
    .is_some();
    if stable {
        motion::dropdown(ui.ctx(), id, shown);
    }
}

/// `accent` selects Stable's box, outlined in that colour.
fn menu<T: Copy + PartialEq + serde::Serialize>(
    saved: &mut saved_ui::Saved,
    ui: &Ui,
    r: Rect,
    label: &str,
    value: &mut T,
    options: &[(T, &str)],
    accent: Option<Color32>,
) {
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
    } else if accent.is_some() {
        GLASS
    } else {
        PANEL
    };
    field(p, r, fill, accent);
    let compact = accent.is_some() && r.width() > 180. * s && label != "Collection";
    let tag = r.with_max_x(
        r.left()
            + s * if compact {
                0.
            } else {
                match label {
                    "Collection" => 79.,
                    "Group" => 57.,
                    _ => 49.,
                }
            },
    );
    if accent.is_none() {
        plate(p, tag, TAG, TAG);
    }
    text(
        p,
        tag.center(),
        Align2::CENTER_CENTER,
        match label {
            _ if compact => "",
            "Collection" => ritsu_lang::tr("select.collection"),
            "Group" => ritsu_lang::tr("select.group"),
            _ => ritsu_lang::tr("select.sort"),
        },
        12. * s,
        accent.unwrap_or(TEXT),
    );
    let current = options
        .iter()
        .find(|(k, _)| k == value)
        .map_or("", |(_, name)| *name);
    controls::caption(
        ui,
        r.with_min_x(tag.right() + 7. * s)
            .with_max_x(r.right() - 25. * s),
        current,
        if compact { 15. } else { 12. } * s,
        TEXT,
    );
    controls::icon_scaled(
        p,
        r.right_center() - vec2(15. * s, 0.),
        Icon::Down,
        TEXT,
        s * 0.8,
    );
    dropdown(ui, id, &response, accent.is_some(), |ui| {
        if accent.is_some() {
            ui.set_min_width((r.width() - 12.).max(40.));
        }
        saved.dirty |= saved
            .orders
            .entry(label.into())
            .or_default()
            .show(ui, value, options);
    });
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
        assert_eq!(completions("").len(), 8);
        assert_eq!(completions("lastp"), ["lastplayed>"]);
        assert_eq!(completions("lastplayed<7"), ["lastplayed<7d"]);
        assert_eq!(completions("Sta"), ["stars=", "status="]);
        assert_eq!(completions("status=lo"), ["status=loved"]);
        assert_eq!(completions("PLAYED=n"), ["played=no"]);
        assert_eq!(completions("length>2"), ["length>2m"]);
        assert!(completions("stars").contains(&"stars>=".to_string()));
    }
}
