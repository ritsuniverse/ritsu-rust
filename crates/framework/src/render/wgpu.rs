use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use eframe::egui_wgpu::{
    self, Callback, CallbackResources, CallbackTrait, MeshCallbackContext, MeshCallbackFrame,
    RenderState, ScreenDescriptor, wgpu,
};

use super::{Frame, Layer, METRICS, TextureId};

pub(crate) static DRAWN_BATCHES: AtomicU64 = AtomicU64::new(0);

pub(super) fn drawn_batches() -> u64 {
    DRAWN_BATCHES.load(Ordering::Relaxed)
}

struct MeshBuffers {
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    uniform_group: wgpu::BindGroup,
    dithering: bool,
    slots: Vec<GeometrySlot>,
    cache_enabled: bool,
    last_uniform: Option<[u32; 4]>,
    next_slot: usize,
    frame: MeshCallbackFrame,
}

struct GeometrySlot {
    buffer: wgpu::Buffer,
    cache: GeometryCache,
}

// Bound retained CPU data independently of GPU buffer high-water marks.
const CACHE_SLOTS: usize = 32;
const CACHE_BYTES: usize = 512 * 1024;

#[derive(Default)]
struct GeometryCache {
    // Store source indices so a hit also avoids narrowing them to u16.
    source: Vec<u8>,
    vertex_bytes: usize,
}

impl GeometryCache {
    fn update(&mut self, slot: usize, layout: &Layout, frame: &Frame) -> std::ops::Range<u64> {
        let vertices: &[u8] = bytemuck::cast_slice(&frame.vertices);
        let indices: &[u8] = bytemuck::cast_slice(&frame.indices);
        let len = vertices.len() + indices.len();
        if slot >= CACHE_SLOTS || len > CACHE_BYTES {
            self.source.clear();
            self.vertex_bytes = 0;
            return 0..layout.bytes;
        }

        // A different vertex count also moves the index buffer and can change
        // its format. Compare the common vertex prefix even in that case.
        let (old_vertices, old_indices) = self.source.split_at(self.vertex_bytes);
        let indices_dirty = vertices.len() != old_vertices.len() || indices != old_indices;
        let common = vertices.len().min(old_vertices.len());
        let start = matching_prefix(&vertices[..common], &old_vertices[..common]);
        if indices_dirty {
            self.source.truncate(start);
            self.source.reserve_exact(len.next_power_of_two() - start);
            self.source.extend_from_slice(&vertices[start..]);
            self.source.extend_from_slice(indices);
            self.vertex_bytes = vertices.len();
            return start as u64..layout.bytes;
        }
        let end = vertices.len() - matching_suffix(&vertices[start..], &old_vertices[start..]);
        self.source[start..end].copy_from_slice(&vertices[start..end]);
        start as u64..end as u64
    }
}

fn record_upload(layer: Layer, size: wgpu::BufferSize) {
    METRICS.with_borrow_mut(|m| m[layer as usize].upload_bytes += size.get());
}

// Trim matching ends in large blocks, then in aligned words. Keep a single
// staging allocation even for animated meshes with many scattered edits.
fn matching_prefix(a: &[u8], b: &[u8]) -> usize {
    let mut n = 0;
    while n + 256 <= a.len() && a[n..n + 256] == b[n..n + 256] {
        n += 256;
    }
    while n < a.len() && a[n..n + 4] == b[n..n + 4] {
        n += 4;
    }
    n
}

fn matching_suffix(a: &[u8], b: &[u8]) -> usize {
    let mut end = a.len();
    while end >= 256 && a[end - 256..end] == b[end - 256..end] {
        end -= 256;
    }
    while end > 0 && a[end - 4..end] == b[end - 4..end] {
        end -= 4;
    }
    a.len() - end
}

// Keep each callback's vertices and indices together. Wgpu requires four-byte
// alignment for writes, including the last odd group of three compact indices.
struct Layout {
    vertex_bytes: u64,
    bytes: u64,
    format: wgpu::IndexFormat,
}
impl Layout {
    fn new(frame: &Frame) -> Self {
        let vertex_bytes = std::mem::size_of_val(frame.vertices.as_slice()) as u64;
        let format = if frame.vertices.len() <= usize::from(u16::MAX) + 1 {
            wgpu::IndexFormat::Uint16
        } else {
            wgpu::IndexFormat::Uint32
        };
        let bytes =
            (vertex_bytes + (frame.indices.len() * format.byte_size()) as u64).next_multiple_of(4);
        Self {
            vertex_bytes,
            bytes,
            format,
        }
    }

