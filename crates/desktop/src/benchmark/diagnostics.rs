use super::{
    profiler::{system::Gpu, RenderStats},
    Instant, Samples,
};
use serde_json::{json, Value};

#[derive(Default)]
pub(super) struct Diagnostics {
    pub(super) current: RenderStats,
    gpu: Gpu,
    elapsed_ms: f64,
    windows: Vec<Snapshot>,
}

#[derive(Default)]
struct Snapshot {
    render: RenderStats,
    until_ms: f64,
    prepare_ms: f64,
    gpu_sum: f64,
    gpu_samples: usize,
    upload_bytes: u64,
    nvidia: Option<(f64, String)>,
}

impl Diagnostics {
    pub(super) fn requested() -> Option<Self> {
        let enabled = |name: &str| std::env::var_os(name).as_deref() == Some("1".as_ref());
        let nvidia = enabled("RITSU_BENCH_NVIDIA");
        (nvidia || enabled("RITSU_BENCH_DIAGNOSTICS")).then(|| Self {
            gpu: Gpu::start(nvidia),
            ..Self::default()
        })
    }

    // Snapshot existing cumulative counters at the same boundaries as report().
    // No driver calls, JSON formatting or waiting for the reader in the render loop.
    pub(super) fn observe(&mut self, samples: &Samples, origin: Instant, last: bool) {
        self.elapsed_ms += samples.intervals.last().unwrap();
        let from = self.windows.last().map_or(0., |s| s.until_ms);
        if self.elapsed_ms - from < 1000. && !last {
            return;
        }
        let nvidia = self.gpu.latest.try_lock().ok().and_then(|latest| {
            let (at, line) = latest.as_ref()?;
            let at_ms = at.checked_duration_since(origin)?.as_secs_f64() * 1000.;
            (at_ms > from && at_ms <= self.elapsed_ms).then(|| (at_ms, line.clone()))
        });
        self.windows.push(Snapshot {
            render: std::mem::take(&mut self.current),
            until_ms: self.elapsed_ms,
            prepare_ms: samples.prepare_ms,
            gpu_sum: samples.gpu_sum,
            gpu_samples: samples.gpu_samples,
            upload_bytes: samples.layers.iter().map(|layer| layer[2]).sum(),
            nvidia,
        });
    }

    pub(super) fn report(&self, index: usize, intervals: &[f64]) -> Value {
        let start = Snapshot::default();
        let before = index.checked_sub(1).map_or(&start, |i| &self.windows[i]);
        let after = &self.windows[index];
        let count = intervals.len() as f64;
        let samples = after.gpu_samples - before.gpu_samples;
        // The slowest 1% uses the same ceiling convention as the full run.
        let mut sorted = intervals.to_vec();
        sorted.sort_unstable_by(f64::total_cmp);
        let slow = &sorted[sorted.len() - sorted.len().div_ceil(100)..];
        json!({
            "render": after.render.summary(count),
            "frames": intervals.len(),
            "max_ms": sorted.last(),
            "low_1_fps": 1000. * slow.len() as f64 / slow.iter().sum::<f64>(),
            "cpu_prepare_ms": (after.prepare_ms - before.prepare_ms) / count,
            "gpu_samples": samples,
            "gpu_ms": (samples != 0).then(|| (after.gpu_sum - before.gpu_sum) / samples as f64),
            "upload_bytes_per_frame": (after.upload_bytes - before.upload_bytes) as f64 / count,
            "nvidia": after.nvidia.as_ref().and_then(|(ms, line)| parse(*ms, line)),
        })
    }
}

// Column order is defined by profiler::system::Gpu (Windows GPU 0, whole device).
fn parse(at_ms: f64, line: &str) -> Option<Value> {
    let c: Vec<_> = line.split(',').map(str::trim).collect();
    if c.len() != 18 {
        return None;
    }
    let num = |i: usize| c[i].parse::<f64>().ok();
    let active = |i: usize| match c[i] {
        "Active" => Some(true),
        "Not Active" => Some(false),
        _ => None,
    };
    Some(json!({
        "at_ms": at_ms, "temperature_c": num(0), "core_mhz": num(1), "memory_mhz": num(2),
        "gpu_pct": num(3), "pstate": c[6], "watts": num(7), "power_limit_w": num(8),
        "enforced_limit_w": num(9), "memory_active_pct": num(10),
        "reasons": {
            "sw_thermal": active(4), "sw_power_cap": active(11),
            "hw_slowdown": active(12), "hw_thermal": active(13), "hw_power_brake": active(14),
            "gpu_idle": active(15), "applications_clocks": active(16), "sync_boost": active(17)
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn aligns_cumulative_counters_and_rejects_stale_gpu_readings() {
        let mut d = Diagnostics::default();
        let origin = Instant::now();
        let line = "75, 1200, 6000, 54, Active, 1700, P0, 40.5, 65, N/A, 23, Not Active, N/A, Not Active, Active, Not Active, Not Active, Not Active";
        *d.gpu.latest.lock().unwrap() = Some((origin + Duration::from_millis(800), line.into()));
        let mut s = Samples {
            intervals: vec![501.],
            ..Samples::default()
        };
        d.current.add(
            ritsu_framework::render::SurfaceMetrics {
                acquire_ms: 2.,
                submit_ms: 0.4,
                present_ms: 1.,
                texture_upload_bytes: 4096,
                texture_uploads: 2,
                presented: Some(origin),
                ..Default::default()
            },
            false,
            501.,
        );
        d.observe(&s, origin, false);
        assert!(d.windows.is_empty());
        s.intervals.push(500.);
        s.gpu_sum = 1.;
        s.gpu_samples = 2;
        s.prepare_ms = 8.;
        s.layers[0][2] = 50;
        s.layers[4][2] = 150;
        d.observe(&s, origin, false);
        let first = d.report(0, &s.intervals);
        assert_eq!(first["cpu_prepare_ms"], 4.);
        assert_eq!(first["render"]["acquire_ms"], 1.);
        assert_eq!(first["render"]["submit_ms"], 0.2);
        assert_eq!(first["render"]["present_ms"], 0.5);
        assert_eq!(first["render"]["presented_frames"], 1);
        assert_eq!(first["render"]["texture_upload_bytes_per_frame"], 2048.);
        assert_eq!(first["render"]["unfocused_ms"], 501.);
        assert_eq!(first["gpu_ms"], 0.5);
        assert_eq!(first["upload_bytes_per_frame"], 100.);
        let g = &first["nvidia"];
        assert_eq!(g["at_ms"], 800.);
        assert_eq!(g["core_mhz"], 1200.);
        assert_eq!(g["watts"], 40.5);
        assert_eq!(g["reasons"]["hw_power_brake"], true);
        assert_eq!(g["reasons"]["sw_power_cap"], false);
        assert!(g["reasons"]["hw_slowdown"].is_null());
        s.intervals.push(10.);
        s.prepare_ms += 1.;
        s.layers[4][2] += 12;
        d.observe(&s, origin, true);
        let tail = d.report(1, &s.intervals[2..]);
        assert!(tail["nvidia"].is_null());
        assert_eq!(tail["render"]["texture_upload_bytes"], 0);
        assert_eq!(tail["render"]["unfocused_frames"], 0);
        assert!(tail["gpu_ms"].is_null());
        assert_eq!(tail["low_1_fps"], 100.);
        assert_eq!(tail["cpu_prepare_ms"], 1.);
        assert_eq!(tail["upload_bytes_per_frame"], 12.);
        assert!(parse(0., "truncated").is_none());
    }
}
