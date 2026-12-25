//! What the 4.0 HUD says around the counters of the skin: the scores to pass,
//! the pp so far, the mods, and the break. Drawn under the cursor.
//! BreakOverlay and GameplayLeaderboard (ppy, MIT).
use super::{Painter, WHITE, alpha};
use crate::{
    chips::Chips,
    map_panel::grade_pill,
    song_select::modern::{
        graph::Graph,
        stats::{percent, thousands},
    },
};
use egui::{Align2, Color32, Context, Id, Mesh, Pos2, Rect, Shape, Stroke, pos2, vec2};
use ritsu_contracts::{
    GameplaySnapshot,
    profiles::grade,
    run::{Board, Live, Pace, Run},
};
use ritsu_framework::ui::{Grid, Label, Panel, Region, colors::*, motion};
use ritsu_lang::{fill, tr};
use std::sync::Arc;

pub(crate) const LABEL: Color32 = Color32::from_rgb(153, 221, 255);
pub(crate) const UP: Color32 = Color32::from_rgb(178, 255, 102);
const DOWN: Color32 = Color32::from_rgb(255, 154, 138);
const MINE: Color32 = Color32::from_rgb(232, 171, 77);
/// Rows of the board, with the one of this play.
const ROWS: usize = 8;

/// An empty part of the beatmap can be passed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skip {
    /// Of the time before the game goes on by itself.
    pub left: f32,
    pub shown: f32,
    /// Pressed once already.
    pub armed: bool,
    /// Lower, under what a break says.
    pub low: bool,
}
impl Skip {
    /// The button, across the whole window.
    pub fn area(screen: Rect, low: bool) -> Rect {
        let u = Grid::new(screen).unit;
        let top = screen.top() + screen.height() * if low { 0.78 } else { 0.63 };
        Rect::from_min_size(pos2(screen.left(), top), vec2(screen.width(), 14. * u))
    }
    fn paint(&self, p: &Painter, screen: Rect, u: f32, lit: bool) {
        let area = Self::area(screen, self.low);
        let mut p = egui::Painter::clone(p);
        p.multiply_opacity(self.shown);
        let dark = Color32::from_rgba_unmultiplied(11, 10, 18, 112);
        p.rect_filled(area, 0., dark);
        let button = Rect::from_center_size(area.center(), vec2(30. * u, area.height()));
        let rgb = Color32::from_rgb;
        let (top, foot) = match (self.armed, lit) {
            (true, _) => (rgb(255, 143, 194), rgb(255, 102, 171)),
            (_, true) => (rgb(255, 217, 102), rgb(235, 194, 71)),
            _ => (rgb(224, 184, 74), rgb(204, 166, 51)),
        };
        Panel::new(top)
            .gradient(ritsu_framework::ui::Gradient::vertical(top, foot))
            .slanted()
            .paint(&p, Region::new(button));
        let ink = rgb(36, 26, 2);
        let label = Label::new(3. * u, ink).weight(800);
        let name = tr("play.skip");
        let width = label.measure(p.ctx(), name).x;
        let left = button.center().x - (width + 7.6 * u) * 0.5;
        let y = button.center().y - 1.2 * u;
        label.at(&p, pos2(left, y), Align2::LEFT_CENTER, name);
        for i in 0..3 {
            let at = pos2(left + width + (2.6 + 1.9 * i as f32) * u, y);
            let points = [vec2(-0.5, -0.9), vec2(0.4, 0.), vec2(-0.5, 0.9)];
            let points = points.map(|v| at + v * u).to_vec();
            p.add(Shape::line(points, Stroke::new(0.42 * u, ink)));
        }
        let hint = if self.armed {
            tr("play.skip_again")
        } else {
            tr("play.skip_key")
        };
        let at = pos2(button.center().x, button.bottom() - 2.2 * u);
        let label = Label::new(1.4 * u, ink).weight(700);
        label.at(&p, at, Align2::CENTER_CENTER, hint);
        let bar = vec2(area.width() * self.left.clamp(0., 1.), 0.6 * u);
        let bar = Rect::from_center_size(area.center_bottom() - vec2(0., 0.3 * u), bar);
        Panel::new(rgb(204, 166, 51))
            .rounded(0.3 * u)
            .paint(&p, Region::new(bar));
    }
}

