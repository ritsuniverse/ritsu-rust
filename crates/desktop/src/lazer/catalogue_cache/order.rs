//! Rank -> set -> RDC source rows. Title order is implicit (first occurrence).
use super::*;
use std::collections::{BTreeMap, HashMap};
#[derive(Deserialize)]
struct Identity {
    set_id: Option<String>,
    map: String,
}
#[derive(Hash, PartialEq, Eq)]
enum Key {
    Id(String),
    Names([String; 3]),
}
#[derive(Default)]
struct Sets {
    members: Vec<Vec<u32>>,
    hashes: Vec<(u64, u32)>,
    keys: Vec<[Arc<str>; 2]>,
}
impl Sets {
    fn scan(index: &rdc::Index) -> io::Result<Self> {
        Self::parallel(index, 1, &|_| {})
    }
    fn parallel(index: &rdc::Index, workers: usize, report: &dyn Fn(usize)) -> io::Result<Self> {
        // Workers decode interleaved chunks. Only the ordered consumer assigns
        // source ordinals, including sets that span multiple worker chunks.
        let mut sets = Self::default();
        let mut ids = HashMap::new();
        let mut add = |(key, pair, hash): (Key, [Arc<str>; 2], u64)| {
            let row = sets.hashes.len() as u32;
            sets.hashes.push((hash, row));
            let slot = *ids.entry(key).or_insert_with(|| {
                sets.members.push(Vec::new());
                sets.keys.push(pair.clone());
                sets.keys.len() - 1
            });
            for (prev, next) in sets.keys[slot].iter_mut().zip(pair) {
                if next < *prev {
                    *prev = next
                }
            }
            sets.members[slot].push(row);
        };
        let pages = index.len().div_ceil(rdc::PAGE);
        const CHUNK: usize = 32;
        let chunks = pages.div_ceil(CHUNK);
        let workers = workers.clamp(1, 8).min(chunks.max(1));
        std::thread::scope(|scope| -> io::Result<()> {
            let mut queues = vec![];
            for worker in 0..workers {
                let (tx, rx) = std::sync::mpsc::sync_channel(1);
                queues.push(rx);
                scope.spawn(move || {
                    let mut names = HashMap::new();
                    for c in (worker..chunks).step_by(workers) {
                        let mut batch = Vec::with_capacity(CHUNK * rdc::PAGE);
                        let result =
                            (c * CHUNK..((c + 1) * CHUNK).min(pages)).try_for_each(|page| {
                                index.page(page, |f, b| {
                                    let identity = serde_json::from_slice::<Identity>(b)?;
                                    let key = match identity.set_id {
                                        Some(id) => Key::Id(id),
                                        None => {
                                            Key::Names([f[0].clone(), f[1].clone(), f[2].clone()])
                                        }
                                    };
                                    if names.len() > 8192 {
                                        names.clear()
                                    }
                                    let pair = [1, 2].map(|i| {
                                        names
                                            .entry(f[i].clone())
                                            .or_insert_with(|| {
                                                Arc::<str>::from(f[i].to_lowercase())
                                            })
                                            .clone()
                                    });
                                    batch.push((key, pair, fingerprint(&identity.map)));
                                    Ok(())
                                })
                            });
                        if tx.send(result.map(|_| batch)).is_err() {
                            break;
                        }
                    }
                });
            }
            for c in 0..chunks {
                for triple in queues[c % workers].recv().map_err(|_| invalid())?? {
                    add(triple)
                }
                report(((c + 1) * CHUNK * rdc::PAGE).min(index.len()));
            }
            Ok(())
        })?;
        Ok(sets)
    }
    fn sorted(&self, field: usize) -> Vec<u32> {
        let mut v: Vec<_> = (0..self.keys.len() as u32).collect();
        v.sort_by(|&a, &b| self.keys[a as usize][field].cmp(&self.keys[b as usize][field]));
        v
    }
    fn save(
        mut self,
        root: &Path,
        path: &Path,
        digest: [u8; 32],
        report: &dyn Fn(usize),
    ) -> io::Result<()> {
        let mut writer = rdc::Writer::new(root)?;
        let artist = self.sorted(0);
        let mapper = self.sorted(1);
        let mut inverse = vec![[0u32; 2]; artist.len()];
        for (rank, (&a, &m)) in artist.iter().zip(&mapper).enumerate() {
            inverse[a as usize][0] = rank as u32;
            inverse[m as usize][1] = rank as u32;
        }
        let n = self.hashes.len();
        let mut written = 0;
        let mut owners = vec![0u32; self.hashes.len()];
        for (i, rows) in self.members.iter().enumerate() {
            for &row in rows {
                owners[row as usize] = i as u32;
            }
            let bytes: Vec<_> = [artist[i], mapper[i], inverse[i][0], inverse[i][1]]
                .iter()
                .chain(rows)
                .flat_map(|v| v.to_le_bytes())
                .collect();
            writer.push(&Default::default(), &bytes)?;
            written += rows.len();
            if i % 1024 == 0 {
                report(n + written)
            }
        }
        // The two columns have independent orders. Direct addressing for
        // source ordinal -> set, binary search for profile hash -> ordinal.
        report(2 * n);
        self.hashes.sort_unstable();
        let mut locator = rdc::Writer::new(root)?;
        for (hashes, sets) in self.hashes.chunks(8).zip(owners.chunks(8)) {
            let mut record = Vec::with_capacity(128);
            for (&(hash, row), &set) in hashes.iter().zip(sets) {
                record.extend(hash.to_le_bytes());
                record.extend(row.to_le_bytes());
                record.extend(set.to_le_bytes());
            }
            locator.push(&Default::default(), &record)?;
            written += hashes.len();
            if written % 4096 == 0 {
                report(n + written)
            }
        }
        locator.finish(&path.with_extension("loc"), digest)?;
        writer.finish(path, digest)?;
        report(3 * n);
        Ok(())
    }
}
pub(crate) struct Browser {
    source: Arc<rdc::Index>,
    ranks: rdc::Index,
    locator: rdc::Index,
    scan: bool,
    sorted: Option<(usize, Vec<u32>)>,
}
fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}
impl Browser {
    pub(crate) fn open(root: &Path, n: usize, scan: bool) -> io::Result<Self> {
        Self::open_with_progress(root, n, scan, &|_| {})
    }
    pub(crate) fn open_with_progress(
        root: &Path,
        n: usize,
        scan: bool,
        report: &dyn Fn(usize),
    ) -> io::Result<Self> {
        let source = Arc::new(rdc::Index::open(&root.join(format!("{n}.rdc")), [1; 32])?);
        let path = root.join(format!("{n}.ranks"));
        Self::connect(
            root,
            &path,
            source,
            *blake3::hash(&n.to_le_bytes()).as_bytes(),
            scan,
            report,
        )
    }
    fn connect(
        root: &Path,
        path: &Path,
        source: Arc<rdc::Index>,
        digest: [u8; 32],
        scan: bool,
        report: &dyn Fn(usize),
    ) -> io::Result<Self> {
        let mut seed = blake3::Hasher::new();
        seed.update(b"Ritsu order v3");
        seed.update(&digest);
        let digest = *seed.finalize().as_bytes();
        let open = || -> io::Result<Self> {
            let ranks = rdc::Index::open(path, digest)?;
            let locator = rdc::Index::open(&path.with_extension("loc"), digest)?;
            if ranks.len() == 0
                || ranks.len() > source.len()
                || locator.len() != source.len().div_ceil(8)
            {
                return Err(invalid());
            }
            Ok(Self {
                source: source.clone(),
                ranks,
                locator,
                scan,
                sorted: None,
            })
        };
        if let Ok(b) = open() {
            return Ok(b);
        }
        let t = std::time::Instant::now();
        let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
        Sets::parallel(&source, workers, report)?.save(root, path, digest, report)?;
        eprintln!(
            "BUILD {} {:.2}",
            source.len(),
            t.elapsed().as_secs_f64() * 1000.
        );
        open()
    }
    pub(crate) fn len(&self) -> usize {
        self.ranks.len()
    }
    fn records(&self, indices: &[usize]) -> io::Result<BTreeMap<usize, Vec<u32>>> {
        let mut records = BTreeMap::new();
        let pages: std::collections::BTreeSet<_> = indices.iter().map(|i| i / rdc::PAGE).collect();
        for p in pages {
            let mut j = p * rdc::PAGE;
            self.ranks.page(p, |_, b| {
                if b.len() < 20 || b.len() % 4 != 0 {
                    return Err(invalid());
                }
                records.insert(
                    j,
                    b.as_chunks::<4>()
                        .0
                        .iter()
                        .copied()
                        .map(u32::from_le_bytes)
                        .collect(),
                );
                j += 1;
                Ok(())
            })?;
        }
        if indices.iter().any(|id| !records.contains_key(id)) {
            return Err(invalid());
        }
        Ok(records)
    }
    pub(crate) fn window(
        &mut self,
        dir: &Path,
        sort: usize,
        center: usize,
    ) -> io::Result<(Library, usize, usize)> {
        if sort > 2 || center >= self.len() {
            return Err(invalid());
        }
        let start = center.saturating_sub(24);
        let end = (center + 25).min(self.len());
        let mut ids: Vec<_> = (start..end).collect();
        if sort > 0 {
            if self.scan {
                if self.sorted.as_ref().map(|x| x.0) != Some(sort) {
                    let keys = Sets::scan(&self.source)?;
                    self.sorted = Some((sort, keys.sorted(sort - 1)));
                }
                for id in &mut ids {
                    *id = self.sorted.as_ref().unwrap().1[*id] as usize
                }
            } else {
                let ranks = self.records(&ids)?;
                for id in &mut ids {
                    *id = ranks[id][sort - 1] as usize
                }
            }
        }
        let sets = self.records(&ids)?;
        let mut rows = Vec::new();
        let mut selected = 0;
        for (i, id) in ids.iter().enumerate() {
            if i + start == center {
                selected = rows.len()
            }
            rows.extend(sets[id][4..].iter().map(|&r| r as usize));
        }
        let pages: std::collections::BTreeSet<_> = rows.iter().map(|r| r / rdc::PAGE).collect();
        let wanted: std::collections::HashSet<_> = rows.iter().copied().collect();
        let mut decoded = HashMap::new();
        for p in pages {
            let mut j = p * rdc::PAGE;
            self.source.page(p, |f, b| {
                if wanted.contains(&j) {
                    decoded.insert(j, (f.clone(), b.to_owned()));
                }
                j += 1;
                Ok(())
            })?;
        }
        let mut lib = Library::new(dir.to_owned());
        let mut blocks = Vec::new();
        let label = Arc::from("RDC");
        for row in rows {
            let (f, b) = decoded.remove(&row).ok_or_else(invalid)?;
            append(&mut lib, &mut blocks, dir, &label, &f, &b)?;
        }
        attach(&mut lib, dir, self.source.clone(), blocks);
        Ok((lib, selected, start))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_match_global_sorts_and_preserve_file_keys() -> io::Result<()> {
        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let mut data = Vec::new();
        for i in 0..300usize {
            // Set 0 crosses two RDC page boundaries. Two different sets share a title.
            let set = if i == 299 { 0 } else { i };
            let row = serde_json::json!({"map":format!("{i:064x}"),"audio":format!("{i:064x}"),
          "setId":format!("s{set}"),"hits":[null,null,null,null],"title":format!("{:03}",i/2),
          "creator":format!("m{}",set%3),"artist":format!("a{}",set%7),
          "version":i.to_string(),"duration_ms":90000,"count":20});
            data.extend(format!("{row}\n").bytes());
        }
        let path = root.join("300.rdc");
        build(root, &path, &data, false, [1; 32]).map_err(io::Error::other)?;
        let full = project(root, root, "test".into(), rdc::Index::open(&path, [1; 32])?)?;
        let mut browser = Browser::open(root, 300, false)?;
        assert_eq!(browser.len(), 299);
        for sort in 0..=2 {
            let mut order: Vec<_> = (0..300).collect();
            order.sort_by_key(|&i| {
                let m = &full.maps[i];
                [&m.title, &m.artist, &m.creator][sort].to_lowercase()
            });
            let mut seen = std::collections::HashSet::new();
            order.retain(|&i| seen.insert(&full.maps[i].catalogue.set_id));
            for rank in [0, 1, 127, 128, 149, 255, 298] {
                let (lib, sel, start) = browser.window(root, sort, rank)?;
                assert_eq!(lib.files[sel], full.files[order[rank]]);
                assert_eq!(lib.maps[sel].version, full.maps[order[rank]].version);
                let store = lib.linked.as_ref().unwrap();
                assert_eq!(store.len(), lib.maps.len());
                assert_eq!(store.asset(sel).unwrap().audio, lib.files[sel]);
                assert_eq!(start, rank.saturating_sub(24));
                assert!(lib.maps.len() <= 50);
                if rank == 0 && sort == 0 {
                    assert_eq!(lib.maps[1].version, "299");
                }
            }
        }
        assert!(browser.window(root, 0, 299).is_err());
        assert!(browser.window(root, 3, 0).is_err());
        Ok(())
    }
}

fn fingerprint(hash: &str) -> u64 {
    u64::from_le_bytes(
        blake3::hash(hash.as_bytes()).as_bytes()[..8]
            .try_into()
            .unwrap(),
    )
}
mod live;
pub(crate) use live::{Names, Pager};

#[cfg(windows)]
pub(crate) fn benchmark(root: &Path, n: usize, workers: usize) -> io::Result<()> {
    let path = root.join(format!("{n}.rdc"));
    let index = rdc::Index::open(&path, [1; 32])?;
    let temp = tempfile::tempdir_in(root)?;
    let out = temp.path().join("test.ranks");
    let digest = *blake3::Hasher::new()
        .update(b"Ritsu order v3")
        .update(blake3::hash(&n.to_le_bytes()).as_bytes())
        .finalize()
        .as_bytes();
    let t = std::time::Instant::now();
    let sets = Sets::parallel(&index, workers, &|_| {})?;
    let scan = t.elapsed().as_secs_f64() * 1000.;
    sets.save(temp.path(), &out, digest, &|_| {})?;
    eprintln!(
        "THREADS {n} {workers} {scan:.2} {:.2}",
        t.elapsed().as_secs_f64() * 1000.
    );
    crate::paging_check::mem();
    for ext in ["ranks", "loc"] {
        let hash = |path: PathBuf| -> io::Result<_> {
            let mut h = blake3::Hasher::new();
            h.update_reader(std::fs::File::open(path)?)?;
            Ok(h.finalize())
        };
        if hash(out.with_extension(ext))? != hash(path.with_extension(ext))? {
            return Err(invalid());
        }
    }
    eprintln!("IDENTICAL");
    Ok(())
}
