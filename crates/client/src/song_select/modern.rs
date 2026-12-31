//! Ritsu 4.0 Song Select. This file places the parts, reads the keys and turns
//! what the player asks for into actions. Each part draws one area.
use super::{geometry, *};
use crate::carousel::modern::{Asked, Deed, Extras};
use egui::Id;
use ritsu_contracts::song_select::{Changes, Look, Score, Song, StatsView};
use ritsu_contracts::{ReplayUse, catalogue::Request};
use ritsu_framework::ui::spot::{self, Form};
use ritsu_framework::ui::{
    Gradient, Label, Panel, Region, drawing,
    kit::{Entry, Menu, Select},
    motion::{animate, out_quint},
    press,
};
use ritsu_lang::tr;
use std::collections::HashMap;

pub(crate) mod details;
pub(crate) mod draw;
mod footer;
pub(crate) mod graph;
mod info;
mod mods;
pub(crate) use mods::applied;
pub(crate) mod ranking;
pub(crate) mod stats;
#[cfg(test)]
mod tests;

/// What is known about the library and the selected difficulty.
#[derive(Default)]
pub(crate) struct About {
    pub(crate) grades: crate::shelf::Best,
    pub(crate) song: Song,
}

impl Client {
    /// Grade and accuracy of the best play of the profile in use, by row.
    pub fn set_grades(&mut self, grades: HashMap<usize, (&'static str, f64)>) {
        self.about.grades = grades;
    }
    /// Every play of the profile in use, by row.
    pub fn set_plays(&mut self, plays: HashMap<usize, Vec<Score>>) {
        self.search_index.set_plays(plays);
    }
    pub fn show_details(&mut self, shown: bool) {
        self.song.details = shown;
    }
    pub fn set_song(&mut self, song: Song) {
        self.about.song = song;
    }
    pub fn known_song(&self) -> &Song {
        &self.about.song
    }
    /// Only the numbers: the rest of the difficulty stays the same.
    pub fn set_song_insight(
        &mut self,
        insight: Option<std::sync::Arc<ritsu_contracts::song_select::Insight>>,
    ) {
        self.about.song.insight = insight;
    }
    pub fn song_insight(&self) -> Option<&std::sync::Arc<ritsu_contracts::song_select::Insight>> {
        self.about.song.insight.as_ref()
    }
}

/// Everything the parts read about the selected difficulty.
struct Scene<'a> {
    u: f32,
    view: &'a View<'a>,
    map: &'a MapInfo,
    look: &'a Look,
    mode: Ruleset,
    mods: &'a [String],
    picked: &'a ritsu_contracts::picked::Picked,
    rate: f64,
    /// Length at the chosen speed.
    seconds: f64,
    plain: Option<ritsu_contracts::Difficulty>,
    now: Option<ritsu_contracts::Difficulty>,
    song: &'a Song,
    /// Where the song is, from 0 to 1.
    position: Option<f64>,
    /// Collections with this difficulty.
    kept: String,
    clock: u64,
}

impl Scene<'_> {
    fn accepts(&self, score: &Score) -> bool {
        !self.look.same_mods || stats::same_mods(score, self.mods, self.rate)
    }
    /// Scores of the profile in use.
    fn mine(&self) -> Vec<&Score> {
        let all = self.song.scores.iter();
        all.filter(|s| s.own && self.accepts(s)).collect()
    }
    fn listed(&self) -> Vec<&Score> {
        let all = self.song.scores.iter();
        all.filter(|s| (s.own || self.look.all_profiles) && self.accepts(s))
            .collect()
    }
}

/// What the player asked for.
#[derive(Debug)]
pub(super) enum Choice {
    None,
    Look(Look),
    Favourite,
    Tag(String),
    Simulate,
    /// A play in the score book.
    Score(usize),
    /// The same, in short.
    Preview(usize),
    /// The file of a play in the other modes.
    Replay(String),
}

