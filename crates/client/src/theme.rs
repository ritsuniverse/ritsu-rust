use egui::{Color32, Context, FontId, Pos2, Rect, Stroke, Vec2, pos2, vec2};

pub const BACKGROUND: Color32 = Color32::from_rgb(25, 24, 34);
pub const SURFACE: Color32 = Color32::from_rgb(35, 33, 47);
pub const RAISED: Color32 = Color32::from_rgb(42, 40, 56);
pub const CONTROL: Color32 = Color32::from_rgb(58, 55, 80);
pub const SECONDARY: Color32 = Color32::from_rgb(157, 153, 179);
pub const PINK: Color32 = Color32::from_rgb(255, 102, 171);
pub const TEXT: Color32 = Color32::from_rgb(246, 243, 249);
pub const LIME: Color32 = Color32::from_rgb(172, 234, 117);
pub const RED: Color32 = Color32::from_rgb(246, 113, 127);
pub const CYAN: Color32 = Color32::from_rgb(122, 233, 201);
pub const BLUE: Color32 = Color32::from_rgb(118, 191, 255);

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
