//! Adapted from Ritsu's osu! mods and ModosuHitObjectGenerationUtils (ppy, MIT).
//! Convert before indexing combos and scoring. Move geometry before stacking.
use super::{distance, slider_position, Beatmap, HitObjectKind as K, Kind, Object, PlayConfig};
use rosu_map::section::{
    hit_objects::{HitObject, HitObjectCircle},
    timing_points::ControlPoints,
};
use std::f32::consts::{PI, TAU};

pub(super) fn difficulty(map: &mut Beatmap, c: &PlayConfig) -> f64 {
    if c.active("TP") {
        map.approach_rate *= 0.5;
    }
    if !c.active("DA") {
        return 1.;
    }
    let mut factor: f64 = 1.;
    for (key, current) in [
        ("CS", &mut map.circle_size),
        ("AR", &mut map.approach_rate),
        ("OD", &mut map.overall_difficulty),
        ("HP", &mut map.hp_drain_rate),
    ] {
        let value = c.value("DA", key) as f32;
        if value >= 0. {
            factor *= (1. - 0.5 * f64::from((value - *current).abs())).max(0.1);
            *current = value;
        }
    }
    factor.max(0.1)
}

fn beat(points: &ControlPoints, time: f64) -> f64 {
    points.timing_point_at(time).map_or(500., |p| p.beat_len)
}

// BindableBeatDivisor and ControlPointInfo.GetClosestBeatDivisor, ppy MIT.
pub(super) fn beat_colour(points: &ControlPoints, time: f64) -> [u8; 3] {
    let (origin, length) = points
        .timing_point_at(time)
        .map_or((0., 500.), |p| (p.time, p.beat_len));
    let mut closest = f64::INFINITY;
    let mut divisor = 1;
    for d in [1, 2, 3, 4, 5, 6, 7, 8, 9, 12, 16] {
        let tick = length / d as f64;
        let drift = (time - origin - ((time - origin) / tick).round() * tick).abs();
        if drift + 1e-6 < closest {
            closest = drift;
            divisor = d;
        }
    }
    match divisor {
        1 => [255, 255, 255],
        2 => [237, 17, 33],
        3 => [136, 102, 238],
        4 => [102, 204, 255],
        6 => [238, 170, 0],
        8 => [255, 204, 34],
        12 => [204, 102, 0],
        16 => [102, 68, 204],
        _ => [179, 217, 68],
    }
}
pub(super) fn convert(map: &mut Beatmap, c: &PlayConfig, radius: f32) -> Result<(), String> {
    if map
        .hit_objects
        .iter()
        .any(|o| !(0.0..=14_400_000.).contains(&o.start_time))
    {
        return Err("Invalid object time".into());
    }
    if c.active("TP") {
        return target_practice(map, c, radius);
    }
    if c.active("CG") {
        generate_circles(map, c)?;
    }
    if c.active("HST") {
        streamline(map, c.value("HST", "MinimumStreamLength") as usize)
    }
    if !c.active("NL") {
        return Ok(());
    }
    let settings = |k| c.value("NL", k);
    let target = settings("Target") as usize;
    let mode = settings("Conversion") as usize;
    let threshold = settings("ShortSliderThreshold");
    let minimum = map
        .control_points
        .timing_points
        .iter()
        .map(|p| p.beat_len)
        .reduce(f64::max)
        .unwrap_or(500.)
        / 1.5;
    let mut out = Vec::new();
    for mut obj in std::mem::take(&mut map.hit_objects) {
        let start = obj.start_time;
        let K::Slider(s) = &mut obj.kind else {
            out.push(obj);
            continue;
        };
        let duration = s.duration();
        let spans = s.span_count();
        if !(1..=1024).contains(&spans)
            || !(0.01..=100_000.).contains(&s.path.curve().dist())
            || duration <= 0.
            || !(start..=14_400_000.).contains(&(start + duration))
            || start < 0.
        {
            return Err("Invalid slider".into());
        }
        let selected = match target {
            1 => duration <= threshold,
            2 => duration > threshold,
            3 => spans > 1,
            _ => true,
        };
        if !selected {
            out.push(obj);
            continue;
        }
        let mut bl = beat(&map.control_points, start);
        if settings("FastPartsSlowingDown") != 0. && bl > 0. {
            while bl < minimum {
                bl *= 2.;
            }
        }
        let mut divisor = settings("BeatDivisor");
        let span = duration / f64::from(spans);
        let quick = spans > 1 && (span <= bl * 4. / divisor || span <= 250.);
        if settings("DeathstreamsSlowingDown") != 0. && duration / bl * divisor >= 16. {
            divisor /= 2.;
        }
        let step = bl / divisor;
        let count = match mode {
            1 => 1,
            2 => 2,
            _ => (((duration + 1.) / step).floor() as usize).saturating_add(1),
        };
        if count > 50_000 - out.len().min(50_000) {
            return Err("Too many converted circles".into());
        }
        if !(step.is_finite() && step > 0.) {
            return Err("Invalid stream interval".into());
        }
        let curve = s.path.curve();
        let delta = curve.position_at(1.);
        for i in 0..count {
            let tail = mode == 2 && i > 0;
            let elapsed = if tail { duration } else { i as f64 * step };
            let progress = (elapsed / duration).min(1.);
            let traversals = progress * f64::from(spans);
            let pos = if mode == 0 && quick && spans >= 8 {
                let (x, y) = (delta.x * 0.5, delta.y * 0.5);
                let (dx, dy) = match i % 4 {
                    0 => (0., 0.),
                    1 => (x - y, y + x),
                    2 => (delta.x, delta.y),
                    _ => (x + y, y - x),
                };
                let mut p = s.pos;
                p.x = (p.x + dx).clamp(radius, 512. - radius);
                p.y = (p.y + dy).clamp(radius, 384. - radius);
                p
            } else {
                let fraction = if mode == 0 && quick {
                    if spans % 2 == 0 {
                        0.
                    } else {
                        progress
                    }
                } else {
                    1. - (traversals % 2. - 1.).abs()
                };
                s.pos + curve.position_at(fraction)
            };
            let samples = if tail {
                s.node_samples.last()
            } else {
                s.node_samples.first()
            }
            .unwrap_or(&obj.samples)
            .clone();
            out.push(HitObject {
                start_time: start + elapsed,
                kind: K::Circle(HitObjectCircle {
                    pos,
                    new_combo: i == 0 && s.new_combo,
                    combo_offset: 0,
                }),
                samples,
            });
        }
    }
    if out.len() > 50_000 {
        return Err("Too many converted objects".into());
    }
    out.sort_by(|a, b| a.start_time.total_cmp(&b.start_time));
    if mode == 0 && target == 0 {
        // Compare original neighbours, even if the earlier one also gets dropped.
        let mut previous = f64::NEG_INFINITY;
        out.retain(|o| {
            let keep = o.start_time - previous > 1.;
            previous = o.start_time;
            keep
        });
    }
    map.hit_objects = out;
    Ok(())
}

