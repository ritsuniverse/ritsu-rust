//! Seek by rebuilding all judgments and held keys up to the requested audio time.
use crate::mania_scores::{Replay, Strike};
use ritsu_core::mania::Engine;

pub(super) fn seek(bytes: &[u8], replay: &Replay, ms: f64) -> Result<(Engine, usize), String> {
    let mut engine = Engine::with_rate(bytes, replay.mods, replay.rate)?;
    if engine.keys() != replay.keys || !ms.is_finite() {
        return Err("Invalid Mania replay layout or position".into());
    }
    let mut cursor = 0;
    advance(&mut engine, &replay.events, &mut cursor, ms);
    Ok((engine, cursor))
}
pub(super) fn advance(engine: &mut Engine, events: &[Strike], cursor: &mut usize, ms: f64) {
    while let Some(&Strike(time, mask)) = events.get(*cursor) {
        if time > ms {
            break;
        }
        engine.input(time, mask);
        *cursor += 1;
    }
    engine.advance(ms);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mania_scores::{self as scores, Score};
    const MAP: &[u8] = b"osu file format v14
[General]
Mode: 3
[Difficulty]
CircleSize:4
OverallDifficulty:5
HPDrainRate:5
[TimingPoints]
0,500,4,1,0,100,1,0
[HitObjects]
64,192,1000,128,0,2000:0:0:0:0:
448,192,1000,1,0,0:0:0:0:
192,192,1500,1,0,0:0:0:0:
320,192,2500,1,0,0:0:0:0:
";
    fn score(bytes: &[u8], r: &Replay) -> Score {
        let (e, _) = seek(bytes, r, 86_400_000.).unwrap();
        Score::from_engine(
            &e,
            blake3::hash(bytes).to_hex().to_string(),
            format!("{:x}", md5::compute(bytes)),
            r.mods,
            r.keys,
        )
    }
    #[test]
    fn mania_history_transfer_and_seek() {
        let r = Replay {
            mods: 64,
            rate: 1.5,
            keys: 4,
            events: vec![
                Strike(1000.125, 9),
                Strike(1100., 1),
                Strike(1500., 3),
                Strike(1500., 1),
                Strike(2000., 0),
                Strike(2500., 4),
                Strike(2600., 0),
            ],
        };
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let s = score(MAP, &r);
        assert!(s.score > 0 && s.miss == 0);
        let file = s.save(a.path(), &r.events).unwrap();
        assert!(scores::list(b.path(), &s.id).unwrap().is_empty());
        assert!(scores::list(a.path(), &"f".repeat(64)).unwrap().is_empty());
        assert!(scores::read(&file, "different").is_err());
        let local = scores::read(&file, &s.id).unwrap();
        assert_eq!(local.events, r.events);
        assert_eq!((local.mods, local.keys), (64, 4));
        let (mut e, mut cursor) = seek(MAP, &local, 1500.).unwrap();
        assert_eq!(cursor, 4);
        advance(&mut e, &local.events, &mut cursor, 86_400_000.);
        assert_eq!((e.score(), e.miss, e.pp()), (s.score, s.miss, s.pp));
        let osr = s.export(&r.events).unwrap();
        assert!(crate::osr::decode(&osr).is_err());
        assert!(crate::osr::decode_taiko(&osr).is_err());
        for name in ["play.osr", "play.orr"] {
            let path = crate::files::export_source(a.path().join(name), &osr, false).unwrap();
            assert!(scores::import(&path, "different", MAP).is_err());
            let transfer = scores::import(&path, &s.md5, MAP).unwrap();
            assert_eq!(transfer.events[0], Strike(1000., 9));
            assert_eq!(&transfer.events[1..], &r.events[1..]);
            assert_eq!(transfer.mods, r.mods);
            assert_eq!(score(MAP, &transfer).score, s.score);
        }
        assert_eq!(scores::list(a.path(), &s.id).unwrap().len(), 1);
        assert!(!a.path().join("profile-scores-v1.json").exists());
        for events in [
            vec![Strike(f64::NAN, 0)],
            vec![Strike(0., 16)],
            vec![Strike(1., 1), Strike(0., 0)],
        ] {
            assert!(s.save(a.path(), &events).is_err());
            assert!(s.export(&events).is_err());
        }
    }
    #[test]
    fn mania_column_18_survives_transfer() {
        let events = vec![Strike(100., (1 << 17) | 5), Strike(101., 0)];
        let mut s = score(
            MAP,
            &Replay {
                mods: 1,
                rate: 1.,
                keys: 4,
                events: vec![],
            },
        );
        s.keys = 18;
        let profile = tempfile::tempdir().unwrap();
        let path = s.save(profile.path(), &events).unwrap();
        let local = scores::read(&path, &s.id).unwrap();
        assert_eq!(local.events, events);
        assert!(seek(MAP, &local, 100.).is_err());
        let osr = s.export(&events).unwrap();
        assert_eq!(crate::osr::mania::decode(&osr).unwrap().1, events);
    }
}

