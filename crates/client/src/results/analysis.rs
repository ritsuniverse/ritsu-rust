//! What a replay shows, over the whole window: the mistakes one by one, then
//! the play from start to end. The close-up follows osu! Miss Analyzer.
//! It only says what was measured, never why.
use super::{
    modern::{JUDGED, LOW, Pane, Play, State, close, head, judged, shown, watch},
    timeline::{bars, cause, causes, event_color, event_name, words},
};
use crate::{
    map_panel::grade_pill,
    song_select::modern::{
        details::skill_name,
        draw::{SOFT, line, white},
        stats::thousands,
    },
};
use egui::{
    Align2, Color32, Id, Key, Mesh, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2,
};
use ritsu_contracts::{
    Action,
    run::{Event, Kind, Review},
};
use ritsu_framework::ui::spot::{self, Form};
use ritsu_framework::ui::{
    Label, Panel, Region,
    colors::*,
    drawing,
    kit::{self, Choice, Scroll},
    motion, press, press_with,
};
use ritsu_lang::{count, fill, tr};

/// A mistake that a line of text leads to.
struct Fact {
    text: String,
    event: Option<usize>,
}

fn spread(hits: &[(f64, f64)], rate: f64) -> f64 {
    ritsu_contracts::profiles::Timing::from_hits(hits, rate).map_or(0., |t| t.ur)
}

/// From the most useful to the least.
fn facts(review: &Review, clock: impl Fn(f64) -> String) -> Vec<Fact> {
    let mut all = vec![];
    let list: Vec<_> = review.events.iter().enumerate().collect();
    let list: Vec<_> = list.into_iter().filter(|(_, e)| !e.kind.hit()).collect();
    if list.len() > 2 {
        let span = review.length_ms * 0.12;
        let within = |from: f64| {
            let near = list
                .iter()
                .filter(move |(_, e)| e.ms >= from && e.ms < from + span);
            near.count()
        };
        let mut most = (0, 0);
        for (n, (_, event)) in list.iter().enumerate() {
            let found = within(event.ms);
            if found > most.0 {
                most = (found, n);
            }
        }
        let (n, first) = most;
        if n > 1 && 2 * n >= list.len() {
            let (from, to) = (list[first].1.ms, list[first + n - 1].1.ms);
            let (from, to) = (clock(from), clock(to));
            let values: [(&str, &dyn std::fmt::Display); 4] = [
                ("n", &n),
                ("all", &list.len()),
                ("from", &from),
                ("to", &to),
            ];
            all.push(Fact {
                text: fill("facts.together", &values),
                event: Some(list[first].0),
            });
        }
    }
    let outside = list.iter().filter(|(_, e)| e.kind == Kind::Outside);
    let outside: Vec<_> = outside.collect();
    if let Some((first, _)) = outside.first() {
        // Against the way from the note before.
        let short = outside.iter().filter(|(_, e)| {
            let Some(before) = e.object.checked_sub(1) else {
                return false;
            };
            let (a, b) = (&review.shapes[before], &review.shapes[e.object]);
            let from = a.path.last().copied().unwrap_or(a.pos);
            let way = [0, 1].map(|n| b.pos[n] - from[n]);
            let off = [0, 1].map(|n| e.cursor[n] - b.pos[n]);
            way[0] * off[0] + way[1] * off[1] < 0.
        });
        let short = short.count();
        let past = outside.len() - short;
        let (n, key) = if short >= past {
            (short, "facts.short")
        } else {
            (past, "facts.past")
        };
        all.push(Fact {
            text: fill(key, &[("n", &n), ("all", &outside.len())]),
            event: Some(*first),
        });
    }
    let lost = list.iter().max_by_key(|(_, e)| e.combo);
    if let Some((i, event)) = lost.filter(|(_, e)| e.combo > 20) {
        let values: [(&str, &dyn std::fmt::Display); 2] = [
            ("n", &thousands(event.combo.into())),
            ("at", &clock(event.ms)),
        ];
        all.push(Fact {
            text: fill("facts.combo", &values),
            event: Some(*i),
        });
    }
    let third = review.hits.len() / 3;
    if third > 9 {
        let first = spread(&review.hits[..third], review.rate);
        let last = spread(&review.hits[review.hits.len() - third..], review.rate);
        let key = if (last - first).abs() > first * 0.08 {
            "facts.spread"
        } else {
            "facts.even"
        };
        let (a, b) = (format!("{first:.0}"), format!("{last:.0}"));
        all.push(Fact {
            text: fill(key, &[("a", &a), ("b", &b)]),
            event: None,
        });
    }
    if let Some(timing) = ritsu_contracts::profiles::Timing::from_hits(&review.hits, review.rate) {
        let ms = format!("{:.1}", timing.mean_ms.abs());
        let key = match (timing.mean_ms.abs() < 4., timing.mean_ms < 0.) {
            (true, true) => "facts.centred_early",
            (true, false) => "facts.centred_late",
            (false, true) => "facts.early",
            (false, false) => "facts.late",
        };
        all.push(Fact {
            text: fill(key, &[("n", &ms)]),
            event: None,
        });
    }
    all
}

/// The mistakes in the list: with one cause, or every one that costs something.
fn listed(review: &Review, only: Option<Kind>) -> Vec<usize> {
    let clean = review.mistakes().next().is_none();
    let keep = |e: &Event| match only {
        Some(kind) => e.kind == kind,
        None => clean || !e.kind.hit(),
    };
    let all = review.events.iter().enumerate();
    all.filter(|(_, e)| keep(e)).map(|(i, _)| i).collect()
}

