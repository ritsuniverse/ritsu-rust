//! RitsuPlaytime (MIT). Read each matching difficulty once per calculation.
use crate::Library;
use ritsu_contracts::{mods, profiles::Book};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};
type Paths = HashMap<String, PathBuf>;
#[derive(Default)]
pub(super) struct State {
    job: Option<std::thread::JoinHandle<Total>>,
    result: Option<Total>,
}
#[derive(Default)]
struct Total {
    map: f64,
    drain: f64,
    missing: usize,
}
fn lengths(bytes: &[u8]) -> Option<(f64, f64)> {
    let mut map = rosu_map::Beatmap::from_bytes(bytes).ok()?;
    let start = map.hit_objects.first()?.start_time;
    let end = map
        .hit_objects
        .iter_mut()
        .map(|o| o.end_time())
        .reduce(f64::max)?;
    if !start.is_finite() || !end.is_finite() || end <= start {
        return None;
    }
    map.breaks
        .sort_unstable_by(|a, b| a.start_time.total_cmp(&b.start_time));
    let mut previous = start;
    let mut gaps = 0.;
    for b in map.breaks {
        if !b.start_time.is_finite() || !b.end_time.is_finite() {
            continue;
        }
        let a = b.start_time.max(previous);
        let z = b.end_time.min(end);
        if z > a {
            gaps += z - a;
            previous = z;
        }
    }
    Some((end - start, (end - start - gaps).max(0.)))
}
fn calculate(plays: Vec<(String, f64)>, paths: Paths) -> Total {
    let mut cache = HashMap::new();
    let mut total = Total::default();
    for (id, rate) in plays {
        let duration = cache.entry(id.clone()).or_insert_with(|| {
            let path = paths.get(&id)?;
            if std::fs::metadata(path).ok()?.len() > 8_000_000 {
                return None;
            }
            let bytes = std::fs::read(path).ok()?;
            if blake3::hash(&bytes).to_hex().as_str() != id {
                return None;
            }
            lengths(&bytes)
        });
        if let Some((map, drain)) = duration.filter(|_| rate > 0. && rate.is_finite()) {
            total.map += map / rate;
            total.drain += drain / rate;
        } else {
            total.missing += 1;
        }
    }
    total
}
impl State {
    pub fn show(
        &mut self,
        ui: &mut egui::Ui,
        lib: &Library,
        book: &Book,
        native: Option<&Paths>,
        drain: bool,
    ) {
        if self.job.as_ref().is_some_and(|j| j.is_finished()) {
            self.result = self.job.take().unwrap().join().ok();
            if self.result.is_none() {
                ui.label("Playtime calculation interrupted");
            }
        }
        if self.job.is_some() {
            ui.label("Reading played difficulties…");
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
            return;
        }
        if let Some(r) = &self.result {
            let seconds = ((if drain { r.drain } else { r.map }) / 1000.) as u64;
            ui.label(format!(
                "{} · {}h {:02}m {:02}s · {} unavailable",
                if drain { "Drain time" } else { "Map time" },
                seconds / 3600,
                seconds / 60 % 60,
                seconds % 60,
                r.missing
            ));
        }
        if ui.button("Calculate playtime").clicked() {
            let plays: Vec<(String, f64)> = book
                .plays
                .iter()
                .map(|p| {
                    let rate = if native.is_some() {
                        p.native_rate.unwrap_or_else(|| mods::native_rate(p.mods))
                    } else {
                        p.config
                            .as_ref()
                            .map_or_else(|| mods::rate(p.mods), |c| c.rate())
                    };
                    (p.map.clone(), rate)
                })
                .collect();
            let mut candidates = Vec::new();
            if native.is_none() {
                let wanted: HashSet<_> = plays.iter().map(|(id, _)| id).collect();
                let sources: HashMap<_, _> = book
                    .plays
                    .iter()
                    .filter(|p| !p.source.is_empty())
                    .map(|p| (p.source.as_str(), &p.map))
                    .collect();
                for (i, f) in lib.files.iter().enumerate() {
                    let Some(id) = lib
                        .ids
                        .get(i)
                        .filter(|v| !v.is_empty())
                        .or_else(|| sources.get(f.file_name()?.to_str()?).copied())
                    else {
                        continue;
                    };
                    if !wanted.contains(id) {
                        continue;
                    }
                    let linked = match lib.linked_for(i) {
                        Some(store) => match store.selection(i) {
                            Ok(s) => Some(s),
                            Err(_) => continue,
                        },
                        None => None,
                    };
                    candidates.push((id.clone(), f.clone(), linked));
                }
            }
            let paths = native.cloned();
            self.job = Some(std::thread::spawn(move || {
                let paths = paths.unwrap_or_else(|| {
                    candidates
                        .into_iter()
                        .filter_map(|(id, f, linked)| {
                            let path = if let Some(store) = linked {
                                store.resolve(&f).ok()?
                            } else {
                                f.canonicalize().ok().filter(|p| p == &f)?
                            };
                            Some((id, path))
                        })
                        .collect()
                });
                calculate(plays, paths)
            }));
        }
    }
}
#[test]
fn overlapping_breaks_clip_to_playable_time_and_respect_rates() {
    let bytes=b"osu file format v14\n[Events]\n2,0,2000\n2,1500,3000\n2,5500,7000\n[HitObjects]\n64,64,1000,1,0\n64,64,6000,1,0\n";
    assert_eq!(lengths(bytes), Some((5000., 2500.)));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.osu");
    std::fs::write(&path, bytes).unwrap();
    let id = blake3::hash(bytes).to_hex().to_string();
    let r = calculate(
        vec![(id.clone(), 1.), (id.clone(), 2.), ("bad".into(), 1.)],
        [(id, path.clone()), ("bad".into(), path)].into(),
    );
    assert_eq!((r.map, r.drain, r.missing), (7500., 3750., 1));
}
