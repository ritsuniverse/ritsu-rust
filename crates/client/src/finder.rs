//! Search and commands (Ctrl+K): screens, beatmaps, settings and commands in
//! one list. Commands come from RitsuCommandPalette and its families (MIT).
//!
//! The search finds and shows. Whoever opened it gives the rows, answers the
//! commands that ask something, and runs what is chosen.
mod draw;
mod index;
mod rank;
#[cfg(test)]
mod tests;
pub(crate) mod words;

pub use crate::results::grouped;
pub(crate) use draw::marked;
pub use index::{Do, difficulty};
use rank::{Folded, Query};
use ritsu_contracts::{
    MapInfo,
    profiles::{PlayConfig, Ruleset},
};
use ritsu_framework::ui::drawing::{self, Drawing};
use ritsu_lang::{count, fill, tr};
pub use words::fold;
pub(crate) use words::same;

/// Rows of an answer drawn at once.
const MOST: usize = 60;
/// Recent choices remembered, and shown.
const RECENT: usize = 8;
const RECENT_SHOWN: usize = 3;
/// What the search offers before anything is typed.
const START: [&str; 9] = [
    "go:select",
    "go:library",
    "go:get",
    "go:queue",
    "go:profile",
    "go:settings",
    "go:skin",
    "go:interface",
    "go:home",
];
const START_ROWS: usize = 9;
const START_COMMANDS: [&str; 3] = ["do:play", "do:random", "/queue add"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Group {
    #[default]
    Commands,
    Places,
    Maps,
    Settings,
}
impl Group {
    fn title(self) -> &'static str {
        match self {
            Self::Commands => tr("find.commands"),
            Self::Places => tr("find.places"),
            Self::Maps => tr("find.maps"),
            Self::Settings => tr("find.settings"),
        }
    }
}

/// What stands before the name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Icon {
    Drawing(Drawing),
    /// The background of a beatmap, by its row in the library.
    Map(usize),
    Grade(&'static str),
}

/// What a command expects after its name.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Takes {
    #[default]
    Nothing,
    /// One of its rows. They are asked for once, then narrowed here.
    Choice,
    /// A value. Its rows are asked for again after each letter.
    Value,
    /// A difficulty of the library, found here.
    Map,
}

/// What choosing a row does.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Run {
    #[default]
    Nothing,
    /// Something of the client: a screen, the music, the top bar.
    Client(Do),
    /// Select this row of the library.
    Map(usize),
    /// Open the settings there: category, then name.
    Setting(&'static str, &'static str),
    /// Open the settings with this search.
    FindSetting(String),
    /// A command, and what was typed after it.
    Command(&'static str, String),
    /// A row of the last answer, by the number its giver chose.
    Choice(usize),
    /// Look for this text in Song Select.
    Here(String),
    /// Look for it in the online catalogue.
    Online(String),
}

/// The mods of a play, as `Row::chips` wants them.
pub fn codes(config: &PlayConfig) -> Vec<String> {
    config.codes().into_iter().map(Into::into).collect()
}

/// How long ago something was, in words.
pub fn ago(seconds: u64) -> String {
    crate::menu::ago(seconds)
}

