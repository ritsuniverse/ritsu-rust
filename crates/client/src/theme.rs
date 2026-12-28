//! Playfield geometry. Colours and drawing helpers live in ritsu_framework::ui.
use egui::{Pos2, Rect, pos2, vec2};

pub use ritsu_framework::ui::{colors::*, paint::*};

/// Logical osu! standard field fitted to the screen with room for HUD and hit objects.
pub fn field(screen: Rect) -> Rect {
    let scale = (screen.width() / 640.0)
        .min(screen.height() / 480.0)
        .max(0.0);
    Rect::from_center_size(
        screen.center() + vec2(0., 8. * scale),
        vec2(512.0, 384.0) * scale,
    )
}

pub fn game_field(screen: Rect, settings: &ritsu_contracts::Settings) -> Rect {
    let base = field(screen);
    let size = base.size() * (settings.playfield_scale.clamp(50, 100) as f32 / 100.);
    let anchor = vec2(
        settings.playfield_x.min(100) as f32,
        settings.playfield_y.min(100) as f32,
    ) / 100.;
    Rect::from_min_size(base.min + (base.size() - size) * anchor, size)
}

#[test]
fn scaled_field_keeps_aspect_and_anchor() {
    let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(1920., 1080.));
    let full = field(screen);
    let mut s = ritsu_contracts::Settings::default();
    assert_eq!(game_field(screen, &s), full);
    s.playfield_scale = 50;
    s.playfield_x = 100;
    s.playfield_y = 0;
    let small = game_field(screen, &s);
    assert_eq!(small.size(), full.size() * 0.5);
    assert_eq!(small.right_top(), full.right_top());
}

pub fn point(field: Rect, x: f32, y: f32) -> Pos2 {
    pos2(
        field.left() + x * field.width() / 512.0,
        field.top() + y * field.height() / 384.0,
    )
}

#[test]
fn click_field_offset_and_bounds() {
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.));
    assert_eq!(field(screen).center(), pos2(640., 372.));
    for y in [0, 50, 100] {
        let settings = ritsu_contracts::Settings {
            playfield_scale: 75,
            playfield_y: y,
            ..Default::default()
        };
        assert!(screen.contains_rect(game_field(screen, &settings)));
    }
}
