//! Temporary compositor for mixing Ritsu geometry with egui text and menus.
//! Flush before falling through to egui or changing scissor, preserving alpha order.
use super::{Frame, Layer, Renderer, TextureId, Vertex, wgpu};
use egui::{Color32, Pos2, Rect, Stroke, Vec2};
use std::cell::{Cell, RefCell, RefMut};

mod affine;
use affine::Transform;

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

struct WgpuLayer(egui::Painter, Cell<Layer>);

impl Renderer for WgpuLayer {
    fn submit(&self, frame: Frame) {
        wgpu::submit(&self.0, frame, self.1.get())
    }
}

pub struct Painter {
    layer: WgpuLayer,
    backend: Option<Override>,
    frame: RefCell<Frame>,
    transform: Option<Arc<Transform>>,
}

impl std::ops::Deref for Painter {
    type Target = egui::Painter;
    fn deref(&self) -> &Self::Target {
        // Adjacent fallback shapes share one tessellation pass. Keep them on
        // the private layer until a native batch would change their order,
        // the clip changes, or the painter is dropped.
        if self.transform.is_none() || !self.frame.borrow().indices.is_empty() {
            self.flush();
        }
        &self.layer.0
    }
}
impl Drop for Painter {
    fn drop(&mut self) {
        self.flush();
        wgpu::recycle(std::mem::take(self.frame.get_mut()));
    }
}

impl Painter {
    pub fn new(layer: egui::Painter) -> Self {
        Self {
            backend: layer.ctx().data(|d| d.get_temp::<Override>(renderer_id())),
            layer: WgpuLayer(layer, Cell::default()),
            frame: RefCell::new(wgpu::take_frame()),
            transform: None,
        }
    }

    pub fn set_layer(&self, layer: Layer) {
        if eframe::egui_wgpu::profiling_gpu::enabled() && layer != self.layer.1.get() {
            self.flush();
            self.layer.1.set(layer);
        }
    }

    // Reading the clip doesn't add an egui shape or force a batch boundary.
    pub fn clip_rect(&self) -> Rect {
        self.layer.0.clip_rect()
    }

    fn flush(&self) {
        if let Some(transform) = &self.transform {
            transform.queue_shapes(&self.layer.0);
        }
        let mut frame = self.frame.borrow_mut();
        if !frame.indices.is_empty() {
            let clip = self.layer.0.clip_rect();
            let mut pending = std::mem::replace(&mut *frame, wgpu::take_frame());
            drop(frame);
            let output = if let Some(transform) = &self.transform {
                transform.apply(&mut pending, clip);
                if pending.indices.is_empty() {
                    wgpu::recycle(pending);
                    return;
                }
                transform.viewport
            } else {
                clip
            };
            pending.clip = Some([output.min.x, output.min.y, output.max.x, output.max.y]);
            match (&self.backend, &self.transform) {
                (Some(backend), _) => backend.submit(pending),
                (None, Some(transform)) => wgpu::submit(
                    &transform.destination(self.layer.0.ctx()),
                    pending,
                    self.layer.1.get(),
                ),
                (None, None) => self.layer.submit(pending),
            }
        }
    }

    pub fn with_clip_rect(&self, clip: Rect) -> Self {
        self.flush();
        let mut child = Self::new(self.layer.0.with_clip_rect(clip));
        child.transform.clone_from(&self.transform);
        child.set_layer(self.layer.1.get());
        child
    }

