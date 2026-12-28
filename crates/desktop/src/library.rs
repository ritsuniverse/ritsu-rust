use ritsu_contracts::profiles::PlayConfig;
use ritsu_core::*;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

mod selection;
pub use selection::MediaStamp;

pub fn atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    stage_file(path, data)?
        .persist(path)
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub(super) fn stage_file(path: &Path, data: &[u8]) -> Result<tempfile::NamedTempFile, String> {
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Missing directory")?)
        .map_err(|e| e.to_string())?;
    temp.write_all(data)
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    Ok(temp)
}
pub fn demo(dir: &Path) -> Result<PathBuf, String> {
    let folder = dir.join("demo-v1");
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let path = folder.join("pulse.osu");
    if !path.exists() {
        atomic(&path, include_bytes!("../../../fixtures/pulse.osu"))?
    }
    for (name, bytes) in [
        (
            "warmup.osu",
            include_bytes!("../../../fixtures/warmup.osu").as_slice(),
        ),
        (
            "turns.osu",
            include_bytes!("../../../fixtures/turns.osu").as_slice(),
        ),
    ] {
        let file = folder.join(name);
        if !file.exists() {
            atomic(&file, bytes)?
        }
    }
    let music = folder.join("pulse.wav");
    if !music.exists() {
        const RATE: u32 = 44100;
        let size = 15 * RATE * 2;
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((size + 36).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend([1, 0, 1, 0]);
        wav.extend(RATE.to_le_bytes());
        wav.extend((2 * RATE).to_le_bytes());
        wav.extend([2, 0, 16, 0]);
        wav.extend(b"data");
        wav.extend(size.to_le_bytes());
        for i in 0..size / 2 {
            let t = i as f32 / RATE as f32;
            let beat = (t * 2.) as usize;
            let x = t % 0.5;
            let note = [220., 329.63, 440., 493.88, 392., 329.63, 293.66, 246.94][beat % 8];
            let phase = std::f32::consts::TAU * x;
            let value = (phase * (52. + 60. * (-30. * x).exp())).sin() * (-14. * x).exp() * 0.5
                + ((phase * note).sin() + 0.35 * (phase * note * 2.).sin())
                    * (-9. * x).exp()
                    * 0.28;
            wav.extend(((value * 27000.) as i16).to_le_bytes());
        }
        atomic(&music, &wav)?;
    }
    Ok(folder)
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub version: u32,
    pub map: String,
    pub best: u64,
    pub last: u64,
    // Only v2 used top-level bits. The oldest v2 files predate mods.
    #[serde(
        default,
        deserialize_with = "legacy_mods",
        skip_serializing_if = "Option::is_none"
    )]
    pub mods: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config: Option<PlayConfig>,
    pub frames: Vec<Frame>,
}
// A missing v2 field predates mods. An explicit null is corrupt.
fn legacy_mods<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u32>, D::Error> {
    u32::deserialize(d).map(Some)
}
impl Record {
    pub(super) fn config(&self) -> Result<PlayConfig, String> {
        let config = match (self.version, &self.config, self.mods) {
            (2, None, mods) => PlayConfig::standard(mods.unwrap_or_default()),
            (3, Some(config), None) => config.clone(),
            _ => return Err("Missing or incompatible replay configuration".into()),
        };
        config.validate()?;
        Ok(config)
    }

    pub(super) fn validate(&self, id: &str, duration_ms: f64) -> Result<(), String> {
        self.config()?;
        if self.map != id
            || self.frames.is_empty()
            || self.frames.windows(2).any(|p| p[0].ms > p[1].ms)
            || self
                .frames
                .iter()
                .any(|f| !(0. ..=duration_ms + 5000.).contains(&f.ms))
        {
            return Err("Incompatible replay".into());
        }
        Ok(())
    }

    pub(super) fn load_chart(map: &Path, replay: &Path) -> Result<(Chart, Self), String> {
        let record = Self::open(replay, None)?;
        let chart = Chart::load_with_config(map, Some((PathBuf::new(), None)), &record.config()?)?;
        record.validate(&chart.id, chart.info.duration_ms)?;
        Ok((chart, record))
    }

