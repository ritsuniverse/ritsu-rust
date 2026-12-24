//! Disposable per-profile cache for the derived part of a Song Select row.
//! Never reuse a path, favourite, skin, score or title from disk here.
use crate::difficulty::cache::{decode, encode};
use ritsu_contracts::{profiles::Ruleset, MapInfo};
use std::{
    collections::HashMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::Mutex,
};

const SIZE: usize = 152;
const LIMIT: usize = 65536;
type Key = [u8; 32];
// Serialise clear and publish. An in-flight scan cannot undo a manual clear.
static GENERATION: Mutex<u64> = Mutex::new(0);

fn path(dir: &Path, mode: Ruleset) -> PathBuf {
    dir.join(format!("mode-ratings-v1-{mode:?}.rdc"))
}
pub(super) fn clear(dir: &Path) -> Result<(), String> {
    let mut epoch = GENERATION.lock().map_err(|_| "Cache unavailable")?;
    *epoch = epoch.wrapping_add(1);
    for mode in [Ruleset::Taiko, Ruleset::Catch, Ruleset::Mania] {
        if let Err(e) = fs::remove_file(path(dir, mode)) {
            if e.kind() != std::io::ErrorKind::NotFound {
                return Err(e.to_string());
            }
        }
    }
    Ok(())
}

pub(super) struct Cache {
    file: PathBuf,
    epoch: u64,
    mode: Ruleset,
    mods: u32,
    rate: f64,
    data: Vec<u8>,
    lookup: HashMap<Key, usize>,
    dirty: bool,
    next: usize,
}
impl Cache {
    pub(super) fn open(dir: &Path, mode: Ruleset, mods: u32, rate: f64) -> Self {
        let file = path(dir, mode);
        let epoch = *GENERATION.lock().unwrap_or_else(|e| e.into_inner());
        let mut data = Vec::new();
        if !file.is_symlink() {
            if let Ok(f) = fs::File::open(&file) {
                let _ = f.take((SIZE * LIMIT) as u64).read_to_end(&mut data);
            }
        }
        data.truncate(data.len() / SIZE * SIZE);
        let lookup = data
            .as_chunks::<SIZE>()
            .0
            .iter()
            .enumerate()
            .map(|(i, b)| (b[..32].try_into().unwrap(), i))
            .collect();
        Self {
            file,
            mode,
            mods,
            rate,
            epoch,
            data,
            lookup,
            dirty: false,
            next: 0,
        }
    }
    fn key(&self, hash: blake3::Hash, converted: bool) -> Key {
        let mut h = blake3::Hasher::new();
        h.update(b"ritsu-mode-20261109-v1");
        h.update(&[self.mode as u8, converted as u8]);
        h.update(&self.mods.to_le_bytes());
        if self.rate != ritsu_contracts::mods::native_rate(self.mods) {
            h.update(&self.rate.to_le_bytes());
        }
        h.update(hash.as_bytes());
        *h.finalize().as_bytes()
    }
    pub(super) fn apply(
        &mut self,
        hash: blake3::Hash,
        converted: bool,
        map: &mut MapInfo,
        calculate: impl FnOnce(&mut MapInfo) -> Option<()>,
    ) -> Option<()> {
        let key = self.key(hash, converted);
        if let Some(&i) = self.lookup.get(&key) {
            let b = &self.data[i * SIZE..(i + 1) * SIZE];
            if blake3::hash(&b[..144]).as_bytes()[..8] == b[144..] {
                if let Some((_, d)) = decode(&b[..128]) {
                    map.difficulty = Some(d);
                    map.duration_ms = f64::from_le_bytes(b[128..136].try_into().unwrap());
                    map.count = u32::from_le_bytes(b[136..140].try_into().unwrap()) as usize;
                    map.catalogue.keys = (b[140] != 0).then_some(b[140]);
                    map.catalogue.converted = converted;
                    return Some(());
                }
            }
        }
        calculate(map)?;
        let mut b = [0; SIZE];
        b[..128].copy_from_slice(&encode(key, map.difficulty?));
        b[128..136].copy_from_slice(&map.duration_ms.to_le_bytes());
        b[136..140].copy_from_slice(&(map.count as u32).to_le_bytes());
        b[140] = map.catalogue.keys.unwrap_or_default();
        let sum = blake3::hash(&b[..144]);
        b[144..].copy_from_slice(&sum.as_bytes()[..8]);
        let i = if let Some(&i) = self.lookup.get(&key) {
            i
        } else if self.data.len() < SIZE * LIMIT {
            let i = self.data.len() / SIZE;
            self.data.resize((i + 1) * SIZE, 0);
            i
        } else {
            let i = self.next;
            self.next = (i + 1) % LIMIT;
            self.lookup.remove(&self.data[i * SIZE..i * SIZE + 32]);
            i
        };
        self.data[i * SIZE..(i + 1) * SIZE].copy_from_slice(&b);
        self.lookup.insert(key, i);
        self.dirty = true;
        Some(())
    }
    pub(super) fn save(self) {
        if !self.dirty {
            return;
        }
        if let Ok(epoch) = GENERATION.lock() {
            if *epoch == self.epoch && !self.file.is_symlink() {
                let _ = crate::library::atomic(&self.file, &self.data);
            }
        }
    }
}
