//! Scores, beatmaps and profiles as rows.
use super::{combos::Job, *};
use ritsu_client::finder::{self, difficulty, Icon};
use ritsu_contracts::{
    profiles::{grade, Book, Play, PlayConfig},
    MapInfo,
};
use ritsu_framework::ui::drawing;
use ritsu_lang::count;
use std::{
    collections::{BTreeSet, HashMap},
    io::Read,
    path::Path,
    rc::Rc,
};

/// The search draws fewer, but looks through these.
const MOST: usize = 500;
/// Scores whose full combo is worked out.
const COMBOS: usize = 100;

fn whole(value: f64) -> String {
    finder::grouped(value.round().max(0.) as u64)
}
pub(super) fn pp(value: f64) -> String {
    format!("{} pp", whole(value))
}

/// Another local profile.
pub(super) struct Other {
    name: String,
    book: Book,
}

/// What the total of a profile would be with one more score.
pub(super) struct Projection {
    pub now: f64,
    /// The best score on this difficulty, which a new one replaces.
    previous: f64,
    others: Vec<f64>,
}
pub(super) enum Goal {
    Reached,
    Needs(f64),
}
impl Projection {
    fn new(book: &Book, id: &str) -> Self {
        let summary = book.summary();
        let mut previous: f64 = 0.;
        let mut others = vec![];
        for i in summary.best {
            let p = &book.plays[i];
            let pp = p.pp.unwrap_or_default();
            if p.map == id {
                previous = pp;
            } else {
                others.push(pp);
            }
        }
        Self {
            now: summary.pp,
            previous,
            others,
        }
    }
    pub fn after(&self, pp: f64) -> f64 {
        let scores = &self.others;
        let pp = pp.max(self.previous);
        let at = scores.partition_point(|x| *x > pp);
        let weighted = scores[..at]
            .iter()
            .copied()
            .chain([pp])
            .chain(scores[at..].iter().copied())
            .rev()
            .fold(0., |sum, p| p + sum * 0.95);
        weighted + (417. - 1. / 3.) * (1. - 0.995_f64.powf((scores.len() + 1) as f64))
    }
    pub fn reach(&self, total: f64) -> Goal {
        if total <= self.now {
            return Goal::Reached;
        }
        let (mut low, mut high) = (0., total);
        for _ in 0..55 {
            let middle = (low + high) * 0.5;
            if self.after(middle) < total {
                low = middle
            } else {
                high = middle
            }
        }
        Goal::Needs(high)
    }
}