/// One thing that can be found.
#[derive(Clone, Debug)]
pub struct Row {
    /// Stays the same from one opening to the next.
    pub id: String,
    pub group: Group,
    pub name: String,
    pub note: String,
    /// Other words that find it, never shown.
    pub words: String,
    pub icon: Icon,
    /// Mods, by code.
    pub chips: Vec<String>,
    /// Lowest and highest rating.
    pub stars: Option<[f64; 2]>,
    pub value: String,
    pub key: String,
    /// Typed after a slash.
    pub command: Option<&'static str>,
    pub takes: Takes,
    /// What it takes, as written in the list of commands.
    pub hint: &'static str,
    /// Why it cannot be used now.
    pub why: String,
    /// Moves it up, in place of what its group gives.
    pub lift: Option<f32>,
    /// Text to type for the player instead of running something.
    pub types: String,
    /// The search stays open.
    pub keep: bool,
    /// Asks for Enter twice, because it removes something.
    pub sure: bool,
    /// The screen the player is on: not worth offering before they type.
    pub here: bool,
    /// Another gesture: a right click marks this score.
    pub marks: bool,
    pub run: Run,
    /// Made by the search: leave the default.
    pub folded: Folded,
}
impl Row {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            icon: Icon::Drawing(drawing::DOTS),
            group: Group::Commands,
            note: String::new(),
            words: String::new(),
            chips: vec![],
            stars: None,
            value: String::new(),
            key: String::new(),
            command: None,
            takes: Takes::Nothing,
            hint: "",
            why: String::new(),
            lift: None,
            types: String::new(),
            keep: false,
            sure: false,
            here: false,
            marks: false,
            run: Run::Nothing,
            folded: Folded::default(),
        }
    }
    /// To compare, once everything else is set.
    fn ready(mut self) -> Self {
        self.folded = Folded::of(&self);
        self
    }
    /// Nothing happens when it is chosen.
    fn idle(&self) -> bool {
        self.run == Run::Nothing && self.types.is_empty()
    }
    /// In gray: unlike a result, it says why there is none.
    fn off(&self) -> bool {
        !self.why.is_empty()
    }
    /// A reason, in place of results.
    pub fn reason(name: impl Into<String>, note: impl Into<String>) -> Self {
        let name = name.into();
        Self {
            why: name.clone(),
            note: note.into(),
            ..Self::new("reason", name)
        }
    }

    /// How a command is shown: by what it does, or by its name in their list.
    fn shown(&self, slash: bool) -> Self {
        let mut row = self.clone();
        if let Some(command) = self.command {
            let typed = format!("/{command}");
            if slash {
                row.note = std::mem::replace(&mut row.name, typed.clone());
                if !self.hint.is_empty() {
                    row.value = self.hint.into();
                }
            } else {
                row.key.clone_from(&typed);
            }
            if self.takes != Takes::Nothing {
                row.types = format!("{typed} ");
            }
        }
        if self.off() {
            row.value.clone_from(&self.why);
            row.types.clear();
            row.run = Run::Nothing;
        }
        row
    }
}

/// Lines to draw over the time of a beatmap.
#[derive(Clone, Debug, Default)]
pub struct Graph {
    pub lines: Vec<(String, Vec<f64>)>,
    /// Seconds from one point to the next.
    pub step: f64,
}

/// What a command answers.
#[derive(Clone, Debug, Default)]
pub struct Sheet {
    pub title: String,
    pub rows: Vec<Row>,
    pub graph: Option<Graph>,
}

/// What the search needs from the one who opened it.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The rows of this command, for `answer`.
    Ask(&'static str, String),
    /// Then `close`, `say`, `answer` or `renew`.
    Run { run: Run, keep: bool },
    /// Marks this score, or takes its mark away. Then `renew`.
    Mark(Run),
}

#[derive(Default)]
struct Section {
    title: String,
    rows: Vec<Row>,
}

