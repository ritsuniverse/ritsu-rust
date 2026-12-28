//! What Song Select says about the selected difficulty. Files are read and
//! worked out on a thread, one at a time, the last selection first.
use super::{difficulty, mode_index, preferences, profiles, App, Screen};
use crate::{catch_maps, mania_maps, native_maps, taiko_maps};
use ritsu_contracts::{
    picked::Picked,
    profiles::{grade, Book, PlayConfig, Ruleset},
    song_select::{Insight, Score, Scores, Skill, Song, ACCURACIES, CURVE, SLICES},
    Difficulty, MapInfo,
};
use rosu_pp::{
    any::{DifficultyAttributes, PerformanceAttributes, Strains},
    model::{
        hit_object::{HitObject, HitObjectKind, HoldNote, Spinner},
        mode::GameMode,
    },
    Beatmap,
};
use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::Arc,
    thread::JoinHandle,
};

/// Every mod looked at on one difficulty fits.
const KEPT: usize = 160;
const ENDS: &str = "run-ends-v1.json";

/// The mods, in the terms of the mode that is played.
#[derive(Clone, Debug, PartialEq)]
enum Rules {
    Standard(PlayConfig),
    Native {
        mode: Ruleset,
        bits: u32,
        rate: f64,
        converted: bool,
    },
}

impl Rules {
    fn plain(&self) -> Self {
        match self {
            Self::Standard(_) => Self::Standard(PlayConfig::standard(0)),
            Self::Native {
                mode, converted, ..
            } => Self::Native {
                mode: *mode,
                bits: 0,
                rate: 1.,
                converted: *converted,
            },
        }
    }
    fn supports_pp(&self) -> bool {
        match self {
            Self::Standard(config) => config.supports_pp(),
            Self::Native { .. } => true,
        }
    }
    /// What they make of a score.
    fn multiplier(&self) -> f64 {
        match self {
            Self::Standard(config) => config.multiplier(),
            &Self::Native {
                mode, bits, rate, ..
            } => match mode {
                Ruleset::Taiko => ritsu_core::taiko::score_multiplier(bits, rate),
                Ruleset::Catch => ritsu_core::catch::score_multiplier(bits, rate),
                Ruleset::Mania => ritsu_core::mania::score_multiplier(bits, rate),
                Ruleset::Osu => 1.,
            },
        }
    }
    /// The same difficulty with another choice of mods.
    fn with(&self, picked: &Picked) -> Option<Self> {
        match (self, picked) {
            (Self::Standard(_), Picked::Standard(config)) => Some(Self::Standard(config.clone())),
            (
                Self::Native {
                    mode, converted, ..
                },
                Picked::Flags {
                    mode: other,
                    bits,
                    rate,
                    ..
                },
            ) if mode == other => Some(Self::Native {
                mode: *mode,
                bits: *bits,
                rate: *rate,
                converted: *converted,
            }),
            _ => None,
        }
    }
}

/// A difficulty ready for the calculator.
struct Rated {
    map: Beatmap,
    flags: u32,
    rate: f64,
    attributes: DifficultyAttributes,
    difficulty: Difficulty,
}

fn game(mode: Ruleset) -> Option<GameMode> {
    match mode {
        Ruleset::Taiko => Some(taiko_maps::MODE.game),
        Ruleset::Catch => Some(catch_maps::MODE.game),
        Ruleset::Mania => Some(mania_maps::MODE.game),
        Ruleset::Osu => None,
    }
}

fn rated(bytes: &[u8], rules: &Rules) -> Option<Rated> {
    let calculate = |map: &Beatmap, flags, rate| {
        rosu_pp::Difficulty::new()
            .mods(flags)
            .clock_rate(rate)
            .checked_calculate(map)
            .ok()
    };
    match rules {
        Rules::Standard(config) => {
            let mut map = Beatmap::from_bytes(bytes).ok()?;
            difficulty::apply_stats(&mut map, config);
            let attributes = calculate(&map, config.mods, config.rate())?;
            let DifficultyAttributes::Osu(stars) = &attributes else {
                return None;
            };
            let difficulty = difficulty::from_attributes(&map, config, -1., stars.clone())?;
            Some(Rated {
                map,
                flags: config.mods,
                rate: config.rate(),
                attributes,
                difficulty,
            })
        }
        &Rules::Native {
            mode,
            bits,
            rate,
            converted,
        } => {
            let game = game(mode)?;
            let (map, flags, _) = mode_index::calculator(bytes, game, bits, converted)?;
            let mut info = blank();
            mode_index::rate(bytes, game, bits, rate, converted, &mut info)?;
            Some(Rated {
                attributes: calculate(&map, flags, rate)?,
                map,
                flags,
                rate,
                difficulty: info.difficulty?,
            })
        }
    }
}

