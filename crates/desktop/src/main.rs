#![cfg_attr(
    all(windows, not(debug_assertions), not(test)),
    windows_subsystem = "windows"
)]

mod analysis;
mod audition;
mod bank;
mod benchmark;
mod break_skip;
mod catalogue;
mod catch;
mod catch_maps;
mod catch_scores;
mod clients;
mod collections;
mod commands;
mod comparison;
mod difficulty;
mod discover;
mod favorites;
mod files;
mod guard;
mod hidden;
mod intro;
mod launch_check;
mod launch_flow;
mod lazer;
mod library;
mod live;
mod loading;
mod mania_maps;
mod mania_playback;
mod mania_scores;
mod mania_ui;
mod mode_browser;
mod mode_cache;
mod mode_index;
mod mode_launch;
mod monitor;
mod native_hub;
mod native_maps;
mod osr;
mod playback;
mod preferences;
mod presets;
mod profiler;
mod profiles;
mod queue;
mod ranked;
mod replay_codec;
mod sessions;
mod settings;
mod skin_switch;
mod smoke;
mod sound_mods;
mod sources;
mod taiko;
mod taiko_engine;
mod taiko_maps;
mod taiko_scores;
mod trace;
mod updates;
mod volume;
mod workshop;
use egui::{Context, Event, Key, PointerButton};
use library::*;
use ritsu_core::*;
use ritsu_framework::Audio;
use std::path::PathBuf;

mod editor;
mod editor_flow;
mod home;
mod page;
mod play_check;
mod profile_check;
mod recent;
mod run;
mod score_transfer;
mod skip_check;
mod songs;
mod speedrun;
mod twitch;
struct App {
    modes: mode_browser::Browser,
    /// Plays since the last advice on the offset, negative while it is too soon.
    unadvised: i32,
    /// Asked while the library was being read, and done once it is.
    waiting: Option<Action>,
    page: page::State,
    /// How the profile in use is played.
    sheet: ritsu_contracts::profiles::page::Sheet,
    /// Its last play has just failed.
    over: bool,
    speedrun: speedrun::State,
    twitch: twitch::State,
    commands: commands::Palette,
    sessions: sessions::Dialog,
    analysis: Option<analysis::Panel>,
    /// Asked for on its screen.
    simulated: Option<ritsu_contracts::simulation::Change>,
    volume: volume::Volume,
    home: home::Home,
    recent_revision: Option<u64>,
    songs: songs::Songs,
    editor: Option<editor::Editor>,
    playtest: Option<Box<editor_flow::Playtest>>,
    practice: Option<native_hub::Hub<taiko::Game, 4>>,
    catch: Option<native_hub::Hub<catch::Game, 6>>,
    mania: Option<mania_ui::Hub>,
    update_requested: bool,
    native_folder: Option<PathBuf>,
    /// The other folders of the beatmaps.
    sources: Vec<ritsu_contracts::Source>,
    /// The last one was just added.
    announce_sources: bool,
    files: files::Transfers,
    sound_mods: sound_mods::Mix,
    review: ReplayReview,
    catalogue: catalogue::Worker,
    discover: discover::Worker,
    ranked: ranked::Worker,
    queue: queue::Store,
    transfer: Option<std::thread::JoinHandle<Result<String, String>>>,
    launch: Option<launch_flow::Launch>,
    failure: Option<std::time::Instant>,
    retries: u32,
    track: run::Track,
    entered: Option<std::time::Instant>,
    resuming: Option<std::time::Instant>,
    ratings: difficulty::Ratings,
    preview: audition::Preview,
    collections: collections::Store,
    clients: clients::Clients,
    searches_readonly: bool,
    hidden: hidden::State,
    favorites: favorites::Favorites,
    config: ritsu_contracts::profiles::PlayConfig,
    presets: Vec<ritsu_contracts::presets::Preset>,
    filter_revision: u32,
    ratings_dirty: Option<std::time::Instant>,
    workshop: Option<workshop::Session>,
    skins_ready: bool,
    skins: skin_switch::Switch,
    /// Skins of an osu!stable installation found on this computer.
    stable_skins: Option<PathBuf>,
    skin_source: Option<PathBuf>,
    comparison: comparison::Comparison,
    monitor: monitor::Monitor,
    profiler: profiler::Profiler,
    settings: Settings,
    bank: bank::Bank,
    synthetic: bool,
    trial: bool,
    #[cfg(windows)]
    trial_setup: bool,
    // Display-only path. Never pass it to the real lazer reader.
    trial_link: Option<PathBuf>,
    trial_building: bool,
    sounds_dirty: bool,
    ui: ritsu_client::Client,
    lib: Library,
    link: lazer::Link,
    selected: usize,
    screen: Screen,
    chart: Option<std::sync::Arc<Chart>>,
    loader: loading::Loader,
    game: Game,
    frames: Vec<Frame>,
    debounce: live::KeyDebounce,
    /// Plays in place of the player, for the captures.
    bot: Option<Vec<Frame>>,
    playback: Option<(usize, u64)>,
    replay_speed: f64,
    pause_held_since: Option<std::time::Instant>,
    replay_options: Option<Settings>,
    /// Changed during a pause, not written yet.
    unsaved: bool,
    /// The skin the HUD was taken from, and the name of its changes.
    worn: Option<(Option<PathBuf>, String)>,
    /// The scores of the play, once they are shown again.
    board: ritsu_contracts::run::Board,
    normal_speed: Option<f64>,
    guides: guides::Guides,
    error: Option<String>,
}
/// Which skin failed, then why.
fn skin_error(path: Option<&std::path::Path>, reason: &str) -> String {
    let name = |p: Option<&std::path::Path>| {
        if let Some(p) = p.filter(|p| ritsu_client::LinkedSkin::is(p)) {
            return ritsu_client::skin_name(p);
        }
        let name = p.and_then(|p| p.file_name()).unwrap_or_default();
        name.to_string_lossy().into_owned()
    };
    if path.is_some_and(|p| matches!(p.try_exists(), Ok(false))) {
        let folder = name(path.and_then(|p| p.parent()));
        return format!("{} is no longer in {folder}.", name(path));
    }
    format!("{} was not loaded. {reason}", name(path))
}

/// What of the client is drawn.
#[derive(Clone, Copy, PartialEq)]
enum Layer {
    Screen,
    /// The settings, over something else.
    Settings,
    /// The bar over the workshop, and whether it reacts.
    Bar(bool),
    /// The calculator, instead of the screen.
    Simulation,
}