#[derive(Default)]
pub struct Finder {
    open: bool,
    /// Over a paused play, where only the settings can open.
    paused: bool,
    text: String,
    /// What was typed before a row wrote the text. Escape goes back to it.
    before: Option<String>,
    /// The command a row entered, even if others start with the same words.
    entered: Option<&'static str>,
    rows: Vec<Row>,
    maps: index::Maps,
    /// The command and the text its answer belongs to.
    asked: Option<(&'static str, String)>,
    /// The answer has not come yet.
    waiting: bool,
    sheet: Sheet,
    /// A result over the list, until Escape or another letter.
    over: Option<Sheet>,
    sections: Vec<Section>,
    /// Parts to mark in the names.
    marked: Vec<String>,
    at: usize,
    /// Enter was pressed once on something that asks twice.
    armed: bool,
    error: String,
    /// The lists must be made again.
    stale: bool,
    recent: Vec<String>,
    /// The text was written for the player: the cursor goes after it.
    moved_end: bool,
    back_to_top: bool,
    picture: draw::Picture,
}

impl Finder {
    pub fn is_open(&self) -> bool {
        self.open
    }
    /// The beatmaps that can be found. Free while the library stays the same.
    pub fn sync(&mut self, maps: &[MapInfo], revision: u64, mode: Ruleset) {
        self.maps.sync(maps, revision, mode);
    }
    /// With everything that can be found, except the beatmaps.
    pub fn open(&mut self, rows: Vec<Row>, recent: Vec<String>, paused: bool) {
        *self = Self {
            open: true,
            paused,
            rows: rows.into_iter().map(Row::ready).collect(),
            maps: std::mem::take(&mut self.maps),
            stale: true,
            recent,
            ..Self::default()
        };
    }
    pub fn close(&mut self) {
        self.open = false;
        self.rows.clear();
        self.sections.clear();
        self.over = None;
        self.sheet = Sheet::default();
    }
    /// Types this for the player.
    pub fn write(&mut self, text: &str) {
        self.text = text.into();
        self.before = None;
        self.moved_end = true;
        self.retyped();
    }
    /// Something changed, and the search stays open.
    pub fn renew(&mut self, rows: Vec<Row>) {
        self.rows = rows.into_iter().map(Row::ready).collect();
        self.asked = None;
        self.stale = true;
    }
    /// Something behind the last answer changed.
    pub fn ask_again(&mut self) {
        self.asked = None;
        self.stale = true;
    }
    pub fn say(&mut self, error: String) {
        self.error = error;
    }
    /// To the last `Ask`, or to a row that was run.
    pub fn answer(&mut self, sheet: Sheet) {
        let mut sheet = sheet;
        sheet.rows = sheet.rows.into_iter().map(Row::ready).collect();
        if self.waiting {
            self.waiting = false;
            self.sheet = sheet;
        } else {
            self.at = 0;
            self.back_to_top = true;
            self.over = Some(sheet);
        }
        self.stale = true;
    }
    /// Newest first, to keep for the next opening.
    pub fn recent(&self) -> &[String] {
        &self.recent
    }

    fn retyped(&mut self) {
        self.over = None;
        self.error.clear();
        self.armed = false;
        self.at = 0;
        self.stale = true;
        self.back_to_top = true;
        if self.text.is_empty() {
            self.before = None;
        }
        let entered = |name: &&str| starts(&self.text, name) == Some(true);
        self.entered = self.entered.filter(|name| entered(name));
    }

    fn shown(&self) -> impl Iterator<Item = &Row> {
        self.sections.iter().flat_map(|section| &section.rows)
    }
    fn count(&self) -> usize {
        self.sections.iter().map(|section| section.rows.len()).sum()
    }

    /// The command typed, and what follows it.
    fn command(&self) -> Option<(&Row, &str)> {
        let typed = self.text.trim_start();
        let named = |row: &&Row| {
            let command = row.command.unwrap_or_default();
            !command.is_empty() && starts(typed, command) == Some(true)
        };
        let row = match self.entered {
            Some(name) => self.rows.iter().find(|row| row.command == Some(name)),
            None => {
                let all = self.rows.iter().filter(named);
                all.max_by_key(|row| row.command.map_or(0, str::len))
            }
        }?;
        if row.takes == Takes::Nothing {
            return None;
        }
        let name = row.command?;
        // "/map " may still become "/map find".
        let start = typed.trim_end().to_lowercase();
        let longer = |other: &Row| {
            other
                .command
                .is_some_and(|other| other != name && format!("/{other}").starts_with(&start))
        };
        if self.entered.is_none() && self.rows.iter().any(longer) {
            return None;
        }
        Some((row, typed[name.len() + 1..].trim()))
    }

