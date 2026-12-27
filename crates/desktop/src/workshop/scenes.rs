//! Short beatmaps made to see one kind of element, played by themselves in a
//! loop. They need no file and no selected beatmap.
use super::*;
use ritsu_client::workshop::Category;
use std::fmt::Write;

/// Between the last object and the next loop, in milliseconds.
const REST: f64 = 1100.;
/// Of the made beatmaps, in milliseconds.
const BEAT: f64 = 500.;

/// What happens to an object.
#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Good,
    /// Late enough for a 100, then a 50.
    Late,
    Later,
    Never,
}
/// When, where, and in which combo.
enum Part {
    Circle(f64, [f32; 2], bool, Hit),
    /// Three points of a curve, its length in seconds, and whether it returns.
    Slider(f64, [[f32; 2]; 3], bool, f64, bool),
    Spinner(f64, f64),
}
use Hit::{Good, Late, Later, Never};
use Part::{Circle, Slider, Spinner};

fn parts(category: Option<Category>) -> Vec<Part> {
    match category {
        Some(Category::Circles) => vec![
            Circle(1., [110., 110.], true, Good),
            Circle(1.5, [256., 70.], false, Good),
            Circle(2., [400., 120.], false, Late),
            Circle(2.5, [420., 270.], false, Good),
            Circle(3., [256., 210.], true, Good),
            Circle(3.5, [100., 280.], false, Later),
            Circle(4., [200., 330.], false, Good),
            Circle(4.5, [340., 320.], false, Never),
            Circle(5., [256., 130.], true, Good),
            Circle(5.5, [380., 190.], true, Good),
        ],
        Some(Category::Sliders) => vec![
            Slider(
                1.,
                [[90., 270.], [180., 20.], [270., 230.]],
                true,
                0.9,
                false,
            ),
            Slider(
                2.6,
                [[430., 90.], [470., 300.], [250., 310.]],
                true,
                1.6,
                true,
            ),
            Slider(
                5.,
                [[80., 90.], [250., 190.], [430., 70.]],
                true,
                0.9,
                false,
            ),
        ],
        Some(Category::Spinners) => vec![Spinner(0.8, 3.6)],
        Some(Category::Cursor) => {
            let corners = [[90., 90.], [420., 100.], [430., 300.], [90., 290.]];
            let square = corners.into_iter().enumerate();
            let mut parts: Vec<_> = square
                .map(|(i, at)| Circle(1. + 0.35 * i as f64, at, i == 0, Good))
                .collect();
            parts.extend((0..8).map(|i| {
                let at = [130. + i as f32 * 34., 190. + (i as f32 * 0.9).sin() * 44.];
                Circle(2.6 + 0.12 * f64::from(i), at, i == 0, Good)
            }));
            let curve = [[400., 280.], [250., 380.], [110., 250.]];
            parts.push(Slider(4., curve, true, 0.9, false));
            parts
        }
        _ => vec![
            Circle(1., [120., 90.], true, Good),
            Circle(1.45, [230., 60.], false, Good),
            Circle(1.9, [340., 100.], false, Late),
            Slider(
                2.4,
                [[410., 190.], [330., 380.], [180., 300.]],
                true,
                0.9,
                false,
            ),
            Circle(3.8, [90., 210.], true, Good),
            Circle(4.2, [200., 170.], false, Never),
            Circle(4.6, [320., 210.], false, Good),
            Spinner(5.4, 2.2),
        ],
    }
}

fn length([a, b, c]: [[f32; 2]; 3]) -> f64 {
    let at = |t: f32| {
        let mix = |n: usize| (1. - t).powi(2) * a[n] + 2. * t * (1. - t) * b[n] + t * t * c[n];
        [mix(0), mix(1)]
    };
    let points: Vec<_> = (0..=100).map(|i| at(i as f32 / 100.)).collect();
    let steps = points.windows(2);
    f64::from(
        steps
            .map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1]))
            .sum::<f32>(),
    )
}

fn write(parts: &[Part]) -> String {
    let mut timing = format!("0,{BEAT},4,2,1,40,1,0\n");
    let mut objects = String::new();
    for part in parts {
        let _ = match part {
            Circle(at, [x, y], new, _) => {
                let kind = if *new { 5 } else { 1 };
                writeln!(objects, "{x:.0},{y:.0},{:.0},{kind},0,0:0:0:0:", at * 1000.)
            }
            Slider(at, points, new, seconds, back) => {
                let spans = if *back { 2 } else { 1 };
                let long = length(*points);
                let speed = long * f64::from(spans) / (seconds * 1000.) * BEAT / 100.;
                let _ = writeln!(
                    timing,
                    "{:.0},{:.6},4,2,1,40,0,0",
                    at * 1000.,
                    -100. / speed
                );
                let kind = if *new { 6 } else { 2 };
                let [a, b, c] = points;
                writeln!(
                    objects,
                    "{:.0},{:.0},{:.0},{kind},0,B|{:.0}:{:.0}|{:.0}:{:.0},{spans},{long:.3}",
                    a[0],
                    a[1],
                    at * 1000.,
                    b[0],
                    b[1],
                    c[0],
                    c[1],
                )
            }
            Spinner(at, seconds) => writeln!(
                objects,
                "256,192,{:.0},12,0,{:.0},0:0:0:0:",
                at * 1000.,
                (at + seconds) * 1000.
            ),
        };
    }
    format!(
        "osu file format v14\n\n[General]\nMode: 0\n\n[Metadata]\nTitle:Workshop\nVersion:Workshop\n\n\
         [Difficulty]\nHPDrainRate:2\nCircleSize:4\nOverallDifficulty:5\nApproachRate:8\n\
         SliderMultiplier:1\nSliderTickRate:1\n\n[TimingPoints]\n{timing}\n[HitObjects]\n{objects}"
    )
}

