//! What each guide says, in order. Written once for the three styles.
use crate::shortcuts::Command as Cmd;
use egui::Context;
use ritsu_contracts::interface::{InterfaceSettings, Slot};
use ritsu_lang::tr;

/// Where the player is, for the screens that have a guide.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    Home,
    Select,
    Queue,
    Mods,
    Launch,
    Results,
    Analysis,
    Replay,
    Settings,
    Library,
    Get,
    Profile,
    /// The two workshops.
    Skin,
    Interface,
    /// A screen edited in place, and one where nothing moves.
    Edit,
    EditOptions,
}

impl Place {
    #[cfg(test)]
    pub(super) const ALL: [Self; 16] = [
        Self::Home,
        Self::Select,
        Self::Queue,
        Self::Mods,
        Self::Launch,
        Self::Results,
        Self::Analysis,
        Self::Replay,
        Self::Settings,
        Self::Library,
        Self::Get,
        Self::Profile,
        Self::Skin,
        Self::Interface,
        Self::Edit,
        Self::EditOptions,
    ];
    /// Saved once its guide was seen.
    pub(super) fn id(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Select => "select",
            Self::Queue => "queue",
            Self::Mods => "mods",
            Self::Launch => "launch",
            Self::Results => "results",
            Self::Analysis => "analysis",
            Self::Replay => "replay",
            Self::Settings => "settings",
            Self::Library => "library",
            Self::Get => "get",
            Self::Profile => "profile",
            Self::Skin => "skin",
            Self::Interface => "interface",
            Self::Edit => "edit",
            Self::EditOptions => "edit_options",
        }
    }
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Home => tr("guide.home.name"),
            Self::Select => tr("guide.select.name"),
            Self::Queue => tr("guide.queue.name"),
            Self::Mods => tr("guide.mods.name"),
            Self::Launch => tr("guide.launch.name"),
            Self::Results => tr("guide.results.name"),
            Self::Analysis => tr("guide.analysis.name"),
            Self::Replay => tr("guide.replay.name"),
            Self::Settings => tr("guide.settings.name"),
            Self::Library => tr("guide.library.name"),
            Self::Get => tr("guide.get.name"),
            Self::Profile => tr("guide.profile.name"),
            Self::Skin => tr("guide.skin.name"),
            Self::Interface => tr("guide.interface.name"),
            Self::Edit | Self::EditOptions => tr("guide.edit.name"),
        }
    }
}

/// What the gestures of the player change.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Facts {
    pub place: Option<Place>,
    pub selected: usize,
    pub filter: (String, [u8; 2]),
    pub mods: Vec<String>,
    pub queued: usize,
    pub details: bool,
    /// The search over everything was opened, then closed.
    pub searched: bool,
    /// Typed in the settings.
    pub asked: String,
    /// The collection of the Library, and the lines chosen in it.
    pub node: Option<u64>,
    pub chosen: String,
    pub period: usize,
    /// The arrangement being edited, and the part chosen in it.
    pub sets: Option<Box<InterfaceSettings>>,
    pub part: Option<Slot>,
    /// Of the Skin Workshop.
    pub category: usize,
}

#[derive(Clone, Copy)]
pub(super) enum Shown {
    Command(Cmd),
    Key(&'static str),
    /// In quarter turns from the one that points up.
    Arrow(u8),
}
impl Shown {
    pub fn text(self, ctx: &Context) -> String {
        match self {
            Self::Command(command) => command.active(ctx).label(),
            Self::Key(name) => name.into(),
            Self::Arrow(_) => String::new(),
        }
    }
}

/// The gesture is done, compared with the start of the step.
type Done = fn(&Facts, &Facts) -> bool;

pub(super) struct Step {
    /// Marked by the screen. Several make one frame, none is a card alone.
    pub at: &'static [&'static str],
    title: &'static str,
    text: &'static str,
    pub keys: &'static [Shown],
    /// What to do in the hands-on style, which skips the steps without one.
    go: Option<(&'static str, Done)>,
    /// Ends the guide of a screen: asked last.
    pub last: bool,
    /// Place of its small card, in units of a 16:9 screen.
    pub card: Option<[f32; 2]>,
    /// Keys and what they do.
    pub table: &'static [(Shown, &'static str)],
}
impl Step {
    pub fn title(&self) -> &'static str {
        tr(self.title)
    }
    pub fn text(&self) -> &'static str {
        tr(self.text)
    }
    pub fn gesture(&self) -> Option<&'static str> {
        self.go.map(|(text, _)| tr(text))
    }
    pub fn done(&self, before: &Facts, now: &Facts) -> bool {
        self.go.is_some_and(|(_, done)| done(before, now))
    }
}

