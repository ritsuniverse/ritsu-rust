//! Local subset of Ritsu's FilterCriteria and RitsuSearchCompletion (MIT).
use ritsu_contracts::{MapInfo, profiles::Ruleset};
use std::ops::Range;

#[derive(Default, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) enum Sort {
    LastPlayed,
    #[default]
    Title,
    Artist,
    Mapper,
    Difficulty,
    Length,
    Bpm,
    MaxPp,
    Farmability,
    Score,
    Added,
}

#[derive(Default, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) enum Group {
    #[default]
    None,
    Title,
    Artist,
    Mapper,
    Difficulty,
    Length,
    Played,
    Status,
    MaxPp,
}

#[derive(Default, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) enum Collection {
    #[default]
    All,
    Favorites,
    Played,
    Unplayed,
    Named(u64),
    Manage,
}

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(super) struct Filters {
    pub sort: Sort,
    pub reverse: bool,
    pub reverse_groups: bool,
    /// Of the names in the list, not of their beatmaps.
    pub reverse_collection: bool,
    pub group: Group,
    pub collection: Collection,
    // Tenths of a star. The last upper stop means no upper limit.
    pub stars: [u8; 2],
    // Same for the pp of a perfect play.
    pub pp: [u16; 2],
}

/// All of them.
pub(super) const PP: [u16; 2] = [0, 3000];

impl Default for Filters {
    fn default() -> Self {
        Self {
            sort: Sort::Title,
            reverse: false,
            reverse_groups: false,
            reverse_collection: false,
            group: Group::None,
            collection: Collection::All,
            stars: [0, 100],
            pp: PP,
        }
    }
}

impl Filters {
    pub(super) fn show_all(&mut self) {
        self.stars = [0, 100];
        self.pp = PP;
        self.collection = Collection::All;
    }
    fn accepts(
        self,
        m: &MapInfo,
        index: usize,
        members: Option<&std::collections::BTreeSet<usize>>,
    ) -> bool {
        let included = match self.collection {
            Collection::All => true,
            Collection::Named(_) => members.is_some_and(|s| s.contains(&index)),
            Collection::Manage => false,
            Collection::Favorites => m.favorite,
            Collection::Played => m.best > 0,
            Collection::Unplayed => m.best == 0,
        };
        let [lo, hi] = self.stars;
        let [least, most] = self.pp;
        included
            && (self.pp == PP
                || m.difficulty.and_then(|d| d.max_pp).is_some_and(|pp| {
                    pp >= f64::from(least) && (most == PP[1] || pp <= f64::from(most))
                }))
            && (self.stars == [0, 100]
                || m.difficulty.as_ref().is_some_and(|d| {
                    d.stars >= f64::from(lo) / 10. && (hi == 100 || d.stars <= f64::from(hi) / 10.)
                }))
    }
}

type Metadata = [String; 4];

#[derive(Default)]
pub(crate) struct SearchIndex {
    pub(super) saved: super::SavedSearches,
    pub(crate) mode_filter: crate::mode_select::ModeFilter,
    applied_mode: crate::mode_select::ModeFilter,
    pub(crate) named: Vec<ritsu_contracts::collections::Row>,
    pub(crate) manage: bool,
    dirty: bool,
    revision: Option<u64>,
    generation: u64,
    query: String,
    metadata: Vec<Metadata>,
    positions: Vec<usize>,
    groups: Vec<(String, Range<usize>)>,
    pub matches: Vec<usize>,
    hidden: std::collections::BTreeSet<usize>,
    pub(super) filters: Filters,
    applied: Filters,
    /// Size of the groups by pp.
    pub(crate) pp_step: u16,
    applied_step: u16,
    pub(super) active_handle: usize,
    pub(super) suggestion: usize,
    age_refresh: Option<std::time::Instant>,
}

#[cfg(test)]
impl SearchIndex {
    pub(crate) fn set_pp(&mut self, pp: [u16; 2]) {
        self.filters.pp = pp;
    }
    pub(crate) fn group_by_pp(&mut self) {
        self.filters.group = Group::MaxPp;
    }
}