#[derive(Clone, Default)]
pub(crate) struct Extras {
    pub skip: Option<Skip>,
    /// The menu of a pause or of a failure covers the play.
    pub covered: bool,
    pub run: Arc<Run>,
    pub live: Live,
    /// The counters of a skin replace the pp.
    pub skinned: bool,
}

struct Row<'a> {
    name: &'a str,
    points: u64,
    accuracy: f64,
    combo: u32,
    /// Among the scores of the run, none for this play.
    index: Option<usize>,
}

/// Highest first. At the same score, the older one stays ahead.
fn ranked<'a>(run: &'a Run, view: &GameplaySnapshot<'_>) -> Vec<Row<'a>> {
    let mut rows: Vec<_> = run.song.scores.iter().enumerate().collect();
    rows.sort_by_key(|(_, s)| std::cmp::Reverse(s.points));
    rows.truncate(ROWS - 1);
    let mut rows: Vec<_> = rows
        .into_iter()
        .map(|(i, s)| Row {
            name: &s.player,
            points: s.points,
            accuracy: s.accuracy,
            combo: s.combo,
            index: Some(i),
        })
        .collect();
    let mine = rows.partition_point(|row| row.points >= view.stats.score);
    rows.insert(
        mine,
        Row {
            name: tr("play.you"),
            points: view.stats.score,
            accuracy: view.stats.accuracy().into(),
            combo: view.stats.combo,
            index: None,
        },
    );
    rows
}

/// Always the same colour for the same name.
pub(crate) fn hue(name: &str) -> Color32 {
    let sum = name
        .bytes()
        .fold(7u32, |a, c| a.wrapping_mul(31).wrapping_add(c.into()));
    let hue = (sum.wrapping_mul(137) % 360) as f32 / 360.;
    egui::ecolor::Hsva::new(hue, 0.55, 0.42, 1.).into()
}

pub(crate) fn signed(value: i64) -> (String, Color32) {
    let text = thousands(value.unsigned_abs());
    if value < 0 {
        (format!("−{text}"), DOWN)
    } else {
        (format!("+{text}"), UP)
    }
}

impl Extras {
    pub fn draw(&self, ctx: &Context, painter: &Painter, screen: Rect, view: &GameplaySnapshot) {
        let u = Grid::new(screen).unit;
        let look = view.settings.play;
        let rest = if self.covered {
            0.
        } else {
            view.break_progress
        };
        if !self.skinned && view.health < 0.2 && !view.failed {
            edges(painter, screen, (0.2 - view.health) / 0.2);
        }
        if look.board != Board::Hidden && !view.replay {
            let before = view.time_ms < view.first_hit_ms - 1000.;
            let open = Id::new("play-board");
            let open = motion::toggle(
                ctx,
                open,
                before || view.break_progress > 0. || self.covered,
                0.3,
            );
            self.board(ctx, painter, screen, u, view, open);
        }
        let mut right = screen.top() + 13.6 * u;
        if !self.skinned {
            if let Some(pp) = self.live.pp {
                self.pp(painter, screen, u, pp);
                right = screen.top() + 15.6 * u;
            }
            if let (Pace::Always, Some(ahead)) = (look.pace, self.live.ahead) {
                let (text, ink) = signed(ahead);
                let at = pos2(screen.left() + 35.2 * u, screen.top() + 14.4 * u);
                let shadow = (vec2(0., 0.2 * u), Color32::from_black_alpha(130));
                let label = Label::new(1.25 * u, LABEL).weight(700);
                label.at(painter, at, Align2::RIGHT_CENTER, tr("play.pace"));
                Label::new(2.2 * u, ink)
                    .bold()
                    .tabular()
                    .shadow(shadow.0, shadow.1)
                    .at(painter, at + vec2(0., 2. * u), Align2::RIGHT_CENTER, &text);
            }
        }
        // They leave once the play has begun, and come back in breaks.
        let since = ((view.first_hit_ms + 2600. - view.time_ms) / 650.).clamp(0., 1.) as f32;
        let shown = since.max(rest);
        let codes = view.config.codes();
        if shown > 0. && !codes.is_empty() && !self.skinned {
            let codes: Vec<String> = codes.into_iter().map(Into::into).collect();
            let chips = Chips::new(ctx, u, &codes, 40. * u, 8);
            let mut p = egui::Painter::clone(painter);
            p.multiply_opacity(shown);
            let left = screen.right() - 2.8 * u - chips.width(ctx);
            chips.paint(&p, left, right + u);
        }
        if rest > 0. {
            self.rest(painter, screen, u, view, rest);
        }
        if let Some(skip) = self.skip.filter(|s| s.shown > 0.) {
            let area = Skip::area(screen, skip.low);
            let lit = ctx.pointer_hover_pos().is_some_and(|at| area.contains(at));
            skip.paint(painter, screen, u, lit);
        }
    }

