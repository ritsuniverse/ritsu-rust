//! Adapted from Ritsu's V2ResultsPanel and V2ResultsFooter.
//! Copyright (c) ppy Pty Ltd <contact@ppy.sh>. MIT licence.
use crate::{
    controls::{self, FooterModule, Icon, plate},
    scene::LibraryHeading,
    theme::*,
};
use egui::{Align2, Context, Painter, Pos2, Rect, Stroke, Ui, vec2};
use ritsu_contracts::{Action, View};

pub(super) fn show(
    ctx: &Context,
    view: &View<'_>,
    action: &mut Action,
    heading: &mut LibraryHeading,
) {
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            let bounds = ui.max_rect();
            backdrop(ui.painter(), bounds);
            heading.draw_cover(ui, bounds, 0.);
            let p = ui.painter();
            p.rect_filled(bounds, 0., BACKGROUND.gamma_multiply(0.58));
            let height = (68. * controls::scale(ui)).min(bounds.height() * 0.2);
            let footer = bounds.with_min_y(bounds.bottom() - height);
            let area = bounds.with_max_y(footer.top());
            let stacked = area.width() < area.height() * 1.15;
            let size = if stacked {
                vec2(716., 982.)
            } else {
                vec2(1200., 636.)
            };
            let s = (area.width() / size.x)
                .min(area.height() / size.y)
                .max(0.01);
            let top = area.center().y - size.y * s * 0.5;
            let origin = egui::pos2(area.left(), top + 18. * s);
            score(p, origin, s, view);
            let center = if stacked {
                egui::pos2(area.center().x, top + 782. * s)
            } else {
                egui::pos2(area.right() - 268. * s, area.center().y)
            };
            accuracy(p, center, if stacked { 0.79 * s } else { s }, view);
            if let Some(error) = view.error {
                let strip = area.with_min_y(area.bottom() - 30. * s);
                p.rect_filled(strip, 0., BACKGROUND);
                text(
                    p,
                    strip.center(),
                    Align2::CENTER_CENTER,
                    error,
                    16. * s,
                    RED,
                );
            }
            actions(ui, footer, view, action);
        });
}

fn score(p: &Painter, origin: Pos2, s: f32, view: &View<'_>) {
    let at = |x, y| origin + vec2(x, y) * s;
    let rect = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h) * s);
    plate(p, rect(-80., 0., 780., 158.), RAISED, SURFACE);
    plate(p, rect(-120., 162., 791., 420.), SURFACE, BACKGROUND);
    let label = |x, y, value: &str, size, color| {
        text(p, at(x, y), Align2::LEFT_CENTER, value, size * s, color)
    };
    let mods = match view.mods {
        2 => "Easy",
        16 => "Hard Rock",
        _ => "No mods",
    };
    let title = if view.failed {
        "Failed"
    } else if view.replay {
        "Replay results"
    } else {
        "Results"
    };
    label(32., 24., title, 19., if view.failed { RED } else { PINK });
    text(
        p,
        at(643., 24.),
        Align2::RIGHT_CENTER,
        format!("osu!standard   ·   {mods}"),
        17. * s,
        TEXT,
    );
    if let Some(map) = view.maps.get(view.selected) {
        let header = p.with_clip_rect(rect(32., 39., 607., 114.));
        for (y, line, size, colour) in [
            (61., map.title.as_str(), 34., TEXT),
            (95., map.artist.as_str(), 20., SECONDARY),
            (
                131.,
                &format!("{}   ·   mapped by {}", map.version, map.creator),
                20.,
                CYAN,
            ),
        ] {
            text(
                &header,
                at(32., y),
                Align2::LEFT_CENTER,
                line,
                size * s,
                colour,
            );
        }
    }

    let stats = view.stats;
    label(32., 193., "TOTAL SCORE", 16., SECONDARY);
    label(32., 242., &format!("{:08}", stats.score), 68., TEXT);
    label(32., 307., "MAX COMBO", 16., SECONDARY);
    label(32., 342., &format!("{}×", stats.max_combo), 32., TEXT);
    if stats.possible > 0 {
        for (x, name, value) in [
            (
                202.,
                "TICKS",
                format!(
                    "{}/{}",
                    stats.tick_hits,
                    stats.tick_hits + stats.tick_misses
                ),
            ),
            (
                346.,
                "TAILS",
                format!(
                    "{}/{}",
                    stats.tail_hits,
                    stats.tail_hits + stats.tail_misses
                ),
            ),
            (490., "BONUS", format!("+{}", stats.bonus)),
        ] {
            label(x, 307., name, 16., SECONDARY);
            label(x, 342., &value, 21., TEXT);
        }
    }
    for (i, (name, count, tint)) in [
        ("300", stats.n300, CYAN),
        ("100", stats.n100, LIME),
        ("50", stats.n50, BLUE),
        ("Miss", stats.misses, RED),
    ]
    .into_iter()
    .enumerate()
    {
        let x = 32. + 140. * i as f32;
        plate(p, rect(x, 375., 127., 3.), tint, tint);
        if i > 0 {
            sheared(p, rect(x - 21., 389., 12., 54.), CONTROL, 9. * s);
        }
        label(x, 398., name, 18., tint);
        label(x, 431., &format!("{count}×"), 30., TEXT);
    }
    timing(p, rect(32., 470., 541., 86.), s, view);
}

