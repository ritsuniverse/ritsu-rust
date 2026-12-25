//! Search, stars, sorts and collections of the 4.0 Song Select.
use super::*;
use crate::{commands::MenuOrder, map_panel::star_spectrum, sorting::Sorting};
use egui::{Id, pos2};
use ritsu_contracts::song_select::Titles;
use ritsu_framework::ui::{
    Label, Panel, Region, SLANT, drawing,
    kit::{self, Field, Range, Select},
    press,
};
use ritsu_lang::{count, tr};

/// Added under the others when the mode can also play converted beatmaps.
pub(crate) const EXTRA: f32 = 4.4;

/// What the three lists offer, in the player's language.
fn sorts() -> Vec<(Sort, String)> {
    [
        (Sort::Added, tr("select.date_added")),
        (Sort::Title, tr("select.title")),
        (Sort::Artist, tr("select.artist")),
        (Sort::Mapper, tr("select.mapper")),
        (Sort::Difficulty, tr("select.difficulty")),
        (Sort::MaxPp, tr("select.max_pp")),
        (Sort::Farmability, tr("select.farm")),
        (Sort::Bpm, "BPM"),
        (Sort::Length, tr("select.length")),
        (Sort::Score, tr("select.score")),
        (Sort::LastPlayed, tr("select.last_played")),
    ]
    .map(|(sort, name)| (sort, name.into()))
    .into()
}

fn groupings() -> Vec<(Group, String)> {
    [
        (Group::None, tr("select.none")),
        (Group::Status, tr("select.status")),
        (Group::Title, tr("select.title")),
        (Group::Artist, tr("select.artist")),
        (Group::Mapper, tr("select.mapper")),
        (Group::Difficulty, tr("select.difficulty")),
        (Group::Length, tr("select.length")),
        (Group::Played, tr("select.last_played")),
    ]
    .map(|(group, name)| (group, name.into()))
    .into()
}

#[derive(Clone, Copy)]
enum Ends {
    Letters,
    New,
    Low,
    High,
    Short,
}

fn ends_of(sort: Sort) -> Ends {
    match sort {
        Sort::Title | Sort::Artist | Sort::Mapper => Ends::Letters,
        Sort::Added | Sort::LastPlayed => Ends::New,
        Sort::Difficulty | Sort::Bpm => Ends::Low,
        Sort::MaxPp | Sort::Farmability | Sort::Score => Ends::High,
        Sort::Length => Ends::Short,
    }
}

fn direction((ends, back): (Ends, bool)) -> &'static str {
    match (ends, back) {
        (Ends::Letters, false) => tr("select.a_to_z"),
        (Ends::Letters, true) => tr("select.z_to_a"),
        (Ends::New, false) => tr("select.newest"),
        (Ends::New, true) => tr("select.oldest"),
        (Ends::Low, false) | (Ends::High, true) => tr("select.lowest"),
        (Ends::Low, true) | (Ends::High, false) => tr("select.highest"),
        (Ends::Short, false) => tr("select.shortest"),
        (Ends::Short, true) => tr("select.longest"),
    }
}

/// One list with its title, in the order the player gave to its entries. A
/// right click opens that order.
struct Line<'a> {
    key: &'static str,
    title: &'a str,
    /// Which end comes first now.
    order: &'a str,
    style: Titles,
    u: f32,
}

impl Line<'_> {
    fn show<T: Copy + PartialEq + serde::Serialize>(
        self,
        ui: &Ui,
        rect: Rect,
        orders: &mut std::collections::BTreeMap<String, MenuOrder>,
        value: &mut T,
        mut options: Vec<(T, String)>,
        reversed: Option<&mut bool>,
    ) -> bool {
        let order = orders.entry(self.key.into()).or_default();
        order.arrange(&mut options);
        let names: Vec<&str> = options.iter().map(|o| o.1.as_str()).collect();
        let at = |value: T| options.iter().position(|o| o.0 == value);
        let mut row = at(*value).unwrap_or(0);
        let before = row;
        let id = Id::new(("song-sorting", self.key));
        let sorting = Sorting {
            title: self.title,
            order: self.order,
            options: &names,
            style: self.style,
            fill: Color32::TRANSPARENT,
        };
        let _ = sorting.show(ui, id, rect, self.u, &mut row, reversed);
        let mut changed = false;
        if row != before {
            *value = options[row].0;
            order.used(value);
            changed = true;
        }
        let popup = id.with("order");
        let over = ui.interact(rect, id.with("area"), Sense::hover());
        let asked = ui.is_enabled()
            && over.contains_pointer()
            && ui.input(|i| i.pointer.secondary_clicked());
        if asked {
            ui.memory_mut(|m| m.toggle_popup(popup));
        }
        let plain: Vec<(T, &str)> = options.iter().map(|o| (o.0, o.1.as_str())).collect();
        dropdown(ui, popup, &over, false, |ui| {
            changed |= order.show(ui, value, &plain);
        });
        changed
    }
}

