//! Difficulty over time. The frame and the scale never move: only the curves do.
use super::{
    draw::{SOFT, white},
    stats::{step, time},
};
use egui::{Align2, Color32, Mesh, Painter, Rect, Shape, Stroke, pos2};
use ritsu_contracts::song_select::Insight;
use ritsu_framework::ui::{Label, colors::GOLD};

/// Part of the height that the hardest moment takes without mods.
const TOP: f32 = 0.64;

pub(crate) struct Graph<'a> {
    pub insight: &'a Insight,
    /// Of the played beatmap, in seconds.
    pub seconds: f64,
    /// Where the song is now, from 0 to 1.
    pub position: Option<f64>,
    /// Shows what the mods changed.
    pub compared: bool,
}

/// The area between two curves with the same points.
fn between(p: &Painter, area: Rect, low: &[f32], high: &[f32], fill: Color32) {
    let count = low.len().min(high.len());
    if count < 2 {
        return;
    }
    let mut mesh = Mesh::default();
    for i in 0..count {
        let x = x(area, i, count);
        for value in [low[i], high[i]] {
            mesh.colored_vertex(pos2(x, y(area, value)), fill);
        }
        if i > 0 {
            let n = 2 * i as u32;
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n - 1, n, n + 1);
        }
    }
    p.add(Shape::mesh(mesh));
}

fn x(area: Rect, i: usize, count: usize) -> f32 {
    area.left() + area.width() * i as f32 / (count - 1) as f32
}
fn y(area: Rect, value: f32) -> f32 {
    area.bottom() - area.height() * (value * TOP).clamp(0., 1.)
}
fn points(area: Rect, curve: &[f32]) -> Vec<egui::Pos2> {
    let point = |(i, value): (usize, &f32)| pos2(x(area, i, curve.len()), y(area, *value));
    curve.iter().enumerate().map(point).collect()
}

impl Graph<'_> {
    pub fn paint(&self, p: &Painter, area: Rect, u: f32) {
        let p = &p.with_clip_rect(p.clip_rect().intersect(area.expand(0.2 * u)));
        let step = step(self.seconds);
        for i in 1..=7 {
            let at = step * f64::from(i);
            if at >= self.seconds {
                break;
            }
            let x = area.left() + area.width() * (at / self.seconds) as f32;
            let thin = Stroke::new((0.1 * u).max(1.), white(28));
            p.vline(x, area.y_range(), thin);
            // The last one would be cut by the edge.
            if x + 3.4 * u < area.right() {
                let at = pos2(x + 0.4 * u, area.bottom() - 0.8 * u);
                let label = Label::new(1.2 * u, SOFT).tabular();
                label.at(
                    p,
                    at,
                    Align2::LEFT_CENTER,
                    &time(step * 1000. * f64::from(i)),
                );
            }
        }
        let (now, plain) = (&self.insight.curve, &self.insight.plain_curve);
        if now.len() < 2 {
            return;
        }
        let ground = vec![0.; now.len()];
        between(p, area, &ground, now, GOLD.gamma_multiply(0.22));
        let changed = now.iter().zip(plain).any(|(a, b)| (a - b).abs() > 0.005);
        if self.compared && changed {
            let sum = |curve: &[f32]| curve.iter().sum::<f32>();
            let fill = if sum(now) >= sum(plain) {
                Color32::from_rgba_unmultiplied(255, 102, 102, 77)
            } else {
                Color32::from_rgba_unmultiplied(178, 255, 102, 64)
            };
            between(p, area, plain, now, fill);
            let dash = 0.4 * u;
            let pen = Stroke::new((0.15 * u).max(1.), white(140));
            p.extend(Shape::dashed_line(&points(area, plain), pen, dash, dash));
        }
        let pen = Stroke::new((0.22 * u).max(1.2), GOLD);
        p.add(Shape::line(points(area, now), pen));
        if let Some(at) = self.position.filter(|at| (0.0..=1.0).contains(at)) {
            let x = area.left() + area.width() * at as f32;
            let pen = Stroke::new((0.15 * u).max(1.), white(176));
            p.vline(x, area.y_range(), pen);
        }
    }
}