impl App {
    fn new(dir: PathBuf, folder: Option<PathBuf>) -> Result<Self, String> {
        Self::open(dir, folder, None)
    }
    /// `shared` is the library of the profile that was in use.
    fn open(
        dir: PathBuf,
        folder: Option<PathBuf>,
        shared: Option<lazer::Shared>,
    ) -> Result<Self, String> {
        preferences::check_directory(&dir)?;
        let demo = demo(&dir)?;
        let mut lib = Library::new(dir);
        lib.scan(&demo)?;
        let restore = folder.is_none();
        let folder = folder.or_else(|| {
            std::fs::read_to_string(lib.dir.join("folder.txt"))
                .ok()
                .map(PathBuf::from)
        });
        let native_folder = folder.clone();
        let mut error = folder.and_then(|path| lib.scan_folder(&path).unwrap_or_else(Some));
        let mut ui = ritsu_client::Client::default();
        let mut skin_source = None;
        let config = lib.dir.join("skin.txt");
        if config.exists() {
            match std::fs::read_to_string(config) {
                Ok(s) if !s.trim().is_empty() => {
                    skin_source = Some(PathBuf::from(s.trim()));
                }
                Err(e) => error = Some(format!("Cannot read skin preference. {e}")),
                _ => {}
            }
        }
        match workshop::saved_visuals(&lib.dir, skin_source.as_deref()) {
            Ok(visuals) => ui.install_visuals(visuals),
            Err(e) => {
                error = Some(format!("Using original graphics. {e}"));
                if let Err(e) = ui.set_skin(skin_source.as_deref()) {
                    let lost = skin_source.take();
                    error = Some(format!(
                        "{} Using Argon until you choose another skin.",
                        skin_error(lost.as_deref(), &e)
                    ));
                }
            }
        }
        let sources = sources::waiting(&sources::read(&lib.dir));
        let mut link = lazer::Link::default();
        let mut selected = 0;
        link.detected = lazer::detect();
        if restore {
            if let Ok(value) = std::fs::read_to_string(lib.dir.join("lazer.txt")) {
                if !value.trim().is_empty() {
                    let root = PathBuf::from(value.trim());
                    link.root = Some(root.clone());
                    let shared = shared.filter(|shared| shared.is_of(&root));
                    let ready =
                        shared.is_some_and(|it| link.adopt(&mut lib, &mut selected, &it).is_ok());
                    if !ready {
                        link.spawn(lib.dir.clone(), root, true);
                    }
                }
            }
        }
        let settings = settings::load(&lib.dir).unwrap_or_else(|e| {
            error = Some(format!("Settings reset for this session: {e}"));
            Settings::default()
        });
        ui.restore_map_order(settings.map_order);
        Ok(Self {
            queue: Default::default(),
            catalogue: Default::default(),
            discover: Default::default(),
            ranked: Default::default(),
            transfer: None,
            workshop: None,
            skins_ready: false,
            skins: Default::default(),
            stable_skins: ritsu_client::stable_skins(),
            skin_source,
            comparison: Default::default(),
            monitor: monitor::Monitor::default(),
            profiler: profiler::Profiler::new(settings.vsync),
            settings,
            bank: bank::Bank::default(),
            link,
            synthetic: false,
            trial: false,
            #[cfg(windows)]
            trial_setup: false,
            trial_link: None,
            trial_building: false,
            sounds_dirty: true,
            ui,
            lib,
            selected,
            screen: Screen::Select,
            chart: None,
            loader: Default::default(),
            launch: None,
            failure: None,
            retries: 0,
            track: Default::default(),
            entered: None,
            resuming: None,
            ratings: Default::default(),
            mania: None,
            practice: None,
            modes: Default::default(),
            commands: Default::default(),
            unadvised: 0,
            waiting: None,
            page: Default::default(),
            sheet: Default::default(),
            over: false,
            speedrun: Default::default(),
            twitch: Default::default(),
            sessions: Default::default(),
            analysis: None,
            simulated: None,
            volume: Default::default(),
            home: Default::default(),
            recent_revision: None,
            songs: Default::default(),
            editor: None,
            playtest: None,
            catch: None,
            update_requested: false,
            native_folder,
            sources,
            announce_sources: false,
            preview: Default::default(),
            collections: Default::default(),
            clients: Default::default(),
            searches_readonly: false,
            hidden: Default::default(),
            favorites: Default::default(),
            config: ritsu_contracts::advanced::NONE.clone(),
            presets: Vec::new(),
            filter_revision: 0,
            ratings_dirty: None,
            game: Game::default(),
            frames: vec![],
            debounce: live::KeyDebounce::default(),
            bot: None,
            playback: None,
            files: Default::default(),
            sound_mods: Default::default(),
            review: Default::default(),
            replay_speed: 1.,
            pause_held_since: None,
            replay_options: None,
            unsaved: false,
            worn: None,
            board: Default::default(),
            guides: Default::default(),
            normal_speed: None,
            error,
        })
    }
    fn command(&mut self, action: Action, audio: &mut Audio) -> Result<(), String> {
        if self.trial
            && self.trial_building
            && matches!(&action, Action::LinkLazer(_) | Action::UnlinkLazer)
        {
            return Ok(());
        }
        #[cfg(windows)]
        if self.trial && self.trial_setup && self.trial_link.is_none() {
            if let Action::LinkLazer(path) = &action {
                self.trial_link = Some(path.clone());
                self.trial_building = true;
                return Ok(());
            }
        }
        if self.trial
            && matches!(
                &action,
                Action::Play
                    | Action::PlayRow(_)
                    | Action::Simulate
                    | Action::Folder(_)
                    | Action::LinkLazer(_)
                    | Action::UnlinkLazer
                    | Action::RefreshLazer
                    | Action::AddSource(_)
                    | Action::RemoveSource(_)
                    | Action::Client(
                        ritsu_contracts::clients::Ask::Settings(_)
                            | ritsu_contracts::clients::Ask::Collections(_)
                    )
                    | Action::Queue(
                        ritsu_contracts::QueueAction::Start | ritsu_contracts::QueueAction::Play(_)
                    )
            )
        {
            self.ui.warn(ritsu_lang::tr("set.trial_reset.limit").into());
            return Ok(());
        }
        if self.link.busy()
            && !matches!(
                action,
                Action::Catalogue(_)
                    | Action::Profile(_)
                    | Action::Skin(_)
                    | Action::Settings(_)
                    | Action::Client(_)
                    | Action::Twitch(_)
                    | Action::Local(_)
                    | Action::Bar(_)
                    | Action::ProfileLook(_)
                    | Action::SongSelect(_)
                    | Action::PlayerProfile
                    | Action::Speedrun
                    | Action::Page(_)
                    | Action::None
            )
        {
            return Ok(());
        }
        if self.link.busy() && page::needs_library(&action) {
            self.ui.notify(ritsu_lang::tr("prof.wait").into());
            self.waiting = Some(action);
            return Ok(());
        }
        if matches!(
            action,
            Action::Folder(_)
                | Action::LinkLazer(_)
                | Action::RefreshLazer
                | Action::UnlinkLazer
                | Action::AddSource(_)
                | Action::Skin(_)
                | Action::BeatmapEditor
                | Action::Mapperatorinator
                | Action::Workshop
        ) || matches!(action, Action::Select(i) if i != self.selected)
        {
            self.loader.invalidate();
        }
        if matches!(
            action,
            Action::Pause | Action::Back | Action::Retry | Action::Play | Action::Replay
        ) {
            self.pause_held_since = None;
        }
        match action {
            Action::Collection(edit) => {
                let result = self.collections.edit(
                    self.modes.projection.as_ref().unwrap_or(&self.lib),
                    self.browser_revision(),
                    edit,
                );
                if self.screen == Screen::Results {
                    self.ui.results_edit_error(result.err());
                } else {
                    self.ui.collection_result(result);
                }
            }
            Action::Client(ask) => self.client_command(ask, audio)?,
            Action::Queue(cmd) => {
                if let Err(message) = self.queue_command(cmd, audio) {
                    self.ui.queue_message(message);
                }
            }
            Action::Bar(bar) => {
                let mut settings = self.settings.clone();
                settings.bar = bar;
                match settings::save(&self.lib.dir, &self.settings, &settings) {
                    Ok(()) => self.settings = settings,
                    Err(e) => self.ui.warn(e),
                }
            }
            Action::SongSelect(look) => {
                let mut settings = self.settings.clone();
                settings.song_select = look;
                match settings::save(&self.lib.dir, &self.settings, &settings) {
                    Ok(()) => self.settings = settings,
                    Err(e) => self.ui.warn(e),
                }
            }
            Action::ShowConverted(shown) => {
                let mut settings = self.settings.clone();
                settings.show_converted = shown;
                match settings::save(&self.lib.dir, &self.settings, &settings) {
                    Ok(()) => self.settings = settings,
                    Err(e) => self.ui.warn(e),
                }
            }
            Action::Simulate => self.simulate(),
            Action::HideDifficulty => {
                let message = self.change_hidden(true)?;
                self.ui.notify(message);
            }
            Action::Palette => self.open_palette(),
            Action::PlayRow(row) => {
                self.command(Action::Select(row), audio)?;
                self.command(Action::Play, audio)?;
            }
            Action::ReplayReview(cmd) => self.review_replay(audio, cmd)?,
            Action::ExportReplay(which) => {
                if let Err(e) = self.export_osr(which) {
                    self.ui.warn(e)
                }
            }
            Action::OpenReplay(path) => self.files.enqueue(path),
            Action::QueueScore(index) | Action::RevealScore(index) => {
                let play = self
                    .ui
                    .command_book()
                    .plays
                    .get(index)
                    .ok_or("Unknown local score")?;
                let row = self.score_map(play)?;
                if matches!(action, Action::QueueScore(_)) {
                    self.queue_command(ritsu_contracts::QueueAction::AddMany(vec![row]), audio)?;
                } else {
                    self.command(Action::Select(row), audio)?;
                    self.ui.reveal_difficulty(row);
                }
            }
            Action::NativeReplay(mode, id, filename, what) => {
                self.native_replay(mode, &id, &filename, what, audio)?
            }
            Action::ReplayScore(index) => {
                self.replay_score(index, audio)?;
            }
            Action::ShowScore(index) => self.show_score(index, audio)?,
            Action::SimulateScore(index) => self.simulate_score(index)?,
            Action::Favorite(i) => {
                self.favorites.toggle(&mut self.lib, i)?;
                self.filter_revision = self.filter_revision.wrapping_add(1);
            }
            Action::Preset(edit) => self.edit_preset(edit),
            Action::Mods(bits) => {
                return self.command(
                    Action::ApplyMods(ritsu_contracts::profiles::PlayConfig::standard(bits)),
                    audio,
                )
            }
            Action::ApplyMods(config) => {
                config.validate()?;
                self.loader.invalidate();
                self.config = config;
                self.filter_revision = self.filter_revision.wrapping_add(1);
                self.keep_rules();
            }
            Action::Twitch(cmd) => self.twitch_command(cmd, audio)?,
            Action::Local(cmd) => {
                let silent = matches!(cmd, LocalAction::Switch(_)) && self.ui.profile_open();
                match self.local_action(cmd, audio) {
                    // The page itself shows who is in use.
                    Ok(_) if silent => {}
                    Ok(status) | Err(status) => self.ui.settings_message(status),
                }
            }
            Action::ImportOsz(path) => self.import_osz(path),
            Action::Catalogue(req) => self.catalogue_request(req),
            Action::PlayerProfile | Action::Speedrun => {
                if self.screen != Screen::Select || self.launch.is_some() {
                    return Ok(());
                }
                if matches!(action, Action::Speedrun) {
                    self.ui.open_speedrun();
                } else {
                    self.open_player(None);
                }
            }
            Action::Page(ask) => {
                if let Err(e) = self.page_ask(ask, audio) {
                    self.ui.warn(e);
                }
            }
            Action::ProfileLook(look) => {
                let mut settings = self.settings.clone();
                settings.profile = look;
                match settings::save(&self.lib.dir, &self.settings, &settings) {
                    Ok(()) => self.settings = settings,
                    Err(e) => self.ui.warn(e),
                }
            }
            Action::Profile(cmd) => self.profile_command(cmd),
            Action::Precalc(action) => {
                self.ratings.action(action, &self.lib.dir)?;
                if action == ritsu_contracts::PrecalcAction::Clear {
                    mode_cache::clear(&self.lib.dir)?;
                    self.ui
                        .settings_message("Local rating cache cleared".into());
                }
            }
            Action::Settings(s) => {
                let persist = || settings::save(&self.lib.dir, &self.settings, &s);
                if let Err(e) = persist() {
                    self.error = Some(e);
                    return Ok(());
                }
                settings::apply(&s, audio);
                self.monitor.reset_mode();
                self.settings = s;
                self.debounce = live::KeyDebounce::default();
                self.error = None;
            }
            Action::LinkLazer(path) => {
                self.error = None;
                self.link.start(self.lib.dir.clone(), path);
            }
            Action::AddSource(path) => self.add_source(path, audio)?,
            Action::RemoveSource(path) => self.remove_source(&path)?,
            Action::RefreshLazer if self.link.root.is_none() && !self.sources.is_empty() => {
                self.error = None;
                self.lib.keep_sources(&[], &mut self.selected);
                self.link.revision += 1;
            }
            Action::RefreshLazer => {
                self.error = None;
                self.link.start(
                    self.lib.dir.clone(),
                    self.link.root.clone().ok_or("Link a folder first")?,
                );
            }
            Action::UnlinkLazer => {
                self.link.disconnect(&mut self.lib, &mut self.selected)?;
                self.skins_ready = false;
                self.error = None;
                self.next_main_source()?;
            }
            Action::Select(i) => {
                self.lib.select_cover(i)?;
                self.selected = i;
                self.error = None
            }
            Action::Folder(path) => {
                if self.link.root.is_some() {
                    return Err("Disconnect lazer before opening a local folder.".into());
                }
                self.native_folder = Some(path.clone());
                self.error = self.lib.scan_folder(&path)?;
                self.link.revision += 1;
                self.selected = 0;
                atomic(
                    &self.lib.dir.join("folder.txt"),
                    path.to_string_lossy().as_bytes(),
                )?;
            }
            Action::CheckUpdates => self.update_requested = true,
            Action::RenameSkin(_) | Action::PinSkin | Action::RemoveSkin => {
                if let Some(source) = self.skin_source.as_deref() {
                    if let Err(e) = workshop::edit_label(&self.lib.dir, source, &action) {
                        self.ui.settings_message(e);
                        return Ok(());
                    }
                    self.skins_ready = false;
                    if matches!(action, Action::RemoveSkin) {
                        self.command(Action::Skin(None), audio)?;
                    }
                    self.ui.settings_message("Skin library updated".into());
                }
            }
            Action::ExportSkin(dest) => {
                if let (None, Some(source)) = (&self.transfer, self.skin_source.clone()) {
                    self.transfer = Some(std::thread::spawn(move || {
                        ritsu_client::fragments::export_source(&source, &dest)
                    }));
                    self.ui.settings_message("Exporting skin…".into());
                } else {
                    self.ui
                        .settings_message("Select a skin and wait for any active transfer".into());
                }
            }
            Action::Skin(path) if self.in_play() => self.skin_in_play(path),
            Action::Skin(path) => {
                self.skins_ready = false;
                let visuals = match workshop::saved_visuals(&self.lib.dir, path.as_deref()) {
                    Ok(visuals) => visuals,
                    Err(e) => {
                        let message = skin_error(path.as_deref(), &e);
                        if !self.ui.settings_open() {
                            return Err(message);
                        }
                        // The page says it, and the current skin stays.
                        self.ui.settings_message(message);
                        return Ok(());
                    }
                };
                if let Some(p) = path.as_deref() {
                    workshop::edit_label(&self.lib.dir, p, &Action::Skin(None))?;
                }
                workshop::select_skin(&self.lib.dir, path.as_deref())?;
                self.skin_source = path;
                self.ui.install_visuals(visuals);
                self.ui.note("Skin changed".into());
                self.sounds_dirty = true;
                self.error = None
            }
            Action::BeatmapEditor => {
                if self.screen == Screen::Select && self.launch.is_none() {
                    self.preview.stop();
                    audio.stop();
                    self.editor = Some(editor::Editor::open(&self.lib.dir));
                }
            }
            Action::Mapperatorinator => {
                self.command(Action::BeatmapEditor, audio)?;
                if let Some(editor) = &mut self.editor {
                    editor.open_mapper();
                }
            }
            Action::Continue(what) => self.continue_play(what, audio)?,
            Action::Workshop => {
                self.workshop = Some(workshop::Session::open(self)?);
                self.error = None;
            }
            Action::ChooseMode(mode) => self.switch_mode(mode)?,
            Action::ModeMod(bit) => self.toggle_mode_mod(bit)?,
            Action::ModeMods(bits, rate) => self.set_mode_config(bits, rate)?,
            Action::ModeAdvanced => self.mode_action(Action::ModeAdvanced, audio)?,
            Action::Catch => {
                self.catch = native_hub::Hub::new(self);
            }
            Action::ManiaPractice => self.start_mania(),
            Action::TaikoPractice => {
                if let Err(message) = self.start_taiko(audio) {
                    self.ui.warn(message);
                }
            }
            Action::Play => {
                if !self.synthetic {
                    self.switch_for_play(audio)?;
                }
                self.keep_rules();
                self.ui.clear_result_report();
                self.retries = 0;
                if !self.synthetic {
                    self.launch = Some(launch_flow::Launch::new(self)?);
                    self.warn_silence();
                }
                self.start(audio, false)?;
            }
            Action::Retry if self.over => return self.command(Action::Back, audio),
            Action::Retry => {
                self.count_run();
                self.ui.clear_result_report();
                if self.failure.take().is_some() {
                    audio.stop();
                }
                audio.end_jingle();
                self.resuming = None;
                self.retries = self.retries.saturating_add(1);
                self.start(audio, false)?;
            }
            Action::ReplayStep(forward) => self.step_replay(audio, forward)?,
            Action::ReplayOptions(options) => {
                if self.playback.is_some() {
                    self.replay_options = Some(options);
                }
            }
            Action::ReplaySeek(ms) => self.seek_replay(audio, ms)?,
            Action::ReplaySpeed(rate) => self.speed_replay(audio, rate)?,
            Action::Replay => {
                let recording = self.recording().cloned().ok_or("No replay available")?;
                self.watch(audio, recording)?;
            }
            Action::WatchFrom(ms) => self.watch_from(audio, ms)?,
            Action::Quick(settings) => {
                self.settings = settings;
                self.unsaved = true;
                // Fullscreen and devices cannot change from there.
                audio.set_levels((&self.settings).into());
            }
            Action::Resume if self.game.health.failed && self.playback.is_none() => return Ok(()),
            Action::Resume => {
                self.game.invalidate_objects();
                self.track.resume(self.game.input.ms);
                if self.loader.armed {
                    self.loader.intro.resume(std::time::Instant::now());
                } else {
                    audio.resume();
                    audio.set_gameplay_input(!self.synthetic && self.playback.is_none());
                }
                self.screen = Screen::Playing
            }
            Action::Pause => {
                self.game.invalidate_objects();
                self.loader.intro.pause(std::time::Instant::now());
                audio.pause();
                self.screen = Screen::Paused;
                self.debounce = live::KeyDebounce::default();
                if self.playback.is_none() && !self.loader.armed {
                    self.record(Frame {
                        ms: live::time(
                            &self.settings,
                            audio.position_ms(),
                            self.chart.as_ref().unwrap(),
                            self.replay_speed,
                        )
                        .max(self.game.input.ms),
                        keys: 0,
                        ..self.game.input
                    });
                    self.track.pause();
                }
                if self.playback.is_none() {
                    self.tell_run();
                }
            }
            Action::Back => {
                self.count_run();
                self.note_attempt();
                let advance = self.screen == Screen::Results
                    && (self.playback.is_none() || self.track.again())
                    && self.launch.is_none();
                self.failure = None;
                self.launch = None;
                self.resuming = None;
                self.entered = None;
                self.settings.map_offset_ms = 0;
                if self.loader.pending() {
                    self.loader.invalidate();
                }
                self.loader.reset_clock();
                audio.stop();
                audio.end_jingle();
                self.screen = Screen::Select;
                self.replay_options = None;
                self.playback = None;
                self.chart = None;
                self.game.clear_objects();
                self.frames.clear();
                if advance {
                    self.advance_queue(audio)?;
                }
            }
            Action::None => {}
        }
        Ok(())
    }
    /// Where the pointer puts the cursor of the game.
    fn pointed(&self, ctx: &Context) -> [f32; 2] {
        ctx.input(|i| i.pointer.latest_pos())
            .map_or(self.game.input.pos, |pos| {
                let field = ritsu_client::game_field(ctx.screen_rect(), &self.settings);
                live::convert([pos.x, pos.y], field, self.settings.sensitivity)
            })
    }
    /// Hides the scores of the play, or shows them as before.
    fn flip_board(&mut self) {
        use ritsu_contracts::run::Board;
        let board = &mut self.settings.play.board;
        if *board == Board::Hidden {
            *board = self.board;
        } else {
            self.board = std::mem::replace(board, Board::Hidden);
        }
        self.unsaved = true;
    }
    /// Notes are waiting: the player first takes the cursor back.
    fn wanted_back(&self) -> bool {
        let ms = self.game.input.ms;
        let Some(chart) = &self.chart else {
            return false;
        };
        let first = chart.objects.first().map_or(0., |o| o.start);
        let rests = |&(from, to): &(f64, f64)| from < ms && ms < to - 1000.;
        self.bot.is_none() && ms >= first && !chart.drain.breaks().iter().any(rests)
    }
    fn record(&mut self, f: Frame) {
        live::record(
            &mut self.game,
            &mut self.frames,
            self.chart.as_ref().unwrap(),
            f,
        )
    }
    fn raw_events(
        &mut self,
        events: Vec<ritsu_framework::GameplayInput>,
        rect: egui::Rect,
        now: f64,
    ) {
        live::raw(
            &mut self.game,
            &mut self.frames,
            self.chart.as_ref().unwrap(),
            &self.settings,
            &mut self.debounce,
            events,
            rect,
            now,
        )
    }
    fn advance_replay(&mut self, now: f64) {
        let (index, _) = self.playback.as_mut().unwrap();
        let c = self.chart.as_ref().unwrap();
        while let Some(&f) = self.frames.get(*index) {
            if f.ms > now {
                break;
            }
            self.game.step(c, f);
            *index += 1;
        }
        self.game.step(
            c,
            Frame {
                ms: now,
                ..self.game.input
            },
        );
    }
    fn advance(&mut self, ctx: &Context, audio: &mut Audio) {
        let duration = self.chart.as_ref().unwrap().info.duration_ms;
        let raw = audio.drain_gameplay_input();
        let now = live::time(
            &self.settings,
            audio.position_ms(),
            self.chart.as_ref().unwrap(),
            self.replay_speed,
        )
        .max(self.game.input.ms);
        self.game.clear_sounds();
        if self.playback.is_some() {
            if self.loop_replay(audio, now) {
                return;
            }
            self.advance_replay(now);
        } else if let Some(bot) = &self.bot {
            let from = bot.partition_point(|f| f.ms <= self.game.input.ms);
            let next: Vec<_> = bot[from..]
                .iter()
                .take_while(|f| f.ms <= now)
                .copied()
                .collect();
            for frame in next {
                self.record(frame);
            }
        } else if let Some(events) = raw {
            self.raw_events(
                events,
                ritsu_client::game_field(ctx.screen_rect(), &self.settings),
                now,
            );
        } else {
            let rect = ritsu_client::game_field(ctx.screen_rect(), &self.settings);
            let gain = self.settings.sensitivity;
            let convert = |p: egui::Pos2| live::convert([p.x, p.y], rect, gain);
            let mut f = Frame {
                ms: now,
                ..self.game.input
            };
            ctx.input(|i| {
                for event in &i.events {
                    let (mask, pressed) = match *event {
                        Event::PointerMoved(p) => {
                            f.pos = convert(p);
                            self.record(f);
                            continue;
                        }
                        Event::PointerButton {
                            pos,
                            button,
                            pressed,
                            ..
                        } => {
                            f.pos = convert(pos);
                            (
                                match button {
                                    PointerButton::Primary if self.settings.mouse_buttons => 4,
                                    PointerButton::Secondary if self.settings.mouse_buttons => 8,
                                    _ => continue,
                                },
                                pressed,
                            )
                        }
                        Event::Key {
                            key,
                            pressed,
                            repeat: false,
                            ..
                        } => {
                            (
                                if let Some(i) = self.settings.keys.iter().position(|k| {
                                    ritsu_framework::keyboard::fallback(key) == Some(*k)
                                }) {
                                    1 << i
                                } else {
                                    continue;
                                },
                                pressed,
                            )
                        }
                        _ => continue,
                    };
                    self.debounce
                        .button(&mut f.keys, mask, pressed, now, &self.settings);
                    self.record(f)
                }
                if let Some(p) = i.pointer.hover_pos().filter(|_| {
                    i.events
                        .iter()
                        .all(|e| !matches!(e, Event::PointerMoved(_) | Event::PointerButton { .. }))
                }) {
                    f.pos = convert(p)
                }
            });
            self.record(f);
        }
        self.bank.play(
            audio,
            &mut self.game,
            self.replay_options.as_ref().unwrap_or(&self.settings),
        );
        if self.game.health.failed && self.playback.is_none() {
            if self.synthetic {
                audio.stop();
            } else {
                audio.set_gameplay_input(false);
                self.failure = Some(std::time::Instant::now());
                audio.jingle(std::path::Path::new(bank::FAIL));
            }
            self.screen = Screen::Paused;
            self.over = self.is_over();
            let frames = std::mem::take(&mut self.frames);
            self.tell_run();
            self.review_run(frames);
            return;
        }
        if now >= duration + 650. {
            self.conclude(audio);
        }
    }
    /// The last object is judged: the results.
    fn conclude(&mut self, audio: &mut Audio) {
        audio.stop();
        self.replay_options = None;
        self.screen = Screen::Results;
        if let Some((_, score)) = self.playback {
            if !self.external_playback() && score != self.game.stats.score {
                self.error = Some("Replay score mismatch".into())
            }
        }
        if let Err(e) = self.finish_play() {
            self.error = Some(e)
        }
    }
    fn draw(&mut self, ctx: &Context) -> Action {
        self.draw_layer(ctx, Layer::Screen)
    }
    fn draw_layer(&mut self, ctx: &Context, layer: Layer) -> Action {
        self.refresh_ranked();
        self.song_frame(ctx);
        self.follow_run();
        self.poll_review();
        if self.screen == Screen::Select {
            self.ui
                .set_score_key(self.lib.ids.get(self.selected).map(String::as_str));
        }
        let now = self.loader.display.unwrap_or(self.game.input.ms);
        let can_replay = self.recording().is_some();
        let (objects, leaving): (&[Object], &[Object]) = match (&self.chart, self.screen) {
            (Some(chart), Screen::Playing | Screen::Paused) => {
                if self.game.health.failed && self.playback.is_none() && self.failure.is_none() {
                    (&[], &[])
                } else {
                    self.game.prepare_objects(chart, now);
                    (self.game.visible_objects(), self.game.leaving_objects())
                }
            }
            _ => (&[], &[]),
        };
        let config = if self.screen == Screen::Select {
            &self.config
        } else {
            self.chart
                .as_ref()
                .map_or(&self.config, |chart| &chart.config)
        };
        let projected = self.modes.active() && self.screen == Screen::Select;
        let standard = || {
            (
                &self.lib.maps[..],
                self.selected,
                self.lib
                    .page_revision(self.link.revision | (u64::from(self.filter_revision) << 32)),
                self.lib
                    .covers
                    .get(self.selected)
                    .and_then(|path| path.as_deref()),
            )
        };
        let (maps, selected, rev, cover) = if projected {
            self.ui.set_score_key(None);
            if self.modes.preparing() && !self.link.busy() && !self.ui.settings_open() {
                self.modes.previous_view().unwrap_or_else(standard)
            } else {
                self.modes.view()
            }
        } else {
            standard()
        };
        self.ui
            .set_catalogue_index(if !projected && std::ptr::eq(maps, &self.lib.maps[..]) {
                self.lib
                    .linked
                    .as_ref()
                    .and_then(lazer::Store::search_index)
            } else {
                None
            });
        let said = self.error.as_deref().map(ritsu_lang::said);
        let view = View {
            score_multiplier: config.multiplier()
                * self.chart.as_ref().map_or(1., |ch| ch.da_multiplier),
            retries: self.retries,
            failure_progress: self
                .failure
                .map(|t| (t.elapsed().as_secs_f32() / ritsu_client::FALL).min(1.))
                .or_else(|| {
                    (self.screen == Screen::Paused
                        && self.game.health.failed
                        && self.playback.is_none())
                    .then_some(1.)
                }),
            cover,
            settings: self.replay_options.as_ref().unwrap_or(&self.settings),
            screen: if self.resuming.is_some() {
                Screen::Playing
            } else {
                self.screen
            },
            maps,
            lazer_linked: self.trial_link.as_deref().or(self.link.root.as_deref()),
            lazer_detected: &self.link.detected,
            sources: &self.sources,
            lazer_busy: self.trial_building || self.link.busy(),
            library_revision: rev,
            selected,
            stats: &self.game.stats,
            replay: self.playback.is_some() || self.loader.pending_replay(),
            review: &self.review,
            replay_speed: self.replay_speed,
            replay_duration_ms: self.chart.as_ref().map_or(0., |c| c.info.duration_ms),
            mods: config.mods,
            config,
            can_replay: can_replay && !projected,
            error: said.as_deref(),
            time_ms: now,
            first_hit_ms: self
                .chart
                .as_ref()
                .and_then(|c| c.objects.first())
                .map_or(0., |o| o.start),
            preempt_ms: self.chart.as_ref().map_or(1200., |c| c.preempt),
            radius: self.chart.as_ref().map_or(32., |c| c.radius),
            // The lead-in is drawn before the simulation starts consuming raw input.
            cursor: if self.playback.is_none()
                && (self.resuming.is_some()
                    || self.screen == Screen::Playing
                        && (self.loader.armed || self.loader.display.is_some()))
            {
                self.pointed(ctx)
            } else {
                self.game.input.pos
            },
            objects,
            timing: if self.screen == Screen::Results {
                &self.game.result_timing
            } else {
                &self.game.timing
            },
            windows: self
                .chart
                .as_ref()
                .map_or([49.5, 99.5, 149.5], |c| c.windows()),
            health: self.game.health.value as f32,
            break_progress: {
                self.chart
                    .as_ref()
                    .map_or(0., |c| c.drain.break_progress(now))
            },
            failed: self.game.health.failed && self.playback.is_none(),
            tracking: self.game.tracking,
            pressed: self.game.input.keys != 0,
            keys: self.game.input.keys,
            spinner_progress: self.game.spinner_progress,
            spinner_angle: self.game.spinner_angle,
            spinner_rpm: self.game.spinner_rpm,
            leaving,
            beat: self.chart.as_ref().and_then(|c| c.beat(now)),
            presses: self.game.presses,
            hits: &self.game.hits,
            last_hit: self.game.last,
        };
        if let Layer::Settings = layer {
            self.ui.settings_layer(ctx, &view, false)
        } else if let (Layer::Simulation, Some(panel)) = (&layer, &mut self.analysis) {
            let (sim, listed) = panel.parts();
            let view = View {
                stats: &sim.stats,
                config: &sim.config,
                screen: Screen::Results,
                timing: &[],
                failed: false,
                replay: false,
                error: None,
                ..view
            };
            let (action, change) = self.ui.simulation(ctx, &view, sim, listed);
            self.simulated = change;
            action
        } else if let Layer::Bar(enabled) = layer {
            self.ui.workshop_bar(ctx, &view, enabled)
        } else {
            if self.screen == Screen::Playing && view.failure_progress.is_none() {
                if let Some(chart) = &self.chart {
                    self.ui
                        .prepare_sliders(ctx, &view.gameplay(), &chart.objects);
                }
            }
            let action = self.ui.show(ctx, &view);
            if self.screen == Screen::Select {
                self.save_map_order();
            }
            if !matches!(action, Action::None) {
                if let Some(p) = self.lib.pager.as_mut() {
                    p.pin();
                }
            }
            if self.screen == Screen::Select && !self.searches_readonly {
                if let Some(saved) = self.ui.take_search_changes() {
                    if let Err(error) = serde_json::to_vec(saved)
                        .map_err(|e| e.to_string())
                        .and_then(|bytes| {
                            library::atomic(&self.lib.dir.join("searches.json"), &bytes)
                        })
                    {
                        self.ui.warn(format!("Searches not saved · {error}"));
                    }
                }
            }
            action
        }
    }
    fn save_map_order(&mut self) {
        let order = self.ui.map_order();
        if self.settings.map_order == order {
            return;
        }
        let mut next = self.settings.clone();
        next.map_order = order;
        match settings::save(&self.lib.dir, &self.settings, &next) {
            Ok(()) => self.settings = next,
            Err(error) => {
                self.ui.restore_map_order(self.settings.map_order);
                self.ui.warn(error);
            }
        }
    }