impl Choice {
    /// How a score opens, when it does.
    pub(super) fn of(score: &Score) -> Option<Self> {
        let replay = || score.replay.clone().map(Self::Replay);
        score.index.map(Self::Score).or_else(replay)
    }
    /// What a right click opens.
    pub(super) fn preview(score: &Score) -> Option<Self> {
        score.index.map(Self::Preview)
    }
    pub(super) fn asked(score: &Score, clicked: bool, secondary: bool) -> Option<Self> {
        if clicked {
            Self::of(score)
        } else if secondary {
            Self::preview(score)
        } else {
            None
        }
    }
}

/// Entries of the Options button, after those of the list.
#[derive(Clone, Copy)]
enum Extra {
    Deed(Deed),
    Keys,
    Watch,
    OpenReplay,
    Import,
    Ranked,
    Settings,
}

fn shade(p: &egui::Painter, r: Rect) {
    let dark = |alpha| Color32::from_rgba_unmultiplied(15, 14, 22, alpha);
    let fill = Gradient::horizontal(dark(166), dark(153));
    Panel::new(dark(166))
        .gradient(fill.stops(&[(0., dark(166)), (0.45, dark(38)), (1., dark(153))]))
        .paint(p, Region::new(r));
}

pub(crate) fn now_seconds() -> u64 {
    let since = std::time::UNIX_EPOCH.elapsed();
    since.map_or(0, |d| d.as_secs())
}

impl Client {
    /// `covered`: a window is open over the screen, which no longer reacts.
    pub(super) fn modern(
        &mut self,
        ctx: &Context,
        view: &View<'_>,
        action: &mut Action,
        covered: bool,
    ) {
        // A panel of the bar takes the pointer and the keys, but darkens nothing.
        let blocked = covered || topbar::is_open(ctx);
        // Its speaker is in the bar.
        self.song.muted = false;
        crate::page(ctx, |ui| {
            self.modern_screen(ui, view, action, covered, blocked)
        });
    }

    fn modern_screen(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        action: &mut Action,
        covered: bool,
        blocked: bool,
    ) {
        let ctx = &ui.ctx().clone();
        let screen = ui.max_rect();
        let settings = &view.settings.interface;
        let look = &view.settings.song_select;
        backdrop(ui.painter(), screen);
        crate::chips::set_badges(ctx, look.mod_badges);
        self.heading
            .draw_selection_cover(ui, screen, view.settings.select_blur, true, false);
        shade(ui.painter(), screen);
        // The mods are chosen in front of all this.
        let choosing = self.song.mods_open;
        let mut front = ui.new_child(egui::UiBuilder::new().max_rect(screen));
        let reached = !blocked;
        let blocked = blocked || choosing;
        if covered {
            crate::arrange::rest(&mut front);
            crate::arrange::rest(ui);
        }
        if choosing {
            ui.disable();
        }

        let top = topbar::selection_height(ctx, settings.placement(Slot::TopBar));
        let mut heights = geometry::Heights {
            info: info::height(look, info::opened(ctx, look)),
            filters: 0.,
        };
        let unit = geometry::unit(screen);
        let u = |slot| unit * settings.placement(slot).scale;
        let id = Id::new("song-advanced-open");
        let open = animate(ctx, id, f32::from(look.advanced), 0., 0.25, out_quint);
        if open > 0. {
            // Their number of lines depends on the width, which stays the same.
            let width = frames(screen, top, settings, heights)[0].1.width();
            let u = u(Slot::Search);
            heights.filters = open * self.search_index.advanced_height(ctx, width, u);
        }
        let areas = frames(screen, top, settings, heights);
        arrange::note_all(ctx, settings, &areas);
        let area = |slot| areas.iter().find(|a| a.0 == slot).map_or(screen, |a| a.1);
        let visible = |slot| settings.placement(slot).visible;

        self.song.typing = ctx.wants_keyboard_input();
        // An open list or menu keeps the keys to itself.
        let keys = !blocked
            && !view.lazer_busy
            && !Menu::is_open(ctx)
            && !Select::is_open(ctx)
            && !ctx.wants_keyboard_input()
            && !ctx.memory(|m| m.any_popup_open());

        // The beatmaps and the scores scroll. Elsewhere the wheel is for the volume.
        let scrolls = |at| {
            [Slot::List, Slot::Ranking]
                .into_iter()
                .any(|slot| visible(slot) && area(slot).contains(at))
        };
        let aside = ctx
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|at| !scrolls(at));
        let free = !blocked && !Menu::is_open(ctx) && !Select::is_open(ctx);
        if aside && free && crate::wheel_now(ctx).is_none() && !self.over_queue(ctx) {
            crate::let_wheel_set_volume(ctx, crate::Wheel::Volume);
        }

