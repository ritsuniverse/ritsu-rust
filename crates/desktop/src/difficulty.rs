//! Background standard difficulty for song select. No audio or score loading.
pub(crate) mod cache;
use crate::library::Library;
use cache::Cache;
use ritsu_contracts::{Difficulty, PrecalcAction, PrecalcMode, PrecalcStatus, MAX_PRECALC_WORKERS};
use rosu_map::section::general::General;
use rosu_pp::{any::DifficultyAttributes, Beatmap};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use std::{
    collections::HashMap,
    io::Read,
    sync::mpsc::{self, Receiver, Sender},
    thread,
};

use ritsu_contracts::profiles::PlayConfig;

#[cfg(test)]
fn calculate(bytes: &[u8], bits: u32) -> Option<Difficulty> {
    rating(bytes, &PlayConfig::standard(bits))
}

pub(super) fn apply_stats(map: &mut Beatmap, config: &PlayConfig) {
    if config.active("DA") {
        for (key, field) in [
            ("AR", &mut map.ar),
            ("CS", &mut map.cs),
            ("OD", &mut map.od),
            ("HP", &mut map.hp),
        ] {
            let value = config.value("DA", key);
            if value >= 0. {
                *field = value as f32;
            }
        }
    }
    if config.active("HFR") {
        // rosu-pp applies HR/EZ later. Mirror the game's post-clamp halving.
        let factor = match config.mods & (ritsu_contracts::mods::HR | ritsu_contracts::mods::EZ) {
            ritsu_contracts::mods::HR => 1.4,
            ritsu_contracts::mods::EZ => 0.5,
            _ => 1.,
        };
        map.ar = (map.ar * factor).clamp(0., 10.) * 0.5 / factor;
    }
}

#[cfg(test)]
fn rating(bytes: &[u8], config: &PlayConfig) -> Option<Difficulty> {
    let mut map = Beatmap::from_bytes(bytes).ok()?;
    apply_stats(&mut map, config);
    rate_map(&map, config, preview(bytes))
}

fn preview(bytes: &[u8]) -> f64 {
    rosu_map::from_bytes::<General>(bytes).map_or(-1., |g| g.preview_time as f64)
}

fn rate_map(map: &Beatmap, config: &PlayConfig, preview_ms: f64) -> Option<Difficulty> {
    let mods = config.mods;
    if !ritsu_contracts::mods::valid(mods) || map.hit_objects.is_empty() {
        return None;
    }
    let DifficultyAttributes::Osu(stars) = rosu_pp::Difficulty::new()
        .mods(mods)
        .clock_rate(config.rate())
        .checked_calculate(map)
        .ok()?
    else {
        return None;
    };
    from_attributes(map, config, preview_ms, stars)
}

pub(super) fn from_attributes(
    map: &Beatmap,
    config: &PlayConfig,
    preview_ms: f64,
    stars: rosu_pp::osu::OsuDifficultyAttributes,
) -> Option<Difficulty> {
    let mods = config.mods;
    let attributes = map
        .attributes()
        .mods(mods)
        .clock_rate(config.rate())
        .build();
    let adjusted = attributes.apply_clock_rate();
    // PreviewTime addresses the original audio, even when playback is faster.
    let bpm = map.bpm() * attributes.clock_rate();
    let max_pp = if config.supports_pp() {
        stars
            .clone()
            .performance()
            .mods(mods)
            .clock_rate(config.rate())
            .lazer(true)
            .calculate()
            .ok()
            .map(|a| a.pp)
            .filter(|v| v.is_finite())
    } else {
        None
    };
    stars.stars.is_finite().then_some(Difficulty {
        max_pp,
        max_combo: stars.max_combo,
        clock_rate: attributes.clock_rate(),
        stars: stars.stars,
        cs: adjusted.cs.into(),
        ar: adjusted.ar,
        od: adjusted.od,
        hp: adjusted.hp.into(),
        bpm: if bpm.is_finite() { bpm } else { 0. },
        circles: stars.n_circles as usize,
        sliders: stars.n_sliders as usize,
        spinners: stars.n_spinners as usize,
        preview_ms,
    })
}

fn variants(n: usize) -> Vec<PlayConfig> {
    use ritsu_contracts::mods::*;
    let mut out = Vec::new();
    if n == 8 || n == 36 {
        for speed in [0, DT, HT] {
            for stats in [0, HR, EZ] {
                for sight in [0, HD, FL, HD | FL] {
                    let bits = speed | stats | sight;
                    if n == 36 || bits & (HT | EZ | FL) == 0 {
                        out.push(PlayConfig::standard(bits));
                    }
                }
            }
        }
    }
    out
}

/// What the file of a difficulty and its scores say.
struct Known {
    /// Absent when it was not worked out yet and nobody asks for it.
    rating: Option<Difficulty>,
    best: u64,
    played: Option<std::time::SystemTime>,
    tags: Arc<str>,
    added: Option<std::time::SystemTime>,
}

