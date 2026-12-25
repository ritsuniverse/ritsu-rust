//! Local score projections. The selected profile is never switched or modified.
use crate::{preferences, profiles, App};
use egui::Ui;
use ritsu_contracts::profiles::{grade, Book, Play, Summary};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashMap},
};

use crate::profiles::native::{History, Sources};
use ritsu_contracts::profiles::Ruleset as Mode;
#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Tab {
    #[default]
    Statistics,
    Historical,
    Mastery,
    Best,
    Recent,
    Compare,
}

#[derive(Default)]
pub(super) struct State {
    pub mode: Option<Mode>,
    tab: Tab,
    weekly: bool,
    playtime: crate::playtime::State,
    visible: usize,
    local: Option<Snapshot>,
    peers: Option<Vec<(String, String)>>,
    peer_id: String,
    peer: Option<Snapshot>,
}

impl State {
    /// On the mastery of the mods, or on what the profile was over time.
    pub(super) fn open(&mut self, mastery: bool) {
        self.tab = if mastery {
            Tab::Mastery
        } else {
            Tab::Historical
        };
    }
    pub(super) fn compare(&mut self) {
        self.tab = Tab::Compare;
        self.peers = None;
        self.peer = None;
        self.visible = 10;
    }
}

enum Snapshot {
    Loading(std::thread::JoinHandle<Result<Report, String>>),
    Ready(Result<Box<Report>, String>),
}
impl Snapshot {
    fn load(dir: std::path::PathBuf, mode: Mode, sources: Sources) -> Self {
        Self::Loading(std::thread::spawn(move || {
            preferences::check_directory(&dir)?;
            if mode == Mode::Osu {
                Ok(Report::standard(&profiles::read(&dir)?))
            } else {
                Ok(Report::native(History::load(&dir, mode, sources)?))
            }
        }))
    }
    fn show(&mut self, ui: &mut Ui) -> Option<&Report> {
        if let Self::Loading(handle) = self {
            if !handle.is_finished() {
                ui.spinner();
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(80));
                ui.label("Reading local scores…");
                return None;
            }
            if let Self::Loading(h) =
                std::mem::replace(self, Self::Ready(Err("Unable to read scores".into())))
            {
                *self = Self::Ready(
                    h.join()
                        .unwrap_or_else(|_| Err("Score reader stopped".into()))
                        .map(Box::new),
                );
            }
        }
        match self {
            Self::Ready(Ok(r)) => Some(r),
            Self::Ready(Err(e)) => {
                ui.colored_label(ui.visuals().error_fg_color, e.as_str());
                None
            }
            Self::Loading(_) => None,
        }
    }
}

