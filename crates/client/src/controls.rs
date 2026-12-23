//! Shared controls for Ritsu's desktop editors. Based on Ritsu's C#
//! WorkshopListRow, WorkshopCategoryList and Argon footer (MIT).
use crate::theme::*;
use egui::{
    Align2, Color32, CursorIcon, FontId, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2,
    vec2,
};

pub fn scale(ui: &Ui) -> f32 {
    let size = ui.ctx().screen_rect().size();
    (size.x / 1280.).min(size.y / 720.).clamp(0.8, 1.6)
}

#[derive(Clone, Copy)]
pub enum Icon {
    List,
    Game,
    Sounds,
    Circle,
    Slider,
    Spinner,
    Brush,
    Library,
    Plus,
    Settings,
    More,
    Down,
    Layers,
    Pointer,
    Eye(bool),
    Lock(bool),
    Back,
    Undo,
    Redo,
    Reset,
    Compare,
    Full,
    Save,
    Export,
}

// Use small line drawings so icons render identically without a system symbol font.
pub fn icon(p: &egui::Painter, c: Pos2, kind: Icon, color: Color32) {
    icon_scaled(p, c, kind, color, 1.);
}

pub fn icon_scaled(p: &egui::Painter, c: Pos2, kind: Icon, color: Color32, s: f32) {
    let pt = |x: f32, y: f32| c + vec2(x, y) * s;
    let pen = Stroke::new(1.65 * s, color);
    let line = |a, b| {
        p.line_segment([a, b], pen);
    };
    let path = |points: Vec<Pos2>| {
        p.add(egui::Shape::line(points, pen));
    };
    let outline = |a, b, r| {
        p.rect_stroke(Rect::from_two_pos(a, b), r, pen, StrokeKind::Middle);
    };
    match kind {
        Icon::Brush => {
            path(vec![pt(-2., 2.), pt(6., -7.)]);
            p.line_segment([pt(-1., 1.), pt(6., -7.)], Stroke::new(4. * s, color));
            p.circle_filled(pt(-4., 5.), 3.2 * s, color);
            line(pt(-4., 7.), pt(-8., 4.));
        }
        Icon::Library | Icon::List => {
            let list = matches!(kind, Icon::List);
            let rows = if list { 3 } else { 2 };
            let h = 16. / rows as f32;
            let split = if list { -4. } else { 0. };
            for row in 0..rows {
                let top = -8. + h * row as f32;
                for (left, right) in [(-8., split - 0.8), (split + 0.8, 8.)] {
                    p.rect_filled(
                        Rect::from_two_pos(pt(left, top + 0.8), pt(right, top + h - 0.8)),
                        0,
                        color,
                    );
                }
            }
        }
        Icon::Game => {
            outline(pt(-8., -5.), pt(8., 5.), 4);
            line(pt(-6., 0.), pt(-1., 0.));
            line(pt(-3.5, -2.5), pt(-3.5, 2.5));
            p.circle_filled(pt(3., 1.), 1.2 * s, color);
            p.circle_filled(pt(5., -1.), 1.2 * s, color);
        }
        Icon::Plus => {
            line(pt(-6., 0.), pt(6., 0.));
            line(pt(0., -6.), pt(0., 6.));
        }
        Icon::Settings => {
            p.circle_stroke(c, 5.6 * s, Stroke::new(2.5 * s, color));
            p.circle_filled(c, 1.9 * s, color);
            for i in 0..8 {
                let v = egui::Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4) * s;
                p.line_segment([c + v * 5.5, c + v * 8.], Stroke::new(2.8 * s, color));
            }
        }
        Icon::More => {
            for x in [-6., 0., 6.] {
                p.circle_filled(pt(x, 0.), 1.8 * s, color);
            }
        }
        Icon::Down => path(vec![pt(-5., -2.), pt(0., 2.5), pt(5., -2.)]),
        Icon::Sounds => {
            p.rect_filled(Rect::from_two_pos(pt(-8., -3.), pt(-4., 3.)), 0, color);
            p.add(egui::Shape::convex_polygon(
                vec![pt(-5., -3.), pt(-1., -7.), pt(-1., 7.), pt(-5., 3.)],
                color,
                Stroke::NONE,
            ));
            for r in [4., 7.] {
                path(
                    (0..=8)
                        .map(|i| c + egui::Vec2::angled((i as f32 - 4.) * 0.22) * r * s)
                        .collect(),
                );
            }
        }
        Icon::Circle => {
            p.circle_stroke(c, 7. * s, Stroke::new(1.45 * s, color));
        }
        Icon::Slider => {
            line(pt(-7., 0.), pt(7., 0.));
            for d in [-1., 1.] {
                path(vec![pt(5. * d, -3.), pt(8. * d, 0.), pt(5. * d, 3.)]);
            }
        }
        Icon::Spinner => {
            for d in [-1., 1.] {
                path(vec![
                    pt(-7. * d, -d),
                    pt(-5. * d, -5. * d),
                    pt(-2. * d, -7. * d),
                    pt(2. * d, -7. * d),
                    pt(6. * d, -4. * d),
                    pt(7. * d, -2. * d),
                ]);
                path(vec![
                    pt(2. * d, -2. * d),
                    pt(7. * d, -2. * d),
                    pt(7. * d, -7. * d),
                ]);
            }
        }
        Icon::Layers => {
            path(vec![
                pt(-8., -3.),
                pt(0., -7.),
                pt(8., -3.),
                pt(0., 1.),
                pt(-8., -3.),
            ]);
            for y in [0., 3.] {
                path(vec![pt(-8., y), pt(0., y + 4.), pt(8., y)]);
            }
        }
        Icon::Pointer => {
            p.add(egui::Shape::convex_polygon(
                vec![pt(-5., -8.), pt(7., 1.), pt(-5., 5.)],
                color,
                Stroke::NONE,
            ));
            line(c, pt(4., 8.));
        }
        Icon::Eye(open) => {
            path(vec![
                pt(-8., 0.),
                pt(-4., -4.),
                pt(0., -5.),
                pt(4., -4.),
                pt(8., 0.),
                pt(4., 4.),
                pt(0., 5.),
                pt(-4., 4.),
                pt(-8., 0.),
            ]);
            p.circle_filled(c, 2.4 * s, color);
            if !open {
                line(pt(-7., -7.), pt(7., 7.));
            }
        }
        Icon::Lock(locked) => {
            outline(pt(-5., -1.), pt(5., 7.), 2);
            let dx = if locked { 0. } else { 5. };
            path(vec![
                pt(dx - 3., -1.),
                pt(dx - 3., -5.),
                pt(dx - 1., -7.),
                pt(dx + 1., -7.),
                pt(dx + 3., -5.),
                pt(dx + 3., -1.),
            ]);
            p.circle_filled(pt(0., 3.), 1.2 * s, color);
        }
        Icon::Back => {
            p.add(egui::Shape::line(
                vec![pt(3., -7.), pt(-4., 0.), pt(3., 7.)],
                Stroke::new(3. * s, color),
            ));
        }
        Icon::Undo | Icon::Redo | Icon::Reset => {
            let s = if matches!(kind, Icon::Redo) { -1. } else { 1. };
            path(vec![pt(-2. * s, -7.), pt(-7. * s, -2.), pt(-2. * s, 3.)]);
            path(vec![
                pt(-7. * s, -2.),
                pt(3. * s, -2.),
                pt(6. * s, 0.),
                pt(6. * s, 4.),
                pt(3. * s, 6.),
                pt(-s, 6.),
            ]);
        }
        Icon::Compare => {
            p.circle_stroke(c, 7. * s, pen);
            p.add(egui::Shape::convex_polygon(
                (0..=12)
                    .map(|i| {
                        c + egui::Vec2::angled((i as f32 / 12. - 0.5) * std::f32::consts::PI)
                            * 7.
                            * s
                    })
                    .collect(),
                color,
                Stroke::NONE,
            ));
        }
        Icon::Full => {
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    path(vec![
                        pt(2. * x, 7. * y),
                        pt(7. * x, 7. * y),
                        pt(7. * x, 2. * y),
                    ]);
                }
            }
        }
        Icon::Save => {
            outline(pt(-7., -7.), pt(7., 7.), 2);
            outline(pt(-3., 1.), pt(3., 7.), 1);
            line(pt(-3., -4.), pt(2., -4.));
        }
        Icon::Export => {
            path(vec![pt(-7., 2.), pt(-7., 7.), pt(7., 7.), pt(7., 2.)]);
            line(pt(0., 3.), pt(0., -7.));
            path(vec![pt(-5., -2.), pt(0., -7.), pt(5., -2.)]);
        }
    }
}

