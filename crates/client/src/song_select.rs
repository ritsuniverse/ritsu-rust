use super::*;
use crate::carousel::modern::Extras;
use ritsu_contracts::profiles::Ruleset;
mod geometry;
pub(crate) mod modern;
pub(crate) use geometry::mode_x;
pub(crate) use modern::{About, stats};
#[cfg(test)]
pub(crate) mod tests;
use crate::presentation::{lazer, stable as classic};
use crate::select_skin::Part;
use controls::Icon;
pub(crate) use geometry::{frames, narrow, placed, unit};
use ritsu_contracts::ReplayUse;
use ritsu_contracts::interface::{Preset, Slot};
use ritsu_contracts::song_select::{Look, Score, ScoreSort};
use ritsu_framework::ui::{
    cue::{self, Cue},
    kit::Scroll,
};
use ritsu_lang::tr;
/// Height of the beatmap's information with its graph, in units.
pub(crate) const OPEN: geometry::Heights = geometry::Heights {
    info: 38.95,
    filters: 0.,
};

#[derive(Default)]
pub(super) struct State {
    carousel: carousel::Carousel,
    last: Option<usize>,
    muted: bool,
    pub(crate) details: bool,
    modes: bool,
    options: bool,
    pub(super) mods_open: bool,
    pub(crate) empty: bool,
    notice: Option<(String, f64)>,
    random_history: std::collections::VecDeque<usize>,
    /// A random beatmap was asked for from elsewhere.
    random: bool,
    library: u32,
    /// Escape first leaves the text being typed.
    pub(super) typing: bool,
}
impl Client {
    /// Another beatmap among those listed.
    fn random_map(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) {
        let pool = &self.search_index.matches;
        if pool.is_empty() {
            return;
        }
        cue::play(ctx, Cue::Random);
        let mut j = ctx.input(|k| (k.time * 1e6) as usize) % pool.len();
        if pool[j] == view.selected {
            j = (j + 1) % pool.len();
        }
        if view.settings.random_sets {
            let mut sets = std::collections::BTreeMap::new();
            for &idx in pool {
                let map = &view.maps[idx];
                let key = map.catalogue.set_id.as_ref().map_or(
                    (None, &map.artist[..], &map.title[..], &map.creator[..]),
                    |id| (Some(id), "", "", ""),
                );
                sets.entry(key).or_insert(idx);
            }
            let pick = sets
                .values()
                .nth(ctx.input(|i| (i.time * 1e6) as usize) % sets.len())
                .copied()
                .unwrap();
            *action = Action::Select(if pick == view.selected {
                sets.values().copied().find(|&v| v != pick).unwrap_or(pick)
            } else {
                pick
            });
        } else {
            *action = Action::Select(pool[j]);
        }
        if let Action::Select(next) = *action
            && next != view.selected
        {
            self.song.random_history.truncate(63);
            self.song.random_history.push_front(view.selected);
        }
    }
}
impl State {
    pub(super) fn changed_mode(&mut self) {
        self.changed_screen();
        self.last = None;
        self.random_history.clear();
    }
    /// Closes what was open over it.
    pub(super) fn changed_screen(&mut self) {
        self.modes = false;
        self.mods_open = false;
        self.options = false;
    }
    pub(super) fn mods_shown(&self) -> bool {
        self.mods_open
    }
    pub(super) fn open_mods(&mut self) {
        self.mods_open = true;
    }
    pub(super) fn ask_random(&mut self) {
        self.random = true;
    }
    pub(super) fn modal(&self) -> bool {
        self.options || self.mods_open || self.modes
    }
}
fn region(ui: &mut Ui, name: &str, r: Rect) -> Ui {
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(name).max_rect(r));
    child.set_clip_rect(r.intersect(ui.clip_rect()));
    child
}
impl Client {
    /// Indices from the last painted carousel, with the open set first.
    pub fn rating_priority(&self) -> &[usize] {
        if self.in_selection() {
            &self.song.carousel.rating_priority
        } else {
            &[]
        }
    }
    #[doc(hidden)]
    pub fn selection_painted(&self) -> bool {
        self.song.carousel.painted_selection
    }
    #[doc(hidden)]
    pub fn benchmark_scroll(&mut self, rank: usize) {
        self.song.carousel.scroll_test = Some(rank);
    }
    #[doc(hidden)]
    pub fn benchmark_ratings(&self) -> &[usize] {
        &self.song.carousel.visible_ratings
    }
    #[doc(hidden)]
    pub fn benchmark_visible(&self) -> bool {
        self.song.carousel.painted_row
    }
    pub fn page_offset(&self) -> usize {
        self.song.carousel.page_offset
    }
    pub fn take_page_jump(&self) -> Option<usize> {
        self.song.carousel.jump.take()
    }
    pub fn in_selection(&self) -> bool {
        !self.home && !self.settings.is_open()
    }
    pub fn preview_enabled(&self) -> bool {
        !self.song.muted && self.listens().is_none()
    }
    pub(super) fn selection(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) {
        if self.song.library != view.library_revision as u32 {
            self.song.library = view.library_revision as u32;
            self.song.random_history.clear();
        }
        self.heading
            .update_cover(ctx, view.cover, view.library_revision & 0xffff_ffff);
        self.search_index.mode_filter.sync(&self.mode);
        self.search_index
            .mode_filter
            .apply_default(view.settings.show_converted);
        self.search_index.pp_step = view.settings.song_select.pp_step;
        let modes_were_open = self.song.modes;
        let stable = view.settings.interface.preset() == Preset::Stable;
        let covered =
            self.settings_open() || self.data_source.open || self.song.modes || self.song.options;
        if stable && self.song.mods_open {
            // The same mods as in the other sets.
            self.mods_alone(ctx, view, action, covered);
        } else if stable {
            self.mods.leave();
            self.stable(ctx, view, action, covered);
        } else {
            self.modern(ctx, view, action, covered);
        }
        if std::mem::take(&mut self.search_index.manage) {
            self.open_collections();
        }
        if self.song.modes {
            if modes_were_open {
                self.mode_picker(ctx, view, action);
            }
        } else if self.song.options {
            self.dialog(ctx, view, action);
        }
        if self.data_source.open {
            self.data_source.show(ctx, view, action);
        }
    }
    fn speed_shortcut(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) {
        if !matches!(action, Action::None) || self.song.empty {
            return;
        }
        if let Some(step) = crate::mods::speed_step(ctx) {
            let mut picked = self.picked(view);
            if let Some(message) = self.mods.step_speed(&mut picked, step) {
                self.notices.say(message);
                *action = modern::applied(picked);
            }
        }
    }

