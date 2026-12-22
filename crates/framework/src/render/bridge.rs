//! Temporary compositor for mixing Ritsu geometry with egui text and menus.
//! Flush before falling through to egui or changing scissor, preserving alpha order.
use super::{Frame, Renderer, TextureId, Vertex, wgpu};
use egui::{Color32, Pos2, Rect, Stroke, Vec2};
use std::cell::{RefCell, RefMut};

use std::sync::Arc;
type Override = Arc<dyn Renderer + Send + Sync>;
fn renderer_id() -> egui::Id {
    egui::Id::new("ritsu-render-backend")
}

/// Bind a host's native submission queue to a viewport. None restores the wgpu compositor.
/// The host must also supply texture resources and composite any remaining egui layers.
pub fn set_renderer(ctx: &egui::Context, renderer: Option<Override>) {
    ctx.data_mut(|d| {
        if let Some(r) = renderer {
            d.insert_temp(renderer_id(), r)
        } else {
            d.remove::<Override>(renderer_id())
        }
    });
}

struct WgpuLayer(egui::Painter);

impl Renderer for WgpuLayer {
    fn submit(&self, frame: Frame) {
        wgpu::submit(&self.0, frame)
    }
}

pub struct Painter {
    layer: WgpuLayer,
    backend: Option<Override>,
    frame: RefCell<Frame>,
}

impl std::ops::Deref for Painter {
    type Target = egui::Painter;
    fn deref(&self) -> &Self::Target {
        self.flush();
        &self.layer.0
    }
}
impl Drop for Painter {
    fn drop(&mut self) {
        self.flush();
    }
}

impl Painter {
    pub fn new(layer: egui::Painter) -> Self {
        Self {
            backend: layer.ctx().data(|d| d.get_temp::<Override>(renderer_id())),
            layer: WgpuLayer(layer),
            frame: RefCell::default(),
        }
    }

    fn flush(&self) {
        let mut frame = self.frame.borrow_mut();
        if !frame.indices.is_empty() {
            let clip = self.layer.0.clip_rect();
            frame.clip = Some([clip.min.x, clip.min.y, clip.max.x, clip.max.y]);
            let frame = std::mem::take(&mut *frame);
            match &self.backend {
                Some(backend) => backend.submit(frame),
                None => self.layer.submit(frame),
            }
        }
    }

    pub fn with_clip_rect(&self, clip: Rect) -> Self {
        self.flush();
        Self::new(self.layer.0.with_clip_rect(clip))
    }

    pub fn image(&self, id: egui::TextureId, rect: Rect, uv: Rect, tint: Color32) {
        self.sprite(id, rect, uv, tint, 0., rect.center());
    }

    pub fn sprite(
        &self,
        id: egui::TextureId,
        rect: Rect,
        uv: Rect,
        tint: Color32,
        angle: f32,
        pivot: Pos2,
    ) {
        let texture = match id {
            egui::TextureId::Managed(i) => TextureId::Managed(i),
            egui::TextureId::User(i) => TextureId::User(i),
        };
        let corners = |r: Rect| {
            [
                r.left_top(),
                r.right_top(),
                r.right_bottom(),
                r.left_bottom(),
            ]
        };
        let mut xy = corners(rect);
        if angle != 0. {
            let (s, c) = angle.sin_cos();
            for p in &mut xy {
                let d = *p - pivot;
                *p = pivot + egui::vec2(d.x * c - d.y * s, d.x * s + d.y * c);
            }
        }
        self.frame.borrow_mut().quad(
            texture,
            xy.map(|p| [p.x, p.y]),
            corners(uv).map(|p| [p.x, p.y]),
            tint.to_array(),
        );
    }