pub(super) fn show(
    ui: &mut Ui,
    area: Rect,
    u: f32,
    play: &Play<'_>,
    state: &mut State,
    action: &mut Action,
) {
    let id = Id::new("analysis");
    let ctx = &ui.ctx().clone();
    ui.interact(area, id.with("behind"), Sense::click_and_drag());
    let come = motion::enter(ctx, id.with("come"), 0, 0.25);
    ui.painter()
        .rect_filled(area, 0., Color32::from_rgb(23, 21, 30).gamma_multiply(come));
    let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(area));
    ui.multiply_opacity(come);
    let p = &ui.painter().clone();
    let left = Align2::LEFT_CENTER;
    let at = |x: f32, y: f32| area.min + vec2(x, y) * u;
    let wide = area.width() / u;

    let title = Label::new(2.4 * u, TEXT).bold();
    let end = title
        .at(p, at(4.4, 3.5), left, tr("results.analysis"))
        .right();
    grade_pill(p, pos2(end + 2.9 * u, at(0., 3.45).y), 1.12 * u, play.grade);
    let bold = Label::new(1.7 * u, TEXT).bold().tabular();
    let from = pos2(end + 8.2 * u, at(0., 3.45).y);
    let end = bold.at(p, from, left, &shown(play)).right();
    if let Some(map) = play.map() {
        let text = format!("{} · {}", map.title, map.version);
        let label = Label::new(1.65 * u, SOFT);
        line(
            p,
            pos2(end + 1.3 * u, from.y),
            at(wide - 15., 0.).x,
            label,
            &text,
        );
    }
    if close(ui, id.with("close"), at(wide - 6.3, 3.5), u) {
        state.pane = Pane::None;
        state.only = None;
    }
    let Some(review) = play.review.clone() else {
        let label = Label::new(1.7 * u, SOFT);
        let text = if play.view.can_replay {
            tr("results.reading")
        } else {
            tr("results.nothing")
        };
        label.at(p, area.center(), Align2::CENTER_CENTER, text);
        return;
    };

    // A taller window gives its room to the close-up.
    let split = area.height() / u - 33.4;
    let list = listed(&review, state.only);
    state.pick = state.pick.min(list.len().saturating_sub(1));
    let typing = ctx.memory(|m| m.focused()).is_some();
    if !typing && ui.is_enabled() && !list.is_empty() {
        let (back, on) = ctx.input(|i| {
            (
                i.key_pressed(Key::ArrowLeft),
                i.key_pressed(Key::ArrowRight),
            )
        });
        step(&mut state.pick, list.len(), back, on);
    }
    let column = Rect::from_min_max(at(4.4, 7.6), at(49., split));
    said(ui, column, u, play, &review, state);
    for (name, part) in [
        ("analysis.causes", column),
        (
            "analysis.each",
            Rect::from_min_max(at(52., 6.6), at(wide - 3., split - 0.6)),
        ),
        (
            "analysis.whole",
            Rect::from_min_max(at(3., split + 0.9), at(wide - 3., split + 29.)),
        ),
    ] {
        spot::mark(ctx, name, part, Form::Upright);
    }
    let side = wide - 39.;
    if list.is_empty() {
        let text = if review.events.is_empty() {
            tr("results.all_300")
        } else {
            tr("results.nothing_here")
        };
        let label = Label::new(1.8 * u, SOFT);
        let middle = at(0.5 * (53.1 + wide), split * 0.5);
        label.at(p, middle, Align2::CENTER_CENTER, text);
    } else {
        let list = listed(&review, state.only);
        state.pick = state.pick.min(list.len() - 1);
        let event = review.events[list[state.pick]];
        let picture = Rect::from_min_max(at(53.1, 6.6), at(side - 3.1, split - 7.));
        near(ui, picture, u, &review, &event);
        said_of(ui, picture, u, &review, &event, state, list.len());
        let column = Rect::from_min_max(at(side, 7.6), at(wide - 4.4, split));
        mistakes(ui, column, u, play, &review, &list, state, action);
    }
    let pen = Stroke::new((0.1 * u).max(1.), white(28));
    p.hline(at(4.4, 0.).x..=at(wide - 4.4, 0.).x, at(0., split).y, pen);

    // Below, the play from start to end.
    let low = split + 2.5;
    head(p, at(4.4, low), u, tr("results.during"));
    let extra = (wide - 192.).max(0.) * 0.4;
    lanes(
        ui,
        Rect::from_min_max(at(4.4, low + 1.6), at(79.7 + extra, low + 26.2)),
        u,
        play,
        &review,
    );
    let x = 86.6 + extra;
    head(p, at(x, low), u, tr("results.timing"));
    bars(
        p,
        Rect::from_min_size(at(x, low + 1.8), vec2(24.6, 13.) * u),
        u,
        play,
    );
    let x = 114.3 + extra;
    head(p, at(x, low), u, tr("results.places"));
    places(
        p,
        Rect::from_min_size(at(x, low + 2.), vec2(28., 16.) * u),
        u,
        &review,
    );
    let shares = Rect::from_min_max(at(144.8 + extra, low), at(wide - 4.4, low + 26.));
    parts(ui, shares, u, play, &review, state);
}

fn step(pick: &mut usize, count: usize, back: bool, on: bool) {
    if back {
        *pick = (*pick + count - 1) % count;
    } else if on {
        *pick = (*pick + 1) % count;
    }
}

/// A line whose numbers stand out. Returns its right edge.
fn rich(p: &Painter, at: Pos2, right: f32, label: Label, text: &str) -> f32 {
    let strong = label.bold().tabular().ink(TEXT);
    let number = |word: &str| word.contains(|c: char| c.is_ascii_digit());
    let mut parts: Vec<(bool, String)> = vec![];
    for word in text.split_inclusive(' ') {
        let bold = number(word);
        match parts.last_mut() {
            Some((same, part)) if *same == bold => part.push_str(word),
            _ => parts.push((bold, word.into())),
        }
    }
    let mut x = at.x;
    for (bold, part) in parts {
        if x >= right {
            break;
        }
        let label = if bold { strong } else { label };
        line(p, pos2(x, at.y), right, label, &part);
        x += label.measure(p.ctx(), &part).x;
    }
    x.min(right)
}

