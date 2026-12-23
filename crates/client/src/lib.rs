// Track client texture creations independently of the current number of live handles.
// Only called on the UI thread, not by the asynchronous cover decoder.
thread_local! {
    static LOADS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static BYTES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}
/// RGBA bytes queued by client asset loads on this thread. Excludes egui
/// fonts and dynamic slider updates, accounted for by the renderer.
pub fn texture_bytes() -> u64 {
    BYTES.get()
}
pub fn texture_loads() -> u64 {
    LOADS.get()
}
fn load_texture(
    ctx: &egui::Context,
    name: impl Into<String>,
    image: impl Into<egui::ImageData>,
    options: egui::TextureOptions,
) -> egui::TextureHandle {
    let image = image.into();
    BYTES.set(BYTES.get() + (image.width() * image.height() * image.bytes_per_pixel()) as u64);
    LOADS.set(LOADS.get() + 1);
    ctx.load_texture(name, image, options)
}
// Opt-in benchmark controls, read once per process to keep environment
// lookups off the render path. Disable only one optimization at a time.
#[derive(PartialEq)]
enum DisabledCache {
    None,
    Hud,
    Slider,
}
fn disabled_cache() -> &'static DisabledCache {
    static DISABLED: std::sync::LazyLock<DisabledCache> =
        std::sync::LazyLock::new(|| match std::env::var("RITSU_DISABLE_CACHE").as_deref() {
            Ok("hud") => DisabledCache::Hud,
            Ok("slider") => DisabledCache::Slider,
            _ => DisabledCache::None,
        });
    &DISABLED
}

mod background;
pub use background::PreparedBackground;
pub mod fragments;
mod gameplay;
pub mod hud_edit;
pub mod layout;
pub mod workshop;
pub use gameplay::{Gameplay, GameplayState, SliderMetrics};
pub use skin::{
    Component, ComponentData, ComponentEdits, Provider, SkinArchive, SkinOptions, SkinReport,
};
pub mod controls;
mod library;
mod menu;
pub mod performance;
mod scene;
mod settings;
mod skin;
mod theme;
mod topbar;
pub use theme::field;

use egui::{Align2, Color32, Context, Key, Rect, RichText, Sense, Stroke, Ui, vec2};
use ritsu_contracts::{Action, MapInfo, Screen, View};
use theme::*;

#[derive(Default)]
pub struct Client {
    menu: menu::Menu,
    home: bool,
    search: String,
    search_index: library::SearchIndex,
    data_source: library::DataSourceDialog,
    scroll_target: Option<usize>,
    themed: bool,
    game: gameplay::Gameplay,
    settings: settings::SettingsPanel,
    heading: scene::LibraryHeading,
}

impl Client {
    pub fn home(&mut self) {
        self.home = true;
    }
    pub fn leave_workshop(
        &mut self,
        panel: &workshop::Panel,
        settings: &ritsu_contracts::Settings,
    ) {
        match panel.navigate {
            Some(topbar::Destination::Home) => self.home = true,
            Some(topbar::Destination::Select) => self.home = false,
            Some(topbar::Destination::Settings) => self.open_settings(settings),
            _ => {}
        }
    }

