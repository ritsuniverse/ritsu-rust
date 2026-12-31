//! The selected beatmap: its names, what it asks for and what it gives.
use super::{
    Choice, Scene,
    draw::{ARTIST, BLOCK, HEAD, NAMED, SOFT, block, faded, leaning, line, pieces, white},
    graph::Graph,
    stats::{self, DOWN, UP, hue},
};
use crate::{
    carousel::star_color,
    chips::Chips,
    map_panel::{pill, pill_width},
    presentation::lazer::star_ink,
    status,
};
use egui::{Align2, Color32, Id, Rect, Ui, pos2, vec2};
use ritsu_contracts::{
    profiles::Ruleset,
    song_select::{ACCURACIES, Changes, Look, StatsView},
};
use ritsu_framework::ui::{
    Label, Panel, Region,
    colors::*,
    drawing, kit, motion,
    motion::{animate, out_quint},
    press,
};
use ritsu_lang::{fill, tr};
use std::cmp::Ordering;

/// Heights, in units.
const HEADER: f32 = 16.2;
const NAMES: f32 = 4.3;
const GAP: f32 = 0.6;
const BARS: f32 = 7.;
const VALUES: f32 = 12.8;
const COUNTS: f32 = 3.9;

/// Height of the whole panel, `open` going from 0 to 1.
pub(crate) fn height(look: &Look, open: f32) -> f32 {
    let head = HEADER + GAP + NAMES + GAP;
    let details = VALUES + GAP + COUNTS;
    head + match look.stats {
        StatsView::Swap => egui::lerp(BARS..=details, open),
        StatsView::Keep => BARS + (GAP + VALUES) * open,
        StatsView::Open => details,
    }
}

pub(super) fn opened(ctx: &egui::Context, look: &Look) -> f32 {
    let open = look.open || look.stats == StatsView::Open;
    let id = Id::new("song-stats-open");
    animate(ctx, id, f32::from(open), 0., 0.25, out_quint)
}

pub(super) fn show(ui: &mut Ui, area: Rect, scene: &Scene<'_>) -> Choice {
    let mut choice = header(ui, area, scene);
    let u = scene.u;
    let top = area.top() + (HEADER + GAP) * u;
    let mut take = |next: Choice| {
        if !matches!(next, Choice::None) {
            choice = next;
        }
    };
    take(names(ui, area.with_min_y(top), scene));

    let area = area.with_min_y(top + (NAMES + GAP) * u);
    let open = opened(ui.ctx(), scene.look);
    // What comes in slides from under the names, over what leaves.
    let place = |t: f32, y: f32| area.translate(vec2(0., (y - 1.4 * (1. - t)) * u));
    match scene.look.stats {
        StatsView::Keep => {
            take(bars(ui, area, scene));
            if open > 0. {
                values(&faded(ui, open), place(open, BARS + GAP), scene, false);
            }
        }
        StatsView::Swap if open <= 0. => take(bars(ui, area, scene)),
        _ => {
            if open < 1. {
                bars(&faded(ui, 1. - open), area, scene);
            }
            let ui = &faded(ui, open);
            values(ui, place(open, 0.), scene, true);
            take(sums(ui, place(open, VALUES + GAP), scene));
        }
    }
    choice
}