// A numeric index and an enum discriminant can hash to the same egui ID.
fn fact_id(i: usize) -> Id {
    Id::new("analysis-said").with("fact").with(i)
}
fn cause_id(kind: Kind) -> Id {
    Id::new("analysis-said").with("cause").with(kind)
}

/// Facts, then the causes with their number.
fn said(ui: &Ui, area: Rect, u: f32, play: &Play<'_>, review: &Review, state: &mut State) {
    let p = ui.painter();
    let id = Id::new("analysis-said");
    head(p, area.left_top(), u, tr("results.shows"));
    let mut y = area.top() + 3.5 * u;
    for (i, fact) in facts(review, |ms| play.clock(ms)).iter().enumerate() {
        let label = Label::new(1.5 * u, SOFT);
        let row = Rect::from_min_size(pos2(area.left(), y - 1.2 * u), vec2(area.width(), 2.4 * u));
        let Some(event) = fact.event else {
            rich(p, pos2(area.left(), y), area.right(), label, &fact.text);
            y += 2.85 * u;
            continue;
        };
        let shape = Panel::new(CONTROL).rounded(0.4 * u);
        let width = label.measure(ui.ctx(), &fact.text).x.min(row.width());
        let row = row.with_max_x(row.left() + width);
        let hit = press(ui, fact_id(i), &shape, row);
        let ink = SOFT.lerp_to_gamma(Color32::WHITE, hit.hover);
        let end = rich(
            p,
            pos2(area.left(), y),
            area.right(),
            label.ink(ink),
            &fact.text,
        );
        let pen = Stroke::new((0.1 * u).max(1.), ink.gamma_multiply(0.6));
        p.hline(area.left()..=end, y + 1. * u, pen);
        hit.ring(p, shape, row, u);
        if hit.clicked {
            state.only = None;
            let list = listed(review, None);
            state.pick = list.iter().position(|&n| n == event).unwrap_or(0);
        }
        y += 2.85 * u;
    }

    y += 1.5 * u;
    let bad = causes(review, false);
    let hits = causes(review, true);
    let sum: usize = bad.iter().map(|c| c.1).sum();
    let text = if sum > 0 {
        count("results.by_cause", sum)
    } else {
        tr("results.no_miss").into()
    };
    head(p, pos2(area.left(), y), u, &text);
    if state.only.is_some() {
        let label = Label::new(1.5 * u, LILAC);
        let text = tr("results.show_all");
        let width = label.measure(ui.ctx(), text).x + 1.6 * u;
        let place =
            Rect::from_center_size(pos2(area.right() - width * 0.5, y), vec2(width, 2.6 * u));
        let shape = Panel::new(CONTROL).rounded(0.5 * u);
        let hit = press(ui, id.with("all"), &shape, place);
        let ink = LILAC.lerp_to_gamma(Color32::WHITE, hit.hover);
        label
            .ink(ink)
            .at(p, place.center(), Align2::CENTER_CENTER, text);
        hit.ring(p, shape, place, u);
        if hit.clicked {
            state.only = None;
            state.pick = 0;
        }
    }
    y += 4.1 * u;
    let most = bad.iter().chain(&hits).map(|c| c.1).max().unwrap_or(1);
    // Small windows shorten the rows rather than lose the last ones.
    let rows = (bad.len() + hits.len()).max(1) as f32;
    let pitch = ((area.bottom() - y) / rows).min(2.75 * u);
    for (kind, n) in bad.into_iter().chain(hits) {
        let on = state.only == Some(kind);
        let row = Rect::from_center_size(
            pos2(area.center().x, y),
            vec2(area.width() + 1.6 * u, pitch * 0.96),
        );
        let shape = Panel::new(CONTROL).rounded(0.5 * u);
        let hit = press_with(ui, cause_id(kind), &shape, row, Sense::click());
        let light = if on { 1. } else { 0.6 * hit.hover };
        Panel::new(CONTROL.gamma_multiply(light))
            .rounded(0.5 * u)
            .paint(p, Region::new(row));
        let (icon, name, _) = cause(kind);
        let ink = if kind.hit() { SOFT } else { LOW };
        icon.paint(p, pos2(area.left() + 0.9 * u, y), 1.6 * u, ink, 0.);
        let label = Label::new(1.5 * u, TEXT);
        line(
            p,
            pos2(area.left() + 2.9 * u, y),
            area.left() + 22.8 * u,
            label,
            name,
        );
        let bar = Rect::from_min_size(
            pos2(area.left() + 23.1 * u, y - 0.45 * u),
            vec2((17.6 * n as f32 / most as f32).max(0.5) * u, 0.9 * u),
        );
        let fill = if kind.hit() {
            Color32::from_rgb(141, 134, 173)
        } else {
            JUDGED[3]
        };
        p.rect_filled(bar, 0.3 * u, fill);
        let label = Label::new(1.55 * u, TEXT).bold().tabular();
        label.at(
            p,
            pos2(area.right(), y),
            Align2::RIGHT_CENTER,
            &n.to_string(),
        );
        hit.ring(p, shape, row, u);
        if hit.clicked {
            state.only = (!on).then_some(kind);
            state.pick = 0;
        }
        y += pitch;
    }
}

/// Where the cursor was at a time.
fn cursor(review: &Review, ms: f64) -> [f32; 2] {
    let after = review.cursor.partition_point(|c| c.0 <= ms);
    let Some(&(from, a)) = after.checked_sub(1).and_then(|i| review.cursor.get(i)) else {
        return review.cursor.first().map_or([256., 192.], |c| c.1);
    };
    let Some(&(to, b)) = review.cursor.get(after) else {
        return a;
    };
    let part = ((ms - from) / (to - from).max(1e-6)) as f32;
    [0, 1].map(|n| a[n] + (b[n] - a[n]) * part)
}

