//! Rows of the 4.0 list: which panel, where, and what can be done with it.
use super::{Carousel, paint::Row};
use crate::{
    map_panel::{DIFFICULTY, Difficulty, GROUP, Group, SET, Set, Shape},
    presentation::lazer::Cover,
};
use egui::{Id, Rect, Ui, pos2, vec2};
use ritsu_contracts::{View, profiles::Ruleset, song_select::Panels};
use ritsu_framework::ui::{
    SLANT, drawing,
    kit::{Entry, Menu},
    motion::{animate, out_quint},
};
use ritsu_lang::tr;

/// What the list needs besides the library.
pub(crate) struct Extras<'a> {
    pub grades: &'a crate::shelf::Best,
    pub mode: Ruleset,
    pub u: f32,
    /// Where the scroll bar goes: nothing may cover it.
    pub bar: egui::Rangef,
}

/// What to do about a right click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asked {
    /// This difficulty has to be selected first.
    Select(usize),
    Now(usize, Deed),
}

/// Asked for with a right click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Deed {
    Play,
    /// Before the rest of the queue.
    After,
    Queue,
    Favourite,
    Simulate,
    Edit,
    Collections,
    /// Its page on osu!.
    Page,
    /// What is close to it, on BoBERT.
    Similar,
    Hide,
}

/// What a row did this frame.
#[derive(Default)]
pub(super) struct Touched {
    pub clicked: bool,
    pub secondary: bool,
}

pub(super) fn shape(view: &View<'_>) -> Shape {
    match view.settings.song_select.panels {
        Panels::Slanted => Shape::Slanted,
        Panels::Classic => Shape::Classic,
    }
}

/// Name of a group as the player reads it.
pub(super) fn group_name(name: &str) -> String {
    let number = |suffix: &str| name.strip_suffix(suffix)?.parse::<u32>().ok();
    match name {
        "Played" => tr("select.played").into(),
        "Unplayed" => tr("select.unplayed").into(),
        "Unknown" => tr("select.unknown").into(),
        "No pp" => tr("select.without_pp").into(),
        _ if crate::library::pp_group_name(name).is_some() => {
            crate::library::pp_group_name(name).unwrap_or(name).into()
        }
        _ => number(" stars")
            .map(|n| ritsu_lang::count("select.stars", n as usize))
            .or_else(|| number(" min").map(|n| ritsu_lang::count("select.minutes", n as usize)))
            .unwrap_or_else(|| name.into()),
    }
}

/// Rows lean away from the middle of the list, and the selected one comes out.
fn inset(shape: Shape, row: &Row<'_>, selected: f32, from_middle: f32) -> f32 {
    let curve = from_middle * from_middle * 6.;
    let difficulty = matches!(row, Row::Difficulty(_));
    curve
        + match (shape, difficulty) {
            (Shape::Slanted, true) => 6.2 - 2.8 * selected,
            (Shape::Slanted, false) => -2.8 * selected,
            (Shape::Classic, true) => 7.9 - 5.5 * selected,
            (Shape::Classic, false) => 9. - 11. * selected,
        }
}

pub(super) struct Place {
    pub bounds: Rect,
    /// Top of the row.
    pub top: f32,
    pub u: f32,
    pub open: bool,
}

