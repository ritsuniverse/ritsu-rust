use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use eframe::egui_wgpu::{
    self, Callback, CallbackResources, CallbackTrait, MeshCallbackContext, MeshCallbackFrame,
    RenderState, ScreenDescriptor, wgpu,
};

use super::{Frame, TextureId};

static DRAWN_BATCHES: AtomicU64 = AtomicU64::new(0);

pub(super) fn drawn_batches() -> u64 {
    DRAWN_BATCHES.load(Ordering::Relaxed)
}

struct MeshBuffers {
    pipeline: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    uniform_group: wgpu::BindGroup,
    dithering: bool,
    slots: Vec<Buffers>,
    next_slot: usize,
    frame: MeshCallbackFrame,
}

struct Buffers {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
}

impl Buffers {
    fn new(device: &wgpu::Device, vertex_bytes: u64, index_bytes: u64) -> Self {
        Self {
            vertices: create_buffer(
                device,
                "ritsu vertices",
                vertex_bytes,
                wgpu::BufferUsages::VERTEX,
            ),
            indices: create_buffer(
                device,
                "ritsu indices",
                index_bytes,
                wgpu::BufferUsages::INDEX,
            ),
        }
    }

    fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, frame: &Frame) {
        let vertices = bytemuck::cast_slice(&frame.vertices);
        let indices = bytemuck::cast_slice(&frame.indices);
        if self.vertices.size() < vertices.len() as u64 {
            self.vertices = create_buffer(
                device,
                "ritsu vertices",
                vertices.len() as u64,
                wgpu::BufferUsages::VERTEX,
            );
        }
        if self.indices.size() < indices.len() as u64 {
            self.indices = create_buffer(
                device,
                "ritsu indices",
                indices.len() as u64,
                wgpu::BufferUsages::INDEX,
            );
        }
        queue.write_buffer(&self.vertices, 0, vertices);
        queue.write_buffer(&self.indices, 0, indices);
    }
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
        next_slot: 0,
        frame: MeshCallbackFrame::default(),
    });
}

pub(super) fn submit(painter: &egui::Painter, frame: Frame) {
    if frame.indices.is_empty() || frame.vertices.is_empty() || frame.batches.is_empty() {
        return;
    }
    painter.add(Callback::new_paint_callback(
        painter.ctx().screen_rect(),
        MeshCallback {
            frame,
            slot: AtomicUsize::new(usize::MAX),
        },
    ));
}

struct MeshCallback {
    frame: Frame,
    slot: AtomicUsize,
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
            queue.write_buffer(&buffers.uniform, 0, bytemuck::cast_slice(&uniform));
        }
        let slot = buffers.next_slot;
        buffers.next_slot += 1;
        if slot == buffers.slots.len() {
            buffers.slots.push(Buffers::new(
                device,
                std::mem::size_of_val(self.frame.vertices.as_slice()) as u64,
                std::mem::size_of_val(self.frame.indices.as_slice()) as u64,
            ));
        }
        buffers.slots[slot].upload(device, queue, &self.frame);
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
        pass.set_vertex_buffer(0, buffers.vertices.slice(..));
        pass.set_index_buffer(buffers.indices.slice(..), wgpu::IndexFormat::Uint32);
        let mut draws = 0;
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
                egui_wgpu::profiling_gpu::draw(
                    u64::from(batch.indices.end - batch.indices.start) / 3,
                );
                draws += 1;
            }
        }
        DRAWN_BATCHES.fetch_add(draws, Ordering::Relaxed);
    }
}
