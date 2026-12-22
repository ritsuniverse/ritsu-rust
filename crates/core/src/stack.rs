use super::*;

// Modern osu!standard stacking (OsuBeatmapProcessor, format v6 and later).
fn endpoint(o: &Object) -> [f32; 2] {
    match &o.kind {
        Kind::Slider { path, repeats, .. } if repeats % 2 == 1 => *path.last().unwrap(),
        _ => o.pos,
    }
}
pub(super) fn apply(
    objects: &mut [Object],
    checks: &mut [Vec<(f64, [f32; 2])>],
    threshold: f64,
    radius: f32,
) {
    let mut heights = vec![0i32; objects.len()];
    for i in (1..objects.len()).rev() {
        if heights[i] != 0 || matches!(objects[i].kind, Kind::Spinner) {
            continue;
        }
        let circle = matches!(objects[i].kind, Kind::Circle);
        let mut base = i;
        for n in (0..i).rev() {
            let prev = &objects[n];
            if matches!(prev.kind, Kind::Spinner) {
                continue;
            }
            let gap = if circle {
                objects[base].start.trunc() - prev.end.trunc()
            } else {
                objects[base].start - prev.start
            };
            if gap > threshold {
                break;
            }
            if circle
                && matches!(prev.kind, Kind::Slider { .. })
                && distance(endpoint(prev), objects[base].pos) < 3.
            {
                let delta = heights[base] - heights[n] + 1;
                for j in n + 1..=i {
                    if distance(endpoint(prev), objects[j].pos) < 3. {
                        heights[j] -= delta
                    }
                }
                break;
            }
            if distance(
                if circle { prev.pos } else { endpoint(prev) },
                objects[base].pos,
            ) < 3.
            {
                heights[n] = heights[base] + 1;
                base = n;
            }
        }
    }
    for (i, o) in objects.iter_mut().enumerate() {
        let shift = -(heights[i] as f32) * radius / 10.;
        let offset = |p: &mut [f32; 2]| {
            p[0] += shift;
            p[1] += shift
        };
        offset(&mut o.pos);
        if let Kind::Slider {
            path,
            tick_positions,
            ..
        } = &mut o.kind
        {
            for p in std::sync::Arc::make_mut(path)
                .iter_mut()
                .chain(tick_positions)
            {
                offset(p)
            }
            for (_, p) in &mut checks[i] {
                offset(p)
            }
        }
    }
}
