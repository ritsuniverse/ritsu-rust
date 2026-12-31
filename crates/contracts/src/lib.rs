pub mod advanced;
pub mod automation;
pub mod catalogue;
pub mod challenges;
pub mod clients;
pub mod collections;
pub mod guide;
pub mod home;
pub mod interface;
pub mod mania_keys;
pub mod mods;
pub mod picked;
pub mod presets;
pub mod profiles;
pub mod ranked;
pub mod run;
pub mod shelf;
pub mod simulation;
pub mod song_select;
pub mod twitch;
pub mod variants;
pub mod visual_mods;
pub mod volume;

use std::path::PathBuf;
#[derive(Clone, Debug)]
pub struct SkinChoice {
    pub path: PathBuf,
    pub name: String,
    pub active: bool,
    pub pinned: bool,
    /// Its files are in the linked osu!lazer folder.
    pub lazer: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Difficulty {
    pub max_pp: Option<f64>,
    pub max_combo: u32,
    pub clock_rate: f64,
    pub stars: f64,
    pub cs: f64,
    pub ar: f64,
    pub od: f64,
    pub hp: f64,
    pub bpm: f64,
    pub circles: usize,
    pub sliders: usize,
    pub spinners: usize,
    pub preview_ms: f64,
}
impl Difficulty {
    pub fn farmability(&self, duration_ms: f64) -> Option<f64> {
        if duration_ms <= 0. || self.stars <= 0. || self.clock_rate <= 0. {
            return None;
        }
        let value =
            1000. * self.max_pp? / (duration_ms / 1000. / self.clock_rate) / self.stars.powi(2);
        (value.is_finite() && value > 0.).then_some(value)
    }
}
/// Original Realm values, independent of Ritsu's local presentation and PP policy.
#[derive(Clone, Debug, Default)]
pub struct Catalogue {
    pub converted: bool,
    pub keys: Option<u8>,
    /// Real milliseconds from the linked beatmap set. Never part of score identity.
    pub online_offset_ms: i16,
    pub linked_library: Option<std::sync::Arc<str>>,
    pub thumbnail: Option<PathBuf>,
    /// Lower case, for the search. Empty until the file was read.
    pub tags: std::sync::Arc<str>,
    pub added: Option<std::time::SystemTime>,
    pub media_root: Option<PathBuf>,
    pub last_played: Option<std::time::SystemTime>,
    pub set_id: Option<String>,
    pub status: Option<i32>,
    pub set_status: Option<i32>,
}

#[derive(Clone, Debug)]
pub struct MapInfo {
    pub catalogue: Catalogue,
    pub source: String,
    pub difficulty: Option<Difficulty>,
    pub favorite: bool,
    pub title: String,
    pub artist: String,
    pub version: String,
    pub creator: String,
    pub duration_ms: f64,
    pub count: usize,
    pub best: u64,
}
impl Settings {
    pub fn menu_moves(&self) -> bool {
        self.menu_motion && !self.reduce_motion
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Select,
    Playing,
    Paused,
    Results,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum CaptureMode {
    Timed,
    Continuous,
    Spikes,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum PrecalcMode {
    Active,
    #[default]
    Auto,
    Full,
}

pub const MAX_PRECALC_WORKERS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrecalcAction {
    Start,
    Pause,
    Resume,
    Clear,
}

#[derive(Default, Debug, Clone, PartialEq, Eq)]
pub struct PrecalcStatus {
    pub running: bool,
    pub paused: bool,
    pub done: usize,
    pub total: usize,
    pub workers: usize,
    pub message: String,
}

#[derive(Debug, Clone, Copy)]
pub enum ProfileAction {
    Compare {
        selected: bool,
        recorded: bool,
        repeat: bool,
        gpu: bool,
    },
    OpenComparison,
    CancelComparison,
    Start(CaptureMode, bool),
    Stop,
    Open,
}

#[derive(Default)]
pub struct ProfileStatus {
    pub comparing: bool,
    pub comparison_message: String,
    pub replay_available: bool,
    pub map_available: bool,
    pub active: Option<CaptureMode>,
    pub seconds: u64,
    pub exporting: bool,
    pub message: String,
}

/// What is done with the file of a play in the other modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplayUse {
    Watch,
    Results,
    Export,
}

#[derive(Debug)]
pub enum LocalAction {
    Open,
    IndexSkins(PathBuf),
    Diagnostics,
    ExportReplays,
    ExportTop,
    ImportReplays(PathBuf),
    Switch(String),
    Create(String),
    RenameProfile(String),
    ProfilePicture(PathBuf),
    ArchiveProfile(String),
    ProfileEdit(profiles::Edit),
    CreateTarget(String),
    ImportPresets(PathBuf),
    ExportPresets(PathBuf),
    RestorePresets,
    ImportFiles(Vec<PathBuf>),
    RestoreSkins,
    RestoreDifficulties,
    RebuildStatistics,
    Ratings,
    Offsets,
}
/// What the queue says of a difficulty, even when it is not in the library.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QueueLabel {
    pub title: String,
    /// Who asked for it on Twitch.
    pub viewer: Option<String>,
    /// Its own mods. In another mode than theirs, the current ones are used.
    pub mods: Option<picked::Picked>,
    /// With these mods, once worked out.
    pub stars: Option<f64>,
}
#[derive(Debug, Clone, PartialEq)]
pub enum QueueAction {
    Close,
    Add,
    AddMany(Vec<usize>),
    /// Each one with its own mods, or the current ones.
    AddWith(Vec<(usize, Option<picked::Picked>)>),
    /// The selected difficulty, before all others.
    Next,
    /// The same for a row of the library.
    First(usize),
    Play(usize),
    Reveal(usize),
    Remove(usize),
    /// Gives a queued difficulty the current mods.
    Mods(usize),
    Move(usize, usize),
    Clear,
    Shuffle,
    Start,
    Stop,
    Save(String),
    Load(usize),
    Delete(usize),
    Append(usize),
}
#[derive(Debug, Default)]
pub enum Action {
    ChooseMode(profiles::Ruleset),
    ModeMod(u32),
    /// All the mods of a mode other than osu!, and its speed.
    ModeMods(u32, f64),
    ModeAdvanced,
    TaikoPractice,
    Catch,
    ManiaPractice,
    BeatmapEditor,
    Catalogue(catalogue::Request),
    /// The last play, from the main menu.
    Continue(home::Resume),
    /// Straight to the local beatmap generator.
    Mapperatorinator,
    Queue(QueueAction),
    #[default]
    None,
    Settings(Settings),
    Local(LocalAction),
    Twitch(twitch::Command),
    Profile(ProfileAction),
    PlayerProfile,
    Speedrun,
    Precalc(PrecalcAction),
    Folder(PathBuf),
    ImportOsz(PathBuf),
    /// Remembered at once, without a word to the player.
    Bar(Bar),
    /// Same, for the choices made in Song Select.
    SongSelect(song_select::Look),
    /// How the profile page looks.
    ProfileLook(profiles::page::Look),
    /// Something on the profile page that needs its files.
    Page(profiles::page::Ask),
    /// Whether the other modes list the beatmaps converted from osu!.
    ShowConverted(bool),
    HideDifficulty,
    /// Work out a score on the selected difficulty.
    Simulate,
    LinkLazer(PathBuf),
    RefreshLazer,
    UnlinkLazer,
    /// Another folder for the beatmaps, of any kind.
    AddSource(PathBuf),
    RemoveSource(PathBuf),
    /// The settings and the collections of another client.
    Client(clients::Ask),
    Skin(Option<PathBuf>),
    RenameSkin(String),
    CheckUpdates,
    PinSkin,
    ExportSkin(PathBuf),
    RemoveSkin,
    Workshop,
    Select(usize),
    Mods(u32),
    ApplyMods(profiles::PlayConfig),
    Preset(presets::Edit),
    Favorite(usize),
    Collection(collections::Edit),
    Play,
    /// Open the search for everything: screens, beatmaps, commands.
    Palette,
    /// Select this beatmap and start it.
    PlayRow(usize),
    Retry,
    Resume,
    Pause,
    Back,
    Replay,
    ReplayScore(usize),
    /// The results of a play of the book, without watching it.
    ShowScore(usize),
    /// The calculator, from a play of the book.
    SimulateScore(usize),
    /// Ruleset, difficulty ID, immutable filename in the active profile.
    NativeReplay(profiles::Ruleset, String, String, ReplayUse),
    RevealScore(usize),
    QueueScore(usize),
    ExportReplay(Option<usize>),
    OpenReplay(PathBuf),
    ReplaySeek(f64),
    ReplaySpeed(f64),
    ReplayStep(bool),
    ReplayReview(ReviewCommand),
    ReplayOptions(Settings),
    /// The replay of the results, from a moment of the beatmap.
    WatchFrom(f64),
    /// Set during a pause: used at once, saved when the pointer lets go.
    Quick(Settings),
}
/// What the clock of the top bar shows. A click goes to the next one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Clock {
    #[default]
    Full,
    /// Time and running time, without the dial.
    Run,
    Digital,
    Analog,
}
impl Clock {
    pub fn next(self) -> Self {
        match self {
            Self::Analog => Self::Full,
            Self::Full => Self::Run,
            Self::Run => Self::Digital,
            Self::Digital => Self::Analog,
        }
    }
}
/// How the player left the top bar and its music player.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Bar {
    pub clock: Clock,
    pub shuffle: bool,
    /// Whether the music player shows its list.
    pub playlist: bool,
}
impl Default for Bar {
    fn default() -> Self {
        Self {
            clock: Clock::Full,
            shuffle: true,
            playlist: false,
        }
    }
}
#[derive(Clone, Debug)]
pub enum Kind {
    Circle,
    Slider {
        /// Immutable after stacking. Render snapshots share all sampled points.
        path: std::sync::Arc<[[f32; 2]]>,
        repeats: u32,
        tick_positions: Vec<[f32; 2]>,
    },
    Spinner,
}
#[derive(Clone, Debug)]
pub struct Object {
    pub index: usize,
    pub combo_start: f64,
    pub decoy: Option<[f32; 2]>,
    pub flick: Option<visual_mods::Flick>,
    pub pos: [f32; 2],
    pub start: f64,
    pub end: f64,
    pub kind: Kind,
    pub number: usize,
    pub combo_index: usize,
    pub map_colour: Option<[u8; 3]>,
    pub marks: Marks,
}
impl Object {
    /// Whether the ball of the slider turns back then.
    pub fn reverses_at(&self, ms: f64) -> bool {
        let Kind::Slider { repeats, .. } = self.kind else {
            return false;
        };
        let turns = (ms - self.start) * f64::from(repeats) / (self.end - self.start).max(0.001);
        let turn = turns.round();
        (1. ..f64::from(repeats)).contains(&turn) && (turns - turn).abs() < 0.001
    }
}
/// How a circle goes away once it is hit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum HitEffect {
    /// A short fade.
    #[default]
    Classic,
    /// It grows while it fades.
    Burst,
    Instant,
}
/// What the play made of a part of an object, and when on the clock of the map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Judged {
    pub result: u32,
    pub at: f64,
}
/// The last tick or reversal that was judged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Passed {
    pub judged: Judged,
    pub pos: [f32; 2],
    pub reversal: bool,
}
/// What is already judged of an object, which its animations start from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Marks {
    /// The circle, or the head of the slider.
    pub head: Option<Judged>,
    pub passed: Option<Passed>,
    pub tail: Option<Judged>,
    /// The last press on it that could not count.
    pub shaken: Option<f64>,
}
#[derive(Default, Debug, Clone, Copy)]
pub struct ResultReport {
    pub pp: Option<f64>,
    pub pp_delta: f64,
    pub best: bool,
    pub rank: usize,
    pub attempts: usize,
    pub previous_best: u64,
}
#[derive(Default, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Stats {
    pub score: u64,
    pub combo: u32,
    pub max_combo: u32,
    pub n300: u32,
    pub n100: u32,
    pub n50: u32,
    pub misses: u32,
    pub earned: u64,
    pub possible: u64,
    pub tick_hits: u32,
    pub tick_misses: u32,
    pub tail_hits: u32,
    pub tail_misses: u32,
    pub bonus: u32,
}
impl Stats {
    pub fn accuracy(&self) -> f32 {
        if self.possible > 0 {
            return (100. * self.earned as f64 / self.possible as f64) as f32;
        }
        let n = self.n300 + self.n100 + self.n50 + self.misses;
        if n == 0 {
            100.
        } else {
            (6. * self.n300 as f32 + 2. * self.n100 as f32 + self.n50 as f32) * 100.
                / (6. * n as f32)
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MouseConfinement {
    #[default]
    Never,
    DuringGameplay,
    Always,
}
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AudioOutput {
    pub id: String,
    pub name: String,
}

/// Native key files stay separate so existing advanced setups are shared.
#[derive(Clone, Debug, PartialEq)]
pub struct NativeKeys {
    pub taiko: [u16; 4],
    pub catch: [u16; 6],
    pub mania: mania_keys::ManiaKeys,
}
impl Default for NativeKeys {
    fn default() -> Self {
        Self {
            taiko: [68, 70, 74, 75],
            catch: [90, 88, 160, 37, 39, 161],
            mania: Default::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(skip)]
    pub native_keys: NativeKeys,
    pub automatic_profile: bool,
    pub notify_profile: bool,
    pub profile_rules: Vec<profiles::SwitchRule>,
    pub gray_excluded: bool,
    pub show_hit_accuracy: bool,
    pub mania_scroll_speed: f32,
    pub mania_scroll_up: bool,
    pub mania_timing_colours: bool,
    pub taiko_hit_animations: bool,
    pub taiko_rate_adjusted: bool,
    pub interface: interface::InterfaceSettings,
    pub audio_output: Option<AudioOutput>,
    pub twitch: twitch::Settings,
    pub audio_buffer: u32,
    pub hitsound_separation: f32,
    pub screen_scaling: bool,
    pub screen_size: [u8; 2],
    pub screen_anchor: [u8; 2],
    pub renderer: RendererPreference,
    pub performance: Performance,
    #[serde(deserialize_with = "read_bindings")]
    pub keys: [u16; 2],
    pub shortcuts: std::collections::BTreeMap<String, String>,
    /// Universal audio offset in real milliseconds. Positive advances gameplay.
    #[serde(with = "stored_delay")]
    pub offset_ms: i32,
    pub sensitivity: f32,
    pub tablet: TabletSettings,
    pub cursor_scale: f32,
    pub auto_cursor_size: bool,
    pub cursor_ripples: bool,
    pub confine_mouse: MouseConfinement,
    pub hold_to_pause: bool,
    pub show_replay_settings: bool,
    pub show_keys: bool,
    // Missing fields in older profiles keep the original defaults.
    #[serde(default)]
    pub hit_lighting: bool,
    pub low_health_red: bool,
    pub drain_playtime: bool,
    pub skip_breaks: bool,
    pub skip_once: bool,
    pub skip_to_end: bool,
    pub confirm_long_attempts: bool,
    pub expand_all_groups: bool,
    pub show_converted: bool,
    pub lighten_breaks: bool,
    pub slider_tick_sounds: bool,
    pub first_combo_break: bool,
    /// Temporary: which sound a miss has when the skin has none.
    pub miss_sound: u8,
    pub constant_hitsounds: bool,
    pub master: f32,
    pub inactive_master: f32,
    pub preview_volume: f32,
    pub window_size: Option<[u32; 2]>,
    /// Small texts of the interface, on every screen.
    pub larger_text: bool,
    pub clearer_text: bool,
    pub minimise_unfocused: bool,
    pub fps: u32,
    pub catalogue_source: catalogue::Source,
    pub catalogue_video: bool,
    pub catalogue_explicit: bool,
    pub precalc_mode: PrecalcMode,
    /// Zero selects the automatic worker count.
    pub precalc_workers: usize,
    pub precise_limiter: bool,
    pub trail: bool,
    pub numbers: bool,
    pub snake_in: bool,
    pub snake_out: bool,
    pub vsync: bool,
    pub fullscreen: bool,
    pub music: f32,
    pub effects: f32,
    pub mouse_buttons: bool,
    pub disable_gameplay_volume_wheel: bool,
    pub key_debounce: bool,
    pub key_debounce_ms: u32,
    pub show_hud: bool,
    pub progress_above_skin: bool,
    pub beatmap_colours: bool,
    #[serde(default)]
    pub hit_effect: HitEffect,
    pub playfield_border: bool,
    pub dim: f32,
    pub blur: f32,
    pub combo_normalisation: f32,
    pub beatmap_hitsounds: bool,
    pub hitsound_volume: f32,
    #[serde(skip)]
    pub map_offset_ms: i32,
    /// Code of a file of `ritsu-lang`. An unknown one shows English.
    pub auto_updates: bool,
    pub language: String,
    pub clock_24h: bool,
    pub menu_parallax: bool,
    /// How far the background of a play follows the cursor, 0 to stay still.
    pub play_parallax: f32,
    pub hide_toolbar: bool,
    pub menu_motion: bool,
    /// Movements and fades of the interface end at once. Gameplay is unchanged.
    pub reduce_motion: bool,
    /// How the interface moves, unless `reduce_motion` stops it.
    pub motion: interface::Motion,
    pub bar: Bar,
    pub menu_tips: bool,
    pub guides: guide::Guides,
    /// Where the player put the box of the editor, as parts of the window.
    pub edit_box: Option<[f32; 2]>,
    /// Main menu buttons one under the other instead of side by side.
    pub menu_stacked: bool,
    /// How long Escape is held to close Ritsu. Zero always asks.
    pub exit_hold_ms: u16,
    pub select_blur: f32,
    pub random_sets: bool,
    pub song_select: song_select::Look,
    pub map_order: song_select::MapOrder,
    pub library: shelf::Look,
    pub profile: profiles::page::Look,
    pub play: run::Look,
    pub cycle_pinned_skins: bool,
    pub playfield_scale: u8,
    pub playfield_x: u8,
    pub playfield_y: u8,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RendererPreference {
    #[default]
    Automatic,
    Vulkan,
    DirectX12,
    DirectX11,
}
impl RendererPreference {
    pub fn label(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::Vulkan => "Vulkan",
            Self::DirectX12 => "DirectX 12",
            Self::DirectX11 => "DirectX 11 (native · experimental)",
        }
    }
}
fn read_bindings<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[u16; 2], D::Error> {
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum Bindings {
        Codes([u16; 2]),
        Legacy([char; 2]),
    }
    match <Bindings as serde::Deserialize>::deserialize(d)? {
        Bindings::Codes(keys) => Ok(keys),
        Bindings::Legacy(keys) if keys.iter().all(char::is_ascii_uppercase) => {
            Ok(keys.map(|c| c as u16))
        }
        _ => Err(serde::de::Error::custom("Invalid legacy key binding")),
    }
}
/// Size and centre are percentages of the pen surface mapped by Windows Ink.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct TabletSettings {
    pub enabled: bool,
    pub size: [f32; 2],
    pub centre: [f32; 2],
    pub rotation: u16,
    pub lock_ratio: bool,
    pub pressure: f32,
    pub disable_taps: bool,
}

impl Default for TabletSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            size: [100.; 2],
            centre: [50.; 2],
            rotation: 0,
            lock_ratio: false,
            pressure: 0.,
            disable_taps: false,
        }
    }
}

