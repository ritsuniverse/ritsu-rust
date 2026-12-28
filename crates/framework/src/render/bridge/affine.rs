//! Component-local geometry in logical points. Clip triangles before transforming
//! so a rotated health fill retains its diagonal edge. Only the outer viewport
//! remains a GPU scissor.
use super::{Frame, TextureId, Vertex};
use egui::{
    Context, Id, LayerId, Painter, Pos2, Rect, Shape, Vec2,
    epaint::{ClippedShape, Primitive},
    layers::ShapeIdx,
};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

pub(super) struct Transform {
    /// Every premultiplied channel is multiplied by it.
    pub(super) color: [f32; 4],
    origin: Pos2,
    x: Vec2,
    y: Vec2,
    parent: Option<Arc<Self>>,
    parent_clip: Rect,
    output: LayerId,
    pub(super) viewport: Rect,
}

impl Transform {
    pub(super) fn redirect(
        layer: &mut Painter,
        parent: Option<Arc<Self>>,
        origin: Pos2,
        x: Vec2,
        y: Vec2,
    ) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let parent_clip = layer.clip_rect();
        let viewport = parent.as_ref().map_or(parent_clip, |p| p.viewport);
        let output = parent.as_ref().map_or(layer.layer_id(), |p| p.output);
        let transform = Self {
            color: [1.; 4],
            origin,
            x,
            y,
            parent,
            parent_clip,
            output,
            viewport,
        };
        let id = Id::new(("ritsu-local-shapes", NEXT.fetch_add(1, Ordering::Relaxed)));
        layer.set_layer_id(LayerId::new(output.order, id));
        layer.set_clip_rect(transform.local_bounds());
        transform
    }

    fn local_bounds(&self) -> Rect {
        let r = self.parent_clip;
        let det = self.x.x * self.y.y - self.x.y * self.y.x;
        if !r.is_positive() || det == 0. || !det.is_finite() || !self.origin.is_finite() {
            return Rect::NOTHING;
        }
        if !r.is_finite() {
            return Rect::EVERYTHING;
        }
        let bounds = Rect::from_points(
            &[
                r.left_top(),
                r.left_bottom(),
                r.right_top(),
                r.right_bottom(),
            ]
            .map(|p| {
                let d = p - self.origin;
                Pos2::new(
                    d.x * self.y.y - d.y * self.y.x,
                    self.x.x * d.y - self.x.y * d.x,
                ) / det
            }),
        );
        if bounds.is_finite() {
            bounds
        } else {
            Rect::NOTHING
        }
    }

    pub(super) fn destination(&self, ctx: &Context) -> Painter {
        Painter::new(ctx.clone(), self.output, self.viewport)
    }

    pub(super) fn apply(&self, frame: &mut Frame, clip: Rect) {
        clip_frame(frame, clip);
        for vertex in &mut frame.vertices {
            if self.color != [1.; 4] {
                for (channel, part) in vertex.color.iter_mut().zip(self.color) {
                    *channel = (f32::from(*channel) * part).round() as u8;
                }
            }
            let [u, v] = vertex.pos;
            vertex.pos = (self.origin + self.x * u + self.y * v).into();
        }
        if let Some(parent) = &self.parent {
            parent.apply(frame, self.parent_clip);
        }
    }

    /// Keep a private layer for egui fallback shapes. Reserve their place in the
    /// output layer now, but tessellate at end of pass when the font atlas has
    /// reached its final size and glyph UVs can be normalized safely.
    pub(super) fn queue_shapes(self: &Arc<Self>, layer: &Painter) {
        let ctx = layer.ctx();
        let Some((slot, shapes)) = ctx.graphics_mut(|layers| {
            let list = layers.get_mut(layer.layer_id())?;
            if list.is_empty() {
                return None;
            }
            let shapes = list.all_entries().cloned().collect();
            *list = Default::default();
            let slot = layers.entry(self.output).add(self.viewport, Shape::Noop);
            Some((slot, shapes))
        }) else {
            return;
        };
        let id = queue_id(ctx);
        let hook = Id::new("ritsu-affine-hook");
        let install = ctx.data_mut(|data| {
            data.get_temp_mut_or_default::<Vec<Pending>>(id)
                .push(Pending {
                    transform: self.clone(),
                    slot,
                    shapes,
                });
            let installed = data.get_temp_mut_or_default::<bool>(hook);
            !std::mem::replace(installed, true)
        });
        if install {
            ctx.on_end_pass("ritsu-affine", Arc::new(finish_shapes));
        }
    }
}

