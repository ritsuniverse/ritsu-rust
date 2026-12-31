use super::{
    live_logic::{self, Dispatch},
    App, Screen,
};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    sync::mpsc::{self, Receiver},
    time::{Duration, SystemTime},
};

const SESSION: &str = "RITSU_LIVE_SESSION";
const RESOURCES: &str = "RITSU_LIVE_RESOURCES";
const TARGET: &str = "RITSU_LIVE_TARGET";

/// Keep the launcher separate from Cargo's output (Windows locks running executables).
pub(super) fn supervise() -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let session = dir.path();
    let mut binary = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut target = std::env::current_dir()
        .map_err(|e| e.to_string())?
        .join("target");
    if binary.starts_with(target.join("live")) {
        target.push("standby");
    }
    let resources = binary
        .parent()
        .ok_or("Missing launcher directory")?
        .to_owned();
    let marker = session.join("restart.json");
    loop {
        let status = Command::new(&binary)
            .args(std::env::args_os().skip(1))
            .env(SESSION, session)
            .env(TARGET, &target)
            .env(RESOURCES, &resources)
            .status()
            .map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(format!("Development client exited with {status}"));
        }
        if !marker.exists() {
            return Ok(());
        }
        fs::rename(&marker, session.join("resume.json")).map_err(|e| e.to_string())?;
        binary = session.join(format!("client{}", std::env::consts::EXE_SUFFIX));
        fs::rename(
            session.join(format!("next{}", std::env::consts::EXE_SUFFIX)),
            &binary,
        )
        .map_err(|e| e.to_string())?;
    }
}

/// Reloads run a fresh executable in a temporary directory. Keep using
/// the launcher’s bundled resources, including with a pre-update supervisor.
pub(super) fn resources(exe: &Path) -> Option<PathBuf> {
    let dir = session()?;
    if exe.parent()? != dir {
        return None;
    }
    std::env::var_os(RESOURCES)
        .or_else(|| std::env::var_os(TARGET))
        .map(PathBuf::from)
}