    pub fn geometry(&self) -> Geometry<'_> {
        let frame = self.frame.borrow_mut();
        Geometry {
            base: frame.vertices.len() as u32,
            start: frame.indices.len() as u32,
            frame,
        }
    }

    pub fn circle_filled(&self, center: Pos2, radius: f32, color: Color32) {
        self.circle(center, 0., radius, color)
    }
    pub fn circle_stroke(&self, center: Pos2, radius: f32, stroke: Stroke) {
        if stroke.width > 0. && radius > 0. {
            self.circle(
                center,
                (radius - stroke.width * 0.5).max(0.),
                radius + stroke.width * 0.5,
                stroke.color,
            );
        }
    }
    fn circle(&self, center: Pos2, inner: f32, outer: f32, c: Color32) {
        if outer <= 0. {
            return;
        }
        let mut g = self.geometry();
        let aa = 0.5 / self.layer.0.ctx().pixels_per_point();
        let clear = Color32::TRANSPARENT;
        let half = aa.min((outer - inner) * 0.5);
        let stops = [
            ((inner - aa).max(0.), clear),
            (if inner > 0. { inner + half } else { 0. }, c),
            (outer - half, c),
            (outer + aa, clear),
        ];
        g.rings(
            center,
            if inner > 0. { &stops } else { &stops[1..] },
            outer,
            1.,
        );
    }
}

/// Append directly to shared vertex and index arrays using local indices.
pub struct Geometry<'a> {
    frame: RefMut<'a, Frame>,
    base: u32,
    start: u32,
}
impl Geometry<'_> {
    pub fn vertex_count(&self) -> u32 {
        self.frame.vertices.len() as u32 - self.base
    }
    pub fn colored_vertex(&mut self, p: Pos2, c: Color32) {
        self.frame.vertices.push(Vertex {
            pos: [p.x, p.y],
            uv: [0., 0.],
            color: c.to_array(),
        });
    }
    pub fn add_triangle(&mut self, a: u32, b: u32, c: u32) {
        debug_assert!(a.max(b).max(c) < self.vertex_count());
        self.frame
            .indices
            .extend([self.base + a, self.base + b, self.base + c]);
    }
    pub fn rings(&mut self, center: Pos2, stops: &[(f32, Color32)], radius: f32, scale: f32) {
        // Reuse unit directions across every ring and frame.
        static CIRCLES: std::sync::LazyLock<[Vec<Vec2>; 4]> = std::sync::LazyLock::new(|| {
            [24, 48, 96, 192].map(|n| {
                (0..n)
                    .map(|i| Vec2::angled(std::f32::consts::TAU * i as f32 / n as f32))
                    .collect()
            })
        });
        let unit = &CIRCLES[if radius <= 16. {
            0
        } else if radius <= 48. {
            1
        } else if radius <= 144. {
            2
        } else {
            3
        }];
        let n = unit.len() as u32;
        let fringe = stops
            .last()
            .filter(|(_, c)| c.a() > 0)
            .map(|(r, _)| (r + 0.7 / scale, Color32::TRANSPARENT));
        for (ring, &(r, c)) in stops.iter().chain(fringe.iter()).enumerate() {
            let base = self.vertex_count();
            for &d in unit {
                self.colored_vertex(center + d * (r * scale), c);
            }
            if ring > 0 {
                for i in 0..n {
                    let a = base + i;
                    let b = base + (i + 1) % n;
                    self.add_triangle(a - n, b - n, b);
                    self.add_triangle(a - n, b, a);
                }
            }
        }
    }
}
impl Drop for Geometry<'_> {
    fn drop(&mut self) {
        self.frame.finish(TextureId::White, self.start);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    #[derive(Default)]
    struct Recorder(Mutex<Vec<Frame>>);
    impl Renderer for Recorder {
        fn submit(&self, frame: Frame) {
            self.0.lock().unwrap().push(frame)
        }
    }
    #[test]
    fn same_draws_can_target_a_non_wgpu_host() {
        let ctx = egui::Context::default();
        let recorder = Arc::new(Recorder::default());
        set_renderer(&ctx, Some(recorder.clone()));
        let _ = ctx.run(Default::default(), |ctx| {
            let p = Painter::new(ctx.layer_painter(egui::LayerId::background()));
            let rect = Rect::from_min_max(Pos2::new(8., 9.), Pos2::new(30., 40.));
            p.image(
                egui::TextureId::User(3),
                rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                Color32::WHITE,
            );
            p.with_clip_rect(rect)
                .circle_filled(rect.center(), 8., Color32::RED);
        });
        let frames = recorder.0.lock().unwrap();
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].batches[0].texture, TextureId::User(3));
        assert_eq!(frames[1].clip, Some([8., 9., 30., 40.]));
        assert_eq!(frames[1].batches[0].texture, TextureId::White);
        for f in frames.iter() {
            assert!(f.indices.iter().all(|i| (*i as usize) < f.vertices.len()));
        }
    }
}