    fn list_skins(&mut self) {
        let choices = workshop::choices(&self.lib.dir, self.skin_source.as_deref());
        let more = self.stable_skins.clone();
        let more = more.filter(|dir| !choices.iter().any(|skin| skin.path.starts_with(dir)));
        self.ui.set_skin_choices(choices, more);
    }
    /// The HUD goes with the skin that is in use.
    fn wear_skin(&mut self) {
        let known = self.worn.as_ref();
        if known.is_none_or(|(path, _)| *path != self.skin_source) {
            let key = workshop::source_key(self.skin_source.as_deref());
            self.worn = Some((self.skin_source.clone(), key));
        }
        let Some((_, key)) = &self.worn else { return };
        if self.settings.wear(key) {
            self.unsaved = true;
        }
    }
    fn frame(&mut self, ctx: &Context, audio: &mut Audio) {
        use ritsu_client::shortcuts::{self, Command as Cmd};
        self.wear_skin();
        shortcuts::install(ctx, &self.settings);
        if self.screen == Screen::Select {
            self.poll_twitch();
        }
        self.speedrun_frame();
        self.bury(audio);
        self.ask_again(audio);
        self.page_frame(ctx);
        if self.screen == Screen::Select
            && self.launch.is_none()
            && self.workshop.is_none()
            && self.editor.is_none()
            && self.practice.is_none()
            && self.catch.is_none()
            && self.mania.is_none()
        {
            self.ui.speedrun_note(ctx);
        }
        if self.editor.is_some() {
            self.editor_frame(ctx, audio);
            return;
        }
        if self.native_results_frame(ctx, audio) {
            return;
        }
        if let Some(session) = &mut self.catch {
            if session.frame(ctx, audio, &self.lib, &mut self.settings) {
                if session.queue_completed {
                    self.queue.schedule_advance();
                }
                ritsu_framework::keyboard::arm(false);
                audio.stop();
                self.catch = None;
            }
            return;
        }
        if let Some(session) = &mut self.mania {
            if session.frame(ctx, audio, &self.lib, &mut self.settings) {
                if session.queue_completed {
                    self.queue.schedule_advance();
                }
                ritsu_framework::keyboard::arm(false);
                audio.stop();
                self.mania = None;
            }
            return;
        }
        if let Some(session) = &mut self.practice {
            if session.frame(ctx, audio, &self.lib, &mut self.settings) {
                if session.queue_completed {
                    self.queue.schedule_advance();
                }
                ritsu_framework::keyboard::arm(false);
                audio.stop();
                self.practice = None;
            }
            return;
        }
        self.skin_frame(ctx, audio);
        self.clients_frame(ctx, audio);
        self.poll_files(ctx, audio);
        if self.practice.is_some() || self.catch.is_some() || self.mania.is_some() {
            ctx.request_repaint();
            return;
        }
        self.mix_mods(audio);
        self.shape_music(audio);
        if !self.ui.settings_open() {
            self.skins_ready = false;
        } else if !self.skins_ready {
            self.list_skins();
            self.skins_ready = true;
        }
        if self.transfer.as_ref().is_some_and(|job| job.is_finished()) {
            let result = self
                .transfer
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Transfer interrupted".into()));
            self.ui.settings_message(result.unwrap_or_else(|e| e));
            self.ratings = Default::default();
            self.filter_revision = self.filter_revision.wrapping_add(1);
        }
        if let Some(result) = self.link.poll_skins() {
            self.skins_ready = false;
            if let Err(e) = result {
                self.ui
                    .warn(format!("The osu!lazer skins were not listed. {e}"));
            }
        }
        if let Some(result) = self.link.poll(&mut self.lib, &mut self.selected) {
            self.loader.invalidate();
            if result.is_ok() {
                self.main_source_changed();
                if let Err(e) = self.lib.pin_linked(self.queue.linked_hashes()) {
                    self.ui.warn(format!("Could not restore queued maps: {e}"))
                }
            }
            match &result {
                Ok(_) => self.ui.notify(format!(
                    "{} · {} beatmaps",
                    self.lib.maps[0]
                        .catalogue
                        .linked_library
                        .as_deref()
                        .unwrap_or("Library"),
                    self.lib
                        .pager
                        .as_ref()
                        .map_or(self.lib.maps.len(), |p| p.total())
                )),
                Err(e) => self.ui.warn(e.clone()),
            }
            self.error = result.err();
        }
        if self.modes.active() && self.screen == Screen::Select && self.launch.is_none() {
            self.ui.set_live_page(None);
            if let Some(p) = self.lib.pager.as_mut() {
                p.invalidate();
            }
            self.mode_frame(ctx, audio);
            return;
        }
        let blocked = self.screen != Screen::Select
            || self.link.busy()
            || self.launch.is_some()
            || self.workshop.is_some()
            || self.synthetic;
        if blocked {
            self.ratings.suspend();
        }
        if self.ui.settings_open() {
            *self.ui.precalc_status() = self.ratings.status(self.lib.maps.len(), blocked);
        }
        if self.screen == Screen::Results && self.ui.results_picker_open() {
            if let Some(snapshot) = self
                .collections
                .sync(&self.lib, self.lib.page_revision(self.link.revision))
            {
                self.ui.set_collections(snapshot);
            }
        }
        if self.screen == Screen::Select {
            if !self.link.busy() && self.launch.is_none() && self.workshop.is_none() {
                self.poll_catalogue();
            }
            if !self.link.busy() && self.launch.is_none() {
                if let Err(e) = self.lib.page_update(&mut self.selected, &mut self.ui) {
                    self.ui.warn(format!("RDC page unavailable: {e}"))
                }
            }
            let page_revision = self.lib.page_revision(self.link.revision);
            self.sync_queue();
            self.sync_hidden();
            self.favorites.sync(&mut self.lib, page_revision);
            self.sync_starts(page_revision);
            if let Some(snapshot) = self.collections.sync(&self.lib, page_revision) {
                self.ui.set_collections(snapshot);
            }
            self.ratings
                .configure(self.settings.precalc_mode, self.settings.precalc_workers);
            self.ratings.calculate(self.settings.song_select.pp_calc);
            if !blocked
                && (self.ui.in_selection()
                    || self.ui.library_open()
                    || self.ui.settings_open()
                    || self.ratings.background())
                && self.ratings.tick_config(
                    &mut self.lib,
                    page_revision,
                    &self.config,
                    self.selected,
                    self.ui.rating_priority(),
                )
            {
                self.ratings_dirty
                    .get_or_insert_with(std::time::Instant::now);
            }
            // Paint badges as they arrive, but batch sorting and grouping for large libraries.
            if self
                .ratings_dirty
                .is_some_and(|t| t.elapsed() >= std::time::Duration::from_millis(250))
            {
                self.filter_revision = self.filter_revision.wrapping_add(1);
                self.ratings_dirty = None;
            }
        }
        self.discover_frame(ctx, audio);
        let enabled = !self.synthetic
            && self.screen == Screen::Select
            && !self.loader.pending()
            && !self.lib.maps.is_empty()
            && self.ui.preview_enabled()
            && !self.link.busy();
        let cmd = self.ui.take_transport();
        if self.launch.is_some() {
            // As it is until the play starts.
        } else if self.link.busy() {
            self.preview.rest();
        } else if !enabled {
            self.preview.stop();
        } else if let Err(e) = self.preview.tick(
            audio,
            &self.loader,
            (self.link.revision, self.selected),
            cmd,
            if self.ui.is_home() {
                ritsu_framework::MusicRate::NORMAL
            } else {
                ritsu_framework::MusicRate::standard(&self.config)
            },
        ) {
            self.ui.warn(e);
        }
        // Do not display or seek the preceding track while the new one loads.
        self.ui.set_transport(
            self.loader
                .preview(self.link.revision, self.selected)
                .and_then(|_| self.preview.status()),
        );
        // The song stays while a workshop plays its beatmap.
        if self.screen == Screen::Select && self.ui.is_home() && self.workshop.is_none() {
            self.home_frame(audio, enabled);
        }
        if let Some(session) = self.workshop.take() {
            self.workshop_frame(ctx, audio, session);
            return;
        }
        if self.sessions.open() {
            ritsu_client::underlay(ctx, || {
                self.draw(ctx);
            });
            self.show_session_dialog(ctx);
            return;
        }
        if self.analysis.is_some() {
            return self.analysis_frame(ctx, audio);
        }
        if self.commands_frame(ctx, audio) {
            return;
        }
        if self.loader.pending() {
            self.profiler.loading = true;
            if self.launch.is_some() {
                match self.show_launch(ctx, audio) {
                    Ok(true) => return,
                    Err(e) => {
                        self.load_error(audio, e);
                        return;
                    }
                    Ok(false) => {}
                }
            }
            if self.loader.upload_complete {
                if let Err(e) = self.publish(audio) {
                    self.load_error(audio, e);
                    return;
                }
                if self.entered.is_some() {
                    launch_flow::shade(ctx, 1.);
                    self.first_draw();
                    return;
                }
            } else {
                let action = self.draw(ctx);
                ctx.set_cursor_icon(egui::CursorIcon::Progress);
                ctx.request_repaint();
                // Nothing the loading depends on.
                if matches!(
                    action,
                    Action::Bar(_)
                        | Action::SongSelect(_)
                        | Action::ProfileLook(_)
                        | Action::ShowConverted(_)
                ) {
                    if let Err(e) = self.command(action, audio) {
                        self.ui.warn(e);
                    }
                    return;
                }
                if matches!(
                    action,
                    Action::Select(_)
                        | Action::ImportOsz(_)
                        | Action::Catalogue(_)
                        | Action::ChooseMode(_)
                        | Action::Palette
                        | Action::PlayRow(_)
                        | Action::PlayerProfile
                        | Action::Page(_)
                        | Action::Speedrun
                        | Action::QueueScore(_)
                        | Action::RevealScore(_)
                        | Action::ReplayScore(_)
                        | Action::ShowScore(_)
                        | Action::SimulateScore(_)
                        | Action::Queue(_)
                        | Action::Collection(_)
                        | Action::Client(_)
                        | Action::Mods(_)
                        | Action::ApplyMods(_)
                        | Action::ModeMods(..)
                        | Action::Preset(_)
                        | Action::Back
                        | Action::Folder(_)
                        | Action::RefreshLazer
                        | Action::UnlinkLazer
                        | Action::LinkLazer(_)
                        | Action::AddSource(_)
                        | Action::RemoveSource(_)
                        | Action::Skin(_)
                        | Action::BeatmapEditor
                        | Action::Mapperatorinator
                        | Action::Continue(_)
                        | Action::Workshop
                ) || self.ui.settings_open()
                    || (self.screen == Screen::Select && !self.ui.in_selection())
                {
                    self.loader.invalidate();
                    if let Err(e) = self.command(action, audio) {
                        self.load_error(audio, e);
                    }
                }
                return;
            }
        }
        if let Some(since) = self.resuming {
            if ctx.input(|i| !i.focused || Cmd::Pause.binding(&self.settings).pressed(i)) {
                self.resuming = None;
            } else if self.wanted_back() {
                let after = since.elapsed().as_secs_f32();
                let (back, cursor) = (self.game.input.pos, self.pointed(ctx));
                let ready = self.ui.resume(ctx, &self.settings, back, cursor, after);
                let _ = self.draw(ctx);
                if ready {
                    self.resuming = None;
                    if let Err(e) = self.command(Action::Resume, audio) {
                        self.load_error(audio, e);
                    }
                }
                return;
            } else if since.elapsed().as_secs_f32() < 0.35 {
                let _ = self.draw(ctx);
                launch_flow::shade(ctx, 0.75 * (1. - since.elapsed().as_secs_f32() / 0.35));
                return;
            } else {
                self.resuming = None;
                if let Err(e) = self.command(Action::Resume, audio) {
                    self.load_error(audio, e);
                    return;
                }
            }
        }
        if let Some(since) = self.failure {
            let t = since.elapsed().as_secs_f32() / ritsu_client::FALL;
            if t >= 1. || !ctx.input(|i| i.focused) {
                audio.stop();
                self.failure = None;
            } else {
                audio.fail_sweep(t);
            }
        }
        if self.screen == Screen::Paused
            && self.playback.is_none()
            && !self.ui.settings_open()
            && shortcuts::consume(ctx, Cmd::Settings)
        {
            self.ui.open_settings(&self.settings);
        }
        // Never written in the middle of a play.
        let playing = self.screen == Screen::Playing;
        if self.unsaved && !playing && !ctx.input(|i| i.pointer.any_down()) {
            self.unsaved = false;
            if let Err(e) = settings::save(&self.lib.dir, &self.settings, &self.settings) {
                self.ui.warn(e);
            }
        }
        let mut command = Action::None;
        if self.playback.is_some() && matches!(self.screen, Screen::Playing | Screen::Paused) {
            let shift = ctx.input(|i| i.focused && i.modifiers.shift);
            if shift != self.normal_speed.is_some() {
                let rate = if shift {
                    self.normal_speed = Some(self.replay_speed);
                    self.replay_speed * 2.
                } else {
                    self.normal_speed.take().unwrap()
                };
                if let Err(e) = self.speed_replay(audio, rate) {
                    self.load_error(audio, e);
                    return;
                }
            }
            if !ctx.wants_keyboard_input() {
                command = ctx.input(|i| self.replay_shortcut(i));
            }
            if self.screen == Screen::Playing
                && matches!(command, Action::None)
                && !self.intro_frame(audio)
            {
                self.advance(ctx, audio);
            }
        } else if self.screen == Screen::Playing {
            if Cmd::Leaderboard.once(ctx) {
                self.flip_board();
            }
            if self.bot.is_none() && audio.gameplay_input_focus_lost()
                || settings::pause_requested(ctx, &self.settings, &mut self.pause_held_since)
                    && self.track.may_pause(self.game.input.ms)
            {
                command = Action::Pause
            } else if Cmd::Retry.once(ctx) {
                command = Action::Retry
            } else if !self.intro_frame(audio) {
                self.advance(ctx, audio)
            }
        } else if self.screen == Screen::Paused && !self.ui.settings_open() && Cmd::Retry.once(ctx)
        {
            command = Action::Retry;
        } else if !self.ui.settings_open()
            && ctx.input(|i| {
                (i.key_pressed(Key::Escape) && i.modifiers.is_none())
                    || (self.screen == Screen::Paused && Cmd::Pause.binding(&self.settings).once(i))
            })
        {
            command = match self.screen {
                Screen::Paused if self.game.health.failed && self.playback.is_none() => {
                    Action::Back
                }
                Screen::Paused => Action::Resume,
                Screen::Results if self.ui.results_picker_open() => Action::None,
                Screen::Results => Action::Back,
                _ => Action::None,
            };
        }
        let action = self.draw(ctx);
        if self.screen == Screen::Playing
            && self.playback.is_none()
            && !self.synthetic
            && !self.loader.armed
            && matches!(command, Action::None)
        {
            let mut skip = None;
            if let Some(chart) = &self.chart {
                skip = break_skip::offer(
                    ctx,
                    audio,
                    &self.settings,
                    &chart.skips,
                    chart.objects.first().map_or(0., |o| o.start),
                    live::delay(&self.settings, chart, self.replay_speed),
                );
            }
            self.ui.set_skip(skip);
        }
        self.first_draw();
        if let Some(t) = self.entered {
            let opacity = 1. - t.elapsed().as_secs_f32() / 0.20;
            launch_flow::shade(ctx, opacity);
            if opacity <= 0. {
                self.entered = None;
            }
        }
        if matches!(command, Action::None) {
            command = action
        }
        if matches!(command, Action::Resume) && !self.synthetic && self.playback.is_none() {
            self.resuming = Some(std::time::Instant::now());
            ctx.request_repaint();
            return;
        }
        if let Err(e) = self.command(command, audio) {
            self.load_error(audio, e);
        }
    }