/// Notes around a mistake, the way of the cursor and the click.
fn near(ui: &Ui, area: Rect, u: f32, review: &Review, event: &Event) {
    let ctx = ui.ctx();
    Panel::new(Color32::from_rgb(14, 13, 20))
        .rounded(0.8 * u)
        .paint(ui.painter(), Region::new(area));
    let p = &ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
    let Some(note) = review.shapes.get(event.object) else {
        return;
    };
    let real = review.rate;
    let slip = event.kind.slider();
    let (from, to) = if slip || note.spinner {
        (note.start - 620. * real, note.end + 250. * real)
    } else {
        let click = event.ms;
        (
            note.start.min(click) - 620. * real,
            note.start.max(click) + 220. * real,
        )
    };
    let scale = (area.width() / 470.).min(area.height() / 300.);
    let last = note.path.last().copied().unwrap_or(note.pos);
    let middle = if slip {
        [0, 1].map(|n| 0.5 * (note.pos[n] + last[n]))
    } else {
        [0, 1].map(|n| note.pos[n] + 0.4 * (event.cursor[n] - note.pos[n]).clamp(-90., 90.))
    };
    let place = |q: [f32; 2]| area.center() + (Vec2::from(q) - Vec2::from(middle)) * scale;
    let radius = review.radius * scale;
    let field = Rect::from_min_max(place([0., 0.]), place([512., 384.]));
    let pen = Stroke::new((0.12 * u).max(1.), white(38));
    p.rect_stroke(field, 0.8 * u, pen, egui::StrokeKind::Middle);

    let around = [event.object + 1, event.object.wrapping_sub(1), event.object];
    for i in around {
        let Some(shape) = review.shapes.get(i).filter(|s| !s.spinner) else {
            continue;
        };
        let here = i == event.object;
        // The next one, only if it was already there.
        if !here && (shape.start > to + 500. * real || shape.end < from - 500. * real) {
            continue;
        }
        let ink = if here {
            PINK
        } else {
            Color32::from_rgb(92, 87, 118)
        };
        let inside = Color32::from_rgb(29, 26, 39);
        if shape.path.len() > 1 {
            let path: Vec<Pos2> = shape.path.iter().map(|q| place(*q)).collect();
            for (width, ink) in [(radius, ink), (0.9 * radius, inside)] {
                for at in &path {
                    p.circle_filled(*at, width, ink);
                }
                p.add(Shape::line(path.clone(), Stroke::new(2. * width, ink)));
            }
        }
        let at = place(shape.pos);
        p.circle(at, radius * 0.94, inside, Stroke::new(0.12 * radius, ink));
        let label = Label::new(radius * 0.85, if here { TEXT } else { ink }).bold();
        label.at(p, at, Align2::CENTER_CENTER, &shape.number.to_string());
    }

    let points = ((to - from) / real / 1000. * 90.).ceil() as usize;
    let when = |i: usize| from + (to - from) * i as f64 / points as f64;
    let way: Vec<_> = (0..=points)
        .map(|i| (when(i), place(cursor(review, when(i)))))
        .collect();
    let all = way.iter().map(|w| w.1).collect();
    p.add(Shape::line(all, Stroke::new(0.35 * u, white(110))));
    // Gold while the note could be hit, or the slider had to be followed.
    let bright = |ms: f64| {
        if slip {
            (note.start..=note.end).contains(&ms)
        } else {
            (ms - note.start).abs() <= review.windows[2].min(60. * real)
        }
    };
    let gold: Vec<_> = way.iter().filter(|w| bright(w.0)).map(|w| w.1).collect();
    if gold.len() > 1 {
        p.add(Shape::line(gold, Stroke::new(0.5 * u, GOLD)));
    }
    if !matches!(event.kind, Kind::NoClick | Kind::Spinner) {
        let at = place(event.cursor);
        let ink = event_color(event);
        p.circle(
            at,
            1.5 * u,
            BACKGROUND,
            Stroke::new(0.35 * u, Color32::WHITE),
        );
        for arm in [vec2(0.7, 0.), vec2(0., 0.7)] {
            p.line_segment([at - arm * u, at + arm * u], Stroke::new(0.35 * u, ink));
        }
    }
    // Three times slower than the play, again and again.
    let ms = if motion::reduced(ctx) {
        note.start
    } else {
        ctx.request_repaint();
        let whole = (to - from) / real / 1000. * 3.;
        from + (to - from) * (ctx.input(|i| i.time) % whole) / whole
    };
    p.circle_filled(place(cursor(review, ms)), 0.9 * u, Color32::WHITE);
}