impl SearchIndex {
    pub(crate) fn saved_queries(&self) -> impl Iterator<Item = &str> {
        self.saved.queries()
    }
    pub(crate) fn show_all(&mut self) {
        self.mode_filter.clear();
        self.filters.show_all();
    }
    pub(crate) fn set_named(&mut self, rows: Vec<ritsu_contracts::collections::Row>, reset: bool) {
        if let Collection::Named(id) = self.filters.collection
            && (reset || !rows.iter().any(|r| r.id == id))
        {
            self.filters.collection = Collection::All;
        }
        self.named = rows;
        self.dirty = true;
    }
    pub(crate) fn filter(&mut self, id: Option<u64>) {
        self.filters.collection = id.map_or(Collection::All, Collection::Named);
    }
    pub(crate) fn current(&self) -> Option<u64> {
        match self.filters.collection {
            Collection::Named(id) => Some(id),
            _ => None,
        }
    }
    /// Not hidden, and of the kind of beatmaps on the screen.
    pub(crate) fn keeps(&self, maps: &[MapInfo], row: usize) -> bool {
        !self.hidden.contains(&row) && self.mode_filter.accepts(&maps[row])
    }
    /// Which difficulties a search finds, whatever Song Select shows. After
    /// `update`.
    pub(crate) fn finds(&self, maps: &[MapInfo], query: &str) -> Vec<bool> {
        let query = query.to_lowercase();
        let terms = parse(&query);
        let mode = self.mode_filter.ruleset();
        let keys = self.metadata.iter();
        let found = |(map, key)| terms.iter().all(|term| term.accepts(map, key, mode));
        maps.iter().zip(keys).map(found).collect()
    }
    pub fn groups(&self) -> &[(String, Range<usize>)] {
        &self.groups
    }
    pub(crate) fn individual(&self) -> bool {
        matches!(
            self.filters.sort,
            Sort::Difficulty | Sort::MaxPp | Sort::Farmability
        ) || matches!(self.filters.group, Group::Difficulty | Group::MaxPp)
            || (self.filters.sort == Sort::LastPlayed && self.filters.group == Group::Played)
    }
    pub(crate) fn tab(&self) -> Option<usize> {
        match self.filters.group {
            Group::Played => Some(1),
            Group::Artist => Some(2),
            Group::Difficulty => Some(3),
            Group::None if self.filters.collection != Collection::All => Some(0),
            Group::None => Some(4),
            _ => None,
        }
    }
    pub fn generation(&self) -> u64 {
        self.generation
    }
    pub fn position(&self, index: usize) -> Option<usize> {
        self.positions
            .get(index)
            .copied()
            .filter(|&p| p != usize::MAX)
    }

