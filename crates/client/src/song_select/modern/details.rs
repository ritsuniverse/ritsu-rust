//! What the beatmap rewards, how my plays went, and where it comes from.
use super::{
    Choice, Scene,
    draw::{SOFT, line, white},
    stats,
};
use egui::{Align2, Color32, Id, Painter, Rect, Ui, pos2, vec2};
use ritsu_contracts::song_select::{SLICES, Score, Skill};
use ritsu_framework::ui::{
    Label, Panel, Region,
    colors::*,
    kit::{self, Scroll},
    press,
};
use ritsu_lang::{count, fill, tr};

const PANEL: Color32 = Color32::from_rgba_premultiplied(23, 22, 32, 236);
const GREY: Color32 = Color32::from_rgb(143, 138, 168);
const GAP: f32 = 0.6;
/// Above the content of a section, with its title.
const HEAD: f32 = 3.8;

fn section(p: &Painter, cell: Rect, title: &str, u: f32) -> Rect {
    Panel::new(PANEL)
        .rounded(0.8 * u)
        .paint(p, Region::new(cell));
    let inner = cell.shrink2(vec2(1.6 * u, 0.));
    if !title.is_empty() {
        let label = Label::new(1.55 * u, TEXT).bold();
        let at = pos2(inner.left(), cell.top() + 2.1 * u);
        line(p, at, inner.right(), label, title);
    }
    inner.with_min_y(cell.top() + HEAD * u)
}

fn note(p: &Painter, inner: Rect, y: f32, u: f32, text: &str) {
    let label = Label::new(1.5 * u, SOFT);
    line(p, pos2(inner.left(), y), inner.right(), label, text);
}

pub(crate) fn skill_name(skill: Skill) -> &'static str {
    match skill {
        Skill::Aim => tr("select.aim"),
        Skill::Speed => tr("select.speed"),
        Skill::Reading => tr("select.reading"),
        Skill::Flashlight => tr("select.flashlight"),
        Skill::Difficulty => tr("select.difficulty"),
        Skill::Accuracy => tr("select.accuracy"),
    }
}

fn mostly(skill: Skill, mods: bool) -> &'static str {
    match (skill, mods) {
        (Skill::Aim, false) => tr("select.mostly_aim"),
        (Skill::Aim, true) => tr("select.mostly_aim_mods"),
        (Skill::Speed, false) => tr("select.mostly_speed"),
        (Skill::Speed, true) => tr("select.mostly_speed_mods"),
        (Skill::Reading, false) => tr("select.mostly_reading"),
        (Skill::Reading | Skill::Flashlight, true) => tr("select.mostly_reading_mods"),
        (Skill::Accuracy, false) => tr("select.mostly_accuracy"),
        (Skill::Accuracy, true) => tr("select.mostly_accuracy_mods"),
        (Skill::Difficulty | Skill::Flashlight, _) => tr("select.mostly_difficulty"),
    }
}

pub(super) fn show(ui: &mut Ui, area: Rect, scene: &Scene<'_>) -> Choice {
    let u = scene.u;
    let area = area.with_min_x(area.left() + 1.6 * u);
    let id = Id::new("song-details");
    let mut scroll = Scroll::load(ui, id);
    let height = ui
        .data(|d| d.get_temp::<f32>(id.with("height")))
        .unwrap_or(0.);
    scroll.update(ui, id, area, height, u);
    scroll.save(ui, id);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
    child.set_clip_rect(area.intersect(ui.clip_rect()));
    let ui = &child;
    let p = ui.painter();

    let area = area.with_max_x(area.right() - u);
    let top = area.top() - scroll.offset();
    let insight = scene.song.insight.as_deref();
    let skills = insight.map_or(&[][..], |i| &i.skills);
    let rows = skills.len().max(3) as f32 * 2.6;
    let tall = (HEAD + rows + 3.8) * u;
    let half = (area.width() - GAP * u) * 0.5;
    let cell = Rect::from_min_size(pos2(area.left(), top), vec2(half, tall));
    let inner = section(p, cell, tr("select.where_pp"), u);
    let y = inner.top() + (rows + 1.6) * u;
    if skills.is_empty() {
        let text = match insight {
            Some(i) if i.pp.is_none() => tr("select.no_pp"),
            Some(_) => tr("select.one_number"),
            None => "",
        };
        note(p, inner, inner.top() + u, u, text);
    } else {
        rewards(p, inner, u, skills);
        let most = skills.iter().max_by(|a, b| a.1.total_cmp(&b.1));
        let text = most.map_or("", |(skill, _)| mostly(*skill, !scene.mods.is_empty()));
        note(p, inner, y, u, text);
    }

    let mine = scene.mine();
    let cell = cell.translate(vec2(half + GAP * u, 0.));
    let inner = section(p, cell, tr("select.over_time"), u);
    if mine.is_empty() {
        note(p, inner, inner.top() + u, u, tr("select.no_plays"));
    } else {
        let bars = inner.with_max_y(inner.top() + rows * u);
        let text = history(ui, bars, u, mine.clone(), scene.clock);
        note(p, inner, y, u, &text);
    }

    let mut y = cell.bottom() + GAP * u;
    if let Some(ends) = &scene.song.ends {
        let total: u32 = ends.iter().sum();
        let tall = if total == 0 { HEAD + 3. } else { HEAD + 9. };
        let cell = Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), tall * u));
        let inner = section(p, cell, tr("select.runs_end"), u);
        if total == 0 {
            note(p, inner, inner.top() + u, u, tr("select.no_runs"));
        } else {
            let peak = stops(p, inner.with_max_y(inner.top() + 5. * u), u, ends);
            let at = (peak as f64 + 0.5) / SLICES as f64 * scene.seconds * 1000.;
            let stopped = count("select.runs_stopped", total as usize);
            let around = fill("select.most_often", &[("time", &stats::time(at))]);
            let text = format!("{stopped} {around}");
            note(p, inner, inner.top() + 6.6 * u, u, &text);
        }
        y = cell.bottom() + GAP * u;
    }
    let (bottom, choice) = about(ui, area.with_min_y(y), scene, mine.len());
    ui.data_mut(|d| d.insert_temp(id.with("height"), bottom - top));
    choice
}

