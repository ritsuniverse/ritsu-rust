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

mod arrange;
mod background;
mod bench;
mod catalogue;
pub use background::PreparedBackground;
mod faces;
mod footer;
pub mod fragments;
mod gameplay;
mod guide;
pub mod hud_edit;
pub mod layout;
pub mod workshop;
pub use gameplay::{FALL, Gameplay, GameplayState, Skip, SliderMetrics, SliderReserve};
pub use settings::skin::{SkinTurn, next_skin};
pub use skin::look;
pub use skin::{
    Component, ComponentData, ComponentEdits, LinkedSkin, Provider, SkinArchive, SkinOptions,
    SkinReport, skin_name,
};
mod carousel;
mod chips;
mod cues;
pub use cues::moved;
pub use ritsu_framework::ui::controls;
mod intermission;
pub mod native_play;
pub use intermission::pause_menu;
mod launch;
mod library;
pub use launch::{Launch, Response as LaunchResponse};
pub use library::SavedSearches;

/// Description of the requested global Song Select order.
#[derive(Clone, PartialEq, Eq)]
pub struct Browse {
    pub text: String,
    pub sort: usize,
    pub manual: bool,
    pub complete: bool,
}
pub struct LivePage {
    pub source: Vec<usize>,
    pub ranks: Vec<usize>,
    pub sets: usize,
    pub rows: usize,
    pub scroll: bool,
}
/// Each match is a candidate. The normal matcher still applies all filters.
pub trait CatalogueSearch: Send + Sync {
    fn rows(&self) -> usize;
    fn candidates(&self, text: &str) -> Option<Vec<usize>>;
}
mod commands;
pub mod finder;
pub mod map_panel;
mod menu;
mod mods;
pub mod performance;
mod preferences;
mod profile;
mod quick;
pub use preferences::choose_profile_image;
mod presentation;
mod replay;
pub use replay::Playback;
pub mod results;
mod scene;
mod score_details;
mod settings;
mod shelf;
mod skill_card;
pub use settings::{shortcuts, source_state, stable_skins};
pub use shelf::Cover;
pub mod editor;
mod skin;
mod snap;
pub use skin::select as select_skin;
mod media;
mod mode_select;
mod notices;
mod queue;
mod ranked;
mod song_select;
mod sorting;
mod stand_in;
mod status;
mod theme;
mod topbar;
pub use topbar::zone;
mod volume;
pub use guide::{Around, News};
pub use media::{Transport, Volume};
mod live_visuals;
mod visuals;
pub use live_visuals::VisualPatch;
pub use menu::{BARS, MenuMotion, MenuUpdate};
pub use theme::{field, game_field};
pub use topbar::open_profiles;
pub use volume::{Turn, VolumePanel, Volumes};

use egui::{Align2, Color32, Context, Key, Rect, RichText, Sense, Ui, vec2};
use ritsu_contracts::{Action, MapInfo, QueueAction, Screen, View};
use ritsu_framework::ui::kit;
use theme::*;

#[derive(Default)]
pub struct Client {
    pub(crate) mode: mode_select::ModeSelect,
    catalogue: catalogue::Panel,
    ranked: ranked::Ranked,
    page: profile::Page,
    menu: menu::Menu,
    home: bool,
    last_play: Option<ritsu_contracts::home::LastPlay>,
    empty_library: bool,
    search: String,
    shelf: shelf::Shelf,
    result_collections: results::Picker,
    results: results::State,
    search_index: library::SearchIndex,
    presets: Vec<ritsu_contracts::presets::Preset>,
    mods: mods::Screen,
    preset_status: Option<String>,
    data_source: library::DataSourceDialog,
    clients: library::ClientDialog,
    media: media::Media,
    notices: notices::Notices,
    watch: cues::Watch,
    queue: queue::State,
    song: song_select::State,
    about: song_select::About,
    run: std::sync::Arc<ritsu_contracts::run::Run>,
    live: ritsu_contracts::run::Live,
    skip: Option<Skip>,
    back: Option<gameplay::extras::Back>,
    /// Of the last finished play of this difficulty.
    clicks: Option<ritsu_contracts::run::Clicks>,
    review: Option<std::sync::Arc<ritsu_contracts::run::Review>>,
    scores: score_details::State,
    /// The skill card, while it is open.
    skills: Option<ritsu_contracts::profiles::skills::SkillCard>,
    themed: bool,
    game: gameplay::Gameplay,
    settings: settings::SettingsPanel,
    /// By a screen of the Interface Workshop.
    asked: Option<Action>,
    heading: scene::LibraryHeading,
    guide: guide::Guide,
    /// Chosen in the search, to do with the next frame.
    found: Option<finder::Do>,
    /// Asked by the bar of a workshop, which closes first.
    errand: Option<Errand>,
    /// To do with the next frame, once it is closed.
    next: Option<Errand>,
}

/// Where the bar leads from a workshop.
pub struct Errand {
    to: topbar::Destination,
    action: Action,
}
impl Errand {
    /// The other workshop, which knows how to follow this one.
    pub(crate) fn interface(&self) -> bool {
        self.to == topbar::Destination::InterfaceEditor
    }
}

