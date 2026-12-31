//! Original Ritsu artwork. See assets/menu/LICENCE.txt.
use egui::{
    Color32, Context, Mesh, Painter, Pos2, Rect, TextureHandle, TextureOptions, Vec2, pos2, vec2,
};

pub(super) struct Artwork {
    pub circle: TextureHandle,
    pub small_circle: TextureHandle,
    pub silk: TextureHandle,
}

pub(super) struct Prepared {
    circle: egui::ColorImage,
    small_circle: egui::ColorImage,
    silk: egui::ColorImage,
}

impl Prepared {
    pub fn decode() -> Self {
        let decode = |bytes: &[u8]| {
            image::load_from_memory(bytes)
                .expect("bundled Ritsu PNG")
                .into_rgba8()
        };
        let circle = decode(include_bytes!("../../assets/menu/circle.png"));
        let silk = decode(include_bytes!("../../assets/menu/silk.png"));
        Self {
            circle: crate::skin::sprite_image(&circle),
            small_circle: small_circle(circle),
            silk: crate::skin::sprite_image(&silk),
        }
    }
}

fn small_circle(mut rgba: image::RgbaImage) -> egui::ColorImage {
    for pixel in rgba.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        let mul = |x: u8| ((u16::from(x) * u16::from(a) + 127) / 255) as u8;
        pixel.0 = [mul(r), mul(g), mul(b), a];
    }
    let small = image::imageops::resize(&rgba, 104, 104, image::imageops::FilterType::Triangle);
    egui::ColorImage::from_rgba_premultiplied([104, 104], small.as_raw())
}

impl super::MenuUpdate {
    pub fn circle(image: image::RgbaImage) -> Self {
        Self::Circle(crate::skin::sprite_image(&image), small_circle(image))
    }

    pub fn silk(image: image::RgbaImage) -> Self {
        Self::Silk(crate::skin::sprite_image(&image))
    }
}

impl Artwork {
    pub fn load(ctx: &Context, worker: Option<std::thread::JoinHandle<Prepared>>) -> Self {
        let images = worker
            .and_then(|worker| worker.join().ok())
            .unwrap_or_else(Prepared::decode);
        let upload = |name, image| crate::load_texture(ctx, name, image, TextureOptions::LINEAR);
        Self {
            small_circle: upload("launch-circle", images.small_circle),
            circle: upload("menu-circle", images.circle),
            silk: upload("menu-silk", images.silk),
        }
    }

    pub fn background(&self, p: &Painter, screen: Rect, open: f32, motion: bool, strength: f32) {
        let motion = motion && strength > 0.;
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
        let color = crate::live_visuals::menu_tint(open);
        for y in 0..=N {
            for x in 0..=N {
                let fraction = vec2(x as f32, y as f32) / N as f32;
                let uv = pos2(0.5, 0.5) + (fraction - Vec2::splat(0.5)) * crop;
                mesh.vertices.push(egui::epaint::Vertex {
                    pos: screen.min + fraction * screen.size(),
                    uv: uv + crate::live_visuals::silk(uv, t) * strength,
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

/// The tint multiplies the image. Without alpha, it lights up what is behind.
pub fn sprite(
    p: &Painter,
    image: &TextureHandle,
    center: Pos2,
    side: f32,
    turn: f32,
    tint: Color32,
) {
    let mut mesh = Mesh::with_texture(image.id());
    mesh.add_rect_with_uv(
        Rect::from_center_size(center, Vec2::splat(side)),
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        tint,
    );
    if turn != 0. {
        mesh.rotate(egui::emath::Rot2::from_angle(turn), center);
    }
    p.add(mesh);
}
