use super::*;
use flate2::{write::GzEncoder, Compression};
use serde::Serialize;
use std::{
    collections::{BTreeMap, VecDeque},
    fs::{self, File},
    io::{BufWriter, Write},
    sync::mpsc::Receiver,
};

#[derive(Default)]
struct Stats {
    render: RenderStats,
    layers: [[u64; 3]; 5],
    draws: u64,
    triangles: u64,
    gpu_sum: f64,
    gpu_max: f64,
    gpu_samples: u64,
    hist: BTreeMap<u64, u64>,
    textures: usize,
    texture_bytes: usize,
    loads: u64,
    samples_bytes: usize,
    n: u64,
    total: u64,
    over: u64,
    spikes: u64,
    update: f64,
    wait: f64,
    sim: f64,
    events: usize,
    ticks: usize,
    input: Option<f64>,
    queue: Option<f64>,
}
impl Stats {
    fn add(&mut self, r: &Row) {
        self.n += 1;
        self.render.add(r.surface, r.focused, r.dt as f64 / 1000.);
        self.render.audio_wait += r.audio_wait_ms;
        self.render.max_audio_wait = self.render.max_audio_wait.max(r.audio_wait_ms);
        self.textures = r.textures;
        self.loads = r.loads;
        self.texture_bytes = r.texture_bytes;
        self.samples_bytes = r.metrics.samples_bytes;
        self.total += r.dt;
        *self.hist.entry(r.dt).or_default() += 1;
        if r.scene.fps > 0 && r.dt * r.scene.fps as u64 > 1_000_000 {
            self.over += 1;
        }
        self.spikes += u64::from(r.dt >= 8000);
        let m = r.metrics;
        for (sum, l) in self.layers.iter_mut().zip(m.layers) {
            sum[0] += l.draws;
            sum[1] += l.triangles;
            sum[2] += l.upload_bytes;
        }
        self.draws += m.draws;
        self.triangles += m.triangles;
        if let Some(ms) = m.gpu_ms {
            self.gpu_sum += ms;
            self.gpu_max = self.gpu_max.max(ms);
            self.gpu_samples += 1;
        }
        self.update += r.update;
        self.wait += m.wait_ms;
        self.sim += m.worker_ms;
        self.ticks += m.ticks;
        self.events += m.events;
        if let Some(v) = m.input_to_ui {
            self.input = Some(v.max(self.input.unwrap_or_default()));
        }
        if let Some(v) = m.queue_max {
            self.queue = Some(v.max(self.queue.unwrap_or_default()));
        }
    }
    fn percentile(&self, p: f64) -> f64 {
        let mut rank = ((self.n - 1) as f64 * p).round_ties_even() as u64;
        for (&dt, &count) in &self.hist {
            if rank < count {
                return dt as f64 / 1000.;
            }
            rank -= count;
        }
        unreachable!()
    }
    fn low(&self, divisor: u64) -> f64 {
        let n = (self.n / divisor).max(1);
        let mut remaining = n;
        let mut time = 0;
        for (&dt, &count) in self.hist.iter().rev() {
            let take = count.min(remaining);
            time += take * dt;
            remaining -= take;
            if remaining == 0 {
                break;
            }
        }
        1e6 * n as f64 / time as f64
    }
    fn gpu_average(&self) -> Option<f64> {
        (self.gpu_samples > 0).then(|| self.gpu_sum / self.gpu_samples as f64)
    }
    fn layers(&self) -> [[f64; 3]; 5] {
        self.layers
            .map(|l| l.map(|v| v as f64 / self.n.max(1) as f64))
    }
    fn fps(&self) -> f64 {
        1e6 * self.n as f64 / self.total as f64
    }
    fn summary(&self, id: usize, scene: &Scene) -> serde_json::Value {
        let n = self.n as f64;
        serde_json::json!({"id":id,"context":scene,"render":self.render.summary(n),
        "audio_wait_ms":self.render.audio_wait/n,"max_audio_wait_ms":self.render.max_audio_wait,"frames":self.n,"avg_fps":self.fps(),
        "p50_ms":self.percentile(0.5),"p95_ms":self.percentile(0.95),"p99_ms":self.percentile(0.99),
        "max_ms":self.percentile(1.),"max_fps":1000./self.percentile(0.05),"p95_fps":1000./self.percentile(0.95),
        "low_1_fps":self.low(100),"low_01_fps":self.low(1000),"spikes":self.spikes,
        "over_budget":(scene.fps>0).then_some(self.over as f64/n),"update_ms":self.update/n,"limiter_ms":self.wait/n,"simulation_ms":self.sim/n,
        "layers":self.layers(),"draws_per_frame":self.draws as f64/n,"triangles_per_frame":self.triangles as f64/n,"gpu_samples":self.gpu_samples,"gpu_pass_ms":self.gpu_average(),"gpu_max_ms":(self.gpu_samples>0).then_some(self.gpu_max),
 "peak_input_to_ui_ms":self.input,"peak_queue_ms":self.queue,"events":self.events,"ticks":self.ticks})
    }
}

