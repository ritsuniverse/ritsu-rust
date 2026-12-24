//! Generated with tools/ratings-parity on pulse, turns, warmup in that order.
use rosu_pp::{
    Beatmap,
    osu::{OsuDifficultyAttributes, checked_difficulty_grid},
};
use std::io::Write;

const HEADER: &str = "index\tmods\tstars\tpp\tcombo\taim\tspeed\treading\tflashlight\tpp_aim\tpp_speed\tpp_reading\tpp_acc\tone_ok\tone_miss\tslider_break";

fn variants() -> Vec<(u32, f64)> {
    let mut grid = Vec::new();
    for (speed, rate) in [(0, 1.), (64, 1.5), (256, 0.75)] {
        for stats in [0, 16, 2] {
            for visibility in [0, 8, 1024, 1032] {
                grid.push((speed | stats | visibility, rate));
            }
        }
    }
    grid
}

fn values(a: OsuDifficultyAttributes, bits: u32, rate: f64) -> [f64; 14] {
    let perf = a
        .clone()
        .performance()
        .mods(bits)
        .clock_rate(rate)
        .lazer(true);
    let pp = perf.clone().calculate().unwrap();
    let imperfect = perf
        .clone()
        .n100(1)
        .n300(a.n_objects() - 1)
        .calculate()
        .unwrap();
    let broken = perf.combo(a.max_combo / 2);
    let miss = broken
        .clone()
        .misses(1)
        .n300(a.n_objects() - 1)
        .calculate()
        .unwrap();
    // With no large tick to drop, both harnesses repeat the perfect score.
    let slider_break = match a.n_large_ticks.checked_sub(1) {
        Some(hits) => {
            broken
                .large_tick_hits(hits)
                .n300(a.n_objects())
                .calculate()
                .unwrap()
                .pp
        }
        None => pp.pp,
    };
    [
        a.stars,
        pp.pp,
        f64::from(a.max_combo),
        a.aim,
        a.speed,
        a.reading,
        a.flashlight,
        pp.pp_aim,
        pp.pp_speed,
        pp.pp_reading,
        pp.pp_acc,
        imperfect.pp,
        miss.pp,
        slider_break,
    ]
}

#[test]
fn matches_ritsu_csharp_20261109() {
    let mut rows = include_str!("ritsu-20261109.tsv").lines();
    assert_eq!(rows.next(), Some(HEADER));
    let variants = variants();
    for (i, bytes) in [
        &include_bytes!("../../../fixtures/pulse.osu")[..],
        &include_bytes!("../../../fixtures/turns.osu")[..],
        &include_bytes!("../../../fixtures/warmup.osu")[..],
    ]
    .into_iter()
    .enumerate()
    {
        let map = Beatmap::from_bytes(bytes).unwrap();
        let batch = checked_difficulty_grid(&map, &variants).unwrap();
        assert_eq!(batch.len(), 36);
        for (a, &(bits, rate)) in batch.into_iter().zip(&variants) {
            let mut row = rows.next().unwrap().split('\t');
            assert_eq!(row.next().unwrap().parse::<usize>().unwrap(), i);
            assert_eq!(row.next().unwrap().parse::<u32>().unwrap(), bits);
            for (field, value) in HEADER.split('\t').skip(2).zip(values(a, bits, rate)) {
                let expected = row.next().unwrap().parse::<f64>().unwrap();
                assert!(
                    (value - expected).abs() <= 1e-6,
                    "map {i} bits {bits} field {field}: {value} vs {expected}"
                );
            }
            assert!(row.next().is_none());
        }
    }
    assert!(rows.next().is_none());
}

#[test]
#[ignore = "Set RITSU_RATINGS_FILES and RITSU_RATINGS_TSV"]
fn export_fork() {
    let paths = std::fs::read_to_string(std::env::var_os("RITSU_RATINGS_FILES").unwrap()).unwrap();
    let file = std::fs::File::create_new(std::env::var_os("RITSU_RATINGS_TSV").unwrap()).unwrap();
    let mut out = std::io::BufWriter::new(file);
    writeln!(out, "{HEADER}").unwrap();
    let variants = variants();
    let mut with_ticks = 0;
    for (i, path) in paths.trim_start_matches('\u{feff}').lines().enumerate() {
        let map = Beatmap::from_bytes(&std::fs::read(path).unwrap()).unwrap();
        let batch = checked_difficulty_grid(&map, &variants).unwrap();
        assert_eq!(batch.len(), variants.len());
        for (a, &(bits, rate)) in batch.into_iter().zip(&variants) {
            with_ticks += usize::from(a.n_large_ticks > 0);
            write!(out, "{i}\t{bits}").unwrap();
            for value in values(a, bits, rate) {
                write!(out, "\t{value}").unwrap();
            }
            writeln!(out).unwrap();
        }
    }
    out.flush().unwrap();
    eprintln!("{with_ticks} scores with a missed large tick");
}
