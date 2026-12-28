use std::io::Write;
use upstream::{Beatmap, Difficulty, any::DifficultyAttributes};
#[test]
#[ignore = "Set RITSU_RATINGS_FILES and RITSU_RATINGS_TSV"]
fn export_upstream() {
    let p = std::env::var("RITSU_RATINGS_FILES").unwrap();
    let mut out = std::io::BufWriter::new(
        std::fs::File::create_new(std::env::var("RITSU_RATINGS_TSV").unwrap()).unwrap(),
    );
    writeln!(out, "index\tmods\tstars\tpp\tcombo").unwrap();
    for (i, path) in std::fs::read_to_string(p)
        .unwrap()
        .trim_start_matches('\u{feff}')
        .lines()
        .enumerate()
    {
        let map = Beatmap::from_bytes(&std::fs::read(path).unwrap()).unwrap();
        for (speed, rate) in [(0, 1.0), (64, 1.5), (256, 0.75)] {
            for stats in [0, 16, 2] {
                for sight in [0, 8, 1024, 1032] {
                    let bits = speed | stats | sight;
                    let DifficultyAttributes::Osu(a) = Difficulty::new()
                        .mods(bits)
                        .clock_rate(rate)
                        .checked_calculate(&map)
                        .unwrap()
                    else {
                        panic!()
                    };
                    let pp = a
                        .clone()
                        .performance()
                        .mods(bits)
                        .clock_rate(rate)
                        .lazer(true)
                        .calculate()
                        .unwrap()
                        .pp;
                    writeln!(out, "{i}\t{bits}\t{}\t{pp}\t{}", a.stars, a.max_combo).unwrap();
                }
            }
        }
    }
    out.flush().unwrap();
}
