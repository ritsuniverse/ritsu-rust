//! What is known around a play, and what a break says of it. The HUD places
//! the rest. Drawn under the cursor.
//! BreakOverlay and GameplayLeaderboard (ppy, MIT).
mod overtake;
use super::{Painter, WHITE, alpha};
use crate::song_select::modern::draw::line;
use crate::{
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
use ritsu_lang::tr;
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

/// The play waits for the cursor, or for the end of a countdown.
#[derive(Clone, Copy)]
pub(crate) struct Back {
    /// Where it was, on the playfield.
    pub at: [f32; 2],
    pub elapsed: f32,
}

#[derive(Clone, Default)]
pub(crate) struct Extras {
    pub skip: Option<Skip>,
    /// The menu of a pause or of a failure covers the play.
    pub covered: bool,
    pub run: Arc<Run>,
    pub live: Live,
    /// The place to take back after a pause.
    pub back: Option<Back>,
}

struct Row<'a> {
    name: &'a str,
    profile: &'a str,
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
            profile: &s.profile,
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
            name: &run.player,
            profile: &run.profile,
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
    /// The play has not begun, it rests, or a menu covers it.
    pub fn calm(&self, view: &GameplaySnapshot) -> bool {
        view.time_ms < view.first_hit_ms - 1000. || view.break_progress > 0. || self.covered
    }
    pub fn draw(&self, ctx: &Context, painter: &Painter, screen: Rect, view: &GameplaySnapshot) {
        let u = Grid::new(screen).unit;
        let rest = if self.covered {
            0.
        } else {
            view.break_progress
        };
        if rest > 0. {
            self.rest(painter, screen, u, view, rest);
        }
        if let Some(skip) = self.skip.filter(|s| s.shown > 0.) {
            let area = Skip::area(screen, skip.low);
            let lit = ctx.pointer_hover_pos().is_some_and(|at| area.contains(at));
            skip.paint(painter, screen, u, lit);
        }
    }

    /// The scores to pass, from the top left of `area`.
    pub fn board(
        &self,
        p: &Painter,
        area: Rect,
        screen: Rect,
        u: f32,
        view: &GameplaySnapshot,
        editing: bool,
    ) {
        let ctx = p.ctx();
        // Open, it never covers the notes of a narrow window.
        let field = crate::game_field(screen, view.settings);
        let room = field.left() >= area.left() + 31.6 * u || area.left() > field.center().x;
        let full = view.settings.play.board == Board::Full && room;
        let open = editing || full || self.calm(view);
        let open = motion::toggle(ctx, Id::new("play-board"), open, 0.3);
        let rows = ranked(&self.run, view);
        if rows.len() < 2 {
            return;
        }
        let left = area.left();
        if left < field.center().x && field.left() - left < 10. * u && open < 1. {
            return;
        }
        let pitch = (4.62 + 0.2 * open) * u;
        let mine = rows.iter().position(|row| row.index.is_none()).unwrap();
        let style = view.settings.play.overtake;
        let slide = overtake::frame(ctx, &self.run, view, mine, editing || self.covered);
        // Keep the active card on top, including halfway through a multi-row pass.
        for rank in (0..rows.len()).filter(|&i| i != mine).chain([mine]) {
            let row = &rows[rank];
            let own = rank == mine;
            let y = slide.row(rank, mine);
            let width = 8.4 + 21.3 * open;
            let area =
                Rect::from_min_size(pos2(left, area.top() + y * pitch), vec2(width, 4.55) * u);
            let area = if own {
                slide.lift(p, area, u, style, left < field.center().x)
            } else {
                area
            };
            let face = if own {
                slide.color(style)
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
                vec2(3.8 + 0.8 * open, 4.55) * u,
            );
            crate::faces::paint(p, badge, 0.8 * u, row.profile, row.name);
            if open < 0.4 {
                continue;
            }
            let mut p = egui::Painter::clone(p);
            p.multiply_opacity((open - 0.4) / 0.6);
            let p = p.with_clip_rect(area.intersect(p.clip_rect()));
            let x = badge.right() + 1.2 * u;
            let limit = area.right() - 0.6 * u;
            let y = area.top() + 1.4 * u;
            let label = Label::new(1.6 * u, ink).bold();
            let points = thousands(row.points);
            // Who plays is known: the score takes the place of the name.
            let first = if own { points.as_str() } else { row.name };
            line(&p, pos2(x, y), limit, label.tabular(), first);
            let soft = if own {
                INK
            } else {
                Color32::from_rgb(201, 197, 221)
            };
            let label = Label::new(1.35 * u, soft).weight(700).tabular();
            let y = area.top() + 3.3 * u;
            let mut x = x;
            let rest = [
                points.clone(),
                percent(row.accuracy),
                format!("{}x", row.combo),
            ];
            for text in &rest[usize::from(own)..] {
                x = label.at(&p, pos2(x, y), Align2::LEFT_CENTER, text).right() + 1.1 * u;
            }
        }
    }

    fn rest(&self, p: &Painter, screen: Rect, u: f32, view: &GameplaySnapshot, shown: f32) {
        let breaks = self.run.breaks.iter();
        let now = breaks
            .copied()
            .find(|&(start, end)| start <= view.time_ms && view.time_ms <= end);
        let Some((start, end)) = now else { return };
        let rate = view.config.rate();
        let end = break_card_end(start, end, rate);
        let left = (end - view.time_ms) / rate;
        if left <= 0. {
            return;
        }
        let shown = shown.min((left / 350.).clamp(0., 1.) as f32);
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

pub(crate) fn edges(screen: Rect, strength: f32) -> Shape {
    Shape::mesh(warning_mesh(screen, strength))
}

// Keep 1.5 real seconds clear. Skip cards lasting less than one second.
fn break_card_end(start: f64, end: f64, rate: f64) -> f64 {
    let finish = end - 1500. * rate;
    if finish - start < 1000. * rate {
        start
    } else {
        finish
    }
}

fn warning_width(width: f32, height: f32) -> f32 {
    (width * 0.065).min(height * 0.11)
}

fn warning_mesh(screen: Rect, strength: f32) -> Mesh {
    let red = |a: f32| alpha(Color32::from_rgb(237, 69, 69), a * strength.clamp(0., 1.));
    let width = warning_width(screen.width(), screen.height());
    let mut mesh = Mesh::default();
    for (edge, inside) in [
        (screen.left(), screen.left() + width),
        (screen.right(), screen.right() - width),
    ] {
        let n = mesh.vertices.len() as u32;
        for (t, ink) in [
            (0., red(0.68)),
            (0.32, red(0.23)),
            (1., Color32::TRANSPARENT),
        ] {
            let x = edge + (inside - edge) * t;
            mesh.colored_vertex(pos2(x, screen.top()), ink);
            mesh.colored_vertex(pos2(x, screen.bottom()), ink);
        }
        for i in [n, n + 2] {
            mesh.add_triangle(i, i + 1, i + 2);
            mesh.add_triangle(i + 1, i + 2, i + 3);
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::super::preview::snapshot;
    use super::*;
    use ritsu_contracts::{
        Settings, Stats,
        song_select::{Insight, Score, Song},
    };

    #[test]
    fn break_margin_uses_real_seconds_at_each_rate() {
        for rate in [0.75, 1., 1.5] {
            assert_eq!((9000. - break_card_end(1000., 9000., rate)) / rate, 1500.);
            assert_eq!(break_card_end(1000., 1000. + 2000. * rate, rate), 1000.);
        }
    }

    #[test]
    fn warning_triangles_never_cover_the_playfield_center() {
        for width in [800., 1920., 3440.] {
            let screen = Rect::from_min_size(pos2(72., 30.), vec2(width, 1080.));
            let mesh = warning_mesh(screen, 1.);
            assert_eq!(mesh.indices.len(), 24);
            for triangle in mesh.indices.as_chunks::<3>().0 {
                let x = |i: &u32| mesh.vertices[*i as usize].pos.x;
                assert!(
                    triangle
                        .iter()
                        .all(|i| x(i) <= screen.left() + width * 0.066)
                        || triangle
                            .iter()
                            .all(|i| x(i) >= screen.right() - width * 0.066)
                );
            }
        }
    }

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
            back: None,
            covered: false,
        };
        let mut all = vec![];
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1920., 1080.))),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                motion::set_reduced(ctx, true);
                let game = super::super::Gameplay {
                    extras: Some(extras.clone()),
                    ..Default::default()
                };
                game.draw_view(ctx, &mut Default::default(), ctx.screen_rect(), &view);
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
    fn the_board_is_compact_full_or_hidden() {
        let mut settings = Settings::default();
        // The counter at the top also says the score.
        settings.play.board = Board::Hidden;
        let none = texts(&settings, Live::default(), 200, 5000., 1.);
        assert!(!none.contains(&"Mid".into()));
        settings.play.board = Settings::default().play.board;
        let playing = texts(&settings, Live::default(), 200, 9500., 0.);
        assert!(playing.contains(&"#4".into()) && !playing.contains(&"High".into()));
        // Closed, my row says no more than the others.
        let mine = |all: &[String]| all.iter().filter(|text| *text == "200").count();
        assert_eq!(mine(&playing), mine(&none));
        assert!(!playing.contains(&"900".into()) && !playing.contains(&"You".into()));
        let rest = texts(&settings, Live::default(), 200, 5000., 1.);
        assert!(rest.contains(&"High".into()) && rest.contains(&"900".into()));
        assert!(mine(&rest) > mine(&none) && !rest.contains(&"You".into()));
        settings.play.board = Board::Full;
        let full = texts(&settings, Live::default(), 200, 9500., 0.);
        assert!(full.contains(&"High".into()) && full.contains(&"900".into()));
    }

    #[test]
    fn a_break_counts_down_and_compares_only_what_is_known() {
        let mut settings = Settings::default();
        let live = Live {
            pp: Some(46.4),
            stars: None,
            ahead: Some(-1234),
        };
        let all = texts(&settings, live, 200, 5000., 1.);
        for text in ["3", "46", "Misses", "3", "−1,234", "Current progress"] {
            assert!(all.contains(&text.into()), "{text} {all:?}");
        }
        let almost = texts(&settings, live, 200, 7200., 1.);
        assert!(almost.contains(&"1".into()));
        let clear = texts(&settings, live, 200, 7500., 1.);
        assert!(!clear.contains(&"Current progress".into()));
        assert!(!clear.contains(&"−1,234".into()));
        // Out of a break, the comparison waits.
        let playing = texts(&settings, live, 200, 9500., 0.);
        assert!(!playing.contains(&"−1,234".into()));
        assert!(playing.contains(&"46".into()));
        let unknown = texts(&settings, Live::default(), 200, 5000., 1.);
        assert!(!unknown.contains(&"Against your best".into()));
        assert!(!unknown.contains(&"PP".into()));
        settings.play.break_details = false;
        settings.play.pace = Pace::Always;
        assert!(!texts(&settings, live, 200, 5000., 1.).contains(&"Misses".into()));
        assert!(texts(&settings, live, 200, 9500., 0.).contains(&"−1,234".into()));
    }
}