pub fn caption(ui: &Ui, r: Rect, label: &str, size: f32, color: Color32) {
    if r.width() <= 1. {
        return;
    }
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    let mut job = egui::text::LayoutJob::simple_singleline(
        label.replace('《', "«").replace('》', "»"),
        FontId::proportional(size),
        color,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width());
    let galley = p.layout_job(job);
    p.galley(
        pos2(r.left(), r.center().y - galley.size().y * 0.5),
        galley,
        color,
    );
}

/// A rounded parallelogram. Only the plate is transformed, keeping text upright.
/// The rect includes the slant, so adjacent controls never overlap.
pub fn plate(p: &egui::Painter, r: Rect, top: Color32, bottom: Color32) {
    if !r.is_positive() {
        return;
    }
    p.add(egui::Shape::mesh(plate_mesh(
        r,
        top,
        bottom,
        p.pixels_per_point(),
    )));
}

fn plate_mesh(r: Rect, top: Color32, bottom: Color32, dpi: f32) -> egui::Mesh {
    let dx = (r.height() * 0.18).min(r.width() * 0.3);
    let shear = dx / r.height();
    let feather = (1. / dpi).min(r.height()).min(r.width() - dx);
    let radius = (r.height() * 0.15)
        .max(feather * 0.65)
        .min((r.width() - dx).min(r.height()) * 0.5);
    let inner = r.with_max_x(r.right() - dx).shrink(radius);
    let steps = ((radius * dpi).sqrt() * 2.).ceil().clamp(2., 16.) as usize;
    let mut path = egui::epaint::tessellator::Path::default();
    path.reserve(4 * (steps + 1));
    for (i, c) in [
        inner.left_top(),
        inner.right_top(),
        inner.right_bottom(),
        inner.left_bottom(),
    ]
    .into_iter()
    .enumerate()
    {
        for j in 0..=steps {
            let a = std::f32::consts::FRAC_PI_2 * (i as f32 + 2. + j as f32 / steps as f32);
            let d = egui::Vec2::angled(a);
            let mut v = c + d * radius;
            v.x += shear * (r.bottom() - v.y);
            // Inverse transpose of the shear keeps the coverage ramp perpendicular.
            path.add_point(v, vec2(d.x, d.y + shear * d.x).normalized());
        }
    }
    let mut mesh = egui::Mesh::default();
    path.fill(feather, Color32::WHITE, &mut mesh);
    for vertex in &mut mesh.vertices {
        if vertex.color != Color32::TRANSPARENT {
            let t = ((vertex.pos.y - r.top()) / r.height()).clamp(0., 1.);
            vertex.color = top.lerp_to_gamma(bottom, t);
        }
    }
    mesh
}