fn said_of(
    ui: &Ui,
    picture: Rect,
    u: f32,
    review: &Review,
    event: &Event,
    state: &mut State,
    count: usize,
) {
    let p = ui.painter();
    let id = Id::new("analysis-of");
    let y = picture.bottom() + 3.1 * u;
    let name = Label::new(2.3 * u, event_color(event)).bold();
    let left = Align2::LEFT_CENTER;
    let end = name
        .at(p, pos2(picture.left(), y), left, &event_name(event))
        .right();
    let right = picture.right() - 13.6 * u;
    let from = end + 1.5 * u;
    let label = Label::new(1.7 * u, TEXT);
    line(
        p,
        pos2(from, y - 0.9 * u),
        right,
        label,
        &words(event, review),
    );
    let text = if event.combo > 1 {
        let n = thousands(event.combo.into());
        fill("results.broke", &[("n", &n)])
    } else {
        tr("results.kept").into()
    };
    line(
        p,
        pos2(from, y + 1.2 * u),
        right,
        Label::new(1.4 * u, SOFT),
        &text,
    );
    let label = Label::new(1.5 * u, SOFT).tabular();
    let text = fill("results.nth", &[("n", &(state.pick + 1)), ("all", &count)]);
    label.at(
        p,
        pos2(picture.right() - 5.8 * u, y),
        Align2::CENTER_CENTER,
        &text,
    );
    for (i, (x, tip)) in [
        (picture.right() - 9.9 * u, tr("results.before")),
        (picture.right() - 1.65 * u, tr("results.after")),
    ]
    .into_iter()
    .enumerate()
    {
        let area = Rect::from_center_size(pos2(x, y), Vec2::splat(3.3 * u));
        let shape = Panel::new(CONTROL).rounded(0.6 * u);
        let hit = press(ui, id.with(i), &shape, area);
        Panel::new(CONTROL.lerp_to_gamma(TEXT, 0.12 * hit.hover))
            .rounded(0.6 * u)
            .paint(p, Region::new(area));
        let turn = std::f32::consts::PI * i as f32;
        drawing::BACK.paint(p, area.center(), 1.8 * u, TEXT, turn);
        hit.ring(p, shape, area, u);
        kit::tip(ui, &hit, u, tip);
        if hit.clicked {
            step(&mut state.pick, count, i == 0, i == 1);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn mistakes(
    ui: &mut Ui,
    area: Rect,
    u: f32,
    play: &Play<'_>,
    review: &Review,
    shown: &[usize],
    state: &mut State,
    action: &mut Action,
) {
    let id = Id::new("analysis-list");
    let title = match state.only {
        Some(kind) => cause(kind).1,
        None if review.mistakes().next().is_some() => tr("results.all"),
        None => tr("results.all_hits"),
    };
    head(ui.painter(), area.left_top(), u, title);
    let event = review.events[shown[state.pick]];
    let foot = area.bottom() - 12.8 * u;
    let list = Rect::from_min_max(
        area.left_top() + vec2(0., 2. * u),
        pos2(area.right(), foot - 1.5 * u),
    );
    const PITCH: f32 = 3.72;
    let mut scroll = Scroll::load(ui, id);
    let last = id.with("pick");
    let key = (state.pick, state.only);
    if ui.data(|d| d.get_temp::<(usize, Option<Kind>)>(last)) != Some(key) {
        ui.data_mut(|d| d.insert_temp(last, key));
        let top = state.pick as f32 * PITCH * u;
        scroll.reveal(top, top + PITCH * u, list.height());
    }
    scroll.update(ui, id, list, shown.len() as f32 * PITCH * u, u);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list));
    child.set_clip_rect(list.expand(0.3 * u).intersect(ui.clip_rect()));
    let first = (scroll.offset() / (PITCH * u)) as usize;
    let fit = (list.height() / (PITCH * u)).ceil() as usize + 1;
    for (i, &n) in shown.iter().enumerate().skip(first).take(fit) {
        let event = &review.events[n];
        let top = list.top() + i as f32 * PITCH * u - scroll.offset();
        let row = Rect::from_min_size(pos2(list.left(), top), vec2(list.width() - u, 3.45 * u));
        let on = i == state.pick;
        let shape = Panel::new(CONTROL).rounded(0.6 * u);
        let hit = press_with(&child, id.with(n), &shape, row, Sense::CLICK);
        let p = child.painter();
        let light = if on { 1. } else { 0.5 * hit.hover };
        Panel::new(CONTROL.gamma_multiply(light))
            .rounded(0.6 * u)
            .paint(p, Region::new(row));
        if on {
            let edge = row.with_max_x(row.left() + 0.35 * u);
            p.rect_filled(edge, 0.15 * u, PINK);
        }
        let y = row.center().y;
        let (icon, name, _) = cause(event.kind);
        icon.paint(
            p,
            pos2(row.left() + 2. * u, y),
            1.6 * u,
            event_color(event),
            0.,
        );
        let label = Label::new(1.5 * u, TEXT).bold().tabular();
        label.at(
            p,
            pos2(row.left() + 4. * u, y),
            Align2::LEFT_CENTER,
            &play.clock(event.ms),
        );
        let from = pos2(row.left() + 8.8 * u, y);
        line(
            p,
            from,
            row.right() - 0.6 * u,
            Label::new(1.5 * u, TEXT),
            name,
        );
        if hit.clicked {
            state.pick = i;
        }
    }
    scroll.save(ui, id);

    let strip = Rect::from_min_size(pos2(area.left(), foot), vec2(area.width(), 2.4 * u));
    window(ui.painter(), strip, u, review, &event);
    if play.view.can_replay {
        let button = Rect::from_min_size(
            pos2(area.left(), foot + 6.6 * u),
            vec2(area.width(), 4.3 * u),
        );
        let text = fill("results.watch_at", &[("at", &play.clock(event.ms))]);
        if watch(ui, id.with("watch"), button, u, &text) {
            *action = Action::WatchFrom((event.ms - 2000. * review.rate).max(0.));
        }
    }
}

/// The click among the moments that count, or how long a slider was held.
fn window(p: &Painter, area: Rect, u: f32, review: &Review, event: &Event) {
    let small = Label::new(1.4 * u, SOFT).tabular();
    let y = area.bottom() + 2.1 * u;
    let words = |a: &str, b: &str, c: &str| {
        small.at(p, pos2(area.left(), y), Align2::LEFT_CENTER, a);
        small.at(p, pos2(area.center().x, y), Align2::CENTER_CENTER, b);
        small.at(p, pos2(area.right(), y), Align2::RIGHT_CENTER, c);
    };
    p.rect_filled(area, 0.3 * u, white(14));
    let mark = |x: f32| {
        let bar = Rect::from_center_size(pos2(x, area.center().y), vec2(0.5 * u, area.height()));
        p.rect_filled(bar.expand2(vec2(0.2 * u, 0.)), 0., BACKGROUND);
        p.rect_filled(bar, 0., Color32::WHITE);
    };
    if event.kind.slider() {
        let shape = &review.shapes[event.object];
        let part = ((event.ms - shape.start) / (shape.end - shape.start).max(1.)).clamp(0., 1.);
        let x = area.left() + area.width() * part as f32;
        let fill_color = JUDGED[0].lerp_to_gamma(BACKGROUND, 0.45);
        p.rect_filled(area.with_max_x(x), 0.3 * u, fill_color);
        mark(x);
        let held = fill("results.held", &[("n", &format!("{:.0}", part * 100.))]);
        return words(tr("results.slider_start"), &held, tr("results.slider_end"));
    }
    let edge = review.windows[2] * 1.9;
    let x = |ms: f64| area.center().x + area.width() * 0.5 * (ms / edge).clamp(-1., 1.) as f32;
    for (ms, grade) in review.windows.into_iter().zip([300, 100, 50]).rev() {
        let zone = Rect::from_x_y_ranges(x(-ms)..=x(ms), area.y_range());
        p.rect_filled(zone, 0.3 * u, judged(grade).lerp_to_gamma(BACKGROUND, 0.5));
    }
    let none = matches!(event.kind, Kind::NoClick | Kind::Spinner);
    if !none {
        mark(x(event.offset_ms));
    }
    let middle = if none {
        tr("results.no_click")
    } else {
        tr("results.on_time")
    };
    words(tr("results.too_early"), middle, tr("results.too_late"));
}

fn polygon(p: &Painter, area: Rect, points: &[Pos2], u: f32) {
    let mut mesh = Mesh::default();
    let ink = LILAC.gamma_multiply(0.16);
    for (i, at) in points.iter().enumerate() {
        mesh.colored_vertex(*at, ink);
        mesh.colored_vertex(pos2(at.x, area.bottom()), ink);
        if i > 0 {
            let n = 2 * i as u32;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n, n + 1);
        }
    }
    p.add(Shape::mesh(mesh));
    p.add(Shape::line(
        points.to_vec(),
        Stroke::new((0.18 * u).max(1.), LILAC),
    ));
}

