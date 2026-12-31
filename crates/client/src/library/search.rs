//! Local subset of Ritsu's FilterCriteria and RitsuSearchCompletion (MIT).
use ritsu_contracts::{MapInfo, profiles::Ruleset, song_select::Score};
use std::{collections::HashMap, ops::Range};

use ritsu_contracts::song_select::MapOrder;
pub(super) use ritsu_contracts::song_select::{MapGroup as Group, MapSort as Sort};

impl crate::Client {
    pub fn map_order(&self) -> MapOrder {
        let f = self.search_index.filters;
        MapOrder {
            sort: f.sort,
            reverse: f.reverse,
            group: f.group,
            reverse_groups: f.reverse_groups,
            reverse_collection: f.reverse_collection,
        }
    }

    pub fn restore_map_order(&mut self, order: MapOrder) {
        let f = &mut self.search_index.filters;
        f.sort = order.sort;
        f.reverse = order.reverse;
        f.group = order.group;
        f.reverse_groups = order.reverse_groups;
        f.reverse_collection = order.reverse_collection;
    }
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
            Collection::Played => m.best > 0 || m.catalogue.last_played.is_some(),
            Collection::Unplayed => m.best == 0 && m.catalogue.last_played.is_none(),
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
    catalogue: Option<std::sync::Arc<dyn crate::CatalogueSearch>>,
    // Stable title/artist/mapper order is independent of scores and star updates.
    title_order: Vec<usize>,
    plays: HashMap<usize, Vec<Score>>,
    positions: Vec<usize>,
    groups: Vec<(String, Range<usize>)>,
    pub matches: Vec<usize>,
    pub(crate) live: Option<crate::LivePage>,
    pub(crate) window: Option<(usize, usize, usize)>,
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
        let keys = self.metadata.iter().enumerate();
        let found = |(map, (row, key))| terms.accepts(map, key, mode, self.played(row));
        maps.iter().zip(keys).map(found).collect()
    }
    /// Those a smart collection holds, with the play that put them there.
    pub(crate) fn why(&self, maps: &[MapInfo], query: &str) -> HashMap<usize, Option<&Score>> {
        let query = query.to_lowercase();
        let terms = parse(&query);
        let mode = self.mode_filter.ruleset();
        let keys = self.metadata.iter().enumerate();
        let met = |(map, (row, key))| {
            let found = terms.meets(map, key, mode, self.played(row))?;
            Some((row, found))
        };
        maps.iter().zip(keys).filter_map(met).collect()
    }
    fn played(&self, row: usize) -> &[Score] {
        self.plays.get(&row).map_or(&[], Vec::as_slice)
    }
    /// Those of the profile in use, by difficulty.
    pub(crate) fn set_plays(&mut self, plays: HashMap<usize, Vec<Score>>) {
        self.plays = plays;
        self.dirty = true;
    }
    /// The mods of these plays that are not in the usual list.
    pub(crate) fn other_mods(&self) -> std::collections::BTreeSet<&str> {
        let all = self.plays.values().flatten().flat_map(|play| &play.mods);
        all.map(String::as_str).collect()
    }
    pub(crate) fn grouping(&self) -> Group {
        self.filters.group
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
            self.title_order.clear();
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
            let plays = &self.plays;
            for row in &mut self.named {
                let Some(query) = &row.query else { continue };
                let query = query.to_lowercase();
                let terms = parse(&query);
                row.maps = maps
                    .iter()
                    .enumerate()
                    .filter(|(i, m)| {
                        let plays = plays.get(i).map_or(&[][..], Vec::as_slice);
                        terms.accepts(m, &self.metadata[*i], mode.ruleset(), plays)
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
        let candidates = self
            .catalogue
            .as_ref()
            .and_then(|index| terms.candidates(index.as_ref(), maps));
        let indices: Box<dyn Iterator<Item = usize>> = match candidates {
            Some(rows) => Box::new(rows.into_iter()),
            None => Box::new(0..maps.len()),
        };
        self.matches.extend(indices.filter(|i| {
            let m = &maps[*i];
            !self.hidden.contains(i)
                && mode.accepts(m)
                && filters.accepts(m, *i, members)
                && terms.accepts(m, &keys[*i], mode.ruleset(), {
                    self.plays.get(i).map_or(&[][..], Vec::as_slice)
                })
        }));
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
                Group::Played => if m.best > 0 || m.catalogue.last_played.is_some() {
                    "Played"
                } else {
                    "Unplayed"
                }
                .into(),
            }
        };
        let title = filters.sort == Sort::Title;
        if let Some(page) = &self.live {
            // The rank stream already comes from the requested global sort.
            // Retained selection and playlist slots can lie outside this window.
            self.matches
                .retain(|&i| page.ranks.get(i).is_some_and(|&rank| rank != usize::MAX));
            self.matches
                .sort_unstable_by_key(|&i| (page.ranks[i], page.source[i]));
        } else if title && !self.title_order.is_empty() {
            // Reuse positions as a membership mask before rebuilding the final index.
            self.positions.clear();
            self.positions.resize(maps.len(), usize::MAX);
            for &i in &self.matches {
                self.positions[i] = 0;
            }
            self.matches.clear();
            self.matches.extend(
                self.title_order
                    .iter()
                    .copied()
                    .filter(|&i| self.positions[i] == 0),
            );
        } else {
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
            if title && self.matches.len() == maps.len() {
                self.title_order.clone_from(&self.matches);
            }
        }
        if self.live.is_none() && filters.reverse {
            self.matches.reverse();
        }
        self.groups.clear();
        if self.live.is_none() && filters.group != Group::None {
            // Preserve the sorted order inside each group, and compute each label once.
            let mut buckets = std::collections::BTreeMap::<String, Vec<usize>>::new();
            for &id in &self.matches {
                buckets.entry(group(id)).or_default().push(id);
            }
            self.matches.clear();
            let mut groups = buckets.into_iter();
            while let Some((name, ids)) = if filters.reverse_groups {
                groups.next_back()
            } else {
                groups.next()
            } {
                let start = self.matches.len();
                self.matches.extend(ids);
                self.groups.push((name, start..self.matches.len()));
            }
        }
        self.positions.clear();
        self.positions.resize(maps.len(), usize::MAX);
        for (p, &index) in self.matches.iter().enumerate() {
            self.positions[index] = p;
        }
        reveal
            && !self
                .live
                .as_mut()
                .is_some_and(|p| std::mem::take(&mut p.scroll))
    }
    pub(super) fn match_count(&self) -> usize {
        self.live.as_ref().map_or_else(
            || self.window.map_or(self.matches.len(), |(_, _, n)| n),
            |p| p.rows,
        )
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

/// Any of these groups, each with all of its terms.
struct Query<'a>(Vec<Vec<Term<'a>>>);

impl crate::Browse {
    /// Trigrams can only exclude documents if a positive term is mandatory.
    pub fn text_predicate(&self) -> (String, impl Fn(&[String; 4], &str) -> bool + '_) {
        let terms = parse(&self.text);
        let seed = match terms.0.as_slice() {
            [group] => group
                .iter()
                .filter_map(|t| match t {
                    Term::Text(field, text, false) if field.is_none_or(|i| i < 4) => Some(*text),
                    _ => None,
                })
                .max_by_key(|s| s.len())
                .unwrap_or(""),
            _ => "",
        }
        .to_owned();
        (seed, move |fields, tags| {
            let keys = fields.each_ref().map(|s| s.to_lowercase());
            terms.0.iter().any(|g| {
                g.iter().all(|term| {
                    let Term::Text(field, needle, negate) = *term else {
                        return false;
                    };
                    let found = match field {
                        None => keys.iter().any(|s| s.contains(needle)) || tags.contains(needle),
                        Some(i) => keys.get(i).map_or(tags, String::as_str).contains(needle),
                    };
                    found != negate
                })
            })
        })
    }
}
impl crate::Client {
    pub fn reset_trial_filter(&mut self) {
        self.search.clear();
        self.search_index.filters = Default::default();
        self.search_index.dirty = true;
    }
    pub fn browse_request(&self) -> crate::Browse {
        let idx = &self.search_index;
        let f = idx.filters;
        let sort = match f.sort {
            Sort::Title => 0,
            Sort::Artist => 1,
            Sort::Mapper => 2,
            _ => 3,
        };
        let text = self.search.trim().to_lowercase();
        let simple = parse(&text)
            .0
            .iter()
            .flatten()
            .all(|term| matches!(term, Term::Text(..)));
        let manual = matches!(
            f.collection,
            Collection::Favorites | Collection::Named(_) | Collection::Manage
        );
        let complete = !simple
            || !matches!(f.collection, Collection::All)
            || f.pp != PP
            || f.stars != [0, 100]
            || f.reverse
            || f.group != Group::None
            || sort > 2
            || idx.named.iter().any(|r| r.query.is_some());
        crate::Browse {
            text,
            sort,
            manual: manual && !idx.named.iter().any(|r| r.query.is_some()),
            complete,
        }
    }
    pub fn set_live_page(&mut self, live: Option<crate::LivePage>) {
        let index = &mut self.search_index;
        if index.live.is_some() || live.is_some() {
            index.dirty = true;
            index.revision = None;
            index.live = live;
        }
    }
    #[doc(hidden)]
    pub fn benchmark_filter(&mut self, query: &str, id: Option<u64>) {
        self.search = query.into();
        self.search_index.filter(id);
    }
    #[doc(hidden)]
    pub fn benchmark_matches(&self) -> usize {
        self.search_index.match_count()
    }
    pub fn benchmark_window(&mut self, sort: usize, w: Option<(usize, usize, usize)>) {
        self.search_index.window = w;
        self.search_index.filters.sort = [Sort::Title, Sort::Artist, Sort::Mapper][sort];
        self.search_index.dirty = true;
    }
    pub fn set_catalogue_index(
        &mut self,
        index: Option<std::sync::Arc<dyn crate::CatalogueSearch>>,
    ) {
        self.search_index.catalogue = index;
    }
}

impl Query<'_> {
    fn candidates(
        &self,
        index: &dyn crate::CatalogueSearch,
        maps: &[MapInfo],
    ) -> Option<Vec<usize>> {
        // Only a mandatory positive text term can narrow the candidate set.
        // Fall back to the full matcher for OR, negation and tag-only queries.
        let [group] = self.0.as_slice() else {
            return None;
        };
        let (needle, tags) = group
            .iter()
            .filter_map(|term| match term {
                Term::Text(field, text, false)
                    if field.is_none_or(|n| n < 4) && text.len() >= 3 =>
                {
                    Some((*text, field.is_none()))
                }
                _ => None,
            })
            .max_by_key(|(text, _)| text.len())?;
        let count = index.rows();
        if count > maps.len() {
            return None;
        }
        let mut rows = index.candidates(needle)?;
        // Tags arrive from the ratings worker after the catalogue is published.
        if tags {
            rows.extend(
                maps[..count]
                    .iter()
                    .enumerate()
                    .filter_map(|(i, m)| m.catalogue.tags.contains(needle).then_some(i)),
            );
            rows.sort_unstable();
            rows.dedup();
        }
        rows.extend(count..maps.len());
        Some(rows)
    }
    /// The terms about a play have to be met by a single one.
    fn accepts(&self, m: &MapInfo, k: &Metadata, mode: Ruleset, plays: &[Score]) -> bool {
        self.meets(m, k, mode, plays).is_some()
    }
    /// The same, with the play that made it so when there is one.
    fn meets<'p>(
        &self,
        m: &MapInfo,
        k: &Metadata,
        mode: Ruleset,
        plays: &'p [Score],
    ) -> Option<Option<&'p Score>> {
        self.0.iter().find_map(|group| {
            if !group
                .iter()
                .filter(|t| !t.about_a_play())
                .all(|t| t.accepts(m, k, mode, plays.len()))
            {
                return None;
            }
            let mut mine = group.iter().filter(|t| t.about_a_play()).peekable();
            if mine.peek().is_none() {
                return Some(None);
            }
            let met = plays.iter().find(|p| mine.clone().all(|t| t.met_by(p)));
            met.map(Some)
        })
    }
}

