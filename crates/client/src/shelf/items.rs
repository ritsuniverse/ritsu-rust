//! What a list holds, in which order. Nothing is drawn here.
use ritsu_contracts::{MapInfo, collections::Row};
use std::collections::{BTreeSet, HashMap};

/// One line of a list. Installed beatmaps go by set, collections by difficulty.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Item {
    /// Place among the installed sets.
    Set(usize),
    /// Row of the library.
    Map(usize),
    /// Number of a set in the catalogues.
    Online(u64),
}

/// What the player looks at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Place {
    #[default]
    Installed,
    /// A collection or one of its folders.
    Node(u64),
    /// The catalogues.
    Get,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Sort {
    #[default]
    Title,
    Artist,
    Difficulty,
    Length,
    Bpm,
    Added,
    Status,
}
impl Sort {
    pub const ALL: [Self; 7] = [
        Self::Title,
        Self::Artist,
        Self::Difficulty,
        Self::Length,
        Self::Bpm,
        Self::Added,
        Self::Status,
    ];
}

/// The difficulties of the library by beatmap.
#[derive(Default)]
pub(crate) struct Sets {
    /// Rows of each one, the easiest first.
    pub list: Vec<Vec<usize>>,
    /// The set of each row.
    of: Vec<usize>,
    /// Those a catalogue also has, by its number.
    pub online: HashMap<u64, usize>,
    names: HashMap<[String; 3], usize>,
}

fn names(title: &str, artist: &str, creator: &str) -> [String; 3] {
    [title, artist, creator].map(|name| name.trim().to_lowercase())
}