#[test]
fn slanted_controls_have_one_physical_pixel_of_coverage() {
    for dpi in [1., 1.25, 2.] {
        let r = Rect::from_min_size(Pos2::ZERO, vec2(120., 34.));
        let mesh = plate_mesh(r, PINK, TEXT, dpi);
        let edge = mesh
            .vertices
            .iter()
            .find(|v| v.color == Color32::TRANSPARENT)
            .unwrap();
        let distance = mesh
            .vertices
            .iter()
            .filter(|v| v.color.a() > 0)
            .map(|v| v.pos.distance(edge.pos))
            .fold(f32::INFINITY, f32::min);
        assert!((distance * dpi - 1.).abs() < 0.001);
    }
}

pub fn heading(ui: &mut Ui, title: &str, summary: &str, symbol: Icon, accent: Color32) {
    let s = scale(ui);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 35. * s), Sense::hover());
    heading_at(ui, r, title, summary, symbol, accent);
}

pub fn heading_at(ui: &Ui, r: Rect, title: &str, summary: &str, symbol: Icon, accent: Color32) {
    let s = scale(ui);
    plate(ui.painter(), r, RAISED, RAISED);
    icon_scaled(
        ui.painter(),
        r.left_center() + vec2(20. * s, 0.),
        symbol,
        accent,
        0.83 * s,
    );
    let area = r
        .with_min_x(r.left() + 37. * s)
        .with_max_x(r.right() - 9. * s);
    caption(ui, area, title, 13.7 * s, TEXT);
    if !summary.is_empty() {
        let w = ui
            .painter()
            .layout_no_wrap(title.to_owned(), FontId::proportional(13.7 * s), TEXT)
            .size()
            .x;
        caption(
            ui,
            area.with_min_x(area.left() + w + 10. * s),
            summary,
            11.8 * s,
            SECONDARY,
        );
    }
}

pub fn section(ui: &mut Ui, label: &str) {
    let s = scale(ui);
    ui.add_space(6. * s);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24. * s), Sense::hover());
    ui.painter()
        .hline(r.x_range(), r.top(), Stroke::new(s, CONTROL));
    caption(
        ui,
        r.translate(vec2(10., 3.) * s),
        label,
        11.8 * s,
        SECONDARY,
    );
}

