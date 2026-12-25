// ArgonSkin and Screens/Play/HUD/ArgonCounterTextComponent (ppy Pty Ltd, MIT).
use super::super::extras::LABEL;
use super::*;
use crate::song_select::modern::draw::white;
use ritsu_framework::ui::{Grid, Label};

const RED_HEALTH: Color32 = Color32::from_rgb(255, 102, 102);
/// Windows of the timing bars.
const GREAT: Color32 = Color32::from_rgb(102, 204, 255);
const GOOD: Color32 = Color32::from_rgb(179, 217, 68);
const MEH: Color32 = Color32::from_rgb(255, 204, 34);

/// On the 192 by 108 grid of the 4.0 screens, from the edges of the window.
pub(super) struct Layout {
    pub(super) scale: f32,
    pub(super) score: Region,
    pub(super) health: Region,
    pub(super) accuracy: Region,
    pub(super) combo: Region,
    pub(super) judgments: Region,
    pub(super) progress: Region,
    pub(super) replay: Region,
}

impl Layout {
    pub(super) fn new(screen: Rect, field: Rect) -> Self {
        let u = Grid::new(screen).unit;
        let side = (field.left() - screen.left()) / u;
        let above = ((field.top() - screen.top()) / u - 0.05).min(10.8);
        let below = (screen.bottom() - field.bottom()) / u;
        let left = |x: f32, y: f32, w: f32, h: f32| {
            Region::new(Rect::from_min_size(
                screen.min + vec2(x, y) * u,
                vec2(w, h) * u,
            ))
        };
        let right = |x: f32, y: f32, w: f32, h: f32| {
            let min = screen.right_top() + vec2(-x - w, y) * u;
            Region::new(Rect::from_min_size(min, vec2(w, h) * u))
        };
        // Beside the playfield, or under it on a narrow window.
        let (high, up) = if side > 31.2 {
            (8.8, 9.2)
        } else {
            ((below - 5.6).min(8.8), 4.9)
        };
        let from = screen.height() / u - up - high;
        let wide = screen.width() / u;
        Self {
            scale: u,
            score: left(0., 0., 36., above),
            health: left(7., 2.6, 42.2, 7.),
            accuracy: right(2.8, 2.4, 24., above - 2.4),
            combo: left(5.1, from, 26., high),
            judgments: right(2.8, from, 26., high.min(5.4)),
            progress: left(9.6, screen.height() / u - 4.6, wide - 19.2, 3.4),
            replay: left(50., 0., wide - 100., above),
        }
    }
}

/// Behind the score, brighter towards the bottom.
fn plate(p: &Painter, screen: Pos2, u: f32) {
    let edge = |y: f32| {
        // Leaning, then round into the bottom.
        let low = ((y - 9.9) / 2.2).clamp(0., 1.);
        49.4 - 0.62 * (y - 2.8) - 2.6 * (1. - (1. - low * low).sqrt())
    };
    for (down, strength) in [(0.7, 0.35), (0., 0.75)] {
        let mut mesh = egui::Mesh::default();
        const STEPS: u32 = 24;
        for i in 0..=STEPS {
            let t = i as f32 / STEPS as f32;
            let y = 2.8 + 9.3 * t;
            let ink = alpha(Color32::from_rgb(79, 135, 173), strength * t);
            let right = edge(y) + if down > 0. { 1.1 } else { 0. };
            mesh.colored_vertex(screen + vec2(0., y + down) * u, ink);
            mesh.colored_vertex(screen + vec2(right, y + down) * u, ink);
            if i > 0 {
                let n = 2 * i;
                mesh.add_triangle(n - 2, n - 1, n);
                mesh.add_triangle(n - 1, n, n + 1);
            }
        }
        p.add(egui::Shape::mesh(mesh));
    }
}