#[derive(Serialize)]
struct Point {
    render: serde_json::Value,
    audio_wait_ms: f64,
    max_audio_wait_ms: f64,
    markers: Vec<Marker>,
    layers: [[f64; 3]; 5],
    id: usize,
    second: u64,
    map_ms: f64,
    fps: f64,
    p99: f64,
    update: f64,
    wait: f64,
    sim: f64,
    spikes: u64,
    working_set: Option<u64>,
    textures: usize,
    texture_bytes: usize,
    loads: u64,
    samples_bytes: usize,
    draws: f64,
    triangles: f64,
    gpu_ms: Option<f64>,
    gpu_samples: u64,
    gpu_max_ms: Option<f64>,
    gpu: Option<String>,
    gpu_at_us: Option<u64>,
    core_mhz: Option<f64>,
    memory_mhz: Option<f64>,
}
type Segment = GzEncoder<BufWriter<File>>;
struct Trace<'a> {
    path: &'a Path,
    mode: CaptureMode,
    segment: Option<(u64, Segment)>,
    saved: u64,
    before: VecDeque<(usize, Row)>,
    until: u64,
    bytes: u64,
}
impl Trace<'_> {
    fn write(&mut self, id: usize, r: &Row) -> io::Result<()> {
        let index = r.at / 60_000_000;
        if self.segment.as_ref().is_none_or(|(i, _)| *i != index) {
            self.flush()?;
            let file = File::create_new(
                self.path
                    .join(format!("segment-{index:04}-{:010}.csv.gz", self.saved)),
            )?;
            let mut writer = GzEncoder::new(BufWriter::new(file), Compression::fast());
            writeln!(writer,"start_us,context,map_ms,frame_us,update_ms,limiter_ms,simulation_ms,ticks,events,queue_peak_ms,input_to_ui_ms,native,audio_buffer_ms,samples_bytes,dropped,texture_loads_total,draw_calls,triangles,gpu_pass_async_ms,focused,audio_wait_ms,acquire_ms,submit_ms,present_ms,presented_us,texture_ms,texture_uploads,texture_upload_bytes,geometry_upload_bytes")?;
            self.segment = Some((index, writer));
        }
        let m = r.metrics;
        let s = r.surface;
        let opt = |v: Option<f64>| v.map(|v| format!("{v:.4}")).unwrap_or_default();
        writeln!(
            self.segment.as_mut().unwrap().1,
            "{},{id},{:.2},{},{:.4},{:.4},{:.4},{},{},{},{},{},{:.3},{},{},{},{},{},{},{},{:.5},{:.5},{:.5},{:.5},{},{:.5},{},{},{}",
            r.at,
            r.map_ms,
            r.dt,
            r.update,
            m.wait_ms,
            m.worker_ms,
            m.ticks,
            m.events,
            opt(m.queue_max),
            opt(m.input_to_ui),
            m.native,
            m.buffer_ms,
            m.samples_bytes,
            r.dropped,
            r.loads,
            m.draws,
            m.triangles,
            opt(m.gpu_ms),
            r.focused, r.audio_wait_ms, s.acquire_ms, s.submit_ms, s.present_ms,
            r.presented_us.map(|t|t.to_string()).unwrap_or_default(),
            s.texture_ms,s.texture_uploads,s.texture_upload_bytes,
            m.layers.iter().map(|l|l.upload_bytes).sum::<u64>()
        )?;
        self.saved += 1;
        Ok(())
    }
    fn flush(&mut self) -> io::Result<()> {
        if let Some((_, w)) = self.segment.take() {
            let mut file = w.finish()?;
            file.flush()?;
            self.bytes += file.get_ref().metadata()?.len();
        }
        Ok(())
    }
    fn record(&mut self, id: usize, r: Row) -> io::Result<()> {
        if self.mode != CaptureMode::Spikes {
            return self.write(id, &r);
        }
        while self
            .before
            .front()
            .is_some_and(|(_, o)| o.at + o.dt + 10000 < r.at)
        {
            self.before.pop_front();
        }
        if r.dt >= 8000 {
            while let Some((i, old)) = self.before.pop_front() {
                self.write(i, &old)?;
            }
            self.until = r.at + r.dt + 10000;
        }
        if self.until > 0 && r.at <= self.until {
            self.write(id, &r)
        } else {
            self.before.push_back((id, r));
            Ok(())
        }
    }
}
struct Report {
    start: Instant,
    from_us: u64,
    until_us: u64,
    markers: Vec<Marker>,
    groups: Vec<(Arc<Scene>, Stats)>,
    timeline: Vec<Point>,
    second: u64,
    current: Stats,
    group: usize,
    map_ms: f64,
    dropped: u64,
    mode: CaptureMode,
    epoch: u128,
    gpu: bool,
}
impl Report {
    fn point(&mut self, stream: &mut BufWriter<File>, gpu: &system::Gpu) -> io::Result<()> {
        let stats = std::mem::take(&mut self.current);
        if stats.n == 0 {
            return Ok(());
        }
        let n = stats.n as f64;
        // The writer may lag behind the game. Don't assign a newer reading to an old scene.
        let reading = gpu.sample().and_then(|(at, line)| {
            let at = at.checked_duration_since(self.start)?.as_micros() as u64;
            (self.from_us <= at && at < self.until_us).then_some((at, line))
        });
        let frequency = |i| {
            reading
                .as_ref()?
                .1
                .split(',')
                .nth(i)?
                .trim()
                .parse::<f64>()
                .ok()
                .filter(|x| x.is_finite())
        };
        let point = Point {
            render: stats.render.summary(n),
            audio_wait_ms: stats.render.audio_wait / n,
            max_audio_wait_ms: stats.render.max_audio_wait,
            markers: std::mem::take(&mut self.markers),
            layers: stats.layers(),
            id: self.group,
            second: self.second,
            map_ms: self.map_ms,
            fps: stats.fps(),
            p99: stats.percentile(0.99),
            update: stats.update / n,
            wait: stats.wait / n,
            sim: stats.sim / n,
            spikes: stats.spikes,
            working_set: system::working_set(),
            textures: stats.textures,
            loads: stats.loads,
            texture_bytes: stats.texture_bytes,
            samples_bytes: stats.samples_bytes,
            draws: stats.draws as f64 / n,
            triangles: stats.triangles as f64 / n,
            gpu_ms: stats.gpu_average(),
            gpu_samples: stats.gpu_samples,
            gpu_max_ms: (stats.gpu_samples > 0).then_some(stats.gpu_max),
            core_mhz: frequency(1),
            memory_mhz: frequency(2),
            gpu_at_us: reading.as_ref().map(|(at, _)| *at),
            gpu: reading.map(|(_, line)| line),
        };
        serde_json::to_writer(&mut *stream, &point)?;
        writeln!(stream)?;
        stream.flush()?;
        self.timeline.push(point);
        Ok(())
    }
    fn save(&self, dir: &Path, saved: u64, state: &str) -> io::Result<()> {
        let rows: Vec<_> = self
            .groups
            .iter()
            .enumerate()
            .map(|(i, (scene, stats))| stats.summary(i, scene))
            .collect();
        let data = serde_json::json!({"version":3,"geometry_cache":ritsu_framework::render::geometry_cache_enabled(),"layer_names":["Background","Gameplay","HUD","Cursor","Other"],"layer_fields":["draws","triangles","upload_bytes"],"started_unix_ms":self.epoch,"mode":self.mode,"state":state,
            "gpu_requested":self.gpu,"saved_frames":saved,"dropped":self.dropped,"groups":rows,"timeline":self.timeline});
        let json = serde_json::to_string(&data)?;
        fs::write(dir.join("summary.json"), &json)?;
        // Map metadata is untrusted. Never let a title close the JSON script element.
        fs::write(
            dir.join("report.html"),
            include_str!("report.html").replacen("REPORT_DATA", &json.replace('<', "\\u003c"), 1),
        )
    }
}
pub(super) fn run(
    base: &Path,
    mode: CaptureMode,
    epoch: u128,
    start: Instant,
    enabled: bool,
    rx: Receiver<Row>,
) -> io::Result<String> {
    fs::create_dir_all(base)?;
    let name = format!("{mode:?}-{epoch}");
    let dir = base.join(&name);
    fs::create_dir(&dir)?;
    let gpu = system::Gpu::start(enabled);
    let mut stream = BufWriter::new(File::create(dir.join("timeline.jsonl"))?);
    let mut trace = Trace {
        path: &dir,
        mode,
        segment: None,
        saved: 0,
        before: VecDeque::new(),
        until: 0,
        bytes: 0,
    };
    let mut report = Report {
        start,
        from_us: 0,
        until_us: 0,
        markers: vec![],
        groups: vec![],
        timeline: vec![],
        second: 0,
        current: Stats::default(),
        group: 0,
        map_ms: 0.,
        dropped: 0,
        mode,
        epoch,
        gpu: enabled,
    };
    let mut checkpoint = 60;
    let mut state = "complete";
    let mut awaiting_present = false;
    for mut r in rx {
        let second = r.at / 1_000_000;
        let changed = report
            .groups
            .get(report.group)
            .is_none_or(|(s, _)| !Arc::ptr_eq(s, &r.scene) && s != &r.scene);
        if second != report.second || changed {
            report.point(&mut stream, &gpu)?;
            if second >= checkpoint {
                trace.flush()?;
                if trace.bytes >= 2 * 1024 * 1024 * 1024 {
                    state = "size limit";
                    break;
                }
                report.save(&dir, trace.saved, "recording")?;
                checkpoint = second + 60;
            }
            report.from_us = r.at;
            report.second = second;
            report.map_ms = r.map_ms;
            if changed {
                report.group = report
                    .groups
                    .iter()
                    .position(|(s, _)| s == &r.scene)
                    .unwrap_or_else(|| {
                        report.groups.push((r.scene.clone(), Stats::default()));
                        report.groups.len() - 1
                    });
            }
        }
        report.until_us = r.at + r.dt;
        report.dropped = r.dropped;
        // Surface acquisition can fail and skip presentation of the first draw.
        awaiting_present = (awaiting_present
            && matches!(r.scene.screen.as_str(), "Gameplay" | "Replay"))
            || r.markers.iter().any(|e| e.label == "first_draw");
        if awaiting_present {
            if let Some(at_us) = r.presented_us {
                awaiting_present = false;
                r.markers.push(Marker {
                    label: "first_present",
                    at_us,
                    duration_us: 0,
                });
            }
        }
        report.markers.append(&mut r.markers);
        report.current.add(&r);
        report.groups[report.group].1.add(&r);
        trace.record(report.group, r)?;
    }
    trace.flush()?;
    report.point(&mut stream, &gpu)?;
    report.save(&dir, trace.saved, state)?;
    Ok(format!("Saved {name} · {state}"))
}
