use super::*;

/// A 1280 × 720 reference frame with a fluid centre. Keep the two side
/// panels at a readable scale when the window is narrower than 16:9.
pub(super) struct Shell {
    pub title: Rect,
    pub left: Rect,
    pub center: Rect,
    pub right: Rect,
    pub footer: Rect,
}
impl Shell {
    pub fn new(ui: &Ui) -> Self {
        let r = ui.max_rect();
        let k = crate::controls::scale(ui);
        let x = r.left() + 29. * k;
        let y = r.top() + 134. * k;
        let end = r.right() - 29. * k;
        let bottom = r.bottom() - 60. * k;
        let rect = |a, b, c, d| Rect::from_min_max(pos2(a, b), pos2(c, d));
        let left = rect(x, y, x + 214. * k, bottom);
        let right = rect(end - 311. * k, y, end, bottom);
        let center = rect(left.right() + 10. * k, y, right.left() - 10. * k, bottom);
        let footer = r.with_min_y(bottom + 2. * k);
        let title = rect(x - 5. * k, y - 45. * k, end, y - 11. * k);
        let painter = ui.painter();
        let mut mesh = egui::Mesh::default();
        for (pt, color) in [
            (r.left_top(), [25, 23, 48]),
            (r.right_top(), [28, 27, 52]),
            (r.right_bottom(), [12, 12, 24]),
            (r.left_bottom(), [13, 12, 26]),
            (r.center(), [43, 44, 74]),
        ] {
            mesh.colored_vertex(pt, Color32::from_rgb(color[0], color[1], color[2]));
        }
        for i in 0..4 {
            mesh.add_triangle(i, (i + 1) % 4, 4);
        }
        painter.add(mesh);
        let radius = r.height() / 720.;
        for (size, width, alpha) in [
            (286., 5., 48),
            (328., 2., 36),
            (415., 1.5, 29),
            (470., 8., 26),
            (551., 1.5, 29),
            (653., 1.5, 24),
        ] {
            painter.circle_stroke(
                r.center(),
                size * radius,
                Stroke::new(
                    width * radius,
                    Color32::from_rgba_unmultiplied(100, 103, 140, alpha / 2),
                ),
            );
        }
        painter.rect_filled(
            footer.with_min_y(footer.top() + 13. * k),
            0,
            Color32::from_rgb(27, 26, 39),
        );
        painter.rect_filled(left, 6, SURFACE);
        painter.rect_filled(center, 6, BACKGROUND);
        Self {
            title,
            left: left.shrink(10. * k),
            center,
            right,
            footer,
        }
    }
    pub fn child(&self, ui: &mut Ui, name: &str, r: Rect) -> Ui {
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(name)
                .max_rect(r)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        child.set_clip_rect(r.intersect(ui.clip_rect()));
        child.spacing_mut().item_spacing = vec2(6., 5.) * crate::controls::scale(ui);
        child
    }
}