    /// Makes the lists again. Returns what must be answered first.
    fn update(&mut self, maps: &[MapInfo]) -> Option<Event> {
        if !std::mem::take(&mut self.stale) {
            return None;
        }
        self.marked.clear();
        if let Some(sheet) = &self.over {
            self.sections = vec![Section {
                title: sheet.title.clone(),
                rows: sheet.rows.clone(),
            }];
            return None;
        }
        let typed = self.text.trim().to_string();
        if typed.starts_with('/') && !self.paused {
            if let Some((row, rest)) = self.command() {
                let (row, rest) = (row.clone(), rest.to_string());
                return self.choices(&row, &rest, maps);
            }
            let found = self.list(&typed);
            self.sections = vec![found];
            self.sections.retain(|section| !section.rows.is_empty());
            return None;
        }
        self.sections = if typed.is_empty() {
            self.start()
        } else {
            self.found(&typed, maps)
        };
        self.sections.retain(|section| !section.rows.is_empty());
        None
    }

    /// Before anything is typed.
    fn start(&self) -> Vec<Section> {
        if self.paused {
            let whole = self.rows.iter().filter(|r| r.group == Group::Settings);
            return vec![Section {
                title: tr("find.settings").into(),
                rows: whole.filter(|row| row.note.is_empty()).cloned().collect(),
            }];
        }
        let named = |id: &str| {
            let mut all = self.rows.iter().chain(&self.maps.sets);
            all.find(|row| row.id == id && !row.here)
        };
        let recent = self.recent.iter().filter_map(|id| named(id));
        let recent: Vec<_> = recent.take(RECENT_SHOWN).collect();
        let new = |id: &&&str| !recent.iter().any(|row| row.id == **id);
        let pick = |ids: &[&str], most: usize| {
            let rows = ids.iter().filter(new).filter_map(|id| named(id));
            rows.take(most).map(|row| row.shown(false)).collect()
        };
        let mut commands: Vec<_> = pick(&START_COMMANDS, usize::MAX);
        commands.push(Row {
            types: "/".into(),
            key: "/".into(),
            ..Row::new("all", tr("find.all_commands"))
        });
        let places = pick(&START, START_ROWS - recent.len());
        let recent = recent.iter().map(|row| {
            let mut row = row.shown(false);
            if row.group == Group::Settings && row.note.is_empty() {
                row.note = tr("find.settings").into();
            }
            row
        });
        [
            (tr("find.recent"), recent.collect()),
            (Group::Places.title(), places),
            (Group::Commands.title(), commands),
        ]
        .map(|(title, rows)| Section {
            title: title.into(),
            rows,
        })
        .into()
    }

    /// Everything that fits, by kind.
    fn found(&mut self, typed: &str, maps: &[MapInfo]) -> Vec<Section> {
        let query = Query::new(typed);
        let paused = self.paused;
        let rows = self.rows.iter();
        let rows = rows.filter(|row| !paused || row.group == Group::Settings);
        let sets = if paused { &[] } else { &self.maps.sets[..] };
        let mut groups: Vec<(Group, Vec<&Row>)> = vec![];
        for row in rank::find(rows.chain(sets), &query) {
            match groups.iter_mut().find(|(group, _)| *group == row.group) {
                Some((_, rows)) => rows.push(row),
                None => groups.push((row.group, vec![row])),
            }
        }
        let most = match groups.len() {
            1 => 12,
            2 => 8,
            _ => 5,
        };
        let mut sections = vec![];
        for (group, found) in groups {
            let first = found.iter().take(most);
            let mut rows: Vec<_> = match group {
                Group::Maps => first
                    .map(|row| self.maps.choose(row, &query, maps))
                    .collect(),
                _ => first.map(|row| row.shown(false)).collect(),
            };
            if group == Group::Settings && found.len() > most {
                rows.push(Row {
                    icon: Icon::Drawing(drawing::GEAR),
                    run: Run::FindSetting(typed.into()),
                    ..Row::new("more", count("find.more", found.len()))
                });
            }
            sections.push(Section {
                title: group.title().into(),
                rows,
            });
        }
        if !paused {
            let text: &[(&str, &dyn std::fmt::Display)] = &[("text", &typed)];
            sections.push(Section {
                title: tr("find.search").into(),
                rows: vec![
                    Row {
                        icon: Icon::Drawing(drawing::SEARCH),
                        run: Run::Here(typed.into()),
                        ..Row::new("here", fill("find.search_select", text))
                    },
                    Row {
                        icon: Icon::Drawing(drawing::DOWNLOAD),
                        run: Run::Online(typed.into()),
                        ..Row::new("online", fill("find.search_online", text))
                    },
                ],
            });
        }
        self.marked = query.words;
        sections
    }