/// One value on each line, the same time for all.
fn lanes(ui: &Ui, area: Rect, u: f32, play: &Play<'_>, review: &Review) {
    let p = ui.painter();
    let Some(end) = review.moments.last().copied() else {
        return;
    };
    let length = review.length_ms.max(1.);
    let plot = Rect::from_min_max(
        pos2(area.left() + 7.6 * u, area.top()),
        pos2(area.right() - 7.6 * u, area.bottom()),
    );
    let x = |ms: f64| plot.left() + plot.width() * (ms / length).clamp(0., 1.) as f32;
    let pointer = ui.ctx().pointer_hover_pos();
    let pointer = pointer.filter(|at| plot.contains(*at) && ui.rect_contains_pointer(plot));
    let seen = pointer.map(|at| f64::from((at.x - plot.left()) / plot.width()) * length);
    let moment = seen.and_then(|ms| review.at(ms)).copied().unwrap_or(end);
    let low = review.moments.iter().skip(8).map(|m| m.accuracy);
    let low = low.fold(98f32, f32::min).floor().max(0.);
    let most = |of: fn(&ritsu_contracts::run::Moment) -> f32| {
        review.moments.iter().map(of).fold(1f32, f32::max)
    };
    let pitch = area.height() / 5.;
    let label = Label::new(1.45 * u, TEXT).bold();
    let tiny = Label::new(1.1 * u, SOFT).tabular();
    let left = Align2::LEFT_CENTER;
    type Of = fn(&ritsu_contracts::run::Moment) -> f32;
    let rows: [(&str, Of, f32, f32, String); 4] = [
        (
            tr("select.combo"),
            |m| m.combo as f32,
            0.,
            most(|m| m.combo as f32),
            format!("{}x", thousands(moment.combo.into())),
        ),
        (
            tr("select.accuracy"),
            |m| m.accuracy,
            low,
            100.,
            format!("{:.2}%", moment.accuracy),
        ),
        (
            tr("results.health"),
            |m| m.health,
            0.,
            1.,
            format!("{:.0}%", 100. * moment.health),
        ),
        (
            "PP",
            |m| m.pp,
            0.,
            most(|m| m.pp),
            format!("{:.0}", moment.pp),
        ),
    ];
    let clip = p.with_clip_rect(plot.expand(0.2 * u).intersect(p.clip_rect()));
    let foot = Stroke::new((0.1 * u).max(1.), white(36));
    for (i, (name, of, from, to, value)) in rows.into_iter().enumerate() {
        let lane = Rect::from_min_size(
            pos2(plot.left(), plot.top() + pitch * i as f32),
            vec2(plot.width(), pitch - 0.7 * u),
        );
        for &(from, to) in &review.breaks {
            let rest = Rect::from_x_y_ranges(x(from)..=x(to), lane.y_range());
            p.rect_filled(rest, 0., white(12));
        }
        let y = |value: f32| {
            let part = ((value - from) / (to - from).max(1e-6)).clamp(0., 1.);
            lane.bottom() - (0.04 + 0.92 * part) * lane.height()
        };
        let mut points: Vec<Pos2> = vec![];
        for moment in &review.moments {
            let at = pos2(x(moment.ms), y(of(moment)));
            match points.last().copied() {
                // A combo falls at once.
                Some(before) if i == 0 && at.y > before.y => points.push(pos2(at.x, before.y)),
                None => points.push(pos2(
                    lane.left(),
                    if i == 0 || i == 3 { y(from) } else { y(to) },
                )),
                _ => {}
            }
            points.push(at);
        }
        polygon(&clip, lane, &points, u);
        p.hline(lane.x_range(), lane.bottom(), foot);
        let middle = lane.center().y;
        label.at(p, pos2(area.left(), middle), left, name);
        if i == 1 {
            let edge = lane.left() - 1.2 * u;
            for (y, text) in [(lane.top() + 0.5 * u, 100.), (lane.bottom() - 0.5 * u, low)] {
                tiny.at(
                    p,
                    pos2(edge, y),
                    Align2::RIGHT_CENTER,
                    &format!("{text:.0}%"),
                );
            }
        }
        let at = pos2(plot.right() + 1.4 * u, middle);
        label.tabular().at(p, at, left, &value);
    }

    let lane = Rect::from_min_size(
        pos2(plot.left(), plot.top() + pitch * 4.),
        vec2(plot.width(), pitch - 0.7 * u),
    );
    let middle = lane.center().y;
    p.hline(lane.x_range(), middle, foot);
    p.hline(lane.x_range(), lane.bottom(), foot);
    let great = review.windows[0];
    let mut dots = Mesh::default();
    for large in [false, true] {
        for &(ms, off) in review.hits.iter().filter(|h| (h.1.abs() > great) == large) {
            let part = (off / review.rate / 60.).clamp(-1., 1.) as f32;
            let at = pos2(x(ms), middle + part * 0.46 * lane.height());
            let (size, ink) = if large {
                (0.55 * u, Color32::WHITE)
            } else {
                (0.3 * u, LILAC.gamma_multiply(0.7))
            };
            dots.add_colored_rect(Rect::from_center_size(at, Vec2::splat(size)), ink);
        }
    }
    p.add(Shape::mesh(dots));
    label.at(
        p,
        pos2(area.left(), middle),
        left,
        tr("results.lane_timing"),
    );
    let edge = lane.left() - 1.2 * u;
    tiny.at(
        p,
        pos2(edge, lane.top() + 0.4 * u),
        Align2::RIGHT_CENTER,
        tr("results.lane_early"),
    );
    tiny.at(
        p,
        pos2(edge, lane.bottom() - 0.4 * u),
        Align2::RIGHT_CENTER,
        tr("results.lane_late"),
    );
    let text = match seen {
        Some(ms) => {
            let after = review.hits.partition_point(|h| h.0 <= ms);
            let hit = after.checked_sub(1).map_or(0., |i| review.hits[i].1);
            format!("{:+.0} ms", hit / review.rate).replace('-', "−")
        }
        None => play
            .timing
            .as_ref()
            .map_or(String::new(), |t| format!("{:.1} UR", t.ur)),
    };
    let at = pos2(plot.right() + 1.4 * u, middle);
    label.tabular().at(p, at, left, &text);

    if let Some((at, ms)) = pointer.zip(seen) {
        let pen = Stroke::new((0.15 * u).max(1.), white(150));
        p.vline(at.x, plot.y_range(), pen);
        let text = play.clock(ms);
        let small = Label::new(1.3 * u, TEXT).tabular();
        let width = small.measure(ui.ctx(), &text).x + 1.2 * u;
        let tip = Rect::from_center_size(pos2(at.x, plot.top() - 0.2 * u), vec2(width, 2. * u));
        Panel::new(CONTROL)
            .rounded(0.4 * u)
            .paint(p, Region::new(tip));
        small.at(p, tip.center(), Align2::CENTER_CENTER, &text);
    }
}

