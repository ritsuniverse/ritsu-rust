//! Renderer-neutral, painter-ordered triangle stream. Positions are logical pixels,
//! colours are premultiplied sRGBA. All indices are absolute within one frame.
//! The host supplies the viewport, scissor and mapping from texture keys to resources.
mod bridge;
pub use eframe::egui_wgpu::profiling_gpu::SurfaceMetrics;
pub fn surface_metrics() -> SurfaceMetrics {
    #[cfg(all(windows, target_env = "msvc"))]
    if active_backend() == "Dx11" {
        return crate::dx11::SURFACE.take();
    }
    eframe::egui_wgpu::profiling_gpu::surface_metrics()
}

/// Fixed at first use for reproducible full-upload benchmark runs.
pub fn geometry_cache_enabled() -> bool {
    static ENABLED: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        std::env::var_os("RITSU_DISABLE_GEOMETRY_CACHE").as_deref() != Some("1".as_ref())
    });
    *ENABLED
}

pub(crate) mod wgpu;
pub use bridge::{Painter, set_renderer};

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [u8; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextureId {
    /// A solid white texel. Backends can bind their own constant texture.
    White,
    Managed(u64),
    User(u64),
}

#[derive(Debug)]
pub struct Batch {
    pub texture: TextureId,
    pub indices: std::ops::Range<u32>,
}

#[derive(Debug, Default)]
pub struct Frame {
    /// Logical left, top, right, bottom scissor for this ordered submission.
    pub clip: Option<[f32; 4]>,
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    pub batches: Vec<Batch>,
}

pub trait Renderer {
    fn submit(&self, frame: Frame);
}

impl Frame {
    // Never sort by texture. Overlapping translucent objects depend on submission order.
    fn finish(&mut self, texture: TextureId, start: u32) {
        let end = self.indices.len() as u32;
        if start == end {
            return;
        }
        if let Some(last) = self.batches.last_mut()
            && last.texture == texture
        {
            last.indices.end = end;
        } else {
            self.batches.push(Batch {
                texture,
                indices: start..end,
            });
        }
    }

    pub fn quad(
        &mut self,
        texture: TextureId,
        positions: [[f32; 2]; 4],
        uv: [[f32; 2]; 4],
        color: [u8; 4],
    ) {
        let base = self.vertices.len() as u32;
        let start = self.indices.len() as u32;
        self.vertices
            .extend(
                positions
                    .into_iter()
                    .zip(uv)
                    .map(|(pos, uv)| Vertex { pos, uv, color }),
            );
        self.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        self.finish(texture, start);
    }

    pub fn mesh(&mut self, texture: TextureId, vertices: &[Vertex], indices: &[u32]) {
        if indices.is_empty() {
            return;
        }
        assert!(
            indices.len().is_multiple_of(3)
                && indices.iter().all(|&i| (i as usize) < vertices.len())
        );
        let base = self.vertices.len() as u32;
        let start = self.indices.len() as u32;
        self.vertices.extend_from_slice(vertices);
        self.indices.extend(indices.iter().map(|&i| base + i));
        self.finish(texture, start);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layer {
    Background,
    Gameplay,
    Hud,
    Cursor,
    #[default]
    Other,
}

/// Native submissions only. Counts exclude egui meshes, textures and uniforms.
/// These are workload counters, not measurements of GPU execution time.
#[derive(Debug, Clone, Copy, Default)]
pub struct LayerMetrics {
    pub draws: u64,
    pub triangles: u64,
    pub upload_bytes: u64,
}

thread_local! {
    pub(crate) static METRICS: std::cell::RefCell<[LayerMetrics; 5]> = Default::default();
}

/// Drain on the render thread alongside render_metrics(), in Layer discriminant order.
pub fn layer_metrics() -> [LayerMetrics; 5] {
    METRICS.take()
}

pub(crate) static ADAPTER: std::sync::OnceLock<String> = std::sync::OnceLock::new();
pub fn adapter_name() -> &'static str {
    ADAPTER.get().map_or("Unknown", String::as_str)
}

pub(crate) static ACTIVE: std::sync::OnceLock<String> = std::sync::OnceLock::new();
pub fn active_backend() -> &'static str {
    ACTIVE.get().map_or("Unknown", String::as_str)
}
pub(crate) fn configure(
    config: &mut eframe::egui_wgpu::WgpuConfiguration,
    preference: ritsu_contracts::RendererPreference,
) {
    use eframe::{
        egui_wgpu::WgpuSetup,
        wgpu::{Backend, DeviceType},
    };
    use ritsu_contracts::RendererPreference::*;
    let wanted = match preference {
        Automatic | DirectX11 => return,
        Vulkan => Backend::Vulkan,
        DirectX12 => Backend::Dx12,
    };
    if let WgpuSetup::CreateNew(setup) = &mut config.wgpu_setup {
        // Keep every allowed API available for recovery if the selected API is absent.
        setup.native_adapter_selector = Some(std::sync::Arc::new(move |adapters, surface| {
            adapters
                .iter()
                .filter(|a| surface.is_none_or(|s| a.is_surface_supported(s)))
                .max_by_key(|a| {
                    let info = a.get_info();
                    let rank = match info.device_type {
                        DeviceType::DiscreteGpu => 3,
                        DeviceType::IntegratedGpu => 2,
                        DeviceType::Cpu => 0,
                        _ => 1,
                    };
                    (rank > 0, info.backend == wanted, rank)
                })
                .cloned()
                .ok_or_else(|| "No compatible graphics adapter".into())
        }));
    }
}
pub(crate) fn install(state: &eframe::egui_wgpu::RenderState) {
    let info = state.adapter.get_info();
    let _ = ADAPTER.set(info.name);
    let _ = ACTIVE.set(format!("{:?}", info.backend));
    wgpu::install(state)
}
pub fn drawn_batches() -> u64 {
    wgpu::drawn_batches()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_adjacent_textures_batch_and_indices_rebase() {
        let mut f = Frame::default();
        for id in [1, 1, 2, 1] {
            f.quad(TextureId::Managed(id), [[0.; 2]; 4], [[0.; 2]; 4], [255; 4]);
        }
        assert_eq!(
            f.batches
                .iter()
                .map(|b| b.indices.clone())
                .collect::<Vec<_>>(),
            [0..12, 12..18, 18..24]
        );
        assert_eq!(&f.indices[18..], &[12, 13, 14, 12, 14, 15]);
    }
}

/// Update a rectangular portion of a managed texture with a round-ended stroke.
/// Other backends and oversized patches fall back to the caller's CPU rasterizer.
pub fn stroke_patch(
    texture: egui::TextureId,
    region: [usize; 4],
    factor: f32,
    palette: &[egui::Color32],
    segments: impl Iterator<Item = (egui::Pos2, egui::Pos2)>,
) -> bool {
    #[cfg(all(windows, target_env = "msvc"))]
    {
        crate::dx11::queue_stroke(texture, region, factor, palette, segments)
    }
    #[cfg(not(all(windows, target_env = "msvc")))]
    {
        let _ = (texture, region, factor, palette, segments);
        false
    }
}

/// Allocate a stroke target before its first draw, so DX11 can write directly
/// into its own texture. Other renderers use ordinary partial uploads.
pub fn stroke_texture(ctx: &egui::Context, image: egui::ColorImage) -> egui::TextureHandle {
    let texture = ctx.load_texture("slider", image, egui::TextureOptions::LINEAR);
    #[cfg(all(windows, target_env = "msvc"))]
    crate::dx11::mark_stroke(texture.id());
    texture
}