// Ritsu ModMastery (MIT), including exact combinations and additive badges.
const STEPS: [u32; 8] = [0, 10, 25, 50, 100, 250, 500, 1000];
const GROUPS: &[(&str, &[&str])] = &[
    ("Difficulty", &["NM", "EZ", "HR", "DT", "HT", "HD", "FL"]),
    (
        "Combinations",
        &["DTHD", "DTHR", "HRHD", "DTHDHR", "HDFL", "HTHD", "EZHD"],
    ),
    ("Safety", &["NF", "SD", "PF"]),
    ("Variants", &["RX", "AP", "SO"]),
    (
        "Ritsu mods",
        &[
            "CG", "DCY", "DFK", "HST", "MC", "NL", "HFR", "RSL", "SA", "SOT",
        ],
    ),
];
fn badges(label: &str) -> Vec<&'static str> {
    let mods: Vec<_> = label
        .split_whitespace()
        .map(|m| match m {
            "NC" => "DT",
            "DC" => "HT",
            _ => m,
        })
        .collect();
    let has = |m| mods.contains(&m);
    let mut keys: Vec<_> = ["RX", "AP"].into_iter().filter(|&m| has(m)).collect();
    if !keys.is_empty() {
        return keys;
    }
    let combo: String = ["DT", "HT", "EZ", "HR", "HD", "FL"]
        .into_iter()
        .filter(|&m| has(m))
        .collect();
    match combo.as_str() {
        "" => keys.push("NM"),
        "DTHRHD" => keys.push("DTHDHR"),
        c => keys.extend(
            GROUPS[..2]
                .iter()
                .flat_map(|(_, g)| g.iter().copied())
                .filter(|&k| k == c),
        ),
    }
    keys.extend(
        ["NF", "SO"]
            .into_iter()
            .chain(GROUPS[4].1.iter().copied())
            .filter(|&m| has(m)),
    );
    if has("PF") {
        keys.push("PF")
    } else if has("SD") {
        keys.push("SD")
    }
    keys
}
struct Row {
    index: Option<usize>,
    map: String,
    title: String,
    mods: String,
    time: u64,
    score: u64,
    combo: u32,
    misses: u32,
    acc: f64,
    pp: Option<f64>,
    rank: &'static str,
    reason: Option<&'static str>,
}
impl Row {
    fn standard(i: usize, p: &Play, b: &Book) -> Self {
        let mut mods = p.mods_label();
        for (bit, code) in [(128, "RX"), (8192, "AP"), (2048, "AT")] {
            if p.mods & bit != 0 {
                mods.push(' ');
                mods.push_str(code);
            }
        }
        Self {
            index: Some(i),
            map: p.map.clone(),
            title: p.title.clone(),
            mods,
            time: p.unix_seconds,
            score: p.score,
            combo: p.combo,
            misses: p.misses,
            acc: p.accuracy,
            pp: p.pp,
            rank: grade(p.accuracy, p.misses, false),
            reason: if b.eligible(p) {
                None
            } else if p.excluded {
                Some("Score excluded")
            } else if !b.includes_map(p) {
                Some("Map excluded")
            } else if p.pp.is_none() {
                Some("Estimate unavailable")
            } else {
                Some("Ineligible play")
            },
        }
    }
}
#[derive(Default)]
struct Report {
    rows: Vec<Row>,
    native: Option<History>,
    summary: Option<Summary>,
    best: Vec<usize>,
    recent: Vec<usize>,
    most: Vec<(usize, usize)>,
    top: HashMap<String, usize>,
    mastery: HashMap<&'static str, u32>,
    grades: BTreeMap<&'static str, usize>,
    total: u128,
    ranked: u128,
    combo: u32,
    passed: usize,
    hits: u64,
    earned: u128,
    possible: u128,
    history: Vec<(u64, f64)>,
    monthly: Vec<(u64, f64)>,
    weekly: Vec<(u64, f64)>,
}
impl Report {
    fn standard(book: &Book) -> Self {
        let mut report = Self::rows(book);
        report.finish();
        report
    }
    fn rows(book: &Book) -> Self {
        let summary = book.summary();
        let mut report = Self {
            best: summary.best.clone(),
            summary: Some(summary),
            ..Default::default()
        };
        for (i, p) in book.plays.iter().enumerate() {
            if let Some(s) = &p.stats {
                report.hits += u64::from(s.n300) + u64::from(s.n100) + u64::from(s.n50);
                report.earned += u128::from(s.earned);
                report.possible += u128::from(s.possible);
            }
            report.rows.push(Row::standard(i, p, book));
        }
        report
    }
    fn finish(&mut self) {
        let mut counts = HashMap::new();
        let mut monthly = BTreeMap::new();
        let mut weekly = BTreeMap::new();
        self.recent = (0..self.rows.len()).collect();
        self.recent
            .sort_by_key(|&i| Reverse((self.rows[i].time, i)));
        for (i, r) in self.rows.iter().enumerate() {
            self.total += u128::from(r.score);
            self.combo = self.combo.max(r.combo);
            *counts.entry(&r.map).or_insert(0usize) += 1;
            let day = (r.time / 86400).min(2932896);
            let (_, _, d) = date(day);
            *monthly.entry(day + 1 - d).or_insert(0.) += 1.;
            *weekly
                .entry(day.saturating_sub((day + 3) % 7))
                .or_insert(0.) += 1.;
            if matches!(r.rank, "SS" | "S" | "A") {
                for k in badges(&r.mods) {
                    *self.mastery.entry(k).or_default() += 1;
                }
            }
            self.passed += usize::from(r.rank != "F");
            let top = self.top.entry(r.map.clone()).or_insert(i);
            let old = &self.rows[*top];
            if (r.rank != "F", r.score) > (old.rank != "F", old.score) {
                *top = i;
            }
        }
        for (map, &idx) in &self.top {
            let r = &self.rows[idx];
            *self.grades.entry(r.rank).or_default() += 1;
            if r.reason.is_none() {
                self.ranked += u128::from(r.score);
            }
            self.most.push((idx, counts[map]));
        }
        self.most.sort_by_key(|&(i, n)| (Reverse(n), i));
        self.monthly = fill(monthly, false);
        self.weekly = fill(weekly, true);
        if let Some(s) = &self.summary {
            self.history = self
                .recent
                .iter()
                .rev()
                .map(|&i| &self.rows[i])
                .filter(|r| r.reason.is_none())
                .zip(&s.history)
                .map(|(r, &pp)| (r.time / 86400, pp))
                .collect();
        } else {
            self.best = self
                .top
                .values()
                .copied()
                .filter(|&i| self.rows[i].rank != "F")
                .collect();
            self.best.sort_by_key(|&i| (Reverse(self.rows[i].score), i));
        }
    }
}