fn blank() -> MapInfo {
    MapInfo {
        catalogue: Default::default(),
        source: String::new(),
        difficulty: None,
        favorite: false,
        title: String::new(),
        artist: String::new(),
        version: String::new(),
        creator: String::new(),
        duration_ms: 0.,
        count: 0,
        best: 0,
    }
}

/// A slider counts from its start: the curve only needs the whole length.
fn end(object: &HitObject) -> f64 {
    object.start_time
        + match object.kind {
            HitObjectKind::Spinner(Spinner { duration })
            | HitObjectKind::Hold(HoldNote { duration }) => duration.max(0.),
            _ => 0.,
        }
}

/// How hard each moment is, over the whole beatmap.
fn strains(rated: &Rated, length_ms: f64) -> Option<Vec<f64>> {
    let all = rosu_pp::Difficulty::new()
        .mods(rated.flags)
        .clock_rate(rated.rate)
        .checked_strains(&rated.map)
        .ok()?;
    let add = |lists: &[&[f64]]| {
        let count = lists.iter().map(|l| l.len()).max().unwrap_or(0);
        (0..count)
            .map(|i| lists.iter().filter_map(|l| l.get(i)).sum::<f64>())
            .collect::<Vec<_>>()
    };
    let (sum, step) = match &all {
        Strains::Osu(s) => (add(&[&s.aim, &s.speed]), 400.),
        Strains::Taiko(s) => (add(&[&s.color, &s.reading, &s.rhythm, &s.stamina]), 400.),
        Strains::Catch(s) => (s.movement.clone(), 750.),
        Strains::Mania(s) => (s.strains.clone(), 400.),
    };
    // Sections follow the clock of the player and start at the second object.
    let second = rated.map.hit_objects.get(1).map_or(0., |o| o.start_time) / rated.rate;
    let first = ((second / step).ceil() - 0.5) * step;
    Some(spread(
        &sum,
        first * rated.rate,
        step * rated.rate,
        length_ms,
    ))
}

/// Sections onto the points of the curve. No peak is lost on a long beatmap.
fn spread(sections: &[f64], first_ms: f64, step_ms: f64, length_ms: f64) -> Vec<f64> {
    let width = length_ms / CURVE as f64;
    let at = |ms: f64| {
        let x = (ms - first_ms) / step_ms;
        if x < -0.5 || x > sections.len() as f64 - 0.5 {
            return 0.;
        }
        let x = x.clamp(0., sections.len() as f64 - 1.);
        let (low, high) = (x.floor() as usize, x.ceil() as usize);
        sections[low] + (sections[high] - sections[low]) * x.fract()
    };
    (0..CURVE)
        .map(|i| {
            let (from, to) = (i as f64 * width, (i + 1) as f64 * width);
            let near = |ms: f64| ((ms - first_ms) / step_ms).ceil().max(0.) as usize;
            let inside = sections.get(near(from)..near(to).min(sections.len()));
            let peak = inside
                .unwrap_or_default()
                .iter()
                .copied()
                .fold(0., f64::max);
            peak.max(at((from + to) * 0.5))
        })
        .collect()
}

fn insight(bytes: &[u8], rules: &Rules) -> Option<Insight> {
    let now = rated(bytes, rules)?;
    let base = rules.plain();
    let plain = if base == *rules {
        None
    } else {
        Some(rated(bytes, &base)?)
    };
    let length = now.map.hit_objects.iter().map(end).fold(1., f64::max);
    let curve = strains(&now, length)?;
    let plain_curve = match &plain {
        Some(plain) => strains(plain, length)?,
        None => curve.clone(),
    };
    let peak = plain_curve.iter().copied().fold(0., f64::max).max(1e-9);
    let scaled = |curve: Vec<f64>| curve.into_iter().map(|v| (v / peak) as f32).collect();
    let mut result = Insight {
        plain: plain.as_ref().unwrap_or(&now).difficulty,
        now: now.difficulty,
        multiplier: rules.multiplier(),
        curve: scaled(curve),
        plain_curve: scaled(plain_curve),
        ..Default::default()
    };
    let (plain_pp, _) = worth(plain.as_ref().unwrap_or(&now));
    result.plain_pp = plain_pp;
    if rules.supports_pp() {
        let (pp, best) = worth(&now);
        if pp.is_some() {
            result.skills = skills(&best);
            result.pp = pp;
        }
    }
    if let Ok(about) = rosu_map::from_bytes::<rosu_map::section::metadata::Metadata>(bytes) {
        result.source = about.source.trim().into();
        let mut seen = std::collections::HashSet::new();
        result.tags = about
            .tags
            .split_whitespace()
            .filter(|tag| seen.insert(tag.to_lowercase()))
            .map(Into::into)
            .collect();
    }
    Some(result)
}