    /// The commands that begin like this, or else say it.
    fn list(&mut self, typed: &str) -> Section {
        let commands = || self.rows.iter().filter(|row| row.command.is_some());
        let low = typed.to_lowercase();
        let begins = |row: &&Row| format!("/{}", row.command.unwrap_or_default()).starts_with(&low);
        let mut rows: Vec<_> = commands().filter(begins).collect();
        let exact = |row: &Row| row.command == low.get(1..);
        rows.sort_by_key(|row| !exact(row));
        let query = Query::new(typed);
        if rows.is_empty() && !query.is_empty() {
            rows = rank::find(commands(), &query);
        }
        let rows = rows.into_iter().map(|row| row.shown(true)).collect();
        self.marked = query.words;
        Section {
            title: Group::Commands.title().into(),
            rows,
        }
    }

    /// What a command offers for the text after it.
    fn choices(&mut self, row: &Row, rest: &str, maps: &[MapInfo]) -> Option<Event> {
        let name = row.command?;
        let query = Query::new(rest);
        let mut title = row.name.clone();
        let icon = row.icon;
        let rows = if row.off() {
            vec![Row {
                icon: row.icon,
                ..Row::reason(row.why.clone(), row.name.clone())
            }]
        } else if row.takes == Takes::Map {
            self.maps.difficulties(rest, &query, maps, |map| {
                if name == "map find" {
                    Run::Map(map)
                } else {
                    Run::Command(name, map.to_string())
                }
            })
        } else {
            let typed = match row.takes {
                Takes::Value => rest,
                _ => "",
            };
            let asked = self.asked.as_ref();
            if asked.is_none_or(|(n, t)| *n != name || t != typed) {
                self.asked = Some((name, typed.into()));
                self.waiting = true;
                self.stale = true;
                return Some(Event::Ask(name, typed.into()));
            }
            if self.waiting {
                self.stale = true;
                return None;
            }
            if !self.sheet.title.is_empty() {
                title.clone_from(&self.sheet.title);
            }
            let narrow = row.takes == Takes::Choice && !query.is_empty();
            let all = self.sheet.rows.iter();
            let rows = if narrow {
                rank::find(all, &query)
            } else {
                all.collect()
            };
            let iconed = |row: &Row| {
                let mut answer = row.clone();
                if answer.icon == Icon::Drawing(drawing::DOTS) {
                    answer.icon = icon;
                }
                answer
            };
            rows.into_iter().take(MOST).map(iconed).collect()
        };
        self.marked = query.words;
        let nothing = rows.is_empty() && self.graph(row).is_none();
        let rows = if nothing {
            let why = if rest.is_empty() {
                tr("find.nothing_yet").into()
            } else {
                fill("find.nothing_for", &[("text", &rest)])
            };
            vec![Row {
                icon: row.icon,
                ..Row::reason(why, "")
            }]
        } else {
            rows
        };
        self.sections = vec![Section { title, rows }];
        None
    }
    fn graph(&self, row: &Row) -> Option<&Graph> {
        let shown = matches!(row.takes, Takes::Choice | Takes::Value);
        self.sheet.graph.as_ref().filter(|_| shown)
    }
    /// Lines of the answer on screen.
    fn drawn_graph(&self) -> Option<&Graph> {
        if let Some(sheet) = &self.over {
            return sheet.graph.as_ref();
        }
        let typed = self.text.trim_start().starts_with('/') && !self.paused;
        self.command()
            .filter(|_| typed && !self.waiting)
            .and_then(|(row, _)| self.graph(row))
    }