// March-based Gregorian cycles. Periods and score dates use UTC.
fn date(day: u64) -> (u64, u64, u64) {
    let z = day.min(2932896) + 719468;
    let d = z % 146097;
    let y = (d - d / 1460 + d / 36524 - d / 146096) / 365;
    let doy = d - (365 * y + y / 4 - y / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        z / 146097 * 400 + y + u64::from(m <= 2),
        m,
        doy - (153 * mp + 2) / 5 + 1,
    )
}
fn stamp(day: u64) -> String {
    let (y, m, d) = date(day);
    format!("{y}-{m:02}-{d:02}")
}
fn fill(mut periods: BTreeMap<u64, f64>, weekly: bool) -> Vec<(u64, f64)> {
    let Some((&start, _)) = periods.first_key_value() else {
        return vec![];
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        / 86400;
    let mut day = start;
    while day <= now {
        periods.entry(day).or_default();
        if weekly {
            day += if day == 0 { 4 } else { 7 };
        } else {
            day += 32;
            day = day + 1 - date(day).2;
        }
    }
    periods.into_iter().collect()
}

// Only read saved headers. Native score files contain a difficulty hash but no title.
impl Report {
    fn native(history: History) -> Self {
        let mut report = Self::rows(&history.book);
        report.hits = history.hits;
        for (i, (row, p)) in report.rows.iter_mut().zip(&history.book.plays).enumerate() {
            row.mods = crate::native_hub::speed_label(
                crate::native_hub::names(crate::mode_launch::mods(history.mode), p.mods),
                p.native_rate,
            );
            row.rank = history.grades[i];
            if history.failed[i] {
                row.reason = Some("Failed");
            } else {
                row.reason = history.book.pp_reason(p);
            }
        }
        report.native = Some(history);
        report.finish();
        report
    }
}
impl State {
    pub fn native(&self) -> Option<&History> {
        if let Some(Snapshot::Ready(Ok(r))) = &self.local {
            r.native.as_ref()
        } else {
            None
        }
    }
    pub fn save_native(&mut self, book: Book) -> Result<(), String> {
        let Some(Snapshot::Ready(Ok(r))) = &mut self.local else {
            return Err("History unavailable".into());
        };
        let native = r.native.as_mut().ok_or("Missing mode history")?;
        native.save(book)?;
        **r = Report::native(r.native.take().unwrap());
        Ok(())
    }
}
pub(super) fn rank_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Taiko => "taiko",
        Mode::Catch => "fruits",
        Mode::Mania => "mania",
        Mode::Osu => "osu",
    }
}
fn rank(r: &Report, pp: f64) -> Option<u32> {
    ritsu_contracts::profiles::ranks::estimate(
        rank_name(r.native.as_ref().map_or(Mode::Osu, |h| h.mode)),
        pp,
    )
}
fn chart(ui: &mut Ui, series: &[(u64, f64)], bars: bool) {
    if series.is_empty() {
        ui.weak("No history yet.");
        return;
    }
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 100.), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 6., ui.visuals().extreme_bg_color);
    let area = rect.shrink(6.);
    let accent = ui.visuals().selection.stroke.color;
    let peak = series.iter().map(|p| p.1).fold(1., f64::max);
    let width = area.width() / series.len() as f32;
    let point = |i: usize| {
        egui::pos2(
            area.left() + width * (i as f32 + 0.5),
            area.bottom() - area.height() * (series[i].1 / peak) as f32,
        )
    };
    if bars {
        for (i, &(_, n)) in series.iter().enumerate() {
            if n == 0. {
                continue;
            }
            let p = point(i);
            let half = (width * 0.42).clamp(0.5, 20.);
            painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(p.x - half, p.y),
                    egui::pos2(p.x + half, area.bottom()),
                ),
                2.,
                accent,
            );
        }
    } else {
        painter.add(egui::Shape::line(
            (0..series.len()).map(point).collect(),
            egui::Stroke::new(2_f32, accent),
        ));
        painter.circle_filled(point(series.len() - 1), 3., accent);
    }
    let i = response.hover_pos().map_or(series.len() - 1, |p| {
        (((p.x - area.left()) / width) as usize).min(series.len() - 1)
    });
    let (day, value) = series[i];
    painter.circle_filled(point(i), 3., ui.visuals().text_color());
    let value = if bars {
        format!("{value:.0} plays")
    } else {
        format!("{value:.2} pp")
    };
    ui.small(format!(
        "{}   ➡   {}     ·     {}  {value}",
        stamp(series[0].0),
        stamp(series[series.len() - 1].0),
        stamp(day)
    ));
}
fn metrics(r: &Report) -> Vec<(&'static str, String)> {
    let mut rows = vec![];
    if let Some(s) = &r.summary {
        rows.extend([
            ("Estimated PP", format!("{:.2}", s.pp)),
            (
                "Estimated rank",
                rank(r, s.pp).map_or("—".into(), |n| format!("#{n}")),
            ),
            (
                "Weighted accuracy",
                if s.best.is_empty() {
                    "—".into()
                } else {
                    format!("{:.2}%", s.accuracy)
                },
            ),
            ("Ranked score", r.ranked.to_string()),
        ]);
    }
    rows.push((
        "Best PP",
        r.rows
            .iter()
            .filter(|p| p.reason.is_none())
            .filter_map(|p| p.pp)
            .reduce(f64::max)
            .map_or("—".into(), |pp| format!("{pp:.2}")),
    ));
    rows.extend([
        ("Saved plays", r.rows.len().to_string()),
        ("Passed", r.passed.to_string()),
        ("Difficulties", r.top.len().to_string()),
        ("Total score", r.total.to_string()),
        ("Max combo", format!("{}×", r.combo)),
        ("Recorded hits", r.hits.to_string()),
        (
            "Mean accuracy",
            if r.rows.is_empty() {
                "—".into()
            } else {
                format!(
                    "{:.2}%",
                    r.rows.iter().map(|row| row.acc).sum::<f64>() / r.rows.len() as f64
                )
            },
        ),
    ]);
    if r.native.is_none() {
        rows.push((
            "Judgement accuracy",
            if r.possible > 0 {
                format!("{:.2}%", 100. * r.earned as f64 / r.possible as f64)
            } else {
                "—".into()
            },
        ));
    }
    rows
}
fn overview(ui: &mut Ui, r: &Report) {
    if let Some(s) = &r.summary {
        ui.heading(format!("{:.2} pp", s.pp));
        chart(ui, &r.history, false);
        ui.small("Local estimates · one best per difficulty · current exclusions applied");
    }
    egui::Grid::new("local metrics")
        .striped(true)
        .show(ui, |ui| {
            for (k, v) in metrics(r)
                .into_iter()
                .skip(usize::from(r.summary.is_some()))
            {
                ui.label(k);
                ui.strong(v);
                ui.end_row();
            }
        });
    ui.separator();
    ui.strong("Grades by highest score");
    ui.horizontal_wrapped(|ui| {
        for key in ["SS", "S", "A", "B", "C", "D", "F"] {
            if let Some(n) = r.grades.get(key) {
                ui.label(format!("{key} × {n}"));
            }
        }
    });
    if r.native.is_none() {
        ui.small("Only saved clears are recorded. Hit totals use plays with judgement data.");
    }
}
fn mastery(ui: &mut Ui, r: &Report) {
    ui.label("Earn a tier by passing with A or better. Difficulty combinations count separately.");
    for &(group, keys) in GROUPS {
        ui.add_space(6.);
        ui.strong(group);
        ui.horizontal_wrapped(|ui| {
            for &k in keys {
                let n = r.mastery.get(k).copied().unwrap_or_default();
                let t = STEPS.partition_point(|&x| x <= n) - 1;
                let (progress, hint) = if let Some(&next) = STEPS.get(t + 1) {
                    (
                        (n - STEPS[t]) as f32 / (next - STEPS[t]) as f32,
                        format!("{n} / {next} clears"),
                    )
                } else {
                    (1., format!("{n} clears · Maximum tier"))
                };
                ui.add(
                    egui::ProgressBar::new(progress)
                        .desired_width(125.)
                        .text(format!("{k}   ·   T{t}   ·   {n}")),
                )
                .on_hover_text(hint);
            }
        });
    }
}
fn more(ui: &mut Ui, shown: &mut usize, total: usize) {
    if total > *shown
        && ui
            .button(format!("Show more  ·  {} remaining", total - *shown))
            .clicked()
    {
        *shown += 20;
    }
}
fn score_list(
    ui: &mut Ui,
    r: &Report,
    tab: Tab,
    shown: &mut usize,
    gray_excluded: bool,
) -> Option<usize> {
    let sorted = if tab == Tab::Best { &r.best } else { &r.recent };
    if sorted.is_empty() {
        ui.weak("No eligible scores.");
        return None;
    }
    if tab == Tab::Best {
        ui.small(if r.summary.is_some() {
            "Highest eligible PP per difficulty · weighted at 95% per position"
        } else {
            "Highest passing score per difficulty"
        });
    }
    let mut picked = None;
    for (pos, &i) in sorted.iter().take(*shown).enumerate() {
        let row = &r.rows[i];
        let mut title = egui::RichText::new(format!("#{}    {}", pos + 1, row.title));
        if gray_excluded && row.reason.is_some() {
            title = title.color(egui::Color32::GRAY);
        }
        if row.index.is_some() {
            if ui
                .link(title)
                .on_hover_text(if r.native.is_some() {
                    "Watch replay"
                } else {
                    "Open score"
                })
                .clicked()
            {
                picked = row.index;
            }
        } else {
            ui.strong(title);
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("{}   {}", row.rank, row.mods));
            if let Some(pp) = row.pp {
                ui.strong(format!("{pp:.2} pp"));
                if tab == Tab::Best && r.summary.is_some() {
                    let weight = 0.95f64.powf(pos as f64);
                    ui.weak(format!(
                        "{:.2}%  ·  {:.2} pp weighted",
                        weight * 100.,
                        pp * weight
                    ));
                }
            }
            if let Some(reason) = row.reason {
                ui.weak(reason);
            }
        });
        ui.small(format!(
            "{}   ·   {:.2}%   ·   {}×   ·   {} misses   ·   {} UTC",
            row.score,
            row.acc,
            row.combo,
            row.misses,
            stamp(row.time / 86400)
        ));
        ui.separator();
    }
    more(ui, shown, sorted.len());
    picked
}