    fn load_error(&mut self, audio: &mut Audio, e: String) {
        self.failure = None;
        self.launch = None;
        self.entered = None;
        self.resuming = None;
        self.settings.map_offset_ms = 0;
        self.loader.invalidate();
        self.loader.reset_clock();
        audio.stop();
        self.screen = Screen::Select;
        self.replay_options = None;
        self.playback = None;
        self.frames.clear();
        self.chart = None;
        self.game.clear_objects();
        self.error = Some(e);
    }
}
mod bar_check;
mod find_check;
mod guide_check;
mod guides;
mod hot_reload;
mod library_check;
mod live_logic;
mod menu_check;
mod mods_check;
#[cfg(windows)]
mod paging_check;
#[cfg(windows)]
mod paging_trial;
mod queue_check;
mod rust_reload;
mod screen_check;
mod select_check;
mod settings_check;
mod song_check;
mod workspace_reload;
fn local_data_root() -> Option<PathBuf> {
    #[cfg(windows)]
    return std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(target_os = "linux")]
    return std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")));
    #[cfg(target_os = "macos")]
    return std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"));
}

fn main() -> Result<(), String> {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--hot-reload")
        && workspace_reload::session().is_none()
    {
        return workspace_reload::supervise();
    }
    updates::init();
    #[cfg(windows)]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--try-pages" || s == "--first-run-10m")
    {
        return paging_trial::run();
    }
    #[cfg(windows)]
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--self-test-pages")
    {
        return paging_check::run();
    }
    let mut launch_args = std::env::args_os().skip(1);
    let mode = launch_args.next();
    let replay_check = mode.as_deref() == Some(std::ffi::OsStr::new("--self-test-replay"));
    if replay_check || mode.is_some_and(|s| s == "--self-test-launch") {
        return launch_check::run(
            launch_args.next().ok_or("missing root")?.into(),
            launch_args.next().ok_or("missing output")?.into(),
            replay_check,
        );
    }
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|s| s == "--self-test-bar") {
        return bar_check::run(
            args.next().ok_or("missing root")?.into(),
            args.next().ok_or("missing output")?.into(),
        );
    }
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|s| s == "--self-test-find") {
        return find_check::run(
            args.next().ok_or("missing root")?.into(),
            args.next().ok_or("missing output")?.into(),
        );
    }
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|s| s == "--self-test-mods") {
        return mods_check::run(
            args.next().ok_or("missing root")?.into(),
            args.next().ok_or("missing output")?.into(),
        );
    }
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|s| s == "--self-test-queue") {
        return queue_check::run(
            args.next().ok_or("missing root")?.into(),
            args.next().ok_or("missing output")?.into(),
        );
    }
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|s| s == "--self-test-library") {
        return library_check::run(
            args.next().ok_or("missing root")?.into(),
            args.next().ok_or("missing output")?.into(),
        );
    }
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|s| s == "--self-test-profile") {
        return profile_check::run(
            args.next().ok_or("missing root")?.into(),
            args.next().ok_or("missing output")?.into(),
        );
    }
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|s| s == "--self-test-guides") {
        return guide_check::run(
            args.next().ok_or("missing root")?.into(),
            args.next().ok_or("missing output")?.into(),
        );
    }
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|s| s == "--self-test-settings") {
        return settings_check::run(
            args.next().ok_or("missing root")?.into(),
            args.next().ok_or("missing output")?.into(),
        );
    }
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|s| s == "--self-test-play") {
        return play_check::run(
            args.next().ok_or("missing root")?.into(),
            args.next().ok_or("missing output")?.into(),
        );
    }
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|s| s == "--self-test-skip") {
        return skip_check::run(
            args.next().ok_or("missing root")?.into(),
            args.next().ok_or("missing output")?.into(),
        );
    }
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|s| s == "--self-test-song") {
        return song_check::run(
            args.next().ok_or("missing root")?.into(),
            args.next().ok_or("missing output")?.into(),
        );
    }
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|s| s == "--self-test-menu") {
        return menu_check::run(
            args.next().ok_or("missing root")?.into(),
            args.next().ok_or("missing output")?.into(),
        );
    }
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|s| s == "--self-test-select") {
        return select_check::run(
            args.next().ok_or("missing root")?.into(),
            args.next().ok_or("missing output")?.into(),
        );
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--self-test-workshop")
    {
        let mut args = std::env::args_os().skip(2);
        return workshop::check::run(
            args.next().ok_or("missing root")?.into(),
            args.next().ok_or("missing output")?.into(),
        );
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--capture-replay")
    {
        return benchmark::capture();
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--capture-hits")
    {
        return benchmark::stills();
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--compare-renderers")
    {
        return comparison::cli();
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--benchmark-worker" || s == "--pacing-worker")
    {
        return benchmark::run();
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--self-test-live")
    {
        return smoke::live_test();
    }
    if std::env::args_os().nth(1).is_some_and(|s| s == "--trace") {
        return trace::run();
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--self-test-lazer")
    {
        return smoke::lazer(
            std::env::args_os()
                .nth(2)
                .ok_or("Pass a lazer data folder")?
                .into(),
        );
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--bench" || arg == "--self-test" || arg == "--self-test-fail")
    {
        return smoke::run();
    }
    let mut args = std::env::args_os().skip(1);
    let mut given = args.next();
    let mut reload = if given.as_deref() == Some(std::ffi::OsStr::new("--hot-reload")) {
        given = args.next();
        let client = std::env::current_dir()
            .map_err(|e| e.to_string())?
            .join("crates/client");
        Some((
            workspace_reload::Watcher::new(workspace_reload::session().unwrap())?,
            hot_reload::Watcher::new(client.join("assets/menu"))?,
            rust_reload::RustWatcher::new(client.join("src/visuals.rs"))?,
        ))
    } else {
        None
    };
    // `--first-run` starts like the very first time, in a folder of its own that
    // goes away on exit. The real profiles and settings are not even read.
    let first_run_arg = given.as_deref() == Some(std::ffi::OsStr::new("--first-run"));
    let fresh;
    let base = if first_run_arg {
        given = None;
        if let Some(session) = workspace_reload::session().filter(|_| reload.is_some()) {
            session.join("sandbox")
        } else {
            fresh = tempfile::tempdir().map_err(|e| e.to_string())?;
            fresh.path().to_owned()
        }
    } else {
        local_data_root().ok_or("Missing user data directory")?
    };
    let given = given.map(PathBuf::from);
    let dir = base.join("RitsuRust");
    preferences::check_directory(&dir)?;
    let guides = dir.join("guides.json");
    let dir = preferences::current(&dir);
    let first_run = !dir.exists();
    let from_file = given.is_some();
    let mut app = App::new(dir, given)?;
    if !from_file {
        app.ui.prepare_menu();
    }
    app.init_profiles();
    app.start_guides(guides);
    let mut updates = updates::start();
    if !from_file {
        app.ui.home();
        if first_run {
            app.ui.first_run_setup(&app.settings);
        }
    }
    let slot = live::Slot::default();
    let mut init = false;
    let mut guard = guard::Guard::default();
    guard::install();
    ritsu_framework::run_shared_with_input(
        settings::options(&app.settings),
        move |ctx, audio| {
            if !init {
                settings::apply(&app.settings, &mut audio.lock().unwrap());
                live::spawn(&slot, audio);
                init = true
            }
            guard.frame(&mut app, ctx, audio, &slot, |app| {
                if let Some((_, assets, rust)) = &mut reload {
                    rust.frame(ctx);
                    assets.frame(ctx, &mut app.ui);
                }
                app.volume_frame(ctx, audio);
                if let Some(test) = app.playtest.as_mut() {
                    test.app.spawn_frame(ctx, audio, &slot);
                    if test.app.screen == Screen::Select && !test.app.loader.pending() {
                        let mut device = audio.lock().unwrap();
                        device.stop();
                        settings::apply(&app.settings, &mut device);
                        if let Some(editor) = app.editor.as_mut() {
                            editor.message = test
                                .app
                                .error
                                .take()
                                .unwrap_or_else(|| ritsu_lang::tr("editor.tested").into());
                        }
                        app.playtest = None;
                    }
                } else {
                    app.spawn_frame(ctx, audio, &slot);
                }
                app.volume_after(ctx, audio);
                updates(ctx, app);
                if let Some((workspace, _, _)) = &mut reload {
                    workspace.frame(ctx, app);
                }
            });
        },
        Some(volume::capture),
    )
}
#[cfg(test)]
mod tests;

/// The only pages the game opens, about one difficulty.
enum Site {
    Osu(i32),
    Similar(i32),
}
impl Site {
    fn url(&self) -> String {
        match self {
            Self::Osu(id) => format!("https://osu.ppy.sh/beatmaps/{id}"),
            Self::Similar(id) => {
                format!("https://bobert-web.pages.dev/recommendations?beatmap={id}")
            }
        }
    }
}
fn open_browser(site: Site) -> Result<(), String> {
    let target = site.url();
    let program = if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program)
        .arg(target)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}