/// Where each click landed on its circle.
fn places(p: &Painter, area: Rect, u: f32, review: &Review) {
    let side = area.height().min(16. * u);
    let c = pos2(area.left() + side * 0.5, area.top() + side * 0.5);
    let radius = side * 0.29;
    let pen = Stroke::new((0.1 * u).max(1.), white(90));
    p.circle(c, radius, white(8), pen);
    let thin = Stroke::new((0.08 * u).max(1.), white(26));
    p.hline(c.x - radius..=c.x + radius, c.y, thin);
    p.vline(c.x, c.y - radius..=c.y + radius, thin);
    let clicks = review.clicks.iter();
    // Thousands of them would only hide each other.
    let every = (review.clicks.len() / 1200).max(1);
    let mut dots = Mesh::default();
    let (mut sum, mut n, mut outside) = (Vec2::ZERO, 0, 0);
    for (i, click) in clicks.enumerate() {
        let at = Vec2::from(click.at);
        if click.grade > 0 {
            sum += at;
            n += 1;
        } else if at.length() > 1. {
            outside += 1;
        }
        if click.grade == 300 && i % every != 0 {
            continue;
        }
        let far = at.length();
        let at = if far > 1.7 { at * (1.7 / far) } else { at };
        let ink = judged(click.grade).gamma_multiply(0.8);
        let dot = Rect::from_center_size(c + at * radius, Vec2::splat(0.28 * u));
        dots.add_colored_rect(dot, ink);
    }
    p.add(Shape::mesh(dots));
    let mean = sum / n.max(1) as f32 * review.radius;
    let left = c.x + side * 0.5 + 0.8 * u;
    let label = Label::new(1.4 * u, SOFT);
    let px = format!("{:.0}", mean.length());
    let texts = [
        fill("results.from_centre", &[("n", &px)]),
        count("results.outside", outside),
    ];
    let mut y = c.y - 3.4 * u;
    for text in texts {
        for part in label.lines(p.ctx(), &text, (area.right() - left).max(u)) {
            label.at(p, pos2(left, y), Align2::LEFT_CENTER, &part);
            y += 1.9 * u;
        }
        y += 0.5 * u;
    }
}