fn header(ui: &Ui, area: Rect, scene: &Scene<'_>) -> Choice {
    let (u, map) = (scene.u, scene.map);
    let p = ui.painter();
    let area = area.with_max_y(area.top() + HEADER * u);
    let shape = leaning(area.with_min_x(area.left() - 6. * u));
    Panel::new(HEAD)
        .corners([0., 1.2 * u, 1.2 * u, 0.])
        .slanted()
        .paint(p, Region::new(shape));
    let at = |x: f32, y: f32| area.min + vec2(x, y) * u;
    let right = area.right() - 9. * u;

    let mut x = at(2.4, 2.7).x;
    let y = at(0., 2.7).y;
    if let Some(name) = status::label(map.catalogue.status) {
        let (fill, ink) = status::colors(map.catalogue.status);
        let cell = Rect::from_min_size(
            pos2(x, y - 0.9 * u),
            vec2(pill_width(ui.ctx(), u, name, 1.25), 1.8 * u),
        );
        x = pill(p, pos2(x, y), u, name, 1.25, fill, ink) + 0.8 * u;
        let hit = ui.interact(cell, Id::new("song-status"), egui::Sense::hover());
        let about = status::description(&map.catalogue);
        if hit.hovered() {
            hit.on_hover_text(about);
        }
    }
    if scene.mode != Ruleset::Osu {
        let origin = if map.catalogue.converted {
            tr("select.converted")
        } else {
            tr("select.native")
        };
        let keys = map.catalogue.keys.map(|k| format!(" · {k}K"));
        let text = format!("{origin}{}", keys.unwrap_or_default());
        pill(p, pos2(x, y), u, &text, 1.25, CONTROL, TEXT);
    }

    // Another song comes in from the left.
    let song = (&map.title, &map.artist);
    let come = motion::come(ui.ctx(), Id::new("song-title"), song, 0., 0.3, 0.4);
    let (come, from) = (come.shown, -2. * come.left);
    let title = Label::new(3.6 * u, TEXT.gamma_multiply(0.3 + 0.7 * come)).weight(800);
    line(p, at(2.4 + from, 6.2), right, title, &map.title);
    let artist = Label::new(2.1 * u, ARTIST.gamma_multiply(0.3 + 0.7 * come));
    line(p, at(2.4 + 1.6 * from, 9.7), right, artist, &map.artist);

    // Under them: the heart, how long, how fast, and the mods.
    let y = at(0., 13.4).y;
    let cell = Rect::from_center_size(at(4., 13.4), vec2(3.2, 3.2) * u);
    let shape = Panel::new(CONTROL).rounded(0.8 * u);
    let heart = press(ui, Id::new("song-heart"), &shape, cell);
    let ink = if map.favorite {
        PINK
    } else {
        SECONDARY.lerp_to_gamma(TEXT, heart.hover)
    };
    let icon = if map.favorite {
        drawing::HEART
    } else {
        drawing::HEART_LINE
    };
    icon.paint(p, cell.center(), 2.4 * u, ink, 0.);
    heart.ring(p, shape, cell, u);
    let tip = if map.favorite {
        tr("select.unfavourite")
    } else {
        tr("select.favourite")
    };
    kit::tip(ui, &heart, u, tip);

    // Above the button of the graph.
    let word = tr("select.simulate");
    let label = Label::new(1.6 * u, TEXT).bold();
    let wide = label.measure(ui.ctx(), word).x + 6.2 * u;
    let cell = Rect::from_min_size(
        pos2(area.right() - 5.5 * u - wide, y - 1.7 * u),
        vec2(wide, 3.4 * u),
    );
    let shape = Panel::new(CONTROL).rounded(0.6 * u).slanted();
    let shown = leaning(cell);
    let simulate = press(ui, Id::new("song-simulate"), &shape, shown);
    Panel::new(CONTROL.lerp_to_gamma(HOVER, simulate.hover))
        .rounded(0.6 * u)
        .slanted()
        .paint(p, Region::new(shown));
    let icon = pos2(cell.left() + 2.3 * u, y);
    drawing::CALCULATOR.paint(p, icon, 1.8 * u, PINK, 0.);
    line(p, pos2(cell.left() + 3.9 * u, y), cell.right(), label, word);
    simulate.ring(p, shape, shown, u);

    let mut end = cell.left() - 1.4 * u;
    if (scene.rate - 1.).abs() > 0.005
        && !scene
            .mods
            .iter()
            .any(|m| matches!(m.as_str(), "DT" | "NC" | "DC" | "HT"))
    {
        let label = Label::new(1.7 * u, TEXT).bold().tabular();
        let text = format!("{:.2}×", scene.rate);
        let cell = Align2::RIGHT_CENTER;
        end = label.at(p, pos2(end, y), cell, &text).left() - 0.6 * u;
    }
    let mods = Chips::new(ui.ctx(), u, scene.mods, 0.4 * area.width(), 8);
    if !scene.mods.is_empty() {
        end -= mods.width(ui.ctx());
        mods.paint_with_tips(ui, Id::new("song-header-mod"), end, y, |code| {
            crate::mods::tooltip(scene.picked, code)
        });
        end -= 1.2 * u;
    }

    let label = Label::new(1.7 * u, stats::length_hue(scene.rate)).tabular();
    let length = stats::time(scene.seconds * 1000.);
    let mut x = line(p, pos2(at(6.8, 0.).x, y), end, label, &length) + 1.2 * u;
    if let Some(now) = scene.now {
        let plain = scene.plain.map_or(now.bpm, |d| d.bpm);
        let change = if (now.bpm - plain).abs() < 0.5 {
            Ordering::Equal
        } else {
            now.bpm.total_cmp(&plain)
        };
        let write = |bpm: f64| format!("{bpm:.0}");
        let mut text = stats::pieces(plain, now.bpm, change, scene.look.changes, write);
        text.push(("BPM".into(), hue(change)));
        x = pieces(p, pos2(x, y), end, label, 0.4 * u, &text) + 1.4 * u;
        if scene.look.stats == StatsView::Keep && x + 9. * u < end {
            let bar = Rect::from_min_size(pos2(x, y - 1. * u), vec2(0.2 * u, 2. * u));
            p.rect_filled(bar, 0., white(36));
            let text = stats::counts(scene.mode, &now).join("  ");
            let label = Label::new(1.55 * u, SECONDARY);
            line(p, pos2(x + 1.4 * u, y), end, label, &text);
        }
    }
    if heart.clicked {
        Choice::Favourite
    } else if simulate.clicked {
        Choice::Simulate
    } else {
        Choice::None
    }
}

