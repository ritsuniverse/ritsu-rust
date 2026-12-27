//! A beatmap file as it is edited. What the editor does not change is kept.
use std::{fmt::Write, sync::Arc};

#[derive(Clone, PartialEq)]
pub struct Note {
    pub x: i32,
    pub y: i32,
    pub time: i32,
    pub kind: u32,
    pub sound: u32,
    pub tail: Arc<str>,
}
impl Note {
    pub fn parse(line: &str) -> Option<Self> {
        let mut f = line.splitn(6, ',').map(str::trim);
        let n = Self {
            x: f.next()?.parse().ok()?,
            y: f.next()?.parse().ok()?,
            time: f.next()?.parse().ok()?,
            kind: f.next()?.parse().ok()?,
            sound: f.next()?.parse().ok()?,
            tail: f.next().unwrap_or("0:0:0:0:").into(),
        };
        matches!(n.kind & 139, 1 | 2 | 8).then_some(n)
    }
    pub fn name(&self) -> &'static str {
        match self.kind & 139 {
            2 => "Slider",
            8 => "Spinner",
            _ => "Circle",
        }
    }
    /// With all of its path.
    pub fn move_to(&mut self, x: i32, y: i32) {
        let by = (x - self.x, y - self.y);
        (self.x, self.y) = (x, y);
        if self.kind & 2 == 0 || by == (0, 0) {
            return;
        }
        let (path, rest) = self.tail.split_once(',').unwrap_or((&self.tail, ""));
        let moved: Vec<_> = path
            .split('|')
            .map(|part| {
                let point = part
                    .split_once(':')
                    .and_then(|(x, y)| Some((x.parse::<i32>().ok()?, y.parse::<i32>().ok()?)));
                point.map_or_else(
                    || part.to_owned(),
                    |(x, y)| format!("{}:{}", x + by.0, y + by.1),
                )
            })
            .collect();
        self.tail = format!("{},{rest}", moved.join("|")).into();
    }
    /// Its end and how often it is played, for a slider that is one line.
    pub fn line(&self) -> Option<(i32, i32, i32)> {
        let (path, rest) = self.tail.split_once(',')?;
        if self.kind & 2 == 0 || !path.starts_with("L|") || path.matches('|').count() != 1 {
            return None;
        }
        let (x, y) = self.points().next()?;
        Some((x, y, rest.split(',').next()?.parse().ok()?))
    }
    pub fn set_line(&mut self, x: i32, y: i32, spans: i32) {
        let long = f64::from(x - self.x).hypot(f64::from(y - self.y)).max(1.);
        // What comes after the length: the sounds of each end.
        let rest = self.tail.splitn(4, ',').nth(3);
        let rest = rest.map(|rest| format!(",{rest}")).unwrap_or_default();
        self.tail = format!("L|{x}:{y},{spans},{long}{rest}").into();
    }
    pub fn end(&self) -> i32 {
        if self.kind & 8 != 0 {
            self.tail
                .split(',')
                .next()
                .and_then(|v| v.parse().ok())
                .unwrap_or(self.time)
        } else {
            self.time
        }
    }
    pub fn retime(&mut self, t: i32) {
        if self.kind & 8 != 0 {
            self.set_end(t.saturating_add(self.end().saturating_sub(self.time).max(1)))
        }
        self.time = t;
    }
    pub fn set_end(&mut self, t: i32) {
        self.tail = format!(
            "{t},{}",
            self.tail.split_once(',').map_or("0:0:0:0:", |(_, r)| r)
        )
        .into();
    }
    pub fn points(&self) -> impl Iterator<Item = (i32, i32)> + '_ {
        self.tail
            .split(',')
            .next()
            .unwrap_or_default()
            .split('|')
            .skip(1)
            .filter_map(|s| {
                let (x, y) = s.split_once(':')?;
                Some((x.parse().ok()?, y.parse().ok()?))
            })
    }
}
#[derive(Clone, PartialEq)]
pub struct Document {
    version: String,
    general: Arc<str>,
    extra: Arc<str>,
    breaks: Arc<str>,
    pub fields: [String; 8],
    pub difficulty: [f64; 6],
    pub timing: Arc<Vec<String>>,
    pub notes: Arc<Vec<Note>>,
}
pub const META: [&str; 8] = [
    "Title",
    "Artist",
    "Creator",
    "Version",
    "Source",
    "Tags",
    "TitleUnicode",
    "ArtistUnicode",
];
pub const STATS: [&str; 6] = [
    "HPDrainRate",
    "CircleSize",
    "OverallDifficulty",
    "ApproachRate",
    "SliderMultiplier",
    "SliderTickRate",
];
impl Document {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut d = Self {
            version: text
                .trim_start_matches('\u{feff}')
                .lines()
                .next()
                .filter(|s| s.starts_with("osu file format v"))
                .unwrap_or("osu file format v14")
                .trim()
                .to_owned(),
            fields: ["Untitled", "Unknown", "Local", "Normal", "", "", "", ""].map(String::from),
            general: "".into(),
            extra: "".into(),
            breaks: "".into(),
            difficulty: [5., 4., 5., 6., 1.4, 1.],
            timing: Arc::default(),
            notes: Arc::default(),
        };
        let mut section = "";
        let mut general = String::new();
        let mut extra = String::new();
        let mut breaks = String::new();
        for row in text
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.starts_with("//"))
        {
            if row.starts_with('[') {
                section = row;
                if matches!(section, "[Colours]" | "[Editor]") {
                    writeln!(extra, "\n{section}").unwrap()
                }
                continue;
            }
            let (key, value) = row
                .split_once(':')
                .map(|(k, v)| (k.trim(), v.trim()))
                .unwrap_or_default();
            match section {
                "[General]" if !matches!(key, "AudioFilename" | "Mode") => {
                    writeln!(general, "{row}").unwrap()
                }
                "[Editor]" | "[Colours]" => writeln!(extra, "{row}").unwrap(),
                "[Metadata]" => {
                    if let Some(i) = META.iter().position(|k| *k == key) {
                        d.fields[i] = value.into()
                    }
                }
                "[Difficulty]" => {
                    if let Some(i) = STATS.iter().position(|k| *k == key) {
                        d.difficulty[i] = value
                            .parse::<f64>()
                            .ok()
                            .filter(|v| v.is_finite())
                            .ok_or("Invalid difficulty")?
                    }
                }
                "[Events]" if row.starts_with("2,") || row.starts_with("Break,") => {
                    writeln!(breaks, "{row}").unwrap()
                }
                "[TimingPoints]" => Arc::make_mut(&mut d.timing).push(row.to_owned()),
                "[HitObjects]" => Arc::make_mut(&mut d.notes)
                    .push(Note::parse(row).ok_or("Unsupported hit object")?),
                _ => {}
            }
        }
        d.general = general.into();
        d.extra = extra.into();
        d.breaks = breaks.into();
        if d.timing.is_empty() {
            Arc::make_mut(&mut d.timing).push("0,500,4,1,0,80,1,0".into())
        }
        Arc::make_mut(&mut d.notes).sort_by_key(|n| n.time);
        Ok(d)
    }
    pub fn encode(&self, audio: &str, bg: Option<&str>) -> Result<String, String> {
        let mut out = format!(
            "{}\n\n[General]\nAudioFilename: {audio}\nMode: 0\n{}\n[Metadata]\n",
            self.version, self.general
        );
        for (k, v) in META.iter().zip(&self.fields) {
            if v.contains(['\n', '\r', '\0']) || (META[..4].contains(k) && v.trim().is_empty()) {
                return Err(format!("Check {k}"));
            }
            writeln!(out, "{k}:{}", v.trim()).unwrap()
        }
        out.push_str("BeatmapID:0\nBeatmapSetID:-1\n\n[Difficulty]\n");
        for (k, v) in STATS.iter().zip(self.difficulty) {
            writeln!(out, "{k}:{v}").unwrap()
        }
        out.push_str("\n[Events]\n");
        if let Some(bg) = bg {
            writeln!(out, "0,0,\"{bg}\",0,0").unwrap()
        }
        out.push_str(&self.breaks);
        writeln!(
            out,
            "\n[TimingPoints]\n{}{}\n[HitObjects]",
            self.timing.join("\n"),
            self.extra
        )
        .unwrap();
        for n in self.notes.iter() {
            if n.tail.contains(['\r', '\n', '\0']) {
                return Err("Invalid object parameters".into());
            }
            writeln!(
                out,
                "{},{},{},{},{},{}",
                n.x, n.y, n.time, n.kind, n.sound, n.tail
            )
            .unwrap()
        }
        if out.len() > 8_000_000 || self.notes.len() > 50_000 {
            return Err("Beatmap exceeds client limits".into());
        }
        Ok(out)
    }
    pub fn beat(&self, t: i32) -> (Option<usize>, f64, f64) {
        let mut active = (None, 0., 500.);
        for (i, row) in self.timing.iter().enumerate() {
            let mut fields = row.split(',');
            if let (Some(offset), Some(beat)) = (
                fields.next().and_then(|v| v.parse::<f64>().ok()),
                fields.next().and_then(|v| v.parse::<f64>().ok()),
            ) && beat > 0.
                && beat.is_finite()
                && offset.is_finite()
                && (active.0.is_none() || offset <= t as f64)
            {
                active = (Some(i), offset, beat)
            }
        }
        active
    }
    pub fn tempo(&mut self, index: Option<usize>, offset: f64, bpm: f64) {
        let rows = Arc::make_mut(&mut self.timing);
        let rest = index
            .and_then(|i| rows[i].splitn(3, ',').nth(2))
            .unwrap_or("4,1,0,80,1,0");
        let value = format!("{offset},{},{rest}", 60000. / bpm);
        if let Some(i) = index {
            rows[i] = value
        } else {
            rows.insert(0, value)
        }
        rows.sort_by(|a, b| {
            let time = |s: &String| {
                s.split(',')
                    .next()
                    .unwrap()
                    .parse::<f64>()
                    .unwrap_or_default()
            };
            time(a).total_cmp(&time(b))
        });
    }
}