// OsuModTargetPractice (ppy, MIT), using the local replay RNG and edge steering.
fn target_practice(map: &mut Beatmap, config: &PlayConfig, radius: f32) -> Result<(), String> {
    use rosu_map::section::hit_objects::hit_samples::{HitSampleDefaultName, HitSampleInfoName};
    use rosu_map::util::Pos;
    let original = &mut map.hit_objects;
    let first = original[0].start_time;
    let end = original
        .iter_mut()
        .map(|o| o.end_time())
        .fold(first, f64::max);
    if !(first..=14_400_000.).contains(&end) {
        return Err("Invalid target duration".into());
    }
    // Extend each break to the next source object. Prefix maxima also cover
    // malformed overlapping breaks without scanning all breaks on each beat.
    let mut breaks: Vec<_> = map
        .breaks
        .iter()
        .map(|b| {
            let i = original.partition_point(|o| o.start_time < b.end_time - 1.);
            (
                b.start_time,
                original.get(i).map_or(f64::INFINITY, |o| o.start_time),
            )
        })
        .collect();
    breaks.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut resume = 0.0_f64;
    for (_, until) in &mut breaks {
        resume = resume.max(*until);
        *until = resume;
    }
    let timing = &map.control_points.timing_points;
    let mut beats = Vec::new();
    for (i, p) in timing.iter().enumerate() {
        let next = timing.get(i + 1).map_or(f64::INFINITY, |p| p.time);
        if !(1.0..=60000.).contains(&p.beat_len) {
            return Err("Invalid target tempo".into());
        }
        let mut n = ((first - 1. - p.time) / p.beat_len).ceil().max(0.);
        loop {
            let at = p.time + n * p.beat_len;
            if at >= next || at > end + 1. {
                break;
            }
            n += 1.;
            let ms = at.floor();
            let b = breaks.partition_point(|&(start, _)| start <= ms + 1.);
            if ms < 0. || ms < first - 1. || b > 0 && ms < breaks[b - 1].1 - 1. {
                continue;
            }
            if beats.len() >= 50000 {
                return Err("Too many target beats".into());
            }
            beats.push((ms, p.beat_len));
        }
    }
    // A close tempo change keeps the later beat.
    let mut later = f64::INFINITY;
    let mut times = Vec::new();
    for (ms, len) in beats.into_iter().rev() {
        if later - ms > len * 0.5 + 1. {
            times.push(ms);
            later = ms;
        }
    }
    if times.is_empty() {
        return Err("No playable beats for Target Practice".into());
    }
    times.reverse();
    let mut cursor = 0;
    let mut group = 0;
    let mut groups = Vec::with_capacity(times.len());
    for &ms in &times {
        let mut changed = false;
        while cursor < original.len() && original[cursor].start_time <= ms + 1. {
            changed |= original[cursor].new_combo();
            cursor += 1;
        }
        if changed && !groups.is_empty() {
            group += 1;
        }
        groups.push(group);
    }
    let mut rng = Layout {
        state: config.seed.ok_or("Missing target seed")?,
        angle: 0.,
        section: 0.,
        flow: 0.,
    };
    let mut direction = TAU * rng.next();
    let mut previous = CENTRE;
    let mut recent = Vec::with_capacity(times.len());
    let mut generated = Vec::with_capacity(times.len());
    for (i, ms) in times.into_iter().enumerate() {
        let fresh = i == 0 || groups[i] != groups[i - 1];
        let mut jump = radius + (333. - radius) * groups[i] as f32 / group.max(1) as f32;
        if fresh {
            jump *= 1.5;
        }
        if map
            .control_points
            .effect_point_at(ms)
            .is_some_and(|p| p.kiai)
        {
            jump *= 1.2;
        }
        jump = jump.min(380.);
        let mut tries = 0;
        let pos = loop {
            direction = edge_angle(previous, direction, 0.75);
            let xy = [
                (previous[0] + jump * direction.cos()).clamp(radius, 512. - radius),
                (previous[1] + jump * direction.sin()).clamp(radius, 384. - radius),
            ];
            if jump < radius * 2.
                || recent
                    .iter()
                    .rev()
                    .take(5)
                    .all(|&p| distance(p, xy) >= radius * 2.)
            {
                break xy;
            }
            tries += 1;
            if tries % 10 == 0 {
                jump *= 0.9;
            }
            direction = TAU * rng.next();
        };
        previous = pos;
        recent.push(pos);
        direction = if groups.get(i + 1) != Some(&groups[i]) {
            TAU * rng.next()
        } else {
            direction + jump / 380. * (TAU * rng.next() - PI)
        };
        let next = original.partition_point(|o| o.start_time < ms);
        let source = (next.saturating_sub(1)..(next + 1).min(original.len()))
            .map(|i| &original[i])
            .min_by(|a, b| {
                (a.start_time - ms)
                    .abs()
                    .total_cmp(&(b.start_time - ms).abs())
            })
            .unwrap();
        let mut samples = match &source.kind {
            K::Slider(s) => s.node_samples.first().unwrap_or(&source.samples).clone(),
            _ => source.samples.clone(),
        };
        if (source.start_time - ms).abs() > 1. {
            samples.retain(|sample| {
                matches!(
                    sample.name,
                    HitSampleInfoName::Default(HitSampleDefaultName::Normal)
                )
            });
        }
        generated.push(HitObject {
            start_time: ms,
            kind: K::Circle(HitObjectCircle {
                pos: Pos::new(pos[0], pos[1]),
                new_combo: fresh,
                combo_offset: 0,
            }),
            samples,
        });
    }
    map.hit_objects = generated;
    Ok(())
}
// Local adaptation of OsuModCircleGeneration. Count measures circles only.
// Keep each square inside the field and never extend practice past the last note.
fn generate_circles(map: &mut Beatmap, c: &PlayConfig) -> Result<(), String> {
    use rosu_map::section::hit_objects::{
        hit_samples::HitSampleInfo, HitObjectSlider, PathControlPoint, PathType, SliderPath,
    };
    use rosu_map::util::Pos;

    let get = |key| c.value("CG", key);
    let partial = get("FullMap") == 0.;
    let divisor = get("Divisor");
    let side = get("Distance") as f32;
    let shift = get("BreakDistance") as f32;
    let increasing = get("Increasing") != 0.;
    let breaks = increasing || get("Break") != 0.;
    let mut interval = if increasing {
        3
    } else {
        get("BreakInterval") as usize
    };
    let spans = get("BreakObjects") as i32;
    let kick = get("Kickslider") != 0.;
    let limit = if partial { get("Count") as usize } else { 0 };
    let mut time = map.hit_objects[0].start_time;
    let last = map.hit_objects.last().unwrap().start_time;
    if partial {
        time += get("Offset") * beat(&map.control_points, time) / divisor;
    }
    let corners = [
        Pos::default(),
        Pos::new(side, 0.),
        Pos::new(side, side),
        Pos::new(0., side),
    ];
    let mut origin = Pos::default();
    let mut out = Vec::new();
    let mut run = 0;
    let mut count = 0;
    let normal = vec![HitSampleInfo::new(HitSampleInfo::HIT_NORMAL, None, 0, 100)];
    while time <= last + 0.0001 {
        if out.len() >= 50_000 {
            return Err("Too many generated objects".into());
        }
        let pos = origin + corners[count % 4];
        out.push(HitObject {
            start_time: time,
            kind: K::Circle(HitObjectCircle {
                pos,
                new_combo: count % 4 == 0,
                combo_offset: 0,
            }),
            samples: normal.clone(),
        });
        count += 1;
        if count == limit {
            break;
        }
        let step = beat(&map.control_points, time) / divisor;
        if !step.is_finite() || step <= 0. {
            return Err("Invalid generation interval".into());
        }
        time += step;
        run += 1;
        if breaks && run == interval {
            run = 0;
            if increasing {
                interval += 1;
            }
            let duration = step * f64::from(spans);
            if kick && time + duration <= last + 0.0001 {
                // A fixed duration per span keeps the next circle on the subdivision.
                let length = (100. * map.slider_multiplier / divisor).min(512.);
                let path = SliderPath::new(
                    map.mode,
                    vec![
                        PathControlPoint {
                            pos: Pos::default(),
                            path_type: Some(PathType::LINEAR),
                        },
                        PathControlPoint::new(Pos::new(length as f32, 0.)),
                    ],
                    Some(length),
                );
                out.push(HitObject {
                    start_time: time,
                    kind: K::Slider(HitObjectSlider {
                        pos: Pos::new((pos.x + side).min(512. - length as f32), pos.y),
                        new_combo: false,
                        combo_offset: 0,
                        path,
                        node_samples: vec![normal.clone(); spans as usize + 1],
                        repeat_count: spans - 1,
                        velocity: length / step,
                    }),
                    samples: normal.clone(),
                });
                time += step;
            } else if !increasing {
                origin += Pos::new(shift, shift);
                if origin.x + side > 512. || origin.y + side > 384. {
                    origin = Pos::default();
                }
            }
            time += duration;
        }
    }
    if out.is_empty() {
        return Err("Circle Generation offset exceeds map length".into());
    }
    if out.len() > 50_000 {
        return Err("Too many generated objects".into());
    }
    map.hit_objects = out;
    map.breaks.clear();
    Ok(())
}