/// What the wheel changes without Alt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wheel {
    /// The volume chosen on the meters.
    Volume,
    /// The master, over the music button.
    Master,
}
/// What the last frame asked for, if anything: nothing scrolls under the pointer.
pub fn wheel_sets_volume(ctx: &Context) -> Option<Wheel> {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<(u64, Wheel)>(wheel_id()))
        .filter(|(seen, _)| seen + 1 >= pass)
        .map(|(_, wheel)| wheel)
}
/// For this frame.
pub fn let_wheel_set_volume(ctx: &Context, wheel: Wheel) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(wheel_id(), (pass, wheel)));
}
/// Asked for earlier in this frame.
fn wheel_now(ctx: &Context) -> Option<Wheel> {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<(u64, Wheel)>(wheel_id()))
        .filter(|(seen, _)| *seen == pass)
        .map(|(_, wheel)| wheel)
}
fn wheel_id() -> egui::Id {
    egui::Id::new("ritsu-menu-wheel")
}

impl Client {
    pub fn select_ruleset(
        &mut self,
        mode: ritsu_contracts::profiles::Ruleset,
        mods: u32,
        options: &'static [(u32, &'static str)],
    ) {
        if self.mode.ruleset != mode {
            // The Library stays on the screen, with the beatmaps of this mode.
            self.home &= self.shelf.open() || self.profile_open();
            self.song.changed_mode();
            self.close_score_details();
            self.close_skills();
        }
        self.mode.ruleset = mode;
        self.mode.mods = mods;
        self.mode.rate = ritsu_contracts::mods::native_rate(mods);
        self.mode.options = options;
    }
    /// When it is not the usual one of the mods. After `select_ruleset`.
    pub fn set_mode_rate(&mut self, rate: f64) {
        self.mode.rate = rate;
    }
    /// Its name in the mod screen, which lists nothing that it cannot name.
    pub fn mod_name(code: &str) -> &'static str {
        mods::name(code)
    }
    pub fn choosing_mods(&self) -> bool {
        self.song.mods_open
    }
    /// The choice of mods whose numbers the mod screen waits for.
    pub fn mods_asked(&self) -> Option<&ritsu_contracts::picked::Picked> {
        self.mods.asked().filter(|_| self.song.mods_shown())
    }
    /// What was worked out for `mods_asked`.
    pub fn set_mods_insight(
        &mut self,
        insight: Option<std::sync::Arc<ritsu_contracts::song_select::Insight>>,
    ) {
        self.mods.answer(insight);
    }
    /// What the screens around the play say about it.
    pub fn set_run(&mut self, run: ritsu_contracts::run::Run) {
        self.run = std::sync::Arc::new(run);
    }
    pub fn set_live(&mut self, live: ritsu_contracts::run::Live) {
        self.live = live;
    }
    pub fn set_clicks(&mut self, clicks: Option<ritsu_contracts::run::Clicks>) {
        self.clicks = clicks;
    }
    /// What can be passed now, in front of the play.
    pub fn set_skip(&mut self, skip: Option<Skip>) {
        self.skip = skip;
    }
    /// The recorded play of the results, once it was looked at.
    pub fn set_review(&mut self, review: Option<std::sync::Arc<ritsu_contracts::run::Review>>) {
        self.review = review;
    }
    pub fn result_pp(&self) -> Option<f64> {
        self.scores.report.as_ref()?.pp
    }
    /// The main menu, or Song Select. For captures.
    pub fn show_home(&mut self, home: bool) {
        self.home = home;
    }
    pub fn is_home(&self) -> bool {
        self.home
    }
    pub fn player_name(&self) -> String {
        self.settings.host.local.profile_name().into()
    }
    /// Song Select, with its mods in front.
    pub fn open_mods(&mut self) {
        self.home = false;
        self.song.open_mods();
    }
    pub fn reveal_map(&mut self) {
        self.home = false;
        self.search.clear();
        self.search_index.show_all();
        self.close_queue();
        self.close_library();
        self.close_profile();
        self.data_source.open = false;
        self.song = Default::default();
        self.close_score_details();
        self.close_skills();
    }
    pub fn home(&mut self) {
        self.home = true;
        self.close_profile();
        self.close_library();
    }
    /// With the buttons out, not the logo alone.
    pub fn open_menu(&mut self) {
        self.home();
        self.menu.open();
    }
    /// What the main menu offers besides its buttons.
    pub fn set_home(&mut self, last: Option<ritsu_contracts::home::LastPlay>, empty: bool) {
        self.last_play = last;
        self.empty_library = empty;
    }
    fn browse(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) {
        use topbar::Destination;
        self.run_found(ctx, view, action);
        if self.profile_open() {
            self.profile_page(ctx, view, action);
            return;
        }
        if self.library_open() {
            self.library(ctx, view, action);
            return;
        }
        let current = if self.home {
            Destination::Home
        } else {
            Destination::Select
        };
        let blocked = self.settings_open()
            || self.song.modal()
            || self.data_source.open
            || self.menu.confirming_exit();
        let popup = topbar::is_open(ctx);
        let covered = self.settings_open() || self.data_source.open;
        topbar::tuck(ctx, self.menu.alone() && !covered);
        self.observe_error(view.error);
        self.observe_music(view);
        let mut bar_action = Action::None;
        let mut next = self.top_bar(ctx, view, current, !blocked, &mut bar_action);
        if self.home {
            let enabled = !self.settings_open()
                && !self.data_source.open
                && !popup
                && !topbar::is_open(ctx)
                && next == Destination::None;
            // Over the music button, the bar already asked for the master.
            if enabled && wheel_now(ctx).is_none() && !self.over_queue(ctx) {
                let_wheel_set_volume(ctx, Wheel::Volume);
            }
            // A name is being typed in the queue.
            let enabled = enabled && !(self.queue.open && ctx.wants_keyboard_input());
            let playing = view.maps.get(view.selected);
            let choice = self.menu.show(
                ctx,
                enabled,
                &menu::Home {
                    settings: view.settings,
                    maps: view.maps,
                    revision: view.library_revision as u32,
                    last: self.last_play.as_ref().filter(|p| p.row < view.maps.len()),
                    queue: &self.queue.items,
                    empty: self.empty_library,
                    song: playing.map_or(("", ""), |m| (&m.title, &m.artist)),
                    beat: self.media.beat,
                    levels: &self.media.levels.0,
                    downloads: self.catalogue.downloads(),
                },
            );
            match choice {
                menu::Choice::None => {}
                menu::Choice::Settings => next = Destination::Settings,
                menu::Choice::Play => next = Destination::Select,
                menu::Choice::Library => next = Destination::Collections,
                menu::Choice::Catalogue => next = Destination::Catalogue,
                menu::Choice::Link => self.data_source.open(),
                menu::Choice::ShowQueue => next = Destination::Queue,
                // The panel says what is missing when nothing can be played.
                menu::Choice::PlayQueue if self.queue.items.iter().flatten().next().is_none() => {
                    next = Destination::Queue
                }
                menu::Choice::PlayQueue => {
                    self.home = false;
                    *action = Action::Queue(QueueAction::Start)
                }
                menu::Choice::ClearQueue => *action = Action::Queue(QueueAction::Clear),
                menu::Choice::Continue(what) => *action = Action::Continue(what),
                menu::Choice::Editor => *action = Action::BeatmapEditor,
                menu::Choice::Mapperatorinator => *action = Action::Mapperatorinator,
                menu::Choice::SkinWorkshop => next = Destination::Workshop,
                menu::Choice::InterfaceWorkshop => next = Destination::InterfaceEditor,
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
            let typing = std::mem::take(&mut self.song.typing);
            if !blocked
                && !popup
                && !typing
                && !topbar::is_open(ctx)
                && !ctx.wants_keyboard_input()
                && !ctx.memory(|m| m.any_popup_open())
                && !kit::Menu::is_open(ctx)
                && !kit::Select::is_open(ctx)
                && ctx.input(|i| i.key_pressed(Key::Escape))
            {
                next = Destination::Home;
            }
            if popup || topbar::is_open(ctx) {
                underlay(ctx, || self.selection(ctx, view, action));
            } else {
                self.selection(ctx, view, action);
            }
        }
        if !matches!(bar_action, Action::None) {
            *action = bar_action;
        }
        self.go(next, view, action);
    }

    /// The bar over a workshop. What leaves the workshop is not done yet.
    fn workshop_top(
        &mut self,
        ctx: &Context,
        view: &View<'_>,
        current: topbar::Destination,
        enabled: bool,
    ) -> (Action, Option<Errand>) {
        use topbar::Destination;
        let mut action = Action::None;
        self.observe_music(view);
        let to = self.top_bar(ctx, view, current, enabled, &mut action);
        let now = ctx.input(|i| i.time);
        self.notices.update(now, false, topbar::shows_notices(ctx));
        self.toasts(ctx, topbar::unit(ctx.screen_rect()), false);
        if let Some(wait) = self.notices.pause(now) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f32(wait.min(1.)));
        }
        let leaves = match to {
            Destination::None => matches!(action, Action::Local(_) | Action::PlayRow(_)),
            _ => to != current,
        };
        if leaves {
            (Action::None, Some(Errand { to, action }))
        } else {
            (action, None)
        }
    }
    /// The bar over the Skin Workshop, which is drawn before it.
    pub fn workshop_bar(&mut self, ctx: &Context, view: &View<'_>, enabled: bool) -> Action {
        let (action, errand) = self.workshop_top(ctx, view, topbar::Destination::Workshop, enabled);
        match errand {
            // They open over it.
            Some(errand) if errand.to == topbar::Destination::Settings => {
                self.open_settings(view.settings);
            }
            errand => self.errand = errand,
        }
        action
    }
    /// What the workshop has to close for.
    pub fn take_errand(&mut self) -> Option<Errand> {
        self.errand.take()
    }
    /// The workshop is closed.
    pub fn arrive(&mut self, errand: Errand) {
        self.next = Some(errand);
    }
    /// Opens the music player of the bar.
    pub fn show_music(ctx: &Context) {
        topbar::open(ctx, topbar::Popup::Music);
    }
    /// Something of the bar is over the screen.
    pub fn bar_open(ctx: &Context) -> bool {
        topbar::is_open(ctx)
    }
    /// The same skin as the one in use, without reading it again.
    pub fn skin_twin(&self, source: Option<&std::path::Path>) -> Option<Gameplay> {
        self.game.is_of(source).then(|| self.game.twin())
    }

    /// Opens what the bar or the menu asks for.
    fn go(&mut self, next: topbar::Destination, view: &View<'_>, action: &mut Action) {
        use topbar::Destination;
        match next {
            Destination::Ranked => self.open_ranked(),
            Destination::Queue => self.open_queue(),
            Destination::Collections if self.collections_open() => {}
            Destination::Collections if self.home || self.library_open() => self.open_library(),
            // From Song Select, on its beatmap.
            Destination::Collections => self.open_library_at(view.selected),
            // The same button leaves it.
            Destination::Catalogue if self.catalogue_open() => self.leave_catalogue(),
            Destination::Catalogue => self.open_catalogue(),
            Destination::Profiles => self.open_profile(None),
            Destination::NewProfile => self.create_profile(),
            Destination::Palette => *action = Action::Palette,
            Destination::Home => self.open_menu(),
            Destination::Select => {
                self.home = false;
                self.close_library();
            }
            Destination::Mode(mode) => {
                self.home &= self.library_open() || self.profile_open();
                *action = Action::ChooseMode(mode);
            }
            Destination::Settings => self.open_settings(view.settings),
            Destination::Workshop if view.lazer_busy => {}
            Destination::Workshop => *action = Action::Workshop,
            Destination::InterfaceEditor => self.open_interface_workshop(view.settings),
            Destination::None => {}
        }
    }
    pub fn install_visuals(&mut self, visuals: Gameplay) {
        self.game = visuals;
    }
    /// Another skin, while the background and what is played stay.
    pub fn change_visuals(&mut self, visuals: Gameplay) {
        self.game.change(visuals);
    }
    /// The settings wait for a key: it is not a command.
    pub fn keys_open(&self) -> bool {
        self.settings.keys_open()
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
    pub fn first_run_setup(&mut self, current: &ritsu_contracts::Settings) {
        self.open_settings(current);
        self.settings.begin_setup(true);
    }

    pub fn open_settings(&mut self, current: &ritsu_contracts::Settings) {
        // The workshop shows screens that would open it over itself.
        if !self.settings.trying() {
            self.settings.open(current);
        }
    }

    /// Frames over the screen that is shown, to change it in place.
    pub fn edit_screen(
        &mut self,
        current: &ritsu_contracts::Settings,
        slot: Option<ritsu_contracts::interface::Slot>,
    ) {
        if !self.settings_open() && !self.settings.trying() {
            self.settings.open(current);
            self.settings.open_edit(slot);
        }
    }
    /// Every screen from one place, over the one that is shown.
    pub fn open_interface_workshop(&mut self, current: &ritsu_contracts::Settings) {
        if !self.settings_open() && !self.settings.trying() {
            self.settings.open(current);
            self.settings.open_interface();
        }
    }
    /// The screen of the player, if something of it can be edited.
    fn seen(&self, view: &View<'_>) -> Option<settings::Seen> {
        use settings::Seen;
        Some(match view.screen {
            Screen::Select if self.profile_open() => Seen::Profile,
            Screen::Select if self.catalogue_open() => Seen::Get,
            Screen::Select if self.library_open() => Seen::Library,
            Screen::Select if self.home => Seen::Home,
            Screen::Select if self.song.mods_shown() => Seen::Mods,
            Screen::Select => Seen::Select,
            Screen::Results => Seen::Results,
            Screen::Paused => Seen::Play,
            Screen::Playing => return view.replay.then_some(Seen::Play),
        })
    }

    /// The shortcut and the right click that edit the screen.
    fn edit_entries(&mut self, ctx: &Context, view: &View<'_>) {
        const MENU: &str = "edit-menu";
        let id = egui::Id::new(MENU);
        let parts = arrange::parts(ctx);
        let Some(seen) = self.seen(view) else { return };
        let busy = kit::Select::is_open(ctx)
            || topbar::is_open(ctx)
            || self.data_source.open
            || self.menu.confirming_exit()
            || self.queue.open
            || self.scores.open.is_some()
            || ctx.wants_keyboard_input()
            || view.failed && view.screen == Screen::Paused;
        if !busy
            && !kit::Menu::is_open(ctx)
            && shortcuts::consume(ctx, shortcuts::Command::EditInterface)
        {
            return self.edit_screen(view.settings, None);
        }
        let asked = ctx.input(|i| {
            i.pointer
                .secondary_clicked()
                .then(|| i.pointer.interact_pos())
        });
        let taken = ctx.interaction_snapshot(|s| s.clicked.is_some());
        if let Some(at) = asked.flatten().filter(|_| !busy && !taken)
            && !kit::Menu::is_open(ctx)
        {
            let part = parts.iter().rev();
            let mut part = part.filter(|p| p.shown && p.rect.contains(at));
            let slot = part.next().map(|part| part.slot);
            ctx.data_mut(|d| d.insert_temp(id, slot));
            kit::Menu::open(ctx, id, at);
        }
        if !kit::Menu::is_open(ctx) {
            return;
        }
        let screen = ctx.screen_rect();
        let place = egui::UiBuilder::new().layer_id(egui::LayerId::background());
        let ui = Ui::new(ctx.clone(), id, place.max_rect(screen));
        type Chosen = Option<ritsu_contracts::interface::Slot>;
        let slot = ctx.data(|d| d.get_temp::<Chosen>(id)).flatten();
        use ritsu_framework::ui::drawing;
        let name = slot.map(settings::part_name).unwrap_or_default();
        let part = ritsu_lang::fill("edit.customise", &[("name", &name)]);
        let whole = if seen == settings::Seen::Play {
            ritsu_lang::tr("edit.hud")
        } else {
            ritsu_lang::tr("edit.this_screen")
        };
        let mut entries = vec![];
        if slot.is_some() {
            entries.push(kit::Entry::new(&part, drawing::GEAR));
        }
        entries.push(kit::Entry::new(whole, drawing::LAYOUT));
        let Some(row) = kit::Menu::show(&ui, id, topbar::unit(screen), &entries) else {
            return;
        };
        self.edit_screen(view.settings, slot.filter(|_| row == 0));
    }

    pub fn profile_gpu(&self) -> bool {
        self.settings.host.gpu
    }
    pub fn trial_ready(&mut self, ready: bool) {
        self.settings.host.trial_ready = ready;
    }
    pub fn take_trial_restart(&mut self) -> bool {
        std::mem::take(&mut self.settings.host.restart_trial)
    }
    pub fn precalc_status(&mut self) -> &mut ritsu_contracts::PrecalcStatus {
        &mut self.settings.host.precalc
    }
    pub fn profiler_status(&mut self) -> &mut ritsu_contracts::ProfileStatus {
        &mut self.settings.host.status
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
    /// `more` is a folder of skins to offer besides these.
    pub fn set_skin_choices(
        &mut self,
        skins: Vec<ritsu_contracts::SkinChoice>,
        more: Option<std::path::PathBuf>,
    ) {
        self.settings.host.skins = skins;
        self.settings.host.more_skins = more;
    }
    /// The folders of the beatmaps.
    pub fn manage_sources(&mut self) {
        self.data_source.open();
    }
    pub fn set_clients(&mut self, state: ritsu_contracts::clients::State) {
        self.clients.state = state;
    }
    pub fn import_clients(&mut self) {
        self.settings.host.clients = true;
    }
    pub fn settings_open(&self) -> bool {
        self.settings.is_open()
    }

    pub fn show(&mut self, ctx: &Context, view: &View<'_>) -> Action {
        let next = if view.screen == Screen::Select && !self.settings_open() {
            self.next.take()
        } else {
            None
        };
        let next = next.map(|errand| {
            let mut action = errand.action;
            self.go(errand.to, view, &mut action);
            action
        });
        let mut action = self.show_screen(ctx, view);
        if let Some(next) = next.filter(|next| !matches!(next, Action::None)) {
            action = next;
        }
        self.corner(ctx, view, &mut action);
        if matches!(action, Action::None)
            && view.screen == Screen::Select
            && let Some(request) = self.next_download(view.lazer_busy)
        {
            action = Action::Catalogue(request);
        }
        self.hear(ctx, view, &action);
        action
    }

    /// The passing cards, above everything else.
    fn corner(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) {
        let now = ctx.input(|i| i.time);
        let playing = matches!(view.screen, Screen::Playing | Screen::Paused);
        let list = topbar::shows_notices(ctx);
        self.notices.offset_is(view.settings.offset_ms);
        self.notices.update(now, playing, list);
        if playing {
            return;
        }
        let free = view.screen == Screen::Select
            && !self.settings_open()
            && !self.profile_open()
            && !self.data_source.open
            && !self.song.modal()
            && !self.menu.confirming_exit()
            && self.scores.open.is_none()
            && self.skills.is_none()
            && !view.lazer_busy;
        if let Some(follow) = self.toasts(ctx, topbar::unit(ctx.screen_rect()), free) {
            let mut next = topbar::Destination::None;
            self.follow_notice(view, follow, action, &mut next);
            if next != topbar::Destination::None {
                self.go(next, view, action);
            }
        }
        if let Some(wait) = self.notices.pause(now) {
            ctx.request_repaint_after(std::time::Duration::from_secs_f32(wait.min(1.)));
        }
    }

    fn show_screen(&mut self, ctx: &Context, view: &View<'_>) -> Action {
        follow(ctx, view.settings);
        self.heading.reset_stats();
        if !self.themed {
            configure(ctx);
            self.themed = true;
        }

        if view.screen == Screen::Results && self.result_collections.open && !self.settings_open() {
            underlay(ctx, || self.screen(ctx, view));
            return self
                .result_collections
                .show(ctx, view, &self.search_index.named);
        }
        if view.screen != Screen::Results {
            self.result_collections = Default::default();
            // The replay of this play comes back to the same place.
            if !self.run.again {
                self.results = Default::default();
            }
        }
        if view.screen == Screen::Select && self.scores.open.is_some() {
            underlay(ctx, || self.screen(ctx, view));
            return self.show_score_details(ctx, view);
        }
        if view.screen == Screen::Select && self.skills.is_some() {
            underlay(ctx, || self.screen(ctx, view));
            return self.skill_window(ctx);
        }
        if self.settings.interface_open() {
            return self.interface_workshop(ctx, view);
        }
        if self.settings.host.clients && !self.settings_open() {
            self.open_settings(view.settings);
        }
        if self.settings_open() {
            let arranging = self.settings.arranging();
            if arranging {
                arrange::watch(ctx);
            }
            underlay(ctx, || {
                // What is being changed shows at once.
                let select = view.screen == Screen::Select;
                if (select || arranging) && self.settings.previews() {
                    let now = self.settings.lend();
                    self.screen(
                        ctx,
                        &View {
                            settings: &now,
                            ..*view
                        },
                    );
                    self.settings.give_back(now);
                } else {
                    self.screen(ctx, view);
                }
            });
            if arranging {
                self.settings.arranged(arrange::parts(ctx));
            }
            return self.settings_layer(ctx, view, view.screen == Screen::Select);
        }
        if ctx.input(|i| i.pointer.secondary_clicked()) {
            arrange::watch(ctx);
        }
        let action = self.screen(ctx, view);
        if !self.settings_open() {
            self.edit_entries(ctx, view);
        }
        if !self.settings_open() {
            self.settings.closing(ctx);
        }
        action
    }

    /// The screen it shows is drawn first, then what is around it.
    fn interface_workshop(&mut self, ctx: &Context, view: &View<'_>) -> Action {
        let window = ctx.screen_rect();
        let behind = self.seen(view);
        let (scene, settings) = self.settings.scene(ctx, behind, view.settings);
        let parts = self.stand_in(ctx, view, &settings, &scene);
        self.settings.scene_drawn(parts);
        debug_assert_eq!(window, ctx.screen_rect());
        let mut action = if topbar::is_open(ctx) {
            underlay(ctx, || self.settings_layer(ctx, view, true))
        } else {
            self.settings_layer(ctx, view, true)
        };
        if let Some(errand) = self.settings.take_errand() {
            self.arrive(errand);
        } else if self.settings.interface_open()
            && let Some(free) = self.settings.under_bar(ctx)
        {
            let current = topbar::Destination::InterfaceEditor;
            let (asked, errand) = self.workshop_top(ctx, view, current, free);
            if let Some(errand) = errand {
                self.settings.leave_for(errand);
            }
            if matches!(action, Action::None) {
                self.settings.hear_bar(&asked);
                action = asked;
            }
        }
        match action {
            Action::None => self.asked.take().unwrap_or(Action::None),
            action => action,
        }
    }

    pub fn settings_layer(&mut self, ctx: &Context, view: &View<'_>, manage: bool) -> Action {
        follow(ctx, view.settings);
        self.settings.host.can_manage = manage && !view.lazer_busy;
        self.settings.host.local.manage = manage && !view.lazer_busy;
        self.settings.host.local.busy = self.settings.host.status.active.is_some()
            || self.settings.host.status.exporting
            || self.settings.host.status.comparing;
        self.settings.host.local.linked = view.lazer_linked.is_some();
        let launching = std::mem::take(&mut self.settings.launching);
        self.settings.host.can_workshop = !launching && view.screen == Screen::Select;
        self.settings.host.behind = Some(if launching {
            settings::Seen::Launch
        } else {
            self.seen(view).unwrap_or(settings::Seen::Play)
        });
        self.settings.host.status.replay_available = view.can_replay;
        self.settings.host.status.map_available = view.maps.get(view.selected).is_some();
        if !self.game.skin.active {
            self.settings.host.skin.clear();
        } else if self.settings.host.skin != self.game.skin.name {
            self.settings.host.skin.clone_from(&self.game.skin.name);
        }
        if let Some(action) = self.settings.show_setup(ctx, view, &self.clients) {
            return action;
        }
        let import = std::mem::take(&mut self.settings.host.clients);
        if import || self.clients.open || self.data_source.open {
            underlay(ctx, || {
                self.settings.show(ctx, view.settings, view.error);
            });
            if import || self.clients.open {
                return self.clients.show(ctx, view);
            }
            let mut action = Action::None;
            self.data_source.show(ctx, view, &mut action);
            return action;
        }
        let action = self.settings.show(ctx, view.settings, view.error);
        if let Some(to) = self.settings.host.go.take() {
            self.show_behind(to);
        }
        if std::mem::take(&mut self.settings.host.forget_guides) {
            self.forget_guides();
        }
        if std::mem::take(&mut self.settings.host.local.setup_requested) {
            self.settings.begin_setup(false);
        }
        if std::mem::take(&mut self.settings.host.manage) {
            self.data_source.open();
        }
        action
    }

    /// The screen under the settings, without what was open over it.
    fn show_behind(&mut self, to: settings::Seen) {
        use settings::Seen;
        self.close_profile();
        self.close_library();
        self.close_queue();
        self.song.changed_screen();
        match to {
            Seen::Home => self.open_menu(),
            Seen::Select => self.home = false,
            Seen::Mods => {
                self.home = false;
                self.song.open_mods();
            }
            Seen::Library => self.open_library(),
            Seen::Get => self.open_catalogue(),
            Seen::Profile => self.open_profile(None),
            Seen::Play | Seen::Pause | Seen::Launch | Seen::Results => {}
        }
    }

    fn screen(&mut self, ctx: &Context, view: &View<'_>) -> Action {
        let action = self.screen_parts(ctx, view);
        arrange::restack(ctx, &view.settings.interface);
        self.settle(ctx, view);
        action
    }

    fn settle(&self, ctx: &Context, view: &View<'_>) {
        let place = self.seen(view).filter(|place| {
            !matches!(place, settings::Seen::Play | settings::Seen::Mods)
                && !self.settings.interface_open()
        });
        if let Some(place) = place {
            use settings::Seen;
            // The overlays of osu!lazer rise from below. The parts of Song
            // Select move by themselves.
            let from = match place {
                Seen::Library | Seen::Get | Seen::Profile => From::Below,
                Seen::Select | Seen::Launch => From::Nowhere,
                _ => From::Near,
            };
            arrive(ctx, place as u8, from);
        }
    }

    fn screen_parts(&mut self, ctx: &Context, view: &View<'_>) -> Action {
        let mut action = Action::None;
        match view.screen {
            Screen::Select => {
                self.game.reset();
                let tab = !self.home
                    && !self.settings_open()
                    && !self.data_source.open
                    && !self.song.modal()
                    && !self.library_open()
                    && !self.profile_open()
                    && !topbar::is_open(ctx)
                    && !ctx.wants_keyboard_input()
                    && !kit::Menu::is_open(ctx)
                    && !kit::Select::is_open(ctx)
                    && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Tab));
                if tab {
                    self.toggle_queue();
                }
                let asked = self.queue_panel(ctx, view);
                self.browse(ctx, view, &mut action);
                if !matches!(asked, Action::None) {
                    action = asked;
                }
                if matches!(action, Action::Play | Action::PlayRow(_)) {
                    self.close_queue();
                }
                // egui also moved the keyboard to a control on Tab.
                if tab && let Some(id) = ctx.memory(|m| m.focused()) {
                    ctx.memory_mut(|m| m.surrender_focus(id));
                }
            }
            Screen::Playing | Screen::Paused => {
                if !self.settings_open()
                    && (view.screen == Screen::Paused
                        || !view.settings.disable_gameplay_volume_wheel)
                {
                    let_wheel_set_volume(ctx, Wheel::Volume);
                }
                if view.screen == Screen::Playing && !view.replay {
                    ctx.set_cursor_icon(egui::CursorIcon::None);
                }
                let map = view
                    .maps
                    .get(view.selected)
                    .and_then(|map| map.difficulty.as_ref());
                self.game.set_bpm(map.map_or(120., |map| map.bpm));
                self.game.extras = Some(gameplay::extras::Extras {
                    run: self.run.clone(),
                    live: self.live,
                    covered: view.screen == Screen::Paused
                        && !view.replay
                        && !self.settings.arranging(),
                    back: self.back.take(),
                    skip: self.skip.filter(|_| view.screen == Screen::Playing),
                });
                self.game
                    .draw_transition(ctx, &view.gameplay(), view.failure_progress);
                if view.failure_progress.is_some_and(|t| t < 1.) {
                    ctx.request_repaint();
                    return Action::None;
                }
                if view.replay {
                    replay::show(ctx, view, &mut action);
                } else if view.screen == Screen::Paused
                    && !self.settings.arranging()
                    && self.pause_screen(ctx, view, &mut action)
                    && !self.settings_open()
                {
                    self.open_settings(view.settings);
                }
            }
            Screen::Results => {
                self.game.reset();
                self.heading
                    .update_cover(ctx, view.cover, view.library_revision);
                let report = self
                    .scores
                    .report
                    .as_ref()
                    .filter(|_| !view.replay && !view.failed);
                let best = report.is_some_and(|report| report.best);
                self.watch.results(ctx, results::grade(view), best);
                self.results_screen(ctx, view, &mut action);
            }
        }
        action
    }
}
/// The scene is in Background. Draw passive overlays in one ordered list
/// above it, below the Foreground settings drawer and its popups. Within
/// the same order egui drains unregistered painters *after* regular Areas.
pub fn screen_overlay(ctx: &Context) -> egui::Painter {
    ctx.layer_painter(egui::LayerId::new(
        egui::Order::Middle,
        egui::Id::new("screen-overlay"),
    ))
}