macro_rules! step {
    ($key:literal, [$($at:literal),*] $(, $field:ident: $value:expr)* $(,)?) => {
        #[allow(clippy::needless_update)]
        Step {
            $($field: $value,)*
            ..Step {
                at: &[$($at),*],
                title: concat!("guide.", $key, ".title"),
                text: concat!("guide.", $key, ".text"),
                keys: &[],
                go: None,
                last: false,
                card: None,
                table: &[],
            }
        }
    };
}

use Shown::{Arrow, Command as Keys, Key};

pub(super) fn steps(place: Place) -> &'static [Step] {
    match place {
        Place::Home => HOME,
        Place::Select => SELECT,
        Place::Queue => QUEUE,
        Place::Mods => MODS,
        Place::Launch => LAUNCH,
        Place::Results => RESULTS,
        Place::Analysis => ANALYSIS,
        Place::Replay => REPLAY,
        Place::Settings => SETTINGS,
        Place::Library => LIBRARY,
        Place::Get => GET,
        Place::Profile => PROFILE,
        Place::Skin => SKIN,
        Place::Interface => INTERFACE,
        Place::Edit => EDIT,
        Place::EditOptions => EDIT_OPTIONS,
    }
}

static HOME: &[Step] = &[
    step!("home.play", ["home.logo"], keys: &[Keys(Cmd::Play)], last: true,
        go: Some(("guide.home.play.go", |_, now| now.place == Some(Place::Select)))),
    step!("home.library", ["home.library"], keys: &[Keys(Cmd::OpenLibrary)]),
    step!("home.create", ["home.create"], keys: &[Keys(Cmd::Create)]),
    step!("home.resume", ["home.resume"], keys: &[Keys(Cmd::Continue)]),
    step!("home.find", ["bar.find"], keys: &[Keys(Cmd::Find)],
        go: Some(("guide.home.find.go", |_, now| now.searched))),
    step!("home.guide", ["bar.guide"], keys: &[Keys(Cmd::Guide)]),
];

static SELECT: &[Step] = &[
    step!("select.list", ["select.list"], keys: &[Arrow(0), Arrow(2)], card: Some([158., 34.]),
        go: Some(("guide.select.list.go", |a, b| a.selected != b.selected))),
    step!("select.filter", ["select.filter"], card: Some([108., 22.5]),
        go: Some(("guide.select.filter.go", |a, b| a.filter != b.filter))),
    step!("select.info", ["select.info"], card: Some([59., 7.])),
    step!("select.ranking", ["select.ranking"], card: Some([24., 82.]),
        go: Some(("guide.select.ranking.go", |_, now| now.details))),
    step!("select.mods", ["select.mods"], keys: &[Keys(Cmd::Mods)],
        go: Some(("guide.select.mods.go", |_, now| now.place == Some(Place::Mods)))),
    step!("select.play", ["select.logo"], keys: &[Keys(Cmd::Start)], last: true,
        go: Some(("guide.select.play.go", |_, now| now.place == Some(Place::Launch)))),
];

static QUEUE: &[Step] = &[
    step!("queue.add", ["queue.card"], keys: &[Keys(Cmd::QueueAdd)],
        go: Some(("guide.queue.add.go", |a, b| b.queued > a.queued))),
    step!("queue.next", ["queue.next"]),
    step!("queue.start", ["queue.start"], last: true,
        go: Some(("guide.queue.start.go", |_, now| now.place == Some(Place::Launch)))),
];

static MODS: &[Step] = &[
    step!("mods.columns", ["mods.column"], card: Some([69., 40.]),
        go: Some(("guide.mods.columns.go", |a, b| b.mods.len() > a.mods.len()))),
    step!("mods.presets", ["mods.presets"]),
    step!("mods.effects", ["mods.effects"]),
    step!("mods.customise", ["mods.customise"]),
    step!("mods.done", ["mods.done"], keys: &[Keys(Cmd::Mods)], last: true,
        go: Some(("guide.mods.done.go", |_, now| now.place != Some(Place::Mods)))),
];

static LAUNCH: &[Step] = &[
    step!("launch.look", ["launch.map"], card: Some([30., 40.])),
    step!("launch.quick", ["launch.quick"]),
    step!("launch.start", ["launch.start"], keys: &[Key("Enter")]),
    step!("launch.playing", [], card: Some([30., 58.]), table: &[
        (Keys(Cmd::Pause), "guide.launch.playing.pause"),
        (Key("Space"), "guide.launch.playing.skip"),
        (Keys(Cmd::Retry), "guide.launch.playing.retry"),
        (Keys(Cmd::Leaderboard), "guide.launch.playing.board"),
    ]),
];