impl Sets {
    pub fn new(maps: &[MapInfo], keep: impl Fn(usize) -> bool) -> Self {
        #[derive(PartialEq, Eq, Hash)]
        enum Key<'a> {
            Mark(&'a str),
            Names([&'a str; 3]),
        }
        let mut sets = Self {
            of: vec![usize::MAX; maps.len()],
            ..Default::default()
        };
        let mut known = HashMap::new();
        for (row, map) in maps.iter().enumerate().filter(|(row, _)| keep(*row)) {
            let mark = map.catalogue.set_id.as_deref();
            let key = mark.map_or(
                Key::Names([&map.title, &map.artist, &map.creator]),
                Key::Mark,
            );
            let set = *known.entry(key).or_insert_with(|| {
                let set = sets.list.len();
                sets.list.push(vec![]);
                let names = names(&map.title, &map.artist, &map.creator);
                sets.names.entry(names).or_insert(set);
                let number = mark.and_then(|mark| mark.strip_prefix("download-"));
                if let Some(id) = number.and_then(|id| id.parse().ok()) {
                    sets.online.insert(id, set);
                }
                set
            });
            sets.list[set].push(row);
            sets.of[row] = set;
        }
        sets.order(maps);
        sets
    }

    /// Stars arrive little by little.
    pub fn order(&mut self, maps: &[MapInfo]) {
        let stars = |row: &usize| maps[*row].difficulty.map_or(f64::INFINITY, |d| d.stars);
        for rows in &mut self.list {
            rows.sort_by(|a, b| stars(a).total_cmp(&stars(b)));
        }
    }

    pub fn of(&self, row: usize) -> Option<usize> {
        self.of.get(row).copied().filter(|&set| set != usize::MAX)
    }

    /// One downloaded here has its number. A linked library only has names.
    pub fn installed(&self, set: &ritsu_contracts::catalogue::Set) -> Option<usize> {
        let named = || {
            self.names
                .get(&names(&set.title, &set.artist, &set.creator))
        };
        self.online.get(&set.id).or_else(named).copied()
    }

    /// Difficulties of a line, of which `Online` has none by itself.
    pub fn rows(&self, item: Item) -> &[usize] {
        match item {
            Item::Set(set) => self.list.get(set).map_or(&[], Vec::as_slice),
            Item::Map(row) => {
                let rows = self.of(row).map_or(&[][..], |set| &self.list[set]);
                let at = rows.iter().position(|&other| other == row);
                at.map_or(&[], |at| &rows[at..=at])
            }
            Item::Online(_) => &[],
        }
    }
}

/// The one played when nobody chose: not the hardest.
pub(super) fn usual(rows: &[usize]) -> Option<usize> {
    rows.get(rows.len().checked_sub(1)?.min(2)).copied()
}

/// How the list is asked for.
pub(super) struct Query<'a> {
    pub node: Option<&'a Row>,
    pub sort: Sort,
    pub reverse: bool,
    /// With what the folders of a folder hold.
    pub deep: bool,
    /// Whether the search accepts a difficulty.
    pub found: &'a dyn Fn(usize) -> bool,
}

pub(super) fn list(maps: &[MapInfo], sets: &Sets, query: &Query<'_>) -> Vec<Item> {
    let mut items: Vec<Item> = match query.node {
        None => (0..sets.list.len())
            .filter(|&set| sets.list[set].iter().any(|&row| (query.found)(row)))
            .map(Item::Set)
            .collect(),
        Some(node) => {
            let rows = if query.deep { &node.maps } else { &node.own };
            let rows = rows.iter().copied();
            rows.filter(|&row| sets.of(row).is_some() && (query.found)(row))
                .map(Item::Map)
                .collect()
        }
    };
    order(maps, sets, query.sort, query.reverse, &mut items);
    items
}

/// Unknown values always come last.
fn order(maps: &[MapInfo], sets: &Sets, sort: Sort, reverse: bool, items: &mut Vec<Item>) {
    let first = |item: &Item| sets.rows(*item).first().map(|&row| &maps[row]);
    let most = |item: &Item, value: &dyn Fn(&MapInfo) -> Option<f64>| {
        let values = sets.rows(*item).iter().filter_map(|&row| value(&maps[row]));
        values.reduce(f64::max)
    };
    let title = |item: &Item| {
        let map = first(item);
        let lower = |text: &str| text.to_lowercase();
        let stars = most(item, &|map| Some(map.difficulty?.stars));
        (
            map.map_or(String::new(), |m| lower(&m.title)),
            map.map_or(String::new(), |m| lower(&m.artist)),
            (stars.unwrap_or(0.) * 1000.) as u64,
        )
    };
    items.sort_by_cached_key(title);
    match sort {
        Sort::Title => {
            if reverse {
                items.reverse();
            }
            return;
        }
        Sort::Artist => {
            items.sort_by_cached_key(|item| first(item).map(|m| m.artist.to_lowercase()));
            if reverse {
                items.reverse();
            }
            return;
        }
        _ => {}
    }
    let value = |item: &Item| match sort {
        Sort::Difficulty => most(item, &|map| Some(map.difficulty?.stars)),
        Sort::Length => most(item, &|map| Some(map.duration_ms)),
        Sort::Bpm => most(item, &|map| {
            map.difficulty.map(|d| d.bpm).filter(|b| *b > 0.)
        }),
        // The newest first.
        Sort::Added => most(item, &|map| {
            let since = map.catalogue.added?.duration_since(std::time::UNIX_EPOCH);
            Some(since.ok()?.as_secs_f64())
        })
        .map(|seconds| -seconds),
        Sort::Status => first(item).and_then(|map| rank(map.catalogue.status)),
        Sort::Title | Sort::Artist => None,
    };
    let mut keyed: Vec<_> = items.drain(..).map(|item| (value(&item), item)).collect();
    keyed.sort_by(|(a, _), (b, _)| match (a, b) {
        (Some(a), Some(b)) if reverse => b.total_cmp(a),
        (Some(a), Some(b)) => a.total_cmp(b),
        (a, b) => b.is_some().cmp(&a.is_some()),
    });
    items.extend(keyed.into_iter().map(|(_, item)| item));
}

/// From the official ones to the abandoned ones.
fn rank(status: Option<i32>) -> Option<f64> {
    Some(match status? {
        1 => 0.,
        2 => 1.,
        3 => 2.,
        4 => 3.,
        0 => 4.,
        -1 => 5.,
        -2 => 6.,
        _ => return None,
    })
}

/// What is selected, with where a range starts.
#[derive(Default)]
pub(super) struct Picked {
    pub items: BTreeSet<Item>,
    pub anchor: Option<Item>,
    pub last: Option<Item>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Pick {
    Only,
    Toggle,
    Range,
}

impl Picked {
    pub fn only(&mut self, item: Item) {
        self.items.clear();
        self.items.insert(item);
        (self.anchor, self.last) = (Some(item), Some(item));
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    pub fn has(&self, item: Item) -> bool {
        self.items.contains(&item)
    }
    /// The only one, when there is one.
    pub fn single(&self) -> Option<Item> {
        let first = self.items.first().copied();
        first.filter(|_| self.items.len() == 1)
    }
    pub fn pick(&mut self, list: &[Item], item: Item, how: Pick) {
        let place = |item| list.iter().position(|&other| other == item);
        match how {
            Pick::Only => self.only(item),
            Pick::Toggle => {
                if !self.items.remove(&item) {
                    self.items.insert(item);
                }
                (self.anchor, self.last) = (Some(item), Some(item));
            }
            Pick::Range => {
                let from = self.anchor.and_then(place).unwrap_or(0);
                let to = place(item).unwrap_or(from);
                self.items.clear();
                let range = from.min(to)..=from.max(to);
                self.items.extend(list.get(range).unwrap_or_default());
                self.last = Some(item);
            }
        }
    }
    pub fn all(&mut self, list: &[Item]) {
        self.items = list.iter().copied().collect();
        self.last = list.last().copied();
        self.anchor = list.first().copied();
    }
    /// Forgets those the list lost.
    pub fn keep(&mut self, list: &[Item]) {
        if self.items.is_empty() {
            return;
        }
        let there: std::collections::HashSet<_> = list.iter().copied().collect();
        self.items.retain(|item| there.contains(item));
        self.last = self.last.filter(|item| self.items.contains(item));
        self.last = self.last.or(self.items.last().copied());
        self.anchor = self.anchor.filter(|item| there.contains(item));
    }
    /// In the order of the list.
    pub fn of(&self, list: &[Item]) -> Vec<Item> {
        let picked = list.iter().filter(|item| self.has(**item));
        picked.copied().collect()
    }
}

/// A name that no other collection or folder of the same place has.
pub(super) fn free_name(nodes: &[Row], parent: Option<u64>, name: &str) -> String {
    let taken = |name: &str| {
        let near = nodes.iter().filter(|row| row.parent == parent);
        let name = name.to_lowercase();
        near.map(|row| row.name.to_lowercase()).any(|n| n == name)
    };
    let mut names = std::iter::once(name.to_owned());
    names
        .by_ref()
        .chain((2..).map(|n| format!("{name} {n}")))
        .find(|name| !taken(name))
        .unwrap_or_default()
}

/// The collection a node belongs to. The rows come in the order of the tree.
pub(super) fn root(nodes: &[Row], id: u64) -> Option<&Row> {
    let mut at = nodes.iter().find(|row| row.id == id)?;
    while let Some(parent) = at.parent {
        at = nodes.iter().find(|row| row.id == parent)?;
    }
    Some(at)
}

/// Whether `id` is `of` or inside it.
pub(super) fn inside(nodes: &[Row], id: u64, of: u64) -> bool {
    let mut at = Some(id);
    while let Some(id) = at {
        if id == of {
            return true;
        }
        at = nodes.iter().find(|r| r.id == id).and_then(|r| r.parent);
    }
    false
}

/// The deepest folders that hold one of these, or their collection.
pub(super) fn homes<'a>(nodes: &'a [Row], rows: &[usize]) -> Vec<&'a Row> {
    let holds = |node: &&Row| match node.query {
        Some(_) => rows.iter().any(|row| node.maps.contains(row)),
        None => rows.iter().any(|row| node.own.contains(row)),
    };
    nodes.iter().filter(holds).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritsu_contracts::Difficulty;

