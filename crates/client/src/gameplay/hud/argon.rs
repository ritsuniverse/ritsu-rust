// ArgonSkin and Screens/Play/HUD/ArgonCounterTextComponent (ppy Pty Ltd, MIT).
use super::*;
pub(super) struct Layout {
    pub(super) scale: f32,
    pub(super) score: Region,
    pub(super) accuracy: Region,
    pub(super) combo: Region,
    pub(super) judgments: Region,
    pub(super) progress: Region,
    pub(super) replay: Region,
}

impl Layout {
    pub(super) fn new(screen: Rect, field: Rect) -> Self {
        // Keep both rows within the 10% margin around the standard playfield.
        let s = (screen.width() / 900.).min(screen.height() / 800.);
        let root = Region::new(screen);
        let [top, _, bottom] = root.column(0., [Px(76. * s), Fr(1.), Px(76. * s)]);
        let [score, replay, accuracy] = top.row(space(2) * s, [Px(268. * s), Fr(1.), Px(198. * s)]);
        let [combo, middle, judgments] =
            bottom.row(space(3) * s, [Px(208. * s), Fr(1.), Px(208. * s)]);
        let progress = middle.anchor(
            Align2::CENTER_CENTER,
            vec2((field.width() * 0.86).min(middle.rect.width()), 28. * s),
        );
        Self {
            scale: s,
            score,
            accuracy,
            combo,
            judgments,
            progress,
            replay,
        }
    }
}

fn wedge(p: &Painter, area: Region, right: bool, scale: f32) {
    // Bleed the outer slanted edge past the viewport. Only the inner edge is visible.
    let direction = if right { 1. } else { -1. };
    let mut plate = area.rect.shrink2(vec2(0., 4. * scale));
    if right {
        plate.max.x += 32. * scale;
    } else {
        plate.min.x -= 32. * scale;
    }
    let draw = |offset: f32, color| {
        Panel::new(color).sheared(28. * scale).paint(
            p,
            Region::new(plate.translate(vec2(-direction * offset, offset) * scale)),
        );
    };
    draw(4., alpha(BLUE, 0.28));
    draw(0., alpha(BACKGROUND, 0.90));
}

fn counter(painter: &Painter, area: Region, label: &str, value: &str, size: f32, color: Color32) {
    let [caption, digits] = area.column(0., [Px(area.rect.height() * 0.28), Fr(1.)]);
    let align = if label == "COMBO" {
        Align2::LEFT_CENTER
    } else {
        Align2::RIGHT_CENTER
    };
    Text::new(caption.rect.height() * 0.76, BLUE)
        .shadow()
        .paint(painter, caption, align, label);
    let fitted = size
        .min(digits.rect.height() * 0.82)
        .min(digits.rect.width() / (value.len() as f32 * 0.63));
    let font = Text::new(fitted, color).mono().shadow();
    // The Argon score has dim, fixed-width placeholders behind the significant digits.
    if label == "SCORE" {
        let significant = value.trim_start_matches('0');
        let shown = if significant.is_empty() {
            "0"
        } else {
            significant
        };
        Text::new(fitted, alpha(WHITE, 0.23))
            .mono()
            .paint(painter, digits, align, value);
        font.paint(painter, digits, align, shown);
    } else {
        font.paint(painter, digits, align, value);
    }
}

impl Layout {
    pub(super) fn region(&self, kind: HudKind, screen: Rect) -> Rect {
        match kind {
            Score => self.score.rect,
            Health => Rect::from_min_size(
                self.score.rect.min + vec2(16., 8.) * self.scale,
                vec2(212., 5.) * self.scale,
            ),
            Accuracy => self.accuracy.rect,
            Combo => self.combo.rect,
            Judgments => self.judgments.rect,
            Progress => self.progress.rect,
            Replay => self.replay.rect,
            Timing => {
                Rect::from_center_size(screen.center(), vec2(screen.width(), 200. * self.scale))
            }
            _ => Rect::NOTHING,
        }
    }
}