impl TabletSettings {
    pub fn valid(self) -> bool {
        self.size.iter().all(|v| (1.0..=100.0).contains(v))
            && self.centre.iter().all(|v| (0.0..=100.0).contains(v))
            && self.rotation <= 360
            && (0.0..=100.0).contains(&self.pressure)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            interface: interface::InterfaceSettings::default(),
            native_keys: Default::default(),
            automatic_profile: false,
            notify_profile: true,
            profile_rules: Vec::new(),
            gray_excluded: true,
            show_hit_accuracy: false,
            mania_scroll_speed: 8.,
            mania_scroll_up: false,
            mania_timing_colours: false,
            taiko_hit_animations: true,
            taiko_rate_adjusted: true,
            keys: [90, 88],
            shortcuts: Default::default(),
            offset_ms: 0,
            sensitivity: 1.,
            tablet: TabletSettings::default(),
            cursor_scale: 1.,
            auto_cursor_size: false,
            cursor_ripples: false,
            confine_mouse: MouseConfinement::Never,
            hold_to_pause: false,
            show_replay_settings: true,
            show_keys: true,
            hit_lighting: true,
            low_health_red: false,
            drain_playtime: false,
            skip_breaks: true,
            skip_once: false,
            skip_to_end: false,
            confirm_long_attempts: false,
            expand_all_groups: false,
            show_converted: true,
            lighten_breaks: false,
            slider_tick_sounds: false,
            first_combo_break: true,
            miss_sound: 0,
            constant_hitsounds: false,
            audio_output: None,
            twitch: Default::default(),
            audio_buffer: 512,
            hitsound_separation: 0.2,
            screen_scaling: false,
            screen_size: [100; 2],
            screen_anchor: [50; 2],
            master: 0.6,
            inactive_master: 0.25,
            preview_volume: 1.,
            window_size: None,
            larger_text: false,
            clearer_text: false,
            minimise_unfocused: false,
            fps: 0,
            catalogue_source: catalogue::Source::Auto,
            catalogue_video: false,
            catalogue_explicit: false,
            precalc_mode: PrecalcMode::default(),
            precalc_workers: 0,
            precise_limiter: false,
            trail: true,
            numbers: true,
            snake_in: true,
            snake_out: true,
            vsync: false,
            fullscreen: false,
            music: 0.6,
            effects: 0.6,
            mouse_buttons: true,
            disable_gameplay_volume_wheel: false,
            key_debounce: false,
            key_debounce_ms: 15,
            show_hud: true,
            progress_above_skin: false,
            beatmap_colours: true,
            hit_effect: HitEffect::Burst,
            playfield_border: false,
            dim: 0.78,
            blur: 0.,
            combo_normalisation: 0.,
            beatmap_hitsounds: true,
            hitsound_volume: 0.6,
            map_offset_ms: 0,
            auto_updates: true,
            language: "en".into(),
            clock_24h: true,
            menu_parallax: false,
            play_parallax: 0.,
            hide_toolbar: false,
            menu_motion: true,
            reduce_motion: false,
            motion: Default::default(),
            bar: Bar::default(),
            menu_tips: true,
            guides: Default::default(),
            edit_box: None,
            menu_stacked: false,
            exit_hold_ms: 200,
            select_blur: 0.,
            random_sets: false,
            song_select: Default::default(),
            map_order: Default::default(),
            library: Default::default(),
            profile: Default::default(),
            play: Default::default(),
            cycle_pinned_skins: false,
            playfield_scale: 100,
            playfield_x: 50,
            playfield_y: 50,
            renderer: RendererPreference::Automatic,
            performance: Performance::Off,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Performance {
    #[default]
    Off,
    Fps,
    Basic,
    Advanced,
}

/// Session-only replay controls. No markers are written into the recording.
#[derive(Default)]
pub struct ReplayReview {
    pub loop_a: Option<f64>,
    pub loop_b: Option<f64>,
    pub bookmarks: Vec<f64>,
    pub misses: Vec<f64>,
    pub starts: Vec<f64>,
    pub samples: Vec<ReplaySample>,
}

pub struct ReplaySample {
    pub ms: f64,
    pub pos: [f32; 2],
    pub pressed: u8,
}

#[derive(Debug)]
pub enum ReviewCommand {
    SetA,
    SetB,
    ClearLoop,
    ToggleBookmark,
    Jump(f64),
}

/// Another folder the beatmaps come from, next to the main one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Source {
    pub path: PathBuf,
    /// Difficulties that only it has, and those that were already there.
    pub maps: usize,
    pub twins: usize,
    pub reading: bool,
    /// The key of a text.
    pub error: Option<&'static str>,
}

pub struct View<'a> {
    pub sources: &'a [Source],
    pub retries: u32,
    pub failure_progress: Option<f32>,
    pub cover: Option<&'a std::path::Path>,
    pub settings: &'a Settings,
    pub screen: Screen,
    pub maps: &'a [MapInfo],
    pub selected: usize,
    pub lazer_detected: &'a [PathBuf],
    pub lazer_linked: Option<&'a std::path::Path>,
    pub lazer_busy: bool,
    pub library_revision: u64,
    pub stats: &'a Stats,
    pub replay: bool,
    pub can_replay: bool,
    pub replay_speed: f64,
    pub review: &'a ReplayReview,
    pub replay_duration_ms: f64,
    pub mods: u32,
    pub config: &'a profiles::PlayConfig,
    pub score_multiplier: f64,
    pub error: Option<&'a str>,
    pub time_ms: f64,
    pub first_hit_ms: f64,
    pub preempt_ms: f64,
    pub radius: f32,
    pub cursor: [f32; 2],
    pub objects: &'a [Object],
    /// Finished, but still on screen for their last animation.
    pub leaving: &'a [Object],
    /// Where the song is between two beats.
    pub beat: Option<home::Beat>,
    pub timing: &'a [(f64, f64)],
    pub windows: [f64; 3],
    pub health: f32,
    pub break_progress: f32,
    pub failed: bool,
    pub tracking: bool,
    pub pressed: bool,
    pub keys: u8,
    /// Times each of K1, K2, M1 and M2 was pressed.
    pub presses: [u32; 4],
    pub spinner_progress: f32,
    pub spinner_angle: f32,
    pub spinner_rpm: f32,
    pub hits: &'a [([f32; 2], u32, f64)],
    pub last_hit: Option<([f32; 2], u32, f64)>,
}

