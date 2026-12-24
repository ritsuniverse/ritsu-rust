//! Local Mapperatorinator bridge, following Torii's MapperatorinatorRunner.
//! No worker or network request is started when a profile or editor opens.
mod setup;
use super::{err, local, Action, AUDIO};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::Duration,
};

type Result<T> = std::result::Result<T, String>;
const MODES: [&str; 4] = ["osu!", "taiko", "catch", "mania"];
const MODELS: [&str; 3] = ["v32", "v32-mini", "v31"];
const PYTHON: &str = if cfg!(windows) {
    ".venv/Scripts/python.exe"
} else {
    ".venv/bin/python"
};

#[derive(Clone)]
struct Parameters {
    mode: usize,
    model: usize,
    stars: f32,
    keys: u8,
    seed: Option<u32>,
    year: Option<u16>,
    hitsounds: bool,
    timing: bool,
}
impl Default for Parameters {
    fn default() -> Self {
        Self {
            mode: 0,
            model: 0,
            stars: 5.,
            keys: 4,
            seed: None,
            year: None,
            hitsounds: true,
            timing: false,
        }
    }
}
impl Parameters {
    // All paths here are generated names, relative to the checkout. Never put a
    // user-provided path through Hydra's override/interpolation grammar.
    fn args(&self, run: &str, track: &str) -> Vec<String> {
        let mut args = vec![
            "inference.py".into(),
            "--config-name".into(),
            MODELS[self.model].into(),
            format!("audio_path=\"{run}/{track}\""),
            format!("output_path=\"{run}/out\""),
            format!("gamemode={}", self.mode),
            "export_osz=true".into(),
            "device=cpu".into(),
            format!("difficulty={}", self.stars),
        ];
        if self.mode == 3 {
            args.push(format!("keycount={}", self.keys));
        }
        if let Some(seed) = self.seed {
            args.push(format!("seed={seed}"));
        }
        if let Some(year) = self.year {
            args.push(format!("year={year}"));
        }
        if !self.hitsounds {
            args.push("hitsounded=false".into());
        }
        if self.timing {
            args.push("super_timing=true".into());
        }
        args
    }
}
struct Task {
    cancel: Arc<AtomicBool>,
    progress: mpsc::Sender<&'static str>,
}
impl Task {
    fn check(&self) -> Result<()> {
        if self.cancel.load(Ordering::Relaxed) {
            Err("Cancelled".into())
        } else {
            Ok(())
        }
    }
    fn step(&self, label: &'static str) -> Result<()> {
        self.check()?;
        let _ = self.progress.send(label);
        Ok(())
    }
    fn execute(&self, command: &mut Command, cwd: &Path, label: &'static str) -> Result<()> {
        self.step(label)?;
        let log = tempfile::tempfile().map_err(err)?;
        let mut child = command
            .current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(log.try_clone().map_err(err)?)
            .spawn()
            .map_err(|e| format!("{label} · {e}"))?;
        loop {
            if let Some(status) = child.try_wait().map_err(err)? {
                if status.success() {
                    return self.check();
                }
                use std::io::{Read, Seek, SeekFrom};
                let mut log = log;
                let start = log.metadata().map_err(err)?.len().saturating_sub(1024);
                log.seek(SeekFrom::Start(start)).map_err(err)?;
                let mut tail = Vec::new();
                log.read_to_end(&mut tail).map_err(err)?;
                return Err(format!(
                    "{label} · {status}\n{}",
                    String::from_utf8_lossy(&tail)
                ));
            }
            if self.check().is_err() {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Cancelled".into());
            }
            thread::sleep(Duration::from_millis(150));
        }
    }
}
fn command(program: &Path, base: &Path, models: bool) -> Result<Command> {
    let mut cmd = Command::new(program);
    // Keep credentials, external pip indexes and user Python customisations out.
    cmd.env_clear();
    for var in [
        "SystemRoot",
        "WINDIR",
        "COMSPEC",
        "PATHEXT",
        "TEMP",
        "TMP",
        "TMPDIR",
        "LANG",
        "LC_ALL",
    ] {
        if let Some(value) = std::env::var_os(var) {
            cmd.env(var, value);
        }
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let paths = [
        base.join("bin"),
        base.join(PYTHON).parent().unwrap().to_owned(),
    ];
    cmd.env(
        "PATH",
        std::env::join_paths(paths.into_iter().chain(std::env::split_paths(&path))).map_err(err)?,
    )
    .env("HOME", base)
    .env("USERPROFILE", base)
    .env("HF_HOME", base.join("models"))
    .env("HF_HUB_DISABLE_IMPLICIT_TOKEN", "1")
    .env("HF_HUB_DISABLE_TELEMETRY", "1")
    .env("DO_NOT_TRACK", "1")
    .env("WANDB_MODE", "disabled")
    .env("PYTHON_MANAGER_AUTOMATIC_INSTALL", "false")
    .env("PYTHONNOUSERSITE", "1")
    .env("PYTHONUTF8", "1")
    .env(
        "PIP_CONFIG_FILE",
        if cfg!(windows) { "NUL" } else { "/dev/null" },
    )
    .env("PIP_DISABLE_PIP_VERSION_CHECK", "1")
    .env("PIP_NO_INPUT", "1")
    .env("PIP_KEYRING_PROVIDER", "disabled");
    if !models {
        cmd.env("HF_HUB_OFFLINE", "1")
            .env("TRANSFORMERS_OFFLINE", "1");
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    Ok(cmd)
}
fn installed(root: &Path) -> Option<PathBuf> {
    if !local(root) || !local(&root.join("current")) {
        return None;
    }
    let id = fs::read_to_string(root.join("current")).ok()?;
    if !id.starts_with("install-") || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return None;
    }
    let base = root.join(id);
    (local(&base) && local(&base.join("inference.py")) && base.join(PYTHON).is_file())
        .then_some(base)
}
fn prepare_track(audio: &Path, dir: &Path) -> Result<String> {
    let ext = audio
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase();
    if !AUDIO.contains(&ext.as_str()) || !audio.is_file() {
        return Err("Choose a local audio file".into());
    }
    let title: String = audio
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .chars()
        .filter(|c| c.is_alphanumeric() || " -_".contains(*c))
        .take(72)
        .collect();
    let title = title.trim();
    let track = format!("{}.{}", if title.is_empty() { "track" } else { title }, ext);
    fs::copy(audio, dir.join(&track)).map_err(err)?;
    Ok(track)
}
fn generate(
    root: &Path,
    audio: &Path,
    params: Parameters,
    models: bool,
    task: &Task,
) -> Result<PathBuf> {
    task.step("Preparing a local copy…")?;
    let base = installed(root).ok_or("Install Mapperatorinator first")?;
    let run = tempfile::Builder::new()
        .prefix("run-")
        .tempdir_in(&base)
        .map_err(err)?;
    let track = prepare_track(audio, run.path())?;
    let out = run.path().join("out");
    fs::create_dir(&out).map_err(err)?;
    let mut cmd = command(&base.join(PYTHON), &base, models)?;
    cmd.args(params.args(&run.path().file_name().unwrap().to_string_lossy(), &track));
    task.execute(
        &mut cmd,
        &base,
        if models {
            "Loading models and generating…"
        } else {
            "Generating offline…"
        },
    )?;
    task.check()?;
    save_output(root, &out)
}
fn save_output(root: &Path, out: &Path) -> Result<PathBuf> {
    if !local(out) {
        return Err("Invalid output directory".into());
    }
    let mut archives = walkdir::WalkDir::new(out)
        .max_depth(3)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.file_type().is_file()
                && e.path()
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("osz"))
        });
    let entry = archives.next().ok_or("No .osz produced")?;
    if archives.next().is_some()
        || !local(entry.path())
        || entry.metadata().map_err(err)?.len() > 256 << 20
    {
        return Err("Expected one local .osz under 256 MiB".into());
    }
    let mut archive =
        zip::ZipArchive::new(fs::File::open(entry.path()).map_err(err)?).map_err(err)?;
    if !(0..archive.len()).any(|i| {
        archive.by_index(i).is_ok_and(|f| {
            f.is_file()
                && f.enclosed_name()
                    .is_some_and(|p| p.extension().is_some_and(|s| s.eq_ignore_ascii_case("osu")))
        })
    }) {
        return Err("No beatmap in output".into());
    }
    drop(archive);
    let mut result = tempfile::Builder::new()
        .prefix("generated-")
        .suffix(".osz")
        .tempfile_in(root)
        .map_err(err)?;
    std::io::copy(&mut fs::File::open(entry.path()).map_err(err)?, &mut result).map_err(err)?;
    result.keep().map(|(_, path)| path).map_err(err)
}

pub(super) mod panel;
#[cfg(test)]
mod tests;
