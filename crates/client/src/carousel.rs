//! Song Select. Only the open set contributes variable-height content.
//! Keep collapsed coordinates so changing selection never rebuilds the list.
use crate::library::SearchIndex;
use crate::menu::{animate, out_quint};
use egui::{Key, Rect, Ui, pos2, vec2};
use ritsu_contracts::{Action, MapInfo, View};
use std::collections::HashMap;
use std::ops::Range;

mod paint;
pub(super) use paint::star_color;

const SET: f32 = 62.;
const DIFF: f32 = 43.;
const GROUP: f32 = 34.;

struct Set {
    y: f32,
    group: Option<usize>,
    maps: Range<usize>,
}

#[derive(Default)]
struct Layout {
    sets: Vec<Set>,
    order: Vec<usize>,
    positions: Vec<Option<usize>>,
    height: f32,
}

impl Layout {
    fn build(maps: &[MapInfo], matches: &[usize], groups: &[(String, Range<usize>)]) -> Self {
        let mut layout = Self {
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
                layout.height += GROUP;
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
                    y: layout.height,
                    group: heading,
                    maps: 0..0,
                });
                layout.height += SET;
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

    fn visible(
        &self,
        open: Option<usize>,
        top: f32,
        bottom: f32,
    ) -> impl Iterator<Item = (usize, &Set, f32)> {
        let extra = open.map_or(0., |i| self.sets[i].maps.len() as f32 * DIFF);
        let boundary = open.map_or(f32::INFINITY, |i| self.sets[i].y + SET);
        let start = self
            .sets
            .partition_point(|s| s.y + SET + if s.y + SET >= boundary { extra } else { 0. } <= top);
        self.sets
            .iter()
            .enumerate()
            .skip(start)
            .map(move |(i, s)| (i, s, s.y + if s.y >= boundary { extra } else { 0. }))
            .take_while(move |(_, _, y)| *y < bottom + GROUP)
    }
}

fn rating(map: &MapInfo) -> f64 {
    map.difficulty.as_ref().map_or(0., |d| d.stars)
}

#[derive(Default)]
pub(crate) struct Carousel {
    generation: Option<(u64, u64)>,
    layout: Layout,
    offset: f32,
    scale: f32,
    pending_reveal: bool,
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
        let version = (view.library_revision, index.generation());
        let changed = self.generation != Some(version);
        if changed {
            self.generation = Some(version);
            self.layout = Layout::build(view.maps, &index.matches, index.groups());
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
        let reveal = std::mem::take(&mut self.pending_reveal) || reveal;
        let scale = (bounds.width() / 605.)
            .min(bounds.height() / 510.)
            .max(0.55);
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
        let stable = interface.preset() == ritsu_contracts::interface::Preset::Stable;
        let kind = (!stable && background.is_none())
            .then(|| crate::presentation::lazer::Type::new(ui.ctx()));
        let open = selected.map(|(i, _)| i);
        let height = layout.height + open.map_or(0., |i| layout.sets[i].maps.len() as f32 * DIFF);
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("songs")
            .auto_shrink([false, false]);
        if self.scale > 0. && self.scale != scale {
            let ratio = scale / self.scale;
            self.offset *= ratio;
            self.destination = self.destination.map(|target| target * ratio);
            scroll = scroll.vertical_scroll_offset(self.offset);
        }
        self.scale = scale;
        if reveal {
            let center = selected.map_or(0., |(i, pos)| {
                let set = &layout.sets[i];
                set.y + SET + (pos - set.maps.start) as f32 * DIFF + DIFF / 2.
            });
            let target = (center * scale - bounds.height() * 0.5)
                .clamp(0., (height * scale - bounds.height()).max(0.));
            // Do not fly through a whole library on a random or filtered jump.
            if changed || (self.offset - target).abs() > bounds.height() * 2. {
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
        let mut menu = false;
        ui.spacing_mut().scroll.handle_min_length = 52. * scale;
        ui.spacing_mut().scroll.floating_width = 7. * scale;
        ui.spacing_mut().scroll.bar_width = 16. * scale;
        let output = scroll.show_viewport(ui, |ui, viewport| {
            ui.set_height(height * scale);
            ui.set_clip_rect(ui.clip_rect().intersect(bounds));
            let origin = ui.max_rect().min;
            let top = viewport.top() / scale;
            let bottom = viewport.bottom() / scale;
            let mut draw = |y: f32, row: paint::Row<'_>| {
                let h = row.height();
                if y + h <= top || y >= bottom {
                    return;
                }
                let mut rect = Rect::from_min_size(
                    pos2(origin.x, origin.y + y * scale),
                    vec2(bounds.width(), (h - 2.) * scale),
                );
                // Keep the set panel stable while its selected difficulty changes.
                let key = ui.id().with((row.is_set(), row.panel_id()));
                let selected = animate(
                    ui.ctx(),
                    key.with("active"),
                    f32::from(row.map_id() == Some(view.selected)),
                    0.,
                    0.4,
                    out_quint,
                );
                rect.min.x += row.inset(selected, rect, bounds, scale);
                let Some(id) = row.map_id() else {
                    if let (Some(kind), paint::Row::Group(name)) = (&kind, row) {
                        crate::presentation::lazer::group_panel(
                            ui.painter(),
                            kind,
                            rect,
                            scale,
                            name,
                        );
                        return;
                    }
                    row.paint(ui, view, rect, scale, 0., None);
                    return;
                };
                let response = ui.interact(rect, key, egui::Sense::click());
                let hovered = response.hovered();
                let hover = animate(
                    ui.ctx(),
                    response.id.with("light"),
                    f32::from(hovered),
                    0.,
                    if hovered { 0.1 } else { 1. },
                    out_quint,
                );
                let current = id == view.selected;
                if let Some(kind) = &kind {
                    let motion = crate::presentation::lazer::Motion {
                        id: key,
                        current,
                        selected,
                        hover,
                    };
                    row.paint_lazer(ui, kind, view, rect, scale, cover, motion);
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
                    action = activate();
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
                    draw(y - GROUP, paint::Row::Group(&index.groups()[g].0));
                }
                let ids = &layout.order[set.maps.clone()];
                let expanded = open == Some(i);
                draw(
                    y,
                    paint::Row::Set(if expanded { view.selected } else { ids[0] }, ids),
                );
                if expanded {
                    let start = ((top - y - SET) / DIFF).floor() as usize;
                    let end = (((bottom - y - SET) / DIFF).ceil() as usize).min(ids.len());
                    for (n, &id) in ids.iter().enumerate().take(end).skip(start) {
                        draw(y + SET + n as f32 * DIFF, paint::Row::Difficulty(id));
                    }
                }
            }
        });
        self.offset = output.state.offset.y;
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
