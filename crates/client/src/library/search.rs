//! Local subset of Ritsu's FilterCriteria and RitsuSearchCompletion (MIT).
use ritsu_contracts::MapInfo;
use std::ops::Range;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sort {
    #[default]
    Title,
    Artist,
    Mapper,
    Difficulty,
    Length,
    Bpm,
    Score,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Group {
    #[default]
    None,
    Title,
    Artist,
    Mapper,
    Difficulty,
    Length,
    Played,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Collection {
    #[default]
    All,
    Favorites,
    Played,
    Unplayed,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Filters {
    pub sort: Sort,
    pub group: Group,
    pub collection: Collection,
    // Tenths of a star. The last upper stop means no upper limit.
    pub stars: [u8; 2],
}

impl Default for Filters {
    fn default() -> Self {
        Self {
            sort: Sort::Title,
            group: Group::None,
            collection: Collection::All,
            stars: [0, 100],
        }
    }
}

impl Filters {
    fn accepts(self, m: &MapInfo) -> bool {
        let included = match self.collection {
            Collection::All => true,
            Collection::Favorites => m.favorite,
            Collection::Played => m.best > 0,
            Collection::Unplayed => m.best == 0,
        };
        let [lo, hi] = self.stars;
        included
            && (self.stars == [0, 100]
                || m.difficulty.as_ref().is_some_and(|d| {
                    d.stars >= f64::from(lo) / 10. && (hi == 100 || d.stars <= f64::from(hi) / 10.)
                }))
    }
}

type Metadata = [String; 4];

#[derive(Default)]
pub(crate) struct SearchIndex {
    revision: Option<u64>,
    generation: u64,
    query: String,
    metadata: Vec<Metadata>,
    positions: Vec<usize>,
    groups: Vec<(String, Range<usize>)>,
    pub matches: Vec<usize>,
    pub(super) filters: Filters,
    applied: Filters,
    pub(super) active_handle: usize,
    pub(super) suggestion: usize,
}

impl SearchIndex {
    pub fn groups(&self) -> &[(String, Range<usize>)] {
        &self.groups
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
        if !rebuild && query == self.query && filters == self.applied {
            return false;
        }
        let reveal = library_changed || query != self.query || filters != self.applied;
        self.generation = self.generation.wrapping_add(1);
        self.applied = filters;
        self.query = query;
        let terms = parse(&self.query);
        let keys = &self.metadata;
        self.matches.clear();
        self.matches.extend(
            maps.iter()
                .enumerate()
                .filter(|(i, m)| {
                    filters.accepts(m) && terms.iter().all(|t| t.accepts(m, &keys[*i]))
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
                Sort::Score => mb.best.cmp(&ma.best),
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
        self.groups.clear();
        if filters.group != Group::None {
            self.matches.sort_by_cached_key(|&i| group(i));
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

enum Term<'a> {
    Status(&'a str, bool),
    Text(Option<usize>, &'a str, bool),
    Flag(&'a str, bool),
    Number(&'a str, &'a str, f64),
}

impl Term<'_> {
    fn accepts(&self, m: &MapInfo, k: &Metadata) -> bool {
        match *self {
            Self::Status(needle, negate) => {
                crate::status::label(m.catalogue.status)
                    .is_some_and(|s| s.eq_ignore_ascii_case(needle))
                    != negate
            }
            Self::Text(field, needle, negate) => {
                field.map_or_else(
                    || k.iter().any(|s| s.contains(needle)),
                    |n| k[n].contains(needle),
                ) != negate
            }
            Self::Flag(key, expected) => {
                (if key == "played" {
                    m.best > 0
                } else {
                    m.favorite
                }) == expected
            }
            Self::Number(key, op, rhs) => {
                let lhs = match key {
                    "length" => m.duration_ms / 1000.,
                    "objects" => m.count as f64,
                    "score" => m.best as f64,
                    _ => {
                        let Some(d) = &m.difficulty else {
                            return false;
                        };
                        match key {
                            "stars" | "sr" => d.stars,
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
    "stars", "ar", "hp", "cs", "od", "bpm", "length", "objects", "circles", "sliders", "spinners",
    "score",
];
pub(super) const FIELDS: &[&str] = &["title", "artist", "mapper", "diff"];
pub(super) const FLAGS: &[&str] = &["played", "favorite"];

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