    /// Map local points to origin + x_axis * x + y_axis * y. The parent clip
    /// stays in parent coordinates. Further clips are in child coordinates.
    /// Finish drawing (drop the child) before reusing its parent. Shapes sent
    /// through egui are supported except custom GPU callbacks.
    pub fn transformed(&self, origin: Pos2, x_axis: Vec2, y_axis: Vec2) -> Self {
        self.transformed_faded(origin, x_axis, y_axis, 1.)
    }
    /// Scale premultiplied colours together, including additive artwork and egui shapes.
    pub fn transformed_faded(
        &self,
        origin: Pos2,
        x_axis: Vec2,
        y_axis: Vec2,
        opacity: f32,
    ) -> Self {
        self.transformed_tinted(origin, x_axis, y_axis, opacity, [255; 3])
    }
    /// The same with a colour that everything is multiplied by.
    pub fn transformed_tinted(
        &self,
        origin: Pos2,
        x_axis: Vec2,
        y_axis: Vec2,
        opacity: f32,
        tint: [u8; 3],
    ) -> Self {
        self.flush();
        let mut layer = self.layer.0.clone();
        let mut transform =
            Transform::redirect(&mut layer, self.transform.clone(), origin, x_axis, y_axis);
        let opacity = opacity.clamp(0., 1.);
        let [r, g, b] = tint.map(|part| opacity * f32::from(part) / 255.);
        transform.color = [r, g, b, opacity];
        Self {
            layer: WgpuLayer(layer, Cell::new(self.layer.1.get())),
            backend: self.backend.clone(),
            frame: RefCell::new(wgpu::take_frame()),
            transform: Some(Arc::new(transform)),
        }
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
        if tint == Color32::TRANSPARENT || (angle == 0. && !self.clip_rect().intersects(rect)) {
            return;
        }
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

    /// A sprite whose colour changes over it. `tint` gets its places, from -1
    /// to 1 on both sides of the middle.
    #[allow(clippy::too_many_arguments)]
    pub fn graded_sprite(
        &self,
        id: egui::TextureId,
        rect: Rect,
        uv: Rect,
        angle: f32,
        pivot: Pos2,
        steps: usize,
        tint: impl Fn(Vec2) -> Color32,
    ) {
        if angle == 0. && !self.clip_rect().intersects(rect) {
            return;
        }
        let texture = match id {
            egui::TextureId::Managed(i) => TextureId::Managed(i),
            egui::TextureId::User(i) => TextureId::User(i),
        };
        let turn = Vec2::angled(angle);
        let side = steps.max(1);
        let place = |r: Rect, x: f32, y: f32| r.min + r.size() * egui::vec2(x, y);
        let mut vertices = Vec::with_capacity((side + 1) * (side + 1));
        for i in 0..(side + 1) * (side + 1) {
            let x = (i % (side + 1)) as f32 / side as f32;
            let y = (i / (side + 1)) as f32 / side as f32;
            let d = place(rect, x, y) - pivot;
            let at = pivot + egui::vec2(d.x * turn.x - d.y * turn.y, d.x * turn.y + d.y * turn.x);
            let from = place(uv, x, y);
            vertices.push(Vertex {
                pos: [at.x, at.y],
                uv: [from.x, from.y],
                color: tint(egui::vec2(x, y) * 2. - Vec2::splat(1.)).to_array(),
            });
        }
        let row = side as u32 + 1;
        let indices: Vec<_> = (0..(side * side) as u32)
            .flat_map(|i| {
                let a = i / side as u32 * row + i % side as u32;
                [a, a + 1, a + row + 1, a, a + row + 1, a + row]
            })
            .collect();
        self.frame.borrow_mut().mesh(texture, &vertices, &indices);
    }

    /// A ring, or a disk from 0, whose colour changes over it as above.
    pub fn graded_ring(
        &self,
        center: Pos2,
        inner: f32,
        outer: f32,
        tint: impl Fn(Vec2) -> Color32,
    ) {
        const TURN: u32 = 72;
        let aa = 0.5 / self.layer.0.pixels_per_point();
        let reach = Rect::from_center_size(center, Vec2::splat(2. * (outer + aa)));
        if outer <= inner || !self.clip_rect().intersects(reach) {
            return;
        }
        let half = aa.min((outer - inner) * 0.5);
        let mut radii = vec![((inner - aa).max(0.), inner <= 0.), (inner + half, true)];
        for i in 1..6 {
            radii.push((inner + (outer - inner) * i as f32 / 6., true));
        }
        radii.extend([(outer - half, true), (outer + aa, false)]);
        let mut g = self.geometry();
        for &(radius, full) in &radii {
            for i in 0..TURN {
                let way = Vec2::angled(std::f32::consts::TAU * i as f32 / TURN as f32);
                let color = if full {
                    tint(way * (radius / outer))
                } else {
                    Color32::TRANSPARENT
                };
                g.colored_vertex(center + way * radius, color);
            }
        }
        for ring in 0..radii.len() as u32 - 1 {
            for i in 0..TURN {
                let (a, b) = (ring * TURN + i, ring * TURN + (i + 1) % TURN);
                g.add_triangle(a, b, b + TURN);
                g.add_triangle(a, b + TURN, a + TURN);
            }
        }
    }

    pub fn geometry(&self) -> Geometry<'_> {
        let frame = self.frame.borrow_mut();
        Geometry {
            dpi: self.layer.0.pixels_per_point(),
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
        let aa = 0.5 / self.layer.0.pixels_per_point();
        if outer <= 0.
            || c == Color32::TRANSPARENT
            || !self.clip_rect().intersects(Rect::from_center_size(
                center,
                Vec2::splat(2. * (outer + aa)),
            ))
        {
            return;
        }
        let mut g = self.geometry();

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
    dpi: f32,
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
        let radius = radius * self.dpi;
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
        let pixel = 1. / (scale * self.dpi);
        let fringe = stops
            .last()
            .filter(|(_, c)| c.a() > 0)
            .map(|(r, _)| (r + 0.5 * pixel, Color32::TRANSPARENT));
        let mut previous: Option<(u32, bool)> = None;
        for (index, &(r, c)) in stops.iter().chain(fringe.iter()).enumerate() {
            let r = if index == stops.len() || scale == 1. && fringe.is_none() {
                r
            } else {
                smooth_stop(stops, index, pixel, fringe.is_some())
            };
            let base = self.vertex_count();
            // One vertex suffices for a zero-radius ring. Retain the same
            // winding and omit the degenerate half of each fan segment.
            let point = r == 0.;
            if point {
                self.colored_vertex(center, c);
            } else {
                for &d in unit {
                    self.colored_vertex(center + d * (r * scale), c);
                }
            }
            if let Some((prev, was_point)) = previous {
                for i in 0..n {
                    let j = (i + 1) % n;
                    if !was_point {
                        self.add_triangle(prev + i, prev + j, if point { base } else { base + j });
                    }
                    if !point {
                        self.add_triangle(
                            if was_point { prev } else { prev + i },
                            base + j,
                            base + i,
                        );
                    }
                }
            }
            previous = Some((base, point));
        }
    }
}
impl Drop for Geometry<'_> {
    fn drop(&mut self) {
        self.frame.finish(TextureId::White, self.start);
    }
}