fn compare(ui: &mut Ui, a: &Report, b: &Report, shown: &mut usize) -> Option<usize> {
    egui::Grid::new("profile comparison")
        .striped(true)
        .show(ui, |ui| {
            ui.label("");
            ui.strong("You");
            ui.strong("Other");
            ui.end_row();
            for ((key, left), (_, right)) in metrics(a).into_iter().zip(metrics(b)) {
                ui.label(key);
                ui.label(left);
                ui.label(right);
                ui.end_row();
            }
        });
    let shared: Vec<_> = a
        .most
        .iter()
        .filter_map(|&(idx, _)| {
            let p = &a.rows[idx];
            Some((p, &b.rows[*b.top.get(&p.map)?]))
        })
        .collect();
    ui.separator();
    ui.strong(format!("Shared difficulties  ·  {}", shared.len()));
    ui.small("Highest score on each side · passes first");
    let mut picked = None;
    for &(p, q) in shared.iter().take(*shown) {
        if p.index.is_some() {
            if ui.link(&p.title).clicked() {
                picked = p.index;
            }
        } else {
            ui.strong(&p.title);
        }
        for (who, row) in [("You", p), ("Other", q)] {
            ui.label(format!(
                "{who}   {}   ·   {}   ·   {:.2}%   ·   {}×   ·   {}",
                row.score, row.rank, row.acc, row.combo, row.mods
            ));
        }
        ui.separator();
    }
    more(ui, shown, shared.len());
    picked
}