/// The tags line of a beatmap file, for the search.
pub(super) fn tags(bytes: &[u8]) -> Arc<str> {
    let line = bytes
        .split(|&b| b == b'\n')
        .take(200)
        .find_map(|line| line.strip_prefix(b"Tags:"));
    let line = String::from_utf8_lossy(line.unwrap_or_default());
    line.trim().to_lowercase().into()
}

fn load(
    row: &Library,
    db: &Cache,
    grid: &[PlayConfig],
    stop: &AtomicBool,
    config: &PlayConfig,
    known: bool,
) -> Option<Known> {
    const LIMIT: u64 = 8_000_000;
    let file = std::fs::File::open(row.source(0).ok()?).ok()?;
    let added = file.metadata().ok().and_then(|m| m.created().ok());
    let mut bytes = vec![];
    file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > LIMIT {
        return None;
    }
    let hash = blake3::hash(&bytes);
    if !row.ids[0].is_empty() && hash.to_hex().as_str() != row.ids[0] {
        return None;
    }
    let active = Cache::key(hash, config);
    let mut rating = db.get(active);
    let mut missing = Vec::with_capacity(grid.len());
    let mut active_in_grid = false;
    for preset in grid {
        let key = Cache::key(hash, preset);
        if key == active {
            active_in_grid = true;
        }
        if db.get(key).is_none() {
            missing.push((preset, key));
        }
    }
    if !known && (rating.is_none() || !missing.is_empty()) {
        let mut map = Beatmap::from_bytes(&bytes).ok()?;
        if map.hit_objects.is_empty() {
            return None;
        }
        let ms = preview(&bytes);
        if !missing.is_empty() && !stop.load(Ordering::Relaxed) {
            let mods: Vec<_> = missing
                .iter()
                .map(|(cfg, _)| (cfg.mods, cfg.rate()))
                .collect();
            // The batch uses only stock presets. DA and other custom stats are applied afterwards.
            #[cfg(test)]
            let scalar = std::env::var_os("RITSU_RATINGS_SCALAR").is_some();
            #[cfg(not(test))]
            let scalar = false;
            let batch = if scalar {
                None
            } else {
                rosu_pp::osu::checked_difficulty_grid(&map, &mods).ok()
            };
            let mut attrs = batch.map(Vec::into_iter);
            for (preset, key) in missing {
                if stop.load(Ordering::Relaxed) {
                    return None;
                }
                let value = match attrs.as_mut() {
                    Some(values) => from_attributes(&map, preset, ms, values.next()?),
                    None => rate_map(&map, preset, ms),
                };
                if let Some(value) = value {
                    db.put(key, value);
                    if key == active {
                        rating = Some(value);
                    }
                }
            }
        }
        if rating.is_none() && !stop.load(Ordering::Relaxed) {
            if active_in_grid {
                rating = db.get(active);
            }
            if rating.is_none() {
                apply_stats(&mut map, config);
                let value = rate_map(&map, config, ms)?;
                db.put(active, value);
                rating = Some(value);
            }
        }
    }
    if rating.is_none() && !known {
        return None;
    }
    // Linked rows do not have a replay key until the file has been read.
    let (best, played) = if row.ids[0].is_empty() {
        let id = hash.to_hex();
        row.read_id(id.as_str(), row.maps[0].duration_ms)
            .map_or((0, None), |r| (r.best, row.played_at(id.as_str())))
    } else {
        (row.maps[0].best, row.played_at(&row.ids[0]))
    };
    Some(Known {
        rating,
        best,
        played,
        tags: tags(&bytes),
        added,
    })
}
type RatingResult = (usize, Option<Known>, bool);

// Lazer's content-addressed filename stays stable when selection fills in the
// initially empty replay ID. Extracted maps have their content ID at scan time.
fn key(lib: &Library, index: usize) -> &str {
    if lib.linked_for(index).is_some() {
        lib.files[index].file_name().unwrap().to_str().unwrap()
    } else {
        &lib.ids[index]
    }
}

struct Batch {
    stop: AtomicBool,
    db: Arc<Cache>,
    grid: Vec<PlayConfig>,
    config: PlayConfig,
    known: bool,
    output: Sender<RatingResult>,
}
type Job = (Arc<Batch>, usize, Library, bool);
struct Pool {
    jobs: Sender<Job>,
    width: usize,
}

struct Queue {
    batch: Arc<Batch>,
    jobs: Sender<Job>,
    results: Receiver<RatingResult>,
    submitted: Vec<bool>,
    next: usize,
    deferred: std::collections::VecDeque<usize>,
    pending: usize,
    width: usize,
}

