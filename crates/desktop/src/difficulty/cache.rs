//! Disposable local index. No profile statistics or paths in the records.
//! Version the namespace whenever rosu-pp or the derivation changes.
use super::{Difficulty, PlayConfig};
use std::{
    collections::HashMap,
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};

const SIZE: usize = 128;
const LIMIT: usize = 4096;
type Key = [u8; 32];
struct Shard {
    entries: HashMap<Key, Difficulty>,
    writer: Option<fs::File>,
    size: usize,
}
pub(super) struct Cache {
    pub(super) root: PathBuf,
    retired: std::sync::atomic::AtomicBool,
    shards: [Mutex<Option<Shard>>; 64],
}
pub(crate) fn encode(key: Key, d: Difficulty) -> [u8; SIZE] {
    let mut bytes = [0; SIZE];
    bytes[..32].copy_from_slice(&key);
    for (out, v) in bytes[32..104].as_chunks_mut::<8>().0.iter_mut().zip([
        d.stars,
        d.max_pp.unwrap_or(-1.),
        d.clock_rate,
        d.cs,
        d.ar,
        d.od,
        d.hp,
        d.bpm,
        d.preview_ms,
    ]) {
        out.copy_from_slice(&v.to_le_bytes());
    }
    for (out, v) in bytes[104..120].as_chunks_mut::<4>().0.iter_mut().zip([
        d.max_combo,
        d.circles as u32,
        d.sliders as u32,
        d.spinners as u32,
    ]) {
        out.copy_from_slice(&v.to_le_bytes());
    }
    let sum = blake3::hash(&bytes[..120]);
    bytes[120..].copy_from_slice(&sum.as_bytes()[..8]);
    bytes
}
pub(crate) fn decode(bytes: &[u8]) -> Option<(Key, Difficulty)> {
    if bytes.len() != SIZE || blake3::hash(&bytes[..120]).as_bytes()[..8] != bytes[120..] {
        return None;
    }
    let mut numbers = bytes[32..104]
        .as_chunks::<8>()
        .0
        .iter()
        .map(|p| f64::from_le_bytes(*p));
    let [stars, pp, clock_rate, cs, ar, od, hp, bpm, preview_ms] =
        std::array::from_fn(|_| numbers.next().unwrap());
    if ![stars, pp, clock_rate, cs, ar, od, hp, bpm, preview_ms]
        .iter()
        .all(|v| v.is_finite())
        || clock_rate <= 0.
    {
        return None;
    }
    let mut counts = bytes[104..120]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| u32::from_le_bytes(*p));
    let [max_combo, circles, sliders, spinners] = std::array::from_fn(|_| counts.next().unwrap());
    Some((
        bytes[..32].try_into().ok()?,
        Difficulty {
            stars,
            max_pp: (pp >= 0.).then_some(pp),
            clock_rate,
            cs,
            ar,
            od,
            hp,
            bpm,
            preview_ms,
            max_combo,
            circles: circles as usize,
            sliders: sliders as usize,
            spinners: spinners as usize,
        },
    ))
}
fn read(path: &Path) -> Shard {
    let mut buf = Vec::new();
    if let Ok(file) = fs::File::open(path) {
        let _ = file.take((LIMIT * SIZE) as u64).read_to_end(&mut buf);
    }
    Shard {
        entries: buf
            .as_chunks::<SIZE>()
            .0
            .iter()
            .filter_map(|row| decode(row))
            .collect(),
        writer: None,
        size: buf.len(),
    }
}
impl Cache {
    pub(super) fn new(dir: &Path) -> Self {
        Self {
            retired: Default::default(),
            root: dir.join("ratings-ritsu-20261109-v1"),
            shards: std::array::from_fn(|_| Mutex::new(None)),
        }
    }
    pub(super) fn key(hash: blake3::Hash, config: &PlayConfig) -> Key {
        let mut h = blake3::Hasher::new();
        h.update(hash.as_bytes());
        // NC has the DT bit plus an audio-only flag. Preserve non-default settings.
        use ritsu_contracts::mods::{DT, NC};
        let mut canonical;
        let config = if config.mods & NC == NC && config.parameters.is_empty() {
            canonical = config.clone();
            canonical.mods &= !(NC ^ DT);
            &canonical
        } else {
            config
        };
        h.update(&serde_json::to_vec(config).expect("serializable play config"));
        *h.finalize().as_bytes()
    }
    // Stop late replies from repopulating files after a manual reset.
    pub(super) fn clear(&self) -> std::io::Result<()> {
        self.retired
            .store(true, std::sync::atomic::Ordering::Release);
        if self.root.is_symlink() {
            return Err(std::io::Error::other("linked cache directory"));
        }
        for (i, shard) in self.shards.iter().enumerate() {
            let mut slot = shard
                .lock()
                .map_err(|_| std::io::Error::other("cache lock"))?;
            *slot = None;
            let path = self.root.join(format!("{i:02}.rdc"));
            if let Err(e) = fs::remove_file(path) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    return Err(e);
                }
            }
        }
        Ok(())
    }
    pub(super) fn get(&self, key: Key) -> Option<Difficulty> {
        let i = usize::from(key[0] % 64);
        let mut lock = self.shards[i].lock().ok()?;
        lock.get_or_insert_with(|| read(&self.root.join(format!("{i:02}.rdc"))))
            .entries
            .get(&key)
            .copied()
    }
    pub(super) fn put(&self, key: Key, value: Difficulty) {
        let i = usize::from(key[0] % 64);
        let Ok(mut lock) = self.shards[i].lock() else {
            return;
        };
        if self.retired.load(std::sync::atomic::Ordering::Acquire) {
            return;
        }
        let path = self.root.join(format!("{i:02}.rdc"));
        let Shard {
            entries,
            writer,
            size,
        } = lock.get_or_insert_with(|| read(&path));
        if entries.contains_key(&key) {
            return;
        }
        let record = encode(key, value);
        if *size % SIZE != 0 {
            // Repair the incomplete last record without replacing an open file on Windows.
            *writer = None;
            let Ok(file) = OpenOptions::new().write(true).open(&path) else {
                return;
            };
            if file.try_lock().is_err() || file.metadata().map_or(true, |m| m.len() != *size as u64)
            {
                return;
            }
            let aligned = *size / SIZE * SIZE;
            if file.set_len(aligned as u64).is_err() {
                return;
            }
            *size = aligned;
        }
        if *size >= LIMIT * SIZE {
            *writer = None;
            if crate::library::atomic(&path, &record).is_err() {
                return;
            }
            *size = SIZE;
            entries.clear();
        } else {
            if writer.is_none() {
                if fs::create_dir_all(&self.root).is_err() {
                    return;
                }
                *writer = OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&path)
                    .ok();
            }
            let Some(file) = writer else { return };
            if file.write_all(&record).is_err() {
                *writer = None;
                *size = path.metadata().map_or(0, |m| m.len() as usize);
                return;
            }
            *size += SIZE;
        }
        entries.insert(key, value);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restart_isolation_corruption_and_truncated_tail() {
        let dir = tempfile::tempdir().unwrap();
        let db = Cache::new(dir.path());
        let hash = blake3::hash(b"map");
        let key = Cache::key(hash, &PlayConfig::standard(0));
        let d = Difficulty {
            clock_rate: 1.,
            max_pp: Some(12.345),
            stars: 4.56,
            max_combo: 123,
            ..Default::default()
        };
        db.put(key, d);
        let path = db.root.join(format!("{:02}.rdc", key[0] % 64));
        let mut bytes = fs::read(&path).unwrap();
        assert_eq!(Cache::new(dir.path()).get(key), Some(d));
        assert_eq!(db.get(Cache::key(hash, &PlayConfig::standard(8))), None);
        assert_eq!(
            db.get(Cache::key(blake3::hash(b"edit"), &PlayConfig::standard(0))),
            None
        );
        bytes[38] ^= 1;
        bytes.push(5);
        fs::write(&path, bytes).unwrap();
        let next = Cache::new(dir.path());
        assert_eq!(next.get(key), None);
        next.put(key, d);
        assert_eq!(Cache::new(dir.path()).get(key), Some(d));
    }
}