        let bottom = area(Slot::Footer).top();
        let bottom = if visible(Slot::Footer) {
            bottom
        } else {
            screen.bottom()
        };
        let place = Rect::from_min_max(
            egui::pos2(screen.left(), screen.top() + top),
            egui::pos2(screen.right(), bottom),
        );
        let parts =
            [Slot::Footer, Slot::Back].map(|slot| visible(slot).then(|| (area(slot), u(slot))));
        if choosing && self.mods.risen(ctx) {
            // Nothing of the rest can be told apart under them.
            self.modern_mods(&mut front, view, action, place, unit, parts, reached);
            return;
        }

        let bar = if visible(Slot::Footer) {
            bottom
        } else {
            screen.bottom()
        };
        for (slot, name) in [
            (Slot::List, "select.list"),
            (Slot::Search, "select.filter"),
            (Slot::Info, "select.info"),
            (Slot::Ranking, "select.ranking"),
        ] {
            if visible(slot) {
                let part = area(slot);
                let part = part.with_max_y(part.bottom().min(bar - 0.9 * unit));
                spot::mark(ctx, name, part, Form::Upright);
            }
        }
        if visible(Slot::Play) {
            spot::mark(ctx, "select.logo", area(Slot::Play), Form::Round);
        }

        let mut choices = crate::library::Choices {
            look: *look,
            converted: view.settings.show_converted,
        };
        let changed = if visible(Slot::Search) {
            arrange::part(ui, settings, Slot::Search, |ui| {
                self.search_index.panel(
                    ui,
                    area(Slot::Search),
                    u(Slot::Search),
                    &mut self.search,
                    view.maps,
                    view.library_revision,
                    &mut choices,
                )
            })
        } else {
            self.search_index
                .update(view.maps, view.library_revision, &self.search)
        };
        let ready = self.search_index.position(view.selected).is_some() && !view.lazer_busy;
        let reveal = changed || self.song.last != Some(view.selected);
        self.song.last = Some(view.selected);
        self.song.empty = self.search_index.matches.is_empty();
        arrange::part(ui, settings, Slot::List, |ui| {
            let list = area(Slot::List);
            let wide = carousel::bar_width(false, u(Slot::List));
            let over = [Slot::Footer, Slot::Play].into_iter();
            let bar = geometry::bar_room(list, wide, over.filter(|s| visible(*s)).map(area));
            self.modern_list(ui, view, action, (list, bar), reveal, keys);
        });

        if view.maps.is_empty() || view.lazer_busy || self.song.empty {
            if visible(Slot::Info) {
                arrange::part(ui, settings, Slot::Info, |ui| {
                    self.nothing(ui, area(Slot::Info), u(Slot::Info), view);
                });
            }
        } else if ready {
            self.modern_song(ui, view, action, |slot| {
                visible(slot).then(|| (area(slot), u(slot)))
            });
        } else if let Some(first) = self.search_index.matches.first()
            && !blocked
            && matches!(action, Action::None)
        {
            *action = Action::Select(*first);
        }