/// The pp for each of `ACCURACIES`, and all about the last one.
fn worth(rated: &Rated) -> (Option<[f64; 4]>, PerformanceAttributes) {
    let all = ACCURACIES.map(|accuracy| {
        rated
            .attributes
            .clone()
            .performance()
            .mods(rated.flags)
            .clock_rate(rated.rate)
            .lazer(true)
            .accuracy(accuracy)
            .misses(0)
            .calculate()
    });
    let pp = [0, 1, 2, 3].map(|i| all[i].pp());
    let [.., best] = all;
    (pp.iter().all(|v| v.is_finite()).then_some(pp), best)
}

/// Shares of the whole, so that they add up to the pp shown above them.
fn skills(best: &PerformanceAttributes) -> Vec<(Skill, f64)> {
    let parts = match best {
        PerformanceAttributes::Osu(v) => vec![
            (Skill::Aim, v.pp_aim),
            (Skill::Speed, v.pp_speed),
            (Skill::Reading, v.pp_reading),
            (Skill::Flashlight, v.pp_flashlight),
            (Skill::Accuracy, v.pp_acc),
        ],
        PerformanceAttributes::Taiko(v) => vec![
            (Skill::Difficulty, v.pp_difficulty),
            (Skill::Accuracy, v.pp_acc),
        ],
        // These two give a single number.
        PerformanceAttributes::Catch(_) | PerformanceAttributes::Mania(_) => vec![],
    };
    let sum: f64 = parts.iter().map(|part| part.1).sum();
    if !sum.is_finite() || sum <= 0. {
        return vec![];
    }
    parts
        .into_iter()
        .map(|(skill, pp)| (skill, pp / sum * best.pp()))
        .filter(|(_, pp)| *pp >= 0.5)
        .collect()
}

type Faces = Vec<(String, egui::ColorImage)>;

/// Name and identifier of a profile.
type Who = [Arc<str>; 2];

fn read_faces(root: &Path) -> Faces {
    let all = preferences::profiles(root).into_iter();
    all.filter_map(|(id, _)| {
        let face = crate::page::face(&root.join(&id).join("profile-picture.png"))?;
        Some((id, face))
    })
    .collect()
}

fn from_book(book: &Book, [player, profile]: &Who, own: bool, all: &mut Scores) {
    for (index, p) in book.plays.iter().enumerate() {
        if p.score == 0 || p.map.is_empty() || !(0.0..=100.0).contains(&p.accuracy) {
            continue;
        }
        let config = p
            .config
            .clone()
            .unwrap_or_else(|| PlayConfig::standard(p.mods));
        let rate = config.rate();
        if !p.source.is_empty() {
            all.files.insert(p.source.clone(), p.map.clone());
        }
        all.maps.entry(p.map.clone()).or_default().push(Score {
            player: player.clone(),
            profile: profile.clone(),
            own,
            points: p.score,
            accuracy: p.accuracy,
            combo: p.combo,
            misses: p.misses,
            pp: p.pp,
            grade: grade(p.accuracy, p.misses, false),
            unix_seconds: p.unix_seconds,
            mods: config.codes().into_iter().map(Into::into).collect(),
            rate: (rate != ritsu_contracts::mods::rate(p.mods)).then_some(rate),
            index: own.then_some(index),
            replay: None,
        });
    }
}

fn from_files(dir: &Path, mode: Ruleset, [player, profile]: &Who, own: bool, all: &mut Scores) {
    let Ok(history) = profiles::native::History::load(dir, mode, Default::default()) else {
        return;
    };
    for (i, (p, failed)) in history.book.plays.iter().zip(history.failed).enumerate() {
        if failed || p.score == 0 || !(0.0..=100.0).contains(&p.accuracy) {
            continue;
        }
        all.maps.entry(p.map.clone()).or_default().push(Score {
            player: player.clone(),
            profile: profile.clone(),
            own,
            points: p.score,
            accuracy: p.accuracy,
            combo: p.combo,
            misses: p.misses,
            pp: p.pp,
            grade: history.grades[i],
            unix_seconds: p.unix_seconds,
            mods: crate::commands::mode_codes(mode, p.mods),
            rate: p.native_rate,
            index: None,
            replay: p.replay.clone().filter(|_| own),
        });
    }
}

