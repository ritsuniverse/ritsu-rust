//! Original Ritsu artwork. See assets/menu/LICENCE.txt.
use egui::{
    Color32, Context, Mesh, Painter, Pos2, Rect, TextureHandle, TextureOptions, Vec2, pos2, vec2,
};

pub(super) struct Artwork {
    pub circle: TextureHandle,
    pub logo: TextureHandle,
    silk: TextureHandle,
}

impl Artwork {
    pub fn load(ctx: &Context) -> Self {
        let load = |name, bytes: &[u8]| {
            let rgba = image::load_from_memory(bytes)
                .expect("bundled Ritsu PNG")
                .into_rgba8();
            crate::load_texture(
                ctx,
                name,
                crate::skin::sprite_image(&rgba),
                TextureOptions::LINEAR,
            )
        };
        Self {
            circle: load(
                "menu-circle",
                include_bytes!("../../assets/menu/circle.png"),
            ),
            logo: load("menu-play", include_bytes!("../../assets/menu/logo.png")),
            silk: load("menu-silk", include_bytes!("../../assets/menu/silk.png")),
        }
    }

    pub fn background(&self, p: &Painter, screen: Rect, open: f32) {
        // Evaluate the C# Silk shader on a coarse grid. The texture and all
        // flow periods are much smoother than the spacing between vertices.
        const N: u32 = 20;
        let t = p.ctx().input(|i| i.time as f32);
        let size = self.silk.size_vec2();
        let scale = (screen.size() / size).max_elem() * 1.07;
        let crop = screen.size() / (size * scale);
        let mut mesh = Mesh::with_texture(self.silk.id());
        mesh.reserve_vertices(((N + 1) * (N + 1)) as usize);
        mesh.reserve_triangles((2 * N * N) as usize);
        let color = Color32::from_gray((245. - 41. * open) as u8);
        for y in 0..=N {
            for x in 0..=N {
                let fraction = vec2(x as f32, y as f32) / N as f32;
                let uv = pos2(0.5, 0.5) + (fraction - Vec2::splat(0.5)) * crop;
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: screen.min + fraction * screen.size(),
                    uv: uv + flow(uv, t),
                    color,
                });
                if x < N && y < N {
                    let i = y * (N + 1) + x;
                    mesh.add_triangle(i, i + 1, i + N + 1);
                    mesh.add_triangle(i + 1, i + N + 2, i + N + 1);
                }
            }
        }
        p.add(mesh);
        p.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
    }
}

// Ritsu sh_RitsuMotion.fs, flowOffset. Copyright (c) 2026 Ritsu contributors.
fn flow(uv: Pos2, t: f32) -> Vec2 {
    vec2(
        0.012 * (uv.y * 6. + t * 0.21).sin() + 0.006 * (uv.y * 13. - t * 0.17 + uv.x * 4.).sin(),
        0.012 * (uv.x * 5. + t * 0.18).sin() + 0.006 * (uv.x * 11. + t * 0.13 + uv.y * 3.).sin(),
    )
}

pub fn sprite(p: &Painter, image: &TextureHandle, center: Pos2, side: f32) {
    p.image(
        image.id(),
        Rect::from_center_size(center, Vec2::splat(side)),
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        Color32::WHITE,
    );
}

pub fn symbol(p: &Painter, c: Pos2, s: f32, action: super::Action, logo: &TextureHandle) {
    use super::Action::*;
    use egui::{Shape, Stroke};
    let pt = |x, y| c + vec2(x, y) * s;
    let pen = Stroke::new(1.75 * s, Color32::WHITE);
    let path = |points| {
        p.add(Shape::closed_line(points, pen));
    };
    match action {
        Play => sprite(p, logo, c, 52. * s),
        Settings => {
            path(
                (0..32)
                    .map(|i| {
                        let r = if matches!(i % 4, 0 | 1) { 12. } else { 9.3 };
                        c + Vec2::angled((i as f32 - 0.5) * std::f32::consts::TAU / 32.) * r * s
                    })
                    .collect(),
            );
            p.circle_stroke(c, 4.2 * s, pen);
        }
        Edit => {
            p.circle_stroke(c, 12.4 * s, pen);
            crate::controls::icon_scaled(
                p,
                c,
                crate::controls::Icon::Brush,
                Color32::WHITE,
                0.93 * s,
            );
        }
        Back => {
            p.circle_stroke(c, 12. * s, pen);
            p.add(Shape::line(vec![pt(2., -5.), pt(-3., 0.), pt(2., 5.)], pen));
        }
        Solo => {
            p.circle_stroke(pt(0., -5.), 5. * s, pen);
            path(vec![
                pt(-10., 10.),
                pt(-9., 6.),
                pt(-6., 3.),
                pt(6., 3.),
                pt(9., 6.),
                pt(10., 10.),
            ]);
        }
        Interface => {
            for (x, y) in [(-11., -8.), (-3., -2.)] {
                path(vec![
                    pt(x, y),
                    pt(x + 14., y),
                    pt(x + 14., y + 10.),
                    pt(x, y + 10.),
                ]);
            }
            for x in [-13., 13.] {
                for y in [-10., 10.] {
                    p.rect_filled(
                        Rect::from_center_size(pt(x, y), Vec2::splat(3.5 * s)),
                        0.,
                        Color32::WHITE,
                    );
                }
            }
        }
        Workshop | Skin => {
            path(vec![
                pt(6., -1.),
                pt(4., 2.),
                pt(5., 7.),
                pt(4., 10.),
                pt(1., 11.),
                pt(-4., 10.),
                pt(-8., 7.),
                pt(-10., 3.),
                pt(-10., -3.),
                pt(-8., -7.),
                pt(-4., -10.),
                pt(1., -11.),
                pt(6., -10.),
                pt(9., -7.),
                pt(10., -4.),
            ]);
            for (x, y) in [(-6., 1.), (-5., -4.), (0., -7.), (5., -5.)] {
                p.circle_filled(pt(x, y), 1.25 * s, Color32::WHITE);
            }
        }
        Exit => {
            p.circle_stroke(c, 12. * s, pen);
            for d in [-4., 4.] {
                p.line_segment([pt(-4., d), pt(4., -d)], pen);
            }
        }
    }
}
