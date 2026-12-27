//! Every setting, in the order of the page: category, part, setting. A line
//! here is enough to draw it, find it, count it as changed and put it back.
//! Its texts are in the language files, under `set.<key>`.
use super::{Host, devices, profiles, tablet};
use egui::Rect;
use ritsu_contracts::{
    Action, CaptureMode, LocalAction, MouseConfinement, Performance, PrecalcAction, PrecalcMode,
    ProfileAction, RendererPreference, Settings,
    catalogue::Source,
    guide::Style,
    profiles::{
        Edit,
        page::{GradesView, Layout, ScoreRows, Section, Showcase},
    },
    run::{Before, Board, Element, Hud, Loading, Pace, Results, Resume, Under},
};
use ritsu_framework::ui::{
    drawing::{self, Drawing},
    kit::Slider,
};
use ritsu_lang::tr;

type Key = &'static str;

pub(super) struct Category {
    pub id: Key,
    pub group: Key,
    pub icon: Drawing,
    pub parts: &'static [Part],
    name: Key,
    words: Key,
}
pub(super) struct Part {
    pub id: Key,
    pub items: &'static [Item],
    name: Key,
    words: Key,
}
/// The setting it waits for, and whether that one is on.
type Need = (Key, fn(&Host) -> bool);

pub(super) struct Item {
    pub key: Key,
    pub kind: Kind,
    /// Hidden until this other one applies. A search still finds it, and names it.
    pub needs: Option<Need>,
    /// Absent on this system or in this state, even from the search.
    pub there: fn(&Host) -> bool,
    /// Shown, but it cannot be used now.
    pub ready: fn(&Host) -> bool,
    /// The screen it changes: seen through a lighter veil.
    pub screen: Option<super::Seen>,
    name: Key,
    note: Key,
    words: Key,
    hint: Key,
}

pub(super) type Flag = (fn(&Host) -> bool, fn(&mut Host, bool));
pub(super) type Press = (Key, fn(&mut Host));

pub(super) enum Kind {
    /// The same field, to read and to change.
    Switch(fn(&Settings) -> &bool, fn(&mut Settings) -> &mut bool),
    /// On or off, outside `Settings`: a rule of the profile, a choice of this visit.
    Flag(Flag),
    Number(Number),
    Pick(Pick),
    List(List),
    /// A text of `Settings`, saved once it is left.
    Text(
        fn(&Settings) -> &String,
        fn(&mut Settings) -> &mut String,
        usize,
    ),
    /// A text used by the buttons next to it.
    Draft(fn(&mut Host) -> &mut String, usize, &'static [Press]),
    Buttons(&'static [Press]),
    /// Asks in place before it acts. Question, then what was agreed to.
    Ask {
        button: Key,
        question: fn(&Host) -> String,
        yes: Key,
        go: fn(&mut Host),
    },
    Say(fn(&Host) -> String),
    Drawn(Drawn),
}
/// Drawn by hand, with its height in units for a width in units.
pub(super) struct Drawn {
    pub height: fn(&Host, f32) -> f32,
    pub draw: fn(&mut Host, &mut egui::Ui, Rect, f32),
}
pub(super) struct Number {
    pub at: fn(&Settings) -> f64,
    pub to: fn(&mut Settings, f64),
    slider: Slider<'static>,
    word: Option<(f64, Key)>,
}
impl Number {
    const fn new(
        at: fn(&Settings) -> f64,
        to: fn(&mut Settings, f64),
        slider: Slider<'static>,
    ) -> Self {
        Self {
            at,
            to,
            slider,
            word: None,
        }
    }
    const fn word(mut self, value: f64, key: Key) -> Self {
        self.word = Some((value, key));
        self
    }
    pub fn slider(&self) -> Slider<'static> {
        match self.word {
            Some((value, key)) => self.slider.word(value, tr(key)),
            None => self.slider,
        }
    }
}
pub(super) struct Pick {
    pub at: fn(&Settings) -> usize,
    pub to: fn(&mut Settings, usize),
    pub options: &'static [Key],
}
/// Options only known while it runs.
pub(super) struct List {
    pub options: fn(&Host) -> Vec<String>,
    pub at: fn(&Host) -> usize,
    pub to: fn(&mut Host, usize),
    /// The usual one. Without it, the choice is the player's own and never
    /// counts as changed.
    pub usual: Option<fn(&Host) -> usize>,
    /// It can be long: its own search, with the hint and the empty text.
    pub search: Option<(Key, Key)>,
}

/// A text, unless the file has none.
fn text(key: Key) -> Option<&'static str> {
    Some(tr(key)).filter(|text| *text != key)
}
impl Category {
    pub fn name(&self) -> &'static str {
        tr(self.name)
    }
    pub fn words(&self) -> &'static str {
        text(self.words).unwrap_or("")
    }
}
impl Part {
    pub fn name(&self) -> &'static str {
        tr(self.name)
    }
    pub fn words(&self) -> &'static str {
        text(self.words).unwrap_or("")
    }
    pub fn danger(&self) -> bool {
        self.id.starts_with("danger")
    }
}
impl Item {
    const fn needs(mut self, key: Key, on: fn(&Host) -> bool) -> Self {
        self.needs = Some((key, on));
        self
    }
    const fn there(mut self, there: fn(&Host) -> bool) -> Self {
        self.there = there;
        self
    }
    const fn ready(mut self, ready: fn(&Host) -> bool) -> Self {
        self.ready = ready;
        self
    }
    const fn on(mut self, screen: super::Seen) -> Self {
        self.screen = Some(screen);
        self
    }
    /// Absent for what is only drawn or said.
    pub fn name(&self) -> Option<&'static str> {
        text(self.name)
    }
    pub fn note(&self) -> Option<&'static str> {
        text(self.note)
    }
    pub fn words(&self) -> &'static str {
        text(self.words).unwrap_or("")
    }
    /// In its field while it is empty.
    pub fn hint(&self) -> Key {
        self.hint
    }
    pub fn applies(&self, host: &Host) -> bool {
        self.needs.is_none_or(|(_, on)| on(host))
    }
    /// The name of what must be turned on first.
    pub fn need(&self) -> &'static str {
        let key = self.needs.map_or("", |(key, _)| key);
        items()
            .find(|(_, _, item)| item.key == key)
            .and_then(|(_, _, item)| item.name())
            .unwrap_or("")
    }

    pub fn changed(&self, host: &Host) -> bool {
        let usual = &host.usual;
        match &self.kind {
            Kind::Switch(get, _) => get(&host.now) != get(usual),
            Kind::Number(n) => ((n.at)(&host.now) - (n.at)(usual)).abs() > 1e-6,
            Kind::Pick(p) => (p.at)(&host.now) != (p.at)(usual),
            Kind::List(l) => l.usual.is_some_and(|usual| (l.at)(host) != usual(host)),
            Kind::Text(get, ..) => get(&host.now) != get(usual),
            _ => false,
        }
    }
    pub fn restore(&self, host: &mut Host) {
        match &self.kind {
            Kind::Switch(get, field) => *field(&mut host.now) = *get(&host.usual),
            Kind::Number(n) => (n.to)(&mut host.now, (n.at)(&host.usual)),
            Kind::Pick(p) => (p.to)(&mut host.now, (p.at)(&host.usual)),
            Kind::List(l) => {
                if let Some(usual) = l.usual {
                    let row = usual(host);
                    (l.to)(host, row);
                }
            }
            Kind::Text(get, field, _) => field(&mut host.now).clone_from(get(&host.usual)),
            _ => {}
        }
    }
    /// Its value in words, for the search of the whole app.
    pub fn value(&self, host: &Host) -> String {
        let on = |on: bool| if on { tr("find.on") } else { tr("find.off") }.to_owned();
        match &self.kind {
            Kind::Switch(get, _) => on(*get(&host.now)),
            Kind::Number(n) => n.slider().text((n.at)(&host.now)),
            Kind::Pick(p) => tr(p.options[(p.at)(&host.now)]).into(),
            Kind::List(l) => {
                let mut options = (l.options)(host);
                let at = (l.at)(host);
                if at < options.len() {
                    options.swap_remove(at)
                } else {
                    String::new()
                }
            }
            _ => String::new(),
        }
    }
}