fn matches_step(gap: f64, step: f64) -> bool {
    step > 0. && (gap - step).abs() <= (step * 0.12).min((step * 0.1).clamp(3., 10.))
}
fn run_length(objects: &[HitObject], timing: &ControlPoints) -> usize {
    let mut divisor = None;
    let mut previous = (0., 0.);
    for (i, pair) in objects.windows(2).enumerate() {
        if !pair.iter().all(|o| matches!(o.kind, K::Circle(_))) {
            return i + 1;
        }
        let gap = pair[1].start_time - pair[0].start_time;
        let (time, bl) = timing
            .timing_point_at(pair[0].start_time + gap / 2.)
            .map_or((0., 500.), |p| (p.time, p.beat_len));
        if divisor.is_none_or(|d: f64| !matches_step(gap, bl / d)) {
            if divisor.is_some() && (time == previous.0 || !matches_step(gap, previous.1)) {
                return i + 1;
            }
            divisor = [4., 6., 8.].into_iter().find(|d| matches_step(gap, bl / d));
        }
        let Some(d) = divisor else { return i + 1 };
        previous = (time, bl / d);
    }
    objects.len()
}
fn streamline(map: &mut Beatmap, mut minimum: usize) {
    let mut remaining = &map.hit_objects[..];
    let mut runs = Vec::new();
    let mut counts = [0; 7];
    while !remaining.is_empty() {
        let n = run_length(remaining, &map.control_points);
        if (3..=6).contains(&n) {
            counts[n] += 1;
        }
        runs.push(n);
        remaining = &remaining[n..];
    }
    if minimum == 0 {
        minimum = (3..=6).rev().max_by_key(|&i| counts[i]).unwrap() + 1;
    }
    let mut input = std::mem::take(&mut map.hit_objects).into_iter();
    for n in runs {
        let mut pending = None;
        for (i, mut o) in input.by_ref().take(n).enumerate() {
            if let K::Circle(circle) = &mut o.kind {
                if n >= minimum && i % 2 == 1 && i + 1 < n {
                    if circle.new_combo {
                        pending = Some(circle.combo_offset);
                    }
                    continue;
                }
                if let Some(offset) = pending.take() {
                    if !circle.new_combo {
                        circle.new_combo = true;
                        circle.combo_offset = offset;
                    }
                }
            }
            map.hit_objects.push(o);
        }
    }
}

