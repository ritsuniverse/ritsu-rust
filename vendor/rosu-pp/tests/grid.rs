use rosu_pp::{Beatmap, Difficulty, any::DifficultyAttributes, osu::checked_difficulty_grid};

const MAP: &[u8] = b"osu file format v14
[General]
Mode: 0
[Difficulty]
CircleSize:4
OverallDifficulty:8
ApproachRate:9.1
SliderMultiplier:1.4
SliderTickRate:1
[TimingPoints]
0,333,4,2,1,50,1,0
[HitObjects]
64,130,1000,2,0,L|450:160,1,310
96,80,1800,1,0
240,130,1930,2,0,B|340:250|470:100,3,200
332,54,3400,1,0
332,54,3410,1,0
160,245,3710,8,0,5000
60,70,5200,2,0,P|272:250|377:90,1,400
60,90,6200,1,0
290,190,6340,1,0
360,210,6500,1,0
120,200,6630,1,0
120,200,6890,1,0
";

fn compare(bytes: &[u8]) {
    let map = Beatmap::from_bytes(bytes).unwrap();
    let upstream = upstream::Beatmap::from_bytes(bytes).unwrap();
    let mut variants = vec![(1032, 1.37), (8, 1.37), (0, 1.), (576, 1.5)];
    for (speed, rate) in [(0, 1.), (64, 1.5), (256, 0.75)] {
        for stats in [0, 2, 16, 8192] {
            for visibility in [0, 8, 1024, 1032] {
                variants.push((speed | stats | visibility, rate));
            }
        }
    }

    let batch = checked_difficulty_grid(&map, &variants).unwrap();
    assert_eq!(batch.len(), variants.len());
    for (attrs, (bits, rate)) in batch.into_iter().zip(variants) {
        let DifficultyAttributes::Osu(single) = Difficulty::new()
            .mods(bits)
            .clock_rate(rate)
            .checked_calculate(&map)
            .unwrap()
        else {
            panic!("expected osu!standard")
        };
        assert_eq!(attrs, single, "{bits} @ {rate}");
        let upstream::any::DifficultyAttributes::Osu(reference) = upstream::Difficulty::new()
            .mods(bits)
            .clock_rate(rate)
            .checked_calculate(&upstream)
            .unwrap()
        else {
            panic!("expected osu!standard")
        };
        // Geometry is preserved across the rework. Ratings deliberately changed.
        assert_eq!(attrs.max_combo, reference.max_combo);
        assert!(attrs.stars.is_finite() && attrs.reading.is_finite());
    }
}

#[test]
fn grid_matches_individual_calculations() {
    compare(MAP);
}

#[test]
fn empty_request_and_wrong_mode() {
    let map = Beatmap::from_bytes(b"osu file format v14\n[General]\nMode: 3\n").unwrap();
    assert!(checked_difficulty_grid(&map, &[]).unwrap().is_empty());
    assert!(checked_difficulty_grid(&map, &[(0, 1.)]).is_err());
}

#[test]
fn standard_fixtures() {
    for map in [
        &include_bytes!("../../../fixtures/pulse.osu")[..],
        &include_bytes!("../../../fixtures/turns.osu")[..],
        &include_bytes!("../../../fixtures/warmup.osu")[..],
    ] {
        compare(map);
    }
}

#[test]
#[ignore = "set RITSU_TEST_OSU to an external standard map"]
fn external_map() {
    compare(&std::fs::read(std::env::var_os("RITSU_TEST_OSU").unwrap()).unwrap());
}