fn hover_color(response: &Response, active: bool) -> Color32 {
    if active || response.hovered() || response.has_focus() {
        CONTROL
    } else {
        RAISED
    }
}

pub fn button(ui: &mut Ui, label: &str, active: bool) -> Response {
    let s = scale(ui);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), FontId::proportional(13. * s), TEXT);
    let (r, response) =
        ui.allocate_exact_size(vec2(galley.size().x + 20. * s, 28. * s), Sense::click());
    ui.painter()
        .rect_filled(r, 5, hover_color(&response, active));
    if active {
        ui.painter()
            .rect_stroke(r, 5, Stroke::new(1.5 * s, PINK), StrokeKind::Inside);
    }
    ui.painter()
        .galley(r.center() - galley.size() * 0.5, galley, TEXT);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Paired actions for a local file slot. Clear removes only the override.
pub fn file_row(
    ui: &mut Ui,
    name: &str,
    status: &str,
    changed: bool,
    editable: bool,
) -> (bool, bool) {
    let s = scale(ui);
    let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 45. * s), Sense::hover());
    let action = |label: &str, x: f32, w: f32, enabled: bool| {
        let r = Rect::from_center_size(row.right_center() - vec2(x * s, 0.), vec2(w * s, 29. * s));
        let resp = ui.interact(
            r,
            ui.id().with((name, label)),
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let color = if !enabled {
            Color32::from_rgb(50, 38, 92)
        } else if resp.hovered() {
            Color32::from_rgb(119, 88, 232)
        } else {
            Color32::from_rgb(89, 52, 193)
        };
        ui.painter().rect_filled(r, 4, color);
        text(
            ui.painter(),
            r.center(),
            Align2::CENTER_CENTER,
            label,
            12.5 * s,
            if enabled { TEXT } else { SECONDARY },
        );
        enabled && resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
    };
    let title = row.with_max_x(row.right() - 142. * s);
    caption(
        ui,
        title.with_max_y(row.center().y + 2. * s),
        name,
        12. * s,
        TEXT,
    );
    caption(
        ui,
        title.with_min_y(row.center().y - 3. * s),
        status,
        10.5 * s,
        if changed { PINK } else { SECONDARY },
    );
    (
        action("Import", 101., 68., editable),
        action("Clear", 32., 57., editable && changed),
    )
}

pub fn tab(ui: &mut Ui, label: &str, active: bool) -> Response {
    let s = scale(ui);
    let width = ui
        .painter()
        .layout_no_wrap(label.to_owned(), FontId::proportional(12. * s), TEXT)
        .size()
        .x
        + 40. * s;
    let (r, response) = ui.allocate_exact_size(vec2(width, 34. * s), Sense::click());
    paint_tab(ui, r, label, active, response)
}

pub fn tab_at(ui: &Ui, r: Rect, label: &str, active: bool) -> Response {
    paint_tab(
        ui,
        r,
        label,
        active,
        ui.interact(r, ui.id().with(label), Sense::click()),
    )
}