/// A whole screen. Unlike the panels of egui, it follows the window that a
/// workshop makes up for it.
pub(crate) fn page<T>(ctx: &Context, draw: impl FnOnce(&mut Ui) -> T) -> egui::InnerResponse<T> {
    stand_still(ctx);
    let screen = ctx.screen_rect();
    let place = egui::UiBuilder::new()
        .layer_id(egui::LayerId::background())
        .max_rect(screen);
    let id = egui::Id::new((ctx.viewport_id(), "central_panel"));
    let mut ui = Ui::new(ctx.clone(), id, place);
    ui.set_clip_rect(screen);
    ui.expand_to_include_rect(screen);
    let inner = draw(&mut ui);
    egui::InnerResponse::new(inner, ui.response())
}

fn stand_still(ctx: &Context) {
    let layer = egui::LayerId::background();
    ctx.set_transform_layer(layer, egui::emath::TSTransform::IDENTITY);
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum From {
    /// It only comes out of the dark.
    Nowhere,
    Below,
    /// From a little closer.
    Near,
}

/// Another screen comes in. The bar stays where it is, and nothing moves during
/// a play. Call it once it is drawn.
pub(crate) fn arrive(ctx: &Context, place: u8, from: From) {
    use ritsu_framework::ui::motion;
    let layer = egui::LayerId::background();
    let travel = if from == From::Below { 0.8 } else { 0.5 };
    let id = egui::Id::new("screen-come");
    let mut come = motion::come(ctx, id, place, 0., 0.3, travel);
    if come == motion::Come::DONE {
        return stand_still(ctx);
    }
    // Past its place, it would show what is around it.
    come.left = come.left.max(0.);
    let screen = ctx.screen_rect();
    ctx.set_transform_layer(
        layer,
        match from {
            From::Nowhere => egui::emath::TSTransform::IDENTITY,
            From::Below => come.slide(vec2(0., 0.4 * screen.height())),
            From::Near => come.zoom(1.06, screen.center()),
        },
    );
    let veil = theme::BACKGROUND.gamma_multiply(0.85 * (1. - come.shown));
    ctx.layer_painter(layer).rect_filled(screen, 0., veil);
}

/// The clock and the window go on, without a pointer or a key.
pub(crate) fn without_input(ctx: &Context) -> egui::InputState {
    ctx.input(|i| {
        let mut empty = egui::InputState::default().begin_pass(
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
        );
        // A new clock counts from the start of the game.
        (empty.unstable_dt, empty.stable_dt) = (i.unstable_dt, i.stable_dt);
        empty
    })
}

/// Keep clocks, viewport, layout and resource uploads live while routing all
/// pointer, text, wheel and keyboard input exclusively to the overlay.
pub fn underlay<T>(ctx: &Context, draw: impl FnOnce() -> T) -> T {
    let empty = without_input(ctx);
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
            RichText::new(ritsu_lang::tr("source.reading"))
                .size(28.0)
                .strong(),
        );
        ui.spinner();
        return;
    }
    if view.lazer_linked.is_some() {
        ui.label(
            RichText::new(ritsu_lang::tr("classic.none"))
                .size(28.0)
                .strong(),
        );
        ui.colored_label(SECONDARY, ritsu_lang::tr("source.refresh_hint"));
        return;
    }
    ui.label(
        RichText::new(ritsu_lang::tr("classic.none"))
            .size(28.0)
            .strong(),
    );
    ui.colored_label(SECONDARY, ritsu_lang::tr("source.empty_hint"));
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

