//! Mania plays live under the active profile and exact source difficulty.
//! Store full input masks and binary f64 times, including simultaneous transitions.
use crate::osr;
use ritsu_core::mania::{validate_mods, Engine, MAX_KEYS};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
type Result<T> = std::result::Result<T, String>;
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Score {
    pub id: String,
    pub md5: String,
    pub mods: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate: Option<f64>,
    pub keys: u8,
    pub time: u64,
    pub score: u32,
    pub perfect: u32,
    pub great: u32,
    pub good: u32,
    pub ok: u32,
    pub meh: u32,
    pub miss: u32,
    pub combo: u32,
    pub acc: f64,
    pub pp: Option<f64>,
    pub failed: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike(pub f64, pub u32);
pub struct Replay {
    pub rate: f64,
    pub mods: u32,
    pub keys: u8,
    pub events: Vec<Strike>,
}
const MAX: usize = 2_000_000;
const RECORD: usize = 12;
fn directory(profile: &Path, id: &str, create: bool) -> Result<PathBuf> {
    if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid difficulty ID".into());
    }
    let mut dir = profile.to_owned();
    for part in ["mania-v1", id] {
        dir.push(part);
        if create && !dir.exists() {
            fs::create_dir(&dir).map_err(err)?;
        }
        if dir.exists() {
            crate::preferences::check_directory(&dir)?;
        }
    }
    Ok(dir)
}
impl Score {
    pub fn clock_rate(&self) -> f64 {
        self.rate
            .unwrap_or_else(|| ritsu_contracts::mods::native_rate(self.mods))
    }

