//! What goes with the counters: the scores to pass, the pp, the mods, the keys
//! and the numbers that the player asks for.
use super::{super::extras::LABEL, argon::*, *};
use crate::{
    chips::Chips,
    map_panel::grade_pill,
    song_select::modern::{draw::white, stats::percent},
};
use ritsu_framework::ui::Label;

const SOFT: Color32 = Color32::from_rgb(201, 197, 221);
/// The keys of a classic layout, while they are held.
const HELD: Color32 = Color32::from_rgb(255, 222, 89);

/// Names over values, on the right side of `rect`.
fn value(p: &Painter, rect: Rect, u: f32, name: &str, text: &str) {
    title(p, rect, u, name);
    let at = Pos2::new(rect.right(), rect.top() + 2.8 * u);
    big(2.3, u, WHITE).at(p, at, Align2::RIGHT_CENTER, text);
}
fn title(p: &Painter, rect: Rect, u: f32, name: &str) {
    let at = rect.right_top() + vec2(0., 0.75 * u);
    small(u).at(p, at, Align2::RIGHT_CENTER, name);
}

pub(super) fn draw(frame: &Frame<'_>, kind: HudKind, rect: Rect, u: f32) {
    let (p, view) = (frame.painter, frame.view);
    let extras = frame.extras;
    let insight = extras.and_then(|e| e.run.song.insight.as_deref());
    match kind {
        Board => {
            if let Some(extras) = extras {
                extras.board(p, rect, frame.screen, u, view, frame.editing);
            }
        }
        Mods => {
            // They leave once the play has begun, and come back in breaks.
            let since = ((view.first_hit_ms + 2600. - view.time_ms) / 650.).clamp(0., 1.) as f32;
            let shown = if frame.editing {
                1.
            } else {
                since.max(view.break_progress)
            };
            let codes = view.config.codes();
            if shown <= 0. || codes.is_empty() {
                return;
            }
            let codes: Vec<String> = codes.into_iter().map(Into::into).collect();
            let chips = Chips::new(p.ctx(), u, &codes, 40. * u, 8);
            let mut p = egui::Painter::clone(p);
            p.multiply_opacity(shown);
            let left = rect.right() - chips.width(p.ctx());
            chips.paint(&p, left, rect.center().y);
        }
        Pp => {
            let pp = extras.and_then(|e| e.live.pp).unwrap_or(0.);
            let text = format!("{pp:.0}");
            match frame.layout {
                Hud::Centred => {
                    let label = big(2.5, u, Color32::from_rgb(205, 238, 255));
                    let text = format!("{text} pp");
                    label.paint(p, Region::new(rect), Align2::CENTER_CENTER, &text);
                }
                layout => {
                    let size = match layout {
                        Hud::Lazer => 3.6,
                        Hud::Focus => 3.,
                        _ => 2.8,
                    };
                    let at = rect.right_bottom() - vec2(0., 0.5 * size * u);
                    let number = big(size, u, WHITE).at(p, at, Align2::RIGHT_CENTER, &text);
                    let least = rect.right() - 1.8 * u;
                    let at = Pos2::new(number.left().min(least), rect.top() + 0.75 * u);
                    small(u).at(p, at, Align2::LEFT_CENTER, "PP");
                }
            }
        }
        Pace => {
            let ahead = extras.and_then(|e| e.live.ahead).unwrap_or(0);
            let (text, ink) = extras::signed(ahead);
            let label = big(2.2, u, ink);
            if frame.layout == Hud::Lazer {
                title(p, rect, u, tr("play.pace"));
                let at = Pos2::new(rect.right(), rect.top() + 2.8 * u);
                label.at(p, at, Align2::RIGHT_CENTER, &text);
            } else {
                let at = rect.left_top() + vec2(0., 0.75 * u);
                small(u).at(p, at, Align2::LEFT_CENTER, tr("play.pace"));
                let at = Pos2::new(rect.left(), rect.top() + 2.8 * u);
                label.at(p, at, Align2::LEFT_CENTER, &text);
            }
        }
        Rank => {
            title(p, rect, u, tr("play.grade"));
            let stats = view.stats;
            let grade = grade(stats.accuracy(), stats.misses, view.failed);
            let at = Pos2::new(rect.right() - 3.6 * 1.15 * u, rect.top() + 2.7 * u);
            grade_pill(p, at, 1.15 * u, grade);
        }
        UnstableRate => {
            let rate = view.config.rate();
            let timing = ritsu_contracts::profiles::Timing::from_hits(view.timing, rate);
            let text = timing.map_or("—".into(), |t| format!("{:.0}", t.ur));
            value(p, rect, u, tr("results.unstable"), &text);
        }
        Stars => {
            let stars = extras.and_then(|e| e.live.stars).unwrap_or(0.);
            value(p, rect, u, tr("part.hud.stars"), &format!("★ {stars:.2}"));
        }
        Bpm => {
            let bpm = insight.map_or(0., |i| i.now.bpm);
            value(p, rect, u, "BPM", &format!("{bpm:.0}"));
        }
        Clicks => {
            let since = view.time_ms - 1000. * view.config.rate();
            let hits = view.timing.iter().rev();
            let n = hits.take_while(|(at, _)| *at > since).count();
            value(p, rect, u, tr("part.hud.clicks"), &n.to_string());
        }
        PpTable => {
            title(p, rect, u, tr("part.hud.pp_table"));
            let table = insight.and_then(|i| i.pp).unwrap_or_default();
            for (i, (accuracy, pp)) in [95., 98., 99., 100.].into_iter().zip(table).enumerate() {
                let y = rect.top() + (2.5 + 1.85 * i as f32) * u;
                let at = Pos2::new(rect.right(), y);
                let label = big(1.7, u, WHITE);
                label.at(p, at, Align2::RIGHT_CENTER, &format!("{pp:.0}"));
                let at = Pos2::new(rect.right() - 5. * u, y);
                let name = percent(accuracy).replace(".00", "");
                label.ink(SOFT).at(p, at, Align2::RIGHT_CENTER, &name);
            }
        }
        Judgments => {
            let red = Color32::from_rgb(255, 128, 128);
            for (i, (name, count, ink)) in [
                ("300", 0, GREAT),
                ("100", 1, GOOD),
                ("50", 2, MEH),
                (tr("results.miss"), 3, red),
            ]
            .into_iter()
            .enumerate()
            {
                let y = rect.top() + (1.2 + 2.45 * i as f32) * u;
                let text = &frame.text.judgments[count].value;
                let at = Pos2::new(rect.right(), y);
                big(1.9, u, WHITE).at(p, at, Align2::RIGHT_CENTER, text);
                let at = Pos2::new(rect.right() - 6. * u, y);
                let label = Label::new(1.4 * u, ink).weight(700);
                label.at(p, at, Align2::RIGHT_CENTER, name);
            }
        }
        Keys => keys(frame, rect, u, frame.layout == Hud::Stable),
        _ => {}
    }
}

