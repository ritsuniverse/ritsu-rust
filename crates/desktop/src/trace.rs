//! Offline comparison input. The reference receives the exact same frames.
use super::*;
use std::path::Path;

pub(super) fn generate(chart: &Chart, case: &str) -> Vec<Frame> {
    let mut frames = Vec::new();
    for (i, o) in chart.objects.iter().enumerate() {
        let mut at = |ms, pos, keys| {
            if frames.last().is_none_or(|f: &Frame| ms >= f.ms) {
                frames.push(Frame { ms, pos, keys })
            }
        };
        let mut o = o.clone();
        let mut head = o.start + if i == 0 && case == "late" { 60. } else { 0. };
        if case == "human" {
            // Always the same mistakes: late, early, beside, or nothing.
            let turn = |step: usize| ((i * step) % 101) as f64 / 50.5 - 1.;
            head += 14. * (turn(37) + turn(61)) - 4.;
            match i % 97 {
                46 => head += 75.,
                71 => continue,
                90 => o.pos[0] += 1.4 * chart.radius,
                _ => {
                    o.pos[0] += 0.5 * chart.radius * turn(17) as f32;
                    o.pos[1] += 0.5 * chart.radius * turn(29) as f32;
                }
            }
        }
        let o = &o;
        if i == 0 && case == "miss" {
            at(o.end + 170., o.pos, 0);
            continue;
        }
        match &o.kind {
            Kind::Circle => at(head, o.pos, 1),
            Kind::Slider { .. } => {
                let mut t = head;
                while t <= o.end {
                    at(
                        t,
                        slider_position(o, t),
                        u8::from(case != "break" || t < o.end - 50.),
                    );
                    t += 5.;
                }
            }
            Kind::Spinner => {
                let mut t = o.start;
                while t < o.end {
                    let a = ((t - o.start) * 0.024) as f32;
                    at(t, [256. + 90. * a.cos(), 192. + 90. * a.sin()], 1);
                    t += 5.;
                }
            }
        }
        at(o.end.max(head) + 1., o.pos, 0);
    }
    frames
}

pub fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().collect();
    if args.len() < 4 {
        return Err(
            "--trace <map.osu> <clean|late|miss|break|human|replay.json|frames.json MODS...>"
                .into(),
        );
    }
    let path = Path::new(&args[2]);
    // The comparator consumes geometry only, including for extensionless lazer files.
    let (chart, frames) = match args[3].to_str() {
        Some(case @ ("clean" | "late" | "miss" | "break" | "human")) => {
            let chart = Chart::load_with_media(path, Some((PathBuf::new(), None)))?;
            let frames = generate(&chart, case);
            (chart, frames)
        }
        // Bare inputs, for a comparison with another client.
        _ if args[3].to_string_lossy().ends_with("frames.json") => {
            let mut config = ritsu_contracts::profiles::PlayConfig::standard(0);
            for acronym in &args[4..] {
                config.toggle(acronym.to_str().ok_or("Invalid mod")?);
            }
            let chart = Chart::load_with_config(path, Some((PathBuf::new(), None)), &config)?;
            let bytes = std::fs::read(&args[3]).map_err(|e| e.to_string())?;
            let frames = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            (chart, frames)
        }
        _ => {
            let (chart, record) = Record::load_chart(path, Path::new(&args[3]))?;
            (chart, record.frames)
        }
    };
    let mut game = Game::default();
    game.allow_failure_playback = true;
    game.audit = Some(Vec::new());
    let mut last = 0.;
    for f in &frames {
        if f.ms < last || f.ms > chart.info.duration_ms + 5000. {
            return Err("Invalid frame time".into());
        }
        last = f.ms;
        game.step(&chart, *f)
    }
    game.step(
        &chart,
        Frame {
            ms: last.max(chart.info.duration_ms + 650.),
            ..game.input
        },
    );
    let report = serde_json::json!({"frames":frames,"judgements":game.audit,"drain":chart.drain.rate,"score":game.stats.score,"combo":game.stats.max_combo,"hp":game.health.value});
    serde_json::to_writer(std::io::stdout().lock(), &report).map_err(|e| e.to_string())
}