/// Every local profile. One that cannot be read is left out.
fn read_scores(
    root: Option<PathBuf>,
    id: String,
    name: String,
    book: Book,
    mode: Ruleset,
) -> Scores {
    let mut all = Scores::default();
    let mut add = |dir: Option<&Path>, name: String, id: &str, own: bool| {
        let name: Who = [name.into(), id.into()];
        if mode != Ruleset::Osu {
            if let Some(dir) = dir {
                from_files(dir, mode, &name, own, &mut all);
            }
        } else if own {
            from_book(&book, &name, true, &mut all);
        } else if let Some(book) = dir.and_then(|dir| profiles::read(dir).ok()) {
            from_book(&book, &name, false, &mut all);
        }
    };
    add(
        root.as_ref().map(|r| r.join(&id)).as_deref(),
        name,
        &id,
        true,
    );
    for (other, name) in root
        .as_deref()
        .map(preferences::profiles)
        .unwrap_or_default()
    {
        let dir = root.as_ref().unwrap().join(&other);
        if other != id && preferences::check_directory(&dir).is_ok() {
            add(Some(&dir), name, &other, false);
        }
    }
    all
}

/// Where the plays left or failed stopped, by difficulty.
#[derive(Default)]
struct Ends {
    all: Option<HashMap<String, Vec<u32>>>,
    dir: PathBuf,
    changes: u64,
}

impl Ends {
    fn read(&mut self, dir: &Path) -> &mut HashMap<String, Vec<u32>> {
        if self.dir != dir {
            self.all = None;
            self.dir = dir.into();
        }
        // A damaged file starts again from nothing with the next play.
        self.all.get_or_insert_with(|| {
            let bytes = std::fs::read(dir.join(ENDS)).unwrap_or_default();
            serde_json::from_slice(&bytes).unwrap_or_default()
        })
    }
    fn of(&mut self, dir: &Path, id: &str) -> [u32; SLICES] {
        let found = self.read(dir).get(id);
        found
            .and_then(|list| list.as_slice().try_into().ok())
            .unwrap_or([0; SLICES])
    }
    fn add(&mut self, dir: &Path, id: &str, part: f64) -> Result<(), String> {
        self.changes += 1;
        let all = self.read(dir);
        let list = all.entry(id.into()).or_default();
        list.resize(SLICES, 0);
        let slice = ((part * SLICES as f64) as usize).min(SLICES - 1);
        list[slice] = list[slice].saturating_add(1);
        let bytes = serde_json::to_vec(all).map_err(|e| e.to_string())?;
        crate::library::atomic(&dir.join(ENDS), &bytes)
    }
}

type Asked = (PathBuf, Rules);

/// The stars of a queued difficulty being worked out.
pub(super) struct Job {
    id: String,
    mods: Picked,
    stars: JoinHandle<Option<f64>>,
}

#[derive(Default)]
pub(super) struct Songs {
    known: VecDeque<(Asked, Option<Arc<Insight>>)>,
    job: Option<(Asked, JoinHandle<Option<Insight>>)>,
    scores: Arc<Scores>,
    /// Profile, mode, plays, last one, and plays outside osu!standard.
    read: Option<(String, Ruleset, usize, u64, u64)>,
    reading: Option<JoinHandle<(Scores, Faces)>>,
    generation: u64,
    graded: Option<(u64, u64, Ruleset)>,
    shown: Option<(u64, u64, usize, String, bool, u64)>,
    ends: Ends,
}

impl Songs {
    /// None as long as it was not worked out.
    fn find(&self, asked: &Asked) -> Option<&Option<Arc<Insight>>> {
        let mut known = self.known.iter();
        known
            .find(|(known, _)| known == asked)
            .map(|(_, insight)| insight)
    }
}

impl App {
    /// The same file with the mods the player only looks at.
    fn looked_at(&self, asked: &Asked) -> Option<Asked> {
        let rules = asked.1.with(self.ui.mods_asked()?)?;
        Some((asked.0.clone(), rules))
    }

    /// The rules of the selected difficulty and how to read its file.
    fn asked(&self) -> Option<(Asked, Reader)> {
        let Some(mode) = self.modes.mode else {
            let path = self.lib.source(self.selected).ok()?;
            let rules = Rules::Standard(self.config.clone());
            return Some(((path.clone(), rules), Reader::File(path)));
        };
        let (path, reader, converted) = self.opened(self.modes.current()?)?;
        let rules = Rules::Native {
            mode,
            bits: self.mode_bits(),
            rate: self.mode_rate(),
            converted,
        };
        Some(((path, rules), reader))
    }

    fn opened(&self, source: &mode_index::Source) -> Option<(PathBuf, Reader, bool)> {
        Some(match source {
            mode_index::Source::Native(entry) => (
                entry.path.clone(),
                Reader::Entry(Box::new(entry.clone())),
                false,
            ),
            mode_index::Source::Convert(row) => {
                let path = self.lib.source(*row).ok()?;
                (path.clone(), Reader::File(path), true)
            }
        })
    }

