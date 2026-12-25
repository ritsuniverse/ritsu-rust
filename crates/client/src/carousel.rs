//! Song Select. Only the open set contributes variable-height content.
//! Keep collapsed coordinates so changing selection never rebuilds the list.
use crate::library::SearchIndex;
use crate::presentation::stable::motion as classic;
use egui::{Key, Rect, Ui, pos2, vec2};
use ritsu_contracts::{Action, MapInfo, View};
use ritsu_framework::ui::{
    cue::{self, Cue},
    motion::{animate, out_quint},
};
use std::collections::HashMap;
use std::ops::Range;

mod paint;
pub(crate) mod thumbnails;
pub(super) use paint::{STARS, star_color};

const SET: f32 = 62.;
const DIFF: f32 = 43.;
const GROUP: f32 = 34.;

struct Set {
    folded: bool,
    y: f32,
    group: Option<usize>,
    maps: Range<usize>,
}

#[derive(Default)]
struct Layout {
    stable: bool,
    sets: Vec<Set>,
    order: Vec<usize>,
    positions: Vec<Option<usize>>,
    height: f32,
}

impl Layout {
    #[cfg(test)]
    fn build(maps: &[MapInfo], matches: &[usize], groups: &[(String, Range<usize>)]) -> Self {
        Self::arrange(maps, matches, groups, false, false)
    }
    fn arrange(
        maps: &[MapInfo],
        matches: &[usize],
        groups: &[(String, Range<usize>)],
        stable: bool,
        individual: bool,
    ) -> Self {
        let mut layout = Self {
            stable,
            positions: vec![None; maps.len()],
            ..Default::default()
        };
        // A difficulty-level sort can interleave songs. Keep the order of
        // first appearances, and never merge across an explicit group.
        let mut lookup = HashMap::new();
        let mut grouped = Vec::with_capacity(matches.len());
        let mut group = 0;
        for (i, &id) in matches.iter().enumerate() {
            if groups.get(group).is_some_and(|(_, range)| i >= range.end) {
                group += 1;
            }
            let heading = groups
                .get(group)
                .filter(|(_, r)| r.start == i)
                .map(|_| group);
            if heading.is_some() {
                lookup.clear();
                layout.height += if stable { 77. } else { GROUP };
            }
            if individual {
                lookup.clear();
            }
            let m = &maps[id];
            let key = match m.catalogue.set_id.as_deref() {
                Some(id) => (Some(id), "", "", ""),
                None => (
                    None,
                    m.artist.as_str(),
                    m.title.as_str(),
                    m.creator.as_str(),
                ),
            };
            let set = *lookup.entry(key).or_insert_with(|| {
                let set = layout.sets.len();
                layout.sets.push(Set {
                    folded: false,
                    y: layout.height,
                    group: heading,
                    maps: 0..0,
                });
                layout.height += if stable { 77. } else { SET };
                set
            });
            grouped.push((set, id));
        }
        grouped.sort_by(|&(a, i), &(b, j)| {
            a.cmp(&b)
                .then_with(|| rating(&maps[i]).total_cmp(&rating(&maps[j])))
        });
        for (pos, (set, id)) in grouped.into_iter().enumerate() {
            let r = &mut layout.sets[set].maps;
            if r.start == r.end {
                r.start = pos;
            }
            r.end = pos + 1;
            layout.order.push(id);
            layout.positions[id] = Some(pos);
        }
        layout
    }

    // Retain every original index for keyboard navigation, but represent each
    // folded group with one header in the virtualised list.
    fn fold(&mut self, active: Option<usize>) {
        let pitch = if self.stable { 77. } else { SET };
        let header = if self.stable { 77. } else { GROUP };
        let mut current = None;
        self.height = 0.;
        let mut rows: Vec<Set> = Vec::new();
        for mut set in std::mem::take(&mut self.sets) {
            if set.group.is_some() {
                current = set.group;
                self.height += header;
            }
            set.folded = current.is_some() && current != active;
            if set.folded && set.group.is_none() {
                rows.last_mut().unwrap().maps.end = set.maps.end;
                continue;
            }
            set.y = self.height;
            if !set.folded {
                self.height += pitch;
            }
            rows.push(set);
        }
        self.sets = rows;
    }
    fn selection(&self, id: usize) -> Option<(usize, usize)> {
        let pos = (*self.positions.get(id)?)?;
        Some((self.sets.partition_point(|s| s.maps.end <= pos), pos))
    }