/// The line of the health, from 0 to 1 along it, 300 by 50.
fn path() -> Vec<Vec2> {
    let mut points = vec![vec2(8., 10.), vec2(226., 10.)];
    let [a, b, c, d] = [
        vec2(226., 10.),
        vec2(246., 10.),
        vec2(246., 40.),
        vec2(266., 40.),
    ];
    for i in 1..=16 {
        let t = i as f32 / 16.;
        let s = 1. - t;
        points.push(a * s.powi(3) + b * (3. * s * s * t) + c * (3. * s * t * t) + d * t.powi(3));
    }
    points.push(vec2(292., 40.));
    points
}

fn cut(points: &[Vec2], part: f32) -> Vec<Vec2> {
    let steps: Vec<f32> = points.windows(2).map(|w| (w[1] - w[0]).length()).collect();
    let mut left = steps.iter().sum::<f32>() * part;
    let mut all = vec![points[0]];
    for (step, pair) in steps.iter().zip(points.windows(2)) {
        if left <= *step {
            all.push(pair[0] + (pair[1] - pair[0]) * (left / step.max(1e-6)));
            break;
        }
        left -= step;
        all.push(pair[1]);
    }
    all
}

/// A thick line with round ends, as one shape: it may be transparent.
fn tube(p: &Painter, points: &[Pos2], width: f32, ink: Color32) {
    let half = width * 0.5;
    let normal = |i: usize| {
        let (a, b) = (
            points[i.saturating_sub(1)],
            points[(i + 1).min(points.len() - 1)],
        );
        let along = (b - a).normalized();
        vec2(-along.y, along.x)
    };
    // One pixel fades at the edge.
    let soft = 1. / p.pixels_per_point();
    let mut mesh = egui::Mesh::default();
    let clear = Color32::TRANSPARENT;
    let row = |mesh: &mut egui::Mesh, at: Pos2, across: Vec2, half: f32| {
        let n = mesh.vertices.len() as u32;
        for (far, ink) in [
            (-half - soft * 0.5, clear),
            ((soft * 0.5 - half).min(0.), ink),
            ((half - soft * 0.5).max(0.), ink),
            (half + soft * 0.5, clear),
        ] {
            mesh.colored_vertex(at + across * far, ink);
        }
        if n > 0 {
            for i in 0..3 {
                let (a, b) = (n - 4 + i, n + i);
                mesh.add_triangle(a, a + 1, b);
                mesh.add_triangle(a + 1, b, b + 1);
            }
        }
    };
    let last = points.len() - 1;
    let caps = |i: usize, out: bool| {
        let across = normal(i);
        let along = vec2(across.y, -across.x) * if out { 1. } else { -1. };
        (1..=8).map(move |step| {
            let turn = step as f32 / 8. * std::f32::consts::FRAC_PI_2;
            (
                points[i] + along * half * turn.sin(),
                across,
                half * turn.cos(),
            )
        })
    };
    for (at, across, half) in caps(0, false).collect::<Vec<_>>().into_iter().rev() {
        row(&mut mesh, at, across, half);
    }
    for (i, &at) in points.iter().enumerate() {
        row(&mut mesh, at, normal(i), half);
    }
    for (at, across, half) in caps(last, true) {
        row(&mut mesh, at, across, half);
    }
    p.add(egui::Shape::mesh(mesh));
}

fn big(size: f32, u: f32, ink: Color32) -> Label {
    Label::new(size * u, ink)
        .bold()
        .tabular()
        .shadow(vec2(0., 0.2 * u), Color32::from_black_alpha(130))
}
fn small(u: f32) -> Label {
    Label::new(1.25 * u, LABEL).weight(700)
}

/// A number whose end is smaller, on the same line of writing. `x` is its
/// left side.
fn number(p: &Painter, x: f32, bottom: f32, label: Label, main: &str, rest: &str) {
    let tail = label.sized(0.6);
    let base = bottom - label.descent();
    let end = label
        .at(p, Pos2::new(x, bottom), Align2::LEFT_BOTTOM, main)
        .right();
    let at = Pos2::new(end, base + tail.descent());
    tail.at(p, at, Align2::LEFT_BOTTOM, rest);
}