fn pins(dir: &std::path::Path) -> Result<BTreeSet<String>, String> {
    match std::fs::read(dir.join("marked-scores.json")) {
        Ok(data) => serde_json::from_slice(&data).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn key(p: &Play, i: usize) -> String {
    format!("{}-{}-{i}", p.map, p.unix_seconds)
}
// Match RitsuLocalCommandFamilies.recommendRitsuMaps. The book has no star
// snapshots, so use the current browser's known ratings for recorded plays.
fn recommendations(library: &Library, book: &Book) -> (f64, Vec<(usize, f64)>) {
    let mut ids = HashMap::new();
    let mut sources = HashMap::new();
    for play in &book.plays {
        if !play.map.is_empty() {
            *ids.entry(play.map.as_str()).or_insert(0_u64) += 1;
        }
        if !play.source.is_empty() {
            *sources.entry(play.source.as_str()).or_insert(0_u64) += 1;
        }
    }
    let mut total = 0.;
    let mut count = 0;
    let mut candidates = Vec::new();
    let mut seen = BTreeSet::new();
    for (i, (map, id)) in library.maps.iter().zip(&library.ids).enumerate() {
        let Some(stars) = map
            .difficulty
            .map(|d| d.stars)
            .filter(|s| s.is_finite() && *s > 0.)
        else {
            continue;
        };
        if map.catalogue.converted || (!id.is_empty() && !seen.insert(id.as_str())) {
            continue;
        }
        let plays = if id.is_empty() {
            library
                .files
                .get(i)
                .and_then(|path| path.file_name()?.to_str())
                .and_then(|name| sources.get(name))
        } else {
            ids.get(id.as_str())
        };
        if let Some(&n) = plays {
            total += stars * n as f64;
            count += n;
        } else {
            candidates.push((i, stars));
        }
    }
    let target = if count == 0 { 3. } else { total / count as f64 };
    candidates.sort_by(|a, b| (a.1 - target).abs().total_cmp(&(b.1 - target).abs()));
    candidates.truncate(20);
    (target, candidates)
}

/// The scores a command looks through, and the library they belong to.
struct Scores<'a> {
    book: &'a Book,
    history: Option<&'a crate::profiles::native::History>,
    maps: &'a [MapInfo],
    /// Library row of each difficulty.
    rows: HashMap<&'a str, usize>,
    marked: BTreeSet<String>,
    now: u64,
}
impl Scores<'_> {
    fn is_marked(&self, i: usize) -> bool {
        let p = &self.book.plays[i];
        self.marked.contains(&match (self.history, &p.replay) {
            (Some(h), Some(file)) => format!("{:?}/{}/{file}", h.mode, p.map),
            _ => key(p, i),
        })
    }
    fn choice(&self, i: usize) -> Choice {
        if self.history.is_none() {
            return Choice::Score(i);
        }
        let p = &self.book.plays[i];
        p.replay.as_ref().map_or(Choice::Info, |file| {
            Choice::Native(p.map.clone(), file.clone())
        })
    }
    fn row(&self, i: usize) -> (Row, Choice) {
        let p = &self.book.plays[i];
        let map = self.rows.get(&p.map[..]).map(|&row| &self.maps[row]);
        let ago = finder::ago(self.now.saturating_sub(p.unix_seconds));
        let mut note = map.map_or(String::new(), |map| format!("{} · ", map.version));
        note.push_str(&format!("{:.2}% · {ago}", p.accuracy));
        if let Some(rate) = p.native_rate {
            note.push_str(&format!(" · {rate:.2}×"));
        }
        let chips = match (self.history, &p.config) {
            (Some(h), _) => modes::codes(h.mode, p.mods),
            (None, Some(config)) => finder::codes(config),
            (None, None) => finder::codes(&PlayConfig::standard(p.mods)),
        };
        let icon = self
            .history
            .map_or_else(|| grade(p.accuracy, p.misses, false), |h| h.grades[i]);
        let row = Row {
            note,
            chips,
            icon: Icon::Grade(icon),
            value: p.pp.map_or(String::new(), pp),
            words: map.map_or(String::new(), |map| {
                format!("{} {}", map.artist, map.creator)
            }),
            key: if self.is_marked(i) { "★" } else { "" }.into(),
            ..Row::new("score", map.map_or(&p.title, |map| &map.title))
        };
        (row, self.choice(i))
    }
    /// The same score with this instead of its pp.
    fn with(&self, i: usize, value: String) -> (Row, Choice) {
        let (row, choice) = self.row(i);
        (Row { value, ..row }, choice)
    }
}

impl App {
    /// Scores of the mode on screen. Other modes are read once per opening.
    fn read_history(&mut self) -> Result<Option<Rc<crate::profiles::native::History>>, String> {
        use crate::profiles::native::{History, Sources};
        let Some(mode) = self.modes.mode else {
            return Ok(None);
        };
        if let Some(known) = self.commands.history.clone().filter(|h| h.mode == mode) {
            return Ok(Some(known));
        }
        let read = History::load(&self.lib.dir, mode, Sources::new(self, mode))?;
        let read = Rc::new(read);
        self.commands.history = Some(read.clone());
        Ok(Some(read))
    }
    fn read_others(&mut self) -> Result<(), String> {
        use crate::profiles::native::{History, Sources};
        if self.commands.others.is_some() {
            return Ok(());
        }
        let root = self.lib.dir.parent().ok_or("No profiles folder")?;
        let mut others = vec![];
        for (dir, name) in crate::preferences::profiles(root) {
            let dir = root.join(dir);
            if dir == self.lib.dir {
                continue;
            }
            let book = match self.modes.mode {
                Some(mode) => History::load(&dir, mode, Sources::new(self, mode))?.book,
                None => crate::profiles::read(&dir)?,
            };
            others.push(Other { name, book });
        }
        self.commands.others = Some(others);
        Ok(())
    }
    pub(super) fn projection(&mut self) -> Result<Projection, String> {
        if !self.modes.active() {
            self.lib.select_linked(self.selected)?;
        }
        let history = self.read_history()?;
        let book = history
            .as_ref()
            .map_or_else(|| self.ui.command_book(), |h| &h.book);
        let ids = &self.browser_library().ids;
        let id = ids.get(self.browser_selected()).map_or("", String::as_str);
        Ok(Projection::new(book, id))
    }