    pub fn grade(&self) -> &'static str {
        use ritsu_contracts::profiles::{mode_grade, Ruleset};
        let grade = mode_grade(Ruleset::Mania, self.acc, self.miss, self.failed);
        // ManiaScoreProcessor promotes an all-Great / Perfect S to SS.
        if grade == "S" && [self.good, self.ok, self.meh, self.miss] == [0; 4] {
            "SS"
        } else {
            grade
        }
    }

    pub fn from_engine(e: &Engine, id: String, md5: String, mods: u32, keys: u8) -> Self {
        Self {
            id,
            md5,
            mods,
            rate: (e.rate != ritsu_contracts::mods::native_rate(mods)).then_some(e.rate),
            keys,
            time: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            score: e.score(),
            perfect: e.perfect,
            great: e.great,
            good: e.good,
            ok: e.ok,
            meh: e.meh,
            miss: e.miss,
            combo: e.max_combo(),
            acc: e.accuracy(),
            pp: if e.failed() {
                None
            } else {
                e.pp().filter(|v| v.is_finite())
            },
            failed: e.failed(),
        }
    }
    fn validate(&self, events: &[Strike]) -> Result<()> {
        validate_mods(self.mods)?;
        if self.md5.len() != 32 || !self.md5.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("Invalid beatmap MD5".into());
        }
        validate(events, self.keys)
    }
    pub fn save(&self, profile: &Path, events: &[Strike]) -> Result<PathBuf> {
        self.validate(events)?;
        ritsu_contracts::mods::validate_native_rate(self.mods, self.clock_rate())?;
        let dir = directory(profile, &self.id, true)?;
        let mut file = tempfile::NamedTempFile::new_in(&dir).map_err(err)?;
        let json = serde_json::to_vec(self).map_err(err)?;
        file.write_all(&(json.len() as u32).to_le_bytes())
            .map_err(err)?;
        file.write_all(&json).map_err(err)?;
        let mut enc = zstd::stream::Encoder::new(&mut file, 1).map_err(err)?;
        for &Strike(ms, mask) in events {
            enc.write_all(&ms.to_le_bytes()).map_err(err)?;
            enc.write_all(&mask.to_le_bytes()).map_err(err)?;
        }
        enc.finish().map_err(err)?;
        file.as_file().sync_all().map_err(err)?;
        let path = dir.join(format!(
            "{}-{}.rmn",
            self.time,
            file.path().file_name().unwrap().to_string_lossy()
        ));
        file.persist_noclobber(&path).map_err(err)?;
        Ok(path)
    }
    pub fn export(&self, events: &[Strike]) -> Result<Vec<u8>> {
        self.validate(events)?;
        osr::mania::encode(self, events)
    }
}
fn header(path: &Path, id: &str) -> Result<(Score, fs::File)> {
    if !path.symlink_metadata().map_err(err)?.is_file() {
        return Err("Invalid score path".into());
    }
    let mut f = fs::File::open(path).map_err(err)?;
    let mut n = [0; 4];
    f.read_exact(&mut n).map_err(err)?;
    let len = u32::from_le_bytes(n) as usize;
    if len > 4096 {
        return Err("Invalid Mania score header".into());
    }
    let mut buf = vec![0; len];
    f.read_exact(&mut buf).map_err(err)?;
    let s: Score = serde_json::from_slice(&buf).map_err(err)?;
    if s.id != id {
        return Err("Replay belongs to another difficulty".into());
    }
    s.validate(&[])?;
    ritsu_contracts::mods::validate_native_rate(s.mods, s.clock_rate())?;
    Ok((s, f))
}
pub fn list(profile: &Path, id: &str) -> Result<Vec<(Score, PathBuf)>> {
    let dir = directory(profile, id, false)?;
    if !dir.exists() {
        return Ok(vec![]);
    }
    let mut rows = vec![];
    for ent in fs::read_dir(dir).map_err(err)? {
        let path = ent.map_err(err)?.path();
        if path.extension().is_some_and(|e| e == "rmn") {
            if let Ok((s, _)) = header(&path, id) {
                rows.push((s, path));
            }
        }
    }
    rows.sort_by_key(|(s, _)| (s.failed, std::cmp::Reverse((s.score, s.time))));
    Ok(rows)
}
fn validate(events: &[Strike], keys: u8) -> Result<()> {
    if !(1..=MAX_KEYS).contains(&keys) || events.len() > MAX {
        return Err("Invalid Mania replay layout or size".into());
    }
    let mut last = -86_400_000.;
    for &Strike(t, mask) in events {
        if mask >> keys != 0 || !(last..=86_400_000.).contains(&t) {
            return Err("Invalid Mania replay event".into());
        }
        last = t;
    }
    Ok(())
}
pub fn read(path: &Path, id: &str) -> Result<Replay> {
    let (s, f) = header(path, id)?;
    let mut dec = zstd::stream::Decoder::new(f).map_err(err)?;
    dec.window_log_max(24).map_err(err)?;
    let mut raw = Vec::new();
    dec.take((RECORD * MAX + 1) as u64)
        .read_to_end(&mut raw)
        .map_err(err)?;
    let (chunks, remainder) = raw.as_chunks::<RECORD>();
    if !remainder.is_empty() {
        return Err("Invalid Mania recording".into());
    }
    let events: Vec<_> = chunks
        .iter()
        .map(|p| {
            Strike(
                f64::from_le_bytes(p[..8].try_into().unwrap()),
                u32::from_le_bytes(p[8..].try_into().unwrap()),
            )
        })
        .collect();
    validate(&events, s.keys)?;
    Ok(Replay {
        mods: s.mods,
        rate: s.clock_rate(),
        keys: s.keys,
        events,
    })
}
pub fn map_md5(data: &[u8]) -> Result<String> {
    if data.first() != Some(&3) {
        return Err("Expected an osu!mania replay".into());
    }
    crate::replay_codec::beatmap_md5(data).map_err(|e| format!("Invalid Mania replay: {e:?}"))
}
pub fn import(path: &Path, md5: &str, bytes: &[u8]) -> Result<Replay> {
    let mut raw = osr::read_raw(path)?;
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("orr"))
    {
        raw = osr::unpack(&raw)?;
    }
    if !map_md5(&raw)?.eq_ignore_ascii_case(md5) {
        return Err("Select the replay’s original difficulty first".into());
    }
    let (config, events) = osr::mania::decode(&raw)?;
    let mods = config.mods;
    let rate = osr::native::rate(&config);
    let keys = Engine::with_rate(bytes, mods, rate)?.keys();
    validate(&events, keys)?;
    Ok(Replay {
        mods,
        rate,
        keys,
        events,
    })
}
