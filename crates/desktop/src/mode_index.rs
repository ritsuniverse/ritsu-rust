//! Song Select rows for one played ruleset. Standard indices remain stable.
use crate::{
    catch_maps, mania_maps,
    native_maps::{self, Entry},
    taiko_maps,
};
use ritsu_contracts::{profiles::Ruleset, Difficulty, MapInfo};
use ritsu_core::{catch, mania, taiko};
use rosu_pp::{
    catch::gameplay_items,
    mania::Mania,
    model::{control_point::TimingPoint, hit_object::HitObjectKind, mode::GameMode},
    Beatmap, GameMods,
};
use std::{
    path::{Path, PathBuf},
    time::{Duration, UNIX_EPOCH},
};

#[derive(Clone)]
pub enum Source {
    Native(Entry),
    Convert(usize),
}

pub struct Index {
    pub maps: Vec<MapInfo>,
    pub rows: Vec<Source>,
    pub ids: Vec<String>,
}

pub(super) fn build(
    mode: Ruleset,
    (mods, speed): (u32, f64),
    dir: PathBuf,
    link: Option<PathBuf>,
    folder: Option<PathBuf>,
    standard: Vec<MapInfo>,
    sources: Vec<Option<PathBuf>>,
) -> Result<Index, String> {
    ritsu_contracts::mods::validate_native_rate(mods, speed)?;
    let descriptor = match mode {
        Ruleset::Taiko => {
            taiko::validate_mods(mods)?;
            taiko_maps::MODE
        }
        Ruleset::Catch => {
            catch::validate_mods(mods)?;
            catch_maps::MODE
        }
        Ruleset::Mania => {
            mania::validate_mods(mods)?;
            mania_maps::MODE
        }
        Ruleset::Osu => return Err("Standard uses the main library".into()),
    };
    if standard.len() != sources.len() {
        return Err("Beatmap source list changed".into());
    }
    let mut cache = crate::mode_cache::Cache::open(&dir, mode, mods, speed);
    let mut ids = Vec::new();
    let mut maps = Vec::new();
    let mut rows = Vec::new();
    let mut scan_error = None;
    if mode != Ruleset::Mania || mods & crate::mode_launch::CONVERSION_MODS == 0 {
        match native_maps::scan(descriptor, &dir, link.as_deref(), folder.as_deref()) {
            Ok(entries) => {
                for item in entries {
                    let Ok(bytes) = item.read() else { continue };
                    let mut info = (*item.info).clone();
                    if cache
                        .apply(blake3::hash(&bytes), false, &mut info, |m| {
                            rate(&bytes, descriptor.game, mods, speed, false, m)
                        })
                        .is_some()
                    {
                        ids.push(item.id());
                        history(&dir, mode, &item.id(), &mut info);
                        describe(&mut info, &bytes, &item.path);
                        maps.push(info);
                        rows.push(Source::Native(item));
                    }
                }
            }
            Err(e) => scan_error = Some(e),
        }
    }
    for (i, (mut info, path)) in standard.into_iter().zip(sources).enumerate() {
        let Some(path) = path else { continue };
        if let Some(root) = &info.catalogue.media_root {
            if crate::lazer::checked(root, &path).is_none() {
                continue;
            }
        }
        let Some(bytes) = native_maps::bytes(&path) else {
            continue;
        };
        let hash = blake3::hash(&bytes);
        if cache
            .apply(hash, true, &mut info, |m| {
                rate(&bytes, descriptor.game, mods, speed, true, m)
            })
            .is_some()
        {
            let id = hash.to_hex().to_string();
            history(&dir, mode, &id, &mut info);
            describe(&mut info, &bytes, &path);
            ids.push(id);
            maps.push(info);
            rows.push(Source::Convert(i));
        }
    }
    if rows.is_empty() {
        if let Some(e) = scan_error {
            return Err(e);
        }
    }
    cache.save();
    crate::recent::apply_native(&dir, mode, &mut maps, &ids);
    Ok(Index { maps, rows, ids })
}