impl Client {
    pub fn set_presets(
        &mut self,
        list: Vec<ritsu_contracts::presets::Preset>,
        message: Option<String>,
    ) {
        self.presets = list;
        // In the player's language when the mod screen asked for it.
        self.preset_status = self.mods.done.take().or(message);
    }
    pub fn preset_message(&mut self, message: String) {
        self.mods.done = None;
        self.preset_status = Some(ritsu_lang::said(&message));
    }
}

pub fn editor_audio_source() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Audio", &["mp3", "ogg", "wav", "flac"])
        .pick_file()
}
pub fn editor_export_destination() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Beatmap", &["osz"])
        .set_file_name("beatmap.osz")
        .save_file()
}
pub fn ruleset_replay_source() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .set_title(ritsu_lang::tr("replay.pick"))
        .add_filter("Replay", &["osr", "orr"])
        .pick_file()
}

pub fn replay_destination() -> Option<std::path::PathBuf> {
    let mut path = rfd::FileDialog::new()
        .set_title(ritsu_lang::tr("replay.save"))
        .add_filter("osu! replay", &["osr"])
        .add_filter("Optimised Ritsu Replay", &["orr"])
        .set_file_name("replay")
        .save_file()?;
    if path.extension().is_none() {
        path.set_extension("osr");
    }
    Some(path)
}