impl Carousel {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn row(
        &mut self,
        ui: &mut Ui,
        id: Id,
        view: &View<'_>,
        row: &Row<'_>,
        place: &Place,
        extras: &Extras<'_>,
        cover: Option<Cover>,
    ) -> Touched {
        let shape = shape(view);
        let &Place {
            bounds,
            top,
            u,
            open,
        } = place;
        let height = u * match row {
            Row::Set(..) => SET,
            Row::Difficulty(_) => DIFFICULTY,
            Row::Group(..) => GROUP,
        };
        let on = animate(
            ui.ctx(),
            id.with("out"),
            f32::from(open && !matches!(row, Row::Group(..))),
            0.,
            0.4,
            out_quint,
        );
        let half = bounds.height().max(1.) * 0.5;
        let from_middle = (top + height * 0.5 - bounds.center().y) / half;
        let left = bounds.left() + (3. + inset(shape, row, on, from_middle)) * u;
        let mut rect =
            Rect::from_min_max(pos2(left, top), pos2(bounds.right() + 3. * u, top + height));
        if shape == Shape::Slanted {
            rect = rect.expand2(vec2(0.5 * SLANT * height, 0.));
        }
        // Rows leave under the filters without a hard edge.
        let fade = ((rect.bottom() - bounds.top()) / (height + 2. * u)).clamp(0., 1.);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        child.multiply_opacity(fade);
        let ui = &child;
        let difficulty = |index: usize| {
            let map = &view.maps[index];
            Difficulty {
                name: &map.version,
                mapper: &map.creator,
                mode: extras.mode,
                stars: map.difficulty.map(|d| d.stars),
                grade: extras.grades.get(&index).map(|best| best.0),
            }
        };
        let hit = match row {
            Row::Group(name, sets) => {
                let name = group_name(name);
                let group = Group {
                    name: &name,
                    sets: *sets,
                };
                shape.group(ui, id, rect, u, open, &group)
            }
            &Row::Difficulty(index) => shape.difficulty(ui, id, rect, u, open, &difficulty(index)),
            Row::Set(index, ids) => {
                let map = &view.maps[*index];
                let cover = cover.or_else(|| self.thumbs.get(ui.ctx(), &map.catalogue));
                let stars: Vec<f64> = ids
                    .iter()
                    .map(|&i| view.maps[i].difficulty.map_or(0., |d| d.stars))
                    .collect();
                let set = Set {
                    title: &map.title,
                    artist: &map.artist,
                    status: map.catalogue.set_status.or(map.catalogue.status),
                    stars: &stars,
                    cover: cover.map(|c| (c.texture, c.size)),
                    alone: self.individual.then(|| difficulty(*index)),
                };
                shape.set(ui, id, rect, u, open, &set)
            }
        };
        Touched {
            clicked: hit.clicked,
            secondary: hit.secondary,
        }
    }

    /// Call every frame. Gives the chosen action once.
    pub(super) fn menu(&mut self, ui: &Ui, view: &View<'_>, extras: &Extras<'_>) {
        let owner = Id::new("song-menu");
        let Some(index) = self.pointed.filter(|_| Menu::is_open(ui.ctx())) else {
            self.pointed = None;
            return;
        };
        let Some(map) = view.maps.get(index) else {
            return;
        };
        let favourite = if map.favorite {
            tr("select.unfavourite")
        } else {
            tr("select.favourite")
        };
        let mut entries = vec![
            (Entry::new(tr("select.play"), drawing::PLAY), Deed::Play),
            (Entry::new(tr("queue.after"), drawing::NEXT), Deed::After),
            (Entry::new(tr("continue.add"), drawing::QUEUE), Deed::Queue),
            (Entry::new(favourite, drawing::HEART), Deed::Favourite),
        ];
        let simulate = Entry::new(tr("select.simulate"), drawing::CALCULATOR);
        entries.push((simulate.apart(), Deed::Simulate));
        if extras.mode == Ruleset::Osu {
            let edit = Entry::new(tr("select.edit_beatmap"), drawing::PENCIL);
            entries.push((edit, Deed::Edit));
        }
        let collections = Entry::new(tr("select.collections"), drawing::BOOK);
        entries.push((collections, Deed::Collections));
        let page = Entry::new(tr("select.osu_page"), drawing::OUTSIDE);
        entries.push((page.apart(), Deed::Page));
        let similar = Entry::new(tr("get.similar"), drawing::OUTSIDE);
        entries.push((similar, Deed::Similar));
        let hide = Entry::new(tr("select.hide"), drawing::EYE_CLOSED);
        entries.push((hide.apart(), Deed::Hide));
        let lines: Vec<_> = entries.iter().map(|e| e.0).collect();
        if let Some(chosen) = Menu::show(ui, owner, extras.u, &lines) {
            self.asked = Some((index, entries[chosen].1));
        }
    }

    pub(super) fn open_menu(&mut self, ui: &Ui, index: usize) {
        let at = ui.input(|i| i.pointer.latest_pos()).unwrap_or_default();
        Menu::open(ui.ctx(), Id::new("song-menu"), at);
        self.pointed = Some(index);
    }

    /// The same actions, from another menu.
    pub(crate) fn ask(&mut self, index: usize, deed: Deed) {
        self.asked = Some((index, deed));
    }

    /// Chosen in the menu of a row. Most of them act on the selected
    /// difficulty, so another one is selected first.
    pub(crate) fn asked(&mut self, selected: usize) -> Option<Asked> {
        let (index, deed) = self.asked?;
        let direct = matches!(deed, Deed::Queue | Deed::After | Deed::Favourite);
        if direct || index == selected {
            self.asked = None;
            self.moved = false;
            return Some(Asked::Now(index, deed));
        }
        if std::mem::replace(&mut self.moved, true) {
            // The selection was refused.
            self.asked = None;
            self.moved = false;
            return None;
        }
        Some(Asked::Select(index))
    }
}