fn rewards(p: &Painter, inner: Rect, u: f32, skills: &[(Skill, f64)]) {
    let total: f64 = skills.iter().map(|s| s.1).sum();
    let most = skills.iter().map(|s| s.1).fold(0., f64::max);
    for (i, &(skill, pp)) in skills.iter().enumerate() {
        let y = inner.top() + (1.3 + 2.6 * i as f32) * u;
        let top = pp >= most;
        let label = Label::new(1.6 * u, if top { GOLD } else { TEXT });
        let label = if top { label.bold() } else { label };
        let bar = Rect::from_min_max(
            pos2(inner.left() + 9. * u, y - 0.35 * u),
            pos2(inner.right() - 6.5 * u, y + 0.35 * u),
        );
        line(
            p,
            pos2(inner.left(), y),
            bar.left(),
            label,
            skill_name(skill),
        );
        let round = |fill| Panel::new(fill).rounded(0.35 * u);
        round(white(28)).paint(p, Region::new(bar));
        let width = bar.width() * (pp / total.max(1.)) as f32;
        let ink = if top { GOLD } else { GREY };
        round(ink).paint(p, Region::new(bar.with_max_x(bar.left() + width)));
        let label = Label::new(1.6 * u, TEXT).bold().tabular();
        let at = pos2(inner.right(), y);
        label.at(p, at, Align2::RIGHT_CENTER, &format!("{pp:.0}pp"));
    }
}

/// One bar per play, oldest first. Returns what to say under them.
fn history(ui: &Ui, area: Rect, u: f32, mut mine: Vec<&Score>, clock: u64) -> String {
    let p = ui.painter();
    mine.sort_by_key(|score| score.unix_seconds);
    let total = mine.len();
    let last = mine[total - 1];
    let best = mine.iter().map(|s| s.accuracy).fold(0., f64::max);
    let fits = ((area.width() + 0.6 * u) / (1.6 * u)) as usize;
    let shown = &mine[total - total.min(fits.max(1))..];
    let low = shown.iter().map(|s| s.accuracy).fold(100., f64::min);
    let pitch = ((area.width() + 0.6 * u) / shown.len() as f32).min(4. * u);
    for (i, score) in shown.iter().enumerate() {
        let part = if low < 100. {
            (score.accuracy - low) / (100. - low)
        } else {
            1.
        };
        let height = area.height() * (0.12 + 0.88 * part as f32);
        let bar = Rect::from_min_size(
            pos2(area.left() + pitch * i as f32, area.bottom() - height),
            vec2(pitch - 0.6 * u, height),
        );
        let ink = if score.accuracy >= best { GOLD } else { GREY };
        let shape = Panel::new(ink).corners([0.3 * u, 0.3 * u, 0., 0.]);
        shape.paint(p, Region::new(bar));
        let hover = egui::Sense::hover();
        let id = Id::new(("song-history", i));
        let hit = ritsu_framework::ui::press_with(ui, id, &shape, bar, hover);
        kit::tip(ui, &hit, u, &stats::sum_up(score, clock));
    }
    let ago = stats::ago(last, clock);
    let best = stats::percent(best);
    [
        count("select.scores", total),
        fill("select.last_one", &[("ago", &ago)]),
        fill("select.best_of", &[("accuracy", &best)]),
    ]
    .join(" · ")
}

/// Returns the slice where most plays stop.
fn stops(p: &Painter, area: Rect, u: f32, ends: &[u32; SLICES]) -> usize {
    let most = ends.iter().copied().max().unwrap_or(1).max(1);
    let peak = ends.iter().position(|n| *n == most).unwrap_or(0);
    let pitch = (area.width() + 0.3 * u) / SLICES as f32;
    for (i, n) in ends.iter().enumerate().filter(|(_, n)| **n > 0) {
        let height = area.height() * *n as f32 / most as f32;
        let bar = Rect::from_min_size(
            pos2(area.left() + pitch * i as f32, area.bottom() - height),
            vec2(pitch - 0.3 * u, height),
        );
        let ink = if i == peak {
            PINK
        } else {
            Color32::from_rgb(192, 96, 127)
        };
        Panel::new(ink)
            .corners([0.2 * u, 0.2 * u, 0., 0.])
            .paint(p, Region::new(bar));
    }
    let ground = Rect::from_min_size(area.left_bottom(), vec2(area.width(), 0.2 * u));
    p.rect_filled(ground, 0., white(46));
    peak
}