    fn pack(&self, frame: &Frame, offset: u64, target: &mut [u8]) {
        let n = target.len().min((self.vertex_bytes - offset) as usize);
        let (vertices, indices) = target.split_at_mut(n);
        let start = offset as usize;
        vertices.copy_from_slice(&bytemuck::cast_slice::<_, u8>(&frame.vertices)[start..start + n]);
        if indices.is_empty() {
            return;
        }
        match self.format {
            wgpu::IndexFormat::Uint32 => {
                indices.copy_from_slice(bytemuck::cast_slice(&frame.indices))
            }
            wgpu::IndexFormat::Uint16 => {
                for (dest, &index) in indices
                    .as_chunks_mut::<2>()
                    .0
                    .iter_mut()
                    .zip(&frame.indices)
                {
                    dest.copy_from_slice(&(index as u16).to_ne_bytes());
                }
                if frame.indices.len() % 2 == 1 {
                    indices[frame.indices.len() * 2..].fill(0);
                }
            }
        }
    }
}

thread_local! {
    static POOL: std::cell::RefCell<Vec<Frame>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub(super) fn take_frame() -> Frame {
    POOL.with_borrow_mut(|pool| pool.pop().unwrap_or_default())
}

pub(crate) fn recycle(mut frame: Frame) {
    // Don't retain exceptional meshes or unbounded numbers of small callbacks.
    if frame.vertices.capacity() == 0
        || frame.vertices.capacity() > 16384
        || frame.indices.capacity() > 65536
        || frame.batches.capacity() > 1024
    {
        return;
    }
    frame.clip = None;
    frame.vertices.clear();
    frame.indices.clear();
    frame.batches.clear();
    let _ = POOL.try_with(|pool| {
        let mut pool = pool.borrow_mut();
        if pool.len() < 32 {
            pool.push(frame);
        }
    });
}

fn create_buffer(
    device: &wgpu::Device,
    label: &str,
    required: u64,
    usage: wgpu::BufferUsages,
) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: required
            .max(256)
            .next_power_of_two()
            .min(device.limits().max_buffer_size),
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

pub(super) fn install(state: &RenderState) {
    let device = &state.device;
    let mut renderer = state.renderer.write();
    let (depth, samples, dithering) = renderer.mesh_pipeline_settings();
    let uniform = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("ritsu mesh uniforms"),
        size: 16,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("ritsu mesh uniform layout"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: std::num::NonZeroU64::new(16),
            },
            count: None,
        }],
    });
    let uniform_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ritsu mesh uniform group"),
        layout: &uniform_layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: uniform.as_entire_binding(),
        }],
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("ritsu mesh pipeline layout"),
        bind_group_layouts: &[&uniform_layout, renderer.mesh_texture_layout()],
        push_constant_ranges: &[],
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("ritsu mesh shader"),
        source: wgpu::ShaderSource::Wgsl(include_str!("mesh.wgsl").into()),
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("ritsu mesh pipeline"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<super::Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Uint32],
            }],
            compilation_options: Default::default(),
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: depth.map(|format| wgpu::DepthStencilState {
            format,
            depth_write_enabled: false,
            depth_compare: wgpu::CompareFunction::Always,
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some(if state.target_format.is_srgb() {
                "fs_main_linear_framebuffer"
            } else {
                "fs_main_gamma_framebuffer"
            }),
            targets: &[Some(wgpu::ColorTargetState {
                format: state.target_format,
                blend: Some(wgpu::BlendState {
                    color: wgpu::BlendComponent {
                        src_factor: wgpu::BlendFactor::One,
                        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                        operation: wgpu::BlendOperation::Add,
                    },
                    alpha: wgpu::BlendComponent {
                        src_factor: wgpu::BlendFactor::OneMinusDstAlpha,
                        dst_factor: wgpu::BlendFactor::One,
                        operation: wgpu::BlendOperation::Add,
                    },
                }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        multiview: None,
        cache: None,
    });
    renderer.callback_resources.insert(MeshBuffers {
        pipeline,
        uniform,
        uniform_group,
        dithering,
        slots: Vec::new(),
        cache_enabled: super::geometry_cache_enabled(),
        last_uniform: None,
        next_slot: 0,
        frame: MeshCallbackFrame::default(),
    });
}

pub(super) fn submit(painter: &egui::Painter, frame: Frame, layer: Layer) {
    if frame.indices.is_empty() || frame.vertices.is_empty() || frame.batches.is_empty() {
        return;
    }
    #[cfg(all(windows, target_env = "msvc"))]
    if super::active_backend() == "Dx11" {
        painter.add(egui::PaintCallback {
            rect: painter.ctx().screen_rect(),
            callback: std::sync::Arc::new(crate::dx11::Mesh(frame, layer)),
        });
        return;
    }
    painter.add(Callback::new_paint_callback(
        painter.ctx().screen_rect(),
        MeshCallback {
            layout: Layout::new(&frame),
            layer,
            frame,
            slot: AtomicUsize::new(usize::MAX),
        },
    ));
}

struct MeshCallback {
    layout: Layout,
    layer: Layer,
    frame: Frame,
    slot: AtomicUsize,
}

impl Drop for MeshCallback {
    fn drop(&mut self) {
        recycle(std::mem::take(&mut self.frame));
    }
}

impl CallbackTrait for MeshCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let frame_id = resources
            .get::<MeshCallbackFrame>()
            .copied()
            .unwrap_or_default();
        let buffers = resources
            .get_mut::<MeshBuffers>()
            .expect("Ritsu mesh renderer installed");
        // All callbacks prepare before any paint. Reserve a separate slot until the next
        // frame so their uploads never overwrite another callback's geometry.
        if buffers.frame != frame_id {
            buffers.frame = frame_id;
            buffers.next_slot = 0;
            let uniform = [
                (screen.size_in_pixels[0] as f32 / screen.pixels_per_point).to_bits(),
                (screen.size_in_pixels[1] as f32 / screen.pixels_per_point).to_bits(),
                u32::from(buffers.dithering),
                0,
            ];
            if buffers.last_uniform != Some(uniform) {
                queue.write_buffer(&buffers.uniform, 0, bytemuck::cast_slice(&uniform));
                buffers.last_uniform = Some(uniform);
            }
        }
        let slot = buffers.next_slot;
        buffers.next_slot += 1;
        let allocate = || GeometrySlot {
            buffer: create_buffer(
                device,
                "ritsu geometry",
                self.layout.bytes,
                wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::INDEX,
            ),
            cache: GeometryCache::default(),
        };
        if slot == buffers.slots.len() {
            buffers.slots.push(allocate());
        } else if buffers.slots[slot].buffer.size() < self.layout.bytes {
            buffers.slots[slot] = allocate();
        }
        let geometry = &mut buffers.slots[slot];
        let dirty = if buffers.cache_enabled {
            geometry.cache.update(slot, &self.layout, &self.frame)
        } else {
            0..self.layout.bytes
        };
        if let Some(size) = wgpu::BufferSize::new(dirty.end - dirty.start) {
            let mut view = queue
                .write_buffer_with(&geometry.buffer, dirty.start, size)
                .expect("Ritsu mesh staging buffer");
            self.layout.pack(&self.frame, dirty.start, &mut view);
            if egui_wgpu::profiling_gpu::enabled() {
                record_upload(self.layer, size);
            }
        }
        self.slot.store(slot, Ordering::Relaxed);
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        _pass: &mut wgpu::RenderPass<'static>,
        _resources: &CallbackResources,
    ) {
        // The vendor entry point provides access to egui's shared texture state.
    }

    fn paint_with_mesh_context(
        &self,
        info: egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
        context: &MeshCallbackContext<'_>,
    ) {
        let slot = self.slot.load(Ordering::Relaxed);
        let Some(mesh) = resources.get::<MeshBuffers>() else {
            return;
        };
        let Some(buffers) = mesh.slots.get(slot) else {
            return;
        };
        // Geometry uses absolute logical screen points, just like egui. Preserve the
        // scissor set by the renderer for painter.clip_rect().
        pass.set_viewport(
            0.0,
            0.0,
            info.screen_size_px[0] as f32,
            info.screen_size_px[1] as f32,
            0.0,
            1.0,
        );
        pass.set_pipeline(&mesh.pipeline);
        pass.set_bind_group(0, &mesh.uniform_group, &[]);
        pass.set_vertex_buffer(0, buffers.buffer.slice(..self.layout.vertex_bytes));
        pass.set_index_buffer(
            buffers
                .buffer
                .slice(self.layout.vertex_bytes..self.layout.bytes),
            self.layout.format,
        );
        let mut draws = 0;
        let mut triangles = 0;
        for batch in &self.frame.batches {
            if batch.indices.is_empty() {
                continue;
            }
            let texture = match batch.texture {
                TextureId::White => egui::TextureId::Managed(0),
                TextureId::Managed(id) => egui::TextureId::Managed(id),
                TextureId::User(id) => egui::TextureId::User(id),
            };
            if let Some(texture) = context.texture(texture) {
                pass.set_bind_group(1, texture, &[]);
                pass.draw_indexed(batch.indices.clone(), 0, 0..1);
                triangles += u64::from(batch.indices.end - batch.indices.start) / 3;
                draws += 1;
            }
        }
        if egui_wgpu::profiling_gpu::enabled() {
            egui_wgpu::profiling_gpu::draws(draws, triangles);
            METRICS.with_borrow_mut(|m| {
                let layer = &mut m[self.layer as usize];
                layer.draws += draws;
                layer.triangles += triangles;
            });
        }
        DRAWN_BATCHES.fetch_add(draws, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::Vertex;

    // Apply just the scheduled writes to a persistent stand-in for GPU memory,
    // checking the entire visible buffer against a fresh upload each time.
    fn apply(cache: &mut GeometryCache, gpu: &mut Vec<u8>, frame: &Frame) -> u64 {
        let layout = Layout::new(frame);
        let dirty = cache.update(0, &layout, frame);
        assert!(dirty.start.is_multiple_of(4) && dirty.end.is_multiple_of(4));
        gpu.resize(layout.bytes as usize, 0xab);
        if let Some(size) = wgpu::BufferSize::new(dirty.end - dirty.start) {
            layout.pack(
                frame,
                dirty.start,
                &mut gpu[dirty.start as usize..dirty.end as usize],
            );
            record_upload(Layer::Hud, size);
        }
        let mut expected = vec![0; gpu.len()];
        layout.pack(frame, 0, &mut expected);
        assert_eq!(*gpu, expected);
        crate::render::layer_metrics()[Layer::Hud as usize].upload_bytes
    }

    #[test]
    fn upload_counts_exact_transformed_words_and_index_padding() {
        let mut cache = GeometryCache::default();
        let mut gpu = Vec::new();
        let mut frame = Frame {
            vertices: vec![bytemuck::Zeroable::zeroed(); 80],
            indices: vec![0, 40, 79],
            ..Default::default()
        };
        assert_eq!(apply(&mut cache, &mut gpu, &frame), 1608);
        frame.clip = Some([0., 0., 16., 16.]);
        assert_eq!(apply(&mut cache, &mut gpu, &frame), 0);
        frame.vertices[40].pos[0] = -0.0;
        assert_eq!(apply(&mut cache, &mut gpu, &frame), 4);
        frame.vertices[40].pos = [24., 16.];
        assert_eq!(apply(&mut cache, &mut gpu, &frame), 8);
        frame.indices.swap(1, 2);
        assert_eq!(apply(&mut cache, &mut gpu, &frame), 8);
        assert_eq!(apply(&mut cache, &mut gpu, &frame), 0);
    }

    #[test]
    fn slot_replacement_growth_shrink_and_uncached_uploads_invalidate_history() {
        let mut cache = GeometryCache::default();
        let mut gpu = Vec::new();
        let mut frame = Frame::default();
        frame.quad(TextureId::White, [[0.; 2]; 4], [[0.; 2]; 4], [255; 4]);
        assert_eq!(apply(&mut cache, &mut gpu, &frame), 92);
        frame.quad(TextureId::White, [[1.; 2]; 4], [[0.; 2]; 4], [128; 4]);
        assert_eq!(apply(&mut cache, &mut gpu, &frame), 104);
        frame.vertices.truncate(4);
        frame.indices.truncate(6);
        assert_eq!(apply(&mut cache, &mut gpu, &frame), 12);
        assert_eq!(
            apply(&mut GeometryCache::default(), &mut Vec::new(), &frame),
            92
        );

        let layout = Layout::new(&frame);
        assert_eq!(cache.update(CACHE_SLOTS, &layout, &frame), 0..92);
        assert_eq!(apply(&mut cache, &mut gpu, &frame), 92);
        frame.vertices.resize(65537, frame.vertices[0]);
        frame.indices[2] = 65536;
        assert_eq!(
            apply(&mut cache, &mut gpu, &frame),
            Layout::new(&frame).bytes
        );
        assert!(cache.source.capacity() <= CACHE_BYTES);
        frame.vertices.truncate(4);
        frame.indices[2] = 2;
        assert_eq!(apply(&mut cache, &mut gpu, &frame), 92);
    }

    #[test]
    fn upload_handles_odd_triangle_and_index_width_boundary() {
        let v = Vertex {
            pos: [3., 4.],
            uv: [0., 0.],
            color: [255; 4],
        };
        let mut frame = Frame {
            vertices: vec![v; 65536],
            indices: vec![0, 1, 65535],
            ..Default::default()
        };
        let layout = Layout::new(&frame);
        assert_eq!(layout.format, wgpu::IndexFormat::Uint16);
        let mut data = vec![255; layout.bytes as usize];
        layout.pack(&frame, 0, &mut data);
        let (vertices, indices) = data.split_at(layout.vertex_bytes as usize);
        assert_eq!(vertices, bytemuck::cast_slice::<_, u8>(&frame.vertices));
        assert_eq!(indices, bytemuck::cast_slice::<_, u8>(&[0u16, 1, 65535, 0]));
        frame.vertices.push(v);
        frame.indices[2] += 1;
        let layout = Layout::new(&frame);
        assert_eq!(layout.format, wgpu::IndexFormat::Uint32);
        data.resize(layout.bytes as usize, 0);
        layout.pack(&frame, 0, &mut data);
        assert_eq!(
            &data[layout.vertex_bytes as usize..],
            bytemuck::cast_slice::<_, u8>(&frame.indices)
        );
    }
}