/// What applies to every screen, once a frame before drawing.
fn follow(ctx: &Context, settings: &ritsu_contracts::Settings) {
    // Until a screen that is still coming in says otherwise.
    stand_still(ctx);
    ritsu_framework::ui::motion::set_reduced(ctx, settings.reduce_motion);
    use ritsu_contracts::interface::Motion;
    use ritsu_framework::ui::motion::Level;
    let level = match settings.motion {
        Motion::Light => Level::Light,
        Motion::Normal => Level::Usual,
        Motion::Lively => Level::Lively,
    };
    ritsu_framework::ui::motion::set_level(ctx, level);
    let screen = ctx.screen_rect();
    ritsu_framework::ui::set_reading(ritsu_framework::ui::Reading {
        larger: settings.larger_text,
        clearer: settings.clearer_text,
        unit: ritsu_framework::ui::Grid::new(screen).unit,
    });
    ritsu_framework::ui::prefer_chinese(ctx, settings.language == "zh");
    ritsu_lang::set(&settings.language);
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
            let expected = screen.center() + vec2(0., 8. * area.width() / 512.);
            assert!(point(area, 256.0, 192.0).distance(expected) < 0.001);
        }
    }

    #[test]
    fn the_interface_follows_the_language_of_the_profile() {
        let ctx = Context::default();
        let mut settings = ritsu_contracts::Settings::default();
        ritsu_lang::with("en", || {
            for (code, play) in [("fr", "jouer"), ("gone", "play"), ("en", "play")] {
                settings.language = code.into();
                follow(&ctx, &settings);
                assert_eq!(ritsu_lang::tr("menu.play"), play, "{code}");
            }
        });
    }

    #[test]
    fn symbols_of_the_older_screens_exist_in_their_font() {
        let ctx = Context::default();
        let _ = ctx.run(Default::default(), |_| {});
        let font = egui::FontId::proportional(14.);
        let missing: String = "★☆♥♡⬆⬇➡⏷⏵↗≈…—–−•›‹∞"
            .chars()
            .filter(|c| !ctx.fonts(|f| f.has_glyph(&font, *c)))
            .collect();
        assert_eq!(missing, "");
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
                index: 0,
                combo_start: 0.,
                decoy: None,
                flick: None,
                pos: [100.0, 100.0],
                start: 1000.0,
                end: 1000.0,
                number: 1,
                combo_index: 0,
                map_colour: None,
                marks: Default::default(),
                kind: Kind::Circle,
            },
            Object {
                index: 0,
                combo_start: 0.,
                decoy: None,
                flick: None,
                pos: [200.0, 200.0],
                start: 2000.0,
                end: 3000.0,
                number: 2,
                combo_index: 0,
                map_colour: None,
                marks: Default::default(),
                kind: Kind::Slider {
                    path: [[200.0, 200.0], [300.0, 250.0]].into(),
                    repeats: 2,
                    tick_positions: vec![[250.0, 225.0]],
                },
            },
            Object {
                index: 0,
                combo_start: 0.,
                decoy: None,
                flick: None,
                pos: [256.0, 192.0],
                start: 4000.0,
                end: 5000.0,
                number: 3,
                combo_index: 0,
                map_colour: None,
                marks: Default::default(),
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
                    sources: &[],
                    stats: &stats,
                    replay: false,
                    can_replay: true,
                    review: &Default::default(),
                    replay_speed: 1.,
                    replay_duration_ms: 5000.,
                    mods: 0,
                    score_multiplier: 1.,
                    config: &ritsu_contracts::advanced::NONE,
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
                    leaving: &[],
                    beat: None,
                    presses: [0; 4],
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

#[cfg(test)]
mod covered_tests {
    use super::*;

    #[test]
    fn what_plays_under_a_guide_keeps_its_speed() {
        let ctx = Context::default();
        for frame in 0..4 {
            let input = egui::RawInput {
                // The game has been open for a while.
                time: Some(300. + f64::from(frame) * 0.004),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                ctx.request_repaint();
                let real = ctx.input(|i| i.stable_dt);
                let under = underlay(ctx, || ctx.input(|i| i.stable_dt));
                assert_eq!(under, real);
            });
        }
    }
}
