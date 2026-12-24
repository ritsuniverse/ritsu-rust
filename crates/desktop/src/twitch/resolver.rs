//! Read only local map headers on the first request. The worker is scoped to
//! a browser revision and never receives a path or a URL supplied by chat.
use crate::Library;
use ritsu_contracts::twitch::Link;
use std::{
    collections::HashMap,
    io::Read,
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
};

type Matches = Vec<(usize, f64)>;
pub(super) struct Resolver {
    stop: Arc<AtomicBool>,
    pub jobs: mpsc::SyncSender<(u64, Link)>,
    pub results: mpsc::Receiver<(u64, Matches)>,
}
impl Drop for Resolver {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
fn header(bytes: &[u8]) -> Link {
    let mut ids = Link {
        map: None,
        set: None,
    };
    for line in String::from_utf8_lossy(bytes).lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let id = value.trim().parse::<u32>().ok().filter(|v| *v > 0);
        match key.trim() {
            "BeatmapID" => ids.map = id,
            "BeatmapSetID" => ids.set = id,
            _ => {}
        }
        if ids.map.is_some() && ids.set.is_some() {
            break;
        }
    }
    ids
}

impl Resolver {
    pub fn start(lib: &Library) -> Self {
        let files: Vec<_> = lib
            .files
            .iter()
            .zip(&lib.maps)
            .map(|(p, m)| (p.clone(), m.difficulty.map(|d| d.stars)))
            .collect();
        let (jobs, rx) = mpsc::sync_channel::<(u64, Link)>(50);
        let (tx, results) = mpsc::sync_channel(50);
        let stop = Arc::new(AtomicBool::new(false));
        let cancelled = stop.clone();
        thread::spawn(move || {
            let mut maps = HashMap::new();
            let mut sets: HashMap<u32, Vec<usize>> = HashMap::new();
            let mut buf = Vec::new();
            for (i, (path, _)) in files.iter().enumerate() {
                if cancelled.load(Ordering::Relaxed) {
                    return;
                }
                if !safe_file(path) {
                    continue;
                }
                let Ok(file) = std::fs::File::open(path) else {
                    continue;
                };
                buf.clear();
                if file.take(8192).read_to_end(&mut buf).is_err() {
                    continue;
                }
                let ids = header(&buf);
                if let Some(map) = ids.map {
                    maps.entry(map).or_insert((i, ids.set));
                }
                if let Some(set) = ids.set {
                    sets.entry(set).or_default().push(i);
                }
            }
            for (id, link) in rx {
                if cancelled.load(Ordering::Relaxed) {
                    return;
                }
                let mut found = Vec::new();
                let mut rate = |i: usize| {
                    let (path, stars) = &files[i];
                    if let Some(stars) = stars.or_else(|| stars_for(path)) {
                        found.push((i, stars));
                    }
                };
                if let Some(mid) = link.map {
                    if let Some(&(i, set)) = maps.get(&mid) {
                        if link.set.is_none() || link.set == set {
                            rate(i);
                        }
                    }
                } else if let Some(rows) = link.set.and_then(|s| sets.get(&s)) {
                    for &i in rows {
                        if cancelled.load(Ordering::Relaxed) {
                            return;
                        }
                        rate(i);
                    }
                }
                found.sort_by(|a, b| b.1.total_cmp(&a.1));
                if tx.send((id, found)).is_err() {
                    return;
                }
            }
        });
        Self {
            stop,
            jobs,
            results,
        }
    }
}
fn safe_file(path: &Path) -> bool {
    path.canonicalize().ok().as_deref() == Some(path) && path.is_file()
}
fn stars_for(path: &Path) -> Option<f64> {
    if !safe_file(path) {
        return None;
    }
    let bytes = crate::native_maps::bytes(path)?;
    let map = rosu_pp::Beatmap::from_bytes(&bytes).ok()?;
    Some(
        rosu_pp::Difficulty::new()
            .checked_calculate(&map)
            .ok()?
            .stars(),
    )
}

#[test]
fn header_skips_unsubmitted_ids() {
    assert_eq!(
        header(b"BeatmapID: 1\r\nBeatmapSetID: 2"),
        Link {
            map: Some(1),
            set: Some(2)
        }
    );
    assert_eq!(
        header(b"BeatmapID:0\nBeatmapSetID:-1"),
        Link {
            map: None,
            set: None
        }
    );
}

#[test]
fn local_lookup_respects_the_requested_difficulty_and_set() {
    use ritsu_contracts::{Difficulty, MapInfo};
    use std::time::Duration;
    let temp = tempfile::tempdir().unwrap();
    let mut lib = Library::new(temp.path().to_owned());
    for id in 1..=2 {
        let path = temp.path().join(format!("{id}.osu"));
        std::fs::write(
            &path,
            format!("[Metadata]\nBeatmapID:{id}\nBeatmapSetID:8\n"),
        )
        .unwrap();
        lib.files.push(path.canonicalize().unwrap());
        lib.maps.push(MapInfo {
            difficulty: Some(Difficulty {
                stars: f64::from(id),
                ..Default::default()
            }),
            catalogue: Default::default(),
            source: String::new(),
            favorite: false,
            title: String::new(),
            artist: String::new(),
            creator: String::new(),
            version: String::new(),
            duration_ms: 0.,
            count: 0,
            best: 0,
        });
    }
    let resolver = Resolver::start(&lib);
    for (map, set, expected) in [
        (Some(1), None, vec![(0, 1.)]),
        (None, Some(8), vec![(1, 2.), (0, 1.)]),
        (Some(2), Some(9), vec![]),
        (Some(3), Some(8), vec![]),
    ] {
        resolver.jobs.send((7, Link { map, set })).unwrap();
        assert_eq!(
            resolver
                .results
                .recv_timeout(Duration::from_secs(5))
                .unwrap(),
            (7, expected)
        );
    }
}