type Point = [f32; 2];
const CENTRE: Point = [256., 192.];

fn move_object(o: &mut Object, checks: &mut [(f64, Point)], target: Point, flip: bool) {
    let mut delta = [target[0] - o.pos[0], target[1] - o.pos[1]];
    let reflect = |p: Point| {
        if flip {
            [2. * o.pos[0] - p[0], p[1]]
        } else {
            p
        }
    };
    // Keep the entire path in view whenever it fits without distortion.
    for (axis, limit) in [512., 384.].into_iter().enumerate() {
        let (mut lo, mut hi) = (0. - o.pos[axis], limit - o.pos[axis]);
        if let Kind::Slider { path, .. } = &o.kind {
            for p in path.iter() {
                let v = reflect(*p)[axis];
                lo = lo.max(-v);
                hi = hi.min(limit - v);
            }
        }
        delta[axis] = if lo <= hi {
            delta[axis].clamp(lo, hi)
        } else {
            (lo + hi) / 2.
        };
    }
    let shift = |p: &mut Point| {
        *p = reflect(*p);
        p[0] += delta[0];
        p[1] += delta[1];
    };
    if let Kind::Slider {
        path,
        tick_positions,
        ..
    } = &mut o.kind
    {
        std::sync::Arc::make_mut(path).iter_mut().for_each(shift);
        tick_positions.iter_mut().for_each(shift);
        for (_, p) in checks {
            shift(p)
        }
    }
    o.pos[0] += delta[0];
    o.pos[1] += delta[1];
}

fn edge_angle(from: Point, angle: f32, ratio: f32) -> f32 {
    let x = CENTRE[0] - from[0];
    let y = CENTRE[1] - from[1];
    let border = ((x.abs() - 64.) / 192.).max((y.abs() - 48.) / 144.).max(0.);
    let mut diff = y.atan2(x) - angle;
    if diff > PI {
        diff -= TAU;
    }
    if diff < -PI {
        diff += TAU;
    }
    angle + diff * (border * ratio).min(1.)
}

