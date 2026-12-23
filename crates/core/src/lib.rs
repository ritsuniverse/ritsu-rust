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

mod active;
mod health;
mod score;
mod stack;
mod visible;
use rosu_map::section::hit_objects::hit_samples::{
    HitSampleDefaultName, HitSampleInfo, HitSampleInfoName,
};
use score::{spins, Score, Spins};
#[derive(Clone, Debug)]
pub struct Sample {
    pub name: String,
    pub base: String,
    pub volume: f32,
    pub layer: usize,
}
fn samples(items: &[HitSampleInfo]) -> Vec<Sample> {
    items
        .iter()
        .map(|s| {
            let layer = match s.name {
                HitSampleInfoName::Default(HitSampleDefaultName::Whistle) => 1,
                HitSampleInfoName::Default(HitSampleDefaultName::Finish) => 2,
                HitSampleInfoName::Default(HitSampleDefaultName::Clap) => 3,
                _ => 0,
            };
            let base = match &s.name {
                HitSampleInfoName::Default(n) => format!("{}-{n}", s.bank),
                HitSampleInfoName::File(name) => name.replace('\\', "/"),
            };
            let name = if let (HitSampleInfoName::Default(_), Some(index)) = (&s.name, s.suffix) {
                format!("{base}{index}")
            } else {
                base.clone()
            };
            Sample {
                name,
                base,
                volume: if s.volume <= 0 {
                    1.
                } else {
                    s.volume.min(100) as f32 / 100.
                },
                layer,
            }
        })
        .collect()
}
pub struct Chart {
    pub drain: health::Drain,
    pub samples: Vec<Vec<Vec<Sample>>>,
    pub info: MapInfo,
    pub audio: PathBuf,
    pub background: Option<PathBuf>,
    pub id: String,
    pub objects: Vec<Object>,
    pub radius: f32,
    pub preempt: f64,
    audio_file: String,
    background_file: String,
    od: f64,
    checks: Vec<Vec<(f64, [f32; 2])>>,
    maximum: score::Maximum,
}

