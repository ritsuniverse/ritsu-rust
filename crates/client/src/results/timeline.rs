//! The play along the beatmap: its difficulty, and where it went wrong.
use super::modern::{JUDGED, Pane, Play, State, chip, judged};
use crate::{
    gameplay::extras::progress_graph,
    song_select::modern::{
        draw::{SOFT, white},
        graph::Graph,
        stats::{percent, thousands},
    },
};
use egui::{Align2, Color32, Id, Mesh, Painter, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use ritsu_contracts::{
    Action,
    run::{Event, Kind, Review},
};
use ritsu_framework::ui::{
    Label, Panel, Region,
    colors::*,
    drawing::{self, Drawing},
};
use ritsu_lang::{count, fill, tr};

pub(super) const ROSE: Color32 = Color32::from_rgb(255, 178, 218);

/// Sign, long name, and the name after a number.
pub(super) fn cause(kind: Kind) -> (Drawing, &'static str, &'static str) {
    match kind {
        Kind::Outside => (drawing::OUTSIDE, tr("cause.outside"), "cause.n_outside"),
        Kind::Early => (drawing::EARLY, tr("cause.early"), "cause.n_early"),
        Kind::Late => (drawing::LATE, tr("cause.late"), "cause.n_late"),
        Kind::NoClick => (drawing::NOTHING, tr("cause.none"), "cause.n_none"),
        Kind::Locked => (drawing::LOCK, tr("cause.locked"), "cause.n_locked"),
        Kind::Released => (drawing::RELEASED, tr("cause.released"), "cause.n_released"),
        Kind::Left => (drawing::STRAYED, tr("cause.left"), "cause.n_left"),
        Kind::Spinner => (drawing::RETRY, tr("cause.spinner"), "cause.n_spinner"),
        Kind::HitEarly => (drawing::EARLY, tr("cause.hit_early"), "cause.n_early"),
        Kind::HitLate => (drawing::LATE, tr("cause.hit_late"), "cause.n_late"),
    }
}

/// How many mistakes of each cause, the most frequent first.
pub(super) fn causes(review: &Review, hits: bool) -> Vec<(Kind, usize)> {
    let mut all: Vec<(Kind, usize)> = vec![];
    for event in review.events.iter().filter(|e| e.kind.hit() == hits) {
        match all.iter_mut().find(|(kind, _)| *kind == event.kind) {
            Some((_, n)) => *n += 1,
            None => all.push((event.kind, 1)),
        }
    }
    all.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    all
}

/// Only what the replay shows.
pub(super) fn words(event: &Event, review: &Review) -> String {
    let real = event.offset_ms / review.rate;
    let ms = format!("{:.0}", real.abs());
    let early = real < 0.;
    let shape = review.shapes.get(event.object);
    let away = shape.map_or(0., |s| {
        let [x, y] = [0, 1].map(|n| event.cursor[n] - s.pos[n]);
        (x.hypot(y) - review.radius).max(1.)
    });
    let away = format!("{away:.0}");
    let side = |early_key, late_key| fill(if early { early_key } else { late_key }, &[("n", &ms)]);
    match event.kind {
        Kind::HitEarly | Kind::HitLate => side("cause.t_hit_early", "cause.t_hit_late"),
        Kind::Early | Kind::Late => side("cause.t_early", "cause.t_late"),
        Kind::Outside => {
            let key = if early {
                "cause.t_outside_early"
            } else {
                "cause.t_outside_late"
            };
            fill(key, &[("n", &ms), ("px", &away)])
        }
        Kind::NoClick => fill("cause.t_none", &[("px", &away)]),
        Kind::Locked => tr("cause.t_locked").into(),
        Kind::Released => fill("cause.t_released", &[("n", &ms)]),
        Kind::Left => fill("cause.t_left", &[("n", &ms)]),
        Kind::Spinner => tr("cause.t_spinner").into(),
    }
}

pub(super) fn event_color(event: &Event) -> Color32 {
    if event.kind.slider() {
        ROSE
    } else {
        judged(event.grade)
    }
}
pub(super) fn event_name(event: &Event) -> String {
    if event.kind.slider() {
        tr("results.slider").into()
    } else if event.grade == 0 {
        tr("results.missed").into()
    } else {
        event.grade.to_string()
    }
}

/// Slanted lines over the breaks.
fn hatch(p: &Painter, area: Rect, u: f32) {
    let p = p.with_clip_rect(area.intersect(p.clip_rect()));
    p.rect_filled(area, 0., white(10));
    let pen = Stroke::new(0.5 * u, white(20));
    let mut x = area.left() - area.height();
    while x < area.right() {
        let from = pos2(x, area.bottom());
        p.line_segment([from, pos2(x + area.height(), area.top())], pen);
        x += 1.8 * u;
    }
}

pub(super) fn show(
    ui: &mut Ui,
    band: Rect,
    u: f32,
    play: &Play<'_>,
    state: &mut State,
    action: &mut Action,
) {
    let id = Id::new("results-line");
    let p = &ui.painter().clone();
    let left = band.left() + 4.4 * u;
    let right = band.right() - 4.4 * u;
    let y = band.top() + 2.9 * u;
    let length = play.length();
    let Some(review) = play.review.clone() else {
        let label = Label::new(1.5 * u, SOFT);
        let text = if play.sim.is_some() {
            tr("simulate.hint")
        } else if play.view.can_replay {
            tr("results.reading")
        } else {
            tr("results.nothing")
        };
        label.at(p, pos2(left, y), Align2::LEFT_CENTER, text);
        if let Some(insight) = &play.run.song.insight {
            let area = graph_place(band, left, right, u);
            let seconds = length / 1000. / play.view.config.rate();
            if play.sim.is_some() {
                Graph {
                    insight,
                    seconds,
                    position: None,
                    compared: false,
                }
                .paint(p, area, u);
            } else {
                progress_graph(p, area, u, insight, seconds, 0., true);
            }
        }
        return;
    };

    // The names of the marks, from the right.
    let mut limit = right;
    let small = Label::new(1.4 * u, SOFT);
    let sliders = review.events.iter().any(|e| e.kind.slider());
    let names = [
        (tr("results.slider"), ROSE),
        ("100", JUDGED[1]),
        ("50", JUDGED[2]),
        (tr("results.miss"), JUDGED[3]),
    ];
    for (i, (name, ink)) in names.into_iter().enumerate() {
        if i == 0 && !sliders {
            continue;
        }
        let from = small
            .at(p, pos2(limit, y), Align2::RIGHT_CENTER, name)
            .left()
            - 0.7 * u;
        if i == 0 {
            p.circle_stroke(pos2(from - 0.5 * u, y), 0.45 * u, Stroke::new(0.2 * u, ink));
            limit = from - 2.4 * u;
        } else {
            let bar = Rect::from_center_size(pos2(from - 0.2 * u, y), vec2(0.4, 1.2) * u);
            p.rect_filled(bar, 0.1 * u, ink);
            limit = from - 1.8 * u;
        }
    }

    let found = causes(&review, false);
    let mut x = left;
    if found.is_empty() {
        let n = review.events.len();
        let text = if n > 0 {
            count("results.clean", n)
        } else {
            tr("results.perfect").into()
        };
        if chip(ui, id.with("none"), pos2(x, y), u, drawing::CHECK, 0, &text).1 {
            state.pane = Pane::Analysis;
        }
    }
    for (kind, n) in found {
        // The last ones wait in the analysis on a narrow window.
        if x + 26. * u > limit {
            break;
        }
        let (icon, _, key) = cause(kind);
        let text = count(key, n);
        let (end, clicked) = chip(ui, id.with(kind), pos2(x, y), u, icon, n, &text);
        if clicked {
            state.pane = Pane::Analysis;
            state.only = Some(kind);
            state.pick = 0;
        }
        x = end + 0.8 * u;
    }

    let area = graph_place(band, left, right, u);
    let stop = play.view.failed.then_some(play.view.time_ms);
    if let Some(insight) = &play.run.song.insight {
        let seconds = length / 1000. / play.view.config.rate();
        match stop {
            Some(ms) => {
                let at = (ms / length) as f32;
                progress_graph(p, area, u, insight, seconds, at, false);
            }
            None => Graph {
                insight,
                seconds,
                position: None,
                compared: false,
            }
            .paint(p, area, u),
        }
    }
    let at = |ms: f64| area.left() + area.width() * (ms / length).clamp(0., 1.) as f32;
    for &(from, to) in &review.breaks {
        hatch(
            p,
            Rect::from_x_y_ranges(at(from)..=at(to), area.y_range()),
            u,
        );
    }
    let foot = area.bottom();
    // Misses over the others.
    let mut order: Vec<_> = review.events.iter().collect();
    order.sort_by_key(|e| std::cmp::Reverse(e.grade));
    let row = foot + 1.1 * u;
    for event in order {
        let (x, ink) = (at(event.ms), event_color(event));
        if event.kind.slider() {
            p.circle_stroke(pos2(x, row), 0.45 * u, Stroke::new(0.2 * u, ink));
            continue;
        }
        let (width, height) = match event.grade {
            0 => (0.5, 1.4),
            50 => (0.3, 1.2),
            _ => (0.2, 0.8),
        };
        if event.grade == 0 {
            let mut mesh = Mesh::default();
            let half = (0.08 * u).max(0.5);
            for (y, ink) in [(area.top(), Color32::TRANSPARENT), (foot, ink)] {
                mesh.colored_vertex(pos2(x - half, y), ink);
                mesh.colored_vertex(pos2(x + half, y), ink);
            }
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(1, 2, 3);
            p.add(Shape::mesh(mesh));
        }
        let bar = Rect::from_center_size(pos2(x, row), vec2(width, height) * u);
        p.rect_filled(bar, 0.1 * u, ink);
    }
    let hint = if !play.view.can_replay {
        ""
    } else if review.mistakes().next().is_some() {
        tr("results.hint_mistake")
    } else {
        tr("results.hint")
    };
    let y = foot + 2.8 * u;
    small.at(p, pos2(left, y), Align2::LEFT_CENTER, hint);
    let end = small.tabular();
    end.at(p, pos2(right, y), Align2::RIGHT_CENTER, &play.clock(length));

    let whole = area.with_max_y(foot + 2. * u);
    let hit = ui.interact(whole, id.with("graph"), Sense::CLICK);
    let Some(pointer) = hit.hover_pos() else {
        return;
    };
    let mut ms = f64::from((pointer.x - area.left()) / area.width()) * length;
    let near = review
        .events
        .iter()
        .filter(|e| (at(e.ms) - pointer.x).abs() < 0.7 * u);
    let far = |e: &Event| (e.grade, ((at(e.ms) - pointer.x).abs() * 100.) as i64);
    let near = near.min_by_key(|e| far(e));
    if let Some(event) = near {
        ms = event.ms;
    }
    let played = stop.is_none_or(|stop| ms <= stop);
    p.vline(
        pointer.x,
        area.y_range(),
        Stroke::new((0.15 * u).max(1.), white(150)),
    );
    let mut parts = vec![(play.clock(ms), TEXT)];
    if !played {
        parts.push((tr("results.not_played").into(), SOFT));
    } else if let Some(event) = near {
        parts.push((event_name(event), event_color(event)));
        parts.push((words(event, &review), TEXT));
    } else if let Some(moment) = review.at(ms) {
        let combo = thousands(moment.combo.into());
        parts.push((
            format!("{} · {combo}x", percent(moment.accuracy.into())),
            SOFT,
        ));
    }
    let label = Label::new(1.5 * u, TEXT).bold().tabular();
    let widths: Vec<_> = parts
        .iter()
        .map(|(t, _)| label.measure(ui.ctx(), t).x)
        .collect();
    let width = widths.iter().sum::<f32>() + 1. * u * (parts.len() + 1) as f32 + 0.4 * u;
    let from = (pointer.x - width * 0.5).clamp(left, (right - width).max(left));
    let tip = Rect::from_min_size(pos2(from, area.top() - 1.2 * u), vec2(width, 3. * u));
    Panel::new(CONTROL)
        .rounded(0.6 * u)
        .shadow(vec2(0., 0.3 * u), 1.2 * u, Color32::from_black_alpha(120))
        .paint(p, Region::new(tip));
    let mut x = tip.left() + 1.2 * u;
    for ((text, ink), width) in parts.iter().zip(widths) {
        label
            .ink(*ink)
            .at(p, pos2(x, tip.center().y), Align2::LEFT_CENTER, text);
        x += width + u;
    }
    if played && play.view.can_replay {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        if hit.clicked() {
            // A little before a mistake, to see it come.
            let before = if near.is_some() { 2000. } else { 0. };
            *action = Action::WatchFrom((ms - before * review.rate).max(0.));
        }
    }
}

fn graph_place(band: Rect, left: f32, right: f32, u: f32) -> Rect {
    let height = (band.height() - 14. * u).clamp(6. * u, 40. * u);
    Rect::from_min_max(
        pos2(left, band.top() + 5.4 * u),
        pos2(
            right,
            band.top() + 5.4 * u + height.max(12.8 * u).min(band.height() - 9. * u),
        ),
    )
}

/// Every click by how early or late it was, three milliseconds a bar.
pub(super) fn bars(p: &Painter, area: Rect, u: f32, play: &Play<'_>) {
    const BARS: usize = 41;
    const STEP: f64 = 3.;
    let rate = play.view.config.rate();
    let small = Label::new(1.4 * u, SOFT);
    let graph = area.with_max_y(area.bottom() - 2.4 * u);
    let Some(timing) = &play.timing else {
        small.at(
            p,
            area.center(),
            Align2::CENTER_CENTER,
            tr("results.no_clicks"),
        );
        return;
    };
    let mut bars = [0usize; BARS];
    for &(_, ms) in play.view.timing {
        let at = (ms / rate / STEP).round() + (BARS / 2) as f64;
        bars[at.clamp(0., BARS as f64 - 1.) as usize] += 1;
    }
    let most = bars.iter().copied().max().unwrap_or(1).max(1) as f32;
    let [great, good, _] = play.view.windows.map(|w| w / rate);
    let step = graph.width() / BARS as f32;
    for (i, &n) in bars.iter().enumerate() {
        let ms = (i as f64 - (BARS / 2) as f64).abs() * STEP;
        let ink = if ms < great {
            JUDGED[0]
        } else if ms < good {
            JUDGED[1]
        } else {
            JUDGED[2]
        };
        let height = (graph.height() * n as f32 / most).max(0.12 * u);
        let left = graph.left() + step * i as f32;
        let bar = Rect::from_min_max(
            pos2(left + 0.12 * step, graph.bottom() - height),
            pos2(left + 0.88 * step, graph.bottom()),
        );
        p.rect_filled(bar, 0.15 * u, ink);
    }
    let half = STEP * BARS as f64 * 0.5;
    let mean = (timing.mean_ms / half).clamp(-1., 1.) as f32;
    let x = graph.center().x + mean * graph.width() * 0.5;
    p.vline(
        x,
        graph.y_range(),
        Stroke::new((0.2 * u).max(1.), Color32::WHITE),
    );
    let y = area.bottom() - 1.1 * u;
    let early = fill("results.early", &[("n", &60)]);
    small.at(p, pos2(area.left(), y), Align2::LEFT_CENTER, &early);
    small.at(p, pos2(area.center().x, y), Align2::CENTER_CENTER, "0");
    let late = fill("results.late", &[("n", &60)]);
    small.at(p, pos2(area.right(), y), Align2::RIGHT_CENTER, &late);
}