/// What the search and the sorts read, besides the rating.
fn describe(info: &mut MapInfo, bytes: &[u8], path: &Path) {
    info.catalogue.tags = crate::difficulty::tags(bytes);
    info.catalogue.added = path.metadata().ok().and_then(|m| m.created().ok());
}

fn history(dir: &Path, mode: Ruleset, id: &str, info: &mut MapInfo) {
    info.best = 0;
    info.catalogue.last_played = None;
    macro_rules! scores {
        ($module:ident) => {
            if let Ok(rows) = crate::$module::list(dir, id) {
                for (score, _) in rows {
                    if !score.failed {
                        info.best = info.best.max(u64::from(score.score));
                    }
                    let time = UNIX_EPOCH.checked_add(Duration::from_secs(score.time));
                    info.catalogue.last_played = info.catalogue.last_played.max(time);
                }
            }
        };
    }
    match mode {
        Ruleset::Taiko => scores!(taiko_scores),
        Ruleset::Catch => scores!(catch_scores),
        Ruleset::Mania => scores!(mania_scores),
        Ruleset::Osu => unreachable!(),
    }
}

// Use the same checked conversion, clock and local mod handling as the three gameplay engines.
pub(super) fn calculator(
    bytes: &[u8],
    mode: GameMode,
    mods: u32,
    converted: bool,
) -> Option<(Beatmap, u32, Option<u8>)> {
    let mods = if mods & 512 != 0 {
        mods | ritsu_contracts::mods::DT
    } else {
        mods
    };
    let flags = match mode {
        GameMode::Taiko => mods & !taiko::SWAP,
        GameMode::Catch => mods & !catch::MIRROR,
        _ => mods,
    };
    let map = Beatmap::from_bytes(bytes).ok()?;
    let source_mode = if converted { GameMode::Osu } else { mode };
    if map.mode != source_mode || !(1..=50_000).contains(&map.hit_objects.len()) {
        return None;
    }
    map.check_suspicion().ok()?;
    if mode == GameMode::Catch && !catch::within_reason(&map) {
        return None;
    }
    let mut map = map.convert(mode, &GameMods::from(flags)).ok()?;
    let keys = if mode == GameMode::Mania {
        if !map.is_convert && map.cs.round_ties_even() > 10. {
            map.cs = (map.cs.round_ties_even() / 2.).floor() * 2.;
        }
        let keys = map.cs.round_ties_even() as u8;
        if !(1..=mania::MAX_KEYS).contains(&keys) {
            return None;
        }
        Some(keys)
    } else {
        None
    };
    Some((map, flags, keys))
}

pub(super) fn rate(
    bytes: &[u8],
    mode: GameMode,
    mods: u32,
    speed: f64,
    converted: bool,
    info: &mut MapInfo,
) -> Option<()> {
    let (map, flags, keys) = calculator(bytes, mode, mods, converted)?;
    let difficulty = rosu_pp::Difficulty::new().mods(flags).clock_rate(speed);
    let attrs = difficulty.checked_calculate(&map).ok()?;
    let stars = attrs.stars();
    let max_combo = attrs.max_combo();
    let settings = map.attributes().difficulty(&difficulty).build();
    let clock_rate = settings.clock_rate();
    let adjusted = settings.apply_clock_rate();
    let bpm = map.bpm() * clock_rate;
    // Keep absolute chart milliseconds, as in the main library. Playback rate is applied by the view.
    let (count, duration_ms) = match mode {
        GameMode::Catch => {
            let (items, _) = gameplay_items(&map, &difficulty, mods & catch::MIRROR != 0);
            (items.len(), items.last()?.time)
        }
        GameMode::Mania => {
            let mut end = 0f64;
            for (start, finish, _) in Mania::notes(&map) {
                if !start.is_finite() || !finish.is_finite() || finish < start {
                    return None;
                }
                end = end.max(finish);
            }
            (map.hit_objects.len(), end)
        }
        GameMode::Taiko => (map.hit_objects.len(), taiko_end(&map)),
        GameMode::Osu => return None,
    };
    if count == 0 || !duration_ms.is_finite() || !stars.is_finite() {
        return None;
    }
    let max_pp = (max_combo > 0)
        .then(|| {
            attrs
                .performance()
                .mods(flags)
                .clock_rate(speed)
                .lazer(true)
                .calculate()
                .pp()
        })
        .filter(|p| p.is_finite());
    info.catalogue.converted = converted;
    info.catalogue.keys = keys;
    info.count = count;
    info.duration_ms = duration_ms.max(0.);
    info.difficulty = Some(Difficulty {
        max_pp,
        max_combo,
        clock_rate,
        stars,
        cs: keys.map_or(f64::from(adjusted.cs), f64::from),
        ar: adjusted.ar,
        od: adjusted.od,
        hp: adjusted.hp.into(),
        bpm: if bpm.is_finite() { bpm } else { 0. },
        circles: map.hit_objects.iter().filter(|o| o.is_circle()).count(),
        sliders: map
            .hit_objects
            .iter()
            .filter(|o| o.is_slider() || o.is_hold_note())
            .count(),
        spinners: map.hit_objects.iter().filter(|o| o.is_spinner()).count(),
        preview_ms: rosu_map::from_bytes::<rosu_map::section::general::General>(bytes)
            .map_or(-1., |g| g.preview_time as f64),
    });
    Some(())
}