static RESULTS: &[Step] = &[
    step!("results.score", ["results.score"]),
    step!("results.grade", ["results.grade"], keys: &[Key("A")],
        go: Some(("guide.results.grade.go", |_, now| now.place == Some(Place::Analysis)))),
    step!("results.mistakes", ["results.timeline"]),
    step!("results.after", ["results.retry", "results.watch"], keys: &[Keys(Cmd::Retry)]),
];

static ANALYSIS: &[Step] = &[
    step!("analysis.causes", ["analysis.causes"]),
    step!("analysis.each", ["analysis.each"], keys: &[Arrow(3), Arrow(1)]),
    step!("analysis.whole", ["analysis.whole"]),
];

static REPLAY: &[Step] = &[
    step!("replay.timeline", ["replay.timeline"]),
    step!("replay.controls", ["replay.controls"], keys: &[Keys(Cmd::Toggle)]),
    step!("replay.closer", ["replay.closer"]),
];

static SETTINGS: &[Step] = &[
    step!("settings.search", ["settings.search"],
        go: Some(("guide.settings.search.go", |a, b| a.asked != b.asked))),
    step!("settings.browse", ["settings.nav"]),
    step!("settings.change", ["settings.page"]),
];

static LIBRARY: &[Step] = &[
    step!("library.where", ["library.tree"], card: Some([34., 40.]),
        go: Some(("guide.library.where.go", |a, b| b.node.is_some() && a.node != b.node))),
    step!("library.list", ["library.rows"], card: Some([92., 26.]),
        go: Some(("guide.library.list.go", |a, b| a.chosen != b.chosen))),
    step!("library.details", ["library.details"]),
    step!("library.more", ["library.get"], keys: &[Keys(Cmd::GetBeatmaps)], card: Some([62., 78.])),
];

static GET: &[Step] = &[
    step!("get.search", ["get.search"]),
    step!("get.download", ["get.card"]),
    step!("get.into", ["get.into"]),
];

static PROFILE: &[Step] = &[
    step!("profile.chips", ["profile.chips"], card: Some([63., 14.])),
    step!("profile.numbers", ["profile.numbers"],
        go: Some(("guide.profile.numbers.go", |a, b| a.period != b.period))),
    step!("profile.mastery", ["profile.mastery"]),
    step!("profile.more", ["profile.tabs"], card: Some([82., 77.])),
];

static SKIN: &[Step] = &[
    step!("skin.yours", ["bench.picker"]),
    step!("skin.what", ["skin.categories"],
        go: Some(("guide.skin.what.go", |a, b| a.category != b.category))),
    step!("skin.change", ["skin.settings"]),
    step!("skin.live", ["skin.bar"]),
    step!("skin.compare", ["skin.compare"], keys: &[Key("F3")]),
];

static INTERFACE: &[Step] = &[
    step!("interface.screen", ["atelier.screens"]),
    step!("interface.move", ["atelier.part"],
        go: Some(("guide.interface.move.go", |a, b| a.sets != b.sets))),
    step!("interface.layers", ["atelier.layers"]),
    step!("interface.window", ["atelier.window"]),
    step!("interface.test", ["atelier.test"], keys: &[Key("F5")]),
];

static EDIT: &[Step] = &[
    step!("edit.move", ["edit.part"],
        go: Some(("guide.edit.move.go", |a, b| a.sets != b.sets))),
    step!("edit.look", ["edit.box"],
        go: Some(("guide.edit.look.go", |a, b| b.part.is_some() && a.sets != b.sets))),
    step!("edit.mess", ["edit.reset"]),
    step!("edit.further", ["edit.workshop"]),
    step!("edit.done", ["edit.done"], last: true,
        go: Some(("guide.edit.done.go", |_, now| now.place != Some(Place::Edit)))),
];

static EDIT_OPTIONS: &[Step] = &[
    step!("edit_options.change", ["edit.box"]),
    step!("edit_options.mess", ["edit.reset"]),
    step!("edit_options.done", ["edit.done"]),
];

#[cfg(test)]
pub(super) fn keys(step: &Step) -> Vec<&'static str> {
    let mut all = vec![step.title, step.text];
    all.extend(step.go.map(|(text, _)| text));
    all.extend(step.table.iter().map(|(_, text)| *text));
    all
}