impl Chart {
    pub fn windows(&self) -> [f64; 3] {
        [
            (80. - 6. * self.od).floor() - 0.5,
            (140. - 8. * self.od).floor() - 0.5,
            (200. - 10. * self.od).floor() - 0.5,
        ]
    }
    fn read(file: &Path) -> Result<Vec<u8>, String> {
        if file.metadata().map_err(|e| e.to_string())?.len() > 8_000_000 {
            return Err("Map too large".into());
        }
        std::fs::read(file).map_err(|e| e.to_string())
    }
    pub fn content_id(file: &Path) -> Result<String, String> {
        Ok(blake3::hash(&Self::read(file)?).to_hex().to_string())
    }
    pub fn load(file: &Path) -> Result<Self, String> {
        Self::load_with_media(file, None)
    }
    /// Revalidate relative paths on a cache hit, including symlinks and missing backgrounds.
    pub fn local_media(&self, file: &Path) -> Result<(PathBuf, Option<PathBuf>), String> {
        Self::resolve_media(file, &self.audio_file, &self.background_file)
    }
    fn resolve_media(
        file: &Path,
        audio_file: &str,
        background_file: &str,
    ) -> Result<(PathBuf, Option<PathBuf>), String> {
        let base = file
            .parent()
            .ok_or("Missing folder")?
            .canonicalize()
            .map_err(|e| e.to_string())?;
        let rel = Path::new(audio_file);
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
            .map_err(|_| format!("Missing audio: {}", audio_file))?;
        if !audio.starts_with(&base) || !audio.is_file() {
            return Err("Audio must be within the map folder".into());
        }
        let background = Path::new(background_file);
        let background = if background.components().all(|c| {
            matches!(
                c,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        }) {
            base.join(background)
                .canonicalize()
                .ok()
                .filter(|p| p.starts_with(&base) && p.is_file())
        } else {
            None
        };
        Ok((audio, background))
    }
    /// Linked stores address assets by hash, not by the paths inside the .osu.
    pub fn load_with_media(
        file: &Path,
        media: Option<(PathBuf, Option<PathBuf>)>,
    ) -> Result<Self, String> {
        Self::load_with_mods(file, media, 0)
    }

    /// Practice uses the source chart's identity. Only difficulty and geometry change.
    pub fn load_with_mods(
        file: &Path,
        media: Option<(PathBuf, Option<PathBuf>)>,
        mods: u32,
    ) -> Result<Self, String> {
        Self::parse_with_mods(file, &Self::read(file)?, media, mods)
    }

    #[cfg(test)]
    fn parse(
        file: &Path,
        bytes: &[u8],
        media: Option<(PathBuf, Option<PathBuf>)>,
    ) -> Result<Self, String> {
        Self::parse_with_mods(file, bytes, media, 0)
    }

    fn parse_with_mods(
        file: &Path,
        bytes: &[u8],
        media: Option<(PathBuf, Option<PathBuf>)>,
        mods: u32,
    ) -> Result<Self, String> {
        const EASY: u32 = 2;
        const HARD_ROCK: u32 = 16;
        let (stat_factor, size_factor) = match mods {
            0 => (1., 1.),
            EASY => (0.5, 0.5),
            HARD_ROCK => (1.4, 1.3),
            _ => return Err("Choose Easy, Hard Rock or no practice mod".into()),
        };
        let id = blake3::hash(bytes).to_hex().to_string();
        let mut map = Beatmap::from_bytes(bytes).map_err(|e| e.to_string())?;
        map.circle_size *= size_factor;
        map.approach_rate *= stat_factor;
        map.overall_difficulty *= stat_factor;
        map.hp_drain_rate *= stat_factor;
        // Transform absolute positions once. Slider drawing and judgement share
        // the same sampler, and stacking offsets follow the reflection.
        let position = |x: f32, y: f32| [x, if mods == HARD_ROCK { 384. - y } else { y }];
        if map.mode != GameMode::Osu || map.hit_objects.is_empty() || map.hit_objects.len() > 50000
        {
            return Err("Expected a standard difficulty (1–50,000 objects)".into());
        }
        let raw = String::from_utf8_lossy(bytes);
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
        let (audio, background) = if let Some(media) = media {
            media
        } else {
            Self::resolve_media(file, &map.audio_file, &map.background_file)?
        };
        let mut objects = vec![];
        let mut sound_masks = vec![];
        let mut combo = 0usize;
        let mut number = 0;
        let mut after_spinner = true;
        let mut checks = vec![];
        let mut gains = vec![];
        let mut duration: f64 = 0.;
        let mut budget = 2_000_000usize;
        for mut h in map.hit_objects {
            let start = h.start_time;
            // LegacyRulesetExtensions.GetPrecisionAdjustedBeatLength rounds the
            // inherited beat length to single precision before division. Without
            // this intermediate, a tail can fall on the other side of a 1 ms step.
            if let HitObjectKind::Slider(slider) = &mut h.kind {
                let beat = map
                    .control_points
                    .timing_point_at(start)
                    .map_or(500., |v| v.beat_len);
                let sv = map
                    .control_points
                    .difficulty_point_at(start)
                    .map_or(1., |v| v.slider_velocity);
                let multiplier = (100. / sv) as f32;
                slider.velocity = 100. * map.slider_multiplier
                    / (beat * (f64::from(multiplier.clamp(10., 1000.)) / 100.));
            }
            let end = h.end_time();
            if !(0.0..=14_400_000.).contains(&start) || !(start..=14_400_000.).contains(&end) {
                return Err("Invalid object time".into());
            }
            duration = duration.max(end);
            let mut points = vec![];
            let mut ticks = vec![];
            let (new_combo, skip) = match &h.kind {
                HitObjectKind::Circle(c) => (c.new_combo, c.combo_offset),
                HitObjectKind::Slider(s) => (s.new_combo, s.combo_offset),
                _ => (false, 0),
            };
            let is_spinner = matches!(h.kind, HitObjectKind::Spinner(_));
            if !is_spinner && (after_spinner || new_combo) {
                number = 0;
                combo += 1 + skip.max(0) as usize
            }
            number += 1;
            after_spinner = is_spinner;
            let mut sounds = vec![samples(&h.samples)];
            let (pos, kind) = match h.kind {
                HitObjectKind::Circle(c) => (position(c.pos.x, c.pos.y), Kind::Circle),
                HitObjectKind::Spinner(_) => ([256., 192.], Kind::Spinner),
                HitObjectKind::Slider(mut s) => {
                    let spans = s.span_count();
                    if let Some(head) = s.node_samples.first() {
                        sounds[0] = samples(head)
                    }
                    let tick_sample =
                        samples(&h.samples)
                            .into_iter()
                            .min_by_key(|s| s.layer)
                            .map(|sample| {
                                let bank = sample
                                    .base
                                    .split('-')
                                    .next()
                                    .filter(|s| matches!(*s, "normal" | "soft" | "drum"))
                                    .unwrap_or("normal");
                                let base = format!("{bank}-slidertick");
                                let suffix = sample.name.strip_prefix(&sample.base).unwrap_or("");
                                Sample {
                                    name: format!("{base}{suffix}"),
                                    base,
                                    volume: sample.volume,
                                    layer: 0,
                                }
                            });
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
                        position(v.x + s.pos.x, v.y + s.pos.y)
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
                            sounds.push(if e.kind == SliderEventType::Tick {
                                tick_sample.clone().into_iter().collect()
                            } else {
                                s.node_samples
                                    .get(e.span_idx as usize + 1)
                                    .map(|node| samples(node))
                                    .unwrap_or_default()
                            });
                            ticks.push(if e.kind == SliderEventType::Tick {
                                0.015
                            } else {
                                0.02
                            });
                            points.push((e.time, p));
                        }
                    }
                    (
                        position(s.pos.x, s.pos.y),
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
                number,
                // OsuHitObject.UpdateComboInformation increments before the
                // first non-spinner. Both the map palette and skin use this index.
                combo_index: combo,
                map_colour: (!map.custom_combo_colors.is_empty()).then(|| {
                    let [r, g, b, _] =
                        map.custom_combo_colors[combo % map.custom_combo_colors.len()].0;
                    [r, g, b]
                }),
            });
            checks.push(points);
            gains.push(ticks);
            sound_masks.push(sounds);
        }
        let ar = map.approach_rate.clamp(0., 10.) as f64;
        let radius = (54.4 - 4.48 * map.circle_size.clamp(0., 10.)) * 1.00041;
        let preempt = (1200. - (ar - 5.) * if ar > 5. { 150. } else { 120. }).trunc();
        if map.format_version >= 6 {
            stack::apply(
                &mut objects,
                &mut checks,
                preempt * map.stack_leniency as f64,
                radius,
            )
        }
        let info = MapInfo {
            catalogue: Default::default(),
            source: map.source,
            difficulty: None,
            favorite: false,
            title: map.title,
            artist: map.artist,
            creator: map.creator,
            version: map.version,
            duration_ms: duration,
            count: objects.len(),
            best: 0,
        };
        let drain = health::Drain::new(
            &objects,
            gains,
            &checks,
            map.hp_drain_rate.clamp(0., 10.) as f64,
            map.breaks
                .into_iter()
                .map(|b| (b.start_time, b.end_time))
                .collect(),
        );
        Ok(Self {
            drain,
            audio_file: map.audio_file,
            background_file: map.background_file,
            audio,
            background,
            id,
            info,
            objects,
            maximum: score::Maximum::from_checks(&checks),
            checks,
            radius,
            samples: sound_masks,
            od: map.overall_difficulty.clamp(0., 10.) as f64,
            preempt,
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
    held_at_head: u8,
    tail_sound: bool,
    tracking: bool,
    spins: Spins,
    angle: f32,
    rpm: f32,
    bonus: u32,
}
pub type AuditRow = (usize, usize, f64, u32, f64, u64);
#[derive(Default)]
pub struct Game {
    /// (object, nested index, judgement time, value, health, running score)
    pub audit: Option<Vec<AuditRow>>,
    pub health: health::Health,
    /// Replays from before health was implemented may play through zero HP.
    pub allow_failure_playback: bool,
    pub timing: Vec<(f64, f64)>,
    /// All successful head hit offsets for the results graph, independent of the HUD window.
    pub result_timing: Vec<(f64, f64)>,
    pub stats: Stats,
    pub input: Frame,
    pub last: Option<([f32; 2], u32, f64)>,
    pub hits: Vec<([f32; 2], u32, f64)>,
    pub spinner_progress: f32,
    pub spinner_angle: f32,
    pub spinner_rpm: f32,
    pub tracking: bool,
    pub sounds: Vec<(usize, usize)>,
    active: active::Active,
    started: bool,
    states: Vec<State>,
    visible: visible::Visible,
    score: Score,
    pub trace: Vec<(usize, u32)>,
    pub nested: Vec<(usize, u32, u32)>,
}
fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
pub fn slider_position(o: &Object, time: f64) -> [f32; 2] {
    let Kind::Slider { path, repeats, .. } = &o.kind else {
        return o.pos;
    };
    let traversal = ((time - o.start) / (o.end - o.start)).clamp(0., 1.) * *repeats as f64;
    let pct = 1. - (traversal % 2. - 1.).abs();
    let n = pct * (path.len() - 1) as f64;
    let a = path[n as usize];
    let b = path[n.ceil() as usize];
    [
        a[0] + (b[0] - a[0]) * n.fract() as f32,
        a[1] + (b[1] - a[1]) * n.fract() as f32,
    ]
}
fn follow(s: &mut State, o: &Object, radius: f32, f: Frame) {
    let held = if s.held_at_head == 0 {
        f.keys != 0
    } else {
        f.keys & s.held_at_head != 0
    };
    if s.held_at_head != 0 && f.keys & !s.held_at_head == 0 {
        s.held_at_head = 0
    }
    let reach = if s.tracking { radius * 2.4 } else { radius };
    s.tracking = held && distance(slider_position(o, f.ms), f.pos) <= reach;
}
impl Game {
    /// Allocate the simulation on the loading thread without consuming frame zero.
    pub fn prepared(c: &Chart) -> Self {
        let mut game = Self::default();
        game.initialize(c);
        game
    }
    fn initialize(&mut self, c: &Chart) {
        self.result_timing.reserve(c.objects.len());
        self.states.resize_with(c.objects.len(), State::default);
        self.score = Score::new(c.maximum);
        self.active = active::Active::new(
            c.objects.len(),
            std::env::var_os("RITSU_DISABLE_ACTIVE_OBJECTS").is_none(),
        );
    }
    /// Process stationary input on a map-time grid. Refresh-only callbacks
    /// must not change tracking, tail grading or spin history during replays.
    pub fn step(&mut self, c: &Chart, f: Frame) {
        if (self.health.failed && !self.allow_failure_playback) || f.ms < self.input.ms {
            return;
        }
        let changed = f.keys != self.input.keys || f.pos != self.input.pos;
        let mut next = self.input.ms.floor() + 1.;
        while next < f.ms {
            self.process(
                c,
                Frame {
                    ms: next,
                    ..self.input
                },
            );
            if self.health.failed && !self.allow_failure_playback {
                return;
            }
            next += 1.;
        }
        if changed || !self.started || f.ms == next {
            self.process(c, f)
        }
    }
    fn process(&mut self, c: &Chart, f: Frame) {
        if self.states.is_empty() {
            self.initialize(c);
        }
        self.started = true;
        self.health.advance(&c.drain, self.input.ms, f.ms);
        let press = f.keys & !self.input.keys;
        // StartTimeOrderedHitPolicy applies to circle and slider heads, never ticks or spinners.
        let target = if press == 0 {
            None
        } else {
            let mut blocking = None;
            let mut target = None;
            for i in self.active.indices(c.objects.len()) {
                let o = &c.objects[i];
                if o.start > f.ms + 400. {
                    break;
                }
                if self.states[i].head || matches!(o.kind, Kind::Spinner) {
                    continue;
                }
                if (f.ms - o.start).abs() <= 400. && distance(f.pos, o.pos) <= c.radius {
                    if !blocking.is_some_and(|t| t < o.start && t > f.ms) {
                        target = Some(i)
                    }
                    break;
                }
                if blocking.is_none() {
                    blocking = Some(o.start)
                }
                if o.start > f.ms {
                    blocking = Some(o.start)
                }
            }
            target
        };
        let force_before = target.map_or(f64::NEG_INFINITY, |i| c.objects[i].start);
        let [great, ok, win] = c.windows();
        self.hits.retain(|h| f.ms - h.2 < 600.);
        self.spinner_progress = 0.;
        self.tracking = false;
        let mut slot = 0;
        while let Some(i) = self.active.get(slot, c.objects.len()) {
            let previous = slot;
            slot = i + 1;
            let o = &c.objects[i];
            if o.start > (f.ms + win).max(force_before) {
                break;
            }
            let s = &mut self.states[i];
            if s.done {
                continue;
            }
            let last = c
                .objects
                .get(i + 1)
                .is_some_and(|next| next.combo_index != o.combo_index);
            let delta = (f.ms - o.start).abs();
            let mut result = None;
            if matches!(o.kind, Kind::Spinner) {
                if f.ms < o.start {
                    continue;
                }
                let (required, cap) = spins(c.od, o.end - o.start);
                let dt = (f.ms - self.input.ms).max(0.) as f32;
                let mut delta_angle = 0.;
                if f.keys != 0 && f.ms < o.end && self.input.ms >= o.start {
                    let angle = |p: [f32; 2]| (p[1] - 192.).atan2(p[0] - 256.);
                    let d = angle(f.pos) - angle(self.input.pos);
                    delta_angle = d.sin().atan2(d.cos());
                    s.angle += delta_angle;
                    s.spins.advance(delta_angle.to_degrees());
                    let bonus = s.spins.bonus(required, cap);
                    if bonus > s.bonus {
                        self.health
                            .recover(if bonus - s.bonus == 10 { 0.0085 } else { 0.01 });
                        self.stats.bonus += bonus - s.bonus;
                        s.bonus = bonus;
                        self.score.update(&mut self.stats)
                    }
                }
                let p = s.spins.progress(required);
                self.spinner_progress = p;
                s.rpm = s.rpm * (-dt / 125.).exp()
                    + delta_angle.abs() * 60000. / (125. * std::f32::consts::TAU);
                self.spinner_angle = s.angle;
                self.spinner_rpm = s.rpm;
                if f.ms >= o.end {
                    s.done = true;
                    result = Some(if p >= 1. {
                        300
                    } else if p > 0.9 {
                        100
                    } else if p > 0.75 {
                        50
                    } else {
                        0
                    })
                }
            } else if !s.head {
                if o.start < force_before || (target == Some(i) && delta > win) {
                    result = Some(0)
                } else if target == Some(i) {
                    s.held_at_head = press;
                    s.tracking = true;
                    self.timing.retain(|(t, _)| f.ms - t < 2000.);
                    self.timing.push((f.ms, f.ms - o.start));
                    self.result_timing.push((f.ms, f.ms - o.start));
                    result = Some(if delta <= great {
                        300
                    } else if delta <= ok {
                        100
                    } else {
                        50
                    });
                } else if f.ms > o.start + win {
                    result = Some(0)
                }
                if result.is_some() {
                    s.head = true;
                    s.done = matches!(o.kind, Kind::Circle)
                }
            }
            if s.done {
                slot = self.active.remove(previous, i);
            }
            if let Some(value) = result {
                self.visible.invalidate();
                self.health.head(
                    &c.drain,
                    value,
                    o.number == 1,
                    last && !matches!(o.kind, Kind::Slider { .. }),
                );
                self.trace.push((i, value));
                self.score.apply(&mut self.stats, value, 300);
                if let Some(log) = &mut self.audit {
                    log.push((i, 0, f.ms, value, self.health.value, self.stats.score))
                }
                let feedback = (o.pos, value, f.ms);
                self.last = Some(feedback);
                self.hits.push(feedback);
                if value > 0 {
                    self.sounds.push((i, 0))
                }
            }
            if self.health.failed && !self.allow_failure_playback {
                break;
            }
            if !s.head || !matches!(o.kind, Kind::Slider { .. }) {
                continue;
            }
            let checks = &c.checks[i];
            // SliderInputManager.PostProcessHeadJudgement checks the whole
            // skipped path before granting any ticks on a late press.
            let catch_up = if result.is_some_and(|v| v > 0)
                && f.ms > o.start
                && distance(slider_position(o, f.ms), f.pos) <= c.radius * 2.4
            {
                Some(
                    checks
                        .iter()
                        .take_while(|(t, _)| *t <= f.ms)
                        .all(|(_, pos)| distance(*pos, f.pos) <= c.radius * 2.4),
                )
            } else {
                None
            };
            while let Some(&(time, pos)) = checks.get(s.next) {
                let tail = s.next + 1 == checks.len();
                let open = if tail {
                    (time - 36.).max(o.start)
                } else {
                    time
                };
                if open > f.ms {
                    break;
                }
                // Probe the start of tail leniency even if a long frame spans a release.
                if self.input.ms < open && open < f.ms {
                    follow(
                        s,
                        o,
                        c.radius,
                        Frame {
                            ms: open,
                            ..self.input
                        },
                    );
                } else {
                    follow(s, o, c.radius, f)
                }
                if !s.tracking && tail && f.ms < time {
                    follow(s, o, c.radius, f);
                    if !s.tracking {
                        break;
                    }
                }
                let max = if tail { 150 } else { 30 };
                let tracked = catch_up.filter(|_| time <= f.ms).unwrap_or(s.tracking);
                if catch_up == Some(false) {
                    s.tracking = distance(slider_position(o, f.ms), f.pos) <= c.radius
                }
                let value = if tracked { max } else { 0 };
                self.score.apply(&mut self.stats, value, max);
                self.health
                    .tick(&c.drain, c.drain.gains[i][s.next], value != 0);
                self.nested.push((i, max, value));
                if let Some(log) = &mut self.audit {
                    log.push((
                        i,
                        s.next + 1,
                        f.ms,
                        value,
                        self.health.value,
                        self.stats.score,
                    ))
                }
                if value != 0 {
                    if tail {
                        // A tail can be judged up to 36 ms early. Its sample
                        // belongs on the actual endpoint, even after release.
                        s.tail_sound = true;
                    } else {
                        self.sounds.push((i, s.next + 1))
                    }
                } else {
                    self.hits.push((pos, 0, f.ms))
                }
                s.next += 1;
                self.visible.invalidate();
                if self.health.failed && !self.allow_failure_playback {
                    break;
                }
            }
            if self.health.failed && !self.allow_failure_playback {
                break;
            }
            follow(s, o, c.radius, f);
            if f.ms >= o.end {
                if s.tail_sound {
                    self.sounds.push((i, checks.len()))
                }
                if last
                    && (s.tracking
                        || self
                            .nested
                            .iter()
                            .rev()
                            .take_while(|n| n.0 == i)
                            .any(|n| n.2 > 0)
                        || self
                            .trace
                            .last()
                            .is_some_and(|entry| entry.0 == i && entry.1 > 0))
                {
                    self.health.recover(self.health.combo_bonus())
                }
                s.done = true;
                slot = self.active.remove(previous, i);
                self.visible.invalidate();
            } else {
                self.tracking |= s.tracking
            }
        }
        self.active.advance(&self.states);
        self.input = f;
    }
}

#[cfg(test)]
mod practice_tests {
    use super::*;

    fn turns(mods: u32) -> Result<Chart, String> {
        Chart::load_with_mods(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/turns.osu"),
            Some((PathBuf::new(), None)),
            mods,
        )
    }

    #[test]
    fn practice_stats_are_exclusive_and_keep_source_identity() {
        let nm = turns(0).unwrap();
        let ez = turns(2).unwrap();
        let hr = turns(16).unwrap();
        assert!(turns(2 | 16).is_err());
        assert!(turns(64).is_err());
        assert_eq!(nm.id, ez.id);
        assert_eq!(nm.id, hr.id);
        assert!(ez.radius > nm.radius && nm.radius > hr.radius);
        assert!(ez.preempt > nm.preempt && nm.preempt > hr.preempt);
        assert_eq!((ez.windows()[0], hr.windows()[0]), (64.5, 37.5));
        assert_eq!(ez.objects[4].pos, [256., 96.]);
        assert_eq!(hr.objects[4].pos, [256., 288.]);
    }

    #[test]
    fn hard_rock_reflects_curves_ticks_and_judgements_before_stacking() {
        let nm = turns(0).unwrap();
        let hr = turns(16).unwrap();
        let geometry = |chart: &Chart| {
            let Kind::Slider {
                path,
                tick_positions,
                ..
            } = &chart.objects[0].kind
            else {
                panic!("expected slider");
            };
            assert!(!tick_positions.is_empty());
            path.iter()
                .chain(tick_positions)
                .copied()
                .collect::<Vec<_>>()
        };
        for ([x, y], flipped) in geometry(&nm).into_iter().zip(geometry(&hr)) {
            assert_eq!(flipped, [x, 384. - y]);
        }
        for (&(time, [x, y]), &event) in nm.checks[0].iter().zip(&hr.checks[0]) {
            assert_eq!(event, (time, [x, 384. - y]));
        }
        let chart = Chart::parse_with_mods(
            Path::new("stack.osu"),
            b"osu file format v14\n[HitObjects]\n64,80,1000,1,0\n64,80,1100,1,0\n",
            Some((PathBuf::new(), None)),
            16,
        )
        .unwrap();
        let shift = chart.radius / 10.;
        assert_eq!(chart.objects[0].pos, [64. - shift, 304. - shift]);
    }
}