    fn pp(&self, p: &Painter, screen: Rect, u: f32, pp: f64) {
        let label = Label::new(3.6 * u, WHITE)
            .bold()
            .tabular()
            .shadow(vec2(0., 0.2 * u), Color32::from_black_alpha(130));
        let at = pos2(screen.right() - 2.8 * u, screen.top() + 12.7 * u);
        let text = format!("{pp:.0}");
        let number = label.at(p, at, Align2::RIGHT_CENTER, &text);
        let small = Label::new(1.25 * u, LABEL).weight(700);
        let at = pos2(number.left().min(number.right() - 1.8 * u), at.y - 2.4 * u);
        small.at(p, at, Align2::LEFT_CENTER, "PP");
    }

    #[allow(clippy::too_many_arguments)]
    fn board(
        &self,
        ctx: &Context,
        p: &Painter,
        screen: Rect,
        u: f32,
        view: &GameplaySnapshot,
        open: f32,
    ) {
        let rows = ranked(&self.run, view);
        if rows.len() < 2 {
            return;
        }
        let mine = rows.iter().position(|row| row.index.is_none()).unwrap();
        let next = view.settings.play.board == Board::Next;
        let first = if next { mine.saturating_sub(1) } else { 0 };
        let shown = if next { 2 } else { ROWS };
        // Never over the notes of a narrow window.
        let field = crate::game_field(screen, view.settings);
        let left = screen.left() + 5.1 * u;
        if field.left() - left < 10. * u && open < 1. {
            return;
        }
        let pitch = (4.62 + 0.2 * open) * u;
        for (rank, row) in rows.iter().enumerate().skip(first).take(shown) {
            let own = row.index.is_none();
            let place = Id::new(("play-board", row.index));
            let y = (rank - first) as f32;
            let y = motion::animate(ctx, place, y, y, 0.35, motion::out_quint);
            let width = if own {
                9.5 + 22.1 * open
            } else {
                8.4 + 21.3 * open
            };
            let area = Rect::from_min_size(
                pos2(left, screen.top() + 18. * u + y * pitch),
                vec2(width, 4.55) * u,
            );
            let face = if own {
                MINE
            } else {
                Color32::from_rgba_unmultiplied(28, 26, 37, 217)
            };
            Panel::new(face)
                .rounded(0.8 * u)
                .paint(p, Region::new(area));
            let ink = if own { INK } else { TEXT };
            let label = Label::new(1.45 * u, ink).weight(800).tabular();
            let at = pos2(area.left() + 2.3 * u, area.center().y);
            label.at(p, at, Align2::CENTER_CENTER, &format!("#{}", rank + 1));
            let badge = Rect::from_min_size(
                pos2(area.left() + 4.6 * u, area.top()),
                vec2(if own { 4.6 } else { 3.8 + 0.8 * open }, 4.55) * u,
            );
            Panel::new(if own { PINK } else { hue(row.name) })
                .rounded(0.8 * u)
                .paint(p, Region::new(badge));
            let letter = row.name.chars().next().unwrap_or('?').to_uppercase();
            let label = Label::new(2.1 * u, ink).weight(800);
            let letter = letter.to_string();
            label.at(p, badge.center(), Align2::CENTER_CENTER, &letter);
            if open < 0.4 {
                continue;
            }
            let mut p = egui::Painter::clone(p);
            p.multiply_opacity((open - 0.4) / 0.6);
            let p = p.with_clip_rect(area.intersect(p.clip_rect()));
            let x = badge.right() + 1.2 * u;
            let name = Rect::from_min_max(
                pos2(x, area.top() + 0.2 * u),
                pos2(area.right() - 0.6 * u, area.top() + 2.5 * u),
            );
            let label = Label::new(1.6 * u, ink).bold();
            label.paint(&p, Region::new(name), Align2::LEFT_CENTER, row.name);
            let soft = if own {
                INK
            } else {
                Color32::from_rgb(201, 197, 221)
            };
            let label = Label::new(1.35 * u, soft).weight(700).tabular();
            let y = area.top() + 3.3 * u;
            if next && !own {
                let more = thousands((row.points + 1).saturating_sub(view.stats.score));
                let text = fill("play.to_pass", &[("n", &more)]);
                label.at(&p, pos2(x, y), Align2::LEFT_CENTER, &text);
                continue;
            }
            let mut x = x;
            for text in [
                thousands(row.points),
                percent(row.accuracy),
                format!("{}x", row.combo),
            ] {
                x = label.at(&p, pos2(x, y), Align2::LEFT_CENTER, &text).right() + 1.1 * u;
            }
        }
    }

