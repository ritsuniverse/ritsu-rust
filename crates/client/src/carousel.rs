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

pub(crate) mod modern;
mod paint;
pub(crate) mod thumbnails;
pub(super) use paint::{STARS, star_color};

/// Distances between rows, in the unit of each list.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Metrics {
    /// From one closed set to the next.
    set: f32,
    difficulty: f32,
    group: f32,
    /// From the open set to its first difficulty.
    first: f32,
    /// Added before and after the open set, and between a set and a group.
    lead: f32,
    after: f32,
    /// Height of the panels themselves.
    rows: [f32; 2],
}

const STABLE: Metrics = Metrics {
    set: 77.,
    difficulty: 77.,
    group: 77.,
    first: 0.,
    lead: 0.,
    // The open header is one of its difficulties.
    after: -77.,
    rows: [77., 77.],
};
const SLANTED: Metrics = Metrics {
    set: 8.5,
    difficulty: 5.4,
    group: 4.9,
    first: 8.5,
    lead: 0.,
    after: 0.1,
    rows: [8., 5.],
};
/// osu!lazer's spacing: closed sets overlap a little.
const CLASSIC: Metrics = Metrics {
    set: 7.7,
    difficulty: 5.3,
    group: 5.1,
    first: 8.3,
    lead: 1.,
    after: 1.,
    rows: [8., 5.],
};

struct Set {
    folded: bool,
    y: f32,
    group: Option<usize>,
    maps: Range<usize>,
}

#[derive(Default)]
struct Layout {
    metrics: Metrics,
    sets: Vec<Set>,
    /// Sets in each group.
    counts: Vec<usize>,
    order: Vec<usize>,
    positions: Vec<Option<usize>>,
    height: f32,
}

