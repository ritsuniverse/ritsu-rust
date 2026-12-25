use super::*;
use ritsu_contracts::profiles::Ruleset;
mod geometry;
pub(crate) use geometry::mode_x;
#[cfg(test)]
pub(crate) mod tests;
use crate::presentation::{lazer, stable as classic};
use crate::select_skin::Part;
use controls::{Icon, caption, plate};
pub(crate) use geometry::frames;
use ritsu_contracts::interface::{Preset, Slot};
use ritsu_framework::ui::cue::{self, Cue};
#[derive(Default)]
pub(super) struct State {
    carousel: carousel::Carousel,
    last: Option<usize>,
    muted: bool,
    details: bool,
    pub(super) all_profiles: bool,
    modes: bool,
    options: bool,
    mods_open: bool,
    pub(crate) empty: bool,
    notice: Option<(String, f64)>,
    random_history: std::collections::VecDeque<usize>,
    /// A random beatmap was asked for from elsewhere.
    random: bool,
    library: u32,
}
impl Client {
    /// Another beatmap among those listed.
    fn random_map(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) {
        let pool = &self.search_index.matches;
        if pool.is_empty() {
            return;
        }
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
        self.modes = false;
        self.mods_open = false;
        self.options = false;
        self.last = None;
        self.random_history.clear();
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
    pub fn in_selection(&self) -> bool {
        !self.home && !self.settings.is_open()
    }
    pub fn preview_enabled(&self) -> bool {
        !self.song.muted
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
        let standard = self.mode.ruleset == Ruleset::Osu;
        let modes_were_open = self.song.modes;
        let close_mode_mods =
            !standard && self.song.mods_open && shortcuts::Command::Mods.once(ctx);
        let covered = self.settings_open()
            || self.queue.open
            || self.data_source.open
            || self.collections_open()
            || self.song.modal();
        // A panel of the bar takes the pointer and the keys, but darkens nothing.
        let blocked = covered || topbar::is_open(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let r = ui.max_rect();
                backdrop(ui.painter(), r);
                let settings = &view.settings.interface;
                let stable = settings.preset() == Preset::Stable;
                let kind = lazer::Type::new(ctx);
                self.heading.draw_selection_cover(
                    ui,
                    r,
                    view.settings.select_blur,
                    view.settings.menu_moves(),
                );
                if stable {
                    classic::motion::begin(ctx, view.settings.menu_moves());
                    let age = classic::motion::age(
                        ctx,
                        ui.id().with("stable-return"),
                        egui::Id::new("stable"),
                        0.3,
                    );
                    ui.multiply_opacity(
                        ritsu_framework::ui::motion::out_quint(age / 0.3).max(0.001),
                    );
                }
                if covered {
                    ui.disable();
                }
                let visible = |slot| settings.placement(slot).visible;
                let top = topbar::selection_height(ctx, settings.placement(Slot::TopBar));
                let [
                    (_, search),
                    (_, list),
                    (_, info),
                    (_, ranking),
                    (_, mods),
                    (_, footer),
                    (_, back),
                    (_, play),
                ] = frames(r, top, settings);
                // Artwork of the whole screen, in the unscaled unit of its slots.
                let unit = info.width() / 640. / settings.placement(Slot::Info).scale;
                let r = geometry::canvas(r, settings.preset());
                // In the stacked layout the header and footer use native controls.
                // A full-screen 16:9 sprite would cover those controls.
                let chrome = (stable && r.aspect_ratio() >= 1.14).then(|| {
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
                    if !stable {
                        lazer::filter_wedge(ui.painter(), search, search.width() / 605.);
                    }
                    let mut header = region(ui, "filters", search);
                    self.search_index.header(
                        &mut header,
                        &mut self.search,
                        view.maps,
                        view.library_revision,
                        stable,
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
                );
                if let Some(chrome) = &chrome
                    && visible(Slot::Search)
                    && visible(Slot::List)
                {
                    chrome.search_edge(ui.painter(), r, r.top() + top, unit);
                }
                let s = info.width() / if stable { 640. } else { 625. };
                if view.maps.is_empty() || view.lazer_busy {
                    if visible(Slot::Info) {
                        empty_library(&mut region(ui, "song", info), view);
                    }
                } else if ready {
                    if visible(Slot::Info) {
                        self.metadata(&mut region(ui, "song", info), view, action, s, stable);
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
                        "No matching beatmaps",
                        20. * s,
                        TEXT,
                    );
                }
                if !standard && visible(Slot::Ranking) {
                    let mut panel = region(ui, "mode-controls", ranking);
                    if covered || view.lazer_busy {
                        panel.disable();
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
                let f = footer.height() / if stable { 76. } else { 56. };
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
                        let size =
                            img.size * f.min(272. * f / img.size.x).min(110. * f / img.size.y);
                        Rect::from_min_size(
                            back.left_bottom() + vec2(-14. * f, 16. * f - size.y),
                            size,
                        )
                    } else {
                        back
                    };
                    let response =
                        (!blocked).then(|| ui.interact(back, ui.id().with("back"), Sense::click()));
                    if let Some(img) = image {
                        classic::image_back(ui, back, img, response.as_ref())
                    } else if stable {
                        classic::back(ui, &kind, back, response.as_ref());
                    } else {
                        lazer::back(ui, &kind, back, response.as_ref());
                    }
                    if response.is_some_and(|r| r.clicked()) {
                        self.home = true;
                    }
                }
                let bar = |index: usize| {
                    if stable && r.width() >= r.height() * 1.14 {
                        return geometry::stable_button(r, footer, unit, index);
                    }
                    let first = if stable { 296. } else { 378. };
                    Rect::from_min_size(
                        egui::pos2(
                            footer.left() + (first + 110. * (index - 1) as f32) * f,
                            footer.center().y - 28. * f,
                        ),
                        vec2(108., 56.) * f,
                    )
                };
                let active_mods = if standard { view.mods } else { self.mode.mods };
                let mods_label = if !standard {
                    self.mode.label()
                } else if view.mods == 0 && view.config.parameters.is_empty() {
                    "Mods".to_owned()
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
                        "Random",
                        shortcuts::Command::Random,
                        Color32::LIGHT_BLUE,
                        !self.song.empty && !view.lazer_busy,
                    ),
                    (
                        Icon::Settings,
                        "Options",
                        shortcuts::Command::MapOptions,
                        Color32::from_rgb(161, 131, 255),
                        true,
                    ),
                ];
                for (i, (icon, label, shortcut, color, enabled)) in modules.into_iter().enumerate()
                {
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
                    if !blocked && (clicked || enabled && (asked || keys && shortcut.pressed(ctx)))
                    {
                        match i {
                            0 => self.song.mods_open = true,
                            1 => {
                                self.random_map(ctx, view, action);
                                cue::play(ctx, Cue::Random);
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
                        let origin =
                            footer.left_bottom() + vec2(geometry::mode_x(r, unit), -66.) * f;
                        classic::FooterButton {
                            art,
                            icon: Icon::Circle,
                            label: if standard {
                                "Game mode"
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
                                "Game mode",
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
                if stable && visible(Slot::Footer) {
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
                            self.settings.local.profile_name(),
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
                        if !blocked && classic::hotspot(ui, profile, "Profile", artwork) {
                            *action = Action::PlayerProfile;
                        }
                    }
                    if click(Cmd::Settings, "Settings") {
                        self.open_settings(view.settings);
                    }
                    if !view.lazer_busy
                        && (click(Cmd::PreviousRandom, "Previous random beatmap")
                            || keys && Cmd::PreviousRandom.once(ctx))
                    {
                        let previous = std::iter::from_fn(|| self.song.random_history.pop_front())
                            .find(|&index| {
                                index != view.selected
                                    && self.search_index.position(index).is_some()
                            });
                        if let Some(index) = previous {
                            *action = Action::Select(index);
                            cue::play(ctx, Cue::Random);
                        } else {
                            cue::play(ctx, Cue::Refused);
                            self.song.notice =
                                Some(("No previous random beatmap".into(), time + 2.));
                        }
                    }
                    if click(Cmd::RefreshMaps, "Refresh library")
                        || keys && Cmd::RefreshMaps.pressed(ctx)
                    {
                        if view.lazer_linked.is_some() {
                            *action = Action::RefreshLazer;
                        } else {
                            self.open_settings(view.settings);
                            self.select_settings_category("Library");
                        }
                    }
                    if click(Cmd::LimitFrames, "Cycle frame limit")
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
                            "Unlimited FPS".into()
                        } else {
                            format!("{fps} FPS")
                        };
                        self.song.notice = Some((msg, time + 2.));
                        *action = Action::Settings(prefs);
                    }
                    if click(Cmd::ChatInfo, "Chat · offline") || keys && Cmd::ChatInfo.pressed(ctx)
                    {
                        self.song.notice =
                            Some(("Chat is unavailable in offline mode".into(), time + 3.));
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
                        let clicked = classic::hotspot(ui, hit, "Play", artwork)
                            | (!two_rows && classic::hotspot(ui, lower, "Start map", artwork));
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
        if std::mem::take(&mut self.search_index.manage) {
            self.open_collections();
        }
        if self.song.modes {
            if modes_were_open {
                self.mode_picker(ctx, view, action);
            }
        } else if close_mode_mods {
            self.song.mods_open = false;
        } else if self.song.modal() {
            self.dialog(ctx, view, action);
        }
        if self.data_source.open {
            self.data_source.show(ctx, view, action);
        }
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
        if self.song.mods_open {
            if !standard {
                self.song.mods_open = self.mode.picker(ctx, action);
                return;
            }
            if let Some(result) = self.picker.show(
                ctx,
                view.config,
                &self.presets,
                self.preset_status.as_deref(),
            ) {
                self.song.mods_open = matches!(result, Action::Preset(_));
                self.preset_status = None;
                *action = result;
            }
            return;
        }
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
                        if !standard && ui.button("Keys & replays").clicked() {
                            *action = Action::ModeAdvanced;
                        }
                        if standard && ui.button("Edit beatmap").clicked() {
                            self.song.options = false;
                            *action = Action::BeatmapEditor;
                        }
                        if ui.button("Interface Workshop").clicked() {
                            self.song.options = false;
                            self.open_settings(view.settings);
                            self.settings.open_interface();
                        }
                        if ui.button("Play").clicked() {
                            *action = Action::Play;
                        }
                        if standard
                            && ui
                                .button(if self.song.details {
                                    "Ranking"
                                } else {
                                    "Details"
                                })
                                .clicked()
                        {
                            self.song.details = !self.song.details;
                            self.song.options = false;
                        }
                        let favorite = if map.favorite {
                            "Remove from favorites"
                        } else {
                            "Add to favorites"
                        };
                        if ui.button(favorite).clicked() {
                            *action = Action::Favorite(view.selected);
                        }
                        if standard && view.can_replay && ui.button("Watch replay").clicked() {
                            *action = Action::Replay;
                        }
                    });
                    ui.separator();
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Play queue · Tab").clicked() {
                        self.song.options = false;
                        self.open_queue();
                    }
                    if ui
                        .add_enabled(
                            !view.lazer_busy && view.maps.get(view.selected).is_some(),
                            egui::Button::new("Add to queue"),
                        )
                        .clicked()
                    {
                        *action = Action::Queue(ritsu_contracts::QueueAction::Add);
                    }
                    ritsu_framework::ui::controls::checkbox(
                        ui,
                        self.reverse_sort(),
                        "Reverse sort order",
                    );
                    if !view.lazer_busy
                        && ui.button("Import .osz…").clicked()
                        && let Some(import) = crate::library::pick_osz()
                    {
                        self.song.options = false;
                        *action = import;
                    }
                    if standard
                        && ui.button("Open replay (.osr / .orr)…").clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .add_filter("Replay", &["osr", "orr"])
                            .pick_file()
                    {
                        self.song.options = false;
                        *action = Action::OpenReplay(path);
                    }
                    if ui.button("Beatmap search").clicked() {
                        self.song.options = false;
                        self.open_catalogue();
                    }
                });
                if ui.button("Ranked · Local").clicked() {
                    self.song.options = false;
                    self.open_ranked();
                }
                if ui.button("Manage collections").clicked() {
                    self.song.options = false;
                    self.open_collections();
                }
                let settings = view.settings;
                if standard {
                    ui.label(format!(
                        "Hit with {} / {}{}",
                        ritsu_framework::keyboard::label(settings.keys[0]),
                        ritsu_framework::keyboard::label(settings.keys[1]),
                        if settings.mouse_buttons {
                            " or click"
                        } else {
                            ""
                        }
                    ));
                    ui.label(format!(
                        "Pause with {} · Retry with {}",
                        shortcuts::Command::Pause.binding(settings).label(),
                        shortcuts::Command::Retry.binding(settings).label()
                    ));
                }
                if ui.button("Settings").clicked() {
                    self.open_settings(view.settings);
                    self.song.options = false;
                }
                if view.lazer_linked.is_none()
                    && !view.lazer_busy
                    && action_button(ui, "Open folder", false)
                    && let Some(path) = rfd::FileDialog::new()
                        .set_title("Choose a local beatmap folder")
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
                    RichText::new(format!("Skin  ·  {compact_name}")).color(TEXT),
                    |ui| {
                        ui.label(RichText::new(&display_name).color(SECONDARY));
                        ui.separator();
                        if ui.button("Choose .osk archive").clicked() {
                            ui.close_menu();
                            if let Some(path) = rfd::FileDialog::new()
                                .set_title("Choose an osu! skin")
                                .add_filter("osu! skin", &["osk", "zip"])
                                .pick_file()
                            {
                                *action = Action::Skin(Some(path));
                            }
                        }
                        if ui.button("Choose skin folder").clicked() {
                            ui.close_menu();
                            if let Some(path) = rfd::FileDialog::new()
                                .set_title("Choose an extracted osu! skin folder")
                                .pick_folder()
                            {
                                *action = Action::Skin(Some(path));
                            }
                        }
                        if self.game.skin.active && ui.button("Use built-in Argon").clicked() {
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
            self.song.mods_open = false;
        }
    }

    fn metadata(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        action: &mut Action,
        s: f32,
        stable: bool,
    ) {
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
        let width = if stable {
            let priority = view.settings.interface.skin_priority();
            let mut art = self.game.skin.selection(priority);
            let icon = art.image(ui.ctx(), Part::status(map.catalogue.status));
            classic::info(&p, &kind, map, icon.as_ref(), s, r);
            28.
        } else {
            lazer::title_wedge(&p, &kind, map, s, r)
        };
        if width > 0. {
            let area = if stable {
                r(5., 5., width, 28.)
            } else {
                r(14., 5., width, 18.)
            };
            ui.interact(area, ui.id().with("status-info"), Sense::hover())
                .on_hover_text(crate::status::description(&map.catalogue));
        }
        let d = map.difficulty;
        for (i, label) in [
            if self.song.muted { "Listen" } else { "Mute" },
            if map.favorite { "♥" } else { "♡" },
        ]
        .iter()
        .enumerate()
        {
            let area = if stable {
                r(320. + i as f32 * 60., 38., 55., 24.)
            } else {
                r(8. + 78. * i as f32, 74., 74., 26.)
            };
            let resp = ui.interact(area, ui.id().with(i), Sense::click());
            let lit = resp.hovered() || resp.has_focus();
            let on = i == 1 && map.favorite;
            if stable {
                classic::info_button(&p, &kind, area, label, on, lit);
            } else {
                lazer::wedge_button(&p, &kind, area, s, label, on, lit);
            }
            if resp.clicked() {
                if i == 0 {
                    self.song.muted = !self.song.muted;
                } else {
                    *action = Action::Favorite(view.selected);
                }
            }
        }
        if !stable {
            ui.interact(
                r(15., 109., 50., 17.),
                ui.id().with("star-info"),
                Sense::hover(),
            )
            .on_hover_text("Estimated locally with rosu-pp");
            if let Some(v) = d {
                ui.interact(
                    r(80., 136., 57., 34.),
                    ui.id().with("held-info"),
                    Sense::hover(),
                )
                .on_hover_text(format!("{} sliders, {} spinners", v.sliders, v.spinners));
            }
        }
    }

    fn score_selector(&mut self, ui: &mut Ui, strip: Rect, selected: usize) -> bool {
        let response = ui
            .interact(strip, ui.id().with("score-scope"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let id = response.id.with("scopes");
        if response.clicked() {
            ui.memory_mut(|m| m.toggle_popup(id));
        }
        egui::popup_below_widget(
            ui,
            id,
            &response,
            egui::PopupCloseBehavior::CloseOnClick,
            |ui| {
                for (all, name) in [(false, "Current profile"), (true, "All profiles")] {
                    if ui
                        .selectable_label(self.song.all_profiles == all, name)
                        .clicked()
                    {
                        self.song.all_profiles = all;
                        self.song.details = false;
                        if all {
                            self.request_song_scores();
                        }
                    }
                }
                ui.add_enabled(false, egui::Button::new("Global"))
                    .on_disabled_hover_text("Online rankings are unavailable in local play.");
            },
        );
        if !self.song.all_profiles || self.song.details {
            return false;
        }
        let panel = ui.max_rect().with_min_y(strip.bottom() + 5.);
        if panel.is_positive() {
            ui.painter()
                .rect_filled(panel, 5., Color32::from_black_alpha(170));
            self.show_song_scores(&mut region(ui, "all-scores", panel.shrink(5.)), selected);
        }
        true
    }
    fn ranking(&mut self, ui: &mut Ui, view: &View<'_>, action: &mut Action, baked: bool) {
        let map = &view.maps[view.selected];
        let panel = ui.max_rect();
        let narrow = panel.height() < panel.width() * 0.32;
        let s = panel.width() / 625.;
        let r = |x, y, w, h| Rect::from_min_size(panel.min + vec2(x, y) * s, vec2(w, h) * s);
        let p = ui.painter().clone();
        let dark = Color32::from_rgba_unmultiplied(25, 31, 37, 194);
        let kind = lazer::Type::new(ui.ctx());
        let stable = view.settings.interface.preset() == Preset::Stable;
        let replay = if narrow {
            r(438., 30., 134., 30.)
        } else {
            r(436., 108., 135., 32.)
        };
        let scope = if self.song.all_profiles {
            "All profiles   ·   Best scores   ⏷"
        } else {
            "Current profile   ·   Best score   ⏷"
        };
        let best = self.best_record(map.best);
        let archived = best.filter(|&index| self.settings.local.book.plays[index].replay.is_some());
        let watch = || archived.map_or(Action::Replay, Action::ReplayScore);
        let replay_label = if archived.is_some() {
            "Watch best"
        } else {
            "Watch latest"
        };

        if stable {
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
                "Show ranking"
            } else {
                "Beatmap details"
            });
            p.rect_filled(strip, 4. * u, Color32::from_black_alpha(155));
            classic::note(&p, &kind, strip.shrink(3. * u), u, scope);
            if self.score_selector(ui, strip, view.selected) {
                return;
            }
            let row = if narrow {
                r(6., 30., 430., 30.)
            } else {
                r(3., 58., 618., 84.)
            };
            let elapsed = classic::motion::age(
                ui.ctx(),
                ui.id().with("rank-in"),
                egui::Id::new((view.selected, shown, map.best)),
                0.6,
            );
            let mut score_p = p.clone();
            score_p.multiply_opacity(ritsu_framework::ui::motion::out_quint(
                (elapsed / 0.2).min(1.),
            ));
            let shift = 30. * u * (classic::motion::out_back((elapsed / 0.4).min(1.)) - 1.);
            let row = row.translate(vec2(shift, 0.));
            if shown {
                let detail = format!("{} objects   ·   {}", map.count, duration(map.duration_ms));
                classic::score(&score_p, &kind, row, u, &map.creator, &detail);
            } else if map.best > 0 {
                let detail = classic::score_text(map.best);
                classic::score(&score_p, &kind, row, u, "Local profile", &detail);
            } else if narrow {
                classic::score(&score_p, &kind, row, u, "No records yet!", "");
            } else {
                let mut empty = p.clone();
                empty.multiply_opacity(ritsu_framework::ui::motion::out_quint(
                    (elapsed / 0.3).min(1.),
                ));
                let zoom = 0.9 + 0.1 * ritsu_framework::ui::motion::out_quint(elapsed / 0.6);
                classic::no_records(&empty, &kind, panel, u, zoom, "No records set!");
            }
            if !shown && map.best > 0 {
                if let Some(index) = best
                    && ui
                        .interact(
                            row.intersect(panel),
                            ui.id().with("score-detail"),
                            Sense::click(),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("View local scores")
                        .clicked()
                {
                    self.score_details(index);
                }
                let hovered = ui.rect_contains_pointer(row);
                let glow = classic::motion::tween(
                    ui.ctx(),
                    ui.id().with("score-hover"),
                    f32::from(hovered),
                    if hovered { 0.1 } else { 0.25 },
                    ritsu_framework::ui::motion::out_quint,
                );
                score_p.rect_filled(row, 2. * u, Color32::from_white_alpha((25. * glow) as u8));
            }
            if !shown && !narrow {
                classic::personal_best(&p, &kind, panel, u, map.best);
            }
            if view.can_replay || archived.is_some() {
                let response = ui
                    .interact(replay, ui.id().with("Watch replay"), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                classic::tab(&p, &kind, &response, replay_label, true);
                if response.clicked() {
                    *action = watch();
                }
            }
            return;
        }
        let tab = |x, label: &str| {
            ui.interact(r(x, 0., 88., 28.), ui.id().with(label), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
        };
        let details = tab(5., "Details");
        let ranking = tab(94., "Ranking");
        if details.clicked() {
            self.song.details = true;
        }
        if ranking.clicked() {
            self.song.details = false;
        }
        let tabs = [
            ("Details", &details, self.song.details),
            ("Ranking", &ranking, !self.song.details),
        ];
        lazer::tabs(ui, &kind, s, tabs);
        let strip = r(186., 0., 365., 28.);
        caption(ui, strip, scope, 13. * s, TEXT);
        if self.score_selector(ui, strip, view.selected) {
            return;
        }
        let message = if self.song.details {
            format!(
                "{} objects   ·   {}   ·   {}",
                map.count,
                duration(map.duration_ms),
                map.creator
            )
        } else if map.best > 0 {
            format!(
                "Personal best   ·   {}   ·   {}",
                map.best,
                best.map_or_else(|| "Local".into(), |i| self.score_mods(i))
            )
        } else {
            "No records yet!".into()
        };
        let area = if narrow {
            r(6., 30., 430., 30.)
        } else {
            r(6., 56., 565., 45.)
        };
        if narrow || map.best > 0 || self.song.details {
            if !self.song.details
                && let Some(index) = best
                && ui
                    .interact(area, ui.id().with("score-detail"), Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text("View local scores")
                    .clicked()
            {
                self.score_details(index);
            }
            plate(&p, area, dark, dark);
            caption(ui, area.shrink2(vec2(16. * s, 0.)), &message, 15. * s, TEXT);
        } else {
            let center = r(0., 29., 565., panel.height() / s - 29.).center();
            lazer::placeholder(&p, &kind, center, s, &message);
        }
        if (view.can_replay || archived.is_some())
            && controls::tab_at(ui, replay, replay_label, true).clicked()
        {
            *action = watch();
        }
    }
}