    fn map(title: &str, version: &str, stars: Option<f64>) -> MapInfo {
        MapInfo {
            title: title.into(),
            version: version.into(),
            difficulty: stars.map(|stars| Difficulty {
                stars,
                bpm: 100. * stars,
                ..Default::default()
            }),
            ..crate::song_select::tests::fixture_map()
        }
    }
    fn library() -> Vec<MapInfo> {
        vec![
            map("Beta", "Expert", Some(6.)),
            map("Beta", "Easy", Some(1.5)),
            map("alpha", "Hard", None),
            map("Gamma", "Insane", Some(4.)),
        ]
    }
    fn sorted(sort: Sort, reverse: bool) -> Vec<Item> {
        let maps = library();
        let sets = Sets::new(&maps, |_| true);
        let query = Query {
            node: None,
            sort,
            reverse,
            deep: true,
            found: &|_| true,
        };
        list(&maps, &sets, &query)
    }

    #[test]
    fn difficulties_of_a_beatmap_make_one_line() {
        let maps = library();
        let sets = Sets::new(&maps, |row| row != 3);
        assert_eq!(sets.list, [vec![1, 0], vec![2]]);
        assert_eq!((sets.of(0), sets.of(3)), (Some(0), None));
        assert_eq!(sets.rows(Item::Map(0)), [0]);
        assert_eq!(usual(&[5]), Some(5));
        assert_eq!(usual(&[5, 6, 7, 8]), Some(7));
        assert_eq!(usual(&[]), None);
    }