pub(super) fn draw(
    painter: &Painter,
    view: &GameplaySnapshot<'_>,
    kind: HudKind,
    area: Region,
    s: f32,
    opacity: f32,
) {
    let stats = view.stats;
    match kind {
        Timing => timing_bars(painter, area.rect, view, s, opacity),
        Health => {
            let health = view.health.clamp(0., 1.);
            Panel::new(CONTROL).rounded(3. * s).progress(
                painter,
                area,
                health,
                if health < 0.2 { RED } else { PINK },
            );
        }
        Score => {
            wedge(painter, area, false, s);
            let score = Region::new(Rect::from_min_max(
                area.rect.min + vec2(16., 15.) * s,
                area.rect.max - vec2(40., 6.) * s,
            ));
            counter(
                painter,
                score,
                "SCORE",
                &format!("{:08}", stats.score),
                32. * s,
                WHITE,
            );
        }
        Accuracy => {
            wedge(painter, area, true, s);
            let accuracy = Region::new(Rect::from_min_max(
                area.rect.min + vec2(36., 10.) * s,
                area.rect.max - vec2(16., 8.) * s,
            ));
            counter(
                painter,
                accuracy,
                "ACCURACY",
                &format!("{:.2}%", stats.accuracy()),
                31. * s,
                WHITE,
            );
        }
        Combo => {
            let broken = stats.combo == 0
                && view
                    .hits
                    .last()
                    .is_some_and(|hit| hit.1 == 0 && view.time_ms - hit.2 < 500.);
            wedge(painter, area, false, s);
            let combo = Region::new(Rect::from_min_max(
                area.rect.min + vec2(16., 8.) * s,
                area.rect.max - vec2(36., 8.) * s,
            ));
            counter(
                painter,
                combo,
                "COMBO",
                &format!("{}x", stats.combo),
                35. * s,
                if broken { RED } else { WHITE },
            );
        }
        Judgments => {
            let cells = area.pad_xy(8. * s, 16. * s).row(2. * s, [Fr(1.); 4]);
            for (cell, (label, count, color)) in cells.into_iter().zip([
                ("300", stats.n300, CYAN),
                ("100", stats.n100, LIME),
                ("50", stats.n50, BLUE),
                ("MISS", stats.misses, RED),
            ]) {
                Panel::new(alpha(BACKGROUND, 0.85))
                    .rounded(4. * s)
                    .paint(painter, cell);
                let [caption, digits] = cell.column(0., [Px(18. * s), Fr(1.)]);
                Text::new(11. * s, color).paint(painter, caption, Align2::CENTER_CENTER, label);
                let count = count.to_string();
                let size = (17. * s).min(digits.rect.width() / (count.len() as f32 * 0.65));
                Text::new(size, WHITE)
                    .mono()
                    .paint(painter, digits, Align2::CENTER_CENTER, count);
            }
        }
        Progress => {
            let progress = (view.time_ms / view.duration_ms.max(1.)).clamp(0., 1.) as f32;
            let [elapsed, track, total] =
                area.row(space(2) * s, [Px(58. * s), Fr(1.), Px(58. * s)]);
            let clock = Text::new(14. * s, WHITE).mono().shadow();
            clock.paint(
                painter,
                elapsed,
                Align2::RIGHT_CENTER,
                duration(view.time_ms),
            );
            clock.paint(
                painter,
                total,
                Align2::LEFT_CENTER,
                duration(view.duration_ms),
            );
            let bar = track.anchor(Align2::CENTER_CENTER, vec2(track.rect.width(), 5. * s));
            Panel::new(CONTROL)
                .rounded(3. * s)
                .progress(painter, bar, progress, WHITE);
            painter.circle_filled(
                bar.rect.left_center() + vec2(bar.rect.width() * progress, 0.),
                4. * s,
                alpha(PINK, opacity),
            );
        }

        Replay if view.replay => {
            let badge = area.anchor(Align2::CENTER_CENTER, vec2(152., 28.) * s);
            Panel::new(alpha(BACKGROUND, 0.9))
                .sheared(6. * s)
                .paint(painter, badge);
            Text::new(13. * s, PINK).paint(
                painter,
                badge,
                Align2::CENTER_CENTER,
                "WATCHING REPLAY",
            );
        }

        _ => {}
    }
}
fn timing_bars(p: &Painter, screen: Rect, view: &GameplaySnapshot<'_>, scale: f32, opacity: f32) {
    let [great, good, limit] = view.windows;
    if limit <= 0. {
        return;
    }
    let half = 100. * scale;
    let units = half / limit as f32;
    for sign in [-1., 1.] {
        let mid = screen.center() + vec2(sign * (screen.width() * 0.5 - 12. * scale), 0.);
        for (ms, color) in [(limit, BLUE), (good, LIME), (great, CYAN)] {
            p.rect_filled(
                Rect::from_center_size(mid, vec2(2.5 * scale, 2. * units * ms as f32)),
                1.,
                alpha(color, 0.82),
            );
        }
        p.circle_filled(mid, 3.8 * scale, alpha(WHITE, opacity));
        let mut total = 0.;
        let mut weight = 0.;
        for &(time, delta) in view.timing.iter().rev().take(50) {
            let a = (1. - (view.time_ms - time) / 2000.).clamp(0., 1.) as f32;
            let color = if delta.abs() <= great {
                CYAN
            } else if delta.abs() <= good {
                LIME
            } else {
                BLUE
            };
            let y = delta as f32 * units;
            total += a * y;
            weight += a;
            p.rect_filled(
                Rect::from_center_size(mid + vec2(0., y), vec2(14., 4.) * scale),
                1.,
                alpha(color, a),
            );
        }
        if weight > 0. {
            let tip = mid + vec2(-10. * scale * sign, total / weight);
            chevron(p, tip, vec2(sign, 0.), 6. * scale, WHITE);
        }
    }
}
