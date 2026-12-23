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
    let mut temp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Missing directory")?)
        .map_err(|e| e.to_string())?;
    temp.write_all(data)
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    temp.persist(path).map_err(|e| e.to_string())?;
    Ok(())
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
#[derive(Serialize, Deserialize)]
pub struct Record {
    pub version: u32,
    pub map: String,
    pub best: u64,
    pub last: u64,
    pub frames: Vec<Frame>,
}
pub struct Library {
    pub linked: Option<super::lazer::Store>,
    pub maps: Vec<MapInfo>,
    pub covers: Vec<Option<PathBuf>>,
    pub files: Vec<PathBuf>,
    pub ids: Vec<String>,
    pub dir: PathBuf,
}
impl Library {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            linked: None,
            maps: vec![],
            covers: vec![],
            files: vec![],
            ids: vec![],
            dir,
        }
    }
    pub(super) fn path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("v2-{id}.json"))
    }
    pub fn has(&self, i: usize) -> bool {
        self.ids.get(i).is_some_and(|id| self.path(id).is_file())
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
        let file = fs::File::open(self.path(id)).map_err(|e| e.to_string())?;
        if file.metadata().map_err(|e| e.to_string())?.len() > 96_000_000 {
            return Err("Replay too large".into());
        }
        let r: Record =
            serde_json::from_reader(std::io::BufReader::new(file)).map_err(|e| e.to_string())?;
        if r.map != id
            || r.version != 2
            || r.frames.is_empty()
            || r.frames.windows(2).any(|p| p[0].ms > p[1].ms)
            || r.frames
                .iter()
                .any(|f| f.ms < 0. || f.ms > duration_ms + 5000.)
        {
            return Err("Incompatible replay".into());
        }
        Ok(r)
    }
    pub fn save(&mut self, i: usize, score: u64, frames: Vec<Frame>) -> Result<(), String> {
        let best = self.maps[i].best.max(score);
        let r = Record {
            best,
            last: score,
            map: self.ids[i].clone(),
            version: 2,
            frames,
        };
        let bytes = serde_json::to_vec(&r).map_err(|e| e.to_string())?;
        if bytes.len() > 96_000_000 {
            return Err("Replay too large to save".into());
        }
        atomic(&self.path(&r.map), &bytes)?;
        self.maps[i].best = best;
        Ok(())
    }
}