impl Drop for Queue {
    fn drop(&mut self) {
        self.batch.stop.store(true, Ordering::Relaxed);
    }
}
fn workers(request: usize) -> usize {
    let available = thread::available_parallelism().map_or(1, usize::from);
    let count = if request == 0 {
        available.div_ceil(4)
    } else {
        request
    };
    count.clamp(1, available.min(MAX_PRECALC_WORKERS))
}
impl Pool {
    fn start(width: usize) -> Option<Self> {
        let (jobs, input) = mpsc::channel::<Job>();
        let input = Arc::new(Mutex::new(input));
        for id in 0..width {
            let rx = input.clone();
            if thread::Builder::new()
                .name(format!("song-ratings-{id}"))
                .spawn(move || {
                    loop {
                        let job = rx.lock().unwrap().recv();
                        let Ok((batch, index, row, quick)) = job else {
                            break;
                        };
                        if batch.stop.load(Ordering::Relaxed) {
                            continue;
                        }
                        let rating = std::panic::catch_unwind(|| {
                            load(
                                &row,
                                &batch.db,
                                if quick { &[] } else { &batch.grid },
                                &batch.stop,
                                &batch.config,
                                batch.known,
                            )
                        })
                        .unwrap_or_default();
                        // A cancelled page has its own disconnected result channel.
                        let _ = batch.output.send((index, rating, quick));
                    }
                })
                .is_err()
            {
                return (id > 0).then_some(Self { jobs, width: id });
            }
        }
        Some(Self { jobs, width })
    }
}
impl Queue {
    fn start(
        pool: &mut Option<Pool>,
        config: PlayConfig,
        submitted: Vec<bool>,
        db: Arc<Cache>,
        n: usize,
        width: usize,
        known: bool,
    ) -> Option<Self> {
        if pool.as_ref().is_none_or(|p| p.width != width) {
            *pool = Pool::start(width);
        }
        let pool = pool.as_ref()?;
        let (output, results) = mpsc::channel();
        let batch = Arc::new(Batch {
            stop: AtomicBool::new(false),
            db,
            grid: variants(n),
            config,
            known,
            output,
        });
        Some(Self {
            batch,
            jobs: pool.jobs.clone(),
            results,
            submitted,
            next: 0,
            deferred: Default::default(),
            pending: 0,
            width: pool.width,
        })
    }