/// Every setting with where it is.
pub(super) fn items() -> impl Iterator<Item = (&'static Category, &'static Part, &'static Item)> {
    ALL.iter().flat_map(|category| {
        let parts = category.parts.iter();
        parts.flat_map(move |part| part.items.iter().map(move |item| (category, part, item)))
    })
}

macro_rules! category {
    ($id:literal, $group:literal, $icon:ident, $parts:expr) => {
        Category {
            id: $id,
            group: concat!("set.group.", $group),
            icon: drawing::$icon,
            parts: $parts,
            name: concat!("set.cat.", $id, ".name"),
            words: concat!("set.cat.", $id, ".words"),
        }
    };
}
macro_rules! part {
    ($id:literal, $items:expr) => {
        Part {
            id: $id,
            items: $items,
            name: concat!("set.part.", $id, ".name"),
            words: concat!("set.part.", $id, ".words"),
        }
    };
}
macro_rules! item {
    ($key:literal, $kind:expr) => {
        Item {
            key: $key,
            kind: $kind,
            needs: None,
            there: |_| true,
            ready: |_| true,
            screen: None,
            name: concat!("set.", $key, ".name"),
            note: concat!("set.", $key, ".note"),
            words: concat!("set.", $key, ".words"),
            hint: concat!("set.", $key, ".hint"),
        }
    };
}
macro_rules! switch {
    ($key:literal, $($field:tt)+) => { item!($key, Kind::Switch(|s| &s.$($field)+, |s| &mut s.$($field)+)) };
}
/// A section of the profile page.
macro_rules! section {
    ($key:literal, $section:ident) => {
        item!(
            $key,
            Kind::Switch(
                |s| s.profile.section(Section::$section),
                |s| s.profile.section_mut(Section::$section)
            )
        )
        .on(Seen::Profile)
    };
}
/// What the layout of the HUD in use shows.
macro_rules! element {
    ($key:literal, $element:ident) => {
        item!(
            $key,
            Kind::Flag((
                |h| h.now.hud_shows(super::parts::layout(h), Element::$element),
                |h, on| {
                    let layout = super::parts::layout(h);
                    h.now.show_in_hud(layout, Element::$element, on);
                }
            ))
        )
        .needs("hud", |h| h.now.show_hud)
        .on(Seen::Play)
    };
}
macro_rules! number {
    ($key:literal, $field:ident : $type:ty, $slider:expr) => {
        item!(
            $key,
            Kind::Number(Number::new(
                |s| round(s.$field as f64),
                |s, v| s.$field = v as $type,
                $slider
            ))
        )
    };
}
/// A share from 0 to 1.
macro_rules! percent {
    ($key:literal, $field:ident) => {
        number!($key, $field: f32, Slider::new("", 0., 1., 0.01).percent())
    };
}
const LOADING: [Loading; 3] = [Loading::Cover, Loading::Logo, Loading::Corner];
const RESULTS: [Results; 3] = [Results::Modern, Results::Lazer, Results::Stable];

macro_rules! pick {
    ($key:literal, $($field:ident).+, [$($value:expr => $name:literal),+ $(,)?]) => {
        item!($key, Kind::Pick(Pick {
            at: |s| [$($value),+].iter().position(|v| *v == s.$($field).+).unwrap_or(0),
            to: |s, row| s.$($field).+ = [$($value),+][row],
            options: &[$(concat!("set.", $key, ".", $name)),+],
        }))
    };
}
macro_rules! press {
    ($key:literal, [$($name:literal => $go:expr),+ $(,)?]) => {
        &[$((concat!("set.", $key, ".", $name), $go)),+]
    };
}
macro_rules! buttons {
    ($key:literal, [$($rest:tt)+]) => { item!($key, Kind::Buttons(press!($key, [$($rest)+]))) };
}
/// A value of the pen area, as a share of the surface.
macro_rules! tablet {
    ($key:literal, $at:expr, $to:expr, $min:literal, $max:literal) => {
        item!(
            $key,
            Kind::Number(Number::new(
                |s| {
                    let at: fn(&ritsu_contracts::TabletSettings) -> f32 = $at;
                    round(at(&s.tablet).into())
                },
                |s, v| {
                    let to: fn(&mut ritsu_contracts::TabletSettings, f32) = $to;
                    to(&mut s.tablet, v as f32)
                },
                Slider::new("", $min, $max, 0.5).decimals(2).suffix("%"),
            ))
        )
        .needs("tablet", tablet::on)
    };
}
/// One side of the frame the interface is drawn in.
macro_rules! side {
    ($key:literal, $field:ident, $axis:literal, $min:literal) => {
        item!(
            $key,
            Kind::Number(Number::new(
                |s| f64::from(s.$field[$axis]),
                |s, v| s.$field[$axis] = v as u8,
                Slider::new("", $min, 100., 1.).suffix("%"),
            ))
        )
    };
}
/// What Ritsu Rust does not have yet, in one paragraph.
macro_rules! later {
    ($key:literal) => {
        part!(
            "later",
            &[item!(
                $key,
                Kind::Say(|_| tr(concat!("set.", $key, ".words")).into())
            )]
        )
    };
}
/// `f32` values shown with all their digits otherwise.
fn round(value: f64) -> f64 {
    (value * 1e4).round() / 1e4
}