// Taiko drum rolls have a length even when they do not increase combo.
fn taiko_end(map: &Beatmap) -> f64 {
    map.hit_objects
        .iter()
        .map(|o| {
            let start = o.start_time;
            start
                + match &o.kind {
                    HitObjectKind::Circle => 0.,
                    HitObjectKind::Spinner(s) => s.duration,
                    HitObjectKind::Hold(s) => s.duration,
                    HitObjectKind::Slider(s) => {
                        let timing = map.timing_points.partition_point(|p| p.time <= start);
                        let beat = map
                            .timing_points
                            .get(timing.saturating_sub(1))
                            .map_or(TimingPoint::DEFAULT_BEAT_LEN, |p| p.beat_len);
                        let velocity = map
                            .difficulty_points
                            .partition_point(|p| p.time <= start)
                            .checked_sub(1)
                            .map_or(1., |i| map.difficulty_points[i].slider_velocity);
                        s.expected_dist.unwrap_or_default() * s.span_count() as f64 * beat
                            / (100. * map.slider_multiplier * velocity)
                    }
                }
        })
        .fold(0., f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    const PULSE: &str = include_str!("../../../fixtures/pulse.osu");

    fn standard() -> MapInfo {
        MapInfo {
            catalogue: ritsu_contracts::Catalogue {
                last_played: Some(UNIX_EPOCH),
                online_offset_ms: -5,
                ..Default::default()
            },
            source: String::new(),
            difficulty: Some(Difficulty {
                stars: 99.,
                max_pp: Some(12345.),
                ..Default::default()
            }),
            favorite: false,
            title: "Pulse".into(),
            artist: "Ritsu".into(),
            creator: String::new(),
            version: String::new(),
            duration_ms: 1.,
            count: 1,
            best: 999,
        }
    }

    fn check(mode: Ruleset, mods: u32, bytes: &[u8], info: &MapInfo) {
        let diff = info.difficulty.unwrap();
        let (stars, keys) = match mode {
            Ruleset::Taiko => (
                taiko::Engine::with_rate(bytes, mods, diff.clock_rate)
                    .unwrap()
                    .stars,
                None,
            ),
            Ruleset::Catch => (
                catch::Engine::with_rate(bytes, mods, diff.clock_rate)
                    .unwrap()
                    .stars,
                None,
            ),
            Ruleset::Mania => {
                let engine = mania::Engine::with_rate(bytes, mods, diff.clock_rate).unwrap();
                (engine.stars, Some(engine.keys()))
            }
            Ruleset::Osu => unreachable!(),
        };
        assert_eq!(diff.stars, stars);
        assert_eq!(info.catalogue.keys, keys);
        assert!(diff.max_pp.is_none_or(|v| v.is_finite() && v != 12345.));
        assert_eq!(info.best, 0);
        assert!(info.catalogue.last_played.is_none());
    }

    #[test]
    fn conversion_cache_reuses_only_exact_inputs_and_rebuilds_corruption() {
        use crate::mode_cache::{clear, Cache};
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let hash = blake3::hash(PULSE.as_bytes());
        let mut first = standard();
        let mut cache = Cache::open(root, Ruleset::Mania, 64, 1.5);
        cache
            .apply(hash, true, &mut first, |m| {
                rate(PULSE.as_bytes(), GameMode::Mania, 64, 1.5, true, m)
            })
            .unwrap();
        cache.save();
        let mut second = standard();
        second.title = "Current".into();
        let mut warm = Cache::open(root, Ruleset::Mania, 64, 1.5);
        warm.apply(hash, true, &mut second, |_| panic!("miss on exact key"))
            .unwrap();
        assert_eq!(first.difficulty, second.difficulty);
        assert_eq!(second.title, "Current");
        assert_eq!(second.catalogue.keys, first.catalogue.keys);
        assert!(warm.apply(hash, false, &mut second, |_| None).is_none());
        assert!(warm
            .apply(blake3::hash(b"new"), true, &mut second, |_| None)
            .is_none());
        for (mode, mods) in [(Ruleset::Mania, 0), (Ruleset::Catch, 64)] {
            assert!(
                Cache::open(root, mode, mods, ritsu_contracts::mods::native_rate(mods))
                    .apply(hash, true, &mut second, |_| None)
                    .is_none()
            );
        }
        assert!(Cache::open(root, Ruleset::Mania, 64, 1.25)
            .apply(hash, true, &mut second, |_| None)
            .is_none());
        let file = root.join("mode-ratings-v1-Mania.rdc");
        let mut b = fs::read(&file).unwrap();
        b[130] ^= 1;
        fs::write(&file, b).unwrap();
        let mut damaged = Cache::open(root, Ruleset::Mania, 64, 1.5);
        assert!(damaged.apply(hash, true, &mut second, |_| None).is_none());
        damaged
            .apply(hash, true, &mut second, |m| {
                rate(PULSE.as_bytes(), GameMode::Mania, 64, 1.5, true, m)
            })
            .unwrap();
        clear(root).unwrap();
        damaged.save();
        assert!(!file.exists());
    }
    #[test]
    fn history_uses_only_played_mode_and_active_profile() {
        let dir = tempfile::tempdir().unwrap();
        let other = tempfile::tempdir().unwrap();
        let id = blake3::hash(PULSE.as_bytes()).to_hex().to_string();
        let engine = taiko::Engine::new(PULSE.as_bytes()).unwrap();
        let mut score = crate::taiko_scores::Score::from_engine(
            &engine,
            id.clone(),
            format!("{:x}", md5::compute(PULSE)),
            0,
        );
        score.score = 700000;
        score.time = 100;
        score.save(dir.path(), &[]).unwrap();
        score.failed = true;
        score.score = 800000;
        score.time = 200;
        score.save(dir.path(), &[]).unwrap();
        let mut info = standard();
        history(dir.path(), Ruleset::Taiko, &id, &mut info);
        assert_eq!(info.best, 700000);
        assert_eq!(
            info.catalogue.last_played,
            Some(UNIX_EPOCH + Duration::from_secs(200))
        );
        for (root, mode) in [(dir.path(), Ruleset::Catch), (other.path(), Ruleset::Taiko)] {
            history(root, mode, &id, &mut info);
            assert_eq!(info.best, 0);
            assert!(info.catalogue.last_played.is_none());
        }
    }
    #[test]
    fn native_and_converted_follow_gameplay_without_standard_ratings_or_scores() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().to_owned();
        let osu = folder.join("standard.osu");
        fs::write(&osu, PULSE).unwrap();
        fs::write(folder.join("pulse.wav"), []).unwrap();
        fs::write(folder.join("bg.jpg"), []).unwrap();
        for (number, mode) in [
            (1, Ruleset::Taiko),
            (2, Ruleset::Catch),
            (3, Ruleset::Mania),
        ] {
            let native = PULSE
                .replace("Mode: 0", &format!("Mode: {number}"))
                .replace(
                    "[TimingPoints]",
                    "[Events]\n0,0,\"bg.jpg\",0,0\n\n[TimingPoints]",
                );
            fs::write(folder.join("native.osu"), &native).unwrap();
            for (bits, speed) in [(64, 1.5), (64, 1.25), (256, 0.84)] {
                let index = build(
                    mode,
                    (bits, speed),
                    folder.clone(),
                    None,
                    Some(folder.clone()),
                    vec![standard(), standard()],
                    vec![None, Some(osu.clone())],
                )
                .unwrap();
                assert!(matches!(
                    index.rows.as_slice(),
                    [Source::Native(_), Source::Convert(1)]
                ));
                let [a, b] = index.maps.as_slice() else {
                    panic!()
                };
                assert!(!a.catalogue.converted && b.catalogue.converted);
                assert_eq!(
                    a.catalogue.thumbnail,
                    Some(folder.join("bg.jpg").canonicalize().unwrap())
                );
                assert_eq!(b.catalogue.online_offset_ms, -5);
                check(mode, bits, native.as_bytes(), a);
                check(mode, bits, PULSE.as_bytes(), b);
                for info in [a, b] {
                    let diff = info.difficulty.unwrap();
                    assert_eq!(diff.clock_rate, speed);
                    assert_eq!(diff.bpm, 120. * speed);
                    assert!(diff.max_pp.is_some());
                    assert!(info.count > 1 && info.duration_ms > 10_000.);
                }
            }
        }
        let mods = mania::KEY_FLAGS[3] | mania::DS;
        let index = build(
            Ruleset::Mania,
            (mods, 1.),
            folder.clone(),
            None,
            Some(folder),
            vec![standard()],
            vec![Some(osu)],
        )
        .unwrap();
        assert!(matches!(index.rows.as_slice(), [Source::Convert(0)]));
        check(Ruleset::Mania, mods, PULSE.as_bytes(), &index.maps[0]);
        assert_eq!(index.maps[0].catalogue.keys, Some(8));
    }

    #[test]
    #[ignore = "Set RITSU_MODE_ROOT to a mixed lazer library with all four modes and install the reader alongside the test executable"]
    fn real_lazer_index() {
        let root = PathBuf::from(std::env::var_os("RITSU_MODE_ROOT").unwrap());
        let profile = tempfile::tempdir().unwrap();
        let dir = profile.path().to_owned();
        let library = crate::lazer::load(dir.clone(), &root).unwrap();
        let sources: Vec<_> = library
            .files
            .iter()
            .enumerate()
            .map(|(i, path)| library.linked_for(i)?.resolve(path).ok())
            .collect();
        for mode in [Ruleset::Taiko, Ruleset::Catch, Ruleset::Mania] {
            let load = || {
                build(
                    mode,
                    (0, 1.),
                    dir.clone(),
                    Some(root.clone()),
                    None,
                    library.maps.clone(),
                    sources.clone(),
                )
                .unwrap()
            };

            let start = std::time::Instant::now();
            let index = load();
            let cold = start.elapsed();
            let start = std::time::Instant::now();
            let cached = load();
            eprintln!("{mode:?} cold={cold:?} warm={:?}", start.elapsed());
            assert_eq!(index.ids, cached.ids);
            for (a, b) in index.maps.iter().zip(&cached.maps) {
                assert_eq!(a.difficulty, b.difficulty);
                assert_eq!(
                    (a.count, a.duration_ms, a.catalogue.keys),
                    (b.count, b.duration_ms, b.catalogue.keys)
                );
            }
            assert_eq!(index.maps.len(), index.rows.len());
            let mut native = 0;
            for (info, source) in index.maps.iter().zip(&index.rows) {
                let bytes = match source {
                    Source::Native(item) => {
                        native += 1;
                        assert!(!info.catalogue.converted);
                        item.read().unwrap()
                    }
                    Source::Convert(i) => {
                        assert!(info.catalogue.converted);
                        fs::read(sources[*i].as_ref().unwrap()).unwrap()
                    }
                };
                check(mode, 0, &bytes, info);
            }
            eprintln!(
                "{mode:?}: {native} native, {} converted",
                index.rows.len() - native
            );
            assert!(native > 0 && native < index.rows.len());
        }
    }
}