    pub(super) fn command_report(&mut self, name: &str, text: &str) -> Result<Report, String> {
        if !self.modes.active() && name == "scores" {
            self.lib.select_linked(self.selected)?;
        }
        if matches!(name, "compare profile" | "compare top") {
            self.read_others()?;
        }
        let history = self.read_history()?;
        let library = self.browser_library();
        let selected = self.browser_selected();
        let id = library.ids.get(selected).map_or("", String::as_str);
        let ids = library.ids.iter().enumerate();
        let scores = Scores {
            book: history
                .as_ref()
                .map_or_else(|| self.ui.command_book(), |h| &h.book),
            history: history.as_deref(),
            maps: &library.maps,
            rows: ids
                .filter(|(at, id)| !id.is_empty() && *at < library.maps.len())
                .map(|(at, id)| (&id[..], at))
                .collect(),
            marked: pins(&self.lib.dir)?,
            now: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |time| time.as_secs()),
        };
        let book = scores.book;
        let mut report = Report::default();
        let mut list: Vec<usize> = (0..book.plays.len()).collect();
        let best = |list: &mut Vec<usize>| {
            list.sort_by(|&a, &b| {
                let pp = |i: usize| book.plays[i].pp.unwrap_or(-1.);
                pp(b).total_cmp(&pp(a))
            })
        };
        match name {
            "strains" => {
                let config = &self.config;
                let map = beatmap(&self.lib.source(self.selected)?, config, None)?;
                let rosu_pp::any::Strains::Osu(strains) = rosu_pp::Difficulty::new()
                    .mods(config.mods)
                    .clock_rate(config.rate())
                    .checked_strains(&map)
                    .map_err(|_| "Cannot calculate this map")?
                else {
                    return Err("Choose an osu!standard difficulty".into());
                };
                let map = &library.maps[self.selected];
                report.title = format!("{} [{}]", map.title, map.version);
                report.graph = Some(Graph {
                    lines: vec![("Aim".into(), strains.aim), ("Speed".into(), strains.speed)],
                    step: STRAIN,
                });
                return Ok(report);
            }
            "recommend" => {
                let (target, near) = recommendations(library, book);
                let target = format!("{target:.2}");
                report.title = fill("command.near", &[("stars", &target)]);
                let rows = near.into_iter();
                let rows = rows.map(|(at, _)| (difficulty(&library.maps, at), at));
                report.rows = rows
                    .map(|(row, at)| (row, Choice::Map(at, false)))
                    .collect();
                return Ok(report);
            }
            "compare profile" => {
                let others = self.commands.others.iter().flatten();
                report.rows = others
                    .map(|other| {
                        let sum = other.book.summary();
                        let plays = count("command.plays", other.book.plays.len());
                        let row = Row {
                            icon: Icon::Drawing(drawing::USER),
                            note: format!("{:.2}% · {plays}", sum.accuracy),
                            value: pp(sum.pp),
                            ..Row::new("profile", &other.name)
                        };
                        (row, Choice::Ranking)
                    })
                    .collect();
                return Ok(report);
            }
            "compare top" => {
                let others = self.commands.others.iter().flatten();
                let low = text.to_lowercase();
                let chosen = others
                    .clone()
                    .find(|other| !text.is_empty() && low == other.name.to_lowercase());
                let Some(chosen) = chosen else {
                    let named = others.filter(|other| other.name.to_lowercase().contains(&low));
                    let rows = named.map(|other| Row {
                        icon: Icon::Drawing(drawing::USER),
                        value: pp(other.book.summary().pp),
                        types: format!("/compare top {}", other.name),
                        ..Row::new("profile", &other.name)
                    });
                    report.rows = rows.map(|row| (row, Choice::Info)).collect();
                    return Ok(report);
                };
                let theirs = chosen.book.summary().best.into_iter();
                let theirs: HashMap<_, _> = theirs
                    .map(|i| &chosen.book.plays[i])
                    .map(|p| (&p.map[..], p.pp.unwrap_or_default()))
                    .collect();
                for i in book.summary().best {
                    let p = &book.plays[i];
                    if let Some(their) = theirs.get(&p.map[..]) {
                        let mine = p.pp.unwrap_or_default();
                        let value = format!("{} / {}", whole(mine), pp(*their));
                        report.rows.push(scores.with(i, value));
                    }
                }
                return Ok(report);
            }
            "mostplayed" => {
                let mut counts = HashMap::new();
                for (i, p) in book.plays.iter().enumerate() {
                    let row = counts.entry(&p.map).or_insert((0usize, i));
                    row.0 += 1;
                    row.1 = i;
                }
                let mut most: Vec<_> = counts.into_values().collect();
                most.sort_by_key(|row| std::cmp::Reverse(*row));
                for (n, i) in most.into_iter().take(MOST) {
                    let plays = count("command.plays", n);
                    let at = scores.rows.get(&book.plays[i].map[..]);
                    report.rows.push(match at {
                        Some(&at) => {
                            let row = Row {
                                value: plays,
                                ..difficulty(&library.maps, at)
                            };
                            (row, Choice::Map(at, false))
                        }
                        None => scores.with(i, plays),
                    });
                }
                return Ok(report);
            }
            "nochoke" => {
                list = book.summary().best;
                list.retain(|&i| book.plays[i].misses > 0);
                list.truncate(COMBOS);
                let combos = &self.commands.combos;
                report.rows = list
                    .iter()
                    .map(|&i| {
                        let now = book.plays[i].pp.unwrap_or_default();
                        let value = match combos.get(i) {
                            Some(full) => {
                                format!("{} → {}", whole(now), pp(full))
                            }
                            None => pp(now),
                        };
                        scores.with(i, value)
                    })
                    .collect();
                if !combos.started() {
                    let jobs = list.iter().filter_map(|&i| {
                        let play = &book.plays[i];
                        let file = match &history {
                            Some(h) => h.maps.get(&play.map)?.clone(),
                            None => {
                                let at = scores.rows.get(&play.map[..])?;
                                self.lib.source(*at).ok()?
                            }
                        };
                        Some(Job {
                            score: i,
                            file,
                            play: play.clone(),
                            mode: self.modes.mode,
                        })
                    });
                    let jobs = jobs.collect();
                    self.commands.combos.start(jobs);
                }
                return Ok(report);
            }
            "top" => list = book.summary().best,
            "scores" | "compare score" => {
                list.retain(|&i| book.plays[i].map == id);
                list.sort_by_key(|&i| std::cmp::Reverse(book.plays[i].score));
            }
            "pinned" => {
                list.retain(|&i| scores.is_marked(i));
                best(&mut list);
            }
            "mapper top" => {
                let mapper = |i: usize| {
                    let row = scores.rows.get(&book.plays[i].map[..]);
                    row.map(|&row| &library.maps[row].creator[..])
                };
                let low = text.to_lowercase();
                let of = |i: &usize| {
                    mapper(*i).is_some_and(|name| name.to_lowercase() == low && !low.is_empty())
                };
                if !list.iter().any(of) {
                    let mut counts: HashMap<&str, usize> = HashMap::new();
                    for name in list.iter().filter_map(|&i| mapper(i)) {
                        if name.to_lowercase().contains(&low) {
                            *counts.entry(name).or_default() += 1;
                        }
                    }
                    let mut counts: Vec<_> = counts.into_iter().collect();
                    counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
                    let rows = counts.into_iter().map(|(name, n)| Row {
                        icon: Icon::Drawing(drawing::USER),
                        note: count("command.scores_count", n),
                        types: format!("/mapper top {name}"),
                        ..Row::new("mapper", name)
                    });
                    report.rows = rows.map(|row| (row, Choice::Info)).collect();
                    return Ok(report);
                }
                list.retain(of);
                best(&mut list);
            }
            "history" | "recent" => {
                list.sort_by_key(|&i| std::cmp::Reverse(book.plays[i].unix_seconds));
                if name == "recent" {
                    list.truncate(1);
                }
            }
            _ => return Err("Unknown command".into()),
        }
        report.rows = list.into_iter().take(MOST).map(|i| scores.row(i)).collect();
        Ok(report)
    }
    pub(super) fn toggle_native_mark(&self, id: &str, file: &str) -> Result<(), String> {
        let mode = self.modes.mode.ok_or("Mode changed")?;
        self.toggle_key(format!("{mode:?}/{id}/{file}"))
    }
    pub(super) fn toggle_mark(&self, i: usize) -> Result<(), String> {
        let p = self
            .ui
            .command_book()
            .plays
            .get(i)
            .ok_or("Score unavailable")?;
        self.toggle_key(key(p, i))
    }
    fn toggle_key(&self, key: String) -> Result<(), String> {
        let mut marks = pins(&self.lib.dir)?;
        if !marks.remove(&key) {
            marks.insert(key);
        }
        atomic(
            &self.lib.dir.join("marked-scores.json"),
            &serde_json::to_vec(&marks).map_err(|e| e.to_string())?,
        )
    }
}