/// The cursor glides from one object to the next one, as a player would.
fn play(chart: &Chart, parts: &[Part]) -> Vec<Frame> {
    let ease = |t: f64| (t * t * (3. - 2. * t)) as f32;
    let around = |o: &Object, ms: f64| {
        let turn = ((ms - o.start) * 0.026) as f32;
        [256. + 90. * turn.cos(), 192. + 90. * turn.sin()]
    };
    let along = |o: &Object, ms: f64| match &o.kind {
        Kind::Circle => o.pos,
        Kind::Slider { .. } => slider_position(o, ms.clamp(o.start, o.end)),
        Kind::Spinner => around(o, ms.min(o.end)),
    };
    let mut frames = vec![];
    let mut from = (0., [256., 330.]);
    for (i, (object, part)) in chart.objects.iter().zip(parts).enumerate() {
        let late = match part {
            Circle(.., Late) => 75.,
            Circle(.., Later) => 125.,
            _ => 0.,
        };
        let missed = matches!(part, Circle(.., Never));
        // One key, then the other: each object is a press of its own.
        let key = if missed { 0 } else { 1 << (i % 2) };
        let start = object.start + late;
        let to = along(object, object.start);
        let mut ms = from.0;
        while ms < start {
            let t = ease(((ms - from.0) / (object.start - from.0).max(1.)).min(1.));
            let mix = |n: usize| from.1[n] + (to[n] - from.1[n]) * t;
            let held =
                u8::from(ms - from.0 < 60. && i > 0) * frames.last().map_or(0, |f: &Frame| f.keys);
            frames.push(Frame {
                ms,
                pos: [mix(0), mix(1)],
                keys: held,
            });
            ms += 1000. / 120.;
        }
        ms = start;
        while ms <= object.end.max(start) {
            frames.push(Frame {
                ms,
                pos: along(object, ms),
                keys: key,
            });
            ms += 1000. / 120.;
        }
        from = (object.end.max(start) + 1., along(object, object.end));
    }
    frames.push(Frame {
        ms: from.0 + 60.,
        pos: from.1,
        keys: 0,
    });
    frames
}

pub(super) fn make(category: Option<Category>, settings: &Settings) -> Result<Timeline, String> {
    let parts = parts(category);
    let chart = Chart::from_text(&write(&parts))?;
    let generated = play(&chart, &parts);
    Ok(Timeline {
        until: chart.info.duration_ms + REST,
        chart,
        generated,
        recorded: None,
        settings: Settings {
            show_hud: category == Some(Category::Elements),
            ..settings.clone()
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_plays_the_results_it_promises() {
        let all = [
            Some(Category::Circles),
            Some(Category::Sliders),
            Some(Category::Spinners),
            Some(Category::Cursor),
            Some(Category::Elements),
            None,
        ];
        for category in all {
            let scene = make(category, &Settings::default()).unwrap();
            let mut game = Game::default();
            game.allow_failure_playback = true;
            for frame in &scene.generated {
                game.step(&scene.chart, *frame);
            }
            let last = Frame {
                ms: scene.until,
                ..game.input
            };
            game.step(&scene.chart, last);
            let made = parts(category);
            let count = |hit: Hit| {
                made.iter()
                    .filter(|part| match part {
                        Circle(.., now) => *now == hit,
                        _ => hit == Good,
                    })
                    .count() as u32
            };
            let stats = &game.stats;
            assert_eq!(
                [stats.n300, stats.n100, stats.n50, stats.misses],
                [Good, Late, Later, Never].map(count),
                "{category:?}"
            );
        }
    }

    #[test]
    fn a_slider_lasts_as_long_as_it_says() {
        let scene = make(Some(Category::Sliders), &Settings::default()).unwrap();
        let lasts: Vec<_> = scene
            .chart
            .objects
            .iter()
            .map(|o| o.end - o.start)
            .collect();
        for (now, wanted) in lasts.iter().zip([900., 1600., 900.]) {
            assert!((now - wanted).abs() < 5., "{lasts:?}");
        }
    }
}