    fn rest(&self, p: &Painter, screen: Rect, u: f32, view: &GameplaySnapshot, shown: f32) {
        let breaks = self.run.breaks.iter();
        let now = breaks
            .copied()
            .find(|&(start, end)| start <= view.time_ms && view.time_ms <= end);
        let Some((start, end)) = now else { return };
        let look = view.settings.play;
        let c = screen.center();
        let mut p = egui::Painter::clone(p);
        p.multiply_opacity(shown);
        let p = &p;
        glow(
            p,
            pos2(c.x, screen.top() + 53. * u),
            vec2(44., 27.) * u,
            175,
        );
        let away = (1. - motion::out_quint(shown)) * 14. * u;
        for side in [-1., 1.] {
            let at = pos2(c.x + side * (47.9 * u + away), screen.top() + 52.5 * u);
            arrow(p, at, -side, u);
        }
        let rate = view.config.rate();
        let left = (end - view.time_ms) / rate;
        let count = ((left / 1000.).ceil().max(0.)).to_string();
        let number = Label::new(5. * u, WHITE).bold().tabular();
        number.at(
            p,
            pos2(c.x, screen.top() + 49.8 * u),
            Align2::CENTER_CENTER,
            &count,
        );
        let share = ((end - view.time_ms) / (end - start).max(1.)).clamp(0., 1.) as f32;
        let bar = Rect::from_center_size(
            pos2(c.x, screen.top() + 54. * u),
            vec2(36.6 * u * share, 0.95 * u),
        );
        Panel::new(WHITE)
            .rounded(0.48 * u)
            .paint(p, Region::new(bar));

        let soft = Label::new(1.6 * u, Color32::from_rgb(217, 212, 238)).weight(700);
        let at = pos2(c.x, screen.top() + 57.2 * u);
        soft.at(p, at, Align2::CENTER_CENTER, tr("play.progress"));
        let stats = view.stats;
        let accuracy = f64::from(stats.accuracy());
        let rank = grade(accuracy, stats.misses, false);
        let mut cells = vec![
            (tr("select.accuracy"), percent(accuracy), WHITE),
            (tr("play.grade"), rank.to_owned(), WHITE),
        ];
        if look.break_details {
            cells.push((tr("play.misses"), stats.misses.to_string(), WHITE));
        }
        if let Some(ahead) = self.live.ahead.filter(|_| look.pace != Pace::Never) {
            let (text, ink) = signed(ahead);
            cells.push((tr("play.pace"), text, ink));
        }
        facts(p, pos2(c.x, screen.top() + 59.6 * u), u, &cells, 1);
        let Some(insight) = &self.run.song.insight else {
            return;
        };
        if look.break_details {
            let area = Rect::from_min_size(
                pos2(c.x - 22. * u, screen.top() + 65. * u),
                vec2(44., 7.) * u,
            );
            let at = (view.time_ms / view.duration_ms.max(1.)) as f32;
            let seconds = view.duration_ms / 1000. / rate;
            progress_graph(p, area, u, insight, seconds, at, true);
        }
    }
}

/// Names over values, side by side around a point. `badge` is the place of the
/// grade among them.
pub(crate) fn facts(
    p: &egui::Painter,
    top: Pos2,
    u: f32,
    cells: &[(&str, String, Color32)],
    badge: usize,
) {
    let ctx = p.ctx();
    let name = Label::new(1.4 * u, GOLD).weight(700);
    let value = Label::new(2.4 * u, WHITE).bold().tabular();
    let width = |i: usize| {
        let (a, b, _) = &cells[i];
        let b = if i == badge {
            3.6 * u * 1.25
        } else {
            value.measure(ctx, b).x
        };
        name.measure(ctx, a).x.max(b)
    };
    let gap = 3.4 * u;
    let all: f32 = (0..cells.len()).map(width).sum::<f32>() + gap * (cells.len() - 1) as f32;
    let mut x = top.x - all * 0.5;
    for (i, (label, text, ink)) in cells.iter().enumerate() {
        let wide = width(i);
        let middle = x + wide * 0.5;
        name.at(p, pos2(middle, top.y), Align2::CENTER_CENTER, label);
        let at = pos2(middle, top.y + 2.7 * u);
        if i == badge {
            grade_pill(p, at - vec2(2.2 * u, 0.), 1.25 * u, text);
        } else {
            value.ink(*ink).at(p, at, Align2::CENTER_CENTER, text);
        }
        x += wide + gap;
    }
}