/// Terms about one play of the profile in use.
pub(super) const PLAY: &[&str] = &["mod", "acc", "misses", "grade", "playpp", "combo"];

/// Nightcore speeds up like Double Time, and so on.
fn has_mod(play: &Score, code: &str) -> bool {
    let is = |m: &String, code: &str| m.eq_ignore_ascii_case(code);
    match code {
        "nm" => play.mods.is_empty(),
        "dt" => play.mods.iter().any(|m| is(m, "DT") || is(m, "NC")),
        "ht" => play.mods.iter().any(|m| is(m, "HT") || is(m, "DC")),
        "sd" => play.mods.iter().any(|m| is(m, "SD") || is(m, "PF")),
        _ => play.mods.iter().any(|m| is(m, code)),
    }
}

fn compare(op: &str, lhs: f64, rhs: f64) -> bool {
    match op {
        ">" => lhs > rhs,
        "<" => lhs < rhs,
        ">=" => lhs >= rhs,
        "<=" => lhs <= rhs,
        "!=" => lhs != rhs,
        _ => lhs == rhs,
    }
}

enum Term<'a> {
    Mod(&'a str, bool),
    Grade(&'a str, bool),
    Age(&'a str, std::time::SystemTime),
    Status(&'a str, bool),
    Mode(Ruleset, bool),
    Text(Option<usize>, &'a str, bool),
    Flag(&'a str, bool),
    Number(&'a str, &'a str, f64),
}

impl Term<'_> {
    fn about_a_play(&self) -> bool {
        match self {
            Self::Mod(..) | Self::Grade(..) => true,
            Self::Number(key, ..) => PLAY.contains(key),
            _ => false,
        }
    }
    fn met_by(&self, play: &Score) -> bool {
        match *self {
            Self::Mod(code, negate) => has_mod(play, code) != negate,
            Self::Grade(grades, negate) => {
                let mut all = grades.split(',');
                all.any(|grade| play.grade.eq_ignore_ascii_case(grade)) != negate
            }
            Self::Number(key, op, rhs) => {
                let lhs = match key {
                    "acc" => play.accuracy,
                    "misses" => f64::from(play.misses),
                    "combo" => f64::from(play.combo),
                    _ => match play.pp {
                        Some(pp) => pp,
                        None => return false,
                    },
                };
                compare(op, lhs, rhs)
            }
            _ => false,
        }
    }
    fn accepts(&self, m: &MapInfo, k: &Metadata, mode: Ruleset, plays: usize) -> bool {
        match *self {
            Self::Mod(..) | Self::Grade(..) => false,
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
                    .is_some_and(|s| needle.split(',').any(|n| s.eq_ignore_ascii_case(n)))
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
                    "played" => m.best > 0 || m.catalogue.last_played.is_some(),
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
                    "plays" => plays as f64,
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
                compare(op, lhs, rhs)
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
    "acc",
    "misses",
    "combo",
    "playpp",
    "plays",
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

/// The one name of what has several.
pub(super) fn usual(key: &str) -> &str {
    match key {
        "creator" => "mapper",
        "difficulty" => "diff",
        "sr" => "stars",
        "favourite" => "favorite",
        "accuracy" => "acc",
        "miss" => "misses",
        "mods" => "mod",
        "ruleset" => "mode",
        _ => key,
    }
}

/// Of a token in small letters.
fn structured(token: &str) -> Option<Term<'_>> {
    let (key, op, value) = split(token)?;
    let value = value.trim_matches('"');
    let key = usual(key);
    if matches!(op, "=" | ":" | "!=") {
        if key == "mod" && !value.is_empty() {
            return Some(Term::Mod(value, op == "!="));
        }
        if key == "grade" && !value.is_empty() {
            return Some(Term::Grade(value, op == "!="));
        }
        if key == "mode" {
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
        value.trim_end_matches('%').parse().ok()?
    };
    number.is_finite().then_some(Term::Number(key, op, number))
}

/// Whether it means more than a word, in small letters.
pub(super) fn known(token: &str) -> bool {
    structured(token).is_some()
}

/// Words, with those between quotes kept together.
pub(super) fn tokens(query: &str) -> impl Iterator<Item = &str> {
    let mut quoted = false;
    query
        .split(move |c: char| {
            if c == '"' {
                quoted = !quoted;
            }
            !quoted && c.is_whitespace()
        })
        .filter(|s| !s.is_empty())
}

fn parse(query: &str) -> Query<'_> {
    let term = |s| structured(s).unwrap_or_else(|| Term::Text(None, s.trim_matches('"'), false));
    let mut groups = vec![vec![]];
    for token in tokens(query) {
        if token == "|" {
            groups.push(vec![]);
        } else if let Some(group) = groups.last_mut() {
            group.push(term(token));
        }
    }
    // The other side is not typed yet.
    groups.retain(|group| !group.is_empty());
    if groups.is_empty() {
        groups.push(vec![]);
    }
    Query(groups)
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
fn a_smart_collection_looks_at_one_play_at_a_time() {
    let map = |title: &str| MapInfo {
        title: title.into(),
        ..crate::song_select::tests::fixture_map()
    };
    let play = |mods: &[&str], accuracy, misses| Score {
        own: true,
        mods: mods.iter().map(|m| (*m).into()).collect(),
        accuracy,
        misses,
        grade: "A",
        pp: Some(200.),
        ..Default::default()
    };
    let maps = [map("Good"), map("Split"), map("New")];
    let mut index = SearchIndex::default();
    index.set_plays(HashMap::from([
        (0, vec![play(&["HD", "HR"], 98.2, 3), play(&[], 90., 20)]),
        // Hard Rock on one, the accuracy on another.
        (1, vec![play(&["HR"], 91., 3), play(&["NC"], 99., 0)]),
    ]));
    let rule = "mod=HR acc>97 misses<5";
    index.set_named(
        vec![ritsu_contracts::collections::Row {
            id: 8,
            query: Some(rule.into()),
            ..Default::default()
        }],
        true,
    );
    index.update(&maps, 1, "");
    assert_eq!(index.named[0].maps, [0].into());
    let found = |query: &str| index.finds(&maps, query);
    assert_eq!(found("mod=hr | acc>98.5"), [true, true, false]);
    assert_eq!(found("mod=dt"), [false, true, false]);
    assert_eq!(found("mod!=hr"), [true, true, false]);
    assert_eq!(found("mod=nm accuracy<95%"), [true, false, false]);
    assert_eq!(found("plays=0"), [false, false, true]);
    assert_eq!(found("grade=s,a mod=nm"), [true, false, false]);
    let why = index.why(&maps, rule);
    assert_eq!(why.len(), 1);
    assert_eq!(why[&0].unwrap().misses, 3);
    assert_eq!(index.why(&maps, "title:new")[&2], None);
    assert_eq!(
        found("title:new | playpp>=200 title:good"),
        [true, false, true]
    );
    // Still being typed.
    assert_eq!(found("title:new |"), [false, false, true]);
    // A new play is enough.
    index.set_plays(HashMap::from([(2, vec![play(&["HR"], 100., 0)])]));
    index.update(&maps, 1, "");
    assert_eq!(index.named[0].maps, [2].into());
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

#[test]
fn filtered_order_matches_a_fresh_index_even_after_library_changes() {
    let mut maps = vec![crate::song_select::tests::fixture_map(); 6];
    for (m, t) in maps
        .iter_mut()
        .zip(["Zulu", "Echo", "Echo", "Amber", "Solar", "Aster"])
    {
        m.title = t.into();
    }
    let mut cached = SearchIndex::default();
    cached.update(&maps, 1, "");
    for (i, q) in [
        "title:e",
        "title:z | title:a",
        "",
        "title:echo",
        "title:o",
        "",
    ]
    .into_iter()
    .enumerate()
    {
        cached.filters.reverse = i % 2 == 0;
        cached.filters.group = if i < 2 { Group::None } else { Group::Title };
        cached.filters.reverse_groups = i % 2 == 1;
        if i == 4 {
            maps[0].title = "Omega".into();
        }
        let rev = if i < 4 { 1 + (1 << 32) } else { 2 };
        cached.update(&maps, rev, q);
        let mut fresh = SearchIndex {
            filters: cached.filters,
            ..Default::default()
        };
        fresh.update(&maps, rev, q);
        assert_eq!(cached.matches, fresh.matches);
        assert_eq!(cached.groups, fresh.groups);
        assert_eq!(cached.positions, fresh.positions);
    }
}

#[test]
fn last_played_includes_attempts_without_a_score() {
    let mut maps = vec![crate::song_select::tests::fixture_map(); 3];
    for map in &mut maps {
        map.best = 0;
        map.catalogue.last_played = None;
    }
    maps[0].best = 5000;
    maps[0].catalogue.last_played = Some(std::time::UNIX_EPOCH);
    maps[1].catalogue.last_played = Some(std::time::SystemTime::now());
    let mut index = SearchIndex::default();
    index.filters.sort = Sort::LastPlayed;
    index.update(&maps, 1, "");
    assert_eq!(index.matches, [1, 0, 2]);
    index.filters.collection = Collection::Played;
    index.update(&maps, 1, "");
    assert_eq!(index.matches, [1, 0]);
}