    fn browse(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) {
        use topbar::Destination;
        let title = view
            .maps
            .get(view.selected)
            .map_or("No track selected", |m| m.title.as_str());
        let current = if self.home {
            Destination::Home
        } else {
            Destination::Select
        };
        let blocked = self.data_source.open || self.menu.confirming_exit();
        let popup = topbar::is_open(ctx);
        let mut next = topbar::show(ctx, current, title, !blocked);
        if self.home {
            let enabled = !self.data_source.open
                && !popup
                && !topbar::is_open(ctx)
                && next == Destination::None;
            match self.menu.show(ctx, enabled) {
                menu::Choice::Settings => next = Destination::Settings,
                menu::Choice::Play => next = Destination::Select,
                menu::Choice::Workshop => next = Destination::Workshop,
                menu::Choice::None => {}
            }
            if let Some(error) = view.error {
                text(
                    &ctx.debug_painter(),
                    ctx.screen_rect().center_bottom() - vec2(0., 42.),
                    Align2::CENTER_CENTER,
                    error,
                    15.,
                    RED,
                );
            }
        } else {
            egui::TopBottomPanel::top("topbar_space")
                .exact_height(topbar::height(ctx))
                .frame(egui::Frame::NONE.fill(BACKGROUND))
                .show(ctx, |_| {});
            if !blocked
                && !popup
                && !topbar::is_open(ctx)
                && !ctx.wants_keyboard_input()
                && ctx.input(|i| i.key_pressed(Key::Escape))
            {
                next = Destination::Home;
            }
            self.selection(ctx, view, action);
        }
        match next {
            Destination::Home => self.home = true,
            Destination::Select => self.home = false,
            Destination::Settings => self.open_settings(view.settings),
            Destination::Workshop if view.lazer_busy || view.maps.get(view.selected).is_none() => {
                self.home = false
            }
            Destination::Workshop => *action = Action::Workshop,
            Destination::None => {}
        }
    }
    pub fn install_visuals(&mut self, visuals: Gameplay) {
        self.game = visuals;
    }

    pub fn scene_stats(&self) -> ritsu_framework::scene::RenderStats {
        self.heading.stats()
    }

    pub fn set_skin(&mut self, path: Option<&std::path::Path>) -> Result<(), String> {
        let skin = match path {
            Some(path) => skin::Skin::load(path)?,
            None => skin::Skin::default(),
        };
        self.game.skin = skin;
        self.game.reset();
        Ok(())
    }