// Local transformation v1. Keep generator and draw order stable for saved replays.
struct Layout {
    state: u64,
    angle: f32,
    section: f32,
    flow: f32,
}
impl Layout {
    fn next(&mut self) -> f32 {
        self.state = self
            .state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.state >> 40) as f32 / 16777216.
    }
    fn offset(&mut self, sharp: f32) -> f32 {
        (-2. * (1. - self.next()).ln()).sqrt() * (TAU * self.next()).sin() * 0.002 * (15. - sharp)
            / 8.
    }
    // OsuModRandom switches flow after non-trivial combos and starts sections
    // on downbeats. Keep this draw order independent of Random V2.
    fn random_turn(
        &mut self,
        sharp: f32,
        prior: &[Object],
        timing: &ControlPoints,
        dist: &mut f32,
        slider: bool,
    ) -> (f32, f32, bool) {
        let combo = prior.len() >= 2
            && prior[prior.len() - 2].number >= 3
            && prior.last().unwrap().number == 1;
        let section = prior.last().is_none_or(|o| {
            let (origin, len, beats) =
                timing.timing_point_at(o.start).map_or((0., 500., 4.), |p| {
                    (
                        p.time,
                        p.beat_len,
                        f64::from(p.time_signature.numerator.get()),
                    )
                });
            let phase = (o.start - origin + 1.).abs();
            (combo && self.next() < 0.6)
                || phase % (len * beats) < 2.
                || (phase % len < 2. && self.next() < 0.4)
        });
        if section {
            self.section = self.offset(sharp) * 0.4;
            self.flow = -self.flow;
        }
        let flip = slider && self.next() < 0.5;
        if prior.is_empty() {
            *dist = self.next() * 192.;
            return (self.next() * TAU - PI, 0.5, flip);
        }
        (self.target_angle(sharp, combo, *dist), 0.5, flip)
    }

    fn turn(
        &mut self,
        c: &PlayConfig,
        stream: bool,
        combo: bool,
        first: bool,
        dist: &mut f32,
    ) -> f32 {
        let setting = |key| c.value("RDV2", key) as f32;
        let sharp = setting(if stream {
            "StreamAngleSharpness"
        } else {
            "AngleSharpness"
        });
        if first || combo {
            self.section = self.offset(sharp);
            self.flow = -self.flow;
        }
        if first {
            *dist = self.next() * 192.;
            return self.next() * TAU - PI;
        }
        if *dist <= 10. && setting("RemoveStacks") != 0. {
            *dist += 50.;
        }
        *dist *= if stream {
            setting("StreamDistanceMultiplier")
        } else {
            setting("AimDistanceMultiplier").powf(1. - *dist / 640.)
        };
        *dist = dist.min(640.);
        self.target_angle(sharp, combo, *dist)
    }
    fn target_angle(&mut self, sharp: f32, combo: bool, dist: f32) -> f32 {
        let mut offset = (self.section + self.offset(sharp)) * dist;
        if combo && self.next() < 0.6 {
            self.flow = -self.flow;
            offset += self.offset(sharp) * (640. - dist);
        }
        let x = sharp * 10. - 70.;
        let y = (1. - sharp / 10.) * 0.25 - 0.075;
        let turn =
            PI - (2.16 / (1. + 200. * (0.036 * (dist - 310. + 2. * x)).exp()) + 0.5 + offset + y);
        (self.angle + turn * self.flow)
            .sin()
            .atan2((self.angle + turn * self.flow).cos())
    }
}

pub(super) fn reposition(
    objects: &mut [Object],
    checks: &mut [Vec<(f64, Point)>],
    timing: &ControlPoints,
    c: &PlayConfig,
) {
    let first = objects[0].start;
    let duration = objects.last().unwrap().end - first;
    let fast = |pair: &[Object]| {
        let gap = pair[1].start - pair[0].start;
        pair.iter().all(|o| matches!(o.kind, Kind::Circle))
            && gap > 0.
            && gap <= beat(timing, pair[0].start) / 2.
    };
    let mut layout = Layout {
        state: c.seed.unwrap_or_default(),
        angle: 0.,
        section: 0.,
        flow: 1.,
    };
    for code in ["RD", "RDV2", "SA", "SOT"] {
        if !c.active(code) {
            continue;
        }
        let setting = |key| c.value(code, key) as f32;
        let spacing_v2 = c.transformation_version >= 2 && matches!(code, "SA" | "SOT");
        let mut before = CENTRE;
        let mut after = CENTRE;
        for i in 0..objects.len() {
            let o = &objects[i];
            if matches!(o.kind, Kind::Spinner) {
                before = CENTRE;
                after = CENTRE;
                continue;
            }
            let original_end = slider_position(o, o.end);
            let original = distance(o.pos, before);
            let mut dist = original;
            let (angle, ratio, flip) = if code == "RD" {
                layout.random_turn(
                    setting("AngleSharpness"),
                    &objects[..i],
                    timing,
                    &mut dist,
                    matches!(o.kind, Kind::Slider { .. }),
                )
            } else if code == "RDV2" {
                let interval = beat(timing, o.start) / c.value(code, "Divisor");
                let stream = i == 0
                    || i + 1 == objects.len()
                    || objects[i + 1].start - o.start + 1. < interval
                    || o.start - objects[i - 1].start + 1. < interval;
                let flip = matches!(o.kind, Kind::Slider { .. }) && layout.next() < 0.5;
                (
                    layout.turn(c, stream, o.number == 1, i == 0, &mut dist),
                    0.5,
                    flip,
                )
            } else {
                let spacing = if code == "SA" {
                    setting("ObjectSpacing")
                } else {
                    let t = if duration > 0. {
                        ((o.start - first) / duration) as f32
                    } else {
                        0.
                    };
                    setting("StartSpacing") + (setting("EndSpacing") - setting("StartSpacing")) * t
                };
                dist *= spacing.powf(if spacing >= 1. {
                    1. - original / 640.
                } else {
                    original / 640.
                });
                let cap = setting("MaximumJumpDistance");
                if cap > 0. && i > 0 && !matches!(objects[i - 1].kind, Kind::Spinner) {
                    let stream = fast(&objects[i - 1..=i])
                        && ((i > 1 && fast(&objects[i - 2..i]))
                            || (i + 1 < objects.len() && fast(&objects[i..=i + 1])));
                    if !stream {
                        dist = dist.min(cap);
                    }
                }
                // ClampOnly computes spacing from the original jump, but uses
                // the repositioned slider end for the following direction.
                let anchor =
                    if spacing_v2 && i > 0 && matches!(objects[i - 1].kind, Kind::Slider { .. }) {
                        after
                    } else {
                        before
                    };
                let original = if spacing_v2 {
                    distance(o.pos, anchor)
                } else {
                    original
                };
                if original == dist && anchor == after {
                    before = original_end;
                    after = original_end;
                    continue;
                }
                let ratio = if original > 0. {
                    0.5 * (dist / original - 1.).abs().min(1.)
                } else {
                    0.
                };
                (
                    (o.pos[1] - anchor[1]).atan2(o.pos[0] - anchor[0]),
                    ratio,
                    false,
                )
            };
            let direction = edge_angle(after, angle, ratio);
            let target = [
                after[0] + dist * direction.cos(),
                after[1] + dist * direction.sin(),
            ];
            let o = &mut objects[i];
            move_object(o, &mut checks[i], target, flip);
            before = original_end;
            after = slider_position(o, o.end);
            layout.angle = direction;
        }
    }
}

