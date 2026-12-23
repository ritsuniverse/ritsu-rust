use super::*;
use controls::{FooterModule, Icon, caption, plate};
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
                self.heading.draw_cover(ui, r, view.settings.select_blur);
                if blocked {
                    ui.disable();
                }
                let narrow = r.width() < r.height() * 1.14;
                let s = (r.width() / if narrow { 630. } else { 1280. })
                    .min(r.height() / if narrow { 900. } else { 720. });
                let y = r.top() + topbar::height(ctx) + 2. * s;
                let start = y + if narrow { 252. * s } else { 0. };
                let x = r.right() - 605. * s;
                let mut header = region(
                    ui,
                    "filters",
                    Rect::from_min_size(egui::pos2(x, start), vec2(605., 115.) * s),
                );
                let changed = self.search_index.header(
                    &mut header,
                    &mut self.search,
                    view.maps,
                    view.library_revision,
                );
                let keys = !blocked && !ctx.wants_keyboard_input() && !view.lazer_busy;
                let ready = self.search_index.position(view.selected).is_some() && !view.lazer_busy;
                let reveal = changed || self.song.last != Some(view.selected);
                self.song.last = Some(view.selected);
                self.song.empty = self.search_index.matches.is_empty();
                let list =
                    Rect::from_min_max(egui::pos2(x, start + 115. * s), r.max - vec2(0., 56. * s));
                let mut child = region(ui, "songs", list);
                if view.lazer_busy {
                    child.disable();
                }
                *action =
                    self.song
                        .carousel
                        .show(&mut child, view, &self.search_index, reveal, keys);
                let panel = Rect::from_min_size(
                    egui::pos2(r.left(), y),
                    vec2(
                        625. * s,
                        if narrow {
                            249. * s
                        } else {
                            r.bottom() - y - 60. * s
                        },
                    ),
                );
                let mut left = region(ui, "song", panel);
                if view.maps.is_empty() || view.lazer_busy {
                    empty_library(&mut left, view);
                } else if ready {
                    self.metadata(&mut left, view, action, s, narrow);
                } else if let Some(first) = self.search_index.matches.first() {
                    if !blocked && matches!(action, Action::None) {
                        *action = Action::Select(*first);
                    }
                } else {
                    text(
                        left.painter(),
                        panel.center(),
                        Align2::CENTER_CENTER,
                        "No matching beatmaps",
                        20. * s,
                        TEXT,
                    );
                }
                let f = if narrow { s * 0.59 } else { s };
                let bottom = r.bottom() - 56. * f;
                ui.painter().rect_filled(
                    Rect::from_min_max(egui::pos2(r.left(), bottom + 10. * f), r.max),
                    0.,
                    Color32::from_black_alpha(94),
                );
                let bar = |x, w| {
                    Rect::from_min_size(egui::pos2(r.left() + x * f, bottom), vec2(w, 56.) * f)
                };
                let back = bar(14., 218.).shrink2(vec2(0., 6. * f));
                plate(ui.painter(), back, PINK, PINK);
                text(
                    ui.painter(),
                    back.center(),
                    Align2::CENTER_CENTER,
                    "‹    Back",
                    15. * f,
                    TEXT,
                );
                if ui
                    .interact(back, ui.id().with("back"), Sense::click())
                    .clicked()
                {
                    self.home = true;
                }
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
                for (i, (kind, label, shortcut, color, enabled)) in modules.into_iter().enumerate()
                {
                    let key = shortcut.active(ctx).label();
                    let module = FooterModule {
                        kind,
                        label,
                        key: &key,
                        color,
                        active: i == 0 && self.song.mods != 0,
                        enabled,
                    };
                    if enabled && keys && shortcut.pressed(ctx)
                        || module.show(ui, bar(268. + 110. * i as f32, 108.))
                    {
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
                let logo = Rect::from_center_size(r.max - vec2(67., 31.) * f, vec2(180., 180.) * f);
                if self.menu.select_logo(ui, logo, ready && !blocked) {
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
        narrow: bool,
    ) {
        let map: &MapInfo = &view.maps[view.selected];
        let panel = ui.max_rect();
        let r = |x, y, w, h| Rect::from_min_size(panel.min + vec2(x, y) * s, vec2(w, h) * s);
        let p = ui.painter().clone();
        let dark = Color32::from_rgba_unmultiplied(25, 31, 37, 194);
        plate(&p, r(-50., -42., 680., 220.), dark, dark);
        plate(
            &p,
            r(-15., 104., 612., 73.),
            Color32::from_black_alpha(70),
            Color32::from_black_alpha(70),
        );
        let width =
            crate::status::badge(&p, r(14., 14., 0., 0.).min, map.catalogue.status, s * 1.14);
        if width > 0. {
            ui.interact(
                r(14., 5., width, 18.),
                ui.id().with("status-info"),
                Sense::hover(),
            )
            .on_hover_text(crate::status::description(&map.catalogue));
            caption(ui, r(14., 23., 563., 32.), &map.title, 24. * s, TEXT);
        } else {
            caption(ui, r(14., 10., 563., 36.), &map.title, 29. * s, TEXT);
        }

        caption(ui, r(14., 53., 563., 18.), &map.artist, 16. * s, TEXT);
        for (i, label) in [
            if self.song.muted { "Listen" } else { "Mute" },
            if map.favorite { "♥" } else { "♡" },
        ]
        .iter()
        .enumerate()
        {
            let area = r(8. + 78. * i as f32, 74., 74., 26.);
            let resp = ui.interact(area, ui.id().with(i), Sense::click());
            plate(&p, area, dark, if resp.hovered() { CONTROL } else { dark });
            text(
                &p,
                area.center(),
                Align2::CENTER_CENTER,
                label,
                if i == 0 { 13. } else { 19. } * s,
                if i == 1 && map.favorite { PINK } else { TEXT },
            );
            if resp.clicked() {
                if i == 0 {
                    self.song.muted = !self.song.muted;
                } else {
                    *action = Action::Favorite(view.selected);
                }
            }
        }
        let d = map.difficulty;
        let bpm = d.map_or_else(|| "…".into(), |v| format!("{:.0}", v.bpm));
        caption(
            ui,
            r(164., 74., 355., 26.),
            &format!("{}     {bpm} BPM", duration(map.duration_ms)),
            14. * s,
            TEXT,
        );
        let badge = r(14., 109., 54., 18.);
        p.rect_filled(
            badge,
            9. * s,
            d.map_or(CONTROL, |v| carousel::star_color(v.stars)),
        );
        text(
            &p,
            badge.center(),
            Align2::CENTER_CENTER,
            d.map_or_else(|| "…".into(), |v| format!("★ {:.2}", v.stars)),
            11. * s,
            if d.is_some_and(|v| v.stars < 5.5) {
                Color32::BLACK
            } else {
                TEXT
            },
        );
        ui.interact(badge, ui.id().with("star-info"), Sense::hover())
            .on_hover_text("Estimated locally with rosu-pp");
        let gold = Color32::from_rgb(255, 215, 100);
        caption(
            ui,
            r(74., 105., 499., 26.),
            &format!("{} mapped by {}", map.version, map.creator),
            13. * s,
            gold,
        );
        if let Some(v) = d {
            let total = (v.circles + v.sliders).max(1) as f64;
            for (x, w, name, val, max) in [
                (14., 57., "Circles", v.circles as f64, total),
                (80., 57., "Sliders", v.sliders as f64, total),
                (146., 57., "Spinners", v.spinners as f64, total),
                (272., 70., "Circle Size", v.cs, 10.),
                (350., 70., "Approach Rate", v.ar, 10.),
                (428., 70., "Accuracy", v.od, 10.),
                (506., 70., "HP Drain", v.hp, 10.),
            ] {
                p.rect_filled(r(x, 137., w, 1.5), 0., Color32::BLACK);
                p.rect_filled(
                    r(x, 137., w * (val / max).clamp(0., 1.) as f32, 1.5),
                    0.,
                    gold,
                );
                caption(ui, r(x, 141., w, 12.), name, 10. * s, TEXT);
                caption(
                    ui,
                    r(x, 154., w, 15.),
                    &if x < 272. {
                        format!("{val:.0}")
                    } else {
                        format!("{val:.1}")
                    },
                    13. * s,
                    TEXT,
                );
            }
        } else {
            caption(
                ui,
                r(14., 135., 550., 27.),
                &format!("{} objects", map.count),
                13. * s,
                TEXT,
            );
        }
        for (x, label, details) in [(5., "Details", true), (70., "Ranking", false)] {
            if controls::tab_at(
                ui,
                r(x, 182., 64., 28.),
                label,
                self.song.details == details,
            )
            .clicked()
            {
                self.song.details = details;
            }
        }
        caption(
            ui,
            r(186., 182., 365., 28.),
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
            r(6., 212., 430., 30.)
        } else {
            r(6., 238., 565., 45.)
        };
        if narrow || map.best > 0 || self.song.details {
            plate(&p, area, dark, dark);
            caption(ui, area.shrink2(vec2(16. * s, 0.)), &message, 15. * s, TEXT);
        } else {
            text(
                &p,
                r(0., 211., 565., panel.height() / s - 211.).center(),
                Align2::CENTER_CENTER,
                message,
                16. * s,
                TEXT,
            );
        }
        if view.can_replay {
            let rect = if narrow {
                r(438., 212., 134., 30.)
            } else {
                r(436., 290., 135., 32.)
            };
            if controls::tab_at(ui, rect, "Watch replay", true).clicked() {
                *action = Action::Replay;
            }
        }
    }
}