#[cfg(test)]
mod corpus {
    use super::*;
    use crate::mania_scores::Score;
    use std::path::PathBuf;
    fn play(engine: &Engine) -> Vec<Strike> {
        let mut changes = vec![];
        for (start, end, col) in engine.visible(86_400_000.) {
            changes.push((start, true, col));
            changes.push((if end > start { end } else { start + 1. }, false, col));
        }
        changes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut mask = 0u32;
        changes
            .into_iter()
            .map(|(ms, down, col)| {
                if down {
                    mask |= 1 << col
                } else {
                    mask &= !(1 << col)
                }
                Strike(ms, mask)
            })
            .collect()
    }
    #[test]
    #[ignore = "explicit local lazer corpus"]
    fn mania_local_corpus() {
        let root = PathBuf::from(std::env::var_os("RITSU_MANIA_ROOT").unwrap());
        let profile = tempfile::tempdir().unwrap();
        let maps = crate::mania_maps::scan(profile.path(), Some(&root), None).unwrap();
        assert!(!maps.is_empty());
        let (mut total, mut failures, mut chords, mut holds) = (0, 0, 0, 0);
        for map in &maps {
            let bytes = map.read().unwrap();
            crate::Audio::default().prepare_music(&map.audio).unwrap();
            let id = blake3::hash(&bytes).to_hex().to_string();
            let md5 = format!("{:x}", md5::compute(&bytes));
            for mods in [
                0,
                1,
                2,
                8,
                16,
                32,
                64,
                256,
                576,
                1024,
                16416,
                1 << 20,
                1 << 30,
            ] {
                let mut engine = Engine::with_mods(&bytes, mods).unwrap();
                if mods == 0 {
                    let mut groups = std::collections::BTreeMap::new();
                    for (start, end, col) in engine.visible(86_400_000.) {
                        if end > start {
                            holds += 1;
                        }
                        *groups.entry(start.to_bits()).or_insert(0_u32) |= 1 << col;
                    }
                    chords += groups.values().filter(|mask| mask.count_ones() > 1).count();
                }
                let events = play(&engine);
                let mut cursor = 0;
                advance(&mut engine, &events, &mut cursor, 86_400_000.);
                let score =
                    Score::from_engine(&engine, id.clone(), md5.clone(), mods, engine.keys());
                assert!(
                    score.perfect + score.great > 0,
                    "{} mods={mods} {score:?}",
                    map.title
                );
                assert!(
                    score.failed || score.pp.is_some(),
                    "{} mods={mods} {score:?}",
                    map.title
                );
                let path = score.save(profile.path(), &events).unwrap();
                let replay = crate::mania_scores::read(&path, &id).unwrap();
                assert_eq!(events, replay.events);
                let middle = events[events.len() / 2].0;
                let (mut second, mut cursor) = seek(&bytes, &replay, middle).unwrap();
                advance(&mut second, &replay.events, &mut cursor, 86_400_000.);
                let replayed =
                    Score::from_engine(&second, id.clone(), md5.clone(), mods, second.keys());
                assert_eq!(
                    (
                        score.score,
                        score.pp,
                        score.miss,
                        score.combo,
                        score.failed,
                        score.acc
                    ),
                    (
                        replayed.score,
                        replayed.pp,
                        replayed.miss,
                        replayed.combo,
                        replayed.failed,
                        replayed.acc
                    ),
                    "{} mods={mods}",
                    map.title
                );
                let counts = |s: &Score| [s.perfect, s.great, s.good, s.ok, s.meh, s.miss];
                assert_eq!(
                    counts(&score),
                    counts(&replayed),
                    "{} mods={mods}",
                    map.title
                );
                if score.failed {
                    failures += 1;
                }
                total += 1;
            }
        }
        println!("Mania maps {} audio decoded, chords {chords}, holds {holds}, deterministic runs {total}, failed plays {failures}", maps.len());
    }
}