impl SearchIndex {
    /// Returns true when the list changed, like `header`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn panel(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        u: f32,
        query: &mut String,
        maps: &[MapInfo],
        revision: u64,
        style: Titles,
    ) -> bool {
        let p = ui.painter().clone();
        // The top left corner stays in place, the rest leans to the left.
        let back = Rect::from_min_max(
            pos2(area.left() + 2.4 * u - SLANT * area.height(), area.top()),
            pos2(area.right() + 6. * u, area.bottom()),
        );
        Panel::new(Color32::from_rgba_unmultiplied(25, 24, 34, 235))
            .corners([0., 0., 0., 1.2 * u])
            .slanted()
            .paint(&p, Region::new(back));
        let (left, right) = (area.left() + 5. * u, area.right() - 2. * u);
        let row = |y: f32, h: f32| {
            Rect::from_min_max(
                pos2(left, area.top() + y * u),
                pos2(right, area.top() + (y + h) * u),
            )
        };

        // Search.
        let cell = row(1.2, 4.6);
        let id = Id::new("song-search");
        let shape = Panel::new(FIELD).rounded(0.8 * u);
        shape.paint(&p, Region::new(cell));
        let accept = self.suggestion_key(ui, id);
        let icon = pos2(cell.right() - 2.5 * u, cell.center().y);
        let star = Rect::from_center_size(icon - vec2(2.8 * u, 0.), vec2(2.4, 3.4) * u);
        let small = Label::new(1.3 * u, GOLD).tabular();
        let n = self.matches.len();
        let matches = count("select.matches", n);
        let width = small.measure(ui.ctx(), &matches).x;
        let field = cell
            .with_min_x(cell.left() + 1.6 * u)
            .with_max_x(star.left() - width - 2. * u);
        if ui.is_enabled() && crate::shortcuts::consume(ui.ctx(), crate::shortcuts::Command::Search)
        {
            ui.memory_mut(|m| m.request_focus(id));
        }
        let response = Field::new(tr("select.search"))
            .size(1.9)
            .bare()
            .show(ui, id, field, u, query);
        self.complete(ui, query, &response, accept);
        self.saved_searches(ui, query, &response, star, false, 0.13 * u);
        let lens = Rect::from_center_size(icon, vec2(3.2, 3.2) * u);
        let round = Panel::new(CONTROL).rounded(0.6 * u);
        let hit = press(ui, id.with("lens"), &round, lens);
        let ink = SECONDARY.lerp_to_gamma(TEXT, hit.hover);
        if query.is_empty() {
            drawing::SEARCH.paint(&p, icon, 1.9 * u, ink, 0.);
        } else {
            drawing::CROSS.paint(&p, icon, 1.7 * u, ink, 0.);
            kit::tip(ui, &hit, u, tr("select.clear_search"));
        }
        hit.ring(&p, round, lens, u);
        if hit.clicked {
            query.clear();
            ui.memory_mut(|m| m.request_focus(id));
        }
        if response.has_focus() {
            shape.ring(0.2 * u, PINK).paint(&p, Region::new(cell));
        }

        // Stars.
        let line = row(6.7, 3.2);
        let favourites = tr("select.favourites");
        let label = Label::new(1.6 * u, TEXT);
        let width = label.measure(ui.ctx(), favourites).x + 4. * u;
        let button = line.with_min_x(line.right() - width);
        let name = Label::new(1.5 * u, SECONDARY);
        let word = tr("select.star_rating");
        let start = name
            .at(&p, line.left_center(), Align2::LEFT_CENTER, word)
            .right();
        let range = line
            .with_min_x(start + 1.2 * u)
            .with_max_x(button.left() - 1.2 * u);
        let mut stars = self.filters.stars.map(|v| f64::from(v) / 10.);
        let colours = star_spectrum();
        let bar = Range::new(0., 10., 0.1, &colours).decimals(1).endless();
        if bar.show(ui, Id::new("song-stars"), range, u, &mut stars) {
            self.filters.stars = stars.map(|v| (v * 10.).round() as u8);
        }
        let only = self.filters.collection == Collection::Favorites;
        let shape = Panel::new(RAISED).rounded(0.7 * u);
        let hit = press(ui, Id::new("song-favourites"), &shape, button);
        let fill = if only {
            PINK
        } else {
            RAISED.lerp_to_gamma(HOVER, hit.hover)
        };
        let shape = Panel::new(fill).rounded(0.7 * u);
        shape.paint(&p, Region::new(button));
        label.ink(if only { INK } else { TEXT }).at(
            &p,
            button.center(),
            Align2::CENTER_CENTER,
            favourites,
        );
        hit.ring(&p, shape, button, u);
        if hit.clicked {
            self.filters.collection = if only {
                Collection::All
            } else {
                Collection::Favorites
            };
        }

        // Sort, group and collection.
        let line = row(10.9, 3.6);
        let unit = (line.width() - 2.4 * u) / 3.3;
        let sort = line.with_max_x(line.left() + 1.05 * unit);
        let group = line
            .with_min_x(sort.right() + 1.2 * u)
            .with_max_x(sort.right() + 1.2 * u + 0.95 * unit);
        let kept = line.with_min_x(group.right() + 1.2 * u);
        let title = |key, title, order| Line {
            key,
            title,
            order,
            style,
            u,
        };
        let Self {
            saved,
            filters,
            named,
            manage,
            ..
        } = self;
        let orders = &mut saved.orders;
        let mut touched = title(
            "Sort",
            tr("select.sort"),
            direction((ends_of(filters.sort), filters.reverse)),
        )
        .show(
            ui,
            sort,
            orders,
            &mut filters.sort,
            sorts(),
            Some(&mut filters.reverse),
        );
        let grouped = filters.group != Group::None;
        let ends = match (filters.group, filters.reverse_groups) {
            (Group::None, _) => tr("select.no_group_yet"),
            (Group::Length, back) => direction((Ends::Short, back)),
            (Group::Difficulty, back) => direction((Ends::Low, back)),
            (_, back) => direction((Ends::Letters, back)),
        };
        touched |= title("Group", tr("select.group"), ends).show(
            ui,
            group,
            orders,
            &mut filters.group,
            groupings(),
            grouped.then_some(&mut filters.reverse_groups),
        );
        let mut options = vec![
            (Collection::All, tr("music.all").to_owned()),
            (Collection::Favorites, tr("select.favourites").to_owned()),
            (Collection::Played, tr("select.played").to_owned()),
            (Collection::Unplayed, tr("select.unplayed").to_owned()),
        ];
        let known = named.iter();
        let known = known.map(|row| (Collection::Named(row.id), row.path.clone()));
        options.extend(known);
        if filters.reverse_collection {
            options[4..].reverse();
        }
        options.push((Collection::Manage, tr("select.manage").to_owned()));
        let ends = if filters.reverse_collection {
            tr("select.reversed_order")
        } else {
            tr("select.your_order")
        };
        let previous = filters.collection;
        touched |= title("Collection", tr("select.collection"), ends).show(
            ui,
            kept,
            orders,
            &mut filters.collection,
            options,
            Some(&mut filters.reverse_collection),
        );
        if filters.collection == Collection::Manage {
            filters.collection = previous;
            *manage = true;
        }
        saved.dirty |= touched;
        if self.mode_filter.ruleset() != ritsu_contracts::profiles::Ruleset::Osu {
            self.origins(ui, row(15.1, 3.4), u);
        }

        let changed = self.update(maps, revision, query);
        let at = pos2(star.left() - 0.8 * u, cell.center().y);
        small.at(&p, at, Align2::RIGHT_CENTER, &matches);
        changed
    }

    /// Beatmaps made for the mode or converted, and the keys of osu!mania.
    fn origins(&mut self, ui: &Ui, line: Rect, u: f32) {
        let filter = &mut self.mode_filter;
        let p = ui.painter();
        let label = Label::new(1.5 * u, SECONDARY);
        let start = Align2::LEFT_CENTER;
        if filter.conversions_only {
            let ink = label.ink(GOLD);
            ink.at(p, line.left_center(), start, tr("select.only_converted"));
            return;
        }
        let mania = filter.ruleset() == ritsu_contracts::profiles::Ruleset::Mania;
        let half = (line.width() - 1.2 * u) * 0.5;
        let cell = if mania {
            line.with_max_x(line.left() + half)
        } else {
            line
        };
        let word = tr("select.made_for");
        let x = label.at(p, cell.left_center(), start, word).right();
        let options = [
            tr("select.origin_all"),
            tr("select.native"),
            tr("select.converted"),
        ];
        let values = [None, Some(false), Some(true)];
        let mut row = values
            .iter()
            .position(|v| *v == filter.converted)
            .unwrap_or(0);
        let id = Id::new("song-origin");
        let list = Select::new(&options).fill(RAISED);
        if list.show(ui, id, cell.with_min_x(x + 1. * u), u, &mut row) {
            filter.converted = values[row];
        }
        if !mania {
            return;
        }
        let cell = line.with_min_x(cell.right() + 1.2 * u);
        let word = tr("select.keys");
        let x = label.at(p, cell.left_center(), start, word).right();
        let mut names = vec![tr("select.origin_all").to_owned()];
        names.extend((1..=18).map(|k| format!("{k}K")));
        let names: Vec<_> = names.iter().map(String::as_str).collect();
        let mut row = filter.keys.map_or(0, usize::from);
        let id = Id::new("song-keys");
        let list = Select::new(&names).fill(RAISED);
        if list.show(ui, id, cell.with_min_x(x + 1. * u), u, &mut row) {
            filter.keys = (row > 0).then_some(row as u8);
        }
    }
}
