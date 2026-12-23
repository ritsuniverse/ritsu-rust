use super::*;
mod geometry;
#[cfg(test)]
mod tests;
use crate::presentation::lazer;
use controls::{FooterModule, Icon, caption, plate};
pub(crate) use geometry::frames;
use ritsu_contracts::interface::{Preset, Slot};
#[derive(Default)]
pub(super) struct State {
    carousel: carousel::Carousel,
    last: Option<usize>,
    muted: bool,
    details: bool,
    options: bool,
    mods_open: bool,
    mods: u32,
    empty: bool,
}
impl State {
    pub(super) fn modal(&self) -> bool {
        self.options || self.mods_open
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
        !self.home && !self.song.muted && !self.song.empty && !self.data_source.open
    }
    pub(super) fn selection(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) {
        self.heading
            .update_cover(ctx, view.cover, view.library_revision & 0xffff_ffff);
        let blocked = self.settings_open()
            || self.data_source.open
            || self.song.modal()
            || topbar::is_open(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let r = ui.max_rect();
                backdrop(ui.painter(), r);
                let settings = &view.settings.interface;
                let stable = settings.preset() == Preset::Stable;
                let kind = lazer::Type::new(ctx);
                if stable {
                    self.heading.draw_cover(ui, r, view.settings.select_blur);
                } else {
                    self.heading
                        .draw_lazer_cover(ui, r, view.settings.select_blur);
                }
                if blocked {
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
                    )
                } else {
                    self.search_index
                        .update(view.maps, view.library_revision, &self.search)
                };
                let keys = !blocked && !ctx.wants_keyboard_input() && !view.lazer_busy;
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
                let s = info.width() / if stable { 640. } else { 625. };
                if view.maps.is_empty() || view.lazer_busy {
                    if visible(Slot::Info) {
                        empty_library(&mut region(ui, "song", info), view);
                    }
                } else if ready {
                    if visible(Slot::Info) {
                        self.metadata(&mut region(ui, "song", info), view, action, s, stable);
                    }
                    if visible(Slot::Ranking) {
                        self.ranking(&mut region(ui, "ranking", ranking), view, action);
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
                let f = footer.height() / if stable { 76. } else { 56. };
                if visible(Slot::Footer) {
                    ui.painter().rect_filled(
                        footer.with_min_y(footer.top() + if stable { 0. } else { 10. * f }),
                        0.,
                        Color32::from_black_alpha(94),
                    );
                }
                if visible(Slot::Back) {
                    let response =
                        (!blocked).then(|| ui.interact(back, ui.id().with("back"), Sense::click()));
                    if stable {
                        plate(ui.painter(), back, PINK, PINK);
                        text(
                            ui.painter(),
                            back.center(),
                            Align2::CENTER_CENTER,
                            "‹    Back",
                            15. * back.height() / 44.,
                            TEXT,
                        );
                    } else {
                        lazer::back(ui, &kind, back, response.as_ref());
                    }
                    if response.is_some_and(|r| r.clicked()) {
                        self.home = true;
                    }
                }
                let first = if !stable {
                    378.
                } else if r.width() < r.height() * 1.14 {
                    296.
                } else {
                    186.
                };
                let bar = |index: usize| {
                    Rect::from_min_size(
                        egui::pos2(
                            footer.left() + (first + 110. * (index - 1) as f32) * f,
                            footer.center().y - 28. * f,
                        ),
                        vec2(108., 56.) * f,
                    )
                };
                let modules = [
                    (
                        Icon::Compare,
                        if self.song.mods == 0 {
                            "Mods"
                        } else if self.song.mods == 2 {
                            "Easy"
                        } else {
                            "Hard Rock"
                        },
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
                        active: i == 0 && self.song.mods != 0,
                        enabled,
                    };
                    let module = FooterModule {
                        kind: icon,
                        label,
                        key: &key,
                        color,
                        active: i == 0 && self.song.mods != 0,
                        enabled,
                    };
                    let (shown, area) = if i == 0 {
                        (visible(Slot::Mods), mods)
                    } else {
                        (visible(Slot::Footer), bar(i))
                    };
                    let clicked = shown
                        && if stable {
                            module.show(ui, area)
                        } else {
                            button.show(ui, &kind, area)
                        };
                    if !blocked && (clicked || enabled && keys && shortcut.pressed(ctx)) {
                        match i {
                            0 => self.song.mods_open = true,
                            1 => {
                                let pool = &self.search_index.matches;
                                let mut j = ctx.input(|k| (k.time * 1e6) as usize) % pool.len();
                                if pool[j] == view.selected {
                                    j = (j + 1) % pool.len();
                                }
                                if view.settings.random_sets {
                                    let mut sets = std::collections::BTreeMap::new();
                                    for &idx in pool {
                                        let map = &view.maps[idx];
                                        let key = map.catalogue.set_id.as_ref().map_or(
                                            (
                                                None,
                                                &map.artist[..],
                                                &map.title[..],
                                                &map.creator[..],
                                            ),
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
                            }
                            _ => self.song.options = true,
                        }
                    }
                }
                if visible(Slot::Play) && self.menu.select_logo(ui, play, ready && !blocked) {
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
        if self.song.modal() {
            self.dialog(ctx, view, action);
        }
        if self.data_source.open {
            self.data_source.show(ctx, view, action);
        }
    }
    fn dialog(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) {
        let mods = self.song.mods_open;
        let response = egui::Modal::new(egui::Id::new("song-options")).show(ctx, |ui| {
            ui.set_width(310.);
            if mods {
                ui.heading("Practice mods");
                ui.label("Scores and replays are saved only with mods off.");
                for (bits, name) in [
                    (0, "No mods"),
                    (2, "Easy · reduced stats only"),
                    (16, "Hard Rock · vertical flip + harder stats"),
                ] {
                    if controls::button(ui, name, self.song.mods == bits).clicked() {
                        self.song.mods = bits;
                        *action = Action::Mods(bits);
                        self.song.mods_open = false;
                    }
                }
            } else {
                self.heading.show(ui);
                let settings = view.settings;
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
        let panel = ui.max_rect();
        let r = |x, y, w, h| Rect::from_min_size(panel.min + vec2(x, y) * s, vec2(w, h) * s);
        let p = ui.painter().clone();
        let dark = Color32::from_rgba_unmultiplied(25, 31, 37, 194);
        let kind = lazer::Type::new(ui.ctx());
        let width = if stable {
            plate(&p, r(-50., -42., 716., 142.), dark, dark);
            crate::status::badge(&p, r(14., 14., 0., 0.).min, map.catalogue.status, s * 1.14)
        } else {
            lazer::title_wedge(&p, &kind, map, s, r)
        };
        if width > 0. {
            ui.interact(
                r(14., 5., width, 18.),
                ui.id().with("status-info"),
                Sense::hover(),
            )
            .on_hover_text(crate::status::description(&map.catalogue));
        }
        let d = map.difficulty;
        if stable {
            caption(
                ui,
                r(24. + width, 2., 609. - width, 22.),
                &format!("{}  ·  {}", map.artist, map.title),
                18. * s,
                TEXT,
            );
            let stars = d.map_or_else(|| "…".into(), |v| format!("★ {:.2}", v.stars));
            caption(
                ui,
                r(14., 25., 608., 22.),
                &format!("{stars}   {} mapped by {}", map.version, map.creator),
                15. * s,
                LIME,
            );
            let stats=d.map_or_else(||format!("{} objects",map.count),|v| format!(
                "{} circles   {} sliders   {} spinners    CS {:.1}   AR {:.1}   OD {:.1}   HP {:.1}",
                v.circles,v.sliders,v.spinners,v.cs,v.ar,v.od,v.hp));
            caption(ui, r(14., 48., 608., 22.), &stats, 14. * s, TEXT);
        }
        for (i, label) in [
            if self.song.muted { "Listen" } else { "Mute" },
            if map.favorite { "♥" } else { "♡" },
        ]
        .iter()
        .enumerate()
        {
            let area = r(8. + 78. * i as f32, 74., 74., 26.);
            let resp = ui.interact(area, ui.id().with(i), Sense::click());
            if stable {
                plate(&p, area, dark, if resp.hovered() { CONTROL } else { dark });
                text(
                    &p,
                    area.center(),
                    Align2::CENTER_CENTER,
                    label,
                    if i == 0 { 13. } else { 19. } * s,
                    if i == 1 && map.favorite { PINK } else { TEXT },
                );
            } else {
                let lit = resp.hovered() || resp.has_focus();
                lazer::wedge_button(&p, &kind, area, s, label, i == 1 && map.favorite, lit);
            }
            if resp.clicked() {
                if i == 0 {
                    self.song.muted = !self.song.muted;
                } else {
                    *action = Action::Favorite(view.selected);
                }
            }
        }
        if stable {
            let bpm = d.map_or_else(|| "…".into(), |v| format!("{:.0}", v.bpm));
            caption(
                ui,
                r(164., 74., 355., 26.),
                &format!("{}     {bpm} BPM", duration(map.duration_ms)),
                14. * s,
                TEXT,
            );
        } else {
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

    fn ranking(&mut self, ui: &mut Ui, view: &View<'_>, action: &mut Action) {
        let map = &view.maps[view.selected];
        let panel = ui.max_rect();
        let narrow = panel.height() < panel.width() * 0.32;
        let s = panel.width() / 625.;
        let r = |x, y, w, h| Rect::from_min_size(panel.min + vec2(x, y) * s, vec2(w, h) * s);
        let p = ui.painter().clone();
        let dark = Color32::from_rgba_unmultiplied(25, 31, 37, 194);
        let kind = lazer::Type::new(ui.ctx());
        let stable = view.settings.interface.preset() == Preset::Stable;
        if stable {
            for (x, label, details) in [(5., "Details", true), (94., "Ranking", false)] {
                if controls::tab_at(ui, r(x, 0., 88., 28.), label, self.song.details == details)
                    .clicked()
                {
                    self.song.details = details;
                }
            }
        } else {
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
            let shown = self.song.details;
            lazer::tabs(
                ui,
                &kind,
                s,
                [("Details", &details, shown), ("Ranking", &ranking, !shown)],
            );
        }
        caption(
            ui,
            r(186., 0., 365., 28.),
            if self.song.mods != 0 {
                "Practice · scores and replays off"
            } else {
                "Local profile   ·   Best score"
            },
            13. * s,
            TEXT,
        );
        let message = if self.song.details {
            format!(
                "{} objects   ·   {}   ·   {}",
                map.count,
                duration(map.duration_ms),
                map.creator
            )
        } else if map.best > 0 {
            format!("Personal best   ·   {}   ·   No mods", map.best)
        } else {
            "No records yet!".into()
        };
        let area = if narrow {
            r(6., 30., 430., 30.)
        } else {
            r(6., 56., 565., 45.)
        };
        if narrow || map.best > 0 || self.song.details {
            plate(&p, area, dark, dark);
            caption(ui, area.shrink2(vec2(16. * s, 0.)), &message, 15. * s, TEXT);
        } else {
            let center = r(0., 29., 565., panel.height() / s - 29.).center();
            if stable {
                text(&p, center, Align2::CENTER_CENTER, message, 16. * s, TEXT);
            } else {
                lazer::placeholder(&p, &kind, center, s, &message);
            }
        }
        if view.can_replay {
            let rect = if narrow {
                r(438., 30., 134., 30.)
            } else {
                r(436., 108., 135., 32.)
            };
            if controls::tab_at(ui, rect, "Watch replay", true).clicked() {
                *action = Action::Replay;
            }
        }
    }
}