    fn navigate(&self, selected: Option<(usize, usize)>, key: Key) -> Action {
        if self.order.is_empty() {
            return Action::None;
        }
        let (set, pos) = selected.unwrap_or_default();
        let last = self.order.len() - 1;
        let target = match key {
            Key::Enter if selected.is_some() => return Action::Play,
            Key::Home => 0,
            Key::End => last,
            Key::ArrowUp => pos.saturating_sub(1),
            Key::ArrowDown => {
                if selected.is_none() {
                    0
                } else {
                    (pos + 1).min(last)
                }
            }
            Key::ArrowLeft | Key::ArrowRight | Key::PageUp | Key::PageDown => {
                let delta = match key {
                    Key::ArrowLeft => -1,
                    Key::ArrowRight => 1,
                    Key::PageUp => -6,
                    _ => 6,
                };
                let next = set.saturating_add_signed(delta).min(self.sets.len() - 1);
                if next == set && selected.is_some() {
                    return Action::None;
                }
                self.sets[next].maps.start
            }
            _ => return Action::None,
        };
        if selected.is_some() && target == pos {
            Action::None
        } else {
            Action::Select(self.order[target])
        }
    }

    fn extra(&self, open: Option<usize>) -> f32 {
        open.map_or(0., |i| {
            if self.stable {
                (self.sets[i].maps.len() - 1) as f32 * 77.
            } else {
                self.sets[i].maps.len() as f32 * DIFF
            }
        })
    }
    fn visible(
        &self,
        open: Option<usize>,
        top: f32,
        bottom: f32,
    ) -> impl Iterator<Item = (usize, &Set, f32)> {
        let pitch = if self.stable { 77. } else { SET };
        let extra = self.extra(open);
        let boundary = open.map_or(f32::INFINITY, |i| self.sets[i].y + pitch);
        let start = self.sets.partition_point(|s| {
            s.y + pitch + if s.y + pitch >= boundary { extra } else { 0. } <= top
        });
        self.sets
            .iter()
            .enumerate()
            .skip(start)
            .map(move |(i, s)| (i, s, s.y + if s.y >= boundary { extra } else { 0. }))
            .take_while(move |(_, _, y)| *y < bottom + if self.stable { 77. } else { GROUP })
    }
}

fn rating(map: &MapInfo) -> f64 {
    map.difficulty.as_ref().map_or(0., |d| d.stars)
}

#[derive(Default)]
pub(crate) struct Carousel {
    generation: Option<(u64, u64, bool)>,
    active_group: Option<usize>,
    all_groups: bool,
    thumbs: thumbnails::Cache,
    layout: Layout,
    offset: f32,
    scale: f32,
    pending_reveal: bool,
    hovered_y: Option<f32>,
    clicked: Option<(usize, f64)>,
    viewport_height: f32,
    destination: Option<f32>,
}