// Spread abrupt radial colour changes over one physical pixel, without
// moving the centre of the transition or crossing adjacent stops.
fn smooth_stop(stops: &[(f32, Color32)], i: usize, pixel: f32, opaque_end: bool) -> f32 {
    let r = stops[i].0;
    if i == 0 {
        return r;
    }
    let before = stops[i - 1].0;
    let Some(&(after, _)) = stops.get(i + 1) else {
        return if opaque_end {
            (r - pixel * 0.5).max((before + r) * 0.5)
        } else {
            r
        };
    };
    let left = (pixel - (r - before)).max(0.);
    let right = (pixel - (after - r)).max(0.);
    (r + (left - right) * 0.5).clamp((before + r) * 0.5, (r + after) * 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    #[derive(Default)]
    struct Recorder(Mutex<Vec<Frame>>);

    #[test]
    fn ring_transitions_use_physical_pixels_and_preserve_bands() {
        let stops = [0., 0.862, 0.863, 0.931, 0.932, 1.].map(|r| (r, Color32::WHITE));
        for radius in [4., 40., 80.] {
            let edges =
                std::array::from_fn::<_, 6, _>(|i| smooth_stop(&stops, i, 1. / radius, true));
            assert!(edges.windows(2).all(|pair| pair[0] <= pair[1]));
            if radius >= 40. {
                assert!(((edges[2] - edges[1]) * radius - 1.).abs() < 0.001);
                assert!(((1. - edges[5]) * radius - 0.5).abs() < 0.001);
            }
        }
    }
    impl Renderer for Recorder {
        fn submit(&self, frame: Frame) {
            self.0.lock().unwrap().push(frame)
        }
    }
    #[test]
    fn affine_sprite_clips_in_local_space_and_keeps_viewport_scissor() {
        let ctx = egui::Context::default();
        let recorder = Arc::new(Recorder::default());
        set_renderer(&ctx, Some(recorder.clone()));
        let viewport = Rect::from_min_max(Pos2::new(80., 50.), Pos2::new(280., 250.));
        let _ = ctx.run(Default::default(), |ctx| {
            let p = Painter::new(
                ctx.layer_painter(egui::LayerId::background())
                    .with_clip_rect(viewport),
            );
            // Orthogonal axes, rotated and scaled 5x horizontally and 2.5x vertically.
            let child = p.transformed(Pos2::new(150., 80.), Vec2::new(3., 4.), Vec2::new(-2., 1.5));
            let bounds = Rect::from_min_size(Pos2::ZERO, Vec2::new(20., 10.));
            let fill = Rect::from_min_size(Pos2::ZERO, Vec2::new(5., 10.));
            let uv = Rect::from_min_size(Pos2::ZERO, Vec2::splat(1.));
            child
                .with_clip_rect(fill)
                .image(egui::TextureId::User(3), bounds, uv, Color32::WHITE);
            let nested = child.transformed(Pos2::new(1., 2.), -Vec2::X, Vec2::Y);
            nested.image(egui::TextureId::User(4), bounds, uv, Color32::RED);
        });
        let frames = recorder.0.lock().unwrap();
        assert_eq!(frames.len(), 2);
        let frame = &frames[0];
        assert_eq!(frame.clip, Some([80., 50., 280., 250.]));
        assert_eq!(frame.batches[0].texture, TextureId::User(3));
        assert!(frame.vertices.iter().any(|v| v.uv == [0.25, 1.]));
        for v in &frame.vertices {
            assert!(v.uv[0] <= 0.25);
            let [u, v_coord] = v.uv;
            let expected = Pos2::new(
                150. + u * 60. - v_coord * 20.,
                80. + u * 80. + v_coord * 15.,
            );
            assert!(expected.distance(v.pos.into()) < 0.0001);
        }
        let nested = &frames[1];
        assert!(nested.vertices.iter().any(|v| v.pos == [149., 87.]));
        for v in &nested.vertices {
            let [u, w] = v.uv;
            let expected = Pos2::new(149. - 60. * u - 20. * w, 87. - 80. * u + 15. * w);
            assert!(expected.distance(v.pos.into()) < 0.0001);
        }
    }

    #[test]
    fn affine_text_and_curves_keep_tint_clip_and_order_between_native_callbacks() {
        let ctx = egui::Context::default();
        let viewport = Rect::from_min_max(Pos2::new(60., 40.), Pos2::new(300., 200.));
        for _ in 0..2 {
            let output = ctx.run(Default::default(), |ctx| {
                let mut layer = ctx
                    .layer_painter(egui::LayerId::background())
                    .with_clip_rect(viewport);
                layer.multiply_opacity(0.5);
                let p = Painter::new(layer);
                p.circle_filled(viewport.center(), 10., Color32::GREEN);
                {
                    let child =
                        p.transformed(Pos2::new(200., 80.), Vec2::new(0., 2.), Vec2::new(-3., 0.));
                    let clip = Rect::from_min_max(Pos2::new(0., 0.), Pos2::new(25., 20.));
                    let clipped = child.with_clip_rect(clip);
                    clipped.text(
                        Pos2::ZERO,
                        egui::Align2::LEFT_TOP,
                        "Hello!",
                        egui::FontId::default(),
                        Color32::RED,
                    );
                    clipped.rect_filled(clip.expand(1.), 5., Color32::BLUE);
                }
                p.circle_filled(viewport.center(), 10., Color32::YELLOW);
            });
            let primitives = ctx.tessellate(output.shapes, output.pixels_per_point);
            assert_eq!(primitives.len(), 3);
            use egui::epaint::Primitive;
            assert!(matches!(primitives[0].primitive, Primitive::Callback(_)));
            assert!(matches!(primitives[2].primitive, Primitive::Callback(_)));
            assert_eq!(primitives[1].clip_rect, viewport);
            let Primitive::Mesh(mesh) = &primitives[1].primitive else {
                panic!("missing local shapes")
            };
            assert!(mesh.vertices.iter().any(|v| v.color.r() > 0 && v.uv.y > 0.));
            assert!(mesh.vertices.iter().any(|v| v.color.b() > 0));
            let transformed_clip =
                Rect::from_min_max(Pos2::new(140., 80.), Pos2::new(200., 130.)).expand(0.001);
            for v in &mesh.vertices {
                assert!(transformed_clip.contains(v.pos));
                assert!(v.color.a() <= 128);
            }
        }
    }

    #[test]
    fn adjacent_egui_shapes_batch_and_nested_painters_do_not_leak() {
        let ctx = egui::Context::default();
        let output = ctx.run(Default::default(), |ctx| {
            let p = Painter::new(ctx.layer_painter(egui::LayerId::background()));
            let square = Rect::from_min_size(Pos2::ZERO, Vec2::splat(10.));
            {
                let outer = p.transformed(Pos2::new(100., 100.), Vec2::Y, -Vec2::X);
                outer.rect_filled(square, 0., Color32::GREEN);
                outer.rect_filled(square.translate(Vec2::new(20., 0.)), 0., Color32::GREEN);
                {
                    let inner = outer.transformed(Pos2::new(40., 0.), Vec2::X, Vec2::Y);
                    inner.rect_filled(square, 0., Color32::RED);
                }
                outer.rect_filled(square.translate(Vec2::new(60., 0.)), 0., Color32::BLUE);
            }
            p.transformed(Pos2::new(200., 100.), Vec2::X, Vec2::Y)
                .rect_filled(square, 0., Color32::WHITE);
            p.rect_filled(square, 0., Color32::YELLOW);
        });
        // The first two rectangles were queued together. The final raw egui
        // rectangle remains on the host layer, outside the transform.
        assert_eq!(output.shapes.len(), 5);
        let expected = [
            (Pos2::new(95., 115.), Color32::GREEN),
            (Pos2::new(95., 145.), Color32::RED),
            (Pos2::new(95., 165.), Color32::BLUE),
            (Pos2::new(205., 105.), Color32::WHITE),
        ];
        for (entry, (center, color)) in output.shapes.iter().zip(expected) {
            let egui::Shape::Vec(shapes) = &entry.shape else {
                panic!("missing local group")
            };
            let [egui::Shape::Mesh(mesh)] = shapes.as_slice() else {
                panic!("unbatched group")
            };
            assert!(mesh.calc_bounds().center().distance(center) < 0.01);
            assert!(mesh.vertices.iter().any(|v| v.color == color));
        }
        assert!(matches!(output.shapes[4].shape, egui::Shape::Rect(_)));
    }

    #[test]
    fn disk_uses_one_center_and_skips_invisible_shapes() {
        let ctx = egui::Context::default();
        let recorder = Arc::new(Recorder::default());
        set_renderer(&ctx, Some(recorder.clone()));
        let _ = ctx.run(Default::default(), |ctx| {
            let p = Painter::new(ctx.layer_painter(egui::LayerId::background()));
            let clip = Rect::from_min_size(Pos2::ZERO, Vec2::splat(100.));
            let child = p.with_clip_rect(clip);
            child.circle_filled(clip.center(), 8., Color32::WHITE);
            child.circle_filled(clip.center(), 8., Color32::TRANSPARENT);
            child.circle_filled(Pos2::new(150., 150.), 8., Color32::WHITE);
            child.image(
                egui::TextureId::User(3),
                clip.translate(Vec2::splat(150.)),
                clip,
                Color32::WHITE,
            );
        });
        let frames = recorder.0.lock().unwrap();
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].vertices.len(), 1 + 24 * 2);
        assert_eq!(frames[0].indices.len(), 24 * 9);
        assert_eq!(&frames[0].indices[..3], &[0, 2, 1]);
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