fn accuracy(p: &Painter, center: Pos2, s: f32, view: &View<'_>) {
    let value = view.stats.accuracy();
    let radius = 192. * s;
    p.circle_filled(center, radius, BACKGROUND.gamma_multiply(0.90));
    p.circle_stroke(center, radius, Stroke::new(13. * s, CONTROL));
    arc(p, center, radius, value / 100., Stroke::new(13. * s, CYAN));
    p.circle_stroke(center, radius - 15. * s, Stroke::new(s, CONTROL));
    text(
        p,
        center - vec2(0., 49.) * s,
        Align2::CENTER_CENTER,
        "ACCURACY",
        20. * s,
        CYAN,
    );
    text(
        p,
        center + vec2(0., 14.) * s,
        Align2::CENTER_CENTER,
        format!("{value:.2}%"),
        61. * s,
        TEXT,
    );
    if view.mods != 0 {
        text(
            p,
            center + vec2(0., 79.) * s,
            Align2::CENTER_CENTER,
            "Practice · unsaved",
            18. * s,
            SECONDARY,
        );
    }
}

// Keep drawing cost bounded even for long, dense maps. The middle bin is on time.
const BINS: usize = 61;
fn histogram(events: &[(f64, f64)], window: f64) -> ([usize; BINS], f64) {
    let mut bins = [0; BINS];
    let mut sum = 0.;
    let mid = (BINS / 2) as f64;
    for &(_, delta) in events {
        let index = ((delta / window).clamp(-1., 1.) * mid + mid).round() as usize;
        bins[index] += 1;
        sum += delta;
    }
    (bins, sum / events.len().max(1) as f64)
}

fn timing(p: &Painter, area: Rect, s: f32, view: &View<'_>) {
    let [great, good, window] = view.windows;
    text(
        p,
        area.left_top(),
        Align2::LEFT_TOP,
        "HIT TIMING",
        16. * s,
        SECONDARY,
    );
    if view.timing.is_empty() || window <= 0. {
        text(
            p,
            area.center(),
            Align2::CENTER_CENTER,
            "No timed hits",
            18. * s,
            SECONDARY,
        );
        return;
    }
    let (bins, mean) = histogram(view.timing, window);
    text(
        p,
        area.right_top(),
        Align2::RIGHT_TOP,
        format!("Mean   {mean:+.1} ms"),
        17. * s,
        TEXT,
    );
    let step = area.width() / BINS as f32;
    let height = 37. * s / bins.iter().max().copied().unwrap_or(1) as f32;
    let axis = area.bottom() - 22. * s;
    for (i, n) in bins.into_iter().enumerate() {
        let delta = (i as f64 / (BINS / 2) as f64 - 1.).abs() * window;
        let tint = if delta <= great {
            CYAN
        } else if delta <= good {
            LIME
        } else {
            BLUE
        };
        let x = area.left() + i as f32 * step;
        let bar = Rect::from_min_max(
            egui::pos2(x, axis - height * n as f32),
            egui::pos2(x + step * 0.85, axis + 2. * s),
        );
        p.rect_filled(bar, 0., if n == 0 { CONTROL } else { tint });
    }
    for (pt, align, label) in [
        (
            area.left_bottom(),
            Align2::LEFT_BOTTOM,
            format!("Early  −{window:.0} ms"),
        ),
        (area.center_bottom(), Align2::CENTER_BOTTOM, "0".to_owned()),
        (
            area.right_bottom(),
            Align2::RIGHT_BOTTOM,
            format!("+{window:.0} ms  Late"),
        ),
    ] {
        text(p, pt, align, label, 15. * s, SECONDARY);
    }
}

fn actions(ui: &Ui, area: Rect, view: &View<'_>, action: &mut Action) {
    ui.painter().rect_filled(area, 0., BACKGROUND);
    let s = controls::scale(ui);
    let replay = view.can_replay && !view.failed && view.mods == 0;
    let unit = (area.width() / if replay { 3.4 } else { 2. }).min(140. * s);
    let module = |x, width, kind, label, key, color| {
        let bounds = Rect::from_min_size(area.min + vec2(x, 0.), vec2(width, area.height()));
        FooterModule {
            kind,
            label,
            key,
            color,
            active: false,
            enabled: true,
        }
        .show(ui, bounds)
    };
    if module(0., unit, Icon::Back, "Back", "Esc", PINK) {
        *action = Action::Back;
    }
    if replay
        && module(
            unit,
            unit * 1.4,
            Icon::Eye(true),
            if view.replay {
                "Watch again"
            } else {
                "Watch replay"
            },
            "",
            BLUE,
        )
    {
        *action = Action::Replay;
    }
    if module(area.width() - unit, unit, Icon::Reset, "Retry", "", LIME) {
        *action = Action::Retry;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timing_covers_the_entire_attempt_and_both_window_edges() {
        let (bins, mean) = histogram(
            &[(0., -100.), (10000., 0.), (20000., 100.), (22000., 20.)],
            100.,
        );
        assert_eq!((bins[0], bins[BINS / 2], bins[BINS - 1]), (1, 1, 1));
        assert_eq!(bins.iter().sum::<usize>(), 4);
        assert_eq!(mean, 5.);
    }
}