pub(super) fn session() -> Option<PathBuf> {
    std::env::var_os(SESSION).map(PathBuf::from)
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Resume {
    home: bool,
    map: Option<String>,
    mods: bool,
}

fn safe(app: &App) -> bool {
    app.screen == Screen::Select
        && !app.unsaved
        && !app.ui.settings_open()
        && app.launch.is_none()
        && app.editor.is_none()
        && app.playtest.is_none()
        && app.practice.is_none()
        && app.mania.is_none()
        && app.catch.is_none()
        && app.workshop.is_none()
        && app.transfer.is_none()
        && !app.files.busy()
        && !app.loader.pending()
        && !app.link.busy()
        && !app.catalogue_busy()
}

type Snapshot = BTreeMap<PathBuf, (SystemTime, u64)>;

fn snapshot(root: &Path) -> io::Result<Snapshot> {
    let mut files = Snapshot::new();
    for dir in [
        "crates",
        "vendor",
        ".cargo",
        "Cargo.toml",
        "Cargo.lock",
        "rust-toolchain.toml",
    ] {
        let path = root.join(dir);
        if !path.try_exists()? {
            continue;
        }
        for entry in walkdir::WalkDir::new(path).into_iter().filter_entry(|e| {
            !matches!(
                e.file_name().to_str(),
                Some("target" | ".git" | "node_modules")
            )
        }) {
            let entry = entry?;
            if !entry.file_type().is_file() {
                continue;
            }
            let relative = entry.path().strip_prefix(root).unwrap();
            if [
                "crates/client/src/visuals.rs",
                "crates/client/assets/menu/motion.json",
                "crates/client/assets/menu/silk.png",
                "crates/client/assets/menu/circle.png",
            ]
            .iter()
            .any(|p| relative == Path::new(p))
            {
                continue;
            }
            let metadata = entry.metadata()?;
            files.insert(relative.to_owned(), (metadata.modified()?, metadata.len()));
        }
    }
    Ok(files)
}

type Values = Vec<(usize, Vec<u64>)>;
type Patch = (Values, Option<Dispatch>, Vec<usize>);
type Backend = (
    &'static [u8],
    fn(&[(usize, Vec<u64>)], Option<Dispatch>, &[usize]),
);
// The development generator supplies the matching slot map and writer together.
const LIVE: Option<Backend> = None;

fn tool() -> PathBuf {
    PathBuf::from("target/live-tools/debug")
        .join(format!("ritsu-live-edit{}", std::env::consts::EXE_SUFFIX))
}

fn command_for(program: &Path) -> Command {
    #[allow(unused_mut)]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command
}

fn try_patch(session: &Path, base: &Snapshot, now: &Snapshot) -> Option<Patch> {
    if LIVE.is_none() || base.keys().ne(now.keys()) {
        return None;
    }
    let changed = now
        .iter()
        .filter(|(path, stamp)| base.get(*path) != Some(*stamp))
        .map(|(path, _)| path);
    let output = command_for(&tool())
        .arg("patch")
        .arg(session.join("values.json"))
        .args(changed)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let (values, arms, changed): (Values, String, Vec<usize>) =
        serde_json::from_slice(&output.stdout).ok()?;
    let logic = if arms.is_empty() {
        None
    } else {
        match live_logic::compile(&arms) {
            Ok(code) => Some(code),
            Err(error) => {
                // A new dependency on the rest of the crate needs the Cargo path.
                eprintln!("Isolated function compilation failed, checking workspace: {error}");
                return None;
            }
        }
    };
    Some((values, logic, changed))
}

fn build(target: &Path, session: &Path) -> Result<(), String> {
    // Workspace-relative paths can give instrumented and regular crates
    // identical Cargo fingerprints. Never share outputs with normal tests.
    let isolated = target.join("live-build");
    let target = if LIVE.is_some() {
        isolated.as_path()
    } else {
        target
    };
    let mut command = command_for(Path::new("cargo"));
    command.arg("build");
    if LIVE.is_some() {
        let out = command_for(&tool())
            .args(["prepare", "target/live-src"])
            .output()
            .map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).into_owned());
        }
        command.args(["--manifest-path", "target/live-src/Cargo.toml"]);
    }
    let output = command
        .args([
            "--message-format=short",
            "--locked",
            "--profile",
            "live",
            "-p",
            "ritsu-desktop",
            "--bin",
            "ritsu-desktop",
            "--target-dir",
        ])
        .arg(target)
        .env_remove(SESSION)
        .env_remove(TARGET)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        let log = String::from_utf8_lossy(&output.stderr);
        eprintln!("{log}");
        let start = log.find("error").unwrap_or(0);
        return Err(log[start..].lines().take(7).collect::<Vec<_>>().join("\n"));
    }
    let suffix = std::env::consts::EXE_SUFFIX;
    fs::copy(
        target.join("live").join(format!("ritsu-desktop{suffix}")),
        session.join(format!("next{suffix}")),
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

enum State {
    Idle,
    Patch(Patch),
    Building,
    Ready,
    Offered,
    Accepted,
    Error(String),
    Closing,
}

pub(super) struct Watcher {
    session: PathBuf,
    results: Receiver<State>,
    state: State,
    resume: Option<Resume>,
}

impl Watcher {
    pub fn new(session: PathBuf) -> Result<Self, String> {
        let path = session.join("resume.json");
        let resume = if path.exists() {
            let bytes = fs::read(&path).map_err(|e| e.to_string())?;
            fs::remove_file(path).map_err(|e| e.to_string())?;
            Some(serde_json::from_slice(&bytes).map_err(|e| e.to_string())?)
        } else {
            None
        };
        let target = PathBuf::from(std::env::var_os(TARGET).ok_or("Missing live target")?);
        let (tx, results) = mpsc::channel();
        let dir = session.clone();
        let root = std::env::current_dir().map_err(|e| e.to_string())?;
        let mut last = snapshot(&root).map_err(|e| e.to_string())?;
        let base = last.clone();
        if let Some((index, _)) = LIVE {
            fs::write(session.join("values.json"), index).map_err(|e| e.to_string())?;
        }
        std::thread::Builder::new()
            .name("workspace-reload".into())
            .spawn(move || {
                let mut dirty = false;
                loop {
                    std::thread::sleep(Duration::from_millis(450));
                    let Ok(current) = snapshot(&root) else {
                        continue;
                    };
                    if current != last {
                        last = current;
                        dirty = true;
                        if tx.send(State::Building).is_err() {
                            break;
                        }
                    } else if dirty {
                        let result = if let Some(values) = try_patch(&dir, &base, &last) {
                            State::Patch(values)
                        } else {
                            match build(&target, &dir) {
                                Ok(()) => State::Ready,
                                Err(e) => State::Error(e),
                            }
                        };
                        if snapshot(&root).as_ref().ok() != Some(&last) {
                            continue;
                        }
                        dirty = false;
                        if tx.send(result).is_err() {
                            break;
                        }
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            session,
            results,
            state: State::Idle,
            resume,
        })
    }

    pub fn frame(&mut self, ctx: &egui::Context, app: &mut App) {
        if !app.link.busy() && !app.loader.pending() {
            if let Some(resume) = self.resume.take() {
                if let Some(id) = resume.map {
                    if let Some(i) = app.lib.ids.iter().position(|v| v == &id) {
                        if app.lib.select_cover(i).is_ok() {
                            app.selected = i;
                        }
                    }
                }
                if !resume.home {
                    app.ui.reveal_map();
                }
                if resume.mods {
                    app.ui.open_mods();
                }
            }
        }
        if matches!(self.state, State::Closing) {
            return;
        }
        for result in self.results.try_iter() {
            app.ui.reload_ready(false);
            self.state = result;
        }
        if let State::Patch((values, logic, changed)) = &self.state {
            if let Some((_, apply)) = LIVE {
                apply(values, logic.clone(), changed);
                let kind = if logic.is_some() {
                    "functions"
                } else {
                    "values"
                };
                eprintln!("Ritsu applied live Rust {kind} without restart");
                ctx.request_repaint();
            }
            self.state = State::Idle;
        }
        let requested = app.ui.take_reload_request();
        if matches!(self.state, State::Ready) && safe(app) {
            app.ui.reload_ready(true);
            self.state = State::Offered;
        } else if matches!(self.state, State::Offered) && requested {
            self.state = State::Accepted;
        }
        if matches!(self.state, State::Accepted)
            && safe(app)
            && !ctx.wants_keyboard_input()
            && !ctx.input(|i| i.viewport().close_requested() || i.pointer.any_down())
        {
            let resume = Resume {
                home: app.ui.is_home(),
                map: app
                    .lib
                    .ids
                    .get(app.selected)
                    .filter(|s| !s.is_empty())
                    .cloned(),
                mods: app.ui.choosing_mods(),
            };
            match super::library::atomic(
                &self.session.join("restart.json"),
                &serde_json::to_vec(&resume).unwrap(),
            ) {
                Ok(()) => {
                    self.state = State::Closing;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                Err(e) => self.state = State::Error(e),
            }
        }
        if app.screen != Screen::Select || app.playtest.is_some() {
            return;
        }
        let message = match &self.state {
            State::Building => "Cargo · building client…",
            State::Accepted => "Reload requested · waiting for menu or Song Select",
            State::Error(e) => e.as_str(),
            _ => return,
        };
        egui::Area::new(egui::Id::new("workspace-build"))
            .order(egui::Order::Tooltip)
            .interactable(false)
            .anchor(egui::Align2::LEFT_TOP, egui::vec2(12., 12.))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_max_width(520.);
                    ui.monospace(message);
                });
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn watches_other_crates_and_ignores_fast_path_and_outputs() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        fs::create_dir_all(root.join("crates/client/src")).unwrap();
        fs::create_dir_all(root.join("vendor/test/target")).unwrap();
        let before = snapshot(root).unwrap();
        fs::write(root.join("crates/client/src/visuals.rs"), "edit").unwrap();
        fs::write(root.join("vendor/test/target/out"), "generated").unwrap();
        assert_eq!(before, snapshot(root).unwrap());
        for path in [
            "crates/client/src/lib.rs",
            "vendor/test/lib.rs",
            "Cargo.lock",
        ] {
            fs::write(root.join(path), "edit").unwrap();
            assert_ne!(before, snapshot(root).unwrap());
            fs::remove_file(root.join(path)).unwrap();
            assert_eq!(before, snapshot(root).unwrap());
        }
    }

    #[test]
    fn defers_until_select_and_requests_a_single_handoff() {
        let temp = tempfile::tempdir().unwrap();
        let mut app = App::new(temp.path().join("profile"), None).unwrap();
        app.ui.home();
        let (tx, results) = mpsc::channel();
        let mut watcher = Watcher {
            session: temp.path().into(),
            results,
            state: State::Idle,
            resume: None,
        };
        let ctx = egui::Context::default();
        let marker = temp.path().join("restart.json");
        tx.send(State::Ready).unwrap();
        for screen in [Screen::Playing, Screen::Paused, Screen::Results] {
            app.screen = screen;
            let _ = ctx.run(Default::default(), |ctx| watcher.frame(ctx, &mut app));
            assert!(!marker.exists());
        }
        app.screen = Screen::Select;
        app.unsaved = true;
        let _ = ctx.run(Default::default(), |ctx| watcher.frame(ctx, &mut app));
        assert!(!marker.exists());
        app.unsaved = false;
        let _ = ctx.run(Default::default(), |ctx| watcher.frame(ctx, &mut app));
        assert!(!marker.exists());
        assert!(matches!(watcher.state, State::Offered));
        watcher.state = State::Accepted;
        let _ = ctx.run(Default::default(), |ctx| watcher.frame(ctx, &mut app));
        let state: Resume = serde_json::from_slice(&fs::read(marker).unwrap()).unwrap();
        assert!(state.home);
        assert!(matches!(watcher.state, State::Closing));
        app.ui.open_settings(&app.settings);
        assert!(!safe(&app));
    }
}