/// One after the other, or in a column of squares.
pub(super) fn keys(frame: &Frame<'_>, rect: Rect, u: f32, column: bool) {
    let p = frame.painter;
    for (i, name) in ["K1", "K2", "M1", "M2"].into_iter().enumerate() {
        let on = frame.view.keys & (1 << i) != 0;
        let count = frame.animation.presses[i];
        if column {
            let top = rect.top() + 5.2 * u * i as f32;
            let cell = Rect::from_min_size(Pos2::new(rect.left(), top), Vec2::splat(4.8 * u));
            let cell = if on {
                cell.scale_from_center(0.9)
            } else {
                cell
            };
            let (face, ink) = if on {
                (HELD, Color32::from_rgb(42, 32, 0))
            } else {
                (Color32::from_rgba_unmultiplied(11, 10, 18, 176), WHITE)
            };
            p.rect_filled(cell, 0.6 * u, alpha(face, frame.opacity));
            let text = if count > 0 { &count.to_string() } else { name };
            let label = Label::new(1.8 * u, ink).bold().tabular();
            label.at(p, cell.center(), Align2::CENTER_CENTER, text);
            continue;
        }
        let down = if on { 0.5 * u } else { 0. };
        let at = rect.left_top() + vec2(7.2 * u * i as f32, down);
        let line = Rect::from_min_size(at, vec2(6.4, 0.4) * u);
        let ink = if on { WHITE } else { LABEL };
        p.rect_filled(line, 0., alpha(ink, frame.opacity));
        let name_label = Label::new(1.25 * u, white(240)).weight(700);
        name_label.at(p, at + vec2(0., 1.6 * u), Align2::LEFT_CENTER, name);
        let label = big(2., u, WHITE);
        let at = at + vec2(0., 3.5 * u);
        label.at(p, at, Align2::LEFT_CENTER, &count.to_string());
    }
}

/// A part of a disk, from the top.
pub(super) fn pie(p: &Painter, center: Pos2, radius: f32, part: f32, ink: Color32) {
    let segments = (part * 48.).ceil() as u32;
    if segments == 0 {
        return;
    }
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(center, ink);
    for i in 0..=segments {
        let angle = TAU * part * i as f32 / segments as f32;
        let side = vec2(angle.sin(), -angle.cos());
        mesh.colored_vertex(center + side * radius, ink);
        if i > 0 {
            mesh.add_triangle(0, i, i + 1);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}