    fn open(path: &Path, key: Option<&str>) -> Result<Self, String> {
        use std::io::Read;
        let file = fs::File::open(path).map_err(|e| e.to_string())?;
        if file.metadata().map_err(|e| e.to_string())?.len() > 96_000_000 {
            return Err("Replay too large".into());
        }
        if let Some(key) = key {
            let mut bytes = Vec::new();
            file.take(96_000_001)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if blake3::hash(&bytes).to_hex().as_str() != key {
                return Err("Replay data changed".into());
            }
            serde_json::from_slice(&bytes)
        } else {
            serde_json::from_reader(std::io::BufReader::new(file.take(96_000_001)))
        }
        .map_err(|e| e.to_string())
    }
}
pub struct Library {
    pub(crate) pager: Option<Box<crate::lazer::catalogue_cache::order::Pager>>,
    pub linked: Option<super::lazer::Store>,
    pub maps: Vec<MapInfo>,
    pub covers: Vec<Option<PathBuf>>,
    pub files: Vec<PathBuf>,
    pub ids: Vec<String>,
    pub dir: PathBuf,
    /// The difficulties of the other folders, by file.
    pub(crate) others: std::sync::Arc<std::collections::HashMap<PathBuf, crate::sources::Extra>>,
    /// Those folders were read into it.
    pub(crate) merged: bool,
}
impl Library {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            pager: None,
            linked: None,
            maps: vec![],
            covers: vec![],
            files: vec![],
            ids: vec![],
            dir,
            others: Default::default(),
            merged: false,
        }
    }
    pub(super) fn path(&self, id: &str) -> PathBuf {
        let current = self.dir.join(format!("v3-{id}.json"));
        if current.exists() {
            current
        } else {
            self.dir.join(format!("v2-{id}.json"))
        }
    }
    pub fn played_at(&self, id: &str) -> Option<std::time::SystemTime> {
        fs::metadata(self.path(id)).ok()?.modified().ok()
    }
    pub fn has(&self, i: usize) -> bool {
        self.ids.get(i).is_some_and(|id| self.path(id).is_file())
    }
    /// Keep a playable standard selection when the chosen Songs folder contains
    /// only native charts. The mode browsers use the user's original path.
    pub fn scan_folder(&mut self, root: &Path) -> Result<Option<String>, String> {
        match self.scan(root) {
            Err(error) => {
                if crate::native_maps::ids(root)?.is_empty() {
                    return Err(error);
                }
                self.scan(&demo(&self.dir)?)
            }
            result => result,
        }
    }

    pub fn scan(&mut self, root: &Path) -> Result<Option<String>, String> {
        let mut next = Self::new(self.dir.clone());
        let mut failed = 0;
        let mut error = String::new();
        // Pin the chosen base so a replaced parent or file cannot redirect a later retry.
        let root = root.canonicalize().map_err(|e| e.to_string())?;
        for e in WalkDir::new(&root)
            .max_depth(5)
            .sort_by_file_name()
            .into_iter()
            .filter_map(Result::ok)
        {
            let p = e.path();
            if !e.file_type().is_file()
                || !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("osu"))
            {
                continue;
            }
            match Chart::load(p) {
                Ok(mut c) => {
                    if let Ok(r) = self.read(&c) {
                        c.info.best = r.best
                    }
                    next.files.push(p.to_owned());
                    c.info.catalogue.thumbnail = c.background.clone();
                    c.info.catalogue.last_played = next.played_at(&c.id);
                    next.ids.push(c.id);
                    next.covers.push(c.background);
                    next.maps.push(c.info)
                }
                Err(e) => {
                    failed += 1;
                    error = e
                }
            }
        }
        if next.files.is_empty() {
            return Err(format!("No playable standard maps. {error}"));
        }
        *self = next;
        Ok((failed > 0).then(|| format!("Skipped {failed} difficulties. {error}")))
    }
    pub fn read(&self, c: &Chart) -> Result<Record, String> {
        self.read_id(&c.id, c.info.duration_ms)
    }
    pub fn read_id(&self, id: &str, duration_ms: f64) -> Result<Record, String> {
        self.read_replay(id, duration_ms, None)
    }
    pub(super) fn attempt(&self, key: &str) -> Result<PathBuf, String> {
        if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("Invalid replay ID".into());
        }
        Ok(self.dir.join(format!("attempt-{key}.json")))
    }
    pub(super) fn read_replay(
        &self,
        id: &str,
        duration_ms: f64,
        key: Option<&str>,
    ) -> Result<Record, String> {
        let path = match key {
            Some(key) => self.attempt(key)?,
            None => self.path(id),
        };
        let r = Record::open(&path, key)?;
        r.validate(id, duration_ms)?;
        Ok(r)
    }
    pub fn save(&mut self, i: usize, score: u64, frames: Vec<Frame>) -> Result<(), String> {
        self.save_play(i, score, frames, PlayConfig::standard(0), false)
            .map(|_| ())
    }
    pub(super) fn save_play(
        &mut self,
        i: usize,
        score: u64,
        frames: Vec<Frame>,
        config: PlayConfig,
        archive: bool,
    ) -> Result<Option<String>, String> {
        let best = self.maps[i].best.max(score);
        let r = Record {
            best,
            last: score,
            mods: None,
            config: Some(config),
            map: self.ids[i].clone(),
            version: 3,
            frames,
        };
        r.validate(&r.map, f64::MAX)?;
        let bytes = serde_json::to_vec(&r).map_err(|e| e.to_string())?;
        if bytes.len() > 96_000_000 {
            return Err("Replay too large to save".into());
        }
        let key = if archive {
            let hash = blake3::hash(&bytes).to_hex().to_string();
            atomic(&self.attempt(&hash)?, &bytes)?;
            Some(hash)
        } else {
            None
        };
        atomic(&self.dir.join(format!("v3-{}.json", r.map)), &bytes)?;
        self.maps[i].catalogue.last_played = Some(std::time::SystemTime::now());
        self.maps[i].best = best;
        Ok(key)
    }
}