impl Carousel {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn show(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        index: &SearchIndex,
        reveal: bool,
        keys: bool,
        skin: &mut crate::skin::Skin,
        cover: Option<crate::presentation::lazer::Cover>,
    ) -> Action {
        let stable = view.settings.interface.preset() == ritsu_contracts::interface::Preset::Stable;
        let individual = index.individual();
        let version = (view.library_revision, index.generation(), stable);
        let switched = self.generation.is_none_or(|v| v.2 != stable);
        self.thumbs.poll(ui.ctx(), view.library_revision as u32);
        let all = view.settings.expand_all_groups;
        let active = index.position(view.selected).and_then(|pos| {
            let g = index.groups().partition_point(|(_, r)| r.end <= pos);
            index.groups().get(g).map(|_| g)
        });
        let changed = self.generation != Some(version)
            || self.all_groups != all
            || (!all && self.active_group != active);
        self.active_group = active;
        self.all_groups = all;
        if changed {
            self.generation = Some(version);
            self.layout = Layout::arrange(
                view.maps,
                &index.matches,
                index.groups(),
                stable,
                individual,
            );
            if !all && !index.groups().is_empty() {
                self.layout.fold(active);
            }
        }
        let layout = &self.layout;
        let selected = layout.selection(view.selected);
        let keyboard = |ui: &Ui| {
            use crate::shortcuts::Command::*;
            if !keys {
                return Action::None;
            }
            [
                Prev, Next, PrevSet, NextSet, First, Last, PrevPage, NextPage, Start,
            ]
            .into_iter()
            .find(|cmd| cmd.pressed(ui.ctx()))
            .map_or(Action::None, |cmd| {
                layout.navigate(selected, cmd.original_key())
            })
        };
        let bounds = ui.max_rect();
        if !bounds.is_positive() || !ui.is_visible() {
            self.pending_reveal |= reveal;
            return keyboard(ui);
        }
        let reveal = std::mem::take(&mut self.pending_reveal) || reveal || switched;
        let scale = if stable {
            bounds.width() / 640.
        } else {
            (bounds.width() / 605.)
                .min(bounds.height() / 510.)
                .max(0.55)
        };
        if layout.sets.is_empty() {
            let label = if view.lazer_busy {
                "Loading beatmaps…"
            } else if view.maps.is_empty() {
                "No beatmaps yet"
            } else {
                "No matching beatmaps"
            };
            crate::theme::text(
                ui.painter(),
                bounds.center(),
                egui::Align2::CENTER_CENTER,
                label,
                18. * scale,
                crate::theme::TEXT,
            );
            return Action::None;
        }
        let interface = &view.settings.interface;
        // Lazer keeps native panels by default. A copy can opt into the
        // same artwork as Stable without changing its layout or list state.
        let background = skin
            .selection(interface.skin_priority())
            .image(ui.ctx(), crate::select_skin::Part::Panel);

        let kind = (stable || background.is_none())
            .then(|| crate::presentation::lazer::Type::new(ui.ctx()));
        let open = selected.filter(|_| !individual).map(|(i, _)| i);
        let focus = selected.filter(|_| stable).map(|(i, pos)| {
            let set = &layout.sets[i];
            set.y + (pos - set.maps.start) as f32 * 77.
        });
        // The end rows must have the same room to centre as any other row.
        let margin =
            (bounds.height() * 0.5 - if stable { 38.5 } else { DIFF * 0.5 } * scale).max(0.);
        let height = layout.height + layout.extra(open) + if focus.is_some() { 32. } else { 0. };
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("songs")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .auto_shrink([false, false]);
        if self.scale > 0. && (self.scale != scale || self.viewport_height != bounds.height()) {
            let ratio = scale / self.scale;
            self.offset =
                (self.offset - self.viewport_height * 0.5) * ratio + bounds.height() * 0.5;
            self.destination = self.destination.map(|target| {
                (target - self.viewport_height * 0.5) * ratio + bounds.height() * 0.5
            });
            scroll = scroll.vertical_scroll_offset(self.offset);
        }
        self.scale = scale;
        self.viewport_height = bounds.height();
        if reveal {
            let center = selected.map_or(0., |(i, pos)| {
                let set = &layout.sets[i];
                if stable {
                    set.y + (pos - set.maps.start) as f32 * 77. + 54.5
                } else {
                    if individual {
                        return set.y + SET / 2.;
                    }
                    set.y + SET + (pos - set.maps.start) as f32 * DIFF + DIFF / 2.
                }
            });
            let target = (margin + center * scale - bounds.height() * 0.5)
                .clamp(0., (height * scale + 2. * margin - bounds.height()).max(0.));
            // Do not fly through a whole library on a random or filtered jump.
            if changed
                || (stable && !view.settings.menu_moves())
                || (self.offset - target).abs() > bounds.height() * 2.
            {
                self.offset = target;
            }
            self.destination = Some(target);
        } else if ui.input(|i| i.pointer.any_down() || i.raw_scroll_delta.y != 0.) {
            self.destination = None;
        }
        if let Some(target) = self.destination {
            let dt = ui.input(|i| i.stable_dt);
            let remaining = (self.offset - target) * (-10. * dt).exp();
            if remaining.abs() < 0.5 {
                self.offset = target;
                self.destination = None;
            } else {
                self.offset = target + remaining;
                ui.ctx().request_repaint();
            }
            scroll = scroll.vertical_scroll_offset(self.offset);
        }
        let mut action = Action::None;
        let mut picked_group = None;
        let mut menu = false;
        let scroll_style = &mut ui.spacing_mut().scroll;
        scroll_style.floating = true;
        scroll_style.dormant_handle_opacity = 0.85;
        scroll_style.foreground_color = true;
        scroll_style.handle_min_length = (52. * scale).min(bounds.height() * 0.5);
        ui.spacing_mut().scroll.floating_width = 7. * scale;
        ui.spacing_mut().scroll.bar_width = 16. * scale;
        let hovered_y = self
            .hovered_y
            .take()
            .filter(|_| stable && !changed && !reveal);
        let output = scroll.show_viewport(ui, |ui, viewport| {
            ui.set_height(height * scale + 2. * margin);
            let mut clip = ui.clip_rect().intersect(bounds);
            if stable {
                // A Stable panel extends to the left on hover, including its click area.
                clip.min.x = (clip.min.x - 48. * scale).max(ui.ctx().screen_rect().left());
            }
            ui.set_clip_rect(clip);
            let origin = ui.max_rect().min + vec2(0., margin);
            let viewport = viewport.translate(vec2(0., -margin));
            let top = viewport.top() / scale - if stable { 70. } else { 0. };
            let bottom = viewport.bottom() / scale + if stable { 16. } else { 0. };
            let mut draw = |y: f32, row: paint::Row<'_>, drawing_group: Option<usize>| {
                let h = if stable { 77. } else { row.height() };
                if y + h <= top || y >= bottom {
                    return;
                }
                let mut rect = Rect::from_min_size(
                    pos2(origin.x, origin.y + y * scale),
                    vec2(bounds.width(), (h - 2.) * scale),
                );
                // Keep the set panel stable while its selected difficulty changes.
                let key = match row {
                    paint::Row::Group(title, _) => ui.id().with(("group", title)),
                    _ => ui.id().with((row.is_set(), row.panel_id())),
                };
                let current = row.map_id() == Some(view.selected);
                let selected = if stable && !view.settings.menu_moves() {
                    f32::from(current)
                } else {
                    animate(
                        ui.ctx(),
                        key.with("active"),
                        f32::from(current),
                        0.,
                        0.4,
                        out_quint,
                    )
                };
                let mut painter = ui.painter().clone();
                if stable {
                    let hovered =
                        ui.is_enabled() && ui.ctx().read_response(key).is_some_and(|r| r.hovered());
                    let open = current || !row.is_set() && !individual || row.map_id().is_none();
                    let d = (rect.center().y - bounds.center().y) / bounds.height().max(1.);
                    let x = classic::slide(ui.ctx(), key, open, hovered);
                    rect.min.x += (x + 138. * d * d) * scale;
                    rect = rect.translate(vec2(
                        0.,
                        classic::spread(ui.ctx(), key, y, focus, hovered_y) * scale,
                    ));
                    let t = classic::age(ui.ctx(), key.with("stable-entry"), key, 0.4);
                    painter.multiply_opacity(out_quint(t / 0.4));
                } else {
                    rect.min.x += row.inset(selected, rect, bounds, scale);
                }
                let Some(id) = row.map_id() else {
                    if let Some(g) = drawing_group {
                        let response = ui
                            .interact(rect, key, egui::Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if response.clicked() && active != Some(g) {
                            picked_group = Some(g);
                            cue::play(ui.ctx(), Cue::Group);
                        }
                    }
                    match (&kind, row) {
                        (Some(kind), _) if stable => {
                            let art = background.as_ref();
                            row.paint_stable(&painter, kind, view, rect, scale, None, art, None);
                        }
                        (Some(kind), paint::Row::Group(name, _)) => {
                            crate::presentation::lazer::group_panel(
                                ui.painter(),
                                kind,
                                rect,
                                scale,
                                name,
                                all || drawing_group == active,
                            );
                        }
                        _ => row.paint(ui, view, rect, scale, 0., None),
                    }
                    return;
                };
                let response = ui.interact(rect, key, egui::Sense::click());
                let hovered = response.hovered();
                if stable && hovered {
                    self.hovered_y = Some(y);
                }
                let hover = if stable && !view.settings.menu_moves() {
                    f32::from(hovered)
                } else {
                    animate(
                        ui.ctx(),
                        response.id.with("light"),
                        f32::from(hovered),
                        0.,
                        if hovered { 0.1 } else { 1. },
                        out_quint,
                    )
                };
                if let Some(kind) = &kind {
                    let motion = crate::presentation::lazer::Motion {
                        id: key,
                        current,
                        selected,
                        hover,
                    };
                    let thumb = if current { cover } else { None }
                        .or_else(|| self.thumbs.get(ui.ctx(), &view.maps[id].catalogue));
                    if stable {
                        let art = background.as_ref();
                        if individual {
                            crate::presentation::stable::standalone_panel(
                                &painter,
                                kind,
                                rect,
                                scale,
                                &view.maps[id],
                                art,
                                motion,
                                thumb,
                            );
                        } else {
                            row.paint_stable(
                                &painter,
                                kind,
                                view,
                                rect,
                                scale,
                                thumb,
                                art,
                                Some(motion),
                            );
                        }
                    } else {
                        row.paint_lazer(ui, kind, view, rect, scale, thumb, motion, individual);
                    }
                } else {
                    row.paint(ui, view, rect, scale, hover, background.as_ref());
                }
                let activate = || {
                    if current {
                        Action::Play
                    } else {
                        Action::Select(id)
                    }
                };
                if response.clicked() {
                    self.clicked = Some((id, ui.input(|i| i.time)));
                    action = activate();
                }
                if view.settings.menu_moves()
                    && let Some((hit, when)) = self.clicked
                    && hit == id
                {
                    let t = (ui.input(|i| i.time) - when) as f32 / 0.6;
                    if t < 1. {
                        let amount = 0.5 * (1. - out_quint(t.max(0.)));
                        let extent = if stable {
                            rect.with_max_x(clip.right())
                                .with_max_y(rect.top() + 93. * scale)
                        } else {
                            rect
                        };
                        ui.painter().rect_filled(
                            extent,
                            5. * scale,
                            egui::Color32::from_white_alpha((255. * amount) as u8),
                        );
                        ui.ctx().request_repaint();
                    } else {
                        self.clicked = None;
                    }
                }
                response.context_menu(|ui| {
                    let map = &view.maps[id];
                    ui.label(egui::RichText::new(&map.version).strong());
                    ui.separator();
                    if ui
                        .button(if current { "Play" } else { "Select difficulty" })
                        .clicked()
                    {
                        action = activate();
                        ui.close_menu();
                    }
                    if ui
                        .button(if map.favorite {
                            "Remove from favorites"
                        } else {
                            "Add to favorites"
                        })
                        .clicked()
                    {
                        action = Action::Favorite(id);
                        ui.close_menu();
                    }
                });
                menu |= response.context_menu_opened();
                response.on_hover_cursor(egui::CursorIcon::PointingHand);
            };
            for (i, set, y) in layout.visible(open, top, bottom) {
                if let Some(g) = set.group {
                    let (name, maps) = &index.groups()[g];
                    let title = if name.ends_with(" stars") {
                        name.strip_prefix('0')
                            .filter(|s| !s.starts_with(' '))
                            .unwrap_or(name)
                    } else {
                        name
                    };
                    draw(
                        y - if stable { 77. } else { GROUP },
                        paint::Row::Group(title, maps.len()),
                        Some(g),
                    );
                }
                if set.folded {
                    continue;
                }
                let ids = &layout.order[set.maps.clone()];
                let expanded = open == Some(i);
                if stable && (expanded || individual) {
                    let start = ((top - y) / 77.).floor() as usize;
                    let end = (((bottom - y) / 77.).ceil() as usize).min(ids.len());
                    for (n, &id) in ids.iter().enumerate().take(end).skip(start) {
                        draw(y + n as f32 * 77., paint::Row::Difficulty(id), None);
                    }
                    continue;
                }
                draw(
                    y,
                    paint::Row::Set(if expanded { view.selected } else { ids[0] }, ids),
                    None,
                );
                if expanded {
                    let start = ((top - y - SET) / DIFF).floor() as usize;
                    let end = (((bottom - y - SET) / DIFF).ceil() as usize).min(ids.len());
                    for (n, &id) in ids.iter().enumerate().take(end).skip(start) {
                        draw(y + SET + n as f32 * DIFF, paint::Row::Difficulty(id), None);
                    }
                }
            }
        });
        self.offset = output.state.offset.y;
        if let Some(g) = picked_group {
            return Action::Select(index.matches[index.groups()[g].1.start]);
        }
        if !menu && matches!(action, Action::None) {
            return keyboard(ui);
        }
        action
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn map(title: &str, stars: f64) -> MapInfo {
        MapInfo {
            title: title.into(),
            catalogue: Default::default(),
            source: String::new(),
            artist: "Ritsu".into(),
            creator: "Fixture".into(),
            version: stars.to_string(),
            duration_ms: 36000.,
            count: 3,
            best: 0,
            favorite: false,
            difficulty: Some(ritsu_contracts::Difficulty {
                stars,
                ..Default::default()
            }),
        }
    }

    #[test]
    fn stable_preserves_interleaved_sorts_and_replaces_open_header() {
        let maps = [map("A", 1.), map("B", 2.), map("A", 3.)];
        let grouped = Layout::arrange(&maps, &[0, 1, 2], &[], true, false);
        assert_eq!(grouped.order, [0, 2, 1]);
        assert_eq!(grouped.extra(Some(0)), 77.);
        assert_eq!(grouped.visible(Some(0), 100., 245.).nth(1).unwrap().2, 154.);
        let single = Layout::arrange(&maps, &[0, 1, 2], &[], true, true);
        assert_eq!(single.order, [0, 1, 2]);
        assert_eq!(single.sets.len(), 3);
        assert_eq!(single.extra(None), 0.);
    }

    #[test]
    fn single_group_retains_other_headers_and_arrow_navigation() {
        let maps = [map("A", 1.), map("B", 1.), map("C", 2.), map("D", 3.)];
        let groups = [("1".into(), 0..2), ("2".into(), 2..3), ("3".into(), 3..4)];
        let mut l = Layout::arrange(&maps, &[0, 1, 2, 3], &groups, false, true);
        l.fold(Some(1));
        assert_eq!(l.height, 3. * GROUP + SET);
        assert_eq!(l.sets.len(), 3);
        assert_eq!(l.sets[0].maps, 0..2);
        assert!(l.sets[0].folded && !l.sets[1].folded && l.sets[2].folded);
        assert!(matches!(
            l.navigate(l.selection(2), Key::ArrowUp),
            Action::Select(1)
        ));
    }
    #[test]
    fn distinct_realm_sets_can_have_identical_titles() {
        let mut maps = [map("A", 1.), map("A", 2.)];
        maps[0].catalogue.set_id = Some("first".into());
        maps[1].catalogue.set_id = Some("second".into());
        assert_eq!(Layout::build(&maps, &[0, 1], &[]).sets.len(), 2);
    }

    #[test]
    fn interleaved_sets_keep_group_boundaries_and_keyboard_order() {
        let maps = [
            map("A", 5.),
            map("B", 4.),
            map("A", 2.),
            map("A", 1.),
            map("X", 3.),
        ];
        let layout = Layout::build(
            &maps,
            &[0, 1, 2, 3],
            &[("G1".into(), 0..3), ("G2".into(), 3..4)],
        );
        assert_eq!(layout.order, [2, 0, 1, 3]);
        assert_eq!(layout.sets.len(), 3);
        assert_eq!(layout.selection(4), None);
        assert_eq!(layout.selection(0), Some((0, 1)));
        assert_eq!(layout.sets[2].y, 2. * (SET + GROUP));
        let current = layout.selection(2);
        assert!(matches!(
            layout.navigate(current, Key::ArrowDown),
            Action::Select(0)
        ));
        assert!(matches!(
            layout.navigate(current, Key::ArrowRight),
            Action::Select(1)
        ));
        assert!(matches!(
            layout.navigate(current, Key::End),
            Action::Select(3)
        ));
        assert!(matches!(layout.navigate(current, Key::Enter), Action::Play));
        assert!(matches!(layout.navigate(None, Key::Enter), Action::None));
        assert!(matches!(
            layout.navigate(None, Key::ArrowDown),
            Action::Select(2)
        ));
        assert!(matches!(
            Layout::default().navigate(None, Key::End),
            Action::None
        ));
    }

    #[test]
    fn expansion_shifts_only_following_sets_and_culls_both_ends() {
        let maps: Vec<_> = (0..20000)
            .map(|id| map(&(id / 2).to_string(), 2.))
            .collect();
        let layout = Layout::build(&maps, &(0..20000).collect::<Vec<_>>(), &[]);
        let start = 9000. * SET + SET;
        let mut visible = layout.visible(Some(9000), start, start + 510.);
        assert_eq!(visible.next().unwrap().0, 9000);
        let (i, _, top) = visible.next().unwrap();
        assert_eq!(i, 9001);
        assert_eq!(top, start + 2. * DIFF);
        assert!(visible.count() < 9);
        assert_eq!(
            layout.visible(Some(9000), top, top + SET).next().unwrap().0,
            9001
        );
    }

    #[test]
    fn spectrum_matches_the_reference_and_handles_missing_ratings() {
        assert_eq!(star_color(0.), egui::Color32::from_gray(170));
        assert_eq!(star_color(2.), egui::Color32::from_rgb(79, 255, 213));
        assert_eq!(star_color(4.9), egui::Color32::from_rgb(255, 78, 111));
        assert_eq!(star_color(10.), egui::Color32::BLACK);
    }
}