fn free(host: &Host) -> bool {
    host.local.manage && !host.local.busy
}
fn manage(host: &Host) -> bool {
    host.local.manage
}
fn local(host: &mut Host, action: LocalAction) {
    host.ask(Action::Local(action));
}
fn folder(title: Key) -> Option<std::path::PathBuf> {
    rfd::FileDialog::new().set_title(tr(title)).pick_folder()
}

const FPS: [u32; 14] = [
    0, 30, 60, 120, 144, 165, 240, 360, 480, 600, 720, 800, 900, 1000,
];
const SIZES: [[u32; 2]; 9] = [
    [800, 600],
    [1024, 768],
    [1280, 720],
    [1280, 800],
    [1366, 768],
    [1600, 900],
    [1920, 1080],
    [2560, 1440],
    [3840, 2160],
];
fn renderers() -> impl Iterator<Item = RendererPreference> {
    use RendererPreference::*;
    [Automatic, Vulkan, DirectX12, DirectX11]
        .into_iter()
        .filter(|api| match api {
            Automatic => true,
            Vulkan => !cfg!(target_os = "macos"),
            DirectX12 => cfg!(windows),
            DirectX11 => cfg!(all(windows, target_env = "msvc")),
        })
}
/// The presets, with the player's own limit when it is another.
fn limits(host: &Host) -> Vec<u32> {
    let mut all = FPS.to_vec();
    if !all.contains(&host.now.fps) {
        all.push(host.now.fps);
    }
    all
}

use super::Seen;
use ritsu_contracts::shelf::{Catalogue, Details, Rows, Spread};
use ritsu_contracts::song_select::{
    Best, Changes, ModBadges, ModKeys, ModList, Panels, StatsView, Titles,
};