    fn stable(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action, covered: bool) {
        let standard = self.mode.ruleset == Ruleset::Osu;
        // A panel of the bar takes the pointer and the keys, but darkens nothing.
        let blocked = covered || topbar::is_open(ctx);
        crate::page(ctx, |ui| {
            let r = ui.max_rect();
            backdrop(ui.painter(), r);
            let settings = &view.settings.interface;
            let kind = lazer::Type::new(ctx);
            self.heading.draw_selection_cover(
                ui,
                r,
                view.settings.select_blur,
                view.settings.menu_moves(),
                true,
            );
            classic::motion::begin(ctx, view.settings.menu_moves());
            let age = classic::motion::age(
                ctx,
                ui.id().with("stable-return"),
                egui::Id::new("stable"),
                0.3,
            );
            ui.multiply_opacity(ritsu_framework::ui::motion::out_quint(age / 0.3).max(0.001));
            if covered {
                crate::arrange::rest(ui);
            }
            let visible = |slot| settings.placement(slot).visible;
            let top = topbar::selection_height(ctx, settings.placement(Slot::TopBar));
            let areas = frames(r, top, settings, OPEN);
            arrange::note_all(ctx, settings, &areas);
            let [
                (_, search),
                (_, list),
                (_, info),
                (_, ranking),
                (_, mods),
                (_, footer),
                (_, back),
                (_, play),
            ] = areas;
            // Artwork of the whole screen, in the unscaled unit of its slots.
            let unit = info.width() / 640. / settings.placement(Slot::Info).scale;
            let r = geometry::canvas(r, settings.preset());
            // In the stacked layout the header and footer use native controls.
            // A full-screen 16:9 sprite would cover those controls.
            let chrome = (r.aspect_ratio() >= 1.14).then(|| {
                let art = self.game.skin.selection(settings.skin_priority());
                classic::Chrome::load(ctx, art)
            });
            if let Some(chrome) = &chrome
                && (visible(Slot::Search) || visible(Slot::Info))
            {
                chrome.top(
                    &ui.painter().with_clip_rect(r.intersect(ui.clip_rect())),
                    r,
                    r.top() + top,
                    unit,
                    self.search_index.tab(),
                );
            }
            let changed = if visible(Slot::Search) {
                let mut header = region(ui, "filters", search);
                self.search_index.header(
                    &mut header,
                    &mut self.search,
                    view.maps,
                    view.library_revision,
                    chrome.as_ref(),
                )
            } else {
                self.search_index
                    .update(view.maps, view.library_revision, &self.search)
            };
            let keys = !blocked
                && !ctx.wants_keyboard_input()
                && !view.lazer_busy
                && !ctx.memory(|m| m.any_popup_open());
            let ready = self.search_index.position(view.selected).is_some() && !view.lazer_busy;
            let reveal = changed || self.song.last != Some(view.selected);
            self.song.last = Some(view.selected);
            self.song.empty = self.search_index.matches.is_empty();
            // A zero-size list still handles navigation through the same index.
            let list = if visible(Slot::List) {
                list
            } else {
                Rect::from_min_size(list.min, egui::Vec2::ZERO)
            };
            // The list scrolls. Everywhere else, the wheel is for the volume.
            let aside = ctx
                .input(|i| i.pointer.hover_pos())
                .is_some_and(|p| !list.contains(p));
            if aside
                && !blocked
                && !self.over_queue(ctx)
                && !ctx.memory(|m| m.any_popup_open())
                && crate::wheel_now(ctx).is_none()
            {
                crate::let_wheel_set_volume(ctx, crate::Wheel::Volume);
            }
            let mut child = region(ui, "songs", list);
            if view.lazer_busy {
                child.disable();
            }
            *action = self.song.carousel.show(
                &mut child,
                view,
                &self.search_index,
                reveal,
                keys,
                &mut self.game.skin,
                self.heading
                    .cover(0.)
                    .map(|(_, texture)| lazer::Cover::of(&texture)),
                &Extras {
                    grades: &Default::default(),
                    mode: self.mode.ruleset,
                    u: 1.,
                    // The logo is part of some skins, away from the bar.
                    bar: geometry::bar_room(
                        list,
                        carousel::bar_width(true, list.width() / 640.),
                        (visible(Slot::Play)
                            && !chrome.as_ref().is_some_and(classic::Chrome::composite))
                        .then_some(play),
                    ),
                },
            );
            if let Some(chrome) = &chrome
                && visible(Slot::Search)
                && visible(Slot::List)
            {
                chrome.search_edge(ui.painter(), r, r.top() + top, unit);
            }
            let s = info.width() / 640.;
            if view.maps.is_empty() || view.lazer_busy {
                if visible(Slot::Info) {
                    empty_library(&mut region(ui, "song", info), view);
                }
            } else if ready {
                if visible(Slot::Info) {
                    self.metadata(&mut region(ui, "song", info), view, action, s);
                }
                if standard && visible(Slot::Ranking) {
                    self.ranking(
                        &mut region(ui, "ranking", ranking),
                        view,
                        action,
                        chrome.as_ref().is_some_and(classic::Chrome::baked_tabs),
                    );
                }
            } else if let Some(first) = self.search_index.matches.first() {
                if !blocked && matches!(action, Action::None) {
                    *action = Action::Select(*first);
                }
            } else if visible(Slot::Info) {
                text(
                    &ui.painter().with_clip_rect(info.intersect(ui.clip_rect())),
                    info.center(),
                    Align2::CENTER_CENTER,
                    tr("classic.no_match"),
                    20. * s,
                    TEXT,
                );
            }
            if !standard && visible(Slot::Ranking) {
                let mut panel = region(ui, "mode-controls", ranking);
                if view.lazer_busy {
                    panel.disable();
                } else if covered {
                    crate::arrange::rest(&mut panel);
                }
                if self.mode.strip(
                    &mut panel,
                    &mut self.search_index.mode_filter,
                    view.maps.get(view.selected).filter(|_| ready),
                    action,
                ) {
                    self.song.modes = true;
                }
            }
            if keys {
                self.speed_shortcut(ctx, view, action);
            }
            let f = footer.height() / 76.;
            if visible(Slot::Footer) {
                if let Some(chrome) = &chrome {
                    chrome.footer(
                        &ui.painter().with_clip_rect(r.intersect(ui.clip_rect())),
                        r,
                        footer,
                        unit,
                    );
                } else {
                    ui.painter().rect_filled(
                        footer.with_min_y(footer.top() + 10. * f),
                        0.,
                        Color32::from_black_alpha(94),
                    );
                }
            }
            let composite = chrome.as_ref().is_some_and(classic::Chrome::composite)
                && r.width() >= r.height() * 1.14;
            if visible(Slot::Back) {
                let image = chrome.as_ref().and_then(|c| c.back.as_ref()).filter(|img| {
                    img.size.x > 2. && img.size.y > 2. && r.width() >= r.height() * 1.14
                });
                let back = if let Some(img) = image {
                    let size = img.size * f.min(272. * f / img.size.x).min(110. * f / img.size.y);
                    Rect::from_min_size(back.left_bottom() + vec2(-14. * f, 16. * f - size.y), size)
                } else {
                    back
                };
                let response =
                    (!blocked).then(|| ui.interact(back, ui.id().with("back"), Sense::click()));
                if let Some(img) = image {
                    classic::image_back(ui, back, img, response.as_ref())
                } else {
                    classic::back(ui, &kind, back, response.as_ref());
                }
                if response.is_some_and(|r| r.clicked()) {
                    self.home = true;
                }
            }
            let bar = |index: usize| {
                if r.width() >= r.height() * 1.14 {
                    return geometry::stable_button(r, footer, unit, index);
                }
                Rect::from_min_size(
                    egui::pos2(
                        footer.left() + (296. + 110. * (index - 1) as f32) * f,
                        footer.center().y - 28. * f,
                    ),
                    vec2(108., 56.) * f,
                )
            };
            let active_mods = if standard { view.mods } else { self.mode.mods };
            let mods_label = if !standard {
                self.mode.label()
            } else if view.mods == 0 && view.config.parameters.is_empty() {
                tr("select.mods").to_owned()
            } else {
                view.config.label()
            };
            let modules = [
                (
                    Icon::Compare,
                    mods_label.as_str(),
                    shortcuts::Command::Mods,
                    LIME,
                    !view.lazer_busy,
                ),
                (
                    Icon::Reset,
                    tr("select.random"),
                    shortcuts::Command::Random,
                    Color32::LIGHT_BLUE,
                    !self.song.empty && !view.lazer_busy,
                ),
                (
                    Icon::Settings,
                    tr("select.options"),
                    shortcuts::Command::MapOptions,
                    Color32::from_rgb(161, 131, 255),
                    true,
                ),
            ];
            for (i, (icon, label, shortcut, color, enabled)) in modules.into_iter().enumerate() {
                let key = shortcut.active(ctx).label();
                let button = lazer::FooterButton {
                    glyph: [
                        lazer::Glyph::Mods,
                        lazer::Glyph::Random,
                        lazer::Glyph::Options,
                    ][i],
                    label,
                    key: &key,
                    active: i == 0 && active_mods != 0,
                    enabled,
                };
                let module = chrome.as_ref().map(|chrome| classic::FooterButton {
                    art: &chrome.buttons[i],
                    icon,
                    label,
                    key: &key,
                    color,
                    active: i == 0 && active_mods != 0,
                    enabled,
                });
                let (shown, area) = if i == 0 {
                    (visible(Slot::Mods), mods)
                } else {
                    (visible(Slot::Footer), bar(i))
                };
                let clicked = shown
                    && if let Some(module) = module {
                        module.show(ui, &kind, area)
                    } else {
                        button.show(ui, &kind, area)
                    };
                let asked = i == 1 && std::mem::take(&mut self.song.random);
                if !blocked && (clicked || enabled && (asked || keys && shortcut.pressed(ctx))) {
                    match i {
                        0 => self.song.mods_open = true,
                        1 => {
                            self.random_map(ctx, view, action);
                        }
                        _ => self.song.options = true,
                    }
                }
            }
            let art_rect = |x: f32, y: f32, w: f32, h: f32| {
                Rect::from_min_size(
                    r.left_bottom() + vec2(geometry::mode_x(r, unit) + x, y - 768.) * unit,
                    vec2(w, h) * unit,
                )
            };
            let artwork = chrome.as_ref().and_then(|c| c.footer_art(r, unit));
            let two_rows = artwork.is_some_and(|(image, _)| image.two_rows);
            if visible(Slot::Footer)
                && let Some(chrome) = &chrome
            {
                let art = &chrome.mode_button;
                let mode_clicked = if !composite || art.base.is_some() || art.hover.is_some() {
                    let origin = footer.left_bottom() + vec2(geometry::mode_x(r, unit), -66.) * f;
                    classic::FooterButton {
                        art,
                        icon: Icon::Circle,
                        label: if standard {
                            tr("rule.mode")
                        } else {
                            self.mode.name()
                        },
                        key: "",
                        color: LIME,
                        active: false,
                        enabled: true,
                    }
                    .show(
                        ui,
                        &kind,
                        Rect::from_min_size(origin, vec2(92.16, 56.) * f),
                    )
                } else {
                    composite
                        && classic::hotspot(
                            ui,
                            art_rect(49., 675., 38., 48.),
                            tr("rule.mode"),
                            artwork,
                        )
                };
                if standard && (art.base.is_some() || art.hover.is_some()) {
                    chrome.ruleset_icon(
                        ui.painter(),
                        footer.left_bottom() + vec2(geometry::mode_x(r, unit), 0.) * f,
                        f,
                    );
                }
                if !standard && (composite || art.base.is_some() || art.hover.is_some()) {
                    let badge = Rect::from_min_size(
                        footer.left_bottom() + vec2(geometry::mode_x(r, unit), -46.) * f,
                        vec2(92., 25.) * f,
                    );
                    ui.painter().rect_filled(badge, 4. * f, SURFACE);
                    text(
                        ui.painter(),
                        badge.center(),
                        Align2::CENTER_CENTER,
                        self.mode.name(),
                        14. * f,
                        LIME,
                    );
                }
                if mode_clicked && !blocked {
                    self.song.modes = true;
                }
            }
            if visible(Slot::Footer) {
                use shortcuts::Command as Cmd;
                let click = |cmd, name| {
                    !blocked
                        && composite
                        && geometry::shortcut_area(cmd, two_rows).is_some_and(|[x, y, w, h]| {
                            classic::hotspot(ui, art_rect(x, y, w, h), name, artwork)
                        })
                };
                let time = ctx.input(|i| i.time);
                if chrome.is_some() {
                    let profile = if composite {
                        art_rect(400., 664., 305., 104.)
                    } else {
                        art_rect(400., 700., 240., 58.)
                    };
                    let (x, y, width) = if two_rows {
                        (156., 66., 112.)
                    } else if composite {
                        (86., 37., 143.)
                    } else {
                        (18., 29., 200.)
                    };
                    let label = profile.min + vec2(x, y) * unit;
                    let ink = profile
                        .with_min_x(label.x)
                        .with_max_x(label.x + width * unit);
                    if !composite {
                        ui.painter().rect_filled(
                            profile,
                            6. * unit,
                            Color32::from_black_alpha(135),
                        );
                    }
                    text(
                        &ui.painter().with_clip_rect(ink),
                        label - vec2(0., 8. * unit),
                        Align2::LEFT_CENTER,
                        self.settings.host.local.profile_name(),
                        17. * unit,
                        TEXT,
                    );
                    let (pp, accuracy, _) = self.profile_summary();
                    text(
                        &ui.painter().with_clip_rect(ink),
                        label + vec2(0., 10. * unit),
                        Align2::LEFT_CENTER,
                        format!("{pp:.0}pp · {accuracy:.2}%"),
                        12. * unit,
                        TEXT,
                    );
                    if !blocked && classic::hotspot(ui, profile, tr("classic.profile"), artwork) {
                        self.open_profile(None);
                    }
                }
                if click(Cmd::Settings, tr("bar.settings")) {
                    self.open_settings(view.settings);
                }
                if !view.lazer_busy
                    && (click(Cmd::PreviousRandom, tr("classic.previous_random"))
                        || keys && Cmd::PreviousRandom.once(ctx))
                {
                    let previous = std::iter::from_fn(|| self.song.random_history.pop_front())
                        .find(|&index| {
                            index != view.selected && self.search_index.position(index).is_some()
                        });
                    if let Some(index) = previous {
                        *action = Action::Select(index);
                        cue::play(ctx, Cue::Random);
                    } else {
                        cue::play(ctx, Cue::Refused);
                        self.song.notice = Some((tr("classic.no_previous").into(), time + 2.));
                    }
                }
                if click(Cmd::RefreshMaps, tr("keys.RefreshMaps"))
                    || keys && Cmd::RefreshMaps.pressed(ctx)
                {
                    if view.lazer_linked.is_some() {
                        *action = Action::RefreshLazer;
                    } else {
                        self.open_settings(view.settings);
                        self.select_settings_category("library");
                    }
                }
                if click(Cmd::LimitFrames, tr("classic.limit"))
                    || keys && Cmd::LimitFrames.pressed(ctx)
                {
                    let mut prefs = view.settings.clone();
                    let (vsync, fps) = match (prefs.vsync, prefs.fps) {
                        (true, _) => (false, 240),
                        (false, 240) => (false, 500),
                        (false, 500) => (false, 1000),
                        (false, 1000) => (false, 0),
                        _ => (true, 0),
                    };
                    prefs.vsync = vsync;
                    prefs.fps = fps;
                    let msg = if vsync {
                        "VSync".into()
                    } else if fps == 0 {
                        tr("classic.unlimited").into()
                    } else {
                        format!("{fps} FPS")
                    };
                    self.song.notice = Some((msg, time + 2.));
                    *action = Action::Settings(prefs);
                }
                if click(Cmd::ChatInfo, tr("classic.chat")) || keys && Cmd::ChatInfo.pressed(ctx) {
                    self.song.notice = Some((tr("classic.no_chat").into(), time + 3.));
                }
                if let Some((msg, end)) = &self.song.notice
                    && time < *end
                {
                    text(
                        ui.painter(),
                        r.center_bottom() - vec2(0., 135. * unit),
                        Align2::CENTER_CENTER,
                        msg,
                        19. * unit,
                        TEXT,
                    );
                }
            }
            if visible(Slot::Play)
                && if composite {
                    let hit = if two_rows {
                        art_rect(963., 553., 179., 122.)
                    } else {
                        art_rect(860., 558., 285., 151.)
                    };
                    let lower = art_rect(973., 709., 172., 59.);
                    let clicked = classic::hotspot(ui, hit, tr("select.play"), artwork)
                        | (!two_rows && classic::hotspot(ui, lower, tr("notice.play"), artwork));
                    ready && !blocked && clicked
                } else {
                    self.menu.select_logo(ui, play, ready && !blocked)
                }
            {
                *action = Action::Play;
            }
            if let Some(e) = view.error {
                text(
                    ui.painter(),
                    r.left_bottom() + vec2(14., -70.) * f,
                    Align2::LEFT_BOTTOM,
                    e,
                    16. * s,
                    RED,
                );
            }
        });
    }
    fn mode_picker(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) {
        let screen = geometry::canvas(ctx.screen_rect(), Preset::Stable);
        let unit = (screen.width() / 1366.).min(screen.height() / 768.);
        let scale = (unit * 0.68).min(screen.width() / 440.);
        let size = vec2(408., 504.) * scale;
        let origin = screen.left_bottom()
            + vec2(
                (geometry::mode_x(screen, unit) + 46.) * unit - size.x * 0.5,
                -100. * unit - size.y,
            );
        let mut close = false;
        let mut art = self
            .game
            .skin
            .selection(view.settings.interface.skin_priority());
        let area = egui::Area::new(egui::Id::new("stable-mode-picker"))
            .fixed_pos(origin)
            .default_size(size)
            .order(egui::Order::Middle)
            .movable(false)
            .show(ctx, |ui| {
                let (panel, _) = ui.allocate_exact_size(size, Sense::hover());
                ui.painter()
                    .rect_filled(panel, 5., Color32::from_black_alpha(160));
                for (i, (part, title, mode)) in [
                    (Part::ManiaMed, "mania", Ruleset::Mania),
                    (Part::FruitsMed, "catch", Ruleset::Catch),
                    (Part::TaikoMed, "osu!taiko", Ruleset::Taiko),
                    (Part::OsuMed, "osu!", Ruleset::Osu),
                ]
                .into_iter()
                .enumerate()
                {
                    let row = Rect::from_min_size(
                        panel.min + vec2(8., 6. + i as f32 * 123.) * scale,
                        vec2(392., 120.) * scale,
                    );
                    let active = !view.lazer_busy;
                    let response = ui.interact(
                        row,
                        ui.id().with(title),
                        if active {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    let t = classic::motion::tween(
                        ctx,
                        response.id,
                        f32::from(response.hovered()),
                        0.13,
                        ritsu_framework::ui::motion::out_quint,
                    );
                    let row = row.translate(vec2(12. * scale * t, 0.));
                    let p = ui.painter();
                    if let Some(im) = art.image(ctx, part)
                        && let Some(bounds) = im.painted.filter(|b| {
                            (24. ..=180.).contains(&b.height())
                                && b.width() <= 650.
                                && b.width() > b.height() * 1.8
                        })
                    {
                        let uv = bounds.translate(vec2(0., im.size.y));
                        let uv = Rect::from_min_max(
                            (uv.min.to_vec2() / im.size).to_pos2(),
                            (uv.max.to_vec2() / im.size).to_pos2(),
                        );
                        let fit =
                            (row.width() / bounds.width()).min(row.height() / bounds.height());
                        let size = bounds.size() * fit;
                        let dst =
                            Rect::from_min_size(row.left_center() - vec2(0., size.y * 0.5), size);
                        p.image(im.texture.id(), dst, uv, Color32::WHITE);
                        p.text(
                            dst.left_center() + vec2(size.y * 0.89, 0.),
                            Align2::LEFT_CENTER,
                            title,
                            egui::FontId::proportional(size.y * 0.22),
                            Color32::WHITE,
                        );
                    } else {
                        p.rect_filled(
                            row.shrink(3. * scale),
                            12.,
                            if active {
                                Color32::from_rgb(63, 80, 112)
                            } else {
                                Color32::from_rgb(42, 40, 52)
                            },
                        );
                        let accent = [
                            Color32::from_rgb(200, 192, 154),
                            Color32::from_rgb(195, 173, 225),
                            Color32::from_rgb(165, 215, 191),
                            Color32::from_rgb(178, 199, 230),
                        ][i];
                        let centre = row.left_center() + vec2(56. * scale, 0.);
                        p.circle_stroke(centre, 31. * scale, egui::Stroke::new(6. * scale, accent));
                        for j in 0..(3 - i) {
                            let x = (j as f32 - (2 - i) as f32 * 0.5) * 13. * scale;
                            let h = [34., 10., 46.][i] * scale;
                            p.rect_filled(
                                Rect::from_center_size(centre + vec2(x, 0.), vec2(7. * scale, h)),
                                4. * scale,
                                accent,
                            );
                        }
                        p.text(
                            row.left_center() + vec2(104. * scale, 0.),
                            Align2::LEFT_CENTER,
                            title,
                            egui::FontId::proportional(27. * scale),
                            if active { TEXT } else { Color32::GRAY },
                        );
                    }
                    if self.mode.ruleset == mode {
                        p.rect_stroke(
                            row,
                            8. * scale,
                            egui::Stroke::new(4. * scale, PINK),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if active
                        && response
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                    {
                        close = true;
                        *action = Action::ChooseMode(mode);
                    }
                }
            });
        if close
            || area.response.clicked_elsewhere()
            || ctx.input_mut(|i| {
                i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)
                    || i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
            })
        {
            self.song.modes = false;
        }
    }
    fn dialog(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) {
        let standard = self.mode.ruleset == Ruleset::Osu;
        let response = egui::Modal::new(egui::Id::new("song-options")).show(ctx, |ui| {
            ui.set_width(310.);
            {
                self.heading.show(ui);
                ui.add_enabled_ui(!view.lazer_busy, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (mode, label) in [
                            (Ruleset::Osu, "osu!"),
                            (Ruleset::Taiko, "osu!taiko"),
                            (Ruleset::Catch, "osu!catch"),
                            (Ruleset::Mania, "osu!mania"),
                        ] {
                            if ui
                                .selectable_label(mode == self.mode.ruleset, label)
                                .clicked()
                            {
                                *action = Action::ChooseMode(mode);
                            }
                        }
                    });
                });
                if let Some(map) = view.maps.get(view.selected).filter(|_| {
                    !view.lazer_busy && self.search_index.position(view.selected).is_some()
                }) {
                    ui.label(
                        egui::RichText::new(format!("{} [{}]", map.title, map.version)).strong(),
                    );
                    ui.horizontal_wrapped(|ui| {
                        if !standard && ui.button(tr("other.open")).clicked() {
                            *action = Action::ModeAdvanced;
                        }
                        if standard && ui.button(tr("select.edit_beatmap")).clicked() {
                            self.song.options = false;
                            *action = Action::BeatmapEditor;
                        }
                        if ui.button(tr("set.workshops.interface")).clicked() {
                            self.song.options = false;
                            self.edit_screen(view.settings, None);
                        }
                        if ui.button(tr("select.play")).clicked() {
                            *action = Action::Play;
                        }
                        if standard
                            && ui
                                .button(if self.song.details {
                                    tr("classic.ranking")
                                } else {
                                    tr("select.details")
                                })
                                .clicked()
                        {
                            self.song.details = !self.song.details;
                            self.song.options = false;
                        }
                        let favorite = if map.favorite {
                            tr("classic.unfavourite")
                        } else {
                            tr("classic.favourite")
                        };
                        if ui.button(favorite).clicked() {
                            *action = Action::Favorite(view.selected);
                        }
                        if standard && view.can_replay && ui.button(tr("prof.watch")).clicked() {
                            *action = Action::Replay;
                        }
                    });
                    ui.separator();
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr("classic.queue")).clicked() {
                        self.song.options = false;
                        self.open_queue();
                    }
                    if ui
                        .add_enabled(
                            !view.lazer_busy && view.maps.get(view.selected).is_some(),
                            egui::Button::new(tr("queue.add")),
                        )
                        .clicked()
                    {
                        *action = Action::Queue(ritsu_contracts::QueueAction::Add);
                    }
                    ritsu_framework::ui::controls::checkbox(
                        ui,
                        self.reverse_sort(),
                        tr("classic.reverse"),
                    );
                    if !view.lazer_busy
                        && ui.button(tr("classic.import")).clicked()
                        && let Some(import) = crate::library::pick_osz()
                    {
                        self.song.options = false;
                        *action = import;
                    }
                    if standard
                        && ui.button(tr("classic.open_replay")).clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("Replay", &["osr", "orr"])
                            .pick_file()
                    {
                        self.song.options = false;
                        *action = Action::OpenReplay(path);
                    }
                    if ui.button(tr("bar.get")).clicked() {
                        self.song.options = false;
                        self.open_catalogue();
                    }
                });
                if ui.button(tr("classic.ranked")).clicked() {
                    self.song.options = false;
                    self.open_ranked();
                }
                if ui.button(tr("select.manage")).clicked() {
                    self.song.options = false;
                    self.open_collections();
                }
                let settings = view.settings;
                if standard {
                    let text = if settings.mouse_buttons {
                        "classic.hit_click"
                    } else {
                        "classic.hit"
                    };
                    let key = |n: usize| ritsu_framework::keyboard::label(settings.keys[n]);
                    ui.label(ritsu_lang::fill(text, &[("a", &key(0)), ("b", &key(1))]));
                    let key = |command: shortcuts::Command| command.binding(settings).label();
                    ui.label(ritsu_lang::fill(
                        "classic.pause",
                        &[
                            ("pause", &key(shortcuts::Command::Pause)),
                            ("retry", &key(shortcuts::Command::Retry)),
                        ],
                    ));
                }
                if ui.button(tr("bar.settings")).clicked() {
                    self.open_settings(view.settings);
                    self.song.options = false;
                }
                if view.lazer_linked.is_none()
                    && !view.lazer_busy
                    && action_button(ui, tr("classic.open_folder"), false)
                    && let Some(path) = rfd::FileDialog::new()
                        .set_title(tr("classic.pick_folder"))
                        .pick_folder()
                {
                    *action = Action::Folder(path);
                }
                let skin_name = if self.game.skin.active {
                    self.game.skin.name.as_str()
                } else {
                    "Argon"
                };
                let display_name = skin_name.replace('\u{300a}', "«").replace('\u{300b}', "»");
                let normalized_name = display_name
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                let compact_name = if normalized_name.chars().count() > 30 {
                    format!("{}…", normalized_name.chars().take(29).collect::<String>())
                } else {
                    normalized_name
                };
                ui.menu_button(
                    RichText::new(ritsu_lang::fill("classic.skin", &[("name", &compact_name)]))
                        .color(TEXT),
                    |ui| {
                        ui.label(RichText::new(&display_name).color(SECONDARY));
                        ui.separator();
                        if ui.button(tr("classic.skin_file")).clicked() {
                            ui.close_menu();
                            if let Some(path) = rfd::FileDialog::new()
                                .set_title(tr("classic.pick_skin"))
                                .add_filter("osu! skin", &["osk", "zip"])
                                .pick_file()
                            {
                                *action = Action::Skin(Some(path));
                            }
                        }
                        if ui.button(tr("classic.skin_folder")).clicked() {
                            ui.close_menu();
                            if let Some(path) = rfd::FileDialog::new()
                                .set_title(tr("classic.pick_skin_folder"))
                                .pick_folder()
                            {
                                *action = Action::Skin(Some(path));
                            }
                        }
                        if self.game.skin.active && ui.button(tr("classic.skin_none")).clicked() {
                            ui.close_menu();
                            *action = Action::Skin(None);
                        }
                    },
                )
                .response
                .on_hover_text(&display_name);
            }
        });
        if response.should_close() || !matches!(action, Action::None) {
            self.song.options = false;
        }
    }

    fn metadata(&mut self, ui: &mut Ui, view: &View<'_>, action: &mut Action, s: f32) {
        let map: &MapInfo = &view.maps[view.selected];
        let adjusted;
        let map = if self.mode.ruleset != Ruleset::Osu
            && let Some(rate) = map
                .difficulty
                .map(|d| d.clock_rate)
                .filter(|&v| v > 0. && v != 1.)
        {
            adjusted = MapInfo {
                duration_ms: map.duration_ms / rate,
                ..map.clone()
            };
            &adjusted
        } else {
            map
        };
        let panel = ui.max_rect();
        let r = |x, y, w, h| Rect::from_min_size(panel.min + vec2(x, y) * s, vec2(w, h) * s);
        let p = ui.painter().clone();
        let kind = lazer::Type::new(ui.ctx());
        {
            let priority = view.settings.interface.skin_priority();
            let mut art = self.game.skin.selection(priority);
            let icon = art.image(ui.ctx(), Part::status(map.catalogue.status));
            classic::info(&p, &kind, map, icon.as_ref(), s, r);
        }
        ui.interact(
            r(5., 5., 28., 28.),
            ui.id().with("status-info"),
            Sense::hover(),
        )
        .on_hover_text(crate::status::description(&map.catalogue));
        for (i, label) in [
            if self.song.muted {
                tr("classic.listen")
            } else {
                tr("classic.mute")
            },
            if map.favorite { "♥" } else { "♡" },
        ]
        .iter()
        .enumerate()
        {
            let area = r(320. + i as f32 * 60., 38., 55., 24.);
            let resp = ui.interact(area, ui.id().with(i), Sense::click());
            let lit = resp.hovered() || resp.has_focus();
            let on = i == 1 && map.favorite;
            classic::info_button(&p, &kind, area, label, on, lit);
            if resp.clicked() {
                if i == 0 {
                    self.song.muted = !self.song.muted;
                } else {
                    *action = Action::Favorite(view.selected);
                }
            }
        }
    }

    /// Whose scores, in which order, and with which mods.
    fn score_selector(&self, ui: &mut Ui, strip: Rect, look: &Look, action: &mut Action) {
        let response = ui
            .interact(strip, ui.id().with("score-scope"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let id = response.id.with("scopes");
        if response.clicked() {
            ui.memory_mut(|m| m.toggle_popup(id));
        }
        let mut next = *look;
        let close = egui::PopupCloseBehavior::CloseOnClick;
        egui::popup_below_widget(ui, id, &response, close, |ui| {
            for (all, name) in [
                (false, tr("select.current_profile")),
                (true, tr("select.all_profiles")),
            ] {
                if ui
                    .selectable_label(look.all_profiles == all, name)
                    .clicked()
                {
                    next.all_profiles = all;
                }
            }
            ui.separator();
            if ui
                .selectable_label(look.same_mods, tr("select.same_mods"))
                .clicked()
            {
                next.same_mods = !look.same_mods;
            }
            ui.separator();
            for sort in ScoreSort::ALL {
                let name = stats::sort_name(sort);
                if ui.selectable_label(look.sort == sort, name).clicked() {
                    next.reversed = look.sort == sort && !look.reversed;
                    next.sort = sort;
                }
            }
        });
        if next != *look {
            *action = Action::SongSelect(next);
        }
    }
    fn ranking(&mut self, ui: &mut Ui, view: &View<'_>, action: &mut Action, baked: bool) {
        let map = &view.maps[view.selected];
        let look = &view.settings.song_select;
        let panel = ui.max_rect();
        let narrow = panel.height() < panel.width() * 0.32;
        let s = panel.width() / 625.;
        let r = |x, y, w, h| Rect::from_min_size(panel.min + vec2(x, y) * s, vec2(w, h) * s);
        let p = ui.painter().clone();
        let kind = lazer::Type::new(ui.ctx());
        // Text follows the 410 unit wide leaderboard, not the shared areas.
        let u = if narrow { s } else { panel.width() / 410. };
        let strip = r(5., 0., 476., 30.);
        let icon = r(486., -1., 70., 34.).intersect(panel);
        let toggle = ui
            .interact(icon, ui.id().with("map-details"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if toggle.clicked() {
            self.song.details = !self.song.details;
        }
        let shown = self.song.details;
        if !narrow && baked {
            if toggle.hovered() || shown {
                p.circle_filled(icon.center(), 15. * s, Color32::from_white_alpha(42));
            }
        } else {
            p.rect_filled(icon, 6., Color32::from_black_alpha(150));
            p.text(
                icon.center(),
                Align2::CENTER_CENTER,
                "!",
                egui::FontId::proportional(20. * u),
                TEXT,
            );
        }
        toggle.on_hover_text(if shown {
            tr("select.ranking")
        } else {
            tr("select.details")
        });
        p.rect_filled(strip, 4. * u, Color32::from_black_alpha(155));
        let whose = if look.all_profiles {
            tr("select.all_profiles")
        } else {
            tr("select.current_profile")
        };
        let mut scope = format!("{whose}   ·   {}", stats::sort_name(look.sort));
        if look.same_mods {
            scope += &format!("   ·   {}", tr("select.same_mods"));
        }
        scope += "   ⏷";
        classic::note(&p, &kind, strip.shrink(3. * u), u, &scope);
        self.score_selector(ui, strip, look, action);
        let row = if narrow {
            r(6., 30., 560., 30.)
        } else {
            r(3., 44., 618., 74.)
        };
        if shown {
            let detail = format!("{} objects   ·   {}", map.count, duration(map.duration_ms));
            classic::score(&p, &kind, row, u, &map.creator, &detail);
            return;
        }

        let mods = self.chosen_mods(view);
        let rate = view.config.rate();
        let kept = |score: &&Score| {
            (score.own || look.all_profiles)
                && (!look.same_mods || stats::same_mods(score, &mods, rate))
        };
        let all = self.about.song.scores.clone();
        let mut scores: Vec<&Score> = all.iter().filter(kept).collect();
        scores.sort_by(|a, b| stats::order(look.sort, look.reversed, a, b));
        let best = all.iter().filter(|s| s.own).max_by_key(|s| s.points);
        let mut asked = None;
        let foot = if narrow {
            0.
        } else {
            classic::personal_foot(panel, u)
        };
        let list = Rect::from_min_max(row.min, egui::pos2(row.right(), panel.bottom() - foot));
        let age = classic::motion::age(
            ui.ctx(),
            ui.id().with("rank-in"),
            egui::Id::new((view.selected, all.len())),
            0.6,
        );
        if scores.is_empty() {
            let text = if all.is_empty() {
                tr("select.no_scores")
            } else {
                tr("select.no_match")
            };
            if narrow {
                classic::score(&p, &kind, row, u, text, "");
            } else {
                let mut empty = p.clone();
                empty.multiply_opacity(ritsu_framework::ui::motion::out_quint((age / 0.3).min(1.)));
                let zoom = 0.9 + 0.1 * ritsu_framework::ui::motion::out_quint(age / 0.6);
                classic::no_records(&empty, &kind, panel, u, zoom, text);
            }
        }
        let pitch = row.height() + 3. * u;
        let id = ui.id().with("scores");
        let mut scroll = Scroll::load(ui, id);
        let of = egui::Id::new((view.selected, look.sort as u8, look.reversed));
        if ui.data(|d| d.get_temp::<egui::Id>(id.with("of"))) != Some(of) {
            ui.data_mut(|d| d.insert_temp(id.with("of"), of));
            scroll.set(0.);
        }
        scroll.update(ui, id, list, scores.len() as f32 * pitch, u * 0.4);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list));
        child.set_clip_rect(list.intersect(ui.clip_rect()));
        let first = (scroll.offset() / pitch).floor() as usize;
        let count = (list.height() / pitch).ceil() as usize + 1;
        for (i, &score) in scores.iter().enumerate().skip(first).take(count) {
            let top = list.top() + i as f32 * pitch - scroll.offset();
            // They come from the left one after the other.
            let late = 0.03 * (i - first) as f32;
            let come = classic::motion::out_back(((age - late) / 0.4).clamp(0., 1.));
            let area = Rect::from_min_size(
                egui::pos2(list.left() + 30. * u * (come - 1.), top),
                vec2(list.width() - 8. * u, row.height()),
            );
            let name = child.id().with(i);
            asked = self
                .score_row(&child, &kind, name, area, u, i + 1, score)
                .or(asked);
        }
        scroll.save(ui, id);
        if foot > 0. {
            let area = classic::personal_best(&p, &kind, panel, u, best.is_some());
            if let Some(best) = best {
                let place = scores.iter().position(|s| std::ptr::eq(*s, best));
                let name = ui.id().with("personal");
                let place = place.map_or(0, |i| i + 1);
                asked = self
                    .score_row(ui, &kind, name, area, u, place, best)
                    .or(asked);
            }
        }
        match asked {
            Some(modern::Choice::Score(index)) => *action = self.open_score(index),
            Some(modern::Choice::Preview(index)) => self.score_details(index),
            Some(modern::Choice::Replay(file)) => {
                let (mode, id) = (self.mode.ruleset, self.score_key().to_owned());
                *action = Action::NativeReplay(mode, id, file, ReplayUse::Results);
            }
            _ => {}
        }
    }

    /// True when it opens. `place`: none when it is 0.
    #[allow(clippy::too_many_arguments)]
    fn score_row(
        &self,
        ui: &Ui,
        kind: &lazer::Type,
        id: egui::Id,
        area: Rect,
        u: f32,
        place: usize,
        score: &Score,
    ) -> Option<modern::Choice> {
        let open = modern::Choice::of(score).is_some();
        let sense = if open { Sense::click() } else { Sense::hover() };
        let hit = ui.interact(area.intersect(ui.clip_rect()), id, sense);
        let p = ui.painter();
        let glow = classic::motion::tween(
            ui.ctx(),
            id.with("hover"),
            f32::from(open && hit.hovered()),
            if hit.hovered() { 0.1 } else { 0.25 },
            ritsu_framework::ui::motion::out_quint,
        );
        let (badge, mods) = classic::score_line(p, kind, area, u, place, score);
        if !score.mods.is_empty() {
            let hovered = ui.interact(mods, id.with("score-mods"), Sense::hover());
            if hovered.hovered() {
                let text = score
                    .mods
                    .iter()
                    .map(|code| crate::mods::score_tip(code, score.rate))
                    .collect::<Vec<_>>()
                    .join("\n");
                ritsu_framework::ui::kit::hint(ui, &hovered, 10. * u, &text);
            }
        }
        let light = Color32::from_white_alpha((25. * glow) as u8);
        p.rect_filled(area, 2. * u, light);
        // The letter of the skin, or ours.
        let name = match score.grade {
            "X" | "SS" | "SSS" | "XH" => "ranking-x-small",
            "S" | "SH" => "ranking-s-small",
            "A" => "ranking-a-small",
            "B" => "ranking-b-small",
            "C" => "ranking-c-small",
            "D" => "ranking-d-small",
            _ => "",
        };
        let skin = &self.game.skin;
        let drawn = skin.active
            && skin.sprite_size(name).is_some_and(|size| {
                let most = (badge.width() / size.x).min(badge.height() / size.y);
                let p = ritsu_framework::render::Painter::new(p.clone());
                skin.draw(&p, name, badge.center(), most, Color32::WHITE)
            });
        if !drawn {
            let size = badge.width() / 3.8;
            let from = badge.left_center();
            crate::map_panel::grade_pill(p, from, size, score.grade);
        }
        if open {
            hit.clone().on_hover_cursor(egui::CursorIcon::PointingHand);
        }
        modern::Choice::asked(score, hit.clicked(), hit.secondary_clicked())
    }
}