    fn fill(
        &mut self,
        lib: &Library,
        selected: usize,
        visible: &[usize],
        grid: usize,
        coverage: &HashMap<String, u8>,
    ) {
        // Re-read the viewport on every refill. The bitmap also deduplicates overlaps.
        let mut priority = std::iter::once(selected).chain(visible.iter().copied());
        // Keep the larger batch for unattended precalculation.
        let limit = self.width.max(if visible.is_empty() { 8 } else { 2 });
        // Keep workers fed between frames while visible stars are missing.
        // Do not launch expensive grid batches alongside the last visible rows.
        let mut sent_focus = false;
        while self.pending < limit * 2 {
            let focus = priority.find(|&i| {
                self.submitted.get(i) == Some(&false) && lib.maps[i].difficulty.is_none()
            });
            let (index, quick) = if let Some(i) = focus {
                sent_focus = true;
                (i, grid > 1)
            } else if sent_focus || self.pending >= limit {
                break;
            } else if let Some(i) = self.deferred.pop_front() {
                (i, false)
            } else {
                while self.submitted.get(self.next) == Some(&true) {
                    self.next += 1;
                }
                if self.next >= self.submitted.len() {
                    break;
                }
                self.next += 1;
                (self.next - 1, false)
            };
            self.submitted[index] = true;
            if let Ok(row) = lib.selection(index) {
                let covered = grid > 1
                    && coverage
                        .get(key(lib, index))
                        .is_some_and(|&n| usize::from(n) >= grid);
                if self
                    .jobs
                    .send((self.batch.clone(), index, row, quick || covered))
                    .is_err()
                {
                    break;
                }
                self.pending += 1;
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Ratings {
    pool: Option<Pool>,
    disk: Option<Arc<Cache>>,
    options: Option<(PrecalcMode, usize)>,
    manual: bool,
    paused: bool,
    /// Only what was worked out before is shown for the chosen mods.
    known: bool,
    refresh: bool,
    /// Mods worked out for each difficulty.
    coverage: HashMap<String, u8>,
    completed: usize,
    failures: usize,
    grid: usize,
    error: Option<String>,
    recent: std::collections::VecDeque<PlayConfig>,
    current: Option<(u64, PlayConfig)>,
    cache: HashMap<PlayConfig, HashMap<String, Difficulty>>,
    queue: Option<Queue>,
}

impl Ratings {
    pub(super) fn configure(&mut self, mode: PrecalcMode, request: usize) {
        if self.options != Some((mode, request)) {
            self.options = Some((mode, request));
            self.manual = false;
            self.refresh = true;
        }
    }

    /// Whether to work out what is missing for the chosen mods. Without mods it
    /// always is: the list needs these stars.
    pub(super) fn calculate(&mut self, wanted: bool) {
        self.refresh |= self.known == wanted;
        self.known = !wanted;
    }

    pub(super) fn background(&self) -> bool {
        self.manual
            || self.queue.is_some()
            || (!self.paused
                && !self.known
                && self.options.is_some_and(|(m, _)| m != PrecalcMode::Active))
    }
    pub(super) fn suspend(&mut self) {
        if self.queue.take().is_some() {
            self.refresh = true;
        }
    }
    pub(super) fn action(
        &mut self,
        action: PrecalcAction,
        dir: &std::path::Path,
    ) -> Result<(), String> {
        self.suspend();
        self.refresh = true;
        self.error = None;
        match action {
            PrecalcAction::Start => {
                self.manual = true;
                self.paused = false;
                self.coverage.clear();
                self.completed = 0;
            }
            PrecalcAction::Pause => self.paused = true,
            PrecalcAction::Resume => self.paused = false,
            PrecalcAction::Clear => {
                self.manual = false;
                self.paused = true;
                self.coverage.clear();
                self.completed = 0;
                self.cache.clear();
                self.recent.clear();
                self.current = None;
                let db = self
                    .disk
                    .take()
                    .filter(|db| db.root.parent() == Some(dir))
                    .unwrap_or_else(|| Arc::new(Cache::new(dir)));
                db.clear()
                    .map_err(|e| format!("Could not clear rating cache: {e}"))?;
            }
        }
        Ok(())
    }
    pub(super) fn status(&self, total: usize, blocked: bool) -> PrecalcStatus {
        let running = self.queue.is_some() && self.grid > 1 && !self.paused && !blocked;
        let message = if let Some(error) = &self.error {
            error.clone()
        } else if blocked {
            "Waiting for menu".into()
        } else if self.paused {
            "Precalculation paused".into()
        } else if self.failures > 0 {
            format!("{} unavailable", self.failures)
        } else if self.grid <= 1 {
            "Active mods only".into()
        } else {
            format!("{} variants per beatmap", self.grid)
        };
        PrecalcStatus {
            running,
            paused: self.paused,
            done: self.completed.min(total),
            total,
            workers: self.queue.as_ref().map_or(0, |q| q.width),
            message,
        }
    }

    pub(super) fn settled(&self) -> bool {
        self.queue.is_none()
    }

    #[cfg(test)]
    fn tick(&mut self, lib: &mut Library, revision: u64, bits: u32, selected: usize) -> bool {
        self.tick_config(lib, revision, &PlayConfig::standard(bits), selected, &[])
    }
    pub(super) fn tick_config(
        &mut self,
        lib: &mut Library,
        revision: u64,
        mods: &PlayConfig,
        selected: usize,
        visible: &[usize],
    ) -> bool {
        let mut changed = false;
        if self.refresh
            || self
                .current
                .as_ref()
                .is_none_or(|(rev, old)| *rev != revision || old != mods)
        {
            if self
                .current
                .as_ref()
                // The high half only tells the pages of one library apart.
                .is_none_or(|(old, _)| *old as u32 != revision as u32)
            {
                self.cache.clear();
                self.recent.clear();
                self.coverage.clear();
            }
            self.suspend();
            self.refresh = false;
            self.error = None;
            self.failures = 0;
            let (mode, threads) = self.options.unwrap_or((PrecalcMode::Active, 0));
            let known = self.known && !self.manual && *mods != PlayConfig::standard(0);
            self.grid = if self.paused {
                1
            } else if self.manual {
                36
            } else if self.known {
                1
            } else {
                match mode {
                    PrecalcMode::Active => 1,
                    PrecalcMode::Auto => 8,
                    PrecalcMode::Full => 36,
                }
            };
            self.recent.retain(|entry| entry != mods);
            self.recent.push_back(mods.clone());
            while self.recent.len() > if lib.maps.len() <= 2048 { 8 } else { 4 } {
                if let Some(old) = self.recent.pop_front() {
                    self.cache.remove(&old);
                }
            }
            let same_rows = self
                .current
                .as_ref()
                .is_some_and(|(old, _)| *old == revision);
            self.current = Some((revision, mods.clone()));
            let cached = self.cache.entry(mods.clone()).or_default();
            let mut submitted = Vec::with_capacity(lib.maps.len());
            for index in 0..lib.maps.len() {
                let key = key(lib, index);
                let rating = cached.get(key).copied();
                let covered = self.grid <= 1
                    || self
                        .coverage
                        .get(key)
                        .is_some_and(|n| *n >= self.grid as u8);
                // A row that has just been read lacks its scores and its tags.
                let read = same_rows || lib.maps[index].difficulty.is_some();
                changed |= lib.maps[index].difficulty != rating;
                lib.maps[index].difficulty = rating;
                submitted.push(rating.is_some() && read && covered);
            }
            if !self.paused {
                self.completed = submitted.iter().filter(|v| **v).count();
            }
            // Dropping the old receiver makes stale replies unreachable.
            self.queue = if submitted.contains(&false) {
                let db = self
                    .disk
                    .get_or_insert_with(|| Arc::new(Cache::new(&lib.dir)));
                if db.root.parent() != Some(lib.dir.as_path()) {
                    *db = Arc::new(Cache::new(&lib.dir));
                }
                let queue = Queue::start(
                    &mut self.pool,
                    mods.clone(),
                    submitted,
                    db.clone(),
                    self.grid,
                    workers(threads),
                    known,
                );
                if queue.is_none() {
                    self.error = Some("Could not start rating workers".into());
                }
                queue
            } else {
                None
            };
        }
        if let Some(queue) = &mut self.queue {
            for (index, rating, quick) in queue.results.try_iter() {
                queue.pending -= 1;
                // Publish active stars immediately. Only a full pass counts toward grid coverage.
                let defer = quick
                    && rating.is_some()
                    && self
                        .coverage
                        .get(key(lib, index))
                        .is_none_or(|&n| usize::from(n) < self.grid);
                if defer {
                    queue.deferred.push_back(index);
                }
                if !defer && !self.paused {
                    self.completed += 1;
                }
                if rating.is_none() {
                    self.failures += 1;
                }
                if let Some(read) = rating {
                    let map = &mut lib.maps[index];
                    map.catalogue.last_played = map.catalogue.last_played.max(read.played);
                    map.catalogue.tags = read.tags;
                    map.catalogue.added = read.added;
                    map.best = map.best.max(read.best);
                    changed = true;
                    let Some(value) = read.rating else {
                        continue;
                    };
                    let covered = self.coverage.entry(key(lib, index).to_owned());
                    let covered = covered.or_default();
                    *covered = (*covered).max(if quick { 1 } else { self.grid as u8 });
                    self.cache
                        .get_mut(mods)
                        .expect("current ratings")
                        .insert(key(lib, index).to_owned(), value);
                    lib.maps[index].difficulty = Some(value);
                }
            }
            queue.fill(lib, selected, visible, self.grid, &self.coverage);
            if queue.pending == 0 {
                self.queue = None;
                if !self.paused {
                    self.manual = false;
                }
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn lazy_score_is_visible_to_played_filter_before_selection() {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::new(dir.path().into());
        lib.scan(&crate::library::demo(dir.path()).unwrap())
            .unwrap();
        lib.save(0, 123, vec![crate::Frame::default()]).unwrap();
        lib.ids[0].clear();
        lib.maps[0].best = 0;
        assert_eq!(
            load(
                &lib.selection(0).unwrap(),
                &Cache::new(dir.path()),
                &[],
                &AtomicBool::new(false),
                &PlayConfig::standard(0),
                false
            )
            .unwrap()
            .best,
            123
        );
    }
    #[test]
    fn tags_come_from_the_file_in_lower_case() {
        let file = b"[Metadata]\r\nTags:Electronic Jumps\r\nBeatmapID:1\r\n";
        assert_eq!(&*tags(file), "electronic jumps");
        assert_eq!(&*tags(b"[Metadata]\nTitle:Tags:no"), "");
    }

    #[test]
    fn grids_reuse_parse_without_leaking_custom_stats() {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::new(dir.path().into());
        lib.scan(&crate::library::demo(dir.path()).unwrap())
            .unwrap();
        let row = lib.selection(0).unwrap();
        let raw = std::fs::read(row.source(0).unwrap()).unwrap();
        let hash = blake3::hash(&raw);
        let mut custom = PlayConfig::standard(0);
        custom.toggle("DA");
        custom.set_value("DA", "CS", 7.);
        let db = Cache::new(dir.path());
        let all = variants(36);
        assert_eq!(all.len(), 36);
        assert_eq!(variants(8).len(), 8);
        assert!(variants(8).iter().all(|c| all.contains(c)));
        let v = load(&row, &db, &all, &AtomicBool::new(false), &custom, false)
            .unwrap()
            .rating;
        assert_eq!(v.unwrap().cs, 7.);
        let db = Cache::new(dir.path());
        for cfg in all {
            let expected = rating(&raw, &cfg).unwrap();
            assert!(expected.max_pp.is_some_and(|p| p > 0.) && expected.max_combo > 0);
            assert_eq!(db.get(Cache::key(hash, &cfg)), Some(expected));
            let exact = rosu_pp::osu::OsuPerformance::new(Beatmap::from_bytes(&raw).unwrap())
                .mods(cfg.mods)
                .clock_rate(cfg.rate())
                .lazer(true)
                .checked_calculate()
                .unwrap()
                .pp;
            assert_eq!(expected.max_pp, Some(exact));
        }
    }

    #[test]
    fn missing_pp_wait_until_they_are_wanted() {
        const HR: u32 = ritsu_contracts::mods::HR;
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::new(dir.path().into());
        lib.scan(&crate::library::demo(dir.path()).unwrap())
            .unwrap();
        let mut ratings = Ratings::default();
        ratings.configure(PrecalcMode::Auto, 1);
        ratings.calculate(false);
        let settle = |r: &mut Ratings, lib: &mut Library, bits| {
            let start = Instant::now();
            while r.tick(lib, 0, bits, 0) || !r.settled() {
                assert!(start.elapsed() < Duration::from_secs(5));
                thread::sleep(Duration::from_millis(1));
            }
        };
        let rated = |lib: &Library| lib.maps.iter().filter(|m| m.difficulty.is_some()).count();
        // The list always has the stars of the beatmaps themselves.
        settle(&mut ratings, &mut lib, 0);
        assert_eq!(rated(&lib), 3);
        settle(&mut ratings, &mut lib, HR);
        assert_eq!(rated(&lib), 0);
        assert_eq!(ratings.failures, 0, "not asked for, so not a failure");
        ratings.calculate(true);
        settle(&mut ratings, &mut lib, HR);
        assert_eq!(rated(&lib), 3);
        // What is known stays, even for a new list that asks for nothing.
        let mut other = Ratings::default();
        other.calculate(false);
        settle(&mut other, &mut lib, HR);
        assert_eq!(rated(&lib), 3);
    }

    #[test]
    fn current_speed_and_viewport_precede_the_grid_and_unrelated_maps() {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::new(dir.path().into());
        lib.scan(&crate::library::demo(dir.path()).unwrap())
            .unwrap();
        let mut ratings = Ratings::default();
        ratings.configure(PrecalcMode::Auto, 1);
        let mut cfg = PlayConfig::standard(ritsu_contracts::mods::DT);
        cfg.set_value("DT", "speed_change", 1.20);
        let visible = [usize::MAX, 2, 2, 1];
        ratings.tick_config(&mut lib, 0, &cfg, 2, &visible);
        let queue = ratings.queue.as_ref().unwrap();
        assert_eq!(queue.submitted, [false, true, true]);
        let start = Instant::now();
        while !ratings.settled() {
            ratings.tick_config(&mut lib, 0, &cfg, 2, &visible);
            assert!(start.elapsed() < Duration::from_secs(5));
            if lib.maps[0].difficulty.is_some() {
                assert!(lib.maps[1..].iter().all(|m| m.difficulty.is_some()));
            }
            thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(ratings.completed, 3);
        assert!(ratings.coverage.values().all(|&n| n == 8));
        assert!(lib
            .maps
            .iter()
            .all(|m| (m.difficulty.unwrap().clock_rate - 1.20).abs() < 1e-5));
    }

    #[test]
    fn another_page_of_the_same_library_keeps_what_was_worked_out() {
        const PAGE: u64 = 1 << 32;
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::new(dir.path().into());
        lib.scan(&crate::library::demo(dir.path()).unwrap())
            .unwrap();
        let mut ratings = Ratings::default();
        ratings.configure(PrecalcMode::Auto, 1);
        let start = Instant::now();
        while ratings.tick(&mut lib, 7, 0, 0) || !ratings.settled() {
            assert!(start.elapsed() < Duration::from_secs(5));
            thread::sleep(Duration::from_millis(1));
        }
        // The rows change places, as in a page that moves.
        lib.maps.swap(0, 2);
        lib.files.swap(0, 2);
        lib.ids.swap(0, 2);
        lib.covers.swap(0, 2);
        assert!(!ratings.tick(&mut lib, 7 + PAGE, 0, 0));
        assert!(ratings.settled(), "nothing is worked out again");
        // One that comes back is shown at once, and its scores are read again.
        let known = lib.maps[1].difficulty.take();
        assert!(ratings.tick(&mut lib, 7 + 2 * PAGE, 0, 0));
        assert_eq!(lib.maps[1].difficulty, known);
        assert!(!ratings.settled());
        // Another library starts again.
        ratings.tick(&mut lib, 8, 0, 0);
        assert!(!ratings.settled());
    }

    #[test]
    fn precalc_controls_resume_cancel_and_reset_only_the_cache() {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::new(dir.path().into());
        lib.scan(&crate::library::demo(dir.path()).unwrap())
            .unwrap();
        let mut ratings = Ratings::default();
        ratings.configure(PrecalcMode::Active, 1);
        let settle = |r: &mut Ratings, lib: &mut Library| {
            let start = Instant::now();
            loop {
                r.tick(lib, 0, 0, 0);
                if r.settled() {
                    break;
                }
                assert!(start.elapsed() < Duration::from_secs(5));
                thread::sleep(Duration::from_millis(1));
            }
        };
        settle(&mut ratings, &mut lib);
        assert!(ratings.coverage.values().all(|n| *n == 1));
        ratings.action(PrecalcAction::Start, dir.path()).unwrap();
        ratings.tick(&mut lib, 0, 0, 0);
        assert!(ratings.status(3, false).running);
        ratings.suspend();
        assert!(ratings.settled());
        ratings.action(PrecalcAction::Pause, dir.path()).unwrap();
        settle(&mut ratings, &mut lib);
        assert!(ratings.status(3, false).paused);
        ratings.action(PrecalcAction::Resume, dir.path()).unwrap();
        settle(&mut ratings, &mut lib);
        assert_eq!(ratings.status(3, false).done, 3);
        assert!(ratings.coverage.len() == 3 && ratings.coverage.values().all(|n| *n == 36));
        let db = ratings.disk.clone().unwrap();
        let unrelated = db.root.join("keep.txt");
        std::fs::write(&unrelated, b"keep").unwrap();
        ratings.action(PrecalcAction::Clear, dir.path()).unwrap();
        db.put([0; 32], Difficulty::default());
        assert_eq!(std::fs::read_dir(&db.root).unwrap().count(), 1);
        assert!(unrelated.is_file());
        assert!(ratings.cache.is_empty());
        ratings.action(PrecalcAction::Resume, dir.path()).unwrap();
        ratings.configure(PrecalcMode::Auto, 1);
        settle(&mut ratings, &mut lib);
        assert!(ratings.coverage.len() == 3 && ratings.coverage.values().all(|n| *n == 8));
    }

    #[test]
    #[ignore = "Set RITSU_RATINGS_FILES and RITSU_RATINGS_TSV for the parity corpus"]
    fn export_rating_grid() {
        use std::io::Write;
        let paths = std::fs::read_to_string(std::env::var("RITSU_RATINGS_FILES").unwrap()).unwrap();
        let mut out = std::io::BufWriter::new(
            std::fs::File::create_new(std::env::var("RITSU_RATINGS_TSV").unwrap()).unwrap(),
        );
        writeln!(out, "index\tmods\tstars\tpp\tcombo\taim\tspeed\treading\tflashlight\tpp_aim\tpp_speed\tpp_reading\tpp_acc\tone_ok\tone_miss\tslider_break").unwrap();
        let grid = variants(36);
        let mods: Vec<_> = grid.iter().map(|cfg| (cfg.mods, cfg.rate())).collect();
        for (i, path) in paths.trim_start_matches('\u{feff}').lines().enumerate() {
            let bytes = std::fs::read(path).unwrap();
            let map = Beatmap::from_bytes(&bytes).unwrap();
            let results = rosu_pp::osu::checked_difficulty_grid(&map, &mods).unwrap();
            assert_eq!(results.len(), grid.len());
            for (cfg, attrs) in grid.iter().zip(results) {
                let perf = attrs
                    .clone()
                    .performance()
                    .mods(cfg.mods)
                    .clock_rate(cfg.rate())
                    .lazer(true);
                let pp = perf.clone().calculate().unwrap();
                let miss = perf
                    .clone()
                    .combo(attrs.max_combo / 2)
                    .misses(1)
                    .n300(attrs.n_objects() - 1)
                    .calculate()
                    .unwrap();
                let slider_break = if attrs.n_large_ticks == 0 {
                    pp.pp
                } else {
                    perf.clone()
                        .combo(attrs.max_combo / 2)
                        .large_tick_hits(attrs.n_large_ticks - 1)
                        .n300(attrs.n_objects())
                        .calculate()
                        .unwrap()
                        .pp
                };
                let imperfect = perf
                    .clone()
                    .n100(1)
                    .n300(attrs.n_objects() - 1)
                    .calculate()
                    .unwrap();
                writeln!(
                    out,
                    "{i}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    cfg.mods,
                    attrs.stars,
                    pp.pp,
                    attrs.max_combo,
                    attrs.aim,
                    attrs.speed,
                    attrs.reading,
                    attrs.flashlight,
                    pp.pp_aim,
                    pp.pp_speed,
                    pp.pp_reading,
                    pp.pp_acc,
                    imperfect.pp,
                    miss.pp,
                    slider_break
                )
                .unwrap();
            }
        }
        out.flush().unwrap();
    }
    #[test]
    #[ignore = "Set RITSU_RATINGS_FILES to a UTF-8 manifest of local standard map paths"]
    fn benchmark_local_ratings() {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::new(dir.path().into());
        lib.scan(&crate::library::demo(dir.path()).unwrap())
            .unwrap();
        let template = lib.selection(0).unwrap();
        let paths = std::fs::read_to_string(std::env::var("RITSU_RATINGS_FILES").unwrap()).unwrap();
        let rows: Vec<_> = paths
            .trim_start_matches('\u{feff}')
            .lines()
            .map(|line| {
                let mut row = template.selection(0).unwrap();
                row.files[0] = std::fs::canonicalize(line).unwrap();
                row.ids[0] = blake3::hash(&std::fs::read(&row.files[0]).unwrap())
                    .to_hex()
                    .to_string();
                row
            })
            .collect();
        assert!(!rows.is_empty());
        let mut reference = None;
        for pass in ["cold", "restart", "restart2"] {
            let db = Arc::new(Cache::new(dir.path()));
            let start = Instant::now();
            let n = std::env::var("RITSU_RATINGS_VARIANTS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(1);
            let width = workers(
                std::env::var("RITSU_RATINGS_THREADS")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0),
            );
            let queue = Queue::start(
                &mut None,
                PlayConfig::standard(0),
                vec![false; rows.len()],
                db,
                n,
                width,
                false,
            )
            .unwrap();
            for (i, row) in rows.iter().enumerate() {
                queue
                    .jobs
                    .send((queue.batch.clone(), i, row.selection(0).unwrap(), false))
                    .unwrap();
            }
            let mut results = vec![None; rows.len()];
            for _ in &rows {
                let (i, r, _) = queue.results.recv_timeout(Duration::from_secs(30)).unwrap();
                results[i] = Some(r.unwrap().rating);
            }
            println!(
                "ratings {pass}: {} maps {} threads {:.2} ms",
                rows.len(),
                width,
                start.elapsed().as_secs_f64() * 1000.
            );
            if let Some(ref expected) = reference {
                assert_eq!(expected, &results);
            }
            reference = Some(results);
        }
    }
    #[test]
    fn standard_attributes_follow_legacy_mod_bits() {
        let map = include_str!("../../../fixtures/pulse.osu")
            .replace("Mode: 0", "Mode: 0\nPreviewTime: 1234");
        let nm = calculate(map.as_bytes(), 0).unwrap();
        assert_eq!((nm.circles, nm.sliders, nm.spinners), (14, 1, 1));
        assert_eq!((nm.cs, nm.hp, nm.bpm), (4., 4., 120.));
        assert!((nm.ar - 6.).abs() < 0.01 && (nm.od - 5.).abs() < 0.01);
        let hr = calculate(map.as_bytes(), 16).unwrap();
        assert!(hr.ar > nm.ar && hr.od > nm.od && hr.cs > nm.cs && hr.hp > nm.hp);
        let dt = calculate(map.as_bytes(), 64).unwrap();
        assert!(dt.stars > nm.stars && nm.stars > 0.);
        assert_eq!((dt.bpm, dt.preview_ms), (180., 1234.));
        use ritsu_contracts::mods::*;
        let mut tuned = PlayConfig::standard(DT);
        tuned.toggle("DA");
        tuned.set_value("DA", "CS", 6.);
        tuned.set_value("DT", "speed_change", 1.25);
        let adjusted = rating(map.as_bytes(), &tuned).unwrap();
        assert_eq!(
            (adjusted.bpm, adjusted.cs, adjusted.preview_ms),
            (150., 6., 1234.)
        );
        let mut eye = PlayConfig::standard(HR);
        eye.toggle("HFR");
        let half = rating(map.as_bytes(), &eye).unwrap();
        assert!((half.ar - hr.ar * 0.5).abs() < 0.01);
        let nc = calculate(map.as_bytes(), NC).unwrap();
        assert_eq!(nc, dt);
        let hash = blake3::hash(map.as_bytes());
        assert_eq!(
            Cache::key(hash, &PlayConfig::standard(NC)),
            Cache::key(hash, &PlayConfig::standard(DT))
        );
        assert_ne!(
            Cache::key(hash, &tuned),
            Cache::key(hash, &PlayConfig::standard(DT))
        );
        let slow = calculate(map.as_bytes(), HT | EZ | HD).unwrap();
        assert_eq!((slow.bpm, slow.cs), (90., 2.));
        assert!(slow.od < nm.od && slow.ar < nm.ar);
        assert!(calculate(map.as_bytes(), HT | DT).is_none());
        assert!(calculate(b"", 0).is_none());
    }

    #[test]
    fn mod_switch_reuses_ratings_but_library_refresh_discards_pending_results() {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::new(dir.path().to_owned());
        lib.scan(&crate::library::demo(dir.path()).unwrap())
            .unwrap();
        let mut ratings = Ratings::default();
        let deadline = Instant::now() + Duration::from_secs(5);
        while lib.maps.iter().any(|map| map.difficulty.is_none()) {
            assert!(Instant::now() < deadline);
            ratings.tick(&mut lib, 0, 0, 2);
            thread::sleep(Duration::from_millis(1));
        }
        let original = lib.maps[2].difficulty;
        assert!(ratings.tick(&mut lib, 0, 64, 2));
        assert!(ratings.tick(&mut lib, 0, 0, 2));
        assert_eq!(lib.maps[2].difficulty, original);
        assert!(ratings.queue.is_none());
        ratings.tick(&mut lib, 0, 16, 2);
        lib = Library::new(dir.path().to_owned());
        assert!(!ratings.tick(&mut lib, 1, 16, 0));
        assert!(ratings.queue.is_none());
        assert!(ratings.cache[&PlayConfig::standard(16)].is_empty());
    }
}