/// The difficulty over the beatmap, fainter where it is over, or after that.
pub(crate) fn progress_graph(
    p: &egui::Painter,
    area: Rect,
    u: f32,
    insight: &ritsu_contracts::song_select::Insight,
    seconds: f64,
    at: f32,
    over: bool,
) {
    let graph = Graph {
        insight,
        seconds,
        position: None,
        compared: false,
    };
    let x = area.left() + area.width() * at.clamp(0., 1.);
    let clip = p.clip_rect().intersect(area.expand(0.3 * u));
    let before = clip.with_max_x(x.min(clip.right()));
    let after = clip.with_min_x(x.max(clip.left()));
    let (faint, bright) = if over {
        (before, after)
    } else {
        (after, before)
    };
    let mut done = p.with_clip_rect(faint);
    done.multiply_opacity(0.45);
    graph.paint(&done, area, u);
    graph.paint(&p.with_clip_rect(bright), area, u);
    p.vline(x, area.y_range(), Stroke::new((0.3 * u).max(1.), PINK));
}

/// Dark in the middle, nothing at the edge of the ellipse.
fn glow(p: &egui::Painter, center: Pos2, radius: egui::Vec2, dark: u8) {
    const STEPS: u32 = 48;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, Color32::from_black_alpha(dark));
    let rings = [(0.35, 0.86), (0.6, 0.5), (0.8, 0.18), (1., 0.)];
    for (far, part) in rings {
        let ink = Color32::from_black_alpha((f32::from(dark) * part) as u8);
        for i in 0..STEPS {
            let (y, x) = (i as f32 / STEPS as f32 * std::f32::consts::TAU).sin_cos();
            mesh.colored_vertex(center + vec2(x * radius.x, y * radius.y) * far, ink);
        }
    }
    for i in 0..STEPS {
        let next = (i + 1) % STEPS;
        mesh.add_triangle(0, 1 + i, 1 + next);
        for ring in 0..rings.len() as u32 - 1 {
            let (a, b) = (1 + ring * STEPS, 1 + (ring + 1) * STEPS);
            mesh.add_triangle(a + i, b + i, b + next);
            mesh.add_triangle(a + i, b + next, a + next);
        }
    }
    p.add(Shape::mesh(mesh));
}

/// Points towards the middle. `side` is where it looks.
fn arrow(p: &egui::Painter, at: Pos2, side: f32, u: f32) {
    let points = [vec2(-1.7, -3.2), vec2(1.7, 0.), vec2(-1.7, 3.2)]
        .map(|v| at + vec2(v.x * side, v.y) * u)
        .to_vec();
    let blue = Color32::from_rgb(102, 204, 255);
    for (width, light) in [(4., 0.05), (3., 0.08), (2.2, 0.12)] {
        let pen = Stroke::new(width * u, alpha(blue, light));
        p.add(Shape::line(points.clone(), pen));
    }
    let pen = Stroke::new(1.3 * u, Color32::from_rgb(224, 219, 240));
    p.add(Shape::line(points, pen));
}