/// Stars, difficulty and mapper, then the button of the graph.
fn names(ui: &Ui, area: Rect, scene: &Scene<'_>) -> Choice {
    let (u, map, look) = (scene.u, scene.map, scene.look);
    let p = ui.painter();
    let row = Rect::from_min_size(area.min, vec2(area.width() - 3.5 * u, NAMES * u));
    let label = Label::new(1.6 * u, TEXT).bold();
    let word = tr("select.stats");
    let button = look.stats != StatsView::Open;
    let width = if button {
        label.measure(ui.ctx(), word).x + 7.1 * u
    } else {
        -GAP * u
    };
    let named = row.with_max_x(row.right() - width - GAP * u);
    block(p, named, NAMED, u);

    let y = row.center().y;
    let right = named.right() - 1.2 * u;
    let mut x = row.left() + 2.4 * u;
    let star_left = x;
    let star = |x: f32, stars: f64| {
        let text = format!("★ {stars:.2}");
        let (fill, ink) = (star_color(stars), star_ink(stars));
        pill(p, pos2(x, y), u, &text, 1.5, fill, ink) + 1.2 * u
    };
    if let Some(now) = scene.now {
        let plain = scene.plain.map_or(now.stars, |d| d.stars);
        let gap = now.stars - plain;
        let changed = gap.abs() > 0.005;
        if changed && look.changes == Changes::Both {
            x = star(x, plain);
            let arrow = Label::new(1.7 * u, SECONDARY);
            x = line(p, pos2(x, y), right, arrow, "→") + 1.2 * u;
        }
        x = star(x, now.stars);
        if changed && look.changes == Changes::Difference {
            let (arrow, ink) = if gap > 0. { ("▲", UP) } else { ("▼", DOWN) };
            let label = Label::new(1.5 * u, ink).bold().tabular();
            let text = format!("{arrow} {:.2}", gap.abs());
            x = line(p, pos2(x - 0.4 * u, y), right, label, &text) + 1.2 * u;
        }
        let hit = ui.interact(
            row.with_min_x(star_left).with_max_x(x),
            Id::new("song-stars-tip"),
            egui::Sense::hover(),
        );
        if hit.hovered() {
            let mut text = format!("{} · ★ {:.2}", tr("select.stars_tip"), now.stars);
            if changed {
                text.push_str(&format!(
                    "\n{} · {plain:.2} → {:.2}",
                    tr("select.adjusted_tip"),
                    now.stars
                ));
            }
            kit::hint(ui, &hit, u, &text);
        }
    }
    let name = Label::new(1.9 * u, GOLD).bold();
    x = line(p, pos2(x, y), right, name, &map.version) + 1.2 * u;
    if !map.creator.is_empty() && x + 8. * u < right {
        let text = fill("select.mapped", &[("name", &map.creator)]);
        line(p, pos2(x, y), right, Label::new(1.7 * u, TEXT), &text);
    }
    if !button {
        return Choice::None;
    }

    let cell = row.with_min_x(row.right() - width);
    let shape = Panel::new(CONTROL).rounded(0.6 * u).slanted();
    let shown = leaning(cell);
    let hit = press(ui, Id::new("song-stats"), &shape, shown);
    Panel::new(CONTROL.lerp_to_gamma(HOVER, hit.hover))
        .rounded(0.6 * u)
        .slanted()
        .paint(p, Region::new(shown));
    line(p, pos2(cell.left() + 2.4 * u, y), cell.right(), label, word);
    let at = pos2(cell.right() - 3.1 * u, y);
    // Points to where the graph goes.
    let icon = if look.open {
        drawing::UP
    } else {
        drawing::DOWN
    };
    icon.paint(p, at, 1.8 * u, PINK, 0.);
    hit.ring(p, shape, shown, u);
    let tip = if look.open {
        tr("select.stats_close")
    } else {
        tr("select.stats_open")
    };
    kit::tip(ui, &hit, u, tip);
    if hit.clicked {
        return Choice::Look(Look {
            open: !look.open,
            ..*look
        });
    }
    Choice::None
}