    pub fn skin_sounds(&self) -> impl Iterator<Item = (&str, &[u8])> + '_ {
        self.game.skin.sounds()
    }

    pub fn set_background(&mut self, path: Option<&std::path::Path>) {
        self.install_background(PreparedBackground::load(path))
    }

    pub fn install_background(&mut self, bg: PreparedBackground) {
        let texture = self.heading.cover_texture(&bg);
        self.game.background.install(bg, texture);
    }

    /// Call once per loading frame. Drawing without warmup still prepares
    /// every remaining asset before submitting gameplay or workshop geometry.
    pub fn warm_gameplay(&mut self, ctx: &Context) -> bool {
        let ready = self.game.warm(ctx);
        if !ready {
            ctx.request_repaint();
        }
        ready
    }
    pub fn open_settings(&mut self, current: &ritsu_contracts::Settings) {
        self.settings.open(current);
    }

    pub fn profile_gpu(&self) -> bool {
        self.settings.gpu
    }
    pub fn profiler_status(&mut self) -> &mut ritsu_contracts::ProfileStatus {
        &mut self.settings.status
    }
    pub fn profile_context(&self) -> (&str, bool, bool) {
        (
            &self.game.skin.name,
            self.settings_open(),
            self.data_source.open,
        )
    }
    pub fn settings_open(&self) -> bool {
        self.settings.is_open()
    }

    pub fn show(&mut self, ctx: &Context, view: &View<'_>) -> Action {
        self.heading.reset_stats();
        if !self.themed {
            configure(ctx);
            self.themed = true;
        }

        if self.settings.is_open() {
            self.settings.can_manage = matches!(view.screen, Screen::Select);
            self.settings.status.replay_available = view.can_replay;
            self.settings.status.map_available = view.maps.get(view.selected).is_some();
            if !self.game.skin.active {
                self.settings.skin.clear();
            } else if self.settings.skin != self.game.skin.name {
                self.settings.skin.clone_from(&self.game.skin.name);
            }
            let mut action = self.settings.show(ctx, view.settings);
            if std::mem::take(&mut self.settings.manage) {
                self.data_source.open();
            }
            if self.data_source.open {
                self.data_source.show(ctx, view, &mut action);
            }
            return action;
        }
        let mut action = Action::None;
        match view.screen {
            Screen::Select => {
                self.game.reset();
                self.browse(ctx, view, &mut action);
            }
            Screen::Playing | Screen::Paused => {
                if view.screen == Screen::Playing {
                    ctx.set_cursor_icon(egui::CursorIcon::None);
                }
                self.game.draw(ctx, &view.gameplay());
                if view.screen == Screen::Paused && pause_overlay(ctx, view, &mut action) {
                    self.open_settings(view.settings);
                }
            }
            Screen::Results => {
                self.game.reset();
                results(ctx, view, &mut action);
            }
        }
        action
    }

    fn selection(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) {
        self.heading
            .update_cover(ctx, view.cover, view.library_revision);
        let map = view.maps.get(view.selected);
        let revision_changed =
            self.search_index
                .update(view.maps, view.library_revision, &self.search);
        if revision_changed {
            self.scroll_target = Some(self.search_index.position(view.selected).unwrap_or(0));
        }
        egui::TopBottomPanel::top("library_header")
            .frame(egui::Frame::NONE.fill(RAISED).inner_margin(16))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    self.heading.show(ui);
                    ui.separator();
                    ui.label(RichText::new("Local profile  ·  Offline").color(SECONDARY));
                    ui.separator();
                    let source_label = if view.lazer_linked.is_some() {
                        "osu!lazer linked  ·  Manage"
                    } else {
                        "Link osu!lazer"
                    };
                    if ui
                        .button(
                            RichText::new(source_label).color(if view.lazer_linked.is_some() {
                                LIME
                            } else {
                                TEXT
                            }),
                        )
                        .on_hover_text("Link or manage an osu!lazer data folder")
                        .clicked()
                    {
                        self.data_source.open();
                    }
                    if ui.button("Settings").clicked() {
                        self.open_settings(view.settings);
                    }
                    if ui
                        .add_enabled(
                            !view.lazer_busy && map.is_some(),
                            egui::Button::new("Workshop"),
                        )
                        .clicked()
                    {
                        *action = Action::Workshop;
                    }
                    if view.lazer_busy {
                        ui.spinner();
                        ui.label(RichText::new("Reading library…").color(SECONDARY));
                    }
                });
            });
        egui::TopBottomPanel::bottom("library_actions")
            .frame(egui::Frame::NONE.fill(RAISED).inner_margin(14))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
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
                    if !view.lazer_busy
                        && view.can_replay
                        && action_button(ui, "Watch replay", false)
                    {
                        *action = Action::Replay;
                    }
                    if !view.lazer_busy
                        && map.is_some()
                        && self.search_index.position(view.selected).is_some()
                        && action_button(ui, "Play  ·  Enter", true)
                    {
                        *action = Action::Play;
                    }
                });
            });
        if let Some(error) = view.error {
            egui::TopBottomPanel::bottom("library_error")
                .frame(egui::Frame::NONE.fill(SURFACE).inner_margin(12))
                .show(ctx, |ui| {
                    ui.colored_label(RED, error);
                });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(14))
            .show(ctx, |ui| {
                backdrop(ui.painter(), ui.max_rect().expand(14.0));
                let wide = ui.available_width() >= 700.0;
                if wide {
                    ui.columns(2, |columns| {
                        columns[0].set_min_height(columns[0].available_height());
                        if let Some(map) = map {
                            map_summary(&mut columns[0], map, view.settings, &mut self.heading);
                        } else {
                            empty_library(&mut columns[0], view);
                        }
                        self.map_list(&mut columns[1], view, action);
                    });
                } else {
                    if let Some(map) = map {
                        ui.label(RichText::new(&map.title).size(24.0).strong());
                        ui.label(
                            RichText::new(format!("{}  ·  {}", map.artist, map.version))
                                .color(SECONDARY),
                        );
                    } else {
                        empty_library(ui, view);
                    }
                    self.map_list(ui, view, action);
                }
            });

        if self.settings.is_open() {
            *action = Action::None;
            return;
        }
        if self.data_source.open {
            self.data_source.show(ctx, view, action);
            return;
        }
        if !topbar::is_open(ctx)
            && !view.lazer_busy
            && matches!(action, Action::None)
            && !ctx.wants_keyboard_input()
        {
            if ctx.input(|i| i.key_pressed(Key::Enter))
                && map.is_some()
                && self.search_index.position(view.selected).is_some()
            {
                *action = Action::Play;
            }
            let direction = ctx.input(|i| {
                if i.key_pressed(Key::ArrowDown) {
                    1
                } else if i.key_pressed(Key::ArrowUp) {
                    -1
                } else {
                    0
                }
            });
            if direction != 0 && !self.search_index.matches.is_empty() {
                let current = self.search_index.position(view.selected);
                let next = current.map_or(0, |i| {
                    (i as isize + direction).clamp(0, self.search_index.matches.len() as isize - 1)
                        as usize
                });
                self.scroll_target = Some(next);
                *action = Action::Select(self.search_index.matches[next]);
            }
        }
    }

    fn map_list(&mut self, ui: &mut Ui, view: &View<'_>, action: &mut Action) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Beatmaps").size(21.0).strong());
            ui.label(RichText::new(format!("{} difficulties", view.maps.len())).color(SECONDARY));
        });
        ui.add(
            egui::TextEdit::singleline(&mut self.search)
                .hint_text("Search title, artist, difficulty")
                .desired_width(f32::INFINITY),
        );
        let changed = self
            .search_index
            .update(view.maps, view.library_revision, &self.search);
        if changed {
            self.scroll_target = Some(0);
            if !view.lazer_busy
                && !self.data_source.open
                && matches!(action, Action::None)
                && self.search_index.position(view.selected).is_none()
                && let Some(&first) = self.search_index.matches.first()
            {
                *action = Action::Select(first);
            }
        }
        let indices = &self.search_index.matches;
        ui.add_space(6.0);
        if indices.is_empty() && !view.maps.is_empty() {
            ui.colored_label(SECONDARY, "No beatmaps match your search.");
        }
        let mut scroll = egui::ScrollArea::vertical()
            .id_salt("beatmaps")
            .auto_shrink([false, false]);
        if let Some(target) = self.scroll_target.take() {
            let stride = 60.0 + ui.spacing().item_spacing.y;
            let viewport_height = ui.available_height();
            let offset = (target as f32 * stride - viewport_height * 0.5).max(0.0);
            scroll = scroll.vertical_scroll_offset(offset);
        }
        scroll.show_rows(ui, 60.0, indices.len(), |ui, visible| {
            for row in visible {
                let index = indices[row];
                let map = &view.maps[index];
                let selected = index == view.selected;
                let (rect, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::click());
                let painter = ui.painter_at(rect);
                let fill = if selected {
                    CONTROL
                } else if response.hovered() {
                    RAISED
                } else {
                    SURFACE
                };
                painter.rect_filled(rect, 5, fill);
                if selected {
                    painter.rect_stroke(
                        rect,
                        5,
                        Stroke::new(1.5_f32, PINK),
                        egui::StrokeKind::Inside,
                    );
                }
                painter.rect_filled(
                    Rect::from_min_size(rect.min + vec2(8.0, 9.0), vec2(38.0, 42.0)),
                    4,
                    RAISED,
                );
                painter.circle_stroke(
                    rect.min + vec2(27.0, 30.0),
                    11.0,
                    Stroke::new(2.0_f32, PINK),
                );
                text(
                    &painter,
                    rect.min + vec2(56.0, 10.0),
                    Align2::LEFT_TOP,
                    &map.title,
                    17.0,
                    TEXT,
                );
                text(
                    &painter,
                    rect.min + vec2(56.0, 33.0),
                    Align2::LEFT_TOP,
                    format!(
                        "{} · {} · {}",
                        map.artist,
                        map.version,
                        duration(map.duration_ms)
                    ),
                    13.0,
                    SECONDARY,
                );
                if !view.lazer_busy && !self.data_source.open && response.double_clicked() {
                    // The preceding click already selected the row.
                    *action = if selected {
                        Action::Play
                    } else {
                        Action::Select(index)
                    };
                } else if !view.lazer_busy && !self.data_source.open && response.clicked() {
                    *action = Action::Select(index);
                }
            }
        });
    }
}

