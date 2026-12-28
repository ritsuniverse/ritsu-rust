//! One immutable file per play, scoped by profile and source difficulty.
//! Only the small JSON header is read when listing scores. Keep exact f64
//! timestamps locally even though legacy OSR deltas are integral milliseconds.
use crate::osr;
use ritsu_core::catch::{validate_mods, Engine};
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
    pub fruits: u32,
    pub droplets: u32,
    pub miss: u32,
    pub combo: u32,
    pub acc: f64,
    pub pp: Option<f64>,
    pub failed: bool,
    pub tiny: u32,
    pub tiny_miss: u32,
    pub bananas: u32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
/// Time, action (left, right, dash or position sample), pressed, catcher X.
/// Position samples store dash state in the pressed bit.
pub struct Strike(pub f64, pub u8, pub bool, pub f64);
pub struct Replay {
    pub rate: f64,
    pub mods: u32,
    pub events: Vec<Strike>,
    imported: bool,
}
impl Replay {
    pub fn local(mods: u32, rate: f64, events: Vec<Strike>) -> Self {
        Self {
            mods,
            rate,
            events,
            imported: false,
        }
    }
    pub fn advance(&self, engine: &mut Engine, cursor: &mut usize, ms: f64) {
        while let Some(&Strike(time, key, down, x)) = self.events.get(*cursor) {
            if time > ms {
                break;
            }
            if self.imported {
                engine.replay_position(time, x);
                if down != engine.dashing() {
                    engine.input(time, 2, down);
                }
            } else if key != 3 {
                engine.input(time, key, down);
            }
            *cursor += 1;
        }
        if self.imported {
            // CatchFramedReplayInputHandler interpolates between absolute positions.
            // Always use the source endpoints, independent of display frame rate.
            let (time, x) = cursor
                .checked_sub(1)
                .map(|i| (self.events[i].0, self.events[i].3))
                .unwrap_or((0., 256.));
            let x = match self.events.get(*cursor) {
                Some(&Strike(end, _, _, next)) if end > time => {
                    x + (next - x) * ((ms - time) / (end - time)).clamp(0., 1.)
                }
                _ => x,
            };
            engine.replay_position(ms, x);
        } else {
            engine.advance(ms);
        }
    }
}
const MAX: usize = 2_000_000;
pub fn directory(profile: &Path, id: &str) -> PathBuf {
    profile.join("catch-v1").join(id)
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
            fruits: e.fruits,
            droplets: e.droplets,
            miss: e.miss,
            combo: e.max_combo(),
            acc: e.accuracy(),
            pp: if e.failed() {
                None
            } else {
                e.pp().filter(|v| v.is_finite())
            },
            failed: e.failed(),
            tiny: e.tiny,
            tiny_miss: e.tiny_miss,
            bananas: e.bananas,
        }
    }
    pub fn save(&self, profile: &Path, events: &[Strike]) -> Result<PathBuf> {
        validate(events)?;
        validate_mods(self.mods)?;
        check_id(&self.id)?;
        crate::preferences::check_directory(profile)?;
        ritsu_contracts::mods::validate_native_rate(self.mods, self.clock_rate())?;
        let dir = directory(profile, &self.id);
        for path in [profile.join("catch-v1"), dir.clone()] {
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
        for &Strike(ms, key, down, x) in events {
            enc.write_all(&ms.to_le_bytes()).map_err(err)?;
            enc.write_all(&x.to_le_bytes()).map_err(err)?;
            enc.write_all(&[key | ((down as u8) << 2)]).map_err(err)?;
        }
        enc.finish().map_err(err)?;
        file.as_file().sync_all().map_err(err)?;
        let path = dir.join(format!(
            "{}-{}.rct",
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
            pos: [256., 0.],
            keys: 0,
        }];
        let mut dash = false;
        for &Strike(ms, key, down, x) in events {
            if key >= 2 {
                dash = down;
            }
            frames.push(ritsu_core::Frame {
                ms: ms.max(0.),
                pos: [x as f32, 0.],
                keys: u8::from(dash),
            });
        }
        osr::encode_catch(&osr::Replay {
            md5: self.md5.clone(),
            player: "Local".into(),
            unix_seconds: self.time,
            config: osr::native::config(self.mods, self.clock_rate())?,
            stats: ritsu_contracts::Stats {
                n300: self.fruits,
                n100: self.droplets,
                n50: self.tiny,
                tick_misses: self.tiny_miss,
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
        return Err("Bad Catch score header".into());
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
fn check_id(id: &str) -> Result<()> {
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return Err("Invalid difficulty ID".into());
    }
    Ok(())
}
pub fn list(profile: &Path, id: &str) -> Result<Vec<(Score, PathBuf)>> {
    check_id(id)?;
    crate::preferences::check_directory(profile)?;
    crate::preferences::check_directory(&profile.join("catch-v1"))?;
    let dir = directory(profile, id);
    if !dir.exists() {
        return Ok(vec![]);
    }
    crate::preferences::check_directory(&dir)?;
    let mut rows = vec![];
    for ent in fs::read_dir(dir).map_err(err)? {
        let path = ent.map_err(err)?.path();
        if path.extension().is_some_and(|e| e == "rct") {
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
    for &Strike(t, k, _, x) in events {
        if k > 3 || !(0.0..=512.0).contains(&x) || !(last..=86_400_000.).contains(&t) {
            return Err("Invalid Catch event".into());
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
    dec.take((17 * MAX + 1) as u64)
        .read_to_end(&mut raw)
        .map_err(err)?;
    if raw.len() % 17 != 0 {
        return Err("Invalid Catch recording".into());
    }
    let events: Vec<_> = raw
        .as_chunks::<17>()
        .0
        .iter()
        .map(|p| {
            Strike(
                f64::from_le_bytes(p[..8].try_into().unwrap()),
                p[16] & !4,
                p[16] & 4 != 0,
                f64::from_le_bytes(p[8..16].try_into().unwrap()),
            )
        })
        .collect();
    validate(&events)?;
    Ok(Replay::local(s.mods, s.clock_rate(), events))
}
pub fn import(path: &Path, md5: &str) -> Result<Replay> {
    let mut raw = osr::read_raw(path)?;
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("orr"))
    {
        raw = osr::unpack(&raw)?;
    }
    let r = osr::decode_catch(&raw)?;
    if !r.md5.eq_ignore_ascii_case(md5) {
        return Err("Select the replay’s original difficulty first".into());
    }
    let events: Vec<_> = r
        .frames
        .into_iter()
        .filter(|f| f.pos[0] != -1.)
        .map(|f| Strike(f.ms, 3, f.keys == 1, f.pos[0] as f64))
        .collect();
    if events.is_empty() {
        return Err("No catcher positions".into());
    }
    validate(&events)?;
    Ok(Replay {
        mods: r.config.mods,
        rate: osr::native::rate(&r.config),
        events,
        imported: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn score() -> Score {
        Score {
            id: "difficulty".into(),
            md5: "0123456789abcdef0123456789abcdef".into(),
            mods: 1 << 30,
            rate: None,
            time: 100,
            score: 800000,
            fruits: 20,
            droplets: 3,
            tiny: 15,
            tiny_miss: 2,
            miss: 0,
            combo: 23,
            acc: 95.,
            pp: Some(12.),
            failed: false,
            bananas: 10,
        }
    }
    const EVENTS: [Strike; 4] = [
        Strike(25.125, 1, true, 256.),
        Strike(70., 2, true, 278.4375),
        Strike(100., 3, true, 308.4375),
        Strike(110., 2, false, 318.4375),
    ];
    #[test]
    fn exact_local_replay_is_scoped_by_profile_and_difficulty() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let s = score();
        let path = s.save(a.path(), &EVENTS).unwrap();
        assert_eq!(list(a.path(), &s.id).unwrap().len(), 1);
        assert!(list(b.path(), &s.id).unwrap().is_empty());
        assert!(read(&path, "other").is_err());
        assert!(list(a.path(), "../other").is_err());
        let replay = read(&path, &s.id).unwrap();
        assert_eq!(replay.events, EVENTS);
        assert!(!replay.imported);
        assert!(s.save(a.path(), &[Strike(0., 3, false, f64::NAN)]).is_err());
        assert!(s.save(a.path(), &[EVENTS[2], EVENTS[0]]).is_err());
    }
    #[test]
    fn osr_and_orr_preserve_catch_positions_dash_and_statistics() {
        let dir = tempfile::tempdir().unwrap();
        let s = score();
        let bytes = s.export(&EVENTS).unwrap();
        assert_eq!(bytes[0], 2);
        assert!(osr::decode_taiko(&bytes).is_err());
        assert!(osr::decode(&bytes).is_err());
        let r = osr::decode_catch(&bytes).unwrap();
        assert_eq!(r.stats.n300, 20);
        assert_eq!(r.stats.n100, 3);
        assert_eq!(r.stats.n50, 15);
        assert_eq!(r.stats.tick_misses, 2);
        let packed = crate::replay_codec::pack(&bytes).unwrap();
        for (name, data) in [("catch.osr", bytes), ("catch.orr", packed)] {
            let path = dir.path().join(name);
            fs::write(&path, data).unwrap();
            assert!(import(&path, "wrong").is_err());
            let replay = import(&path, &s.md5).unwrap();
            assert!(replay.imported);
            assert_eq!(replay.mods, s.mods);
            assert_eq!(
                replay.events,
                [
                    Strike(0., 3, false, 256.),
                    Strike(25., 3, false, 256.),
                    Strike(70., 3, true, 278.4375),
                    EVENTS[2],
                    Strike(110., 3, false, 318.4375)
                ]
            );
        }
        assert!(list(dir.path(), &s.id).unwrap().is_empty());
    }
}