/// Seconds between two strains of the calculator.
pub(super) const STRAIN: f64 = 0.4;

pub(super) fn beatmap(
    file: &Path,
    config: &PlayConfig,
    check: Option<&str>,
) -> Result<rosu_pp::Beatmap, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(file)
        .and_then(|f| f.take(8_000_001).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() > 8_000_000
        || check.is_some_and(|id| blake3::hash(&bytes).to_hex().as_str() != id)
    {
        return Err("Map changed or exceeds calculator size limit".into());
    }
    let mut map = rosu_pp::Beatmap::from_bytes(&bytes).map_err(|e| e.to_string())?;
    crate::difficulty::apply_stats(&mut map, config);
    Ok(map)
}
/// The same accuracy, without the misses.
pub(super) fn full_combo(p: &Play, file: &Path) -> Result<f64, String> {
    let config = p.replay_config()?;
    if !config.supports_pp() {
        return Err("PP unavailable for these mods".into());
    }
    let map = beatmap(file, &config, Some(&p.map))?;
    let result = rosu_pp::osu::OsuPerformance::new(&map)
        .mods(config.mods)
        .clock_rate(config.rate())
        .lazer(true)
        .accuracy(p.accuracy)
        .misses(0)
        .checked_calculate();
    Ok(result.map_err(|_| "PP unavailable")?.pp)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recommendations_weight_plays_and_skip_unknown_converted_and_played() {
        let temp = tempfile::tempdir().unwrap();
        let mut library = Library::new(temp.path().join("profile"));
        let file = temp.path().join("pulse.osu");
        std::fs::write(&file, include_bytes!("../../../../fixtures/pulse.osu")).unwrap();
        std::fs::write(temp.path().join("pulse.wav"), b"dummy").unwrap();
        library.scan(temp.path()).unwrap();
        let map = library.maps[0].clone();
        library.maps = vec![map; 6];
        library.ids = ["a", "b", "c", "d", "e", "f"].map(String::from).to_vec();
        for (map, stars) in library.maps.iter_mut().zip([6., 3., 5., 3.1, 0., 4.99]) {
            map.difficulty = Some(ritsu_contracts::Difficulty {
                stars,
                ..Default::default()
            });
        }
        library.maps[5].catalogue.converted = true;
        let mut book = Book::default();
        assert_eq!(recommendations(&library, &book).1[0], (1, 3.));
        for id in ["a", "a", "b"] {
            book.plays.push(Play {
                map: id.into(),
                ..Default::default()
            });
        }
        assert_eq!(
            recommendations(&library, &book),
            (5., vec![(2, 5.), (3, 3.1)])
        );
    }

    #[test]
    fn a_projection_replaces_the_score_on_the_same_difficulty() {
        let mut book = Book::default();
        book.plays.push(Play {
            map: "a".into(),
            score: 1,
            pp: Some(100.),
            ..Default::default()
        });
        let same = Projection::new(&book, "a");
        assert_eq!(format!("{:.2}", same.now), "102.08");
        assert_eq!(format!("{:.2}", same.after(80.)), "102.08");
        assert!(matches!(same.reach(100.), Goal::Reached));
        let new = Projection::new(&book, "b");
        assert!(new.after(80.) > new.now);
        let Goal::Needs(score) = new.reach(200.) else {
            panic!()
        };
        assert!((new.after(score) - 200.).abs() < 0.01);
    }
}