    /// The stars of the queued difficulties with their own mods, one at a time.
    /// Those with the current mods are already in the library.
    pub(super) fn queue_stars(&mut self, ctx: &egui::Context) {
        let job = &mut self.queue.job;
        if job.as_ref().is_some_and(|job| job.stars.is_finished()) {
            let Job { id, mods, stars } = job.take().unwrap();
            let stars = stars.join().ok().flatten();
            self.queue.rated(id, mods, stars);
        }
        if self.queue.job.is_some()
            || self.screen != Screen::Select
            || !self.ui.queue_is_open()
            || self.link.busy()
        {
            return;
        }
        let Some((id, row, mods)) = self.queue.unrated(&self.picked()) else {
            return;
        };
        let found = match &mods {
            Picked::Standard(config) => self.lib.source(row).ok().map(|path| {
                let rules = Rules::Standard(config.clone());
                (Reader::File(path), rules)
            }),
            &Picked::Flags {
                mode, bits, rate, ..
            } => {
                let source = self.modes.row(row);
                source.and_then(|s| self.opened(s)).map(|found| {
                    let rules = Rules::Native {
                        mode,
                        bits,
                        rate,
                        converted: found.2,
                    };
                    (found.1, rules)
                })
            }
        };
        let Some((reader, rules)) = found else {
            self.queue.rated(id, mods, None);
            return;
        };
        let ctx = ctx.clone();
        let stars = std::thread::Builder::new()
            .name("queue-stars".into())
            .spawn(move || {
                let found = reader
                    .read()
                    .and_then(|bytes: Vec<u8>| rated(&bytes, &rules));
                ctx.request_repaint();
                found.map(|found| found.difficulty.stars)
            });
        if let Ok(stars) = stars {
            self.queue.job = Some(Job { id, mods, stars });
        }
    }

    /// Something on the screen shows it.
    fn wants_song(&self) -> bool {
        if self.launch.is_some() || self.screen == Screen::Results {
            return !self.modes.active();
        }
        self.screen == Screen::Select && !self.ui.is_home() && !self.link.busy()
    }

    pub(super) fn song_frame(&mut self, ctx: &egui::Context) {
        self.queue_stars(ctx);
        if !self.wants_song() {
            return;
        }
        self.tick_insight(ctx);
        self.tick_scores(ctx);
        self.show_song();
    }

    fn tick_insight(&mut self, ctx: &egui::Context) {
        let songs = &mut self.songs;
        if songs.job.as_ref().is_some_and(|(_, job)| job.is_finished()) {
            let (asked, job) = songs.job.take().unwrap();
            let found = job.join().ok().flatten().map(Arc::new);
            songs.known.push_back((asked, found));
            songs.known.truncate_front(KEPT);
        }
        if songs.job.is_some() {
            return;
        }
        let Some((asked, reader)) = self.asked() else {
            return;
        };
        // The selection first, then the mod under the pointer.
        let looked = self.looked_at(&asked);
        let new = |asked: &Asked| self.songs.find(asked).is_none();
        let Some(asked) = [Some(asked), looked].into_iter().flatten().find(new) else {
            return;
        };
        let (rules, ctx) = (asked.1.clone(), ctx.clone());
        let job = std::thread::Builder::new()
            .name("song-insight".into())
            .spawn(move || {
                let found = reader.read().and_then(|bytes| insight(&bytes, &rules));
                ctx.request_repaint();
                found
            });
        if let Ok(job) = job {
            self.songs.job = Some((asked, job));
        }
    }

    fn tick_scores(&mut self, ctx: &egui::Context) {
        if self.songs.reading.as_ref().is_some_and(|j| j.is_finished()) {
            let job = self.songs.reading.take().unwrap();
            let (scores, faces) = job.join().unwrap_or_default();
            self.songs.scores = Arc::new(scores);
            for (id, face) in faces {
                self.ui.set_profile_face(ctx, id, face);
            }
            self.songs.generation += 1;
        }
        let mode = self.modes.mode.unwrap_or(Ruleset::Osu);
        let (active, _) = self.ui.player_list();
        let plays = &self.ui.command_book().plays;
        let native = if mode == Ruleset::Osu {
            0
        } else {
            self.modes.plays
        };
        let key = (
            active.to_owned(),
            mode,
            plays.len(),
            plays.last().map_or(0, |p| p.unix_seconds),
            native,
        );
        if self.songs.reading.is_some() || self.songs.read.as_ref() == Some(&key) {
            return;
        }
        let root = self.lib.dir.parent().map(Path::to_owned);
        // The folder in use names the profile, even before the list is known.
        let id = self.lib.dir.file_name().unwrap_or_default();
        let id = id.to_string_lossy().into_owned();
        let (name, book) = (self.ui.player_name(), self.ui.command_book().clone());
        let ctx = ctx.clone();
        let job = std::thread::Builder::new()
            .name("song-scores".into())
            .spawn(move || {
                let faces = root.as_deref().map(read_faces).unwrap_or_default();
                let scores = read_scores(root, id, name, book, mode);
                ctx.request_repaint();
                (scores, faces)
            });
        if let Ok(job) = job {
            self.songs.reading = Some(job);
            self.songs.read = Some(key);
        }
    }