    #[test]
    fn unknown_values_stay_at_the_end_both_ways() {
        let set = Item::Set;
        assert_eq!(sorted(Sort::Title, false), [set(1), set(0), set(2)]);
        assert_eq!(sorted(Sort::Title, true), [set(2), set(0), set(1)]);
        assert_eq!(sorted(Sort::Difficulty, false), [set(2), set(0), set(1)]);
        assert_eq!(sorted(Sort::Difficulty, true), [set(0), set(2), set(1)]);
    }

    #[test]
    fn a_linked_beatmap_is_recognised_by_its_names() {
        use ritsu_contracts::catalogue::{Media, Set, Source};
        let mut maps = library();
        maps[3].catalogue.set_id = Some("download-42".into());
        let sets = Sets::new(&maps, |_| true);
        let mut online = Set {
            id: 42,
            title: "Renamed".into(),
            artist: String::new(),
            creator: String::new(),
            status: None,
            charts: vec![],
            seconds: 0,
            bpm: 0.,
            media: Media {
                source: Source::Torii,
                id: 42,
                local: false,
            },
        };
        assert_eq!(sets.installed(&online), Some(2));
        online.id = 7;
        assert_eq!(sets.installed(&online), None);
        online.title = "BETA".into();
        online.artist.clone_from(&maps[0].artist);
        online.creator.clone_from(&maps[0].creator);
        assert_eq!(sets.installed(&online), Some(0));
    }

    #[test]
    fn ranges_start_at_the_last_simple_choice() {
        let list: Vec<_> = (0..6).map(Item::Map).collect();
        let mut picked = Picked::default();
        picked.pick(&list, list[4], Pick::Only);
        picked.pick(&list, list[2], Pick::Range);
        assert_eq!(picked.of(&list), list[2..=4]);
        picked.pick(&list, list[5], Pick::Range);
        assert_eq!(picked.of(&list), list[4..=5]);
        picked.pick(&list, list[4], Pick::Toggle);
        assert_eq!(picked.single(), Some(list[5]));
        picked.keep(&list[..3]);
        assert!(picked.items.is_empty() && picked.last.is_none());
    }

    #[test]
    fn names_and_places_in_the_tree() {
        let row = |id, parent, name: &str, own: &[usize]| Row {
            id,
            parent,
            name: name.into(),
            own: own.iter().copied().collect(),
            ..Default::default()
        };
        let nodes = [
            row(1, None, "Aim", &[4]),
            row(2, Some(1), "Fast", &[0, 1]),
            row(3, None, "New collection", &[1]),
        ];
        assert_eq!(
            free_name(&nodes, None, "new collection"),
            "new collection 2"
        );
        assert_eq!(free_name(&nodes, Some(1), "Aim"), "Aim");
        assert_eq!(root(&nodes, 2).unwrap().id, 1);
        assert!(inside(&nodes, 2, 1) && !inside(&nodes, 3, 1));
        let ids = |rows: &[usize]| -> Vec<_> { homes(&nodes, rows).iter().map(|r| r.id).collect() };
        assert_eq!(ids(&[1]), [2, 3]);
        assert_eq!(ids(&[9]), [0u64; 0]);
    }
}