    pub fn update(&mut self, maps: &[MapInfo], revision: u64, query: &str) -> bool {
        let rebuild = self.revision != Some(revision) || self.metadata.len() != maps.len();
        let library_changed = self.revision.map(|v| v as u32) != Some(revision as u32)
            || self.metadata.len() != maps.len();
        if library_changed {
            self.metadata = maps
                .iter()
                .map(|m| [&m.title, &m.artist, &m.creator, &m.version].map(|s| s.to_lowercase()))
                .collect();
        }
        self.revision = Some(revision);
        let query = query.to_lowercase();
        let filters = self.filters;
        let mode = self.mode_filter;
        let step = if filters.group == Group::MaxPp {
            self.pp_step.max(10)
        } else {
            0
        };
        // Relative filters must expire even when no new score is recorded.
        if self
            .age_refresh
            .is_some_and(|at| at.elapsed().as_secs() >= 60)
        {
            self.dirty = true;
        }
        // Smart collections use the same matcher, independent of the visible filters.
        if self.dirty || rebuild || mode.ruleset() != self.applied_mode.ruleset() {
            for row in &mut self.named {
                let Some(query) = &row.query else { continue };
                let query = query.to_lowercase();
                let terms = parse(&query);
                row.maps = maps
                    .iter()
                    .enumerate()
                    .filter(|(i, m)| {
                        terms
                            .iter()
                            .all(|t| t.accepts(m, &self.metadata[*i], mode.ruleset()))
                    })
                    .map(|(i, _)| i)
                    .collect();
                row.total = row.maps.len();
            }
        }
        if !std::mem::take(&mut self.dirty)
            && !rebuild
            && query == self.query
            && mode == self.applied_mode
            && filters == self.applied
            && step == self.applied_step
        {
            return false;
        }
        let reveal = mode != self.applied_mode
            || library_changed
            || query != self.query
            || filters != self.applied
            || step != self.applied_step;
        self.age_refresh = (query.contains("lastplayed")
            || self.named.iter().any(|r| {
                r.query
                    .as_ref()
                    .is_some_and(|q| q.to_lowercase().contains("lastplayed"))
            }))
        .then(std::time::Instant::now);
        self.generation = self.generation.wrapping_add(1);
        self.applied_mode = mode;
        self.applied = filters;
        self.applied_step = step;
        self.query = query;
        let terms = parse(&self.query);
        let keys = &self.metadata;
        let members = self
            .current()
            .and_then(|id| self.named.iter().find(|row| row.id == id))
            .map(|row| &row.maps);
        self.matches.clear();
        self.matches.extend(
            maps.iter()
                .enumerate()
                .filter(|(i, m)| {
                    !self.hidden.contains(i)
                        && mode.accepts(m)
                        && filters.accepts(m, *i, members)
                        && terms
                            .iter()
                            .all(|t| t.accepts(m, &keys[*i], mode.ruleset()))
                })
                .map(|(i, _)| i),
        );
        let group = |i: usize| {
            let m = &maps[i];
            let initial = |field: usize| {
                keys[i][field]
                    .chars()
                    .next()
                    .unwrap_or('#')
                    .to_uppercase()
                    .collect::<String>()
            };
            match filters.group {
                Group::None => String::new(),
                Group::Title => initial(0),
                Group::Artist => initial(1),
                Group::Mapper => keys[i][2].clone(),
                Group::Difficulty => m.difficulty.as_ref().map_or_else(
                    || "Unknown".into(),
                    |d| format!("{:02} stars", d.stars.floor() as u32),
                ),
                Group::Length => format!("{:02} min", (m.duration_ms / 60000.) as u32),
                Group::Status => crate::status::label(m.catalogue.set_status)
                    .unwrap_or("Unknown")
                    .into(),
                Group::MaxPp => match m.difficulty {
                    None => "Unknown".into(),
                    Some(d) => pp_group(d.max_pp, step.into()),
                },
                Group::Played => if m.best > 0 { "Played" } else { "Unplayed" }.into(),
            }
        };
        self.matches.sort_by(|&a, &b| {
            let (ma, mb) = (&maps[a], &maps[b]);
            match filters.sort {
                Sort::Title => keys[a][0].cmp(&keys[b][0]),
                Sort::Artist => keys[a][1].cmp(&keys[b][1]),
                Sort::Mapper => keys[a][2].cmp(&keys[b][2]),
                Sort::Length => ma.duration_ms.total_cmp(&mb.duration_ms),
                Sort::LastPlayed => mb.catalogue.last_played.cmp(&ma.catalogue.last_played),
                Sort::Score => mb.best.cmp(&ma.best),
                Sort::Added => mb.catalogue.added.cmp(&ma.catalogue.added),
                Sort::MaxPp | Sort::Farmability => {
                    let value = |m: &MapInfo| {
                        m.difficulty
                            .and_then(|d| {
                                if filters.sort == Sort::MaxPp {
                                    d.max_pp
                                } else {
                                    d.farmability(m.duration_ms)
                                }
                            })
                            .unwrap_or(f64::NEG_INFINITY)
                    };
                    value(mb).total_cmp(&value(ma))
                }
                Sort::Difficulty | Sort::Bpm => {
                    let value = |m: &MapInfo| {
                        m.difficulty.as_ref().map_or(f64::INFINITY, |d| {
                            if filters.sort == Sort::Bpm {
                                d.bpm
                            } else {
                                d.stars
                            }
                        })
                    };
                    value(ma).total_cmp(&value(mb))
                }
            }
            .then_with(|| keys[a][0].cmp(&keys[b][0]))
            .then_with(|| keys[a][1].cmp(&keys[b][1]))
            .then_with(|| keys[a][2].cmp(&keys[b][2]))
        });
        if filters.reverse {
            self.matches.reverse();
        }
        self.groups.clear();
        if filters.group != Group::None {
            if filters.reverse_groups {
                self.matches
                    .sort_by_cached_key(|&i| std::cmp::Reverse(group(i)));
            } else {
                self.matches.sort_by_cached_key(|&i| group(i));
            }
            for (p, &index) in self.matches.iter().enumerate() {
                let name = group(index);
                if let Some((prev, range)) = self.groups.last_mut()
                    && *prev == name
                {
                    range.end = p + 1;
                } else {
                    self.groups.push((name, p..p + 1));
                }
            }
        }
        self.positions.clear();
        self.positions.resize(maps.len(), usize::MAX);
        for (p, &index) in self.matches.iter().enumerate() {
            self.positions[index] = p;
        }
        reveal
    }
}