pub(super) static ALL: &[Category] = &[
    category!("general", "you", GEAR, &[
        part!("quick", &[
            buttons!("setup", ["go" => |h| h.local.setup_requested = true]).ready(manage),
            buttons!("diagnostics", ["go" => |h| local(h, LocalAction::Diagnostics)]),
        ]),
        part!("language", &[
            item!("language", Kind::List(List {
                search: None,
                options: |_| ritsu_lang::all().map(|(_, name)| name.to_owned()).collect(),
                at: |h| ritsu_lang::all().position(|(code, _)| code == h.now.language).unwrap_or(0),
                to: |h, row| if let Some((code, _)) = ritsu_lang::all().nth(row) {
                    h.now.language = code.into();
                },
                usual: None,
            })),
            switch!("clock", clock_24h),
        ]),
        later!("later_general"),
    ]),
    category!("library", "you", FOLDER, &[
        part!("folders", &[
            buttons!("source", ["go" => |h| h.manage = true]).ready(|h| h.can_manage),
            buttons!("folder", ["go" => |h| local(h, LocalAction::Open)]),
            buttons!("extracted", ["go" => |h| if let Some(path) = folder("set.extracted.title") {
                h.ask(Action::Folder(path));
            }]).there(|h| !h.local.linked).ready(manage),
            buttons!("import", ["go" => |h| {
                let files = ["osu", "osz", "osk", "osr", "orr"];
                let dialog = rfd::FileDialog::new().add_filter(tr("set.import.kind"), &files);
                if let Some(paths) = dialog.pick_files() {
                    local(h, LocalAction::ImportFiles(paths));
                }
            }]).ready(|h| h.can_manage),
        ]),
        part!("downloads", &[
            pick!("catalogue", catalogue_source, [
                Source::Auto => "auto", Source::Torii => "torii", Source::Hinai => "hinai",
            ]),
            switch!("video", catalogue_video),
            switch!("explicit", catalogue_explicit),
        ]),
        later!("later_library"),
    ]),
    category!("profiles", "you", USER, &[
        part!("profile", &[
            item!("me", Kind::Drawn(Drawn { height: |_, _| 8.6, draw: profiles::me })),
            item!("rename", Kind::Draft(|h| &mut h.local.rename, 32, press!("rename", [
                "go" => |h| local(h, LocalAction::RenameProfile(h.local.rename.clone())),
            ]))).ready(|h| free(h) && profiles::renamed(h)),
            item!("country", Kind::Draft(|h| &mut h.local.country, 2, press!("country", [
                "go" => |h| local(h, LocalAction::ProfileEdit(Edit::Country(h.local.country.clone()))),
            ]))).ready(|h| free(h) && h.local.country != h.local.book.country),
            buttons!("picture", ["go" => |h| if let Some(path) = crate::choose_profile_image() {
                local(h, LocalAction::ProfilePicture(path));
            }]).ready(free),
            item!("others", Kind::Drawn(Drawn { height: profiles::others_height, draw: profiles::others }))
                .there(|h| profiles::others_height(h, 0.) > 0.),
            item!("create", Kind::Draft(|h| &mut h.local.name, 32, press!("create", [
                "go" => |h| local(h, LocalAction::Create(h.local.name.clone())),
                "stay" => |h| local(h, LocalAction::CreateTarget(h.local.name.clone())),
            ]))).ready(|h| free(h) && !h.local.name.trim().is_empty()),
            buttons!("speedrun", ["go" => |h| h.leave(Action::Speedrun)]).ready(free),
        ]),
        part!("switching", &[
            switch!("switching", automatic_profile),
            switch!("notify", notify_profile).needs("switching", |h| h.now.automatic_profile),
            item!("rules", Kind::Drawn(Drawn { height: profiles::rules_height, draw: profiles::rules }))
                .needs("switching", |h| h.now.automatic_profile),
        ]),
        part!("pp", &[
            pick!("playtime", drain_playtime, [false => "map", true => "drain"]),
            item!("all_ranked", Kind::Flag((|h| !h.local.book.ranked_only, |h, on| {
                local(h, LocalAction::ProfileEdit(Edit::RankedOnly(!on)));
            }))),
            item!("unranked_mods", Kind::Flag((|h| h.local.book.ignore_unranked_mods, |h, on| {
                local(h, LocalAction::ProfileEdit(Edit::IgnoreUnrankedMods(on)));
            }))).there(|h| h.local.book.ranked_only),
            item!("edited_maps", Kind::Flag((|h| !h.local.book.exclude_modified, |h, on| {
                local(h, LocalAction::ProfileEdit(Edit::ExcludeModified(!on)));
            }))).there(|h| !h.local.book.ranked_only),
            item!("assist", Kind::Flag((|h| h.local.book.assist, |h, on| {
                local(h, LocalAction::ProfileEdit(Edit::Assist(on)));
            }))),
            switch!("gray", gray_excluded),
            switch!("hit_accuracy", show_hit_accuracy),
        ]),
        part!("recordings", &[
            buttons!("import_replays", ["go" => |h| if let Some(path) = folder("set.import_replays.title") {
                local(h, LocalAction::ImportReplays(path));
            }]).ready(manage),
            buttons!("top_replays", ["go" => |h| local(h, LocalAction::ExportTop)]),
            buttons!("all_replays", ["go" => |h| local(h, LocalAction::ExportReplays)]),
        ]),
        part!("danger_profiles", &[
            item!("archive", Kind::Drawn(Drawn { height: profiles::archives_height, draw: profiles::archives }))
                .there(|h| profiles::archives_height(h, 0.) > 0.),
        ]),
        later!("later_profiles"),
    ]),
    category!("twitch", "you", CHAT, &[
        part!("connection", &[
            switch!("twitch", twitch.enabled),
            item!("channel", Kind::Text(|s| &s.twitch.channel, |s| &mut s.twitch.channel, 256)).needs("twitch", |h| h.now.twitch.enabled),
            item!("twitch_state", Kind::Say(super::twitch::state)).there(|h| h.now.twitch.enabled),
        ]),
        part!("requests", &[
            switch!("requests", twitch.open).needs("twitch", |h| h.now.twitch.enabled),
            item!("request_limit", Kind::Number(Number::new(
                |s| s.twitch.limit as f64, |s, v| s.twitch.limit = v as usize, Slider::new("", 1., 50., 1.),
            ))).needs("twitch", |h| h.now.twitch.enabled),
            item!("viewer_limit", Kind::Number(Number::new(
                |s| s.twitch.per_viewer as f64, |s, v| s.twitch.per_viewer = v as usize, Slider::new("", 1., 10., 1.),
            ))).needs("twitch", |h| h.now.twitch.enabled),
            item!("min_stars", Kind::Number(Number::new(
                |s| s.twitch.min_stars,
                |s, v| { s.twitch.min_stars = v; s.twitch.max_stars = s.twitch.max_stars.max(v); },
                Slider::new("", 0., 10., 0.1).decimals(1).suffix(" ★"),
            ))).needs("twitch", |h| h.now.twitch.enabled),
            item!("max_stars", Kind::Number(Number::new(
                |s| s.twitch.max_stars,
                |s, v| { s.twitch.max_stars = v; s.twitch.min_stars = s.twitch.min_stars.min(v); },
                Slider::new("", 0., 10., 0.1).decimals(1).suffix(" ★"),
            ).word(10., "set.max_stars.none"))).needs("twitch", |h| h.now.twitch.enabled),
        ]),
        part!("moderation", &[
            item!("blocked", Kind::Text(|s| &s.twitch.blocked, |s| &mut s.twitch.blocked, 4096)).needs("twitch", |h| h.now.twitch.enabled),
        ]),
    ]),
    category!("input", "game", KEYBOARD, &[
        part!("keys", &[item!("keys", Kind::Drawn(Drawn { height: |_, _| 6., draw: super::keys::configure }))]),
        part!("debounce", &[
            switch!("debounce", key_debounce),
            number!("threshold", key_debounce_ms: u32, Slider::new("", 1., 50., 1.).suffix(" ms"))
                .needs("debounce", |h| h.now.key_debounce),
        ]),
        part!("mouse", &[
            number!("sensitivity", sensitivity: f32, Slider::new("", 0.25, 3., 0.05).decimals(2).suffix("×")),
            pick!("confine", confine_mouse, [
                MouseConfinement::Never => "never",
                MouseConfinement::DuringGameplay => "playing",
                MouseConfinement::Always => "always",
            ]),
            switch!("clicks", mouse_buttons),
            switch!("wheel", disable_gameplay_volume_wheel),
        ]),
        part!("tablet", &[
            switch!("tablet", tablet.enabled).there(|_| cfg!(windows)),
            item!("tablet_state", Kind::Say(tablet::state)).there(|h| h.now.tablet.enabled || !cfg!(windows)),
            item!("tablet_area", Kind::Drawn(Drawn { height: tablet::height, draw: tablet::area })).needs("tablet", tablet::on),
            tablet!("tablet_width", |t| t.size[0], |t, v| tablet::resize(t, 0, v), 1., 100.),
            tablet!("tablet_height", |t| t.size[1], |t, v| tablet::resize(t, 1, v), 1., 100.),
            switch!("tablet_ratio", tablet.lock_ratio).needs("tablet", tablet::on),
            tablet!("tablet_x", |t| t.centre[0], |t, v| t.centre[0] = v, 0., 100.),
            tablet!("tablet_y", |t| t.centre[1], |t, v| t.centre[1] = v, 0., 100.),
            item!("tablet_rotation", Kind::Number(Number::new(
                |s| f64::from(s.tablet.rotation), |s, v| s.tablet.rotation = v as u16, Slider::new("", 0., 360., 1.).suffix("°"),
            ))).needs("tablet", tablet::on),
            buttons!("tablet_preset", ["full" => tablet::full, "game" => tablet::match_game])
                .needs("tablet", tablet::on),
            switch!("tablet_taps", tablet.disable_taps).needs("tablet", tablet::on),
            tablet!("tablet_pressure", |t| t.pressure, |t, v| t.pressure = v, 0., 100.)
                .needs("tablet", |h| tablet::on(h) && !h.now.tablet.disable_taps),
        ]),
        later!("later_input"),
    ]),
    category!("gameplay", "game", GAMEPAD, &[
        part!("background", &[
            percent!("dim", dim),
            percent!("blur", blur),
            switch!("lighten", lighten_breaks),
            switch!("red", low_health_red),
        ]),
        part!("beatmap", &[
            switch!("colours", beatmap_colours),
            percent!("normalisation", combo_normalisation).needs("colours", |h| h.now.beatmap_colours),
            switch!("lighting", hit_lighting),
        ]),
        part!("hitsounds", &[
            switch!("map_hitsounds", beatmap_hitsounds),
            switch!("ticks", slider_tick_sounds),
            percent!("separation", hitsound_separation),
            switch!("first_break", first_combo_break),
            switch!("constant", constant_hitsounds),
        ]),
        part!("cursor", &[
            number!("cursor_size", cursor_scale: f32, Slider::new("", 0.5, 2., 0.1).decimals(1).suffix("×")),
            switch!("cursor_auto", auto_cursor_size),
        ]),
        part!("pauses", &[
            switch!("hold_pause", hold_to_pause),
            switch!("pause_penalty", play.pause_penalty),
            switch!("confirm", confirm_long_attempts),
            switch!("skip", skip_breaks),
            switch!("skip_once", skip_once).needs("skip", |h| h.now.skip_breaks),
            switch!("skip_end", skip_to_end).needs("skip", |h| h.now.skip_breaks),
        ]),
        later!("later_gameplay"),
    ]),
    category!("modes", "game", TARGET, &[
        part!("osu", &[
            switch!("snake_in", snake_in),
            switch!("snake_out", snake_out),
            switch!("animations", hit_animations),
            switch!("trail", trail),
            switch!("ripples", cursor_ripples),
            switch!("border", playfield_border),
        ]),
        part!("taiko", &[
            switch!("taiko_animations", taiko_hit_animations),
            switch!("taiko_rate", taiko_rate_adjusted).needs("taiko_animations", |h| h.now.taiko_hit_animations),
        ]),
        part!("mania", &[
            number!("mania_speed", mania_scroll_speed: f32, Slider::new("", 1., 40., 0.1).decimals(1)),
            pick!("mania_direction", mania_scroll_up, [false => "down", true => "up"]),
            switch!("mania_colours", mania_timing_colours),
        ]),
    ]),
    category!("appearance", "look", BRUSH, &[
        part!("workshops", &[item!("workshops", Kind::Drawn(Drawn { height: |_, _| 8.6, draw: super::skin::workshops }))]),
        part!("skin", &[
            item!("skin", Kind::List(List {
                options: super::skin::names,
                at: super::skin::current,
                to: super::skin::choose,
                usual: None,
                search: Some(("set.skin.search", "set.skin.none")),
            })).ready(|h| h.can_manage),
            buttons!("skin_step", ["back" => |h| super::skin::step(h, false), "next" => |h| super::skin::step(h, true)])
                .there(|h| h.can_manage && h.skins.len() > 1),
            switch!("skin_pinned", cycle_pinned_skins),
            buttons!("skin_import", ["file" => super::skin::import_file, "folder" => super::skin::import_folder])
                .there(|h| h.can_manage),
            buttons!("skin_stable", ["go" => |h| if let Some(folder) = h.more_skins.clone() {
                local(h, LocalAction::IndexSkins(folder));
            }]).there(|h| h.can_manage && h.more_skins.is_some()),
            buttons!("skin_pin", ["go" => |h| h.ask(Action::PinSkin), "export" => super::skin::export])
                .there(|h| h.can_manage && super::skin::active(h).is_some_and(|s| !s.pinned)),
            buttons!("skin_unpin", ["go" => |h| h.ask(Action::PinSkin), "export" => super::skin::export])
                .there(|h| h.can_manage && super::skin::active(h).is_some_and(|s| s.pinned)),
            item!("skin_name", Kind::Draft(|h| &mut h.skin_name, 80, press!("skin_name", [
                "go" => |h| h.ask(Action::RenameSkin(h.skin_name.trim().to_owned())),
            ]))).there(|h| h.can_manage && super::skin::active(h).is_some()).ready(super::skin::renamed),
            item!("skin_remove", Kind::Ask {
                button: "set.skin_remove.go",
                question: super::skin::question,
                yes: "set.skin_remove.yes",
                go: |h| h.ask(Action::RemoveSkin),
            }).there(|h| h.can_manage && super::skin::active(h).is_some()),
            switch!("numbers", numbers),
        ]),
        part!("interface", &[
            item!("interface", Kind::List(List {
                search: None,
                options: |h| h.now.interface.names().map(Into::into).collect(),
                at: |h| h.now.interface.names().position(|name| name == h.now.interface.name()).unwrap_or(0),
                to: |h, row| {
                    let name = h.now.interface.names().nth(row).map(str::to_owned);
                    if let Some(name) = name {
                        h.now.choose_interface(&name);
                    }
                },
                usual: None,
            })),
        ]),
        part!("motion", &[
            switch!("reduce", reduce_motion),
            switch!("parallax", menu_parallax),
        ]),
        later!("later_appearance"),
    ]),
    category!("screens", "look", LAYOUT, &[
        part!("menus", &[
            pick!("menu_buttons", menu_stacked, [false => "side", true => "stacked"]).on(Seen::Home),
            switch!("toolbar", hide_toolbar).on(Seen::Home),
            item!("exit_hold", Kind::Number(Number::new(
                |s| f64::from(s.exit_hold_ms),
                |s, v| s.exit_hold_ms = v as u16,
                Slider::new("", 0., 500., 50.).suffix(" ms"),
            ).word(0., "set.exit_hold.ask"))),
            switch!("tips", menu_tips).on(Seen::Home),
            switch!("menu_motion", menu_motion).on(Seen::Home),
            switch!("guides", guides.open),
            pick!("guide_style", guides.style, [Style::Steps => "steps", Style::All => "all", Style::Try => "try"]),
            buttons!("guides_again", ["go" => |h| h.forget_guides = true]),
        ]),
        part!("select", &[
            pick!("panels", song_select.panels, [Panels::Slanted => "slanted", Panels::Classic => "classic"]).on(Seen::Select),
            pick!("stats", song_select.stats, [
                StatsView::Swap => "swap", StatsView::Keep => "keep", StatsView::Open => "open",
            ]).on(Seen::Select),
            pick!("changes", song_select.changes, [
                Changes::Both => "both", Changes::Difference => "difference", Changes::Colour => "colour",
            ]).on(Seen::Select),
            pick!("best", song_select.best, [
                Best::Follow => "follow", Best::Accuracy => "accuracy", Best::Pp => "pp", Best::Score => "score",
            ]).on(Seen::Select),
            pick!("titles", song_select.titles, [
                Titles::Colour => "colour", Titles::Panel => "panel", Titles::Border => "border",
            ]).on(Seen::Select),
            pick!("random", random_sets, [false => "difficulty", true => "set"]),
            switch!("converted", show_converted).on(Seen::Select),
            switch!("expand", expand_all_groups).on(Seen::Select),
            percent!("select_blur", select_blur).on(Seen::Select),
        ]),
        part!("mods", &[
            pick!("mod_list", song_select.mod_list, [
                ModList::Detailed => "detailed", ModList::Compact => "compact", ModList::Tiles => "tiles",
            ]).on(Seen::Mods),
            pick!("mod_badges", song_select.mod_badges, [
                ModBadges::Both => "both", ModBadges::Icon => "icon", ModBadges::Text => "text",
            ]).on(Seen::Mods),
            pick!("mod_keys", song_select.mod_keys, [ModKeys::Classic => "classic", ModKeys::Sequential => "sequential"]).on(Seen::Mods),
            switch!("mod_search", song_select.mod_search).on(Seen::Mods),
            switch!("mod_effects", song_select.mod_effects).on(Seen::Mods),
        ]),
        part!("lists", &[
            pick!("list_rows", library.rows, [
                Rows::Comfortable => "comfortable", Rows::Compact => "compact", Rows::Cards => "cards",
            ]).on(Seen::Library),
            pick!("list_spread", library.spread, [Spread::Marks => "marks", Spread::Range => "range"]).on(Seen::Library),
            pick!("list_grouped", library.grouped, [false => "single", true => "set"]).on(Seen::Library),
            pick!("list_details", library.details, [Details::Side => "side", Details::Under => "under"]).on(Seen::Library),
            pick!("list_catalogue", library.catalogue, [Catalogue::Cards => "cards", Catalogue::List => "list"]).on(Seen::Get),
        ]),
        part!("profile_page", &[
            pick!("profile_layout", profile.layout, [
                Layout::Page => "page", Layout::Progress => "progress", Layout::Card => "card", Layout::Journal => "journal",
            ]).on(Seen::Profile),
            pick!("profile_first", profile.performance_first, [false => "rank", true => "pp"]).on(Seen::Profile),
            pick!("profile_showcase", profile.showcase, [
                Showcase::Highest => "highest", Showcase::Closest => "closest", Showcase::Hidden => "hidden",
            ]).on(Seen::Profile),
            pick!("profile_grades", profile.grades, [GradesView::Badges => "badges", GradesView::Bars => "bars"]).on(Seen::Profile),
            pick!("profile_rows", profile.rows, [ScoreRows::Detailed => "detailed", ScoreRows::Compact => "compact"]).on(Seen::Profile),
            switch!("profile_coloured", profile.coloured).on(Seen::Profile),
            section!("profile_scores", Scores),
            section!("profile_mastery", Mastery),
            section!("profile_history", History),
            section!("profile_changes", Changes),
            section!("profile_goals", Goals),
            section!("profile_ranking", Ranking),
        ]),
        part!("playing", &[
            switch!("hud", show_hud).on(Seen::Play),
            pick!("hud_layout", play.hud, [
                Hud::Lazer => "lazer", Hud::Centred => "centred", Hud::Focus => "focus", Hud::Stable => "stable",
            ]).needs("hud", |h| h.now.show_hud).on(Seen::Play),
            switch!("skin_hud", play.skin_hud).needs("hud", |h| h.now.show_hud).on(Seen::Play),
            switch!("hud_rests", play.hud_rests).needs("hud", |h| h.now.show_hud).on(Seen::Play),
            element!("hud_score", Score),
            element!("hud_accuracy", Accuracy),
            element!("hud_combo", Combo),
            element!("hud_health", Health),
            element!("hud_progression", Progress),
            element!("hud_timing", Timing),
            element!("hud_mods", Mods),
            element!("hud_pp", Pp),
            element!("hud_pp_table", PpTable),
            element!("hud_grade", Grade),
            element!("hud_ur", UnstableRate),
            element!("hud_judgements", Judgements),
            element!("hud_stars", Stars),
            element!("hud_bpm", Bpm),
            element!("hud_clicks", Clicks),
            switch!("hud_progress", progress_above_skin).needs("hud", |h| h.now.show_hud).on(Seen::Play),
            switch!("hud_keys", show_keys).needs("hud", |h| h.now.show_hud).on(Seen::Play),
        ]),
        part!("before", &[
            item!("loading", Kind::Pick(Pick {
                at: |s| LOADING.iter().position(|v| *v == s.loading()).unwrap_or(0),
                to: |s, row| s.set_loading(LOADING[row]),
                options: &["set.loading.cover", "set.loading.logo", "set.loading.corner"],
            })),
            pick!("before", play.before, [
                Before::Score => "score", Before::Graph => "graph", Before::Both => "both", Before::Nothing => "nothing",
            ]),
            switch!("quick_edge", play.quick_edge),
            switch!("start_key", play.start_key),
        ]),
        part!("during", &[
            pick!("board", play.board, [Board::Compact => "compact", Board::Full => "full", Board::Hidden => "hidden"])
                .needs("hud", |h| h.now.show_hud).on(Seen::Play),
            pick!("pace", play.pace, [Pace::Breaks => "breaks", Pace::Always => "always", Pace::Never => "never"])
                .needs("hud", |h| h.now.show_hud).on(Seen::Play),
            switch!("break_details", play.break_details).on(Seen::Play),
            switch!("pause_details", play.pause_details).on(Seen::Play),
            pick!("resume", play.resume, [Resume::Cursor => "cursor", Resume::Countdown => "countdown"]).on(Seen::Play),
        ]),
        part!("after", &[
            item!("results_layout", Kind::Pick(Pick {
                at: |s| RESULTS.iter().position(|v| *v == s.results()).unwrap_or(0),
                to: |s, row| s.set_results(RESULTS[row]),
                options: &["set.results_layout.modern", "set.results_layout.lazer", "set.results_layout.stable"],
            })),
            pick!("against", play.last_attempt, [false => "best", true => "last"]),
            pick!("under", play.under, [
                Under::Timeline => "timeline", Under::Timing => "timing", Under::Nothing => "nothing",
            ]),
            switch!("next_up", play.next_up),
        ]),
        part!("replays", &[switch!("replay_settings", show_replay_settings).on(Seen::Play)]),
        later!("later_screens"),
    ]),
    category!("audio", "look", SOUND, &[
        part!("volume", &[
            percent!("master", master),
            percent!("inactive", inactive_master),
            percent!("music", music),
            percent!("preview", preview_volume),
            percent!("effects", effects),
            percent!("hitsound", hitsound_volume),
        ]),
        part!("devices", &[
            item!("output", Kind::List(List {
                search: None,
                options: devices::names,
                at: devices::current,
                to: devices::choose,
                usual: Some(|_| 0),
            })),
            buttons!("refresh", ["go" => |h| h.devices.scan()]),
            item!("output_state", Kind::Say(devices::state)),
            item!("buffer", Kind::List(List {
                search: None,
                options: |_| ritsu_framework::output::BUFFER_SIZES.into_iter().map(devices::buffer).collect(),
                at: |h| ritsu_framework::output::BUFFER_SIZES.iter().position(|n| *n == h.now.audio_buffer).unwrap_or(0),
                to: |h, row| h.now.audio_buffer = ritsu_framework::output::BUFFER_SIZES[row],
                usual: Some(|h| {
                    let mut all = ritsu_framework::output::BUFFER_SIZES.iter();
                    all.position(|n| *n == h.usual.audio_buffer).unwrap_or(0)
                }),
            })),
        ]),
        part!("offset", &[number!("offset", offset_ms: i32, Slider::new("", -300., 300., 1.).suffix(" ms"))]),
        later!("later_audio"),
    ]),
    category!("graphics", "look", MONITOR, &[
        part!("display", &[
            switch!("fullscreen", fullscreen),
            switch!("minimise", minimise_unfocused).needs("fullscreen", |h| h.now.fullscreen),
            item!("resolution", Kind::List(List {
                search: None,
                options: |h| {
                    let mut all = vec![tr("set.resolution.system").to_owned()];
                    all.extend(sizes(h).iter().map(|[w, h]| format!("{w} × {h}")));
                    all
                },
                at: |h| h.now.window_size.and_then(|size| sizes(h).iter().position(|s| *s == size)).map_or(0, |i| i + 1),
                to: |h, row| h.now.window_size = row.checked_sub(1).map(|row| sizes(h)[row]),
                usual: Some(|_| 0),
            })).there(|h| !h.now.fullscreen),
            number!("scaling", ui_scale: f32, Slider::new("", 0.75, 1.5, 0.05).percent()),
        ]),
        part!("frame", &[
            switch!("frame", screen_scaling),
            side!("frame_width", screen_size, 0, 50.).needs("frame", |h| h.now.screen_scaling),
            side!("frame_height", screen_size, 1, 50.).needs("frame", |h| h.now.screen_scaling),
            side!("frame_x", screen_anchor, 0, 0.)
                .needs("frame_width", |h| h.now.screen_scaling && h.now.screen_size[0] < 100),
            side!("frame_y", screen_anchor, 1, 0.)
                .needs("frame_height", |h| h.now.screen_scaling && h.now.screen_size[1] < 100),
        ]),
        part!("playfield", &[
            number!("playfield", playfield_scale: u8, Slider::new("", 50., 100., 1.).suffix("%")).on(Seen::Play),
            number!("playfield_x", playfield_x: u8, Slider::new("", 0., 100., 1.).suffix("%"))
                .needs("playfield", |h| h.now.playfield_scale < 100).on(Seen::Play),
            number!("playfield_y", playfield_y: u8, Slider::new("", 0., 100., 1.).suffix("%"))
                .needs("playfield", |h| h.now.playfield_scale < 100).on(Seen::Play),
        ]),
        part!("renderer", &[
            item!("renderer", Kind::List(List {
                search: None,
                options: |_| renderers().map(renderer).collect(),
                at: |h| renderers().position(|api| api == h.now.renderer).unwrap_or(0),
                to: |h, row| if let Some(api) = renderers().nth(row) { h.now.renderer = api },
                usual: Some(|_| 0),
            })),
            item!("renderer_state", Kind::Say(|_| {
                ritsu_lang::fill("set.renderer.now", &[("name", &ritsu_framework::render::active_backend())])
            })),
            switch!("vsync", vsync),
            item!("fps", Kind::List(List {
                search: None,
                options: |h| limits(h).into_iter().map(|fps| match fps {
                    0 => tr("set.fps.none").to_owned(),
                    fps => format!("{fps} FPS"),
                }).collect(),
                at: |h| limits(h).iter().position(|fps| *fps == h.now.fps).unwrap_or(0),
                to: |h, row| h.now.fps = limits(h)[row],
                usual: Some(|_| 0),
            })).there(|h| !h.now.vsync),
            number!("fps_exact", fps: u32, Slider::new("", 30., 1000., 1.).suffix(" FPS"))
                .there(|h| !h.now.vsync && h.now.fps > 0),
            switch!("precise", precise_limiter).there(|h| !h.now.vsync && h.now.fps == 1000),
            pick!("performance", performance, [
                Performance::Off => "off",
                Performance::Fps => "fps",
                Performance::Basic => "basic",
                Performance::Advanced => "advanced",
            ]),
        ]),
        later!("later_graphics"),
    ]),
    category!("maintenance", "system", WRENCH, &[
        part!("maxpp", &[
            pick!("precalc", precalc_mode, [
                PrecalcMode::Active => "active", PrecalcMode::Auto => "auto", PrecalcMode::Full => "full",
            ]),
            item!("workers", Kind::Number(Number::new(
                |s| s.precalc_workers as f64,
                |s, v| s.precalc_workers = v as usize,
                Slider::new("", 0., ritsu_contracts::MAX_PRECALC_WORKERS as f64, 1.),
            ).word(0., "set.workers.auto"))),
            item!("precalc_state", Kind::Drawn(Drawn { height: super::precalc::height, draw: super::precalc::draw }))
                .there(|h| super::precalc::height(h, 0.) > 0.),
            buttons!("grid", ["go" => |h| h.ask(Action::Precalc(PrecalcAction::Start))])
                .there(|h| !h.precalc.paused && !h.precalc.running),
            buttons!("grid_pause", ["go" => |h| h.ask(Action::Precalc(PrecalcAction::Pause))])
                .there(|h| !h.precalc.paused && h.precalc.running),
            buttons!("grid_resume", ["go" => |h| h.ask(Action::Precalc(PrecalcAction::Resume))])
                .there(|h| h.precalc.paused),
            item!("grid_clear", Kind::Ask {
                button: "set.grid_clear.go",
                question: |_| tr("set.grid_clear.question").into(),
                yes: "set.grid_clear.yes",
                go: |h| h.ask(Action::Precalc(PrecalcAction::Clear)),
            }).ready(|h| !h.precalc.running || h.precalc.paused),
        ]),
        part!("data", &[
            buttons!("statistics", ["go" => |h| local(h, LocalAction::RebuildStatistics)]).ready(free),
            buttons!("ratings", ["go" => |h| local(h, LocalAction::Ratings)]).ready(manage),
            buttons!("hidden_maps", ["go" => |h| local(h, LocalAction::RestoreDifficulties)]).ready(free),
            buttons!("hidden_skins", ["go" => |h| local(h, LocalAction::RestoreSkins)]).ready(free),
        ]),
        part!("presets", &[
            buttons!("presets", [
                "import" => |h| if let Some(path) = presets().pick_file() {
                    local(h, LocalAction::ImportPresets(path));
                },
                "export" => |h| if let Some(path) = presets().set_file_name("ritsu-mod-presets.json").save_file() {
                    local(h, LocalAction::ExportPresets(path));
                },
            ]).ready(free),
            buttons!("presets_back", ["go" => |h| local(h, LocalAction::RestorePresets)]).ready(free),
        ]),
        part!("danger_data", &[
            item!("offsets", Kind::Ask {
                button: "set.offsets.go",
                question: |_| tr("set.offsets.question").into(),
                yes: "set.offsets.yes",
                go: |h| local(h, LocalAction::Offsets),
            }).ready(manage),
        ]),
        later!("later_maintenance"),
    ]),
    category!("debug", "system", CALCULATOR, &[
        part!("miss", &[item!("miss", Kind::Drawn(Drawn { height: super::misses::height, draw: super::misses::draw }))]),
        part!("profiler", &[
            item!("profiler_state", Kind::Say(super::profiler::state)),
            item!("gpu", Kind::Flag((|h| h.gpu, |h, on| h.gpu = on))).there(|_| cfg!(windows)),
            buttons!("record", [
                "go" => |h| record(h, CaptureMode::Continuous),
                "timed" => |h| record(h, CaptureMode::Timed),
                "spikes" => |h| record(h, CaptureMode::Spikes),
            ]).there(super::profiler::idle),
            buttons!("record_stop", ["go" => |h| h.ask(Action::Profile(ProfileAction::Stop))])
                .there(|h| h.status.active.is_some()),
            buttons!("reports", ["go" => |h| h.ask(Action::Profile(ProfileAction::Open))]).there(|_| cfg!(windows)),
        ]),
        part!("benchmark", &[
            item!("bench_map", Kind::Flag((|h| h.bench_selected && h.status.map_available, |h, on| h.bench_selected = on)))
                .there(|h| super::profiler::windows(h) && h.status.map_available),
            item!("bench_replay", Kind::Flag((|h| h.bench_recorded, |h, on| h.bench_recorded = on)))
                .there(|h| super::profiler::windows(h) && h.bench_selected && h.status.replay_available),
            item!("bench_twice", Kind::Flag((|h| h.bench_repeat, |h, on| h.bench_repeat = on))).there(super::profiler::windows),
            buttons!("bench", ["go" => super::profiler::compare]).there(super::profiler::windows)
                .ready(|h| h.status.active.is_none() && !h.status.exporting),
            buttons!("bench_cancel", ["go" => |h| h.ask(Action::Profile(ProfileAction::CancelComparison))])
                .there(|h| h.status.comparing),
            item!("bench_state", Kind::Say(|h| h.status.comparison_message.clone()))
                .there(|h| !h.status.comparison_message.is_empty()),
            buttons!("bench_folder", ["go" => |h| h.ask(Action::Profile(ProfileAction::OpenComparison))])
                .there(|_| cfg!(windows)),
        ]),
        later!("later_debug"),
    ]),
];

fn record(host: &mut Host, mode: CaptureMode) {
    host.ask(Action::Profile(ProfileAction::Start(mode, host.gpu)));
}
fn presets() -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter(tr("set.presets.name"), &["json"])
}
fn renderer(api: RendererPreference) -> String {
    match api {
        RendererPreference::Automatic => tr("set.renderer.auto").into(),
        RendererPreference::DirectX11 => tr("set.renderer.dx11").into(),
        api => api.label().into(),
    }
}
/// The usual sizes, with the player's own when it is another.
fn sizes(host: &Host) -> Vec<[u32; 2]> {
    let mut all = SIZES.to_vec();
    all.extend(host.now.window_size.filter(|size| !SIZES.contains(size)));
    all
}
