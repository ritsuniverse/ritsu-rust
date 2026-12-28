use super::*;
#[cfg(windows)]
pub fn working_set() -> Option<u64> {
    use windows_sys::Win32::System::{
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::GetCurrentProcess,
    };
    let mut m = PROCESS_MEMORY_COUNTERS {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    // The pseudo-handle is valid for this process and the buffer has exactly cb bytes.
    (unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m, m.cb) } != 0)
        .then_some(m.WorkingSetSize as u64)
}
#[cfg(not(windows))]
pub fn working_set() -> Option<u64> {
    None
}

#[derive(Default)]
pub struct Gpu {
    child: Option<std::process::Child>,
    reader: Option<JoinHandle<()>>,
    pub latest: Arc<std::sync::Mutex<Option<(Instant, String)>>>,
}
impl Gpu {
    #[cfg_attr(not(windows), allow(unused_mut, unused_variables))]
    pub fn start(enabled: bool) -> Self {
        let mut gpu = Self::default();
        #[cfg(windows)]
        if enabled {
            use std::{
                io::{BufRead, BufReader},
                os::windows::process::CommandExt,
                process::{Command, Stdio},
            };
            let Some(root) = std::env::var_os("SystemRoot") else {
                return gpu;
            };
            let Ok(mut child)=Command::new(PathBuf::from(root).join("System32/nvidia-smi.exe"))
            .args(["--id=0","--query-gpu=temperature.gpu,clocks.gr,clocks.mem,utilization.gpu,clocks_event_reasons.sw_thermal_slowdown,memory.used,pstate,power.draw,power.limit,enforced.power.limit,utilization.memory,clocks_event_reasons.sw_power_cap,clocks_event_reasons.hw_slowdown,clocks_event_reasons.hw_thermal_slowdown,clocks_event_reasons.hw_power_brake_slowdown,clocks_event_reasons.gpu_idle,clocks_event_reasons.applications_clocks_setting,clocks_event_reasons.sync_boost","--format=csv,noheader,nounits","--loop-ms=1000"])
            .creation_flags(0x08000000).stdin(Stdio::null()).stderr(Stdio::null()).stdout(Stdio::piped()).spawn() else{return gpu};
            let pipe = child.stdout.take().unwrap();
            gpu.child = Some(child);
            let latest = gpu.latest.clone();
            gpu.reader = std::thread::Builder::new()
                .name("gpu-samples".into())
                .spawn(move || {
                    for line in BufReader::new(pipe).lines().map_while(Result::ok) {
                        if line.split(',').count() == 18 {
                            *latest.lock().unwrap() = Some((Instant::now(), line));
                        }
                    }
                })
                .ok();
        }
        gpu
    }
    pub fn sample(&self) -> Option<(Instant, String)> {
        self.latest
            .lock()
            .unwrap()
            .as_ref()
            .filter(|(at, _)| at.elapsed() < Duration::from_secs(3))
            .cloned()
    }
}
impl Drop for Gpu {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}