// OsuModDecoyCircles, OsuModBeatmapVariant (Ritsu, ppy MIT).
pub(super) fn decoys(objects: &mut [Object], points: &ControlPoints, c: &PlayConfig) {
    if !c.active("DCY") {
        return;
    }
    let interval = c.value("DCY", "interval_beats");
    let spacing = c.value("DCY", "minimum_note_spacing");
    let mut eligible = f64::NEG_INFINITY;
    let radius = 54.4;
    let step = radius * 2. + 4.;
    for i in 0..objects.len() {
        let o = &objects[i];
        if !matches!(o.kind, Kind::Circle) || o.start < eligible {
            continue;
        }
        let prev = i.checked_sub(1).map(|j| &objects[j]);
        let next = objects.get(i + 1);
        let length = beat(points, o.start);
        if prev.is_some_and(|p| o.start - p.end + 1. < spacing * length)
            || next.is_some_and(|p| p.start - o.start + 1. < spacing * length)
        {
            continue;
        }
        let position = (0..8).find_map(|k| {
            let (sn, cs) = (k as f32 * PI / 4.).sin_cos();
            let pos = [o.pos[0] + step * cs, o.pos[1] + step * sn];
            ((radius..=512. - radius).contains(&pos[0])
                && (radius..=384. - radius).contains(&pos[1])
                && prev.is_none_or(|p| distance(pos, slider_position(p, p.end)) >= step)
                && next.is_none_or(|p| distance(pos, p.pos) >= step))
            .then_some(pos)
        });
        if position.is_some() {
            eligible = o.start + length * interval;
            objects[i].decoy = position;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Chart, Path, PathBuf};
    const SLIDERS: &str = "100,100,1000,2,0,L|300:100,1,200,2|8\n120,200,3000,2,0,L|220:200,2,100";
    fn build(rows: &str, config: &PlayConfig) -> Chart {
        let source=format!("osu file format v14\n[General]\nAudioFilename: test.mp3\n[Difficulty]\nHPDrainRate:5\nCircleSize:5\nOverallDifficulty:5\nApproachRate:5\nSliderMultiplier:1\nSliderTickRate:1\n[TimingPoints]\n0,500,4,2,0,100,1,0\n[HitObjects]\n{rows}\n");
        Chart::parse_with_config(
            Path::new("x.osu"),
            source.as_bytes(),
            Some((PathBuf::new(), None)),
            config,
        )
        .unwrap()
    }
    #[test]
    fn target_practice_tracks_beats_breaks_and_seed() {
        let mut config = enabled("TP");
        config.seed = None;
        assert!(config.validate().is_err());
        config.seed = Some(123);
        let rows = "100,100,1000,1,0\n250,200,1700,1,0\n150,200,3500,5,0\n400,100,4000,1,0";
        let a = build(rows, &config);
        assert!(a.preempt > 1200.);
        assert_eq!(a.objects.len(), 7);
        let positions = |c: &Chart| c.objects.iter().map(|o| o.pos).collect::<Vec<_>>();
        assert_eq!(positions(&a), positions(&build(rows, &config)));
        config.seed = Some(124);
        assert_ne!(positions(&a), positions(&build(rows, &config)));
        let source=format!("osu file format v14\n[Events]\n2,1800,3000\n[TimingPoints]\n0,500,4,2,0,100,1,0\n3500,250,4,2,0,100,1,0\n[HitObjects]\n{rows}\n");
        let mut map = Beatmap::from_bytes(source.as_bytes()).unwrap();
        target_practice(&mut map, &config, 32.).unwrap();
        assert_eq!(
            map.hit_objects
                .iter()
                .map(|o| o.start_time)
                .collect::<Vec<_>>(),
            [1000., 1500., 3500., 3750., 4000.]
        );
    }
    fn enabled(code: &str) -> PlayConfig {
        let mut config = PlayConfig::standard(0);
        config.toggle(code);
        config
    }
    #[test]
    fn combo_appears_together_but_timing_colours_keep_individual_beats() {
        use crate::Game;
        let mut c = enabled("FR");
        c.toggle("SY");
        let map = build(
            "100,100,2000,1,0\n200,100,2250,1,0\n300,100,2375,1,0\n150,200,2500,5,0",
            &c,
        );
        let mut g = Game::prepared(&map);
        g.prepare_objects(&map, 799.);
        assert!(g.visible_objects().is_empty());
        g.prepare_objects(&map, 800.);
        let objects = g.visible_objects();
        assert_eq!(objects.len(), 3);
        assert_eq!(objects[0].map_colour, Some([255; 3]));
        assert_eq!(objects[1].map_colour, Some([237, 17, 33]));
        assert_eq!(objects[2].map_colour, Some([102, 204, 255]));
        g.prepare_objects(&map, 1300.);
        assert_eq!(g.visible_objects().len(), 4);
    }
    #[test]
    fn roll_judges_screen_coordinates_and_preserves_input() {
        use crate::{Frame, Game};
        let mut c = enabled("BR");
        c.set_value("BR", "spin_speed", 10.);
        for (direction, y) in [(0., 267.), (1., 117.)] {
            c.set_value("BR", "direction", direction);
            let map = build("356,192,1500,1,0", &c);
            let mut g = Game::prepared(&map);
            let sample = Frame {
                ms: 1500.,
                pos: [256., y],
                keys: 1,
            };
            g.step(&map, sample);
            assert_eq!(g.stats.n300, 1);
            assert_eq!(g.input, sample);
        }
    }
    #[test]
    fn decoy_is_optional_and_cannot_be_hit_twice() {
        use crate::{Frame, Game};
        let map = build(
            "200,192,1000,1,0\n200,192,2000,1,0\n200,192,5000,1,0",
            &enabled("DCY"),
        );
        let pos = map.objects[0].decoy.unwrap();
        assert!(map.objects[1].decoy.is_none());
        assert!(map.objects[2].decoy.is_some());
        let mut g = Game::prepared(&map);
        for (ms, keys) in [(980., 1), (981., 0), (982., 1), (983., 0)] {
            g.step(&map, Frame { ms, pos, keys });
        }
        assert_eq!(g.stats.misses, 1);
        g.step(
            &map,
            Frame {
                ms: 1000.,
                pos: map.objects[0].pos,
                keys: 1,
            },
        );
        assert_eq!(g.stats.n300, 1);
        assert_eq!(g.stats.combo, 1);
    }
    #[test]
    fn moving_head_is_judged_at_rendered_position() {
        use crate::{Frame, Game};
        let map = build("100,100,1000,1,0", &enabled("TR"));
        let mut g = Game::prepared(&map);
        let mut frame = Frame {
            ms: 750.,
            pos: [100., 100.],
            keys: 1,
        };
        frame.pos = map.project(&map.objects[0], frame).point(frame.pos);
        assert!(distance(frame.pos, map.objects[0].pos) > map.radius);
        g.step(&map, frame);
        assert_eq!(g.stats.misses, 1);
    }
    #[test]
    fn difficulty_and_mirror_preserve_source() {
        let nm = build(SLIDERS, &PlayConfig::standard(0));
        let mut c = enabled("DA");
        c.set_value("DA", "CS", 6.);
        c.set_value("DA", "AR", 5.5);
        c.toggle("MR");
        c.set_value("MR", "Reflection", 2.);
        let map = build(SLIDERS, &c);
        assert_eq!(map.config, c);
        assert_eq!(map.id, nm.id);
        assert_eq!(map.windows(), nm.windows());
        assert_eq!(map.da_multiplier, 0.375);
        assert!(map.radius < nm.radius && map.preempt < nm.preempt);
        assert_eq!(map.objects[0].pos, [412., 284.]);
        assert_eq!(map.checks[0].last().unwrap().1, [212., 284.]);
    }
    #[test]
    fn reverse_only_single_spans_and_swap_node_samples() {
        let nm = build(SLIDERS, &PlayConfig::standard(0));
        let reversed = build(SLIDERS, &enabled("RSL"));
        assert_eq!(reversed.objects[0].pos, [300., 100.]);
        assert_eq!(reversed.checks[0].last().unwrap().1, [100., 100.]);
        assert_eq!(reversed.checks[1], nm.checks[1]);
        assert_eq!(reversed.samples[0][0].last().unwrap().layer, 3);
        assert_eq!(reversed.samples[0].last().unwrap().last().unwrap().layer, 1);
    }
    #[test]
    fn no_sliding_rebuilds_combos_checks_and_duration() {
        let mut c = enabled("NL");
        let streams = build(SLIDERS, &c);
        assert_eq!(streams.objects.len(), 18);
        assert_eq!(streams.objects[1].start, 1125.);
        assert_eq!(streams.objects[1].pos, [125., 100.]);
        assert!(streams.checks.iter().all(Vec::is_empty));
        assert_eq!(streams.samples.len(), 18);
        c.set_value("NL", "Conversion", 2.);
        c.set_value("NL", "Target", 3.);
        let selective = build(SLIDERS, &c);
        assert_eq!(selective.objects.len(), 3);
        assert!(!selective.checks[0].is_empty());
        assert_eq!(selective.objects[2].start, 4000.);
        c.set_value("NL", "Conversion", 1.);
        assert_eq!(build(SLIDERS, &c).info.duration_ms, 3000.);
    }
    #[test]
    fn streamline_transfers_combo_and_keeps_final_circle() {
        let rows="20,80,1000,1,0\n50,80,1124,5,0\n80,80,1251,1,0\n110,80,1375,1,0\n140,80,1500,1,0\n170,80,1625,1,0";
        let mut c = enabled("HST");
        // Auto sets the threshold one above the map's most common burst (6).
        assert_eq!(build(rows, &c).objects.len(), 6);
        c.set_value("HST", "MinimumStreamLength", 6.);
        let map = build(rows, &c);
        assert_eq!(
            map.objects.iter().map(|o| o.start).collect::<Vec<_>>(),
            [1000., 1251., 1500., 1625.]
        );
        assert_eq!(map.objects[1].number, 1);
    }
    #[test]
    fn spacing_caps_jumps_and_ramps_from_first_note() {
        let rows = "256,192,1000,1,0\n300,192,2000,1,0\n360,192,3000,1,0";
        let mut c = enabled("SA");
        c.set_value("SA", "ObjectSpacing", 1.5);
        let spaced = build(SLIDERS, &c);
        for (o, checks) in spaced.objects.iter().zip(&spaced.checks) {
            for &(time, p) in checks {
                assert!(distance(slider_position(o, time), p) < 0.01);
            }
        }
        c.set_value("SA", "ObjectSpacing", 1.);
        c.set_value("SA", "MaximumJumpDistance", 25.);
        assert_eq!(build(rows, &c).objects[2].pos, [306., 192.]);
        c.toggle("SOT");
        assert!(!c.active("SA"));
        let map = build(rows, &c);
        assert_eq!(map.objects[0].pos, CENTRE);
        assert!(map.objects[2].pos[0] > 360.);
    }
    #[test]
    fn random_seed_repeats_geometry_and_judgement_positions() {
        let mut c = enabled("RDV2");
        c.seed = None;
        assert!(c.validate().is_err());
        c.seed = Some(0);
        let a = build(SLIDERS, &c);
        assert_eq!(a.checks, build(SLIDERS, &c).checks);
        c.seed = Some(2);
        assert_ne!(a.checks, build(SLIDERS, &c).checks);
        for (o, checks) in a.objects.iter().zip(&a.checks) {
            for &(time, p) in checks {
                assert!(distance(slider_position(o, time), p) < 0.01);
            }
        }
    }
    #[test]
    fn generation_follows_tempo_and_rebuilds_combos() {
        let map = build(
            "0,0,1000,1,0\n0,0,1900,1,0\n[TimingPoints]\n1500,400,4,2,0,100,1,0",
            &enabled("CG"),
        );
        assert_eq!(
            map.objects.iter().map(|o| o.start).collect::<Vec<_>>(),
            [1000., 1250., 1500., 1700., 1900.]
        );
        assert_eq!(
            map.objects.iter().map(|o| o.pos).collect::<Vec<_>>(),
            [[0., 0.], [50., 0.], [50., 50.], [0., 50.], [0., 0.]]
        );
        assert_eq!(map.objects[4].number, 1);
        assert!(map.objects.iter().all(|o| matches!(o.kind, Kind::Circle)));
    }

    #[test]
    fn generation_limits_circles_and_fills_breaks() {
        let mut c = enabled("CG");
        for (k, v) in [
            ("FullMap", 0.),
            ("Offset", 1.),
            ("Count", 3.),
            ("Break", 1.),
            ("BreakInterval", 2.),
            ("BreakObjects", 2.),
        ] {
            c.set_value("CG", k, v);
        }
        let m = build(SLIDERS, &c);
        assert_eq!(m.objects.len(), 3);
        assert_eq!(m.objects[0].start, 1250.);
        assert_eq!(m.objects[2].start, 2250.);
        assert_eq!(m.objects[2].pos, [100., 100.]);
        c.set_value("CG", "Kickslider", 1.);
        let m = build(SLIDERS, &c);
        assert_eq!(m.objects.len(), 4);
        assert_eq!(
            (m.objects[2].start, m.objects[2].end, m.objects[3].start),
            (1750., 2250., 2500.)
        );
        assert_eq!(m.checks[2].len(), 2);
        assert_eq!(m.samples[2].len(), 3);
        assert!(m.samples[2].iter().all(|s| s.len() == 1));
        c.set_value("CG", "Increasing", 1.);
        c.set_value("CG", "Count", 4.);
        let m = build(SLIDERS, &c);
        assert_eq!(m.objects[3].start, 2000.);
        assert!(matches!(m.objects[3].kind, Kind::Slider { repeats: 2, .. }));
    }

    #[test]
    fn generation_rejects_empty_or_oversized_patterns() {
        let mut c = enabled("CG");
        let mut m = Beatmap::from_bytes(b"[HitObjects]\n0,0,1000,1,0\n0,0,14400000,1,0").unwrap();
        assert!(generate_circles(&mut m, &c).is_err());
        m.hit_objects.truncate(1);
        c.set_value("CG", "FullMap", 0.);
        c.set_value("CG", "Offset", 1.);
        assert!(generate_circles(&mut m, &c).is_err());
    }

    #[test]
    fn original_random_is_seeded_and_distinct_from_v2() {
        let mut c = enabled("RD");
        c.seed = None;
        assert!(c.validate().is_err());
        c.seed = Some(42);
        let map = build(SLIDERS, &c);
        assert_eq!(map.checks, build(SLIDERS, &c).checks);
        for (o, checks) in map.objects.iter().zip(&map.checks) {
            for &(time, p) in checks {
                assert!(distance(slider_position(o, time), p) < 0.01);
            }
        }
        c.seed = Some(1);
        assert_ne!(map.checks, build(SLIDERS, &c).checks);
        c.seed = Some(42);
        c.set_value("RD", "AngleSharpness", 1.);
        assert_ne!(map.checks, build(SLIDERS, &c).checks);
        c.toggle("RDV2");
        assert!(!c.active("RD"));
        c.seed = Some(42);
        assert_ne!(map.checks, build(SLIDERS, &c).checks);
    }
}