impl Layout {
    pub(super) fn region(&self, kind: HudKind, screen: Rect) -> Rect {
        match kind {
            Score => self.score.rect,
            Health => self.health.rect,
            Accuracy => self.accuracy.rect,
            Combo => self.combo.rect,
            Judgments => self.judgments.rect,
            Progress => self.progress.rect,
            Replay => self.replay.rect,
            Timing => {
                Rect::from_center_size(screen.center(), vec2(screen.width(), 28. * self.scale))
            }
            _ => Rect::NOTHING,
        }
    }
}

pub(super) fn draw(
    painter: &Painter,
    view: &GameplaySnapshot<'_>,
    text: &HudText,
    kind: HudKind,
    area: Region,
    u: f32,
    opacity: f32,
) {
    let stats = view.stats;
    let rect = area.rect;
    match kind {
        Timing => timing_bars(painter, rect, view, u, opacity),
        Health => {
            let health = view.health.clamp(0., 1.);
            let scale = rect.width() / 300.;
            let place = |v: &Vec2| rect.min + *v * scale;
            let whole = path();
            let points: Vec<_> = whole.iter().map(place).collect();
            let width = 11. * scale;
            tube(painter, &points, width, white(46));
            // The line that comes from outside the window.
            let from = Pos2::new(rect.left() - 7. * u, points[0].y);
            let to = Pos2::new(rect.left() - 0.6 * u, points[0].y);
            painter.line_segment([from, to], Stroke::new(0.35 * u, WHITE));
            if health > 0. {
                let (ink, light) = if health < 0.2 {
                    (RED_HEALTH, RED_HEALTH)
                } else {
                    (Color32::from_rgb(247, 244, 255), GREAT)
                };
                let points: Vec<_> = cut(&whole, health).iter().map(place).collect();
                for (wider, part) in [(1.9, 0.05), (1.4, 0.09), (0.9, 0.14), (0.45, 0.22)] {
                    tube(painter, &points, width + wider * u, alpha(light, part));
                }
                tube(painter, &points, width, ink);
            }
        }
        Score => {
            plate(painter, rect.min, u);
            let at = Pos2::new(rect.right() - 0.8 * u, rect.bottom() - 2. * u);
            let label = big(4.8, u, WHITE);
            label.at(painter, at, Align2::RIGHT_CENTER, &text.score.value);
        }
        Accuracy => {
            let label = big(5., u, WHITE);
            let value = &text.accuracy.value;
            let (main, rest) = value.split_at(value.find('.').unwrap_or(value.len()));
            let ctx = painter.ctx();
            let width = label.measure(ctx, main).x + label.sized(0.6).measure(ctx, rest).x;
            let left = rect.right() - width;
            let at = Pos2::new(left, rect.top() + 1. * u);
            small(u).at(painter, at, Align2::LEFT_CENTER, tr("select.accuracy"));
            number(painter, left, rect.top() + 7.5 * u, label, main, rest);
        }
        Combo => {
            let broken = stats.combo == 0
                && view
                    .hits
                    .last()
                    .is_some_and(|hit| hit.1 == 0 && view.time_ms - hit.2 < 500.);
            let k = (rect.height() / (8.8 * u)).min(1.);
            let at = rect.left_top() + vec2(0., 0.9 * u);
            Label::new(1.4 * u, LABEL).weight(700).at(
                painter,
                at,
                Align2::LEFT_CENTER,
                tr("play.combo"),
            );
            let label = big(6.6 * k, u, if broken { RED } else { WHITE });
            let count = text.combo.value.trim_end_matches('x');
            number(painter, rect.left(), rect.bottom(), label, count, "x");
        }
        Judgments => {
            let cells = area.row(0.6 * u, [Fr(1.); 4]);
            for (cell, (label, count, color)) in cells.into_iter().zip([
                ("300", &text.judgments[0].value, GREAT),
                ("100", &text.judgments[1].value, GOOD),
                ("50", &text.judgments[2].value, MEH),
                ("Miss", &text.judgments[3].value, RED_HEALTH),
            ]) {
                let [caption, digits] = cell.column(0., [Fr(0.4), Fr(0.6)]);
                let name = Label::new(1.4 * u, color).weight(700);
                name.paint(painter, caption, Align2::RIGHT_CENTER, label);
                big(2., u, WHITE).paint(painter, digits, Align2::RIGHT_CENTER, count);
            }
        }
        Progress => {
            let progress = (view.time_ms / view.duration_ms.max(1.)).clamp(0., 1.) as f32;
            let label = Label::new(1.45 * u, WHITE)
                .weight(700)
                .tabular()
                .shadow(vec2(0., 0.1 * u), Color32::from_black_alpha(130));
            let y = rect.top() + 1.1 * u;
            for (x, align, text) in [
                (rect.left(), Align2::LEFT_CENTER, &text.elapsed.value),
                (rect.center().x, Align2::CENTER_CENTER, &text.percent.value),
                (rect.right(), Align2::RIGHT_CENTER, &text.left.value),
            ] {
                label.at(painter, Pos2::new(x, y), align, text);
            }
            let bar = Region::new(rect.with_min_y(rect.bottom() - 0.9 * u));
            Panel::new(white(43)).rounded(0.45 * u).progress(
                painter,
                bar,
                progress,
                Color32::from_rgb(247, 244, 255),
            );
        }

        Replay if view.replay => {
            Panel::new(alpha(BACKGROUND, 0.9))
                .rounded(0.6 * u)
                .slanted()
                .paint(painter, area);
            let label = Label::new(1.5 * u, PINK).weight(800);
            label.paint(painter, area, Align2::CENTER_CENTER, tr("play.watching"));
        }

        _ => {}
    }
}
fn timing_bars(p: &Painter, screen: Rect, view: &GameplaySnapshot<'_>, u: f32, opacity: f32) {
    let [great, good, limit] = view.windows;
    if limit <= 0. {
        return;
    }
    let half = 14. * u;
    let units = half / limit as f32;
    for sign in [-1., 1.] {
        let mid = screen.center() + vec2(sign * (screen.width() * 0.5 - 1.85 * u), 0.);
        for (ms, color) in [(limit, MEH), (good, GOOD), (great, GREAT)] {
            p.rect_filled(
                Rect::from_center_size(mid, vec2(0.3 * u, 2. * units * ms as f32)),
                0.15 * u,
                alpha(color, opacity),
            );
        }
        let mut total = 0.;
        let mut weight = 0.;
        for &(time, delta) in view.timing.iter().rev().take(50) {
            let a = (1. - (view.time_ms - time) / 5000.).clamp(0., 1.) as f32;
            let color = if delta.abs() <= great {
                GREAT
            } else if delta.abs() <= good {
                GOOD
            } else {
                MEH
            };
            let y = delta as f32 * units;
            total += a * y;
            weight += a;
            p.rect_filled(
                Rect::from_center_size(mid + vec2(0., y), vec2(2.1, 0.4) * u),
                0.2 * u,
                alpha(color, 0.95 * a * opacity),
            );
        }
        if weight > 0. {
            let tip = mid + vec2(-1.2 * u * sign, total / weight);
            let back = vec2(-0.6 * u * sign, 0.);
            let side = vec2(0., 0.55 * u);
            let mut mesh = egui::Mesh::default();
            for at in [tip, tip + back + side, tip + back - side] {
                mesh.colored_vertex(at, WHITE);
            }
            mesh.add_triangle(0, 1, 2);
            p.add(egui::Shape::mesh(mesh));
        }
    }
}
