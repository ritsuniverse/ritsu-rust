pub use ritsu_contracts::*;
use rosu_map::{
    section::{
        general::GameMode,
        hit_objects::{HitObjectKind, SliderEventType, SliderEventsIter},
    },
    Beatmap,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub struct Chart {
    pub info: MapInfo,
    pub audio: PathBuf,
    pub id: String,
    pub objects: Vec<Object>,
    pub radius: f32,
    pub preempt: f64,
    od: f64,
    checks: Vec<Vec<(f64, [f32; 2])>>,
}

impl Chart {
    pub fn load(file: &Path) -> Result<Self, String> {
        if file.metadata().map_err(|e| e.to_string())?.len() > 8_000_000 {
            return Err("Map too large".into());
        }
        let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
        let id = blake3::hash(&bytes).to_hex().to_string();
        let map = Beatmap::from_bytes(&bytes).map_err(|e| e.to_string())?;
        if map.mode != GameMode::Osu || map.hit_objects.is_empty() || map.hit_objects.len() > 50000
        {
            return Err("Expected a standard difficulty (1–50,000 objects)".into());
        }
        let raw = String::from_utf8_lossy(&bytes);
        let rows = raw
            .split_once("[HitObjects]")
            .ok_or("Missing HitObjects")?
            .1
            .lines()
            .map(str::trim)
            .take_while(|l| !l.starts_with('['))
            .filter(|l| !l.is_empty() && !l.starts_with("//"))
            .count();
        if rows != map.hit_objects.len() {
            return Err("Malformed hit object".into());
        }
        let base = file
            .parent()
            .ok_or("Missing folder")?
            .canonicalize()
            .map_err(|e| e.to_string())?;
        let rel = Path::new(&map.audio_file);
        if rel.components().any(|c| {
            !matches!(
                c,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        }) {
            return Err("Invalid audio path".into());
        }
        let audio = base
            .join(rel)
            .canonicalize()
            .map_err(|_| format!("Missing audio: {}", map.audio_file))?;
        if !audio.starts_with(&base) || !audio.is_file() {
            return Err("Audio must be within the map folder".into());
        }
        let mut objects = vec![];
        let mut checks = vec![];
        let mut duration: f64 = 0.;
        let mut budget = 2_000_000usize;
        for (i, mut h) in map.hit_objects.into_iter().enumerate() {
            let start = h.start_time;
            let end = h.end_time();
            if !(0.0..=14_400_000.).contains(&start) || !(start..=14_400_000.).contains(&end) {
                return Err("Invalid object time".into());
            }
            duration = duration.max(end);
            let mut points = vec![];
            let (pos, kind) = match h.kind {
                HitObjectKind::Circle(c) => ([c.pos.x, c.pos.y], Kind::Circle),
                HitObjectKind::Spinner(_) => ([256., 192.], Kind::Spinner),
                HitObjectKind::Slider(mut s) => {
                    let spans = s.span_count();
                    let curve = s.path.curve();
                    let len = curve.dist();
                    if !(1..=1024).contains(&spans)
                        || !(0.01..=100_000.).contains(&len)
                        || end <= start
                    {
                        return Err("Invalid slider".into());
                    }
                    let at = |p| {
                        let v = curve.position_at(p);
                        [v.x + s.pos.x, v.y + s.pos.y]
                    };
                    let n = ((len / 3.).ceil() as usize).clamp(2, 2048);
                    budget = budget.checked_sub(n).ok_or("Too many slider samples")?;
                    let path = (0..=n).map(|j| at(j as f64 / n as f64)).collect();
                    let beat = map
                        .control_points
                        .timing_point_at(start)
                        .map_or(500., |v| v.beat_len);
                    let dist = if map.format_version < 8 {
                        100. * map.slider_multiplier
                    } else {
                        s.velocity * beat
                    };
                    let tick = dist / map.slider_tick_rate;
                    if !tick.is_finite() || tick < 0.5 || len / tick * spans as f64 > 20000. {
                        return Err("Invalid tick density".into());
                    }
                    let mut tick_positions = vec![];
                    for e in SliderEventsIter::new(
                        start,
                        (end - start) / spans as f64,
                        s.velocity,
                        tick,
                        len,
                        spans,
                        &mut vec![],
                    ) {
                        if matches!(
                            e.kind,
                            SliderEventType::Tick | SliderEventType::Repeat | SliderEventType::Tail
                        ) {
                            budget = budget.checked_sub(1).ok_or("Too many ticks")?;
                            let p = at(e.path_progress);
                            if e.span_idx == 0 && e.kind == SliderEventType::Tick {
                                tick_positions.push(p)
                            }
                            points.push((e.time, p));
                        }
                    }
                    (
                        [s.pos.x, s.pos.y],
                        Kind::Slider {
                            path,
                            repeats: spans as u32,
                            tick_positions,
                        },
                    )
                }
                _ => return Err("Unsupported object".into()),
            };
            objects.push(Object {
                pos,
                start,
                end,
                kind,
                number: i + 1,
            });
            checks.push(points);
        }
        let ar = map.approach_rate.clamp(0., 10.) as f64;
        let info = MapInfo {
            title: map.title,
            artist: map.artist,
            creator: map.creator,
            version: map.version,
            duration_ms: duration,
            count: objects.len(),
            best: 0,
        };
        Ok(Self {
            audio,
            id,
            info,
            objects,
            checks,
            radius: 54.4 - 4.48 * map.circle_size.clamp(0., 10.),
            od: map.overall_difficulty.clamp(0., 10.) as f64,
            preempt: 1200. - (ar - 5.) * if ar > 5. { 150. } else { 120. },
        })
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct Frame {
    pub ms: f64,
    pub pos: [f32; 2],
    pub keys: u8,
}
#[derive(Default)]
struct State {
    head: bool,
    done: bool,
    next: usize,
    collected: usize,
    rotation: f32,
}
#[derive(Default)]
pub struct Game {
    pub stats: Stats,
    pub input: Frame,
    pub last: Option<([f32; 2], u32, f64)>,
    pub sounds: u32,
    first: usize,
    states: Vec<State>,
    pub trace: Vec<(usize, u32)>,
}
fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
impl Game {
    pub fn visible<'a>(&'a self, c: &'a Chart, now: f64) -> impl Iterator<Item = &'a Object> {
        c.objects
            .iter()
            .enumerate()
            .skip(self.first)
            .take_while(move |(_, o)| o.start <= now + c.preempt)
            .filter_map(|(i, o)| (!self.states[i].done).then_some(o))
    }
    pub fn step(&mut self, c: &Chart, f: Frame) {
        if self.states.is_empty() {
            self.states.resize_with(c.objects.len(), State::default)
        }
        let mut press = f.keys & !self.input.keys != 0;
        // Match OsuHitWindows.SetDifficulty in the pinned C# reference.
        let window = |base: f64, slope: f64| (base - slope * c.od).floor() - 0.5;
        let win = window(200., 10.);
        for i in self.first..c.objects.len() {
            let o = &c.objects[i];
            if o.start > f.ms + win {
                break;
            }
            let s = &mut self.states[i];
            if s.done {
                continue;
            }
            let delta = (f.ms - o.start).abs();
            let mut result = None;
            if !s.head
                && !matches!(o.kind, Kind::Spinner)
                && press
                && delta <= win
                && distance(f.pos, o.pos) <= c.radius
            {
                press = false;
                s.head = true;
                s.collected += 1;
                if matches!(o.kind, Kind::Circle) {
                    result = Some(if delta <= window(80., 6.) {
                        300
                    } else if delta <= window(140., 8.) {
                        100
                    } else {
                        50
                    })
                } else {
                    self.sounds += 1
                }
            }
            match o.kind {
                Kind::Circle if f.ms > o.start + win => result = Some(0),
                Kind::Slider { .. } => {
                    let checks = &c.checks[i];
                    while let Some(&(time, p)) = checks.get(s.next) {
                        if time > f.ms {
                            break;
                        }
                        let sample = if time == f.ms { f } else { self.input };
                        if sample.keys != 0 && distance(sample.pos, p) <= c.radius * 2.4 {
                            s.collected += 1;
                            self.sounds += 1
                        }
                        s.next += 1;
                    }
                    if f.ms >= o.end {
                        let total = checks.len() + 1;
                        result = Some(if s.collected == total {
                            300
                        } else if 2 * s.collected >= total {
                            100
                        } else if s.collected > 0 {
                            50
                        } else {
                            0
                        })
                    }
                }
                Kind::Spinner if f.ms >= o.start => {
                    if self.input.keys != 0 && self.input.ms >= o.start && self.input.ms < o.end {
                        let angle = |p: [f32; 2]| (p[1] - 192.).atan2(p[0] - 256.);
                        let d = angle(f.pos) - angle(self.input.pos);
                        s.rotation += d.sin().atan2(d.cos()).abs();
                    }
                    if f.ms >= o.end {
                        let fraction = s.rotation
                            / ((o.end - o.start) as f32 / 1000. * (2. + c.od as f32 * 0.2))
                                .max(0.5)
                            / std::f32::consts::TAU;
                        result = Some(if fraction >= 1. {
                            300
                        } else if fraction >= 0.7 {
                            100
                        } else if fraction > 0.3 {
                            50
                        } else {
                            0
                        })
                    }
                }
                _ => {}
            }
            if let Some(value) = result {
                s.done = true;
                self.last = Some((o.pos, value, f.ms));
                self.trace.push((i, value));
                let st = &mut self.stats;
                match value {
                    300 => st.n300 += 1,
                    100 => st.n100 += 1,
                    50 => st.n50 += 1,
                    _ => st.misses += 1,
                }
                if value == 0 {
                    st.combo = 0
                } else {
                    self.sounds += 1;
                    st.score += u64::from(value) * (25 + u64::from(st.combo)) / 25;
                    st.combo += 1;
                    st.max_combo = st.max_combo.max(st.combo);
                }
            }
        }
        while self.states.get(self.first).is_some_and(|s| s.done) {
            self.first += 1
        }
        self.input = f;
    }
}
