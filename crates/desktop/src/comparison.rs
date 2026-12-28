//! Run identical replay inputs in isolated, sequential native processes.
use super::*;
use serde_json::{json, Value};
use std::{
    fs, io,
    path::Path,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
type ResultOf<T> = Result<T, String>;
#[derive(Default)]
struct State {
    stop: AtomicBool,
    step: AtomicUsize,
}
#[derive(Default)]
pub(super) struct Comparison {
    state: Arc<State>,
    worker: Option<thread::JoinHandle<ResultOf<PathBuf>>>,
    latest: Option<PathBuf>,
    count: usize,
}
impl Comparison {
    pub fn running(&self) -> bool {
        self.worker.is_some()
    }
}
impl Drop for Comparison {
    fn drop(&mut self) {
        self.state.stop.store(true, Ordering::Release);
        if let Some(job) = self.worker.take() {
            let _ = job.join();
        }
    }
}
struct Plan {
    root: PathBuf,
    selected: Option<(PathBuf, Option<PathBuf>)>,
    skin: Option<PathBuf>,
    repeat: bool,
    dx11: bool,
    gpu: bool,
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn validate(first: &Value, r: &Value) -> ResultOf<()> {
    if r["verified"] != true || r["fps"].as_f64().is_none_or(|v| v <= 0.) {
        return Err("Replay verification failed".into());
    }
    for key in [
        "map_id",
        "replay_frames",
        "width",
        "height",
        "adapter",
        "skin",
        "score",
        "combo",
        "judgements",
        "replay_id",
    ] {
        if r[key].is_null() || r[key] != first[key] {
            return Err(format!("Runs differ ({key}). See individual JSON files."));
        }
    }
    Ok(())
}

fn execute(plan: Plan, state: &State) -> ResultOf<PathBuf> {
    if !cfg!(windows) {
        return Err("DirectX 12 requires Windows".into());
    }
    let dir = plan.root.join(format!(
        "Compare-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
    ));
    fs::create_dir_all(&plan.root).map_err(err)?;
    fs::create_dir(&dir).map_err(err)?;
    let mut runs = Vec::<Value>::new();
    let order = if plan.dx11 && plan.repeat {
        &["vulkan", "dx12", "dx11", "dx11", "dx12", "vulkan"][..]
    } else if plan.dx11 {
        &["vulkan", "dx12", "dx11"][..]
    } else if plan.repeat {
        &["vulkan", "dx12", "dx12", "vulkan"][..]
    } else {
        &["vulkan", "dx12"][..]
    };
    let gpu = profiler::system::Gpu::start(plan.gpu);
    for (i, &api) in order.iter().enumerate() {
        if state.stop.load(Ordering::Acquire) {
            return Err("Cancelled".into());
        }
        state.step.store(i + 1, Ordering::Release);
        let out = dir.join(format!("{}-{api}.json", i + 1));
        let log = dir.join(format!("{}-{api}.log", i + 1));
        let mut cmd = Command::new(std::env::current_exe().map_err(err)?);
        cmd.args(["--benchmark-worker", api])
            .arg(&out)
            .env_remove("RITSU_BENCH_SKIN")
            .env_remove("RITSU_SMOKE_FRAMES")
            .stdin(Stdio::null())
            .stderr(fs::File::create_new(&log).map_err(err)?);
        if let Some(skin) = &plan.skin {
            cmd.env("RITSU_BENCH_SKIN", skin);
        }
        if let Some((map, replay)) = &plan.selected {
            cmd.arg(map);
            if let Some(record) = replay {
                cmd.arg(record);
            }
        }
        let mut child = cmd.spawn().map_err(err)?;
        let began = Instant::now();
        let mut samples = vec![];
        let mut previous = None;
        loop {
            match child.try_wait() {
                Ok(Some(exit)) => {
                    if !exit.success() {
                        let msg = fs::read_to_string(&log).unwrap_or_default();
                        let why = msg
                            .lines()
                            .last()
                            .unwrap_or("Interrupted")
                            .chars()
                            .take(180)
                            .collect::<String>();
                        return Err(format!("{api} stopped ({exit}). {why}"));
                    }
                    break;
                }
                Ok(None) if !state.stop.load(Ordering::Acquire) => {}
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("Benchmark cancelled".into());
                }
            }
            if plan.gpu {
                let latest = gpu.latest.lock().unwrap().clone();
                if let Some((at, line)) = latest {
                    if at >= began && previous != Some(at) {
                        previous = Some(at);
                        let cols: Vec<_> = line.split(',').map(str::trim).collect();
                        if cols.len() == 18 {
                            let num = |n: usize| cols[n].parse::<f64>().ok();
                            samples.push(json!({"second":at.duration_since(began).as_secs_f64(),"temp":num(0),"core":num(1),"memory":num(2),"gpu":num(3),"thermal":cols[4],"pstate":cols[6],"watts":num(7),"memory_active":num(10)}));
                        }
                    }
                }
            }
            thread::sleep(Duration::from_millis(100));
        }
        let mut r: Value = serde_json::from_slice(&fs::read(&out).map_err(err)?).map_err(err)?;
        validate(runs.first().unwrap_or(&r), &r)?;
        r["nvidia"] = json!(samples);
        runs.push(r);
    }
    let summary = json!({"runs":runs,"gpu_requested":plan.gpu, "recorded":plan.selected.is_some_and(|(_,r)|r.is_some())});
    let data = serde_json::to_string(&summary).map_err(err)?;
    fs::write(dir.join("summary.json"), &data).map_err(err)?;
    fs::write(
        dir.join("report.html"),
        include_str!("comparison.html").replacen("BENCH_DATA", &data.replace('<', "\\u003c"), 1),
    )
    .map_err(err)?;
    Ok(dir)
}

pub fn cli() -> ResultOf<()> {
    let mut args = std::env::args_os().skip(2);
    let root = PathBuf::from(args.next().ok_or("Pass an output folder")?);
    let mut plan = Plan {
        root,
        selected: None,
        repeat: false,
        dx11: false,
        gpu: false,
        skin: None,
    };
    while let Some(flag) = args.next() {
        match flag.to_str() {
            Some("--dx11") =>plan.dx11=true,
 Some("--repeat") => plan.repeat = true,
            Some("--nvidia") => plan.gpu = true,
            Some("--skin") => plan.skin = Some(args.next().ok_or("Missing skin")?.into()),
            Some("--map") => plan.selected = Some((args.next().ok_or("Missing map")?.into(), None)),
            Some("--replay") => {
                plan.selected = Some((
                    args.next().ok_or("Missing .osu file")?.into(),
                    Some(args.next().ok_or("Missing v2/v3 replay")?.into()),
                ))
            }
            _ => {
                return Err(
                    "Expected --dx11, --repeat, --nvidia, --skin PATH, --map MAP or --replay MAP RECORD"
                        .into(),
                )
            }
        }
    }
    println!("{}", execute(plan, &State::default())?.display());
    Ok(())
}

impl App {
    pub fn comparison_command(&mut self, cmd: ProfileAction) {
        let status = self.ui.profiler_status();
        let root = self.lib.dir.join("profiles/benchmark");
        match cmd {
            ProfileAction::CancelComparison => {
                self.comparison.state.stop.store(true, Ordering::Release)
            }
            ProfileAction::OpenComparison => {
                let dir = self.comparison.latest.as_deref().unwrap_or(&root);
                if let Err(e) = open(dir) {
                    status.comparison_message = err(e)
                }
            }
            ProfileAction::Compare {
                selected,
                recorded,
                repeat,
                gpu,
            } if !self.comparison.running() && status.active.is_none() && !status.exporting => {
                let selection = if selected {
                    if recorded && !self.lib.has(self.selected) {
                        status.comparison_message = "No local replay on this difficulty".into();
                        return;
                    }
                    let Some(mut map) = self.lib.files.get(self.selected).cloned() else {
                        status.comparison_message = "Select a map first".into();
                        return;
                    };
                    if let Some(store) = self.lib.linked_for(self.selected) {
                        match store.resolve(&map) {
                            Ok(path) => map = path,
                            Err(e) => {
                                status.comparison_message = e;
                                return;
                            }
                        }
                    }
                    Some((
                        map,
                        recorded.then(|| self.lib.path(&self.lib.ids[self.selected])),
                    ))
                } else {
                    None
                };
                let skin = fs::read_to_string(self.lib.dir.join("skin.txt"))
                    .ok()
                    .filter(|s| !s.trim().is_empty())
                    .map(|s| PathBuf::from(s.trim()));
                let plan = Plan {
                    root,
                    selected: selection,
                    dx11: cfg!(all(windows, target_env = "msvc")),
                    skin,
                    repeat,
                    gpu,
                };
                let state = Arc::new(State::default());
                self.comparison.state = state.clone();
                self.comparison.count =
                    (if plan.dx11 { 3 } else { 2 }) * (if repeat { 2 } else { 1 });
                match thread::Builder::new()
                    .name("renderer-comparison".into())
                    .spawn(move || execute(plan, &state))
                {
                    Ok(job) => {
                        self.comparison.worker = Some(job);
                        status.comparing = true;
                        status.comparison_message = "Starting…".into();
                    }
                    Err(e) => status.comparison_message = err(e),
                }
            }
            _ => {}
        }
    }
    pub fn comparison_poll(&mut self, ctx: &Context) {
        let status = self.ui.profiler_status();
        let Some(job) = self.comparison.worker.as_ref() else {
            return;
        };
        if job.is_finished() {
            status.comparing = false;
            status.comparison_message = match self.comparison.worker.take().unwrap().join() {
                Ok(Ok(path)) => {
                    self.comparison.latest = Some(path);
                    "Comparison ready. Open report.html in the results folder.".into()
                }
                Ok(Err(e)) => e,
                Err(_) => "Comparison failed".into(),
            };
        } else {
            let n = self.comparison.state.step.load(Ordering::Acquire);
            status.comparison_message = format!(
                "Run {n} of {} · Esc in the replay cancels",
                self.comparison.count
            );
            ctx.request_repaint_after(Duration::from_millis(500));
        }
    }
}
#[cfg(windows)]
fn open(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    Command::new("explorer.exe")
        .arg(std::path::absolute(dir)?)
        .spawn()
        .map(|_| ())
}
#[cfg(not(windows))]
fn open(_: &Path) -> io::Result<()> {
    Err(io::Error::other("Windows only"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comparison_rejects_mismatched_runs() {
        let r = json!({"fps":100,"verified":true,"map_id":"a","replay_frames":1,"width":1,"height":1,"adapter":"same","skin":"test","score":0,"combo":0,"judgements":2,"replay_id":"test"});
        assert!(validate(&r, &r).is_ok());
        for k in ["adapter", "score", "width", "replay_id", "verified"] {
            let mut b = r.clone();
            b[k] = json!("changed");
            assert!(validate(&r, &b).is_err());
        }
    }
}