/// What each skill gave, next to a perfect play.
fn parts(ui: &Ui, area: Rect, u: f32, play: &Play<'_>, review: &Review, state: &mut State) {
    let p = ui.painter();
    head(
        p,
        area.left_top() + vec2(0., 0.4 * u),
        u,
        tr("results.breakdown"),
    );
    let label = Label::new(1.45 * u, SOFT);
    if review.shares.is_empty() {
        let text = if play.view.failed {
            tr("results.pp_failed")
        } else {
            tr("results.pp_none")
        };
        label.at(
            p,
            area.left_top() + vec2(0., 3.8 * u),
            Align2::LEFT_CENTER,
            text,
        );
        return;
    }
    let names = ["PP", "%"];
    let mut chosen = usize::from(state.percent);
    let choice = Rect::from_min_size(
        pos2(area.right() - 11.8 * u, area.top() - 1. * u),
        vec2(11.8, 2.9) * u,
    );
    if Choice::new(&names).show(ui, Id::new("analysis-pp"), choice, u, &mut chosen) {
        state.percent = chosen == 1;
    }
    let most = review.shares.iter().map(|s| s.most).fold(1e-6, f64::max);
    let room = area.width() - 9.5 * u - 18.6 * u;
    let mut y = area.top() + 4.2 * u;
    let bold = Label::new(1.7 * u, TEXT).bold().tabular();
    let small = label.tabular();
    for share in &review.shares {
        let name = Label::new(1.5 * u, TEXT);
        let left = area.left();
        line(
            p,
            pos2(left, y),
            left + 9.2 * u,
            name,
            skill_name(share.skill),
        );
        let whole = if state.percent { 1. } else { share.most / most } as f32;
        let bar = Rect::from_min_size(
            pos2(left + 9.5 * u, y - 0.65 * u),
            vec2(room * whole, 1.3 * u),
        );
        p.rect_filled(bar, 0.2 * u, JUDGED[3].lerp_to_gamma(BACKGROUND, 0.62));
        let part = (share.got / share.most.max(1e-6)).clamp(0., 1.);
        let got = bar.with_max_x(bar.left() + bar.width() * part as f32);
        p.rect_filled(got, 0.2 * u, GOLD);
        let end = area.right() - 6.2 * u;
        let (main, rest) = if state.percent {
            (format!("{:.0}", 100. * part), "%".to_owned())
        } else {
            let of = format!("{:.0}", share.most);
            (
                format!("{:.0}", share.got),
                fill("results.of_pp", &[("n", &of)]),
            )
        };
        let from = small
            .at(p, pos2(end, y + 0.1 * u), Align2::RIGHT_CENTER, &rest)
            .left();
        bold.at(p, pos2(from - 0.4 * u, y), Align2::RIGHT_CENTER, &main);
        let lost = share.most.round() - share.got.round();
        if lost > 0. {
            let text = format!("−{lost:.0}pp");
            let at = pos2(area.right(), y);
            small.bold().ink(LOW).at(p, at, Align2::RIGHT_CENTER, &text);
        }
        y += 3.1 * u;
    }
    let sum: f64 = review.shares.iter().map(|s| s.most).sum();
    let mut text = fill("results.compared", &[("n", &format!("{sum:.0}"))]);
    if let Some(full) = review.full_combo_pp.filter(|_| play.view.stats.misses > 0) {
        text.push(' ');
        text += &fill("results.with_combo", &[("n", &format!("{full:.0}"))]);
    }
    for part in label.lines(p.ctx(), &text, area.width()) {
        label.at(p, pos2(area.left(), y), Align2::LEFT_CENTER, &part);
        y += 1.8 * u;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritsu_contracts::run::Shape as Note;

    #[test]
    fn replay_facts_and_cause_filters_have_distinct_ids() {
        for i in 0..5 {
            for kind in [
                Kind::Outside,
                Kind::Early,
                Kind::Late,
                Kind::NoClick,
                Kind::Locked,
            ] {
                assert_ne!(fact_id(i), cause_id(kind));
            }
        }
    }

    fn event(ms: f64, kind: Kind, combo: u32) -> Event {
        Event {
            ms,
            kind,
            grade: 0,
            object: 1,
            cursor: [60., 0.],
            offset_ms: -10.,
            combo,
        }
    }
    fn review(events: Vec<Event>) -> Review {
        let note = |x: f32| Note {
            start: 0.,
            end: 0.,
            pos: [x, 0.],
            path: [].into(),
            number: 1,
            spinner: false,
        };
        Review {
            length_ms: 100_000.,
            rate: 1.,
            radius: 30.,
            events,
            shapes: vec![note(0.), note(100.)],
            hits: (0..60)
                .map(|i| (f64::from(i), if i % 2 == 0 { -8. } else { 2. }))
                .collect(),
            ..Default::default()
        }
    }

    #[test]
    fn facts_are_only_what_was_measured() {
        let review = review(vec![
            event(1000., Kind::Outside, 5),
            event(50_000., Kind::Outside, 120),
            event(52_000., Kind::NoClick, 0),
            event(53_000., Kind::HitLate, 0),
        ]);
        let clock = |ms: f64| format!("{:.0}s", ms / 1000.);
        let texts: Vec<_> = facts(&review, clock)
            .into_iter()
            .map(|f| (f.text, f.event))
            .collect();
        // The cursor stopped at 60 on its way from 0 to 100.
        let expected = [
            ("2 of 3 mistakes between 50s and 52s", Some(1)),
            ("2 of 2 clicks outside were short of the note", Some(0)),
            ("The longest combo broken was 120x, at 50s", Some(1)),
            (
                "Unstable rate stayed even, 50 at the start and 50 at the end",
                None,
            ),
            ("Clicks are centred, 3.0 ms early on average", None),
        ];
        for (i, (text, event)) in expected.into_iter().enumerate() {
            assert_eq!(texts[i], (text.to_owned(), event));
        }
        assert_eq!(listed(&review, None), [0, 1, 2]);
        assert_eq!(listed(&review, Some(Kind::HitLate)), [3]);
    }

    #[test]
    fn hits_are_listed_when_nothing_was_missed() {
        let review = review(vec![event(1000., Kind::HitEarly, 0)]);
        assert_eq!(listed(&review, None), [0]);
        assert_eq!(causes(&review, false), []);
    }

    #[test]
    fn the_cursor_is_found_between_two_inputs() {
        let review = Review {
            cursor: vec![(0., [0., 0.]), (10., [10., 20.])],
            ..Default::default()
        };
        assert_eq!(cursor(&review, -5.), [0., 0.]);
        assert_eq!(cursor(&review, 5.), [5., 10.]);
        assert_eq!(cursor(&review, 50.), [10., 20.]);
    }
}