        if visible(Slot::Footer) {
            let bar = area(Slot::Footer);
            let fill = Color32::from_rgba_unmultiplied(20, 21, 29, 247);
            ui.painter().rect_filled(bar, 0., fill);
        }
        if choosing {
            self.modern_mods(&mut front, view, action, place, unit, parts, reached);
            return;
        }
        self.mods.leave();
        self.modern_footer(ui, view, action, keys, |slot| {
            visible(slot).then(|| (area(slot), u(slot)))
        });
        if visible(Slot::Back)
            && arrange::part(ui, settings, Slot::Back, |ui| {
                crate::footer::back(ui, Id::new("song-back"), area(Slot::Back), u(Slot::Back))
            })
        {
            self.home = true;
        }
        if visible(Slot::Play)
            && arrange::part(ui, settings, Slot::Play, |ui| {
                let ready = ready && !blocked;
                self.menu.select_logo(ui, area(Slot::Play), ready)
            })
        {
            *action = Action::Play;
        }
        if keys && let Some(look) = self.shortcuts(ctx, view, action) {
            *action = Action::SongSelect(look);
        }
        if choices.look != *look {
            *action = Action::SongSelect(choices.look);
        } else if choices.converted != view.settings.show_converted {
            *action = Action::ShowConverted(choices.converted);
        }
        self.options(ui, view, action, unit);
        self.follow_menu(ctx, view, action);
        self.library_menu(ui, view, unit, action);
    }

    fn modern_list(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        action: &mut Action,
        (area, bar): (Rect, egui::Rangef),
        reveal: bool,
        keys: bool,
    ) {
        let placement = view.settings.interface.placement(Slot::List);
        // An empty area still handles navigation through the same index.
        let area = if placement.visible {
            area
        } else {
            Rect::from_min_size(area.min, egui::Vec2::ZERO)
        };
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt("songs").max_rect(area));
        // The selected row comes out on the left.
        let clip = area.with_min_x(area.left() - 4. * geometry::unit(ui.max_rect()));
        child.set_clip_rect(clip.intersect(ui.clip_rect()));
        if view.lazer_busy {
            child.disable();
        }
        let cover = self.heading.cover(0.);
        *action = self.song.carousel.show(
            &mut child,
            view,
            &self.search_index,
            reveal,
            keys,
            &mut self.game.skin,
            cover.map(|(_, texture)| lazer::Cover::of(&texture)),
            &Extras {
                grades: &self.about.grades,
                mode: self.mode.ruleset,
                u: geometry::unit(ui.max_rect()) * placement.scale,
                bar,
            },
        );
    }

    /// Codes of the chosen mods.
    pub(super) fn chosen_mods(&self, view: &View<'_>) -> Vec<String> {
        let codes = self.picked(view).codes().into_iter();
        codes.map(Into::into).collect()
    }

    fn modern_song(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        action: &mut Action,
        area: impl Fn(Slot) -> Option<(Rect, f32)>,
    ) {
        let map = &view.maps[view.selected];
        let look = &view.settings.song_select;
        let sets = &view.settings.interface;
        let picked = self.picked(view);
        let mods: Vec<String> = picked.codes().into_iter().map(Into::into).collect();
        let insight = self.about.song.insight.as_deref();
        let now = insight.map(|i| i.now).or(map.difficulty);
        // Without mods both are the same, and no thread has to say so.
        let plain = insight
            .map(|i| i.plain)
            .or(map.difficulty.filter(|_| mods.is_empty()));
        let rate = if self.mode.ruleset == Ruleset::Osu {
            view.config.rate()
        } else {
            now.map_or(1., |d| d.clock_rate)
        };
        let rate = if rate > 0. { rate } else { 1. };
        let named = self.search_index.named.iter();
        let kept: Vec<_> = named
            .filter(|row| row.query.is_none() && row.maps.contains(&view.selected))
            .map(|row| row.name.as_str())
            .collect();
        let mut scene = Scene {
            u: 0.,
            view,
            map,
            look,
            mode: self.mode.ruleset,
            mods: &mods,
            picked: &picked,
            rate,
            seconds: (map.duration_ms / 1000. / rate).max(0.),
            plain,
            now,
            song: &self.about.song,
            position: self
                .media
                .position()
                .map(|s| s * 1000. / map.duration_ms.max(1.)),
            kept: kept.join(", "),
            clock: now_seconds(),
        };
        let mut choice = Choice::None;
        if let Some((area, u)) = area(Slot::Info) {
            scene.u = u;
            choice = arrange::part(ui, sets, Slot::Info, |ui| info::show(ui, area, &scene));
        }
        if let Some((area, u)) = area(Slot::Ranking) {
            scene.u = u;
            arrange::part(ui, sets, Slot::Ranking, |ui| {
                let (body, next) = ranking::tabs(ui, area, &scene, &mut self.song.details);
                if let Some(look) = next {
                    choice = Choice::Look(look);
                }
                let next = if self.song.details {
                    details::show(ui, body, &scene)
                } else {
                    ranking::show(ui, body, &scene)
                };
                if !matches!(next, Choice::None) {
                    choice = next;
                }
            });
        }
        match choice {
            Choice::None => {}
            Choice::Look(look) => *action = Action::SongSelect(look),
            Choice::Favourite => *action = Action::Favorite(view.selected),
            Choice::Tag(tag) => self.search = tag,
            Choice::Simulate => *action = Action::Simulate,
            Choice::Score(index) => *action = self.open_score(index),
            Choice::Preview(index) => self.score_details(index),
            Choice::Replay(file) => {
                let (mode, id) = (self.mode.ruleset, self.score_key().to_owned());
                *action = Action::NativeReplay(mode, id, file, ReplayUse::Results);
            }
        }
    }

    fn modern_footer(
        &mut self,
        ui: &Ui,
        view: &View<'_>,
        action: &mut Action,
        keys: bool,
        area: impl Fn(Slot) -> Option<(Rect, f32)>,
    ) {
        use footer::Module;
        use shortcuts::Command as Cmd;
        let ctx = ui.ctx();
        let screen = ui.max_rect();
        let picked = self.picked(view);
        let mods: Vec<String> = picked.codes().into_iter().map(Into::into).collect();
        let any = !self.song.empty && !view.lazer_busy;
        let footer = area(Slot::Footer);
        for (i, module) in Module::ALL.into_iter().enumerate() {
            let command = match module {
                Module::Mods => Some(Cmd::Mods),
                Module::Random => Some(Cmd::Random),
                Module::Options => Some(Cmd::MapOptions),
                Module::Edit => Some(Cmd::EditInterface),
                _ => None,
            };
            let enabled = match module {
                Module::Mods => !view.lazer_busy,
                Module::Random => any,
                _ => true,
            };
            let badge = match module {
                Module::Queue => [self.queue.items.len(), self.asked()],
                _ => [0; 2],
            };
            let key = command.map_or_else(
                || if module == Module::Queue { "Tab" } else { "" }.to_owned(),
                |c| c.active(ctx).label(),
            );
            let place = match module {
                Module::Mods => area(Slot::Mods),
                _ => footer.map(|(_, u)| (geometry::module(screen, i), u)),
            };
            let (mut clicked, mut second) = (false, false);
            if let Some((rect, u)) = place {
                (clicked, second) = module.show(ui, rect, u, &key, badge, enabled);
                if module == Module::Mods {
                    spot::mark(ctx, "select.mods", draw::slanted(rect), Form::Leaning);
                    footer::bubble(ui, rect, u, &mods, &picked);
                }
            }
            let asked = module == Module::Random && std::mem::take(&mut self.song.random);
            clicked |= enabled && (asked || keys && command.is_some_and(|c| c.pressed(ctx)));
            match module {
                Module::Mods if clicked => self.song.mods_open = true,
                Module::Mods if second && !mods.is_empty() => {
                    cue::play(ctx, Cue::Off);
                    *action = if self.mode.ruleset == Ruleset::Osu {
                        Action::Mods(0)
                    } else {
                        Action::ModeMod(0)
                    };
                }
                Module::Random if second || any && keys && Cmd::PreviousRandom.once(ctx) => {
                    self.previous_random(ctx, view, action);
                }
                Module::Random if clicked => self.random_map(ctx, view, action),
                Module::Queue if clicked => self.toggle_queue(),
                Module::Collections if clicked => {
                    let row = if any { view.selected } else { usize::MAX };
                    self.open_collections_of(row);
                }
                Module::Collections if second && any => {
                    let at = place.map_or(screen.left_bottom(), |(rect, _)| rect.left_top());
                    self.choose_collections(ctx, vec![view.selected], at);
                }
                Module::Options if clicked => {
                    let (rect, u) = place.unwrap_or((screen, geometry::unit(screen)));
                    // The menu keeps itself inside the window: over the button.
                    let rise = 4. + 3.9 * self.option_list(view).len() as f32;
                    let at = rect.left_top() - vec2(0., rise * u);
                    Menu::open(ctx, Id::new("song-options"), at);
                }
                Module::Edit if clicked => self.edit_screen(view.settings, None),
                _ => {}
            }
        }
    }

    fn previous_random(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) {
        let index = &self.search_index;
        let previous = std::iter::from_fn(|| self.song.random_history.pop_front())
            .find(|&row| row != view.selected && index.position(row).is_some());
        match previous {
            Some(row) => {
                cue::play(ctx, Cue::Random);
                *action = Action::Select(row);
            }
            None => self.notices.say(tr("select.no_previous").into()),
        }
    }

    fn shortcuts(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) -> Option<Look> {
        let look = &view.settings.song_select;
        use shortcuts::Command as Cmd;
        self.speed_shortcut(ctx, view, action);
        if Cmd::RefreshMaps.once(ctx) {
            if view.lazer_linked.is_some() {
                *action = Action::RefreshLazer;
            } else {
                self.open_settings(view.settings);
                self.select_settings_category("library");
            }
        }
        if Cmd::QueueAdd.once(ctx) && !self.song.empty {
            *action = Action::Queue(QueueAction::Add);
        }
        if Cmd::QueueNext.once(ctx) && !self.song.empty {
            *action = Action::Queue(QueueAction::Next);
        }
        if Cmd::BeatmapStats.once(ctx) && look.stats != StatsView::Open {
            return Some(Look {
                open: !look.open,
                ..*look
            });
        }
        if Cmd::ModChanges.once(ctx) {
            let (changes, name) = match look.changes {
                Changes::Both => (Changes::Difference, tr("select.changes_difference")),
                Changes::Difference => (Changes::Colour, tr("select.changes_colour")),
                Changes::Colour => (Changes::Both, tr("select.changes_both")),
            };
            self.notices.say(name.into());
            return Some(Look { changes, ..*look });
        }
        None
    }

    fn option_list(&self, view: &View<'_>) -> Vec<(Entry<'static>, Extra)> {
        let mut list = Vec::new();
        let standard = self.mode.ruleset == Ruleset::Osu;
        let selected = !view.lazer_busy && self.search_index.position(view.selected).is_some();
        if selected {
            let mut deed = |name, icon, deed| {
                list.push((Entry::new(name, icon), Extra::Deed(deed)));
            };
            deed(tr("select.simulate"), drawing::CALCULATOR, Deed::Simulate);
            deed(tr("select.collections"), drawing::BOOK, Deed::Collections);
            deed(tr("continue.add"), drawing::QUEUE, Deed::Queue);
            if standard {
                deed(tr("select.edit_beatmap"), drawing::PENCIL, Deed::Edit);
            }
            deed(tr("select.osu_page"), drawing::OUTSIDE, Deed::Page);
            deed(tr("get.similar"), drawing::OUTSIDE, Deed::Similar);
            deed(tr("select.hide"), drawing::EYE_CLOSED, Deed::Hide);
            if !standard {
                let keys = Entry::new(tr("select.keys_replays"), drawing::GEAR);
                list.push((keys, Extra::Keys));
            }
            if view.can_replay {
                let watch = Entry::new(tr("select.watch"), drawing::PLAY);
                list.push((watch.apart(), Extra::Watch));
            }
        }
        let replay = Entry::new(tr("select.open_replay"), drawing::FOLDER);
        list.push((replay.apart(), Extra::OpenReplay));
        if !view.lazer_busy {
            let import = Entry::new(tr("select.import"), drawing::PLUS);
            list.push((import, Extra::Import));
        }
        let ranked = Entry::new(tr("select.local_ranked"), drawing::USER);
        list.push((ranked, Extra::Ranked));
        let settings = Entry::new(tr("bar.settings"), drawing::GEAR);
        list.push((settings, Extra::Settings));
        list
    }

    fn options(&mut self, ui: &Ui, view: &View<'_>, action: &mut Action, u: f32) {
        if !Menu::is_open(ui.ctx()) {
            return;
        }
        let list = self.option_list(view);
        let entries: Vec<_> = list.iter().map(|o| o.0).collect();
        let Some(chosen) = Menu::show(ui, Id::new("song-options"), u, &entries) else {
            return;
        };
        match list[chosen].1 {
            Extra::Deed(deed) => self.song.carousel.ask(view.selected, deed),
            Extra::Keys => *action = Action::ModeAdvanced,
            Extra::Watch => *action = Action::Replay,
            Extra::OpenReplay => {
                let dialog = rfd::FileDialog::new().add_filter("Replay", &["osr", "orr"]);
                if let Some(path) = dialog.pick_file() {
                    *action = Action::OpenReplay(path);
                }
            }
            Extra::Import => {
                if let Some(import) = crate::library::pick_osz() {
                    *action = import;
                }
            }
            Extra::Ranked => self.open_ranked(),
            Extra::Settings => self.open_settings(view.settings),
        }
    }

    /// Does what was chosen in a menu, once its difficulty is selected.
    fn follow_menu(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) {
        if !matches!(action, Action::None) {
            return;
        }
        match self.song.carousel.asked(view.selected) {
            None => {}
            Some(Asked::Select(row)) => *action = Action::Select(row),
            Some(Asked::Now(row, deed)) => match deed {
                Deed::Play => *action = Action::Play,
                Deed::After => *action = Action::Queue(QueueAction::First(row)),
                Deed::Queue => *action = Action::Queue(QueueAction::AddMany(vec![row])),
                Deed::Favourite => *action = Action::Favorite(row),
                Deed::Simulate => *action = Action::Simulate,
                Deed::Edit => *action = Action::BeatmapEditor,
                Deed::Collections => {
                    let at = ctx.input(|i| i.pointer.latest_pos()).unwrap_or_default();
                    self.choose_collections(ctx, vec![row], at);
                }
                Deed::Page => *action = Action::Catalogue(Request::Page),
                Deed::Similar => *action = Action::Catalogue(Request::Similar),
                Deed::Hide => *action = Action::HideDifficulty,
            },
        }
    }

    /// In the place of the beatmap, when there is none.
    fn nothing(&mut self, ui: &Ui, area: Rect, u: f32, view: &View<'_>) {
        let p = ui.painter();
        let area = area.with_max_y(area.top() + 13.6 * u);
        Panel::new(draw::HEAD)
            .corners([0., 1.2 * u, 1.2 * u, 0.])
            .slanted()
            .paint(
                p,
                Region::new(draw::leaning(area.with_min_x(area.left() - 6. * u))),
            );
        let left = area.left() + 2.4 * u;
        let title = if view.lazer_busy {
            tr("select.reading_library")
        } else if view.maps.is_empty() {
            tr("empty.title")
        } else {
            tr("select.no_beatmap")
        };
        let label = Label::new(2.8 * u, TEXT).weight(800);
        let right = area.right() - 3. * u;
        draw::line(
            p,
            egui::pos2(left, area.top() + 4. * u),
            right,
            label,
            title,
        );
        if view.lazer_busy {
            return;
        }
        let names = if view.maps.is_empty() {
            vec![tr("empty.get"), tr("empty.link")]
        } else {
            vec![tr("select.show_all")]
        };
        let mut x = left;
        for (i, name) in names.into_iter().enumerate() {
            let label = Label::new(1.7 * u, TEXT).bold();
            let width = label.measure(ui.ctx(), name).x + 3.6 * u;
            let cell =
                Rect::from_min_size(egui::pos2(x, area.top() + 7.6 * u), vec2(width, 4. * u));
            x = cell.right() + u;
            let shape = Panel::new(CONTROL).rounded(0.8 * u);
            let hit = press(ui, Id::new(("song-nothing", i)), &shape, cell);
            Panel::new(CONTROL.lerp_to_gamma(HOVER, hit.hover))
                .rounded(0.8 * u)
                .paint(p, Region::new(cell));
            label.at(p, cell.center(), Align2::CENTER_CENTER, name);
            hit.ring(p, shape, cell, u);
            if hit.clicked {
                match (view.maps.is_empty(), i) {
                    (true, 0) => self.open_catalogue(),
                    (true, _) => self.data_source.open(),
                    _ => {
                        self.search.clear();
                        self.search_index.show_all();
                    }
                }
            }
        }
    }
}