/// Closed: one bar per value, and my best.
fn bars(ui: &Ui, area: Rect, scene: &Scene<'_>) -> Choice {
    let u = scene.u;
    let p = ui.painter();
    let row = Rect::from_min_size(area.min, vec2(area.width() - 4.9 * u, BARS * u));
    let mine = row.with_min_x(row.right() - 14.5 * u);
    let left = row.with_max_x(mine.left() - GAP * u);
    block(p, left, BLOCK, u);
    if let Some(now) = scene.now {
        let plain = scene.plain.unwrap_or(now);
        let list = stats::stats(scene.mode, &plain, &now);
        let inner = left.shrink2(vec2(2.4 * u, 0.));
        let gap = 1.8 * u;
        let width = (inner.width() - gap * (list.len() - 1) as f32) / list.len() as f32;
        for (i, stat) in list.iter().enumerate() {
            let x = inner.left() + (width + gap) * i as f32;
            let at = |y: f32| pos2(x, row.top() + y * u);
            let rect = Rect::from_min_size(at(0.), vec2(width, BARS * u));
            stat_tip(ui, scene, rect, Id::new(("song-stat-bar", i)), *stat);
            let small = Label::new(1.35 * u, SECONDARY);
            line(p, at(1.75), x + width, small, stat.kind.name());
            let bar = Rect::from_min_size(at(3.15), vec2(width, 0.4 * u));
            gauge(p, bar, stat, scene.look.changes, u);
            let label = Label::new(1.8 * u, TEXT).bold().tabular();
            let text = stat.pieces(scene.look.changes);
            pieces(p, at(5.), x + width, label, 0.4 * u, &text);
        }
    }
    best(ui, mine, scene, true)
}

fn stat_tip(ui: &Ui, scene: &Scene<'_>, rect: Rect, id: Id, stat: stats::Stat) {
    let hit = ui.interact(rect, id, egui::Sense::hover());
    if hit.hovered() {
        kit::hint(ui, &hit, scene.u, &stat.tooltip(scene.mode, scene.rate));
    }
}

