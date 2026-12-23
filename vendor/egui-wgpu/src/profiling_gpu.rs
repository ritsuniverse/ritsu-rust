//! Ritsu instrumentation for a single native viewport. Read back at most 100 passes/s.
use std::{
    cell::RefCell,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::Instant,
};

#[derive(Default)]
struct State {
    enabled: bool,
    surface: SurfaceMetrics,
    draws: u64,
    triangles: u64,
    last: Option<Instant>,
    timer: Option<Arc<Timer>>,
}
thread_local! { static STATE:RefCell<State>=RefCell::default(); }

/// Called before painting the next frame. The GPU sample can arrive later than the draw counters.
pub fn collect(enabled: bool) -> (u64, u64, Option<f64>) {
    STATE.with_borrow_mut(|s| {
        if !enabled && s.enabled {
            *s = State::default();
        }
        s.enabled = enabled;
        let ns = s
            .timer
            .as_ref()
            .and_then(|t| {
                t.result
                    .try_update(Ordering::AcqRel, Ordering::Acquire, |v| {
                        if v == BUSY {
                            None
                        } else {
                            Some(0)
                        }
                    })
                    .ok()
            })
            .filter(|v| *v != 0);
        (
            std::mem::take(&mut s.draws),
            std::mem::take(&mut s.triangles),
            ns.map(|v| v as f64 / 1e6),
        )
    })
}
/// CPU durations of native calls, independent of deferred GPU timestamps.
#[derive(Clone, Copy, Default)]
#[allow(missing_docs)]
pub struct SurfaceMetrics {
    pub acquire_ms: f64,
    pub submit_ms: f64,
    pub present_ms: f64,
    pub texture_ms: f64,
    pub texture_uploads: u64,
    pub texture_upload_bytes: u64,
    pub presented: Option<Instant>,
}

pub(crate) fn record_surface(metrics: SurfaceMetrics) {
    STATE.with_borrow_mut(|s| s.surface = metrics);
}

/// Drain alongside collect() on the rendering thread.
pub fn surface_metrics() -> SurfaceMetrics {
    STATE.with_borrow_mut(|s| std::mem::take(&mut s.surface))
}

/// Whether the current viewport is gathering submission metrics.
pub fn enabled() -> bool {
    STATE.with_borrow(|s| s.enabled)
}

/// Record a native indexed draw issued by egui or an application callback.
pub fn draw(n: u64) {
    draws(1, n);
}

/// Account for all batches in a callback in one operation.
pub fn draws(count: u64, n: u64) {
    STATE.with_borrow_mut(|s| {
        if s.enabled {
            s.draws += count;
            s.triangles += n;
        }
    });
}
const BUSY: u64 = u64::MAX;
pub(crate) struct Timer {
    query: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    buffer: wgpu::Buffer,
    result: AtomicU64,
}
pub(crate) fn begin(device: &wgpu::Device) -> Option<Arc<Timer>> {
    STATE.with_borrow_mut(|s| {
        if !s.enabled
            || s.last.is_some_and(|t| t.elapsed().as_millis() < 10)
            || !device.features().contains(wgpu::Features::TIMESTAMP_QUERY)
        {
            return None;
        }
        let timer = s.timer.get_or_insert_with(|| {
            let make = |usage| {
                device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Ritsu pass timing"),
                    size: 16,
                    usage,
                    mapped_at_creation: false,
                })
            };
            use wgpu::BufferUsages as U;
            Arc::new(Timer {
                query: device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: None,
                    ty: wgpu::QueryType::Timestamp,
                    count: 2,
                }),
                resolve: make(U::QUERY_RESOLVE | U::COPY_SRC),
                buffer: make(U::COPY_DST | U::MAP_READ),
                result: AtomicU64::new(0),
            })
        });
        if timer.result.load(Ordering::Acquire) != 0 {
            return None;
        }
        s.last = Some(Instant::now());
        Some(timer.clone())
    })
}
impl Timer {
    pub(crate) fn writes(&self) -> wgpu::RenderPassTimestampWrites<'_> {
        wgpu::RenderPassTimestampWrites {
            query_set: &self.query,
            beginning_of_pass_write_index: Some(0),
            end_of_pass_write_index: Some(1),
        }
    }
    pub(crate) fn resolve(&self, e: &mut wgpu::CommandEncoder) {
        e.resolve_query_set(&self.query, 0..2, &self.resolve, 0);
        e.copy_buffer_to_buffer(&self.resolve, 0, &self.buffer, 0, 16);
    }
    pub(crate) fn read(self: &Arc<Self>, period: f32) {
        self.result.store(BUSY, Ordering::Release);
        let t = self.clone();
        self.buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |r| {
                let mut ns = 0;
                if r.is_ok() {
                    let bytes = t.buffer.slice(..).get_mapped_range();
                    let start = u64::from_le_bytes(bytes[..8].try_into().unwrap());
                    let end = u64::from_le_bytes(bytes[8..].try_into().unwrap());
                    drop(bytes);
                    t.buffer.unmap();
                    ns = (end.saturating_sub(start) as f64 * f64::from(period)) as u64;
                }
                t.result.store(ns, Ordering::Release);
            });
    }
}