    /// What is known for the selection, then for the mod under the pointer.
    fn answers(&self) -> (Option<Arc<Insight>>, Option<Arc<Insight>>) {
        let Some((asked, _)) = self.asked() else {
            return (None, None);
        };
        let find = |asked: &Asked| self.songs.find(asked)?.clone();
        let looked = self.looked_at(&asked);
        (find(&asked), looked.as_ref().and_then(find))
    }

    fn show_song(&mut self) {
        let mode = self.modes.mode.unwrap_or(Ruleset::Osu);
        let revision = if mode == Ruleset::Osu {
            self.lib.page_revision(self.link.revision)
        } else {
            self.browser_revision()
        };
        let key = (self.songs.generation, revision, mode);
        if self.songs.graded != Some(key)
            && self.browser_library().maps.len() > self.selected.min(1)
        {
            let library = self.browser_library();
            let grades = grades(&self.songs.scores, &library.ids, &library.files);
            let plays = own_plays(&self.songs.scores, &library.ids, &library.files);
            self.ui.set_grades(grades);
            self.ui.set_plays(plays);
            self.songs.graded = Some(key);
        }
        if self.modes.preparing() {
            // The numbers of the new mods do not wait for the whole list.
            if self.modes.current().is_some() {
                let (known, looked) = self.answers();
                self.ui.set_mods_insight(looked);
                self.ui.set_song_insight(known);
            }
            return;
        }
        let row = self.browser_selected();
        let library = self.browser_library();
        let Some(file) = library.files.get(row) else {
            return;
        };
        let id = library.ids[row].clone();
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let name = name.into_owned();
        let (known, looked) = self.answers();
        self.ui.set_mods_insight(looked);
        let key = (
            self.songs.generation,
            revision,
            row,
            id.clone(),
            known.is_some(),
            self.songs.ends.changes,
        );
        // Another choice of mods brings another answer for the same row.
        let same = self.songs.shown.as_ref() == Some(&key)
            && match (&known, self.ui.song_insight()) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (a, b) => a.is_none() && b.is_none(),
            };
        if same {
            return;
        }
        let ends = (mode == Ruleset::Osu).then(|| self.songs.ends.of(&self.lib.dir, &id));
        self.ui.set_song(Song {
            insight: known,
            scores: self.songs.scores.of(&id, &name).into(),
            ends,
        });
        self.songs.shown = Some(key);
    }

    /// Reads the scores and gives those of the selection, without a window.
    #[cfg(test)]
    pub(super) fn show_scores_for_test(&mut self) {
        let ctx = egui::Context::default();
        self.songs.read = None;
        self.tick_scores(&ctx);
        while self.songs.reading.is_some() {
            std::thread::sleep(std::time::Duration::from_millis(2));
            if self.songs.reading.as_ref().is_some_and(|j| j.is_finished()) {
                self.tick_scores(&ctx);
            }
        }
        self.show_song();
    }

    /// Called before a play is dropped, finished or not.
    pub(super) fn count_run(&mut self) {
        let Some(chart) = &self.chart else { return };
        if self.synthetic
            || self.playback.is_some()
            || self.launch.is_some()
            || !matches!(self.screen, Screen::Playing | Screen::Paused)
        {
            return;
        }
        let part = self.game.input.ms / chart.info.duration_ms;
        if !(0.005..1.).contains(&part) {
            return;
        }
        let id = chart.id.clone();
        self.note_past(part as f32, None);
        if let Err(e) = self.songs.ends.add(&self.lib.dir, &id, part) {
            self.ui
                .warn(format!("Could not note where this play stopped. {e}"));
        }
    }
}

enum Reader {
    File(PathBuf),
    Entry(Box<native_maps::Entry>),
}
impl Reader {
    fn read(self) -> Option<Vec<u8>> {
        match self {
            Self::File(path) => native_maps::bytes(&path),
            Self::Entry(entry) => entry.read().ok(),
        }
    }
}

trait TruncateFront {
    fn truncate_front(&mut self, most: usize);
}
impl<T> TruncateFront for VecDeque<T> {
    fn truncate_front(&mut self, most: usize) {
        while self.len() > most {
            self.pop_front();
        }
    }
}

/// The plays of the profile in use, by row, for the smart collections.
fn own_plays(
    scores: &Scores,
    ids: &[String],
    files: &[PathBuf],
) -> HashMap<usize, Vec<ritsu_contracts::song_select::Score>> {
    let row = |(row, (id, file)): (usize, (&String, &PathBuf))| {
        let file = file.file_name().and_then(|name| name.to_str());
        let all = scores.of(id, file.unwrap_or_default()).iter();
        let own: Vec<_> = all.filter(|score| score.own).cloned().collect();
        (!own.is_empty()).then_some((row, own))
    };
    ids.iter().zip(files).enumerate().filter_map(row).collect()
}