/// Gold up to what stays, then what the mods add or take away.
fn gauge(p: &egui::Painter, bar: Rect, stat: &stats::Stat, changes: Changes, u: f32) {
    let round = |fill| Panel::new(fill).rounded(0.2 * u);
    round(CONTROL).paint(p, Region::new(bar));
    let most = stat.kind.most();
    let x = |value: f64| bar.left() + bar.width() * (value / most).clamp(0., 1.) as f32;
    let (low, high) = (stat.plain.min(stat.now), stat.plain.max(stat.now));
    let change = stat.change();
    if changes == Changes::Colour || change == Ordering::Equal {
        let ink = match change {
            Ordering::Equal => GOLD,
            _ => hue(change),
        };
        round(ink).paint(p, Region::new(bar.with_max_x(x(stat.now))));
        return;
    }
    let part = bar.with_min_x(x(low)).with_max_x(x(high));
    if change == Ordering::Greater {
        let red = Color32::from_rgb(255, 102, 102);
        round(red).paint(p, Region::new(part.with_min_x(part.left() - 0.2 * u)));
    } else {
        // Hatched: it is no longer there.
        let mut x = part.left() + 0.2 * u;
        while x < part.right() {
            let dash = part
                .with_min_x(x)
                .with_max_x((x + 0.3 * u).min(part.right()));
            p.rect_filled(dash, 0., DOWN);
            x += 0.6 * u;
        }
    }
    round(GOLD).paint(p, Region::new(bar.with_max_x(x(low))));
}

/// Open: the values, the graph and the pp.
fn values(ui: &Ui, area: Rect, scene: &Scene<'_>, list: bool) {
    let u = scene.u;
    let p = ui.painter();
    let cut = if list { 6.2 } else { 7.6 } * u;
    let row = Rect::from_min_size(area.min, vec2(area.width() - cut, VALUES * u));
    let mut left = row.left();
    if list {
        let cell = row.with_max_x(row.left() + 18. * u);
        left = cell.right() + GAP * u;
        block(p, cell, BLOCK, u);
        if let Some(now) = scene.now {
            let plain = scene.plain.unwrap_or(now);
            let list = stats::stats(scene.mode, &plain, &now);
            let name = Label::new(1.5 * u, SECONDARY);
            let widths = list
                .iter()
                .map(|s| name.measure(ui.ctx(), s.kind.short()).x);
            let column = widths.fold(4.6 * u, f32::max) + 0.8 * u;
            let first = cell.center().y - 1.35 * u * (list.len() - 1) as f32;
            for (i, stat) in list.iter().enumerate() {
                let y = first + 2.7 * u * i as f32;
                let rect =
                    Rect::from_center_size(pos2(cell.center().x, y), vec2(cell.width(), 2.7 * u));
                stat_tip(ui, scene, rect, Id::new(("song-stat-list", i)), *stat);
                let x = cell.left() + 2.4 * u;
                line(p, pos2(x, y), cell.right(), name, stat.kind.short());
                let label = Label::new(1.8 * u, TEXT).bold().tabular();
                let text = stat.pieces(scene.look.changes);
                let at = pos2(x + column, y);
                pieces(p, at, cell.right(), label, 0.4 * u, &text);
            }
        }
    }
    let gains = row.with_min_x(row.right() - 19.2 * u);
    let graph = row.with_min_x(left).with_max_x(gains.left() - GAP * u);
    block(p, graph, BLOCK, u);
    let inner = graph.shrink2(vec2(1.8, 1.) * u);
    if let Some(insight) = scene.song.insight.as_deref() {
        Graph {
            insight,
            seconds: scene.seconds,
            position: scene.position,
            compared: scene.look.changes != Changes::Colour,
        }
        .paint(p, inner, u);
    }

    block(p, gains, BLOCK, u);
    let inner = Rect::from_min_size(gains.min + vec2(3., 1.) * u, vec2(13.8, 10.8) * u);
    let center = Align2::CENTER_CENTER;
    let Some(insight) = scene.song.insight.as_deref() else {
        return;
    };
    let Some(pp) = insight.pp else {
        let label = Label::new(1.5 * u, SECONDARY);
        let lines = label.lines(ui.ctx(), tr("select.no_pp"), inner.width());
        let first = inner.center().y - 0.95 * u * (lines.len() as f32 - 1.);
        for (i, text) in lines.iter().enumerate() {
            let at = pos2(inner.center().x, first + 1.9 * u * i as f32);
            label.at(p, at, center, text);
        }
        return;
    };
    for (i, (accuracy, pp)) in ACCURACIES.iter().zip(pp).enumerate() {
        let x = inner.left() + (2.9 + 8. * (i % 2) as f32) * u;
        let y = inner.top() + (2. + 4.53 * (i / 2) as f32) * u;
        let ink = if *accuracy == 100. { UP } else { SECONDARY };
        let small = Label::new(1.55 * u, ink);
        small.at(p, pos2(x, y), center, &format!("{accuracy:.0}%"));
        let label = Label::new(1.75 * u, TEXT).bold().tabular();
        label.at(p, pos2(x, y + 2.05 * u), center, &format!("{pp:.0}pp"));
    }
}