/// Its zeros keep the groups in order. See `pp_group_name`.
fn pp_group(pp: Option<f64>, step: u32) -> String {
    let Some(pp) = pp.filter(|v| *v > 0.) else {
        return "No pp".into();
    };
    let start = ((pp / f64::from(step)).ceil() - 1.) as u32 * step;
    format!("{start:06}–{} pp", start + step)
}

/// A group by pp as it is read, None for any other group.
pub(crate) fn pp_group_name(name: &str) -> Option<&str> {
    let (start, _) = name.strip_suffix(" pp")?.split_once('–')?;
    start.parse::<u32>().ok()?;
    let zeros = start.len() - start.trim_start_matches('0').len();
    Some(&name[zeros.min(start.len() - 1)..])
}

enum Term<'a> {
    Age(&'a str, std::time::SystemTime),
    Status(&'a str, bool),
    Mode(Ruleset, bool),
    Text(Option<usize>, &'a str, bool),
    Flag(&'a str, bool),
    Number(&'a str, &'a str, f64),
}

impl Term<'_> {
    fn accepts(&self, m: &MapInfo, k: &Metadata, mode: Ruleset) -> bool {
        match *self {
            // Older dates have a larger age. Never-played maps sort before all dates.
            Self::Age(op, cutoff) => match op {
                ">" => m.catalogue.last_played < Some(cutoff),
                ">=" => m.catalogue.last_played <= Some(cutoff),
                "<" => m.catalogue.last_played > Some(cutoff),
                "<=" => m.catalogue.last_played >= Some(cutoff),
                _ => false,
            },
            Self::Mode(target, negate) => (mode == target) != negate,
            Self::Status(needle, negate) => {
                crate::status::label(m.catalogue.status)
                    .is_some_and(|s| s.eq_ignore_ascii_case(needle))
                    != negate
            }
            Self::Text(field, needle, negate) => {
                let tags = &m.catalogue.tags;
                let found = match field {
                    None => k.iter().any(|s| s.contains(needle)) || tags.contains(needle),
                    Some(n) => k.get(n).map_or(&**tags, String::as_str).contains(needle),
                };
                found != negate
            }
            Self::Flag(key, expected) => {
                let value = match key {
                    "played" => m.best > 0,
                    "converted" => m.catalogue.converted,
                    "native" => !m.catalogue.converted,
                    _ => m.favorite,
                };
                value == expected
            }
            Self::Number(key, op, rhs) => {
                let lhs = match key {
                    "length" => m.duration_ms / 1000.,
                    "objects" => m.count as f64,
                    "score" => m.best as f64,
                    "keys" => match m.catalogue.keys {
                        Some(keys) if mode == Ruleset::Mania => f64::from(keys),
                        _ => return false,
                    },
                    _ => {
                        let Some(d) = &m.difficulty else {
                            return false;
                        };
                        match key {
                            "stars" | "sr" => d.stars,
                            "pp" => match d.max_pp {
                                Some(v) => v,
                                None => return false,
                            },
                            "farm" => match d.farmability(m.duration_ms) {
                                Some(v) => v,
                                None => return false,
                            },
                            "cs" => d.cs,
                            "ar" => d.ar,
                            "od" => d.od,
                            "hp" => d.hp,
                            "bpm" => d.bpm,
                            "circles" => d.circles as f64,
                            "sliders" => d.sliders as f64,
                            "spinners" => d.spinners as f64,
                            _ => return false,
                        }
                    }
                };
                match op {
                    ">" => lhs > rhs,
                    "<" => lhs < rhs,
                    ">=" => lhs >= rhs,
                    "<=" => lhs <= rhs,
                    "!=" => lhs != rhs,
                    _ => lhs == rhs,
                }
            }
        }
    }
}

pub(super) const NUMERIC: &[&str] = &[
    "stars",
    "pp",
    "farm",
    "ar",
    "hp",
    "cs",
    "od",
    "bpm",
    "length",
    "objects",
    "circles",
    "sliders",
    "spinners",
    "score",
    "keys",
    "lastplayed",
];
pub(super) const FIELDS: &[&str] = &["title", "artist", "mapper", "diff", "tag"];
pub(super) const FLAGS: &[&str] = &["played", "favorite", "native", "converted"];

pub(super) fn split(token: &str) -> Option<(&str, &str, &str)> {
    let i = token.find(['!', '<', '>', ':', '='])?;
    let (key, rest) = token.split_at(i);
    let op = ["<=", ">=", "!=", "=", ":", "<", ">"]
        .into_iter()
        .find(|op| rest.starts_with(op))?;
    Some((key, op, &rest[op.len()..]))
}

fn structured(token: &str) -> Option<Term<'_>> {
    let (key, op, value) = split(token)?;
    let value = value.trim_matches('"');
    let key = match key {
        "creator" => "mapper",
        "difficulty" => "diff",
        "sr" => "stars",
        "favourite" => "favorite",
        _ => key,
    };
    if matches!(op, "=" | ":" | "!=") {
        if matches!(key, "mode" | "ruleset") {
            let mode = match value {
                "osu" | "standard" | "0" => Ruleset::Osu,
                "taiko" | "1" => Ruleset::Taiko,
                "catch" | "fruits" | "2" => Ruleset::Catch,
                "mania" | "3" => Ruleset::Mania,
                _ => return None,
            };
            return Some(Term::Mode(mode, op == "!="));
        }
        if key == "status" {
            return Some(Term::Status(value, op == "!="));
        }
        if let Some(i) = FIELDS.iter().position(|&s| s == key) {
            return Some(Term::Text(Some(i), value, op == "!="));
        }
        if FLAGS.contains(&key) {
            let expected = match value {
                "yes" | "true" | "1" => true,
                "no" | "false" | "0" => false,
                _ => return None,
            };
            return Some(Term::Flag(key, expected != (op == "!=")));
        }
    }
    if !NUMERIC.contains(&key) {
        return None;
    }
    if key == "lastplayed" {
        if !matches!(op, ">" | ">=" | "<" | "<=") {
            return None;
        }
        let (amount, scale) = match value.as_bytes().last()? {
            b'd' => (&value[..value.len() - 1], 86400.),
            b'h' => (&value[..value.len() - 1], 3600.),
            b'm' => (&value[..value.len() - 1], 60.),
            b's' => (&value[..value.len() - 1], 1.),
            _ => (value, 86400.),
        };
        let age =
            std::time::Duration::try_from_secs_f64(amount.parse::<f64>().ok()? * scale).ok()?;
        return Some(Term::Age(
            op,
            std::time::SystemTime::now().checked_sub(age)?,
        ));
    }
    let number: f64 = if key == "length" {
        if let Some(minutes) = value.strip_suffix('m') {
            minutes.parse::<f64>().ok()? * 60.
        } else if let Some((minutes, seconds)) = value.split_once(':') {
            minutes.parse::<f64>().ok()? * 60. + seconds.parse::<f64>().ok()?
        } else {
            value.trim_end_matches('s').parse().ok()?
        }
    } else {
        value.parse().ok()?
    };
    number.is_finite().then_some(Term::Number(key, op, number))
}

fn parse(query: &str) -> Vec<Term<'_>> {
    let mut quoted = false;
    query
        .split(|c: char| {
            if c == '"' {
                quoted = !quoted;
            }
            !quoted && c.is_whitespace()
        })
        .filter(|s| !s.is_empty())
        .map(|s| structured(s).unwrap_or_else(|| Term::Text(None, s.trim_matches('"'), false)))
        .collect()
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionSearch {
    query: String,
    filters: Filters,
}

impl crate::Client {
    pub fn session_search(&self) -> Result<serde_json::Value, String> {
        serde_json::to_value(SessionSearch {
            query: self.search.clone(),
            filters: self.search_index.filters,
        })
        .map_err(|e| e.to_string())
    }

    /// Validate before changing the skin or settings. The returned action owns
    /// the decoded filters so committing the session can't fail halfway through.
    pub fn prepare_session_search(
        &self,
        data: serde_json::Value,
    ) -> Result<impl FnOnce(&mut Self) + use<>, String> {
        let SessionSearch { query, filters } =
            serde_json::from_value(data).map_err(|e| e.to_string())?;
        let [lo, hi] = filters.stars;
        let [least, most] = filters.pp;
        if lo > hi
            || hi > 100
            || least > most
            || most > PP[1]
            || query.len() > 4096
            || query.contains(char::is_control)
        {
            return Err("Invalid search, star or pp range in this session.".into());
        }
        match filters.collection {
            Collection::Named(id) if !self.search_index.named.iter().any(|r| r.id == id) => {
                return Err("The session's starting collection is unavailable.".into());
            }
            Collection::Manage => return Err("Invalid collection filter.".into()),
            _ => {}
        }
        Ok(move |client: &mut Self| {
            client.reveal_map();
            client.search = query;
            client.search_index.filters = filters;
            client.search_index.suggestion = 0;
            client.search_index.dirty = true;
        })
    }
}

#[cfg(test)]
#[test]
fn session_restores_filters_and_rejects_missing_collections() {
    let mut client = crate::Client {
        search: "bpm>160".into(),
        ..Default::default()
    };
    client.search_index.filters = Filters {
        sort: Sort::Bpm,
        group: Group::Artist,
        reverse: true,
        collection: Collection::Favorites,
        stars: [25, 55],
        pp: [100, 300],
        ..Default::default()
    };
    let saved = client.session_search().unwrap();
    client.reveal_map();
    client.prepare_session_search(saved.clone()).unwrap()(&mut client);
    assert_eq!(saved, client.session_search().unwrap());
    let mut wrong = saved.clone();
    wrong["filters"]["pp"] = serde_json::json!([300, 100]);
    assert!(client.prepare_session_search(wrong).is_err());
    let mut missing = saved.clone();
    missing["filters"]["collection"] = serde_json::json!({"Named":42});
    assert!(client.prepare_session_search(missing).is_err());
    assert_eq!(saved, client.session_search().unwrap());
}

impl crate::Client {
    pub fn hidden_difficulties(&mut self, rows: std::collections::BTreeSet<usize>) {
        self.search_index.hidden = rows;
        self.search_index.dirty = true;
    }
}

#[test]
fn smart_collections_follow_library_and_query_revisions() {
    let map = |title: &str| MapInfo {
        catalogue: Default::default(),
        source: String::new(),
        title: title.into(),
        artist: "Example".into(),
        version: "Hard".into(),
        creator: "Mapper".into(),
        duration_ms: 1000.,
        count: 20,
        best: 0,
        difficulty: None,
        favorite: false,
    };
    let mut maps = [map("A"), map("X")];
    let mut index = SearchIndex::default();
    let smart = |query: &str| {
        vec![ritsu_contracts::collections::Row {
            id: 8,
            query: Some(query.into()),
            ..Default::default()
        }]
    };
    index.set_named(smart("artist:EXAMPLE played=no"), true);
    index.filter(Some(8));
    index.update(&maps, 1, "title:X");
    assert_eq!(index.matches, [1]);
    assert_eq!(index.named[0].total, 2);
    maps[1].best = 5;
    index.update(&maps, 2, "");
    assert_eq!(index.matches, [0]);
    index.set_named(smart("played=yes"), false);
    index.update(&maps, 2, "");
    assert_eq!(index.matches, [1]);
}

#[test]
fn a_search_elsewhere_ignores_the_filters_of_song_select() {
    let mut maps = vec![crate::song_select::tests::fixture_map(); 3];
    maps[1].title = "Other".into();
    let mut index = SearchIndex::default();
    index.hidden.insert(2);
    index.update(&maps, 1, "nothing like this");
    assert!(index.matches.is_empty());
    assert_eq!(index.finds(&maps, "OTHER"), [false, true, false]);
    assert_eq!(index.finds(&maps, ""), [true; 3]);
    assert_eq!(
        [0, 1, 2].map(|row| index.keeps(&maps, row)),
        [true, true, false]
    );
}