fn queue_id(ctx: &Context) -> Id {
    Id::new(("ritsu-affine-queue", ctx.viewport_id()))
}

#[derive(Clone)]
struct Pending {
    transform: Arc<Transform>,
    slot: ShapeIdx,
    shapes: Vec<ClippedShape>,
}

fn finish_shapes(ctx: &Context) {
    let id = queue_id(ctx);
    let Some(queue) = ctx.data_mut(|data| data.remove_temp::<Vec<Pending>>(id)) else {
        return;
    };
    for Pending {
        transform,
        slot,
        shapes,
    } in queue
    {
        let mut output = Vec::new();
        for primitive in ctx.tessellate(shapes, ctx.pixels_per_point()) {
            let Primitive::Mesh(mut mesh) = primitive.primitive else {
                continue;
            };
            let mut frame = Frame::default();
            frame
                .vertices
                .extend(mesh.vertices.drain(..).map(|v| Vertex {
                    pos: v.pos.into(),
                    uv: v.uv.into(),
                    color: v.color.to_array(),
                }));
            frame.indices = std::mem::take(&mut mesh.indices);
            frame.finish(TextureId::White, 0);
            transform.apply(&mut frame, primitive.clip_rect);
            if frame.indices.is_empty() {
                continue;
            }
            mesh.indices = frame.indices;
            mesh.vertices
                .extend(frame.vertices.into_iter().map(|v| egui::epaint::Vertex {
                    pos: v.pos.into(),
                    uv: v.uv.into(),
                    color: {
                        let [r, g, b, a] = v.color;
                        egui::Color32::from_rgba_premultiplied(r, g, b, a)
                    },
                }));
            output.push(Shape::mesh(mesh));
        }
        ctx.graphics_mut(|layers| {
            layers
                .entry(transform.output)
                .set(slot, transform.viewport, Shape::Vec(output));
        });
    }
}

// Sutherland-Hodgman on four half-planes. Clipping a convex triangle adds
// at most one vertex per edge. Preserve UVs and premultiplied colours.
fn clip_frame(frame: &mut Frame, rect: Rect) {
    if !rect.is_positive() {
        frame.indices.clear();
        frame.vertices.clear();
        frame.batches.clear();
        return;
    }
    if frame.vertices.iter().all(|v| rect.contains(v.pos.into())) {
        return;
    }
    let source = std::mem::take(frame);
    for batch in source.batches {
        let start = frame.indices.len() as u32;
        let indices = &source.indices[batch.indices.start as usize..batch.indices.end as usize];
        let (triangles, remainder) = indices.as_chunks::<3>();
        debug_assert!(remainder.is_empty());
        for triangle in triangles {
            let mut a = [source.vertices[triangle[0] as usize]; 7];
            a[1] = source.vertices[triangle[1] as usize];
            a[2] = source.vertices[triangle[2] as usize];
            let mut b = a;
            let mut n = 3;
            for (axis, limit, lower) in [
                (0, rect.left(), true),
                (0, rect.right(), false),
                (1, rect.top(), true),
                (1, rect.bottom(), false),
            ] {
                let mut count = 0;
                let mut prev = a[n - 1];
                for &next in &a[..n] {
                    let before = prev.pos[axis] - limit;
                    let after = next.pos[axis] - limit;
                    if (before < 0. && after > 0.) || (before > 0. && after < 0.) {
                        let t = before / (before - after);
                        let mut v = interpolate(prev, next, t);
                        v.pos[axis] = limit;
                        b[count] = v;
                        count += 1;
                    }
                    if after == 0. || (after > 0.) == lower {
                        b[count] = next;
                        count += 1;
                    }
                    prev = next;
                }
                n = count;
                if n < 3 {
                    break;
                }
                std::mem::swap(&mut a, &mut b);
            }
            if n >= 3 {
                let base = frame.vertices.len() as u32;
                frame.vertices.extend_from_slice(&a[..n]);
                for i in 2..n as u32 {
                    frame.indices.extend([base, base + i - 1, base + i]);
                }
            }
        }
        frame.finish(batch.texture, start);
    }
}

fn interpolate(a: Vertex, b: Vertex, t: f32) -> Vertex {
    let mix = |x: f32, y: f32| x + (y - x) * t;
    Vertex {
        pos: std::array::from_fn(|i| mix(a.pos[i], b.pos[i])),
        uv: std::array::from_fn(|i| mix(a.uv[i], b.uv[i])),
        color: std::array::from_fn(|i| mix(a.color[i] as f32, b.color[i] as f32).round() as u8),
    }
}
