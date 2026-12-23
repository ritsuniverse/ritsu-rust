use egui::{Color32, Context, FontId, Pos2, Rect, Stroke, Vec2, pos2, vec2};

pub use ritsu_framework::ui::colors::*;

pub fn configure(ctx: &Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BACKGROUND;
    visuals.window_fill = SURFACE;
    visuals.extreme_bg_color = BACKGROUND;
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = CONTROL;
    visuals.selection.stroke.color = PINK;
    visuals.widgets.inactive.bg_fill = CONTROL;
    visuals.widgets.inactive.weak_bg_fill = CONTROL;
    visuals.widgets.hovered.bg_fill = RAISED;
    visuals.widgets.hovered.weak_bg_fill = RAISED;
    visuals.widgets.active.bg_fill = SURFACE;
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = vec2(10.0, 8.0);
        style.spacing.button_padding = vec2(15.0, 9.0);
    });
}

/// Logical osu! standard field fitted to the screen with room for HUD and hit objects.
pub fn field(screen: Rect) -> Rect {
    let scale = (screen.width() / 640.0)
        .min(screen.height() / 480.0)
        .max(0.0);
    Rect::from_center_size(screen.center(), vec2(512.0, 384.0) * scale)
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

pub fn sheared(painter: &egui::Painter, rect: Rect, color: Color32, slant: f32) {
    painter.add(egui::Shape::convex_polygon(
        vec![
            rect.left_top() + vec2(slant, 0.0),
            rect.right_top(),
            rect.right_bottom() - vec2(slant, 0.0),
            rect.left_bottom(),
        ],
        color,
        Stroke::NONE,
    ));
}

pub fn text(
    painter: &egui::Painter,
    point: Pos2,
    align: egui::Align2,
    value: impl ToString,
    size: f32,
    color: Color32,
) {
    painter.text(
        point,
        align,
        value.to_string(),
        FontId::proportional(size),
        color,
    );
}

pub fn arc(painter: &egui::Painter, center: Pos2, radius: f32, fraction: f32, stroke: Stroke) {
    let fraction = fraction.clamp(0.0, 1.0);
    if fraction == 0.0 || radius <= 0.0 {
        return;
    }
    let count = (100.0 * fraction).ceil() as usize;
    let points = (0..=count)
        .map(|i| {
            let angle = -std::f32::consts::FRAC_PI_2
                + std::f32::consts::TAU * fraction * i as f32 / count as f32;
            center + Vec2::angled(angle) * radius
        })
        .collect();
    painter.add(egui::Shape::line(points, stroke));
}

/// Subtle night-blue-to-lilac gradient, without external assets.
pub fn backdrop(painter: &egui::Painter, rect: Rect) {
    let mut mesh = egui::Mesh::default();
    for (point, color) in [
        (rect.left_top(), Color32::from_rgb(24, 26, 43)),
        (rect.right_top(), Color32::from_rgb(38, 31, 51)),
        (rect.right_bottom(), Color32::from_rgb(24, 22, 38)),
        (rect.left_bottom(), Color32::from_rgb(18, 19, 30)),
    ] {
        mesh.colored_vertex(point, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

pub fn action(ui: &mut egui::Ui, title: &str, primary: bool) -> egui::Response {
    let label = egui::RichText::new(title)
        .size(16.0)
        .strong()
        .color(if primary { BACKGROUND } else { TEXT });
    let fill = if primary { PINK } else { CONTROL };
    ui.add(
        egui::Button::new(label)
            .fill(fill)
            .min_size(vec2(90.0, 38.0)),
    )
}

pub fn point(field: Rect, x: f32, y: f32) -> Pos2 {
    pos2(
        field.left() + x * field.width() / 512.0,
        field.top() + y * field.height() / 384.0,
    )
}