/// One borrowed simulation frame. Rendering needs neither a selected map nor
/// access to the menu, player profile, audio or input services.
#[derive(Clone, Copy)]
pub struct GameplaySnapshot<'a> {
    pub mods: u32,
    pub config: &'a profiles::PlayConfig,
    pub settings: &'a Settings,
    pub stats: &'a Stats,
    pub replay: bool,
    pub duration_ms: f64,
    pub show_cursor: bool,
    pub time_ms: f64,
    pub first_hit_ms: f64,
    pub preempt_ms: f64,
    pub radius: f32,
    pub cursor: [f32; 2],
    pub objects: &'a [Object],
    /// Finished, but still on screen for their last animation.
    pub leaving: &'a [Object],
    /// Where the song is between two beats.
    pub beat: Option<home::Beat>,
    pub timing: &'a [(f64, f64)],
    pub windows: [f64; 3],
    pub health: f32,
    pub break_progress: f32,
    pub failed: bool,
    pub tracking: bool,
    pub pressed: bool,
    pub keys: u8,
    /// Times each of K1, K2, M1 and M2 was pressed.
    pub presses: [u32; 4],
    pub spinner_progress: f32,
    pub spinner_angle: f32,
    pub spinner_rpm: f32,
    pub hits: &'a [([f32; 2], u32, f64)],
    pub last_hit: Option<([f32; 2], u32, f64)>,
}

