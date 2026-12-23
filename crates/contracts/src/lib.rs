pub mod interface;

use std::path::PathBuf;
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Difficulty {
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
/// Original Realm values, independent of Ritsu's local presentation and PP policy.
#[derive(Clone, Debug, Default)]
pub struct Catalogue {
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

#[derive(Debug)]
pub enum LocalAction {
    Open,
    Diagnostics,
    ExportReplays,
    ExportTop,
    ImportReplays(PathBuf),
    Switch(String),
    Create(String),
    Ratings,
    Offsets,
}
#[derive(Debug, Default)]
pub enum Action {
    #[default]
    None,
    Settings(Settings),
    Local(LocalAction),
    Profile(ProfileAction),
    Folder(PathBuf),
    LinkLazer(PathBuf),
    RefreshLazer,
    UnlinkLazer,
    Skin(Option<PathBuf>),
    Workshop,
    Select(usize),
    Mods(u32),
    Favorite(usize),
    Play,
    Retry,
    Resume,
    Pause,
    Back,
    Replay,
    ReplaySeek(f64),
    ReplaySpeed(f64),
    ReplayStep(bool),
    ReplayOptions(Settings),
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
    pub pos: [f32; 2],
    pub start: f64,
    pub end: f64,
    pub kind: Kind,
    pub number: usize,
    pub combo_index: usize,
    pub map_colour: Option<[u8; 3]>,
}
#[derive(Default, Debug, Clone, PartialEq)]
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

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    pub interface: interface::InterfaceSettings,
    pub audio_output: Option<AudioOutput>,
    pub audio_buffer: u32,
    pub renderer: RendererPreference,
    pub performance: Performance,
    #[serde(deserialize_with = "read_bindings")]
    pub keys: [u16; 2],
    pub shortcuts: std::collections::BTreeMap<String, String>,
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
    pub hit_lighting: bool,
    pub low_health_red: bool,
    pub lighten_breaks: bool,
    pub constant_hitsounds: bool,
    pub master: f32,
    pub inactive_master: f32,
    pub preview_volume: f32,
    pub window_size: Option<[u32; 2]>,
    pub ui_scale: f32,
    pub minimise_unfocused: bool,
    pub fps: u32,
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
    pub key_debounce: bool,
    pub key_debounce_ms: u32,
    pub show_hud: bool,
    pub progress_above_skin: bool,
    pub beatmap_colours: bool,
    pub hit_animations: bool,
    pub playfield_border: bool,
    pub dim: f32,
    pub blur: f32,
    pub combo_normalisation: f32,
    pub beatmap_hitsounds: bool,
    pub hitsound_volume: f32,
    #[serde(skip)]
    pub map_offset_ms: i32,
    pub clock_24h: bool,
    pub menu_parallax: bool,
    pub hide_toolbar: bool,
    pub menu_motion: bool,
    pub menu_tips: bool,
    pub select_blur: f32,
    pub random_sets: bool,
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
}
impl RendererPreference {
    pub fn label(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::Vulkan => "Vulkan",
            Self::DirectX12 => "DirectX 12",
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
            show_keys: false,
            hit_lighting: false,
            low_health_red: false,
            lighten_breaks: false,
            constant_hitsounds: false,
            audio_output: None,
            audio_buffer: 512,
            master: 1.,
            inactive_master: 1.,
            preview_volume: 1.,
            window_size: None,
            ui_scale: 1.,
            minimise_unfocused: false,
            fps: 0,
            precise_limiter: false,
            trail: true,
            numbers: true,
            snake_in: true,
            snake_out: true,
            vsync: false,
            fullscreen: false,
            music: 1.,
            effects: 1.,
            mouse_buttons: true,
            key_debounce: false,
            key_debounce_ms: 15,
            show_hud: true,
            progress_above_skin: false,
            beatmap_colours: true,
            hit_animations: true,
            playfield_border: false,
            dim: 0.78,
            blur: 0.,
            combo_normalisation: 0.,
            beatmap_hitsounds: true,
            hitsound_volume: 1.,
            map_offset_ms: 0,
            clock_24h: true,
            menu_parallax: false,
            hide_toolbar: false,
            menu_motion: true,
            menu_tips: true,
            select_blur: 0.,
            random_sets: false,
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

pub struct View<'a> {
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
    pub replay_duration_ms: f64,
    pub mods: u32,
    pub error: Option<&'a str>,
    pub time_ms: f64,
    pub first_hit_ms: f64,
    pub preempt_ms: f64,
    pub radius: f32,
    pub cursor: [f32; 2],
    pub objects: &'a [Object],
    pub timing: &'a [(f64, f64)],
    pub windows: [f64; 3],
    pub health: f32,
    pub break_progress: f32,
    pub failed: bool,
    pub tracking: bool,
    pub pressed: bool,
    pub keys: u8,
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
    pub timing: &'a [(f64, f64)],
    pub windows: [f64; 3],
    pub health: f32,
    pub break_progress: f32,
    pub failed: bool,
    pub tracking: bool,
    pub pressed: bool,
    pub keys: u8,
    pub spinner_progress: f32,
    pub spinner_angle: f32,
    pub spinner_rpm: f32,
    pub hits: &'a [([f32; 2], u32, f64)],
    pub last_hit: Option<([f32; 2], u32, f64)>,
}

impl<'a> View<'a> {
    pub fn gameplay(&self) -> GameplaySnapshot<'a> {
        GameplaySnapshot {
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
            timing: self.timing,
            windows: self.windows,
            health: self.health,
            break_progress: self.break_progress,
            failed: self.failed,
            tracking: self.tracking,
            pressed: self.pressed,
            keys: self.keys,
            spinner_progress: self.spinner_progress,
            spinner_angle: self.spinner_angle,
            spinner_rpm: self.spinner_rpm,
            hits: self.hits,
            last_hit: self.last_hit,
        }
    }
}