/// Open: what the beatmap is made of, and my best.
fn sums(ui: &Ui, area: Rect, scene: &Scene<'_>) -> Choice {
    let u = scene.u;
    let row = Rect::from_min_size(area.min, vec2(area.width() - 7.1 * u, COUNTS * u));
    let mine = row.with_min_x(row.right() - 20. * u);
    let left = row.with_max_x(mine.left() - GAP * u);
    block(ui.painter(), left, BLOCK, u);
    if let Some(now) = scene.now {
        let mut x = left.left() + 2.4 * u;
        let label = Label::new(1.5 * u, SOFT);
        for text in stats::counts(scene.mode, &now) {
            let at = pos2(x, row.center().y);
            x = line(ui.painter(), at, left.right(), label, &text) + 1.8 * u;
        }
    }
    best(ui, mine, scene, false)
}

fn best(ui: &Ui, cell: Rect, scene: &Scene<'_>, tall: bool) -> Choice {
    let u = scene.u;
    let p = ui.painter();
    let shape = Panel::new(NAMED).rounded(0.6 * u).slanted();
    let shown = leaning(cell);
    let mine = scene.mine();
    let found = stats::best(&mine, scene.look.best, scene.look.sort);
    let score = found.as_ref().map(|(i, ..)| mine[*i]);
    let open = score.and_then(Choice::of);
    let id = Id::new("song-best");
    let sense = if open.is_some() {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let hit = ritsu_framework::ui::press_with(ui, id, &shape, shown, sense);
    let light = if open.is_some() { hit.hover } else { 0. };
    Panel::new(NAMED.lerp_to_gamma(CONTROL, light))
        .rounded(0.6 * u)
        .slanted()
        .paint(p, Region::new(shown));
    let (name, value) = match &found {
        Some((_, name, value)) => (*name, value.as_str()),
        None => (tr("select.your_best"), tr("select.no_score")),
    };
    let small = Label::new(if tall { 1.4 } else { 1.25 } * u, SECONDARY);
    let size = if found.is_none() {
        1.6
    } else if tall {
        2.
    } else {
        1.9
    };
    let big = Label::new(size * u, TEXT).bold().tabular();
    let right = Align2::RIGHT_CENTER;
    if tall {
        let x = cell.right() - 2.4 * u;
        let room = |y: f32| {
            Region::new(Rect::from_min_max(
                pos2(cell.left() + 1.6 * u, cell.top() + (y - 1.4) * u),
                pos2(x, cell.top() + (y + 1.4) * u),
            ))
        };
        small.paint(p, room(2.2), right, name);
        big.paint(p, room(4.5), right, value);
    } else {
        let y = cell.center().y;
        let x = big
            .at(p, pos2(cell.right() - 3.4 * u, y), right, value)
            .left();
        let at = Rect::from_min_max(
            pos2(cell.left() + 1. * u, cell.top()),
            pos2(x - 0.8 * u, cell.bottom()),
        );
        // "No score" says enough alone, when there is no room.
        if found.is_some() || small.measure(p.ctx(), name).x <= at.width() {
            small.paint(p, Region::new(at), right, name);
        }
    }
    hit.ring(p, shape, shown, u);
    if let Some((i, ..)) = found {
        kit::tip(ui, &hit, u, &stats::sum_up(mine[i], scene.clock));
    }
    score
        .and_then(|score| Choice::asked(score, hit.clicked, hit.secondary))
        .unwrap_or(Choice::None)
}