    /// Enter or a click on a row.
    fn choose(&mut self, at: usize) -> Option<Event> {
        let row = self.shown().nth(at)?.clone();
        self.at = at;
        if row.off() || row.idle() {
            return None;
        }
        if !row.types.is_empty() {
            self.enter(&row);
            return None;
        }
        if row.sure && !self.armed {
            self.armed = true;
            return None;
        }
        self.armed = false;
        self.error.clear();
        let kept = self.rows.iter().chain(&self.maps.sets);
        if !row.keep && { kept }.any(|other| other.id == row.id) {
            self.recent.retain(|id| *id != row.id);
            self.recent.insert(0, row.id.clone());
            self.recent.truncate(RECENT);
        }
        Some(Event::Run {
            run: row.run,
            keep: row.keep,
        })
    }
    /// Writes what the row stands for.
    fn enter(&mut self, row: &Row) {
        let before = self.before.take().unwrap_or_else(|| self.text.clone());
        self.text.clone_from(&row.types);
        self.moved_end = true;
        self.entered = row.command.filter(|_| row.takes != Takes::Nothing);
        self.retyped();
        self.before = Some(before);
    }
    /// Tab writes the name of a command, or goes to the next kind of result.
    fn tab(&mut self, back: bool) {
        if self.text.trim_start().starts_with('/') && !back {
            let row = self.shown().nth(self.at).cloned();
            if let Some(mut row) = row
                && let Some(command) = row.command
            {
                if row.types.is_empty() {
                    row.types = format!("/{command}");
                }
                self.enter(&row);
                return;
            }
        }
        let mut first = 0;
        let starts: Vec<_> = self
            .sections
            .iter()
            .map(|section| {
                let start = first;
                first += section.rows.len();
                start
            })
            .collect();
        let Some(now) = starts.iter().rposition(|&start| start <= self.at) else {
            return;
        };
        let step = if back { starts.len() - 1 } else { 1 };
        self.at = starts[(now + step) % starts.len()];
        self.armed = false;
    }
    /// One step back. False when there is nothing left but closing.
    fn back(&mut self) -> bool {
        if self.over.take().is_some() {
            self.at = 0;
            self.back_to_top = true;
            self.stale = true;
            return true;
        }
        let Some(before) = self.before.take() else {
            return false;
        };
        self.text = before;
        self.moved_end = true;
        self.entered = None;
        self.retyped();
        true
    }
    fn step(&mut self, by: isize, around: bool) {
        let rows = self.count();
        if rows == 0 {
            return;
        }
        let to = self.at as isize + by;
        self.at = if around {
            to.rem_euclid(rows as isize) as usize
        } else {
            to.clamp(0, rows as isize - 1) as usize
        };
        self.armed = false;
    }
}

/// Whether the text is this command: true with something after it, even only
/// a space, or false with its name alone.
fn starts(text: &str, command: &str) -> Option<bool> {
    let text = text.trim_start().strip_prefix('/')?;
    let head = text.get(..command.len())?;
    if !head.eq_ignore_ascii_case(command) {
        return None;
    }
    match text[command.len()..].chars().next() {
        None => Some(false),
        Some(c) => c.is_whitespace().then_some(true),
    }
}