impl Layout {
    #[cfg(test)]
    fn build(maps: &[MapInfo], matches: &[usize], groups: &[(String, Range<usize>)]) -> Self {
        Self::arrange(maps, matches, groups, SLANTED, false)
    }
    fn arrange(
        maps: &[MapInfo],
        matches: &[usize],
        groups: &[(String, Range<usize>)],
        metrics: Metrics,
        individual: bool,
    ) -> Self {
        let mut layout = Self {
            metrics,
            counts: vec![0; groups.len()],
            positions: vec![None; maps.len()],
            ..Default::default()
        };
        // A difficulty-level sort can interleave songs. Keep the order of
        // first appearances, and never merge across an explicit group.
        let mut lookup = HashMap::new();
        let mut grouped = Vec::with_capacity(if individual { 0 } else { matches.len() });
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
                layout.height += metrics.group;
                if !layout.sets.is_empty() {
                    layout.height += metrics.lead;
                }
            }
            if individual {
                let pos = layout.order.len();
                layout.sets.push(Set {
                    folded: false,
                    y: layout.height,
                    group: heading,
                    maps: pos..pos + 1,
                });
                layout.height += metrics.set;
                if let Some(count) = layout.counts.get_mut(group) {
                    *count += 1;
                }
                layout.positions[id] = Some(pos);
                layout.order.push(id);
                continue;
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
                layout.height += metrics.set;
                if let Some(count) = layout.counts.get_mut(group) {
                    *count += 1;
                }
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

    fn refresh_ratings(&mut self, maps: &[MapInfo], index: &SearchIndex) {
        // A new rating can move a difficulty inside its set. Ties use
        // the original incoming order, exactly as the stable sort does.
        for set in &self.sets {
            let ids = &mut self.order[set.maps.clone()];
            if ids.len() < 2 {
                continue;
            }
            ids.sort_unstable_by(|&a, &b| {
                rating(&maps[a])
                    .total_cmp(&rating(&maps[b]))
                    .then_with(|| index.position(a).cmp(&index.position(b)))
            });
            for (pos, &id) in set.maps.clone().zip(ids.iter()) {
                self.positions[id] = Some(pos);
            }
        }
    }

    // Retain every original index for keyboard navigation, but represent each
    // folded group with one header in the virtualised list.
    fn fold(&mut self, expanded: impl Fn(usize) -> bool) {
        let m = self.metrics;
        let mut current = None;
        self.height = 0.;
        let mut rows: Vec<Set> = Vec::new();
        for mut set in std::mem::take(&mut self.sets) {
            if set.group.is_some() {
                current = set.group;
                self.height += m.group;
                if rows.last().is_some_and(|row| !row.folded) {
                    self.height += m.lead;
                }
            }
            set.folded = current.is_some_and(|group| !expanded(group));
            if set.folded && set.group.is_none() {
                rows.last_mut().unwrap().maps.end = set.maps.end;
                continue;
            }
            set.y = self.height;
            if !set.folded {
                self.height += m.set;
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

    /// Space before the open set. A group already leaves some.
    fn lead(&self, open: usize) -> f32 {
        let first = open == 0 || self.sets[open].group.is_some();
        if first { 0. } else { self.metrics.lead }
    }
    /// How far the open set pushes the next ones.
    fn extra(&self, open: Option<usize>) -> f32 {
        open.map_or(0., |i| {
            let m = &self.metrics;
            let group = self.sets.get(i + 1).is_some_and(|s| s.group.is_some());
            let after = if group && m.lead > 0. { 0. } else { m.after };
            self.lead(i) + after + self.sets[i].maps.len() as f32 * m.difficulty
        })
    }
    fn visible(
        &self,
        open: Option<usize>,
        top: f32,
        bottom: f32,
    ) -> impl Iterator<Item = (usize, &Set, f32)> {
        let m = self.metrics;
        let extra = self.extra(open);
        let lead = open.map_or(0., |i| self.lead(i));
        let open = open.unwrap_or(usize::MAX);
        let boundary = self.sets.get(open).map_or(f32::INFINITY, |s| s.y);
        // The end of the last row of each set.
        let start = self.sets.partition_point(|s| {
            let below = if s.y >= boundary { extra } else { 0. };
            s.y + m.rows[0] + below <= top
        });
        self.sets
            .iter()
            .enumerate()
            .skip(start)
            .map(move |(i, s)| {
                let shift = match i.cmp(&open) {
                    std::cmp::Ordering::Less => 0.,
                    std::cmp::Ordering::Equal => lead,
                    std::cmp::Ordering::Greater => extra,
                };
                (i, s, s.y + shift)
            })
            .take_while(move |(_, _, y)| *y < bottom + m.group)
    }
}

fn rating(map: &MapInfo) -> f64 {
    map.difficulty.as_ref().map_or(0., |d| d.stars)
}

#[derive(Default)]
pub(crate) struct Carousel {
    generation: Option<(u64, u64, Metrics)>,
    // Input order before difficulties are sorted inside their sets.
    ungrouped: Vec<usize>,
    active_group: Option<usize>,
    closed: std::collections::HashSet<String>,
    folds_changed: bool,
    grouping: ritsu_contracts::song_select::MapGroup,
    last_selected: Option<usize>,
    all_groups: bool,
    thumbs: thumbnails::Cache,
    layout: Layout,
    offset: f32,
    pub(crate) rating_priority: Vec<usize>,
    pub(crate) visible_ratings: Vec<usize>,
    pub(crate) painted_selection: bool,
    pub(crate) page_offset: usize,
    pub(crate) scroll_test: Option<usize>,
    pub(crate) painted_row: bool,
    pub(crate) jump: std::cell::Cell<Option<usize>>,
    scale: f32,
    pending_reveal: bool,
    hovered_y: Option<f32>,
    clicked: Option<(usize, f64)>,
    viewport_height: f32,
    destination: Option<f32>,
    /// The selected row, and where its middle was.
    anchor: Option<(usize, f32)>,
    individual: bool,
    /// Row whose menu is open, and what was chosen in it.
    pointed: Option<usize>,
    asked: Option<(usize, modern::Deed)>,
    moved: bool,
}

/// The scroll bar under the pointer, at its widest.
pub(crate) fn bar_width(stable: bool, scale: f32) -> f32 {
    scale * if stable { 16. } else { 1.2 }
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
        extras: &modern::Extras<'_>,
    ) -> Action {
        let stable = view.settings.interface.preset() == ritsu_contracts::interface::Preset::Stable;
        let metrics = match (stable, modern::shape(view)) {
            (true, _) => STABLE,
            (_, crate::map_panel::Shape::Slanted) => SLANTED,
            (_, crate::map_panel::Shape::Classic) => CLASSIC,
        };
        let individual = index.individual();
        self.individual = individual;
        let version = (view.library_revision, index.generation(), metrics);
        let switched = self.generation.is_none_or(|v| v.2 != metrics);
        self.thumbs.poll(ui.ctx(), view.library_revision as u32);
        let all = view.settings.expand_all_groups;
        let active = index.position(view.selected).and_then(|pos| {
            let g = index.groups().partition_point(|(_, r)| r.end <= pos);
            index.groups().get(g).map(|_| g)
        });
        let grouping = index.grouping();
        if self.grouping != grouping || self.all_groups != all {
            self.closed.clear();
            self.grouping = grouping;
        }
        if self.last_selected != Some(view.selected) {
            self.last_selected = Some(view.selected);
            if !all {
                self.folds_changed |= !self.closed.is_empty();
                self.closed.clear();
            } else if let Some(g) = active {
                self.folds_changed |= self.closed.remove(&index.groups()[g].0);
            }
        }
        let changed = std::mem::take(&mut self.folds_changed)
            || self.generation != Some(version)
            || self.all_groups != all
            || (!all && self.active_group != active);
        self.active_group = active;
        self.all_groups = all;
        if changed {
            let plain = index.groups().is_empty() && !individual;
            let refresh = index.live.is_none()
                && plain
                && !index.matches.is_empty()
                && !switched
                && self
                    .generation
                    .is_some_and(|v| v.0 as u32 == version.0 as u32)
                && self.layout.positions.len() == view.maps.len()
                && self.ungrouped == index.matches;
            self.generation = Some(version);
            if refresh {
                self.layout.refresh_ratings(view.maps, index);
            } else {
                if plain {
                    self.ungrouped.clone_from(&index.matches);
                } else {
                    self.ungrouped.clear();
                }

                self.layout = Layout::arrange(
                    view.maps,
                    &index.matches,
                    index.groups(),
                    metrics,
                    individual,
                );
                if let Some((start, total, _)) = index.window {
                    assert!(start + self.layout.sets.len() <= total);
                    for (local, set) in self.layout.sets.iter_mut().enumerate() {
                        set.y = (start + local) as f32 * metrics.set;
                    }
                    self.layout.height = total as f32 * metrics.set;
                }
                if let Some(page) = &index.live {
                    for set in &mut self.layout.sets {
                        let slot = self.layout.order[set.maps.start];
                        set.y = page.ranks[slot] as f32 * metrics.set;
                    }
                    self.layout.height = page.sets as f32 * metrics.set;
                }
                if (!all || !self.closed.is_empty()) && !index.groups().is_empty() {
                    self.layout.fold(|g| {
                        (all || active == Some(g)) && !self.closed.contains(&index.groups()[g].0)
                    });
                }
            }
        }
        // Taken out for this frame: painting a row also needs the rest.
        let layout = std::mem::take(&mut self.layout);
        let action = self.list(
            ui, view, index, &layout, reveal, switched, changed, keys, skin, cover, extras,
        );
        self.layout = layout;
        if !stable {
            self.menu(ui, view, extras);
        }
        action
    }

    #[allow(clippy::too_many_arguments)]
    fn list(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        index: &SearchIndex,
        layout: &Layout,
        reveal: bool,
        switched: bool,
        changed: bool,
        keys: bool,
        skin: &mut crate::skin::Skin,
        cover: Option<crate::presentation::lazer::Cover>,
        extras: &modern::Extras<'_>,
    ) -> Action {
        let m = layout.metrics;
        let stable = m == STABLE;
        let individual = self.individual;
        let all = self.all_groups;
        let active = self.active_group;
        self.rating_priority.clear();
        self.visible_ratings.clear();
        let selected = layout.selection(view.selected);
        let keyboard = |ui: &Ui, jump: &std::cell::Cell<Option<usize>>| {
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
                let key = cmd.original_key();
                if let Some(page) = &index.live
                    && matches!(key, Key::Home | Key::End)
                {
                    jump.set(Some(if key == Key::Home {
                        0
                    } else {
                        page.sets.saturating_sub(1)
                    }));
                    ui.ctx().request_repaint();
                    return Action::None;
                }
                layout.navigate(selected, key)
            })
        };
        let bounds = ui.max_rect();
        if !bounds.is_positive() || !ui.is_visible() {
            self.pending_reveal |= reveal;
            return keyboard(ui, &self.jump);
        }
        let reveal = std::mem::take(&mut self.pending_reveal) || reveal || switched;
        let scale = if stable {
            bounds.width() / 640.
        } else {
            extras.u
        };
        if layout.sets.is_empty() {
            if !stable {
                // Said once, in the place of the beatmap.
                return Action::None;
            }
            let label = if view.lazer_busy {
                ritsu_lang::tr("classic.loading")
            } else if view.maps.is_empty() {
                ritsu_lang::tr("classic.none")
            } else {
                ritsu_lang::tr("classic.no_match")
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
        let priority = view.settings.interface.skin_priority();
        let background = skin
            .selection(priority)
            .image(ui.ctx(), crate::select_skin::Part::Panel);
        // A copy of Lazer keeps its own panels, dressed with the skin's image. An
        // almost clear one would hide the cover for nothing.
        let dress = background
            .as_ref()
            .filter(|art| !stable && !art.faint_panel)
            .map(|art| crate::presentation::lazer::Cover::of(&art.texture));
        let kind = stable.then(|| crate::presentation::lazer::Type::new(ui.ctx()));
        let visible_selection = selected.filter(|(i, _)| !layout.sets[*i].folded);
        let open = visible_selection.filter(|_| !individual).map(|(i, _)| i);
        let focus = visible_selection.filter(|_| stable).map(|(i, pos)| {
            let set = &layout.sets[i];
            set.y + (pos - set.maps.start) as f32 * 77.
        });
        // The end rows must have the same room to centre as any other row.
        let margin = (bounds.height() * 0.5 - m.difficulty * 0.5 * scale).max(0.);
        let height = layout.height + layout.extra(open) + if focus.is_some() { 32. } else { 0. };
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("songs")
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .auto_shrink([false, false]);
        if self.scale > 0. && (self.scale != scale || self.viewport_height != bounds.height()) {
            // The margin above the first row already follows the height.
            let ratio = scale / self.scale;
            self.offset *= ratio;
            self.destination = self.destination.map(|target| target * ratio);
            scroll = scroll.vertical_scroll_offset(self.offset);
        }
        self.scale = scale;
        self.viewport_height = bounds.height();
        let center = selected.map(|(i, pos)| {
            let set = &layout.sets[i];
            if set.folded {
                return set.y - m.group * 0.5;
            }
            if stable {
                set.y + (pos - set.maps.start) as f32 * 77. + 54.5
            } else {
                if individual {
                    return set.y + m.rows[0] * 0.5;
                }
                let row = (pos - set.maps.start) as f32;
                let first = set.y + layout.lead(i) + m.first;
                first + row * m.difficulty + m.rows[1] * 0.5
            }
        });
        let before = self.anchor.filter(|(id, _)| *id == view.selected);
        self.anchor = center.map(|center| (view.selected, center));
        // Stars that arrive late move rows: the selected one stays where it was.
        if let (Some((_, old)), Some(new)) = (before, center)
            && !stable
            && !reveal
            && old != new
            && (0.0..=bounds.height()).contains(&(margin + old * scale - self.offset))
        {
            let moved = (new - old) * scale;
            self.offset += moved;
            self.destination = self.destination.map(|target| target + moved);
            scroll = scroll.vertical_scroll_offset(self.offset);
        }
        if reveal {
            let center = center.unwrap_or(0.);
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
        if let Some(rank) = self.scroll_test.take() {
            self.offset = rank as f32 * m.set * scale;
            self.destination = None;
            scroll = scroll.vertical_scroll_offset(self.offset);
        }
        if let Some(target) = self.destination {
            let dt = ui.input(|i| i.stable_dt);
            let speed = if stable { 10. } else { 13.3 };
            let still = !stable && ritsu_framework::ui::motion::reduced(ui.ctx());
            let remaining = if still {
                0.
            } else {
                (self.offset - target) * (-speed * dt).exp()
            };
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
        scroll_style.handle_min_length =
            (if stable { 52. } else { 5. } * scale).min(extras.bar.span() * 0.5);
        let thin = if stable { 7. } else { 0.5 };
        ui.spacing_mut().scroll.floating_width = thin * scale;
        ui.spacing_mut().scroll.bar_width = bar_width(stable, scale);
        let scroll = scroll.scroll_bar_rect(Rect::from_x_y_ranges(bounds.x_range(), extras.bar));
        let hovered_y = self
            .hovered_y
            .take()
            .filter(|_| stable && !changed && !reveal);
        self.painted_selection = false;
        self.painted_row = false;
        let output = scroll.show_viewport(ui, |ui, viewport| {
            ui.set_height(height * scale + 2. * margin);
            let mut clip = ui.clip_rect().intersect(bounds);
            // A panel comes out on the left, including its click area.
            let out = if stable { 48. } else { 4. } * scale;
            clip.min.x = (clip.min.x - out).max(ui.ctx().screen_rect().left());
            ui.set_clip_rect(clip);
            let origin = ui.max_rect().min + vec2(0., margin);
            let viewport = viewport.translate(vec2(0., -margin));
            let top = viewport.top() / scale - if stable { 70. } else { 0. };
            let bottom = viewport.bottom() / scale + if stable { 16. } else { 0. };
            let mut priority = std::mem::take(&mut self.rating_priority);
            let mut draw = |y: f32, row: paint::Row<'_>, drawing_group: Option<usize>| {
                let h = if stable { 77. } else { m.rows[0] };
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
                self.painted_selection |= current;
                self.painted_row = true;
                match row {
                    paint::Row::Difficulty(i) => self.visible_ratings.push(i),
                    paint::Row::Set(i, ids) if i != view.selected => {
                        self.visible_ratings.extend(ids.iter().take(32).copied())
                    }
                    _ => {}
                }
                if !stable {
                    let key = if drawing_group.is_some() {
                        key
                    } else {
                        // One slot per row, so a panel keeps its own fade.
                        key.with("4.0")
                    };
                    let expanded = match drawing_group {
                        Some(group) => {
                            (all || active == Some(group))
                                && !self.closed.contains(&index.groups()[group].0)
                        }
                        None => current,
                    };
                    let place = modern::Place {
                        bounds,
                        top: rect.top(),
                        u: scale,
                        open: expanded,
                    };
                    let picture = dress.or(cover.filter(|_| current));
                    let touched = self.row(ui, key, view, &row, &place, extras, picture);
                    if let Some(group) = drawing_group {
                        if touched.clicked {
                            picked_group = Some(group);
                            cue::play(ui.ctx(), Cue::Group);
                        }
                    } else if let Some(id) = row.map_id() {
                        if touched.clicked {
                            action = if current {
                                Action::Play
                            } else {
                                Action::Select(id)
                            };
                        }
                        if touched.secondary {
                            self.open_menu(ui, id);
                        }
                    }
                    return;
                }
                let selected = if !view.settings.menu_moves() {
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
                let Some(kind) = &kind else { return };
                let art = background.as_ref();
                let Some(id) = row.map_id() else {
                    if let Some(g) = drawing_group {
                        let response = ui
                            .interact(rect, key, egui::Sense::click())
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                        if response.clicked() {
                            picked_group = Some(g);
                            cue::play(ui.ctx(), Cue::Group);
                        }
                    }
                    row.paint_stable(&painter, kind, view, rect, scale, None, art, None);
                    return;
                };
                let response = ui.interact(rect, key, egui::Sense::click());
                let hovered = response.hovered();
                if hovered {
                    self.hovered_y = Some(y);
                }
                let hover = if !view.settings.menu_moves() {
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
                let motion = crate::presentation::lazer::Motion {
                    id: key,
                    selected,
                    hover,
                };
                let thumb = if current { cover } else { None }
                    .or_else(|| self.thumbs.get(ui.ctx(), &view.maps[id].catalogue));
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
                    let motion = Some(motion);
                    row.paint_stable(&painter, kind, view, rect, scale, thumb, art, motion);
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
                        let extent = rect
                            .with_max_x(clip.right())
                            .with_max_y(rect.top() + 93. * scale);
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
                        .button(if current {
                            ritsu_lang::tr("select.play")
                        } else {
                            ritsu_lang::tr("classic.select_difficulty")
                        })
                        .clicked()
                    {
                        action = activate();
                        ui.close_menu();
                    }
                    if ui
                        .button(if map.favorite {
                            ritsu_lang::tr("classic.unfavourite")
                        } else {
                            ritsu_lang::tr("classic.favourite")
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
            // Export indices only. Never copy a whole practice pack on every frame.
            if let Some(i) = open {
                let ids = &layout.order[layout.sets[i].maps.clone()];
                let first = layout.sets[i].y + layout.lead(i) + m.first;
                let start = ((top - first) / m.difficulty).floor() as usize;
                let end = ((bottom - first) / m.difficulty).ceil() as usize;
                priority.extend(ids.iter().take(end).skip(start).copied());
                if layout.sets[i].y < bottom && first + ids.len() as f32 * m.difficulty > top {
                    priority.extend(ids.iter().take(64).copied());
                }
            }
            let mut first_set = None;
            let mut last_set = 0;
            for (i, set, y) in layout.visible(open, top, bottom) {
                if let Some(g) = set.group {
                    let (name, maps) = &index.groups()[g];
                    if !stable {
                        let count = layout.counts[g];
                        draw(y - m.group, paint::Row::Group(name, count), Some(g));
                    }
                    if stable {
                        let title = modern::group_name(name);
                        draw(y - 77., paint::Row::Group(&title, maps.len()), Some(g));
                    }
                }
                if set.folded {
                    continue;
                }
                let ids = &layout.order[set.maps.clone()];
                first_set.get_or_insert(i);
                last_set = i;
                let expanded = open == Some(i);
                if !expanded && y + m.rows[0] > top && y < bottom {
                    priority.extend(ids.iter().take(32).copied());
                }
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
                    let first = y + m.first;
                    let row = |at: f32| ((at - first) / m.difficulty).max(0.);
                    let start = row(top).floor() as usize;
                    let end = (row(bottom).ceil() as usize).min(ids.len());
                    for (n, &id) in ids.iter().enumerate().take(end).skip(start) {
                        let y = first + n as f32 * m.difficulty;
                        draw(y, paint::Row::Difficulty(id), None);
                    }
                }
            }
            // Warm both edges after the actual viewport. Work outwards to keep
            // reversing the wheel cheap. Do not fetch a new catalogue page here.
            if let Some(first) = first_set
                && ui.input(|i| {
                    i.raw_scroll_delta.y != 0.
                        || i.smooth_scroll_delta.y != 0.
                        || i.pointer.is_decidedly_dragging()
                })
            {
                for gap in 1..=8 {
                    for i in [Some(last_set + gap), first.checked_sub(gap)]
                        .into_iter()
                        .flatten()
                    {
                        if let Some(set) = layout.sets.get(i).filter(|s| !s.folded) {
                            priority
                                .extend(layout.order[set.maps.clone()].iter().take(24).copied());
                        }
                    }
                }
            }
            self.rating_priority = priority;
        });
        self.offset = output.state.offset.y;
        if let Some(page) = &index.live {
            let offset = (self.offset / scale).max(0.);
            let extra = open
                .filter(|&s| offset > layout.sets[s].y)
                .map_or(0., |s| layout.extra(open).min(offset - layout.sets[s].y));
            self.page_offset =
                (((offset - extra) / m.set) as usize).min(page.sets.saturating_sub(1));
            if page.sets != 0
                && !layout
                    .sets
                    .iter()
                    .any(|s| (s.y / m.set - self.page_offset as f32).abs() < 2.)
            {
                ui.ctx().request_repaint();
            }
        }

        if let Some(g) = picked_group {
            let (name, range) = &index.groups()[g];
            if all || active == Some(g) {
                if !self.closed.remove(name) {
                    self.closed.insert(name.clone());
                }
                self.folds_changed = true;
                self.destination = None;
                ui.ctx().request_repaint();
                return Action::None;
            }
            return Action::Select(index.matches[range.start]);
        }
        if !menu && matches!(action, Action::None) {
            return keyboard(ui, &self.jump);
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
    fn new_ratings_preserve_set_order_and_restore_ties() {
        let mut maps = [map("Z", 4.), map("A", 5.), map("Z", 2.), map("A", 1.)];
        let mut index = SearchIndex::default();
        index.update(&maps, 1, "");
        let mut layout = Layout::build(&maps, &index.matches, &[]);
        assert_eq!(layout.order, [3, 1, 2, 0]);
        maps[1].difficulty = maps[3].difficulty;
        maps[0].difficulty = None;
        index.update(&maps, 1 + (1 << 32), "");
        layout.refresh_ratings(&maps, &index);
        let fresh = Layout::build(&maps, &index.matches, &[]);
        assert_eq!(layout.order, [1, 3, 0, 2]);
        assert_eq!(layout.order, fresh.order);
        assert_eq!(layout.positions, fresh.positions);
    }

    #[test]
    fn stable_preserves_interleaved_sorts_and_replaces_open_header() {
        let maps = [map("A", 1.), map("B", 2.), map("A", 3.)];
        let grouped = Layout::arrange(&maps, &[0, 1, 2], &[], STABLE, false);
        assert_eq!(grouped.order, [0, 2, 1]);
        assert_eq!(grouped.extra(Some(0)), 77.);
        assert_eq!(grouped.visible(Some(0), 100., 245.).nth(1).unwrap().2, 154.);
        let single = Layout::arrange(&maps, &[0, 1, 2], &[], STABLE, true);
        assert_eq!(single.order, [0, 1, 2]);
        assert_eq!(single.sets.len(), 3);
        assert_eq!(single.extra(None), 0.);
    }

    #[test]
    fn closing_the_selected_group_keeps_only_headers_and_preserves_navigation() {
        let maps = [map("A", 1.), map("B", 1.), map("C", 2.)];
        let groups = [("1".into(), 0..2), ("2".into(), 2..3)];
        let mut layout = Layout::arrange(&maps, &[0, 1, 2], &groups, SLANTED, true);
        layout.fold(|_| false);
        assert!(layout.sets.iter().all(|row| row.folded));
        assert_eq!(layout.height, SLANTED.group * 2.);
        assert!(matches!(
            layout.navigate(layout.selection(1), Key::ArrowDown),
            Action::Select(2)
        ));
    }

    #[test]
    fn single_group_retains_other_headers_and_arrow_navigation() {
        let maps = [map("A", 1.), map("B", 1.), map("C", 2.), map("D", 3.)];
        let groups = [("1".into(), 0..2), ("2".into(), 2..3), ("3".into(), 3..4)];
        let mut l = Layout::arrange(&maps, &[0, 1, 2, 3], &groups, SLANTED, true);
        l.fold(|g| g == 1);
        assert!((l.height - 3. * SLANTED.group - SLANTED.set).abs() < 0.001);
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
        assert_eq!(layout.sets[2].y, 2. * (SLANTED.set + SLANTED.group));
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
        let start = 9000. * SLANTED.set + 7.9;
        let mut visible = layout.visible(Some(9000), start, start + 65.);
        assert_eq!(visible.next().unwrap().0, 9000);
        let (i, _, top) = visible.next().unwrap();
        assert_eq!(i, 9001);
        let below = 9001. * SLANTED.set + 2. * SLANTED.difficulty + SLANTED.after;
        assert!((top - below).abs() < 0.01);
        assert!(visible.count() < 9);
        assert_eq!(
            layout.visible(Some(9000), top, top + 8.).next().unwrap().0,
            9001
        );
    }

    #[test]
    fn classic_panels_keep_the_spacing_of_osu_lazer() {
        let maps = ["A", "B", "B", "C", "D", "E"].map(|title| map(title, 1.));
        let groups = [("1".into(), 0..5), ("2".into(), 5..6)];
        let layout = Layout::arrange(&maps, &[0, 1, 2, 3, 4, 5], &groups, CLASSIC, false);
        let y: Vec<_> = layout.visible(Some(1), 0., 999.).map(|r| r.2).collect();
        let gap = |from: f32, height: f32, to: f32| to - from - height;
        let near = |a: f32, b: f32| assert!((a - b).abs() < 0.01, "{a} {b}");
        // Before the open set, after its last difficulty, between closed ones,
        // then around the next group.
        near(gap(y[0], 8., y[1]), 0.7);
        let last = y[1] + CLASSIC.first + CLASSIC.difficulty;
        near(gap(last, 5., y[2]), 0.7);
        near(gap(y[2], 8., y[3]), -0.3);
        near(gap(y[3], 8., y[4] - CLASSIC.group), 0.7);
        near(gap(y[1], 8., y[1] + CLASSIC.first), 0.3);
        assert_eq!(layout.counts, [4, 1]);
    }

    #[test]
    fn spectrum_matches_the_reference_and_handles_missing_ratings() {
        assert_eq!(star_color(0.), egui::Color32::from_gray(170));
        assert_eq!(star_color(2.), egui::Color32::from_rgb(79, 255, 213));
        assert_eq!(star_color(4.9), egui::Color32::from_rgb(255, 78, 111));
        assert_eq!(star_color(10.), egui::Color32::BLACK);
    }
}
