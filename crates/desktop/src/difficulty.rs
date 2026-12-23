//! Background standard difficulty for song select. No audio or score loading.
use crate::library::Library;
use ritsu_contracts::Difficulty;
use rosu_map::section::general::General;
use rosu_pp::{any::DifficultyAttributes, Beatmap};
use std::{
    collections::HashMap,
    io::Read,
    sync::mpsc::{self, Receiver, Sender},
    thread,
};

fn calculate(bytes: &[u8], mods: u32) -> Option<Difficulty> {
    let map = Beatmap::from_bytes(bytes).ok()?;
    if map.hit_objects.is_empty() {
        return None;
    }
    let DifficultyAttributes::Osu(stars) = rosu_pp::Difficulty::new()
        .mods(mods)
        .checked_calculate(&map)
        .ok()?
    else {
        return None;
    };
    let attributes = map.attributes().mods(mods).build();
    let adjusted = attributes.apply_clock_rate();
    // PreviewTime addresses the original audio, even when playback is faster.
    let preview_ms = rosu_map::from_bytes::<General>(bytes).map_or(-1., |g| g.preview_time as f64);
    let bpm = map.bpm() * attributes.clock_rate();
    stars.stars.is_finite().then_some(Difficulty {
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

fn load(row: &Library, mods: u32) -> Option<(Difficulty, u64)> {
    const LIMIT: u64 = 8_000_000;
    let file = std::fs::File::open(row.source(0).ok()?).ok()?;
    let mut bytes = vec![];
    file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 > LIMIT
        || (!row.ids[0].is_empty() && blake3::hash(&bytes).to_hex().as_str() != row.ids[0])
    {
        return None;
    }
    let rating = calculate(&bytes, mods)?;
    // Linked rows do not have a replay key until the file has been read.
    let best = if row.ids[0].is_empty() {
        let id = blake3::hash(&bytes).to_hex();
        row.read_id(id.as_str(), row.maps[0].duration_ms)
            .map_or(0, |r| r.best)
    } else {
        row.maps[0].best
    };
    Some((rating, best))
}
type RatingResult = (usize, Option<(Difficulty, u64)>);

// Lazer's content-addressed filename stays stable when selection fills in the
// initially empty replay ID. Extracted maps have their content ID at scan time.
fn key(lib: &Library, index: usize) -> &str {
    if lib.linked.is_some() {
        lib.files[index].file_name().unwrap().to_str().unwrap()
    } else {
        &lib.ids[index]
    }
}

struct Queue {
    jobs: Sender<(usize, Library)>,
    results: Receiver<RatingResult>,
    submitted: Vec<bool>,
    next: usize,
    pending: usize,
}

impl Queue {
    fn start(mods: u32, submitted: Vec<bool>) -> Option<Self> {
        let (jobs, input) = mpsc::channel::<(usize, Library)>();
        let (output, results) = mpsc::channel();
        thread::Builder::new()
            .name("song-ratings".into())
            .spawn(move || {
                for (index, row) in input {
                    let rating = std::panic::catch_unwind(|| load(&row, mods)).unwrap_or_default();
                    if output.send((index, rating)).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            jobs,
            results,
            submitted,
            next: 0,
            pending: 0,
        })
    }

    fn fill(&mut self, lib: &Library, selected: usize) {
        // Bound both the work per frame and how long a new selection must wait.
        while self.pending < 8 {
            let index = if self.submitted.get(selected) == Some(&false) {
                selected
            } else {
                let Some(&submitted) = self.submitted.get(self.next) else {
                    break;
                };
                self.next += 1;
                if submitted {
                    continue;
                }
                self.next - 1
            };
            self.submitted[index] = true;
            if let Ok(row) = lib.selection(index) {
                if self.jobs.send((index, row)).is_err() {
                    break;
                }
                self.pending += 1;
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Ratings {
    current: Option<(u64, u32)>,
    cache: HashMap<u32, HashMap<String, Difficulty>>,
    queue: Option<Queue>,
}

impl Ratings {
    pub(super) fn tick(
        &mut self,
        lib: &mut Library,
        revision: u64,
        mods: u32,
        selected: usize,
    ) -> bool {
        let mut changed = false;
        if self.current != Some((revision, mods)) {
            if self.current.is_none_or(|(old, _)| old != revision)
                || (self.cache.len() >= 4 && !self.cache.contains_key(&mods))
            {
                self.cache.clear();
            }
            self.current = Some((revision, mods));
            let cached = self.cache.entry(mods).or_default();
            let mut submitted = Vec::with_capacity(lib.maps.len());
            for index in 0..lib.maps.len() {
                let rating = cached.get(key(lib, index)).copied();
                changed |= lib.maps[index].difficulty != rating;
                lib.maps[index].difficulty = rating;
                submitted.push(rating.is_some());
            }
            // Dropping the old receiver makes stale replies unreachable.
            self.queue = if submitted.contains(&false) {
                Queue::start(mods, submitted)
            } else {
                None
            };
        }
        if let Some(queue) = &mut self.queue {
            for (index, rating) in queue.results.try_iter() {
                queue.pending -= 1;
                if let Some((value, best)) = rating {
                    lib.maps[index].best = lib.maps[index].best.max(best);
                    self.cache
                        .entry(mods)
                        .or_default()
                        .insert(key(lib, index).to_owned(), value);
                    lib.maps[index].difficulty = Some(value);
                    changed = true;
                }
            }
            queue.fill(lib, selected);
            if queue.pending == 0 {
                self.queue = None;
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
        assert_eq!(load(&lib.selection(0).unwrap(), 0).unwrap().1, 123);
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
        assert!(ratings.cache[&16].is_empty());
    }
}
