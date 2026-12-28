// LegacySkin.cs, LegacySongProgress and LegacyBarHitErrorMeter (ppy Pty Ltd, MIT).
use super::*;
use crate::skin::{NumberSlot, PreparedNumber};
use std::sync::Arc;

enum Digits {
    Sprites(Arc<PreparedNumber>),
    Text(Arc<egui::Galley>),
}
pub(super) struct Number {
    digits: Digits,
    scale: f32,
}
impl Number {
    pub(super) fn measure(frame: &Frame<'_>, kind: HudKind, scale: f32) -> Self {
        let (slot, value) = match kind {
            Score => (NumberSlot::Score, &frame.text.legacy_score.value),
            Accuracy => (NumberSlot::Accuracy, &frame.text.accuracy.value),
            Combo => (NumberSlot::Combo, &frame.text.combo.value),
            _ => unreachable!(),
        };
        Self::prepare(frame, slot, value, scale)
    }

    // Reserve the initial counter footprint even when the displayed values shrink.
    // Separate cache slots avoid evicting the live labels on every frame.
    pub(super) fn reference(frame: &Frame<'_>, s: f32) -> [Vec2; 2] {
        [
            Self::prepare(frame, NumberSlot::InitialScore, "0", 0.96 * s).size(),
            Self::prepare(frame, NumberSlot::FullAccuracy, "100.00%", 0.576 * s).size(),
        ]
    }

    fn prepare(frame: &Frame<'_>, slot: NumberSlot, value: &str, scale: f32) -> Self {
        let skin = frame.skin;
        let (prefix, overlap) = if matches!(slot, NumberSlot::Combo) {
            (&skin.combo_prefix, skin.combo_overlap)
        } else {
            (&skin.score_prefix, skin.score_overlap)
        };
        let digits = match skin.cached_number(slot, value, prefix, overlap) {
            Some(sprites) => Digits::Sprites(sprites),
            None => Digits::Text(frame.painter.layout_no_wrap(
                value.to_owned(),
                egui::FontId::monospace(31. * scale),
                WHITE,
            )),
        };
        Self { digits, scale }
    }
    pub(super) fn size(&self) -> Vec2 {
        match &self.digits {
            Digits::Sprites(sprites) => sprites.size() * self.scale,
            Digits::Text(text) => text.size(),
        }
    }
    pub(super) fn draw(&self, frame: &Frame<'_>, origin: Pos2) {
        match &self.digits {
            Digits::Sprites(sprites) => {
                sprites.draw(
                    frame.painter,
                    origin,
                    self.scale,
                    frame.opacity,
                    Align2::LEFT_TOP,
                );
            }
            Digits::Text(text) => frame.painter.galley(origin, text.clone(), WHITE),
        }
    }
}

// Measure independently of paint order. The progress circle depends on both
// counters even when the scorebar hides it or a numeric sprite is unavailable.
pub(super) fn bounds(
    screen: Rect,
    s: f32,
    score: Vec2,
    accuracy: Vec2,
    combo: Vec2,
    [initial, full]: [Vec2; 2],
) -> [Rect; 4] {
    let score = Align2::RIGHT_TOP.anchor_size(screen.right_top() - vec2(10. * 0.96 * s, 0.), score);
    let accuracy = Align2::RIGHT_TOP.anchor_size(
        Pos2::new(
            screen.right() - 17. * 0.576 * s,
            score.bottom() + 9. * 0.576 * s,
        ),
        accuracy,
    );
    let combo =
        Align2::LEFT_BOTTOM.anchor_size(screen.left_bottom() + vec2(10., -10.) * 1.28 * s, combo);
    let progress = Rect::from_center_size(
        Pos2::new(
            screen.right() - full.x - (18. + 16.5) * s,
            screen.top() + initial.y + 9. * 0.576 * s + full.y * 0.5,
        ),
        Vec2::splat(33. * s),
    );
    [score, accuracy, combo, progress]
}