fn paint_tab(ui: &Ui, r: Rect, label: &str, active: bool, response: Response) -> Response {
    let s = scale(ui);
    let color = hover_color(&response, active);
    plate(ui.painter(), r, color, color);
    if active {
        let bottom = r
            .with_min_y(r.bottom() - 2.5 * s)
            .with_max_x(r.right() - 6. * s);
        plate(ui.painter(), bottom, PINK, PINK);
    }
    let p = ui
        .painter()
        .with_clip_rect(ui.clip_rect().intersect(r.shrink2(vec2(3. * s, 0.))));
    text(
        &p,
        r.center(),
        Align2::CENTER_CENTER,
        label,
        12. * s,
        if active || response.hovered() {
            TEXT
        } else {
            SECONDARY
        },
    );
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// Returns the reserved image region and response for the entire card.
pub fn tile(ui: &mut Ui, label: &str, active: bool) -> (Rect, Response) {
    let s = scale(ui);
    let (r, response) = ui.allocate_exact_size(vec2(105., 124.) * s, Sense::click());
    let picture = Rect::from_min_size(r.min + vec2(5., 5.) * s, egui::Vec2::splat(95. * s));
    if ui.is_rect_visible(r) {
        ui.painter()
            .rect_filled(r, 6, hover_color(&response, false));
        if active {
            ui.painter()
                .rect_stroke(r, 6, Stroke::new(1.6 * s, PINK), StrokeKind::Inside);
        }
        caption(
            ui,
            r.with_min_y(picture.bottom() + 4. * s)
                .shrink2(vec2(6. * s, 0.)),
            label,
            10.6 * s,
            if active { PINK } else { SECONDARY },
        );
    }
    (picture, response.on_hover_cursor(CursorIcon::PointingHand))
}

pub fn search(ui: &mut Ui, value: &mut String, hint: &str, width: f32) -> Response {
    let s = scale(ui);
    ui.add_sized(
        vec2(width, 34. * s),
        egui::TextEdit::singleline(value)
            .desired_width(width)
            .font(FontId::proportional(14. * s))
            .margin(egui::Margin::symmetric((11. * s) as i8, (7. * s) as i8))
            .background_color(Color32::from_rgb(39, 38, 46))
            .hint_text(egui::RichText::new(hint).color(SECONDARY)),
    )
}

pub fn dropdown(ui: &Ui, r: Rect, label: &str, current: &str, contents: impl FnOnce(&mut Ui)) {
    let s = scale(ui);
    let response = ui
        .interact(r, ui.id().with(label), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let id = response.id.with("menu");
    if response.clicked() {
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    let open = ui.memory(|m| m.is_popup_open(id));
    let bg = if open || response.hovered() || response.has_focus() {
        CONTROL
    } else {
        Color32::from_rgb(39, 38, 46)
    };
    plate(ui.painter(), r, bg, bg);
    let tag = r.with_max_x(r.left() + 54. * s);
    plate(ui.painter(), tag, RAISED, RAISED);
    text(
        ui.painter(),
        tag.center(),
        Align2::CENTER_CENTER,
        label,
        13.5 * s,
        TEXT,
    );
    caption(
        ui,
        r.with_min_x(tag.right() + 8. * s)
            .with_max_x(r.right() - 30. * s),
        current,
        13.4 * s,
        TEXT,
    );
    icon_scaled(
        ui.painter(),
        r.right_center() - vec2(17. * s, 0.),
        Icon::Down,
        TEXT,
        s * 0.8,
    );
    egui::popup_below_widget(
        ui,
        id,
        &response,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        contents,
    );
    if !open {
        response.on_hover_text(current);
    }
}

pub struct FooterModule<'a> {
    pub kind: Icon,
    pub label: &'a str,
    pub key: &'a str,
    pub color: Color32,
    pub active: bool,
    pub enabled: bool,
}

impl FooterModule<'_> {
    pub fn show(&self, ui: &Ui, r: Rect) -> bool {
        let s = scale(ui);
        let response = ui.interact(
            r,
            ui.id().with(self.label),
            if self.enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let back = matches!(self.kind, Icon::Back);
        let hover = self.enabled && (response.hovered() || response.has_focus());
        let lit = self.active || hover;
        let ink = if !self.enabled {
            SECONDARY
        } else if lit && !back {
            BACKGROUND
        } else {
            TEXT
        };
        let (top, bottom) = if back {
            let pink = Color32::from_rgb(220, 48, 158);
            let fill = if hover { PINK } else { pink };
            (fill, fill)
        } else if lit {
            (self.color, self.color.gamma_multiply(0.9))
        } else {
            (
                BACKGROUND.lerp_to_gamma(self.color, 0.07),
                BACKGROUND.lerp_to_gamma(self.color, 0.21),
            )
        };
        let p = ui.painter();
        plate(p, r, top, bottom);
        if !back {
            let line = r
                .with_min_y(r.bottom() - 2.5 * s)
                .with_min_x(r.left() + 6. * s)
                .with_max_x(r.right() - 15. * s);
            plate(
                p,
                line,
                if lit { BACKGROUND } else { self.color },
                if lit { BACKGROUND } else { self.color },
            );
        }
        let compact = r.width() < 65. * s;
        let offset = if compact {
            egui::Vec2::ZERO
        } else if back {
            vec2(-31., 0.) * s
        } else {
            vec2(1., -12.) * s
        };
        icon_scaled(
            p,
            r.center() + offset,
            self.kind,
            if back || lit { ink } else { self.color },
            0.87 * s,
        );
        if !compact {
            let pos = r.center() + if back { vec2(8., 0.) } else { vec2(-2., 10.) } * s;
            let name = if r.width() < 96. * s && matches!(self.kind, Icon::Full) {
                "Preview"
            } else {
                self.label
            };
            text(p, pos, Align2::CENTER_CENTER, name, 12.5 * s, ink);
        }
        let response = response.on_hover_text(format!("{}  {}", self.label, self.key));
        self.enabled && response.on_hover_cursor(CursorIcon::PointingHand).clicked()
    }
}
