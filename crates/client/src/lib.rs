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
mod carousel;
pub mod controls;
mod intermission;
mod launch;
mod library;
pub use launch::Response as LaunchResponse;
mod menu;
pub mod performance;
mod preferences;
mod presentation;
mod replay;
mod results;
mod scene;
mod settings;
pub use settings::shortcuts;
mod skin;
pub use skin::select as select_skin;
mod song_select;
mod status;
mod theme;
mod topbar;
pub use theme::{field, game_field};

use egui::{Align2, Color32, Context, Key, Rect, RichText, Sense, Ui, vec2};
use ritsu_contracts::{Action, MapInfo, Screen, View};
use theme::*;

#[derive(Default)]
pub struct Client {
    menu: menu::Menu,
    home: bool,
    search: String,
    search_index: library::SearchIndex,
    data_source: library::DataSourceDialog,
    song: song_select::State,
    themed: bool,
    game: gameplay::Gameplay,
    settings: settings::SettingsPanel,
    heading: scene::LibraryHeading,
}

impl Client {
    #[allow(clippy::too_many_arguments)]
    pub fn launch(
        &mut self,
        ctx: &Context,
        map: &MapInfo,
        settings: &mut ritsu_contracts::Settings,
        offset: &mut i32,
        elapsed: f32,
        enabled: bool,
        cover: Option<&std::path::Path>,
        revision: u64,
        replay: bool,
    ) -> LaunchResponse {
        self.heading.update_cover(ctx, cover, revision);
        launch::show(
            ctx,
            map,
            settings,
            offset,
            elapsed,
            enabled,
            &self.heading,
            &mut self.menu,
            replay,
        )
    }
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
        topbar::preferences(ctx, view.settings, self.settings.local.profile_name());
        self.menu.motion = view.settings.menu_motion;
        self.menu.tips = view.settings.menu_tips;
        self.menu.parallax = view.settings.menu_parallax;
        let blocked = self.settings_open()
            || self.song.modal()
            || self.data_source.open
            || self.menu.confirming_exit();
        let popup = topbar::is_open(ctx);
        let mut next = topbar::show(ctx, current, title, !blocked);
        if self.home {
            let enabled = !self.settings_open()
                && !self.data_source.open
                && !popup
                && !topbar::is_open(ctx)
                && next == Destination::None;
            match self.menu.show(ctx, enabled) {
                menu::Choice::Settings => next = Destination::Settings,
                menu::Choice::Play => next = Destination::Select,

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
    pub fn settings_transition(&mut self, ctx: &Context) {
        self.settings.closing(ctx);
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

        if self.settings_open() {
            underlay(ctx, || {
                // The draft is shared for the duration of this draw only.
                // Drop it before editing so Arc::make_mut can reuse the allocation.
                if view.screen == Screen::Select
                    && !self.home
                    && let Some(draft) = self.settings.preview()
                {
                    self.screen(
                        ctx,
                        &View {
                            settings: &draft,
                            ..*view
                        },
                    );
                } else {
                    self.screen(ctx, view);
                }
            });
            return self.settings_layer(ctx, view, view.screen == Screen::Select);
        }
        let action = self.screen(ctx, view);
        if !self.settings_open() {
            self.settings.closing(ctx);
        }
        action
    }

    pub fn settings_layer(&mut self, ctx: &Context, view: &View<'_>, manage: bool) -> Action {
        self.settings.can_manage = manage && !view.lazer_busy;
        self.settings.local.manage = manage && !view.lazer_busy;
        self.settings.local.busy = self.settings.status.active.is_some()
            || self.settings.status.exporting
            || self.settings.status.comparing;
        self.settings.local.linked = view.lazer_linked.is_some();
        self.settings.status.replay_available = view.can_replay;
        self.settings.status.map_available = view.maps.get(view.selected).is_some();
        if !self.game.skin.active {
            self.settings.skin.clear();
        } else if self.settings.skin != self.game.skin.name {
            self.settings.skin.clone_from(&self.game.skin.name);
        }
        if self.data_source.open {
            underlay(ctx, || {
                self.settings.show(ctx, view.settings);
            });
            let mut action = Action::None;
            self.data_source.show(ctx, view, &mut action);
            return action;
        }
        let action = self.settings.show(ctx, view.settings);
        if std::mem::take(&mut self.settings.manage) {
            self.data_source.open();
        }
        action
    }

    fn screen(&mut self, ctx: &Context, view: &View<'_>) -> Action {
        let mut action = Action::None;
        match view.screen {
            Screen::Select => {
                self.game.reset();
                self.browse(ctx, view, &mut action);
            }
            Screen::Playing | Screen::Paused => {
                if view.screen == Screen::Playing && !view.replay {
                    ctx.set_cursor_icon(egui::CursorIcon::None);
                }
                self.game
                    .draw_transition(ctx, &view.gameplay(), view.failure_progress);
                if view.failure_progress.is_some_and(|t| t < 1.) {
                    ctx.request_repaint();
                    return Action::None;
                }
                if view.replay {
                    replay::show(ctx, view, &mut action);
                } else if view.screen == Screen::Paused
                    && intermission::show(ctx, view, &mut action)
                    && !self.settings_open()
                {
                    self.open_settings(view.settings);
                }
            }
            Screen::Results => {
                self.game.reset();
                self.heading
                    .update_cover(ctx, view.cover, view.library_revision);
                results::show(ctx, view, &mut action, &mut self.heading);
            }
        }
        action
    }
}
/// Keep clocks, viewport, layout and resource uploads live while routing all
/// pointer, text, wheel and keyboard input exclusively to the overlay.
pub fn underlay<T>(ctx: &Context, draw: impl FnOnce() -> T) -> T {
    let empty = ctx.input(|i| {
        egui::InputState::default().begin_pass(
            egui::RawInput {
                screen_rect: Some(i.screen_rect()),
                time: Some(i.time),
                focused: true,
                predicted_dt: i.predicted_dt,
                ..Default::default()
            },
            true,
            i.pixels_per_point(),
            &Default::default(),
        )
    });
    let saved = ctx.input_mut(|input| std::mem::replace(input, empty));
    let value = draw();
    ctx.input_mut(|input| *input = saved);
    value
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
            "Refresh or manage the linked folder in Settings → Library.",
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
            catalogue: Default::default(),
            source: String::new(),
            difficulty: None,
            favorite: false,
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
                    retries: 0,
                    failure_progress: None,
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
                    replay_speed: 1.,
                    replay_duration_ms: 5000.,
                    mods: 0,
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
                    break_progress: 0.,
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