fn edges(p: &Painter, screen: Rect, strength: f32) {
    let red = |a: f32| alpha(Color32::from_rgb(237, 69, 69), a * strength.clamp(0., 1.));
    let width = screen.width() * 0.2;
    let mut mesh = Mesh::default();
    for (edge, inside) in [
        (screen.left(), screen.left() + width),
        (screen.right(), screen.right() - width),
    ] {
        let n = mesh.vertices.len() as u32;
        for (x, ink) in [(edge, red(0.9)), (inside, Color32::TRANSPARENT)] {
            mesh.colored_vertex(pos2(x, screen.top()), ink);
            mesh.colored_vertex(pos2(x, screen.bottom()), ink);
        }
        mesh.add_triangle(n, n + 1, n + 2);
        mesh.add_triangle(n + 1, n + 2, n + 3);
    }
    p.add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::super::preview::snapshot;
    use super::*;
    use ritsu_contracts::{
        Settings, Stats,
        song_select::{Insight, Score, Song},
    };

    fn run() -> Run {
        let score = |player: &str, points| Score {
            player: player.into(),
            points,
            accuracy: 95.,
            combo: 300,
            ..Default::default()
        };
        Run {
            song: Song {
                scores: vec![score("Low", 100), score("High", 900), score("Mid", 500)].into(),
                insight: Some(Arc::new(Insight {
                    curve: vec![0.3; 160],
                    plain_curve: vec![0.3; 160],
                    ..Default::default()
                })),
                ends: None,
            },
            breaks: vec![(1000., 9000.)],
            ..Default::default()
        }
    }

    /// Texts painted, at the end of the animations.
    fn texts(settings: &Settings, live: Live, score: u64, ms: f64, rest: f32) -> Vec<String> {
        let ctx = Context::default();
        let stats = Stats {
            score,
            misses: 3,
            ..Default::default()
        };
        let view = GameplaySnapshot {
            replay: false,
            health: 1.,
            break_progress: rest,
            duration_ms: 20_000.,
            ..snapshot(settings, &stats, &[], ms)
        };
        let extras = Extras {
            run: Arc::new(run()),
            live,
            skip: None,
            covered: false,
            skinned: false,
        };
        let mut all = vec![];
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1920., 1080.))),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                motion::set_reduced(ctx, true);
                let p = Painter::new(ctx.layer_painter(egui::LayerId::background()));
                extras.draw(ctx, &p, ctx.screen_rect(), &view);
            });
            all = ritsu_framework::ui::painted(&ctx);
        }
        all.into_iter().map(|t| t.text).collect()
    }

    #[test]
    fn my_play_climbs_among_the_scores() {
        let rank = |score| {
            let stats = Stats {
                score,
                ..Default::default()
            };
            let settings = Settings::default();
            let view = snapshot(&settings, &stats, &[], 0.);
            let run = run();
            let rows = ranked(&run, &view);
            assert_eq!(rows.len(), 4);
            rows.iter().position(|r| r.index.is_none()).unwrap()
        };
        assert_eq!([0, 100, 101, 500, 901].map(rank), [3, 3, 2, 2, 0]);
    }

    #[test]
    fn the_board_folds_while_playing_and_can_show_only_the_next_one() {
        let mut settings = Settings::default();
        let playing = texts(&settings, Live::default(), 200, 9500., 0.);
        assert!(playing.contains(&"#4".into()) && !playing.contains(&"High".into()));
        let rest = texts(&settings, Live::default(), 200, 5000., 1.);
        assert!(rest.contains(&"High".into()) && rest.contains(&"900".into()));
        settings.play.board = Board::Next;
        let next = texts(&settings, Live::default(), 200, 5000., 1.);
        assert!(next.contains(&"Mid".into()) && !next.contains(&"High".into()));
        assert!(next.contains(&"301 more to pass".into()), "{next:?}");
        settings.play.board = Board::Hidden;
        let none = texts(&settings, Live::default(), 200, 5000., 1.);
        assert!(!none.contains(&"Mid".into()));
    }

    #[test]
    fn a_break_counts_down_and_compares_only_what_is_known() {
        let mut settings = Settings::default();
        let live = Live {
            pp: Some(46.4),
            ahead: Some(-1234),
        };
        let all = texts(&settings, live, 200, 5000., 1.);
        for text in ["4", "46", "Misses", "3", "−1,234", "Current progress"] {
            assert!(all.contains(&text.into()), "{text} {all:?}");
        }
        // Out of a break, the comparison waits.
        let playing = texts(&settings, live, 200, 9500., 0.);
        assert!(!playing.contains(&"−1,234".into()));
        let unknown = texts(&settings, Live::default(), 200, 5000., 1.);
        assert!(!unknown.contains(&"Against your best".into()));
        assert!(!unknown.contains(&"PP".into()));
        settings.play.break_details = false;
        settings.play.pace = Pace::Always;
        assert!(!texts(&settings, live, 200, 5000., 1.).contains(&"Misses".into()));
        assert!(texts(&settings, live, 200, 9500., 0.).contains(&"−1,234".into()));
    }
}
