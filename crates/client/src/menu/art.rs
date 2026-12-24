//! Original Ritsu artwork. See assets/menu/LICENCE.txt.
use egui::{
    Color32, Context, Mesh, Painter, Pos2, Rect, TextureHandle, TextureOptions, Vec2, pos2, vec2,
};

pub(super) struct Artwork {
    pub circle: TextureHandle,
    pub small_circle: TextureHandle,
    pub logo: TextureHandle,
    silk: TextureHandle,
}

impl Artwork {
    pub fn load(ctx: &Context) -> Self {
        let load = |name, bytes: &[u8]| {
            let rgba = image::load_from_memory(bytes)
                .expect("bundled Ritsu PNG")
                .into_rgba8();
            let image = if name == "launch-circle" {
                let mut rgba = rgba;
                for pixel in rgba.pixels_mut() {
                    let [r, g, b, a] = pixel.0;
                    let mul = |x: u8| ((u16::from(x) * u16::from(a) + 127) / 255) as u8;
                    pixel.0 = [mul(r), mul(g), mul(b), a];
                }
                let small =
                    image::imageops::resize(&rgba, 104, 104, image::imageops::FilterType::Triangle);
                egui::ColorImage::from_rgba_premultiplied([104, 104], small.as_raw())
            } else {
                crate::skin::sprite_image(&rgba)
            };
            crate::load_texture(ctx, name, image, TextureOptions::LINEAR)
        };
        Self {
            small_circle: load(
                "launch-circle",
                include_bytes!("../../assets/menu/circle.png"),
            ),
            circle: load(
                "menu-circle",
                include_bytes!("../../assets/menu/circle.png"),
            ),
            logo: load("menu-play", include_bytes!("../../assets/menu/logo.png")),
            silk: load("menu-silk", include_bytes!("../../assets/menu/silk.png")),
        }
    }

    pub fn background(&self, p: &Painter, screen: Rect, open: f32, motion: bool) {
        // Evaluate the C# Silk shader on a coarse grid. The texture and all
        // flow periods are much smoother than the spacing between vertices.
        const N: u32 = 20;
        let t = if motion {
            p.ctx().input(|i| i.time as f32)
        } else {
            0.
        };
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
        if motion {
            p.ctx()
                .request_repaint_after(std::time::Duration::from_millis(33));
        }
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
        Catalogue => {
            p.circle_stroke(pt(-3., -3.), 9. * s, pen);
            p.line_segment([pt(4., 4.), pt(13., 13.)], pen);
        }
        Collections => {
            path(vec![
                pt(-14., -10.),
                pt(-4., -10.),
                pt(0., -6.),
                pt(14., -6.),
                pt(14., 10.),
                pt(-14., 10.),
            ]);
            p.line_segment([pt(-14., -2.), pt(14., -2.)], pen);
        }
        Queue => {
            for y in [-8., 0., 8.] {
                p.line_segment([pt(-14., y), pt(1., y)], pen);
            }
            path(vec![pt(6., -6.), pt(14., 0.), pt(6., 6.)]);
        }
        Workshop | SkinWorkshop | InterfaceWorkshop => {
            let icon = if action == InterfaceWorkshop {
                crate::controls::Icon::Layers
            } else {
                crate::controls::Icon::Brush
            };
            crate::controls::icon_scaled(p, c, icon, Color32::WHITE, 1.35 * s);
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
        Exit => {
            p.circle_stroke(c, 12. * s, pen);
            for d in [-4., 4.] {
                p.line_segment([pt(-4., d), pt(4., -d)], pen);
            }
        }
    }
}