impl App {
    pub(super) fn profile_modes(&mut self, ui: &mut Ui) -> bool {
        let s = &mut self.statistics;
        let old = s.mode;
        let mut refresh = false;
        ui.horizontal_wrapped(|ui| {
            for (mode, label) in [
                (None, "osu!"),
                (Some(Mode::Taiko), "taiko"),
                (Some(Mode::Catch), "catch"),
                (Some(Mode::Mania), "mania"),
            ] {
                ui.selectable_value(&mut s.mode, mode, label);
            }
            refresh = ui.small_button("Refresh").clicked();
        });
        if s.mode != old || refresh {
            s.playtime = Default::default();
            s.local = None;
            s.peer = None;
            s.peers = None;
            s.visible = 10;
            self.score_admin = Default::default();
        }
        if let Some(mode) = s.mode {
            if s.local.is_none() {
                let sources = Sources::new(self, mode);
                self.statistics.local = Some(Snapshot::load(self.lib.dir.clone(), mode, sources));
            }
            let Some(r) = self.statistics.local.as_mut().and_then(|v| v.show(ui)) else {
                return false;
            };
            let summary = r.summary.as_ref().unwrap();
            self.speedrun.profile_total(mode, summary.pp);
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    egui::Color32::from_rgb(255, 131, 180),
                    format!(
                        "{:.2} pp   ·   {:.2}%   ·   {} plays",
                        summary.pp,
                        summary.accuracy,
                        r.rows.len()
                    ),
                );
                if let Some(n) = rank(r, summary.pp) {
                    ui.label(format!("Estimated #{n}"));
                }
            });
        }
        true
    }
    pub(super) fn statistics_ui(&mut self, ui: &mut Ui) -> Option<usize> {
        let s = &mut self.statistics;
        let old_tab = s.tab;
        ui.horizontal_wrapped(|ui| {
            for (tab, label) in [
                (Tab::Statistics, "Statistics"),
                (Tab::Historical, "Historical"),
                (Tab::Mastery, "Mastery"),
                (Tab::Best, "Best scores"),
                (Tab::Recent, "Recent"),
                (Tab::Compare, "Compare"),
            ] {
                ui.selectable_value(&mut s.tab, tab, label);
            }
        });
        if old_tab != s.tab || s.visible == 0 {
            s.visible = 10;
        }
        ui.separator();
        let dir = &self.lib.dir;
        let mode = s.mode.unwrap_or(Mode::Osu);
        let local = s.local.get_or_insert_with(|| {
            Snapshot::Ready(Ok(Box::new(Report::standard(self.ui.command_book()))))
        });
        let r = local.show(ui)?;
        if s.tab == Tab::Compare {
            let root = dir.parent()?;
            let peers = s.peers.get_or_insert_with(|| {
                preferences::profiles(root)
                    .into_iter()
                    .filter(|(id, _)| root.join(id) != *dir)
                    .collect()
            });
            if peers.is_empty() {
                ui.label("Create another local profile to compare scores.");
                return None;
            }
            let old = s.peer_id.clone();
            if !peers.iter().any(|(id, _)| *id == s.peer_id) {
                s.peer_id = peers[0].0.clone();
            }
            egui::ComboBox::from_id_salt("compare_profile")
                .selected_text(peers.iter().find(|(id, _)| *id == s.peer_id)?.1.as_str())
                .show_ui(ui, |ui| {
                    for (id, name) in peers.iter() {
                        ui.selectable_value(&mut s.peer_id, id.clone(), name.as_str());
                    }
                });
            if old != s.peer_id {
                s.peer = None;
                s.visible = 10;
            }
            let other = s
                .peer
                .get_or_insert_with(|| {
                    Snapshot::load(root.join(&s.peer_id), mode, Sources::default())
                })
                .show(ui)?;
            return compare(ui, r, other, &mut s.visible);
        }
        if r.rows.is_empty() {
            ui.weak("No saved plays for this mode yet.");
            return None;
        }
        match s.tab {
            Tab::Statistics => {
                let (book, paths) = r.native.as_ref().map_or_else(
                    || (self.ui.command_book(), None),
                    |h| (&h.book, Some(&h.maps)),
                );
                s.playtime
                    .show(ui, &self.lib, book, paths, self.settings.drain_playtime);
                overview(ui, r);
            }
            Tab::Mastery => mastery(ui, r),
            Tab::Best | Tab::Recent => {
                return score_list(ui, r, s.tab, &mut s.visible, self.settings.gray_excluded)
            }
            Tab::Historical => {
                ui.horizontal_wrapped(|ui| {
                    ui.strong("Saved plays · UTC");
                    ui.selectable_value(&mut s.weekly, false, "Monthly");
                    ui.selectable_value(&mut s.weekly, true, "Weekly");
                });
                chart(ui, if s.weekly { &r.weekly } else { &r.monthly }, true);
                ui.separator();
                ui.strong(format!("Most played · {} difficulties", r.most.len()));
                for &(i, n) in r.most.iter().take(s.visible) {
                    let row = &r.rows[i];
                    let label = format!("{n}×    {}", row.title);
                    if row.index.is_some() {
                        if ui.link(label).on_hover_text("Open highest score").clicked() {
                            return row.index;
                        }
                    } else {
                        ui.label(label);
                    }
                }
                more(ui, &mut s.visible, r.most.len());
            }
            Tab::Compare => unreachable!(),
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_mastery_and_exclusive_assists() {
        assert_eq!(badges("HR HD NC PF SD NF"), ["DTHDHR", "NF", "PF"]);
        assert_eq!(badges("RX HD PF"), ["RX"]);
        assert_eq!(badges("DC HD SO"), ["HTHD", "SO"]);
        assert_eq!(badges("HST"), ["NM", "HST"]);
        assert!(badges("EZ FL").is_empty());
    }
    #[test]
    fn calendar_handles_epoch_and_leap_day() {
        assert_eq!(date(0), (1970, 1, 1));
        assert_eq!(date(11016), (2000, 2, 29));
        assert_eq!(date(11017), (2000, 3, 1));
    }
    #[test]
    fn histories_keep_exclusions_separate_from_activity() {
        let mut book = Book::default();
        for (day, score, pp, excluded) in [
            (40, 300, 30., true),
            (10, 100, 20., false),
            (2, 200, 10., false),
        ] {
            book.plays.push(Play {
                map: "a".into(),
                unix_seconds: day * 86400,
                accuracy: 91.,
                score,
                pp: Some(pp),
                excluded,
                ..Default::default()
            });
        }
        let r = Report::standard(&book);
        assert_eq!(r.history.len(), 2);
        assert_eq!(r.history[0].0, 2);
        assert_eq!(r.best, [1]);
        assert_eq!(r.most, [(0, 3)]);
        assert_eq!(r.monthly[..2], [(0, 2.), (31, 1.)]);
        assert_eq!(r.mastery["NM"], 3);
        assert_eq!(r.total, 600);
        assert_eq!(r.ranked, 0);
    }
}