fn action_button(ui: &mut Ui, title: &str, primary: bool) -> bool {
    theme::action(ui, title, primary).clicked()
}

fn duration(ms: f64) -> String {
    let seconds = (ms.max(0.0) / 1000.0) as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn empty_library(ui: &mut Ui, view: &View<'_>) {
    ui.add_space(24.0);
    if view.lazer_busy {
        ui.label(
            RichText::new("Reading osu!lazer library")
                .size(28.0)
                .strong(),
        );
        ui.spinner();
        return;
    }
    if view.lazer_linked.is_some() {
        ui.label(RichText::new("No beatmaps available").size(28.0).strong());
        ui.colored_label(
            SECONDARY,
            "Refresh or manage the linked folder using the Library button.",
        );
        return;
    }
    ui.label(RichText::new("Your local library").size(28.0).strong());
    ui.colored_label(
        SECONDARY,
        "Open an extracted beatmap folder or link an existing osu!lazer library.",
    );
}

pub fn pause_key(s: &ritsu_contracts::Settings) -> Key {
    if !s.keys.contains(&27) {
        Key::Escape
    } else if !s.keys.contains(&121) {
        Key::F10
    } else {
        Key::F8
    }
}
pub fn retry_key(s: &ritsu_contracts::Settings) -> Key {
    if !s.keys.contains(&82) {
        Key::R
    } else if !s.keys.contains(&120) {
        Key::F9
    } else {
        Key::F8
    }
}

fn map_summary(
    ui: &mut Ui,
    map: &MapInfo,
    settings: &ritsu_contracts::Settings,
    scene: &mut scene::LibraryHeading,
) {
    let (header, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 160.0), Sense::hover());
    sheared(ui.painter(), header, RAISED, 19.0);
    scene.draw_cover(ui, header.shrink2(vec2(21.0, 5.0)));
    let mut bounds = header.shrink(24.0);
    bounds.set_right(bounds.right() - 12.0);
    let details = format!("{}  ·  mapped by {}", map.version, map.creator);
    scene.text_rows(
        ui,
        bounds,
        &[
            (map.title.clone(), 28.0, TEXT),
            (map.artist.clone(), 18.0, SECONDARY),
            (details.clone(), 15.0, PINK),
        ],
    );
    response.on_hover_text(format!("{}\n{}\n{details}", map.title, map.artist));
    ui.add_space(10.0);
    egui::Frame::NONE
        .fill(SURFACE)
        .corner_radius(5)
        .inner_margin(18)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("osu!standard  ·  NM")
                    .size(16.0)
                    .strong()
                    .color(PINK),
            );
            ui.horizontal(|ui| {
                ui.label(if map.count == 1 {
                    "1 object".to_owned()
                } else {
                    format!("{} objects", map.count)
                });
                ui.separator();
                ui.label(duration(map.duration_ms));
            });
        });
    ui.add_space(16.0);
    ui.label(
        RichText::new(format!(
            "Aim with the mouse  ·  Hit with {} / {}{}",
            ritsu_framework::keyboard::label(settings.keys[0]),
            ritsu_framework::keyboard::label(settings.keys[1]),
            if settings.mouse_buttons {
                " or click"
            } else {
                ""
            },
        ))
        .size(15.)
        .color(TEXT),
    );
    ui.label(
        RichText::new(format!(
            "Hold and follow sliders  ·  Spin while holding  ·  {} to pause  ·  {} to retry",
            pause_key(settings).name(),
            retry_key(settings).name()
        ))
        .color(SECONDARY),
    );
    ui.add_space(18.);
    let score = if map.best > 0 {
        format!("{:08}", map.best)
    } else {
        "No recorded score".into()
    };
    let (record, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 61.0), Sense::hover());
    scene.text_rows(
        ui,
        record,
        &[
            ("LOCAL BEST".into(), 13.0, SECONDARY),
            (score.clone(), 32.0, TEXT),
        ],
    );
    response.on_hover_text(score);
}