impl<'a> View<'a> {
    pub fn gameplay(&self) -> GameplaySnapshot<'a> {
        GameplaySnapshot {
            mods: self.mods,
            config: self.config,
            settings: self.settings,
            stats: self.stats,
            replay: self.replay,
            duration_ms: self
                .maps
                .get(self.selected)
                .map_or(0., |map| map.duration_ms),
            show_cursor: self.screen == Screen::Playing,
            time_ms: self.time_ms,
            first_hit_ms: self.first_hit_ms,
            preempt_ms: self.preempt_ms,
            radius: self.radius,
            cursor: self.cursor,
            objects: self.objects,
            leaving: self.leaving,
            beat: self.beat,
            timing: self.timing,
            windows: self.windows,
            health: self.health,
            break_progress: self.break_progress,
            failed: self.failed,
            tracking: self.tracking,
            pressed: self.pressed,
            keys: self.keys,
            presses: self.presses,
            spinner_progress: self.spinner_progress,
            spinner_angle: self.spinner_angle,
            spinner_rpm: self.spinner_rpm,
            hits: self.hits,
            last_hit: self.last_hit,
        }
    }
}

#[test]
fn click_defaults_only_for_new_profiles() {
    let fresh = Settings::default();
    let old: Settings = serde_json::from_str("{}").unwrap();
    assert_eq!(
        (old.hit_effect, old.hit_lighting),
        (HitEffect::Classic, false)
    );
    assert_eq!(
        (fresh.hit_effect, fresh.hit_lighting),
        (HitEffect::Burst, true)
    );
    let saved: Settings =
        serde_json::from_str(r#"{"hit_effect":"Instant","hit_lighting":true}"#).unwrap();
    assert_eq!(
        (saved.hit_effect, saved.hit_lighting),
        (HitEffect::Instant, true)
    );
}

// Existing profiles and live restart snapshots store a delay, the inverse of
// the universal offset. Keep that wire format backward compatible.
mod stored_delay {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(value: &i32, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_i32(
            value
                .checked_neg()
                .ok_or_else(|| serde::ser::Error::custom("invalid offset"))?,
        )
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<i32, D::Error> {
        i32::deserialize(d)?
            .checked_neg()
            .ok_or_else(|| serde::de::Error::custom("invalid offset"))
    }
}