/// Facts, tags to click, and the calculator. Returns its bottom.
fn about(ui: &Ui, area: Rect, scene: &Scene<'_>, plays: usize) -> (f32, Choice) {
    let u = scene.u;
    let insight = scene.song.insight.as_deref();
    let tags = insight.map_or(&[][..], |i| &i.tags);
    let inner = area.shrink2(vec2(1.6 * u, 0.));
    let small = Label::new(1.45 * u, TEXT);
    let button = tr("select.simulate");
    let strong = Label::new(1.5 * u, TEXT).bold();
    let wide = strong.measure(ui.ctx(), button).x + 2.8 * u;

    // Places first: the panel goes under them.
    let first = area.top() + 6.1 * u;
    let mut places = Vec::new();
    let (mut x, mut y) = (inner.left(), first);
    for tag in tags {
        let width = (small.measure(ui.ctx(), tag).x + 2. * u).min(inner.width());
        // The button takes the end of the first line.
        let end = if y == first {
            inner.right() - wide - u
        } else {
            inner.right()
        };
        if x + width > end && x > inner.left() {
            x = inner.left();
            y += 3.1 * u;
        }
        places.push(Rect::from_min_size(pos2(x, y), vec2(width, 2.5 * u)));
        x += width + 0.6 * u;
    }
    let bottom = y + 2.95 * u + 1.2 * u;
    let p = ui.painter();
    section(p, area.with_max_y(bottom), "", u);

    let map = scene.map;
    let source = insight.map_or("", |i| i.source.as_str());
    let source = if source.is_empty() {
        &map.source
    } else {
        source
    };
    let added = map.catalogue.added.and_then(stats::date);
    let combo = scene.now.map(|d| d.max_combo).filter(|c| *c > 0);
    let facts = [
        (tr("select.source"), Some(source.to_owned())),
        (tr("select.added"), added),
        (tr("select.plays"), Some(plays.to_string())),
        (tr("select.max_combo"), combo.map(|c| format!("{c}x"))),
        (tr("select.collections"), Some(scene.kept.clone())),
    ];
    let facts: Vec<_> = facts
        .into_iter()
        .filter_map(|(name, value)| Some((name, value.filter(|v| !v.is_empty())?)))
        .collect();
    let mut x = inner.left();
    let top = area.top() + 1.1 * u;
    for (i, (name, value)) in facts.iter().enumerate() {
        let title = Label::new(1.4 * u, SECONDARY);
        let label = Label::new(1.6 * u, TEXT);
        let wanted = title
            .measure(ui.ctx(), name)
            .x
            .max(label.measure(ui.ctx(), value).x);
        // A long source leaves room for the others.
        let rest = (facts.len() - 1 - i) as f32;
        let room = (inner.right() - x - rest * 9. * u).max(6. * u);
        let end = (x + wanted.min(room) + 0.1 * u).min(inner.right());
        line(p, pos2(x, top + 0.9 * u), end, title, name);
        line(p, pos2(x, top + 2.95 * u), end, label, value);
        x = end + 2.6 * u;
        if x > inner.right() {
            break;
        }
    }

    let mut choice = Choice::None;
    let shape = Panel::new(CONTROL).rounded(0.5 * u);
    for (i, (tag, cell)) in tags.iter().zip(places).enumerate() {
        if !ui.clip_rect().intersects(cell) {
            continue;
        }
        let hit = press(ui, Id::new(("song-tag", i)), &shape, cell);
        Panel::new(CONTROL.lerp_to_gamma(HOVER, hit.hover))
            .rounded(0.5 * u)
            .paint(p, Region::new(cell));
        let inside = Region::new(cell).pad_xy(0.9 * u, 0.);
        small.paint(p, inside, Align2::CENTER_CENTER, tag);
        hit.ring(p, shape, cell, u);
        kit::tip(ui, &hit, u, tr("select.tag_tip"));
        if hit.clicked {
            choice = Choice::Tag(tag.clone());
        }
    }
    let cell = Rect::from_min_size(
        pos2(inner.right() - wide, first - 0.2 * u),
        vec2(wide, 2.95 * u),
    );
    let shape = Panel::new(CONTROL).rounded(0.8 * u);
    let hit = press(ui, Id::new("song-simulate"), &shape, cell);
    Panel::new(CONTROL.lerp_to_gamma(HOVER, hit.hover))
        .rounded(0.8 * u)
        .paint(p, Region::new(cell));
    strong.at(p, cell.center(), Align2::CENTER_CENTER, button);
    hit.ring(p, shape, cell, u);
    if hit.clicked {
        choice = Choice::Simulate;
    }
    (bottom, choice)
}
