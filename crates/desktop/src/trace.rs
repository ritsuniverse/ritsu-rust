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
        let head = o.start + if i == 0 && case == "late" { 60. } else { 0. };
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
    if args.len() != 4 {
        return Err("--trace <map.osu> <clean|late|miss|break|replay.json>".into());
    }
    let path = Path::new(&args[2]);
    // The comparator consumes geometry only, including for extensionless lazer files.
    let chart = Chart::load_with_media(path, Some((PathBuf::new(), None)))?;
    let frames = match args[3].to_str() {
        Some(case @ ("clean" | "late" | "miss" | "break")) => generate(&chart, case),
        _ => {
            let record: Record =
                serde_json::from_slice(&std::fs::read(&args[3]).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            if record.version != 2 || record.map != chart.id {
                return Err("Replay and map do not match".into());
            }
            record.frames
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
