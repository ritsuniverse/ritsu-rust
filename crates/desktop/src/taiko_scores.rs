//! One immutable file per play, scoped by profile and source difficulty.
//! Only the small JSON header is read when listing scores. Keep exact f64
//! timestamps locally even though legacy OSR deltas are integral milliseconds.
use crate::{
    osr,
    taiko_engine::{validate_mods, Engine},
};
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
    pub time: u64,
    pub score: u32,
    pub great: u32,
    pub ok: u32,
    pub miss: u32,
    pub combo: u32,
    pub acc: f64,
    pub pp: Option<f64>,
    pub failed: bool,
    pub strong: u32,
    pub bonus: u32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strike(pub f64, pub u8, pub bool);
pub struct Replay {
    pub rate: f64,
    pub mods: u32,
    pub events: Vec<Strike>,
}
const MAX: usize = 2_000_000;
pub fn directory(profile: &Path, id: &str) -> PathBuf {
    profile.join("taiko-v1").join(id)
}
impl Score {
    pub fn clock_rate(&self) -> f64 {
        self.rate
            .unwrap_or_else(|| ritsu_contracts::mods::native_rate(self.mods))
    }

    pub fn from_engine(e: &Engine, id: String, md5: String, mods: u32) -> Self {
        Self {
            id,
            md5,
            mods,
            rate: (e.rate != ritsu_contracts::mods::native_rate(mods)).then_some(e.rate),
            time: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            score: e.score(),
            great: e.great,
            ok: e.ok,
            miss: e.miss,
            combo: e.max_combo(),
            acc: e.accuracy(),
            pp: if e.failed() {
                None
            } else {
                e.pp().filter(|v| v.is_finite())
            },
            failed: e.failed(),
            strong: e.strong_hits,
            bonus: e.bonus_hits,
        }
    }
    pub fn save(&self, profile: &Path, events: &[Strike]) -> Result<PathBuf> {
        validate(events)?;
        ritsu_contracts::mods::validate_native_rate(self.mods, self.clock_rate())?;
        let dir = directory(profile, &self.id);
        for path in [profile.join("taiko-v1"), dir.clone()] {
            if !path.exists() {
                fs::create_dir(&path).map_err(err)?;
            }
            crate::preferences::check_directory(&path)?;
        }
        let mut file = tempfile::NamedTempFile::new_in(&dir).map_err(err)?;
        let json = serde_json::to_vec(self).map_err(err)?;
        file.write_all(&(json.len() as u32).to_le_bytes())
            .map_err(err)?;
        file.write_all(&json).map_err(err)?;
        let mut enc = zstd::stream::Encoder::new(&mut file, 1).map_err(err)?;
        for &Strike(ms, key, down) in events {
            enc.write_all(&ms.to_le_bytes()).map_err(err)?;
            enc.write_all(&[key | ((down as u8) << 2)]).map_err(err)?;
        }
        enc.finish().map_err(err)?;
        file.as_file().sync_all().map_err(err)?;
        let path = dir.join(format!(
            "{}-{}.rtk",
            self.time,
            file.path().file_name().unwrap().to_string_lossy()
        ));
        file.persist_noclobber(&path).map_err(err)?;
        Ok(path)
    }
    pub fn export(&self, events: &[Strike]) -> Result<Vec<u8>> {
        validate(events)?;
        let mut frames = vec![ritsu_core::Frame {
            ms: 0.,
            pos: [0., 0.],
            keys: 0,
        }];
        let mut state = 0;
        for &Strike(ms, key, down) in events {
            let bit = [2, 1, 4, 8][key as usize];
            if down {
                state |= bit;
            } else {
                state &= !bit;
            }
            frames.push(ritsu_core::Frame {
                ms: ms.max(0.),
                pos: [0., 0.],
                keys: state,
            });
        }
        osr::encode_taiko(&osr::Replay {
            md5: self.md5.clone(),
            player: "Local".into(),
            unix_seconds: self.time,
            config: osr::native::config(self.mods, self.clock_rate())?,
            stats: ritsu_contracts::Stats {
                n300: self.great,
                n100: self.ok,
                misses: self.miss,
                max_combo: self.combo,
                score: self.score.into(),
                ..Default::default()
            },
            frames,
        })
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
        return Err("Bad Taiko score header".into());
    }
    let mut buf = vec![0; len];
    f.read_exact(&mut buf).map_err(err)?;
    let s: Score = serde_json::from_slice(&buf).map_err(err)?;
    if s.id != id {
        return Err("Replay belongs to another difficulty".into());
    }
    validate_mods(s.mods)?;
    ritsu_contracts::mods::validate_native_rate(s.mods, s.clock_rate())?;
    Ok((s, f))
}
pub fn list(profile: &Path, id: &str) -> Result<Vec<(Score, PathBuf)>> {
    let dir = directory(profile, id);
    if !dir.exists() {
        return Ok(vec![]);
    }
    crate::preferences::check_directory(&dir)?;
    let mut rows = vec![];
    for ent in fs::read_dir(dir).map_err(err)? {
        let path = ent.map_err(err)?.path();
        if path.extension().is_some_and(|e| e == "rtk") {
            if let Ok((s, _)) = header(&path, id) {
                rows.push((s, path));
            }
        }
    }
    rows.sort_by_key(|(s, _)| (s.failed, std::cmp::Reverse((s.score, s.time))));
    Ok(rows)
}
fn validate(events: &[Strike]) -> Result<()> {
    let mut last = -86_400_000.;
    if events.len() > MAX {
        return Err("Replay too large".into());
    }
    for &Strike(t, k, _) in events {
        if k > 3 || !(last..=86_400_000.).contains(&t) {
            return Err("Invalid Taiko event".into());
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
    dec.take((9 * MAX + 1) as u64)
        .read_to_end(&mut raw)
        .map_err(err)?;
    if raw.len() % 9 != 0 {
        return Err("Invalid Taiko recording".into());
    }
    let events: Vec<_> = raw
        .as_chunks::<9>()
        .0
        .iter()
        .map(|p| {
            Strike(
                f64::from_le_bytes(p[..8].try_into().unwrap()),
                p[8] & !4,
                p[8] & 4 != 0,
            )
        })
        .collect();
    validate(&events)?;
    Ok(Replay {
        mods: s.mods,
        rate: s.clock_rate(),
        events,
    })
}
pub fn import(path: &Path, md5: &str) -> Result<Replay> {
    let mut raw = osr::read_raw(path)?;
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("orr"))
    {
        raw = osr::unpack(&raw)?;
    }
    let r = osr::decode_taiko(&raw)?;
    if !r.md5.eq_ignore_ascii_case(md5) {
        return Err("Select the replay’s original difficulty first".into());
    }
    let mut prev = 0;
    let mut events = vec![];
    for frame in r.frames {
        for (k, b) in [2, 1, 4, 8].into_iter().enumerate() {
            if (frame.keys ^ prev) & b != 0 {
                if events.len() == MAX {
                    return Err("Replay too large".into());
                }
                events.push(Strike(frame.ms, k as u8, frame.keys & b != 0));
            }
        }
        prev = frame.keys;
    }
    validate(&events)?;
    Ok(Replay {
        mods: r.config.mods,
        rate: osr::native::rate(&r.config),
        events,
    })
}