pub(super) fn draw(frame: &Frame<'_>, kind: HudKind, rect: Rect, s: f32) {
    let p = frame.painter;
    let view = frame.view;
    match kind {
        Health => legacy_health_bar(
            p,
            frame.skin,
            rect.min,
            s,
            frame.animation.hp,
            view.time_ms,
            frame.opacity,
        ),
        Progress => legacy_progress(
            p,
            rect.center(),
            s,
            song_fraction(view.time_ms, view.first_hit_ms, view.duration_ms),
            frame.opacity,
        ),
        Timing => legacy_timing(p, rect, view, s),
        Replay if view.replay => Text::new(14. * s, WHITE).shadow().paint(
            p,
            Region::new(rect),
            Align2::CENTER_BOTTOM,
            "WATCHING REPLAY",
        ),
        _ => {}
    }
}

// Negative progress counts down counter-clockwise during the lead-in.
pub(super) fn song_fraction(time: f64, first: f64, end: f64) -> f32 {
    if time < first && first > 0. {
        (time / first - 1.).clamp(-1., 0.) as f32
    } else if end > first {
        ((time - first) / (end - first)).clamp(0., 1.) as f32
    } else {
        0.
    }
}

fn legacy_progress(p: &Painter, center: Pos2, s: f32, fraction: f32, opacity: f32) {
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
    p.circle_stroke(center, 15.5 * s, Stroke::new(2. * s, alpha(WHITE, opacity)));
    p.circle_filled(center, 2. * s, alpha(WHITE, opacity));
}

fn legacy_timing(p: &Painter, screen: Rect, view: &GameplaySnapshot<'_>, s: f32) {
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

pub(super) fn legacy_fill_origin(origin: Pos2, scale: f32, new_style: bool) -> Pos2 {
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
    opacity: f32,
) {
    let fill_name = skin.frame("scorebar-colour", time, "-");
    let background = skin.draw_rotated(
        painter,
        "scorebar-bg",
        origin,
        scale,
        alpha(WHITE, opacity),
        0.,
        false,
    );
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

    let tint = alpha(tint, opacity);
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

// LegacyKeyCounterDisplay: vertical flow with the rotated backing image.
pub(super) fn keys(frame: &Frame<'_>, rect: Rect, s: f32) {
    let p = frame.painter;
    frame.skin.draw_stretched(
        p,
        "inputoverlay-background",
        rect.right_top() + vec2(s, 0.),
        // Its keys are 45 apart, and those over it 47.2.
        vec2(1.05, 1.) * s,
        alpha(WHITE, frame.opacity),
        TAU * 0.25,
        false,
    );
    for (i, label) in ["K1", "K2", "M1", "M2"].into_iter().enumerate() {
        let center = rect.center_top() + vec2(0., 7.35 + 23. + 47.2 * i as f32) * s;
        let active = frame.view.keys & (1 << i) != 0;
        let scale = if active { 0.8 * s } else { s };
        let area = Region::new(Rect::from_center_size(center, Vec2::splat(46. * scale)));
        let tint = if !active {
            WHITE
        } else if i < 2 {
            Color32::from_rgb(255, 222, 0)
        } else {
            Color32::from_rgb(248, 0, 158)
        };
        let sprite = frame.skin.draw(
            p,
            "inputoverlay-key",
            center,
            scale,
            alpha(tint, frame.opacity),
        );
        if !sprite {
            Panel::new(if active { tint } else { CONTROL })
                .rounded(4. * s)
                .paint(p, area);
        }
        // LegacyKeyCounter: its name until it is pressed, then how many times.
        let count = frame.view.presses[i];
        let label = if count > 0 { &count.to_string() } else { label };
        let ink = match frame.skin.key_text {
            Some(ink) => ink,
            None if active || sprite => Color32::BLACK,
            None => WHITE,
        };
        let ink = alpha(ink, frame.opacity);
        let slot = NumberSlot::Key(i);
        let digits = (count > 0)
            .then(|| frame.skin.cached_number(slot, label, "scoreentry", 1.))
            .flatten();
        if let Some(digits) = digits {
            digits.draw_tinted(p, center, scale, ink, Align2::CENTER_CENTER);
            continue;
        }
        Text::new(if label.len() > 3 { 13. } else { 17. } * scale, ink)
            .mono()
            .paint(p, area, Align2::CENTER_CENTER, label);
    }
}
