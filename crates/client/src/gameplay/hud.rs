// ArgonSkin and Screens/Play/HUD/ArgonCounterTextComponent (ppy Pty Ltd, MIT).
use super::*;
use ritsu_framework::ui::{
    Panel, Region, Text,
    Track::{Fr, Px},
    space,
};

struct Layout {
    scale: f32,
    score: Region,
    accuracy: Region,
    combo: Region,
    judgments: Region,
    progress: Region,
    replay: Region,
}

impl Layout {
    fn new(screen: Rect, field: Rect) -> Self {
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

#[derive(Default)]
pub(super) struct LegacyAnimation {
    last: Option<f64>,
    hp: f32,
    start: f64,
    from: f64,
    target: u64,
}

impl LegacyAnimation {
    fn sample(&mut self, now: f64, score: u64, hp: f32) -> (u64, f32) {
        let dt = self.last.replace(now).map_or(200., |prev| now - prev);
        // LegacyHealthDisplay uses OutQuint over a 200 ms window.
        self.hp += (hp - self.hp) * (1. - (1. - (dt as f32 / 200.).clamp(0., 1.)).powi(5));
        let t = ((now - self.start) / 1000.).clamp(0., 1.);
        let shown = self.from + (self.target as f64 - self.from) * (1. - (1. - t).powi(2));
        if score != self.target {
            self.start = now;
            self.from = shown;
            self.target = score;
        }
        (shown.round() as u64, self.hp)
    }
}

pub(super) fn hud(
    painter: &Painter,
    skin: &Skin,
    screen: Rect,
    field: Rect,
    view: &View<'_>,
    animation: &mut LegacyAnimation,
) {
    if !screen.is_positive() {
        return;
    }
    if skin.active {
        legacy_hud(painter, skin, screen, view, animation);
        return;
    }
    let layout = Layout::new(screen, field);
    let s = layout.scale;
    let stats = view.stats;
    timing_bars(painter, screen, view, s);
    wedge(painter, layout.score, false, s);
    wedge(painter, layout.accuracy, true, s);
    let score = Region::new(Rect::from_min_max(
        layout.score.rect.min + vec2(16., 8.) * s,
        layout.score.rect.max - vec2(40., 6.) * s,
    ));
    let health = view.health.clamp(0., 1.);
    let bar = score.anchor(Align2::LEFT_TOP, vec2(score.rect.width(), 5. * s));
    Panel::new(CONTROL).rounded(3. * s).progress(
        painter,
        bar,
        health,
        if health < 0.2 { RED } else { PINK },
    );
    let [_, score] = score.column(2. * s, [Px(bar.rect.height()), Fr(1.)]);
    counter(
        painter,
        score,
        "SCORE",
        &format!("{:08}", stats.score),
        32. * s,
        WHITE,
    );
    let accuracy = Region::new(Rect::from_min_max(
        layout.accuracy.rect.min + vec2(36., 10.) * s,
        layout.accuracy.rect.max - vec2(16., 8.) * s,
    ));
    counter(
        painter,
        accuracy,
        "ACCURACY",
        &format!("{:.2}%", stats.accuracy()),
        31. * s,
        WHITE,
    );

    let broken = stats.combo == 0
        && view
            .hits
            .last()
            .is_some_and(|hit| hit.1 == 0 && view.time_ms - hit.2 < 500.);
    wedge(painter, layout.combo, false, s);
    let combo = Region::new(Rect::from_min_max(
        layout.combo.rect.min + vec2(16., 8.) * s,
        layout.combo.rect.max - vec2(36., 8.) * s,
    ));
    counter(
        painter,
        combo,
        "COMBO",
        &format!("{}x", stats.combo),
        35. * s,
        if broken { RED } else { WHITE },
    );

    let cells = layout
        .judgments
        .pad_xy(8. * s, 16. * s)
        .row(2. * s, [Fr(1.); 4]);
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
    if let Some(map) = view.maps.get(view.selected) {
        let progress = (view.time_ms / map.duration_ms.max(1.)).clamp(0., 1.) as f32;
        let [elapsed, track, total] = layout
            .progress
            .row(space(2) * s, [Px(58. * s), Fr(1.), Px(58. * s)]);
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
            duration(map.duration_ms),
        );
        let bar = track.anchor(Align2::CENTER_CENTER, vec2(track.rect.width(), 5. * s));
        Panel::new(CONTROL)
            .rounded(3. * s)
            .progress(painter, bar, progress, WHITE);
        painter.circle_filled(
            bar.rect.left_center() + vec2(bar.rect.width() * progress, 0.),
            4. * s,
            PINK,
        );
    }
    if view.replay {
        let badge = layout
            .replay
            .anchor(Align2::CENTER_CENTER, vec2(152., 28.) * s);
        Panel::new(alpha(BACKGROUND, 0.9))
            .sheared(6. * s)
            .paint(painter, badge);
        Text::new(13. * s, PINK).paint(painter, badge, Align2::CENTER_CENTER, "WATCHING REPLAY");
    }
}

// LegacySkin.cs, LegacySongProgress and LegacyBarHitErrorMeter (ppy Pty Ltd, MIT).
// Skin assets are already density-corrected at load time. Never fit a scorebar
// to the playfield or to the opaque portion of a full-screen overlay.
fn legacy_scale(screen: Rect) -> f32 {
    (screen.width() / 1024.).min(screen.height() / 768.)
}

fn legacy_hud(
    p: &Painter,
    skin: &Skin,
    screen: Rect,
    view: &View<'_>,
    animation: &mut LegacyAnimation,
) {
    let s = legacy_scale(screen);
    let stats = view.stats;
    let number = |value: String, anchor: Pos2, align: Align2, scale: f32, combo: bool| {
        let (prefix, overlap) = if combo {
            (&skin.combo_prefix, skin.combo_overlap)
        } else {
            (&skin.score_prefix, skin.score_overlap)
        };
        skin.draw_number_bounds(
            p,
            &value,
            prefix,
            overlap,
            anchor,
            scale * s,
            1.,
            align,
            !combo,
        )
        .unwrap_or_else(|| {
            p.text(
                anchor,
                align,
                value,
                egui::FontId::monospace(31. * scale * s),
                WHITE,
            )
        })
    };
    let (shown, hp) = animation.sample(view.time_ms, stats.score, view.health.clamp(0., 1.));
    let score = number(
        shown.to_string(),
        screen.right_top() - vec2(10. * 0.96 * s, 0.),
        Align2::RIGHT_TOP,
        0.96,
        false,
    );
    let accuracy = number(
        format!("{:.2}%", stats.accuracy()),
        Pos2::new(
            screen.right() - 17. * 0.576 * s,
            score.bottom() + 9. * 0.576 * s,
        ),
        Align2::RIGHT_TOP,
        0.576,
        false,
    );
    number(
        format!("{}x", stats.combo),
        screen.left_bottom() + vec2(10., -10.) * 1.28 * s,
        Align2::LEFT_BOTTOM,
        1.28,
        true,
    );
    let progress = || {
        let Some(map) = view.maps.get(view.selected) else {
            return;
        };
        let center = Pos2::new(
            screen.right() - accuracy.width() - (18. + 16.5) * s,
            accuracy.center().y,
        );
        legacy_progress(
            p,
            center,
            s,
            song_fraction(view.time_ms, view.first_hit_ms, map.duration_ms),
        );
    };
    if !view.settings.progress_above_skin {
        progress();
    }
    legacy_timing(p, screen, view, s);
    if view.replay {
        Text::new(14. * s, WHITE).shadow().paint(
            p,
            Region::new(screen).pad(28. * s),
            Align2::CENTER_BOTTOM,
            "WATCHING REPLAY",
        );
    }
    // C# places health artwork in front of counters. Some skins cover the
    // progress circle, so players can explicitly keep that element on top.
    legacy_health_bar(p, skin, screen.min, s, hp, view.time_ms);
    if view.settings.progress_above_skin {
        progress();
    }
}

// Negative progress counts down counter-clockwise during the lead-in.
fn song_fraction(time: f64, first: f64, end: f64) -> f32 {
    if time < first && first > 0. {
        (time / first - 1.).clamp(-1., 0.) as f32
    } else if end > first {
        ((time - first) / (end - first)).clamp(0., 1.) as f32
    } else {
        0.
    }
}

fn legacy_progress(p: &Painter, center: Pos2, s: f32, fraction: f32) {
    let color = if fraction < 0. {
        Color32::from_rgba_unmultiplied(199, 255, 47, 153)
    } else {
        alpha(WHITE, 0.6)
    };
    let segments = (fraction.abs() * 48.).ceil() as usize;
    if segments > 0 {
        // A triangle fan also covers sectors larger than a semicircle.
        let mut mesh = egui::Mesh::default();
        mesh.colored_vertex(center, color);
        for i in 0..=segments {
            let angle = TAU * fraction * i as f32 / segments as f32;
            mesh.colored_vertex(
                center + vec2(angle.sin(), -angle.cos()) * (16.5 * 0.92 * s),
                color,
            );
            if i > 0 {
                mesh.add_triangle(0, i as u32, i as u32 + 1);
            }
        }
        p.add(egui::Shape::mesh(mesh));
    }
    p.circle_stroke(center, 15.5 * s, Stroke::new(2. * s, WHITE));
    p.circle_filled(center, 2. * s, WHITE);
}

fn legacy_timing(p: &Painter, screen: Rect, view: &View<'_>, s: f32) {
    let [great, good, limit] = view.windows;
    if limit <= 0. {
        return;
    }
    let unit = 1.6 * s;
    let center = screen.center_bottom() - vec2(0., 6. * unit);
    let rect = |width, height| Rect::from_center_size(center, vec2(width, height) * unit);
    p.rect_filled(rect(limit as f32, 12.), 0, Color32::from_black_alpha(153));
    let meh = Color32::from_rgb(255, 204, 0);
    let ok = Color32::from_rgb(128, 178, 0);
    let great_colour = Color32::from_rgb(102, 204, 255);
    for (ms, color) in [(limit, meh), (good, ok), (great, great_colour)] {
        p.rect_filled(rect(ms as f32, 3.), 0, color);
    }
    p.rect_filled(rect(1.5, 12.), 0, WHITE);
    let mut mean = 0.;
    for &(time, delta) in view.timing.iter().rev().take(50).rev() {
        let x = delta.clamp(-limit, limit) as f32 * unit * 0.5;
        mean = mean * 0.8 + x * 0.2;
        let opacity = (1. - (view.time_ms - time) / 10000.).clamp(0., 1.) as f32;
        let color = if delta.abs() <= great {
            great_colour
        } else if delta.abs() <= good {
            ok
        } else {
            meh
        };
        p.rect_filled(
            Rect::from_center_size(center + vec2(x, 0.), vec2(3. * s, 12. * unit)),
            0,
            alpha(color, opacity * 0.4),
        );
    }
    let tip = center + vec2(mean, -6. * unit);
    p.add(egui::Shape::convex_polygon(
        vec![tip, tip + vec2(-5.1, -4.8) * s, tip + vec2(5.1, -4.8) * s],
        WHITE,
        Stroke::NONE,
    ));
}

fn legacy_fill_origin(origin: Pos2, scale: f32, new_style: bool) -> Pos2 {
    let offset = if new_style {
        vec2(7.5, 7.8)
    } else {
        vec2(3., 10.)
    };
    origin + offset * (1.6 * scale)
}

fn legacy_health_bar(
    painter: &Painter,
    skin: &Skin,
    origin: Pos2,
    scale: f32,
    health: f32,
    time: f64,
) {
    let fill_name = skin.frame("scorebar-colour", time, "-");
    let background = skin.draw_rotated(painter, "scorebar-bg", origin, scale, WHITE, 0., false);
    let Some(fill_size) = skin.sprite_size(&fill_name) else {
        if !background {
            let bar = Region::new(Rect::from_min_size(
                origin + vec2(12., 12.) * scale,
                vec2(320., 8.) * scale,
            ));
            Panel::new(CONTROL).rounded(4. * scale).progress(
                painter,
                bar,
                health,
                if health < 0.2 { RED } else { WHITE },
            );
        }
        return;
    };
    let new_style = skin.has("scorebar-marker");
    let fill_origin = legacy_fill_origin(origin, scale, new_style);
    let tint = if !new_style || health >= 0.5 {
        WHITE
    } else if health < 0.2 {
        Color32::from_rgb(((1. - health * 5.) * 255.) as u8, 0, 0)
    } else {
        Color32::from_gray((health * 510.) as u8)
    };

    let fill_rect = Rect::from_min_size(fill_origin, fill_size * scale);
    let clipped = Rect::from_min_max(
        fill_origin,
        fill_origin + vec2(fill_rect.width() * health, fill_rect.height()),
    );
    skin.draw_rotated(
        &painter.with_clip_rect(clipped.intersect(painter.clip_rect())),
        &fill_name,
        fill_origin,
        scale,
        tint,
        0.0,
        false,
    );
    let marker = if new_style {
        "scorebar-marker"
    } else if health < 0.2 && skin.has("scorebar-kidanger2") {
        "scorebar-kidanger2"
    } else if health < 0.5 && skin.has("scorebar-kidanger") {
        "scorebar-kidanger"
    } else {
        "scorebar-ki"
    };
    skin.draw(
        painter,
        marker,
        fill_origin
            + vec2(
                fill_rect.width() * health,
                if new_style {
                    fill_rect.height() * 0.5
                } else {
                    0.
                },
            ),
        scale,
        tint,
    );
}

fn timing_bars(p: &Painter, screen: Rect, view: &View<'_>, scale: f32) {
    let [great, good, limit] = view.windows;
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
        p.circle_filled(mid, 3.8 * scale, WHITE);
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counters_use_map_time_and_finish_at_target() {
        let mut state = LegacyAnimation::default();
        assert_eq!(state.sample(0., 0, 1.), (0, 1.));
        assert_eq!(state.sample(100., 500, 0.5).0, 0);
        let half = state.sample(600., 500, 0.5);
        assert_eq!(half, (375, 0.5));
        assert_eq!(state.sample(600., 500, 0.5), half);
        assert_eq!(state.sample(1100., 500, 0.5), (500, 0.5));
    }

    #[test]
    fn legacy_whitecat_uses_logical_resolution() {
        assert!(!ritsu_contracts::Settings::default().progress_above_skin);
        for s in [1., 1.5, 2.] {
            let screen = Rect::from_min_size(Pos2::new(12., 15.), vec2(1366., 768.) * s);
            let scale = legacy_scale(screen);
            assert_eq!(vec2(2730., 160.) / 2. * scale, vec2(1365., 80.) * s);
            let origin = legacy_fill_origin(screen.min, scale, false);
            assert_eq!(origin, screen.min + vec2(4.8, 16.) * s);
            let marker = legacy_fill_origin(screen.min, scale, true);
            assert!((marker - screen.min - vec2(12., 12.48) * s).length() < 0.001);
        }
    }

    #[test]
    fn legacy_progress_changes_direction_at_first_note() {
        assert_eq!(song_fraction(0., 3000., 7000.), -1.);
        assert_eq!(song_fraction(1500., 3000., 7000.), -0.5);
        assert_eq!(song_fraction(3000., 3000., 7000.), 0.);
        assert_eq!(song_fraction(5000., 3000., 7000.), 0.5);
        assert_eq!(song_fraction(8000., 3000., 7000.), 1.);
        assert_eq!(song_fraction(3000., 3000., 3000.), 0.);
    }

    #[test]
    fn hud_keeps_the_playfield_clear() {
        for size in [
            vec2(320., 568.),
            vec2(640., 480.),
            vec2(1280., 720.),
            vec2(3440., 1440.),
        ] {
            let screen = Rect::from_min_size(Pos2::new(17., 29.), size);
            let field = field(screen);
            let hud = Layout::new(screen, field);
            for area in [
                hud.score,
                hud.replay,
                hud.accuracy,
                hud.combo,
                hud.progress,
                hud.judgments,
            ] {
                assert!(screen.expand(0.01).contains_rect(area.rect));
                assert!(!field.intersects(area.rect));
            }
            assert!(hud.progress.rect.width() > 150. * hud.scale);
            assert!(hud.combo.rect.right() < hud.progress.rect.left());
            assert!(hud.progress.rect.right() < hud.judgments.rect.left());
        }
    }
}