/// Grade and accuracy of the best play of the profile in use, by row.
fn grades(
    scores: &Scores,
    ids: &[String],
    files: &[PathBuf],
) -> HashMap<usize, (&'static str, f64)> {
    let best: HashMap<&str, _> = scores
        .maps
        .iter()
        .filter_map(|(id, list)| {
            let own = list.iter().filter(|s| s.own);
            let best = own.max_by_key(|s| s.points)?;
            Some((&id[..], (best.grade, best.accuracy)))
        })
        .collect();
    if best.is_empty() {
        return HashMap::new();
    }
    let row = |(row, (id, file)): (usize, (&String, &PathBuf))| {
        let id = if id.is_empty() {
            scores.files.get(file.file_name()?.to_str()?)?
        } else {
            id
        };
        Some((row, *best.get(&id[..])?))
    };
    ids.iter().zip(files).enumerate().filter_map(row).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritsu_contracts::{mods, profiles::Play};
    const PULSE: &[u8] = include_bytes!("../../../fixtures/pulse.osu");

    fn standard(bits: u32) -> Rules {
        Rules::Standard(PlayConfig::standard(bits))
    }

    #[test]
    fn pp_grow_with_accuracy_and_their_parts_add_up() {
        let plain = insight(PULSE, &standard(0)).unwrap();
        let pp = plain.pp.unwrap();
        // Thirteen objects: two accuracies may be the same play.
        assert!(pp.windows(2).all(|p| p[0] <= p[1]), "{pp:?}");
        assert!(pp[0] < pp[3]);
        let sum: f64 = plain.skills.iter().map(|s| s.1).sum();
        assert!((sum - pp[3]).abs() < 1.5, "{sum} {pp:?}");
        assert_eq!(plain.now, plain.plain);
        assert_eq!(plain.now.max_pp, Some(pp[3]));
    }

    #[test]
    fn mods_keep_the_original_values_beside_the_new_ones() {
        let fast = insight(PULSE, &standard(mods::DT)).unwrap();
        assert!(fast.now.stars > fast.plain.stars);
        assert_eq!(fast.now.clock_rate, 1.5);
        assert_eq!(fast.plain.clock_rate, 1.);
        let peak = |curve: &[f32]| curve.iter().copied().fold(0., f32::max);
        assert!((peak(&fast.plain_curve) - 1.).abs() < 1e-5);
        assert!(peak(&fast.curve) > 1.);
        assert_eq!(fast.curve.len(), CURVE);
        // The same moments stay hard, whatever the speed.
        let at = |curve: &[f32]| curve.iter().position(|v| *v > 0.05).unwrap() as i32;
        // One section is 600 ms of this five second beatmap.
        assert!((at(&fast.curve) - at(&fast.plain_curve)).abs() <= 20);
    }

    #[test]
    fn the_other_modes_work_out_a_converted_difficulty() {
        for mode in [Ruleset::Taiko, Ruleset::Catch, Ruleset::Mania] {
            let rules = Rules::Native {
                mode,
                bits: mods::DT,
                rate: 1.5,
                converted: true,
            };
            let found = insight(PULSE, &rules).unwrap();
            assert!(found.now.stars > found.plain.stars, "{mode:?}");
            assert!(found.pp.unwrap()[3] > 0., "{mode:?}");
            assert_eq!(found.skills.is_empty(), mode != Ruleset::Taiko, "{mode:?}");
        }
    }

    #[test]
    fn another_choice_of_mods_keeps_the_difficulty() {
        let picked = Picked::Standard(PlayConfig::standard(mods::HR));
        assert_eq!(standard(0).with(&picked), Some(standard(mods::HR)));
        let found = insight(PULSE, &standard(mods::HR)).unwrap();
        assert_eq!(found.multiplier, 1.09);
        assert!(found.plain_pp.unwrap()[1] > 0.);

        let rules = |bits, rate| Rules::Native {
            mode: Ruleset::Mania,
            bits,
            rate,
            converted: true,
        };
        let picked = Picked::Flags {
            mode: Ruleset::Mania,
            bits: mods::DT,
            rate: 1.3,
            all: super::super::mode_launch::mods(Ruleset::Mania),
        };
        assert_eq!(rules(0, 1.).with(&picked), Some(rules(mods::DT, 1.3)));
        assert_eq!(standard(0).with(&picked), None, "the mode just changed");
        assert_eq!(rules(mods::EZ, 1.).multiplier(), 0.5);
    }

    #[test]
    fn hard_rock_drains_more_in_every_mode() {
        for mode in [Ruleset::Taiko, Ruleset::Catch, Ruleset::Mania] {
            let rules = Rules::Native {
                mode,
                bits: mods::HR | mods::SD,
                rate: 1.,
                converted: true,
            };
            let found = insight(PULSE, &rules).unwrap();
            assert!(found.now.hp > found.plain.hp, "{mode:?} {}", found.now.hp);
        }
    }

    #[test]
    fn the_mod_screen_knows_every_mod_of_every_mode() {
        for mode in [Ruleset::Taiko, Ruleset::Catch, Ruleset::Mania] {
            for (flag, code) in super::super::mode_launch::mods(mode) {
                let name = ritsu_client::Client::mod_name(code);
                assert!(!name.is_empty(), "{mode:?} {code}");
                let bits = ritsu_contracts::picked::toggle_flag(mode, 0, *flag);
                assert_eq!(bits, *flag, "{mode:?} {code}");
            }
        }
    }

    #[test]
    fn mods_without_pp_say_so() {
        let mut config = PlayConfig::standard(0);
        config.toggle("RDV2");
        let found = insight(PULSE, &Rules::Standard(config)).unwrap();
        assert!(found.pp.is_none() && found.skills.is_empty());
    }

    #[test]
    fn a_long_beatmap_keeps_its_hardest_moment() {
        let mut sections = vec![1.; 4000];
        sections[1711] = 9.;
        let curve = spread(&sections, 0., 400., 1_600_000.);
        assert_eq!(curve.iter().copied().fold(0., f64::max), 9.);
        assert_eq!(
            curve.iter().position(|v| *v == 9.),
            Some(1711 * CURVE / 4000)
        );
        // Nothing before the first object or after the last.
        let short = spread(&[5.; 10], 40_000., 400., 100_000.);
        assert_eq!((short[0], short[CURVE - 1]), (0., 0.));
        assert!(short.contains(&5.));
        assert_eq!(spread(&[], 0., 400., 1000.), vec![0.; CURVE]);
    }

    fn play(map: &str, score: u64, bits: u32) -> Play {
        Play {
            map: map.into(),
            score,
            mods: bits,
            accuracy: 97.,
            combo: 10,
            source: format!("{map}-file"),
            ..Default::default()
        }
    }

    #[test]
    fn every_play_of_every_profile_is_listed_and_only_mine_can_be_opened() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let other = format!("local-{}", "1".repeat(32));
        for id in ["local-001", &other] {
            std::fs::create_dir(root.join(id)).unwrap();
            std::fs::write(root.join(id).join("name.txt"), "Guest").unwrap();
        }
        let guest = Book {
            plays: vec![play("a", 5, 0)],
            ..Default::default()
        };
        let bytes = serde_json::to_vec(&guest).unwrap();
        std::fs::write(root.join(&other).join(profiles::HISTORY), &bytes).unwrap();
        let mine = Book {
            plays: vec![play("a", 9, mods::DT), play("a", 0, 0), play("b", 2, 0)],
            ..Default::default()
        };
        let read = |mode| {
            let root = Some(root.to_owned());
            read_scores(root, "local-001".into(), "Me".into(), mine.clone(), mode)
        };
        let all = read(Ruleset::Osu);
        let list = all.of("a", "");
        assert_eq!(list.len(), 2);
        assert_eq!((&*list[0].player, list[0].index), ("Me", Some(0)));
        assert_eq!(list[0].mods, ["DT"]);
        assert_eq!((&*list[1].player, list[1].index), ("Guest", None));
        assert_eq!(all.of("", "b-file").len(), 1);
        assert!(read(Ruleset::Taiko).maps.is_empty());

        let ids = ["a".into(), String::new(), "c".into()];
        let files = ["x", "b-file", "y"].map(PathBuf::from);
        let grades = grades(&all, &ids, &files);
        let grade = |row| grades.get(&row).map(|best| best.0);
        assert_eq!([0, 1, 2].map(grade), [Some("S"), Some("S"), None]);
        assert!(grades[&0].1 > 90.);
    }

    #[test]
    fn stopped_plays_are_counted_where_they_stop() {
        let temp = tempfile::tempdir().unwrap();
        let mut ends = Ends::default();
        for part in [0.51, 0.51, 0.999, 1.4] {
            ends.add(temp.path(), "map", part).unwrap();
        }
        let mut again = Ends::default();
        let found = again.of(temp.path(), "map");
        assert_eq!((found[20], found[39]), (2, 2));
        assert_eq!(again.of(temp.path(), "none"), [0; SLICES]);
        std::fs::write(temp.path().join(ENDS), b"damaged").unwrap();
        assert_eq!(Ends::default().of(temp.path(), "map"), [0; SLICES]);
    }
}