fn pause_overlay(ctx: &Context, view: &View<'_>, action: &mut Action) -> bool {
    let mut open_settings = false;
    let screen = ctx.screen_rect();
    ctx.layer_painter(egui::LayerId::new(
        egui::Order::Middle,
        egui::Id::new("pause_shade"),
    ))
    .rect_filled(screen, 0, Color32::from_black_alpha(185));
    egui::Area::new(egui::Id::new("pause_menu"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(SURFACE)
                .corner_radius(8)
                .inner_margin(24)
                .show(ui, |ui| {
                    ui.set_width(280.0_f32.min(screen.width() * 0.78));
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Paused").size(36.0).strong());
                        if let Some(map) = view.maps.get(view.selected) {
                            ui.label(RichText::new(&map.title).color(SECONDARY));
                        }
                        ui.add_space(16.0);
                        if action_button(ui, "Resume", true) {
                            *action = Action::Resume;
                        }
                        if action_button(ui, "Settings", false) {
                            open_settings = true;
                        }
                        if action_button(ui, "Retry", false) {
                            *action = Action::Retry;
                        }
                        if action_button(ui, "Back to song select", false) {
                            *action = Action::Back;
                        }
                    });
                });
        });
    open_settings
}

fn results(ctx: &Context, view: &View<'_>, action: &mut Action) {
    egui::TopBottomPanel::bottom("results_actions")
        .frame(egui::Frame::NONE.fill(RAISED).inner_margin(14))
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if action_button(ui, "Back", false) {
                    *action = Action::Back;
                }
                if view.can_replay && action_button(ui, "Watch replay", false) {
                    *action = Action::Replay;
                }
                if action_button(ui, "Retry", true) {
                    *action = Action::Retry;
                }
            });
        });
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.inner_margin(18))
        .show(ctx, |ui| {
            backdrop(ui.painter(), ui.max_rect().expand(18.0));
            let stats = view.stats;
            let w = ui.available_width();
            let h = ui.available_height();
            let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
            let scale = (w / 900.0).min(h / 480.0).max(0.05);
            let canvas = Rect::from_center_size(rect.center(), vec2(900.0, 480.0) * scale);
            let at = |x, y| canvas.min + vec2(x, y) * scale;
            let painter = ui.painter_at(rect);
            text(
                &painter,
                at(20.0, 0.0),
                Align2::LEFT_TOP,
                if view.failed {
                    "Failed"
                } else if view.replay {
                    "Replay results"
                } else {
                    "Results"
                },
                22.0 * scale,
                if view.failed { RED } else { PINK },
            );

            let header = Rect::from_min_max(at(0.0, 40.0), at(565.0, 169.0));
            sheared(&painter, header, RAISED, 22.0 * scale);
            if let Some(map) = view.maps.get(view.selected) {
                let clip = Rect::from_min_max(at(28.0, 45.0), at(530.0, 159.0));
                let header_painter = painter.with_clip_rect(clip);
                text(
                    &header_painter,
                    at(37.0, 55.0),
                    Align2::LEFT_TOP,
                    &map.title,
                    31.0 * scale,
                    TEXT,
                );
                text(
                    &header_painter,
                    at(37.0, 96.0),
                    Align2::LEFT_TOP,
                    &map.artist,
                    18.0 * scale,
                    SECONDARY,
                );
                text(
                    &header_painter,
                    at(37.0, 128.0),
                    Align2::LEFT_TOP,
                    format!("{}  ·  osu!standard  ·  NM", map.version),
                    16.0 * scale,
                    PINK,
                );
            }

            sheared(
                &painter,
                Rect::from_min_max(at(0.0, 177.0), at(565.0, 466.0)),
                SURFACE,
                22.0 * scale,
            );
            text(
                &painter,
                at(37.0, 199.0),
                Align2::LEFT_TOP,
                "TOTAL SCORE",
                14.0 * scale,
                SECONDARY,
            );
            text(
                &painter,
                at(37.0, 223.0),
                Align2::LEFT_TOP,
                format!("{:08}", stats.score),
                58.0 * scale,
                TEXT,
            );
            text(
                &painter,
                at(37.0, 301.0),
                Align2::LEFT_TOP,
                "MAX COMBO",
                14.0 * scale,
                SECONDARY,
            );
            text(
                &painter,
                at(37.0, 320.0),
                Align2::LEFT_TOP,
                format!("{}x", stats.max_combo),
                34.0 * scale,
                TEXT,
            );

            if stats.possible > 0 {
                for (x, name, value) in [
                    (
                        203.,
                        "TICKS",
                        format!(
                            "{} / {}",
                            stats.tick_hits,
                            stats.tick_hits + stats.tick_misses
                        ),
                    ),
                    (
                        322.,
                        "TAILS",
                        format!(
                            "{} / {}",
                            stats.tail_hits,
                            stats.tail_hits + stats.tail_misses
                        ),
                    ),
                    (441., "BONUS", format!("+{}", stats.bonus)),
                ] {
                    text(
                        &painter,
                        at(x, 301.),
                        Align2::LEFT_TOP,
                        name,
                        14. * scale,
                        SECONDARY,
                    );
                    text(
                        &painter,
                        at(x, 326.),
                        Align2::LEFT_TOP,
                        value,
                        21. * scale,
                        TEXT,
                    );
                }
            }
            for (index, (label, value, color)) in [
                ("300", stats.n300, CYAN),
                ("100", stats.n100, LIME),
                ("50", stats.n50, BLUE),
                ("Miss", stats.misses, RED),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 37.0 + index as f32 * 122.0;
                text(
                    &painter,
                    at(x, 387.0),
                    Align2::LEFT_TOP,
                    label,
                    16.0 * scale,
                    color,
                );
                text(
                    &painter,
                    at(x, 412.0),
                    Align2::LEFT_TOP,
                    format!("{value}x"),
                    24.0 * scale,
                    TEXT,
                );
            }

            let center = at(724.0, 252.0);
            let radius = 130.0 * scale;
            painter.circle_filled(center, radius, SURFACE);
            painter.circle_stroke(center, radius, Stroke::new(10.0 * scale, CONTROL));
            arc(
                &painter,
                center,
                radius,
                stats.accuracy() / 100.0,
                Stroke::new(10.0 * scale, CYAN),
            );
            text(
                &painter,
                center - vec2(0.0, 24.0 * scale),
                Align2::CENTER_CENTER,
                "ACCURACY",
                16.0 * scale,
                SECONDARY,
            );
            text(
                &painter,
                center + vec2(0.0, 15.0 * scale),
                Align2::CENTER_CENTER,
                format!("{:.2}%", stats.accuracy()),
                40.0 * scale,
                TEXT,
            );
            if let Some(error) = view.error {
                text(
                    &painter,
                    at(20.0, 472.0),
                    Align2::LEFT_CENTER,
                    error,
                    14.0 * scale,
                    RED,
                );
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritsu_contracts::{Kind, Object};
    #[test]
    fn field_preserves_logical_coordinates_in_wide_and_narrow_windows() {
        for size in [vec2(1280.0, 720.0), vec2(420.0, 720.0), vec2(1024.0, 768.0)] {
            let screen = Rect::from_min_size(egui::Pos2::ZERO, size);
            let area = field(screen);
            assert!(screen.contains_rect(area));
            assert!((area.width() / area.height() - 4.0 / 3.0).abs() < 0.001);
            assert!(point(area, 256.0, 192.0).distance(screen.center()) < 0.001);
        }
    }

    #[test]
    fn screens_render_fixture_in_wide_and_narrow_windows() {
        let map = MapInfo {
            title: "Test map".into(),
            artist: "Ritsu".into(),
            version: "Mixed".into(),
            creator: "Fixture".into(),
            duration_ms: 5000.0,
            count: 3,
            best: 1234,
        };
        let objects = [
            Object {
                pos: [100.0, 100.0],
                start: 1000.0,
                end: 1000.0,
                number: 1,
                combo_index: 0,
                map_colour: None,
                kind: Kind::Circle,
            },
            Object {
                pos: [200.0, 200.0],
                start: 2000.0,
                end: 3000.0,
                number: 2,
                combo_index: 0,
                map_colour: None,
                kind: Kind::Slider {
                    path: [[200.0, 200.0], [300.0, 250.0]].into(),
                    repeats: 2,
                    tick_positions: vec![[250.0, 225.0]],
                },
            },
            Object {
                pos: [256.0, 192.0],
                start: 4000.0,
                end: 5000.0,
                number: 3,
                combo_index: 0,
                map_colour: None,
                kind: Kind::Spinner,
            },
        ];
        let stats = ritsu_contracts::Stats {
            score: 1_234_567,
            ..Default::default()
        };
        for size in [vec2(1280.0, 720.0), vec2(420.0, 720.0)] {
            let ctx = Context::default();
            let mut client = Client::default();
            for (screen, time_ms, tracking, pressed, spinner_progress) in [
                (Screen::Select, 800.0, false, false, 0.0),
                (Screen::Playing, 800.0, false, false, 0.0),
                (Screen::Playing, 2200.0, true, true, 0.0),
                (Screen::Playing, 2800.0, false, false, 0.0),
                (Screen::Playing, 4600.0, false, true, 0.7),
                (Screen::Paused, 4600.0, false, false, 0.7),
                (Screen::Results, 5000.0, false, false, 1.0),
            ] {
                let view = View {
                    screen,
                    settings: &ritsu_contracts::Settings::default(),
                    maps: std::slice::from_ref(&map),
                    selected: 0,
                    library_revision: 1,
                    cover: None,
                    lazer_detected: &[],
                    lazer_linked: None,
                    lazer_busy: false,
                    stats: &stats,
                    replay: false,
                    can_replay: true,
                    error: None,
                    time_ms,
                    first_hit_ms: 2000.0,
                    preempt_ms: 1200.0,
                    radius: 34.0,
                    cursor: [256.0, 192.0],
                    objects: &objects,
                    last_hit: None,
                    timing: &[(1700., -23.)],
                    windows: [49.5, 99.5, 149.5],
                    hits: &[([150.0, 170.0], 300, 2100.0), ([190.0, 200.0], 100, 4400.0)],
                    spinner_progress,
                    spinner_angle: 0.,
                    spinner_rpm: 0.,
                    health: 0.6,
                    failed: false,
                    keys: u8::from(pressed),
                    pressed,
                    tracking,
                };
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                };
                let output = ctx.run(input, |ctx| {
                    assert!(matches!(client.show(ctx, &view), Action::None));
                });
                assert!(!output.shapes.is_empty(), "screen {screen:?} is blank");
                if screen == Screen::Select {
                    let maps: Vec<_> = (0..20_000)
                        .map(|index| MapInfo {
                            title: format!("Fixture map {index}"),
                            ..map.clone()
                        })
                        .collect();
                    let detected = [std::path::PathBuf::from("C:/osu-lazer")];
                    let linked = View {
                        maps: &maps,
                        selected: 19_999,
                        library_revision: 2,
                        lazer_detected: &detected,
                        lazer_linked: Some(detected[0].as_path()),
                        ..view
                    };
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                        ..Default::default()
                    };
                    let output = ctx.run(input, |ctx| {
                        assert!(matches!(client.show(ctx, &linked), Action::None));
                    });
                    assert_eq!(client.search_index.matches.len(), 20_000);
                    assert!(
                        output.shapes.len() < 500,
                        "only viewport rows should be rendered"
                    );
                    let busy = View {
                        lazer_busy: true,
                        ..linked
                    };
                    client.data_source.open();
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                        ..Default::default()
                    };
                    let output = ctx.run(input, |ctx| {
                        assert!(matches!(client.show(ctx, &busy), Action::None));
                    });
                    assert!(!output.shapes.is_empty());
                    client.data_source.open = false;
                }
            }
        }
    }
}
