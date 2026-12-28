use ritsu_core::{profiles::PlayConfig, Chart, Kind};
use std::path::{Path, PathBuf};

#[test]
fn modosu_reference() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/modosu-parity");
    let mut failures = Vec::new();
    for case in ["HST", "NL", "NL1", "NL2", "RSL", "SA", "SOT", "CG"] {
        let mut c = PlayConfig::standard(0);
        c.toggle(case.trim_end_matches(['1', '2']));
        match case {
            "HST" => c.set_value("HST", "MinimumStreamLength", 6.),
            "NL1" => c.set_value("NL", "Conversion", 1.),
            "NL2" => c.set_value("NL", "Conversion", 2.),
            "SA" => c.set_value("SA", "ObjectSpacing", 1.5),
            "SOT" => {
                c.set_value("SOT", "StartSpacing", 0.8);
                c.set_value("SOT", "EndSpacing", 1.2)
            }
            _ => (),
        };
        let chart =
            Chart::load_with_config(&dir.join("sample.osu"), Some((PathBuf::new(), None)), &c)
                .unwrap();
        let rows: Vec<_> = include_str!("../../../tools/modosu-parity/expected.txt")
            .lines()
            .filter(|row| row.split_once(' ').unwrap().0 == case)
            .collect();
        assert!(!rows.is_empty());
        if rows.len() != chart.objects.len() {
            failures.push(format!(
                "{case} count {} != {}",
                rows.len(),
                chart.objects.len()
            ));
        }
        for (row, o) in rows.iter().zip(&chart.objects) {
            let f: Vec<_> = row.split_whitespace().collect();
            let kind = match o.kind {
                Kind::Circle => "HitCircle",
                Kind::Slider { .. } => "Slider",
                Kind::Spinner => "Spinner",
            };
            let actual = [o.start, o.end, o.pos[0] as f64, o.pos[1] as f64];
            if kind != f[1]
                || o.number != f[6].parse::<usize>().unwrap()
                || actual
                    .iter()
                    .zip(&f[2..6])
                    .any(|(a, b)| !a.is_finite() || (a - b.parse::<f64>().unwrap()).abs() > 0.001)
            {
                failures.push(format!("{row} != {kind} {actual:?} {}", o.number));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn legacy_replay_geometry() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/modosu-parity/sample.osu");
    for (code, index, expected) in [
        ("SA", 10, [292.22516, 96.17267]),
        ("SOT", 10, [315.9, 126.36531]),
        ("CG", 16, [-9.603935, -9.603935]),
    ] {
        let mut c = PlayConfig::standard(0);
        c.transformation_version = 1;
        c.toggle(code);
        if code == "SA" {
            c.set_value(code, "ObjectSpacing", 1.5);
        } else if code == "SOT" {
            c.set_value(code, "StartSpacing", 0.8);
            c.set_value(code, "EndSpacing", 1.2);
        }
        let chart = Chart::load_with_config(&source, Some((PathBuf::new(), None)), &c).unwrap();
        for (a, b) in chart.objects[index].pos.into_iter().zip(expected) {
            assert!((a - b).abs() < 0.001, "{code}");
        }
    }
}
