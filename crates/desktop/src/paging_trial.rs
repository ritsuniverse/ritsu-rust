//! Manual 10M trial. The generated catalogue persists between launches.
//! Settings and profile data live in an unrelated temporary directory.
use super::*;
use lazer::catalogue_cache::{
    fixture_with_progress,
    order::{Browser, Pager},
};
use std::{
    io,
    path::Path,
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
const N: usize = 10_000_000;
const ARG: &str = "--try-pages";
fn reset(root: &Path) -> io::Result<()> {
    if root.symlink_metadata()?.file_type().is_symlink() || !root.join("base").is_file() {
        return Err(io::Error::other("Missing test fixture"));
    }
    // Never enumerate a directory or accept a path supplied on the command line.
    for name in ["10000000.ranks", "10000000.loc", "10000000.rdc"] {
        match std::fs::remove_file(root.join(name)) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}
fn open(root: &Path, dir: &Path, done: &AtomicUsize) -> io::Result<Library> {
    if !root.join("10000000.rdc").is_file() {
        fixture_with_progress(root, N, &|i| done.store(i, Ordering::Relaxed))?;
    }
    // Four passes over the rows: fixture, scan, ranks and locator.
    done.store(N, Ordering::Relaxed);
    let browser =
        Browser::open_with_progress(root, N, false, &|i| done.store(N + i, Ordering::Relaxed))?;
    Pager::start(browser, dir, &dir.join("simulated"), Arc::from("RDC · 10M"))
}
pub(super) fn run() -> Result<(), String> {
    let mut started = Instant::now();
    let setup = std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--first-run-10m");
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let source = exe
        .parent()
        .ok_or("Missing application folder")?
        .join("Ritsu-10M");
    if !source.join("base").is_file() {
        return Err("Missing Ritsu-10M/base".into());
    }
    let verify = std::env::args_os().nth(2).is_some_and(|s| s == "--verify");
    let temp = Arc::new(tempfile::tempdir().map_err(|e| e.to_string())?);
    let root = if setup {
        temp.path().join("trial")
    } else {
        source.clone()
    };
    let cold = !root.join("10000000.rdc").exists();
    let dir = temp.path().join("RitsuRust");
    let mut app = App::new(dir.clone(), None)?;
    app.ui.prepare_menu();
    app.init_profiles();
    app.synthetic = true;
    app.trial = true;
    app.trial_setup = setup;
    if setup {
        app.start_guides(dir.join("guides.json"));
    } else {
        app.settings.master = 0.;
    }
    app.ui.home();
    if setup {
        app.ui.first_run_setup(&app.settings);
    }
    let done = Arc::new(AtomicUsize::new(0));
    let mut id = 0;
    let mut job = None;
    let mut verify_link = false;
    let mut ready = false;
    let mut shown = false;
    let mut last_update = Instant::now();
    let mut failed = None;
    let slot = live::Slot::default();
    let mut init = false;
    let mut closing = false;
    ritsu_framework::run_shared_with_input(
        settings::options(&app.settings),
        move |ctx, audio| {
            if closing {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            if !init {
                settings::apply(&app.settings, &mut audio.lock().unwrap());
                live::spawn(&slot, audio);
                init = true;
            }
            if !ready && job.is_none() && (app.trial_building || (!setup && failed.is_none())) {
                if setup {
                    started = Instant::now();
                }
                last_update = Instant::now();
                done.store(0, Ordering::Relaxed);
                failed = None;
                let counter = done.clone();
                let folder = root.clone();
                let base = source.join("base");
                let profile = dir.clone();
                let lifetime = temp.clone();
                id = app.ui.begin_progress("RDC · 10 000 000 · 0 s".into());
                job = Some(std::thread::spawn(move || {
                    let _keep_alive = lifetime;
                    if setup {
                        std::fs::create_dir_all(&folder)?;
                        std::fs::copy(base, folder.join("base"))?;
                    }
                    open(&folder, &profile, &counter)
                }));
            }
            if let Some(task) = job.take_if(|j| j.is_finished()) {
                app.trial_building = false;
                match task
                    .join()
                    .unwrap_or_else(|_| Err(io::Error::other("Index build interrupted")))
                {
                    Ok(lib) => {
                        app.lib = lib;
                        app.link.revision += 1;
                        app.selected = 0;
                        app.loader.invalidate();
                        ready = true;
                        if !setup {
                            app.ui.reveal_map();
                            app.ui.trial_ready(true);
                        }
                    }
                    Err(e) => {
                        app.trial_link = None;
                        app.ui.finish_progress(id, Err(format!("RDC · {e}")));
                        failed = Some(e.to_string());
                        eprintln!("TRIAL ERROR {e}");
                    }
                }
            }
            if job.is_some() {
                if last_update.elapsed() >= Duration::from_secs(1) {
                    last_update = Instant::now();
                    let seconds = started.elapsed().as_secs();
                    let fraction = (done.load(Ordering::Relaxed) as f32 / (4 * N) as f32).min(0.99);
                    app.ui
                        .update_progress(id, format!("RDC · 10 000 000 · {seconds} s"), fraction);
                    if verify {
                        eprintln!(
                            "TRIAL progress id={id} second={seconds} percent={:.1}",
                            fraction * 100.
                        );
                    }
                }
                ctx.request_repaint_after(Duration::from_millis(32));
            }
            if !shown && ready && (setup || app.ui.selection_painted()) {
                if setup && verify {
                    assert!(app.link.root.is_none() && !app.link.busy());
                    assert!(app.trial_link.is_some() && !app.trial_building);
                    assert_eq!(app.lib.pager.as_ref().unwrap().total(), N);
                    eprintln!(
                        "TRIAL simulated link rows={N} setup_open={}",
                        app.ui.settings_open()
                    );
                }
                shown = true;
                let ms = started.elapsed().as_millis();
                app.ui
                    .finish_progress(id, Ok(format!("RDC · 10 000 000 · {ms} ms")));
                eprintln!("TRIAL ready cold={cold} {ms} ms");
                if verify {
                    closing = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
            }
            if verify && (failed.is_some() || started.elapsed().as_secs() > 180) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
            if ready && app.ui.browse_request().complete && !app.ui.browse_request().manual {
                app.ui.reset_trial_filter();
                app.ui.warn(ritsu_lang::tr("set.trial_reset.limit").into());
            }
            app.volume_frame(ctx, audio);
            app.spawn_frame(ctx, audio, &slot);
            app.volume_after(ctx, audio);
            if setup && verify && !verify_link {
                assert!(app.ui.settings_open() && !root.exists() && job.is_none());
                eprintln!("TRIAL setup before link: empty");
                app.command(
                    Action::LinkLazer(temp.path().join("fake-lazer")),
                    &mut audio.lock().unwrap(),
                )
                .unwrap();
                verify_link = true;
                ctx.request_repaint();
            }
            if !setup && ready && app.ui.take_trial_restart() {
                match reset(&root).and_then(|_| std::process::Command::new(&exe).arg(ARG).spawn()) {
                    Ok(_) => {
                        closing = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Err(e) => app.ui.warn(e.to_string()),
                }
            }
        },
        Some(volume::capture),
    )
}
#[test]
fn reset_only_removes_generated_trial_files() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for file in [
        "base",
        "10000000.rdc",
        "10000000.ranks",
        "10000000.loc",
        "scores",
        "settings.json",
        "other.rdc",
    ] {
        std::fs::write(root.join(file), b"x").unwrap();
    }
    reset(root).unwrap();
    reset(root).unwrap();
    for file in ["base", "scores", "settings.json", "other.rdc"] {
        assert_eq!(std::fs::read(root.join(file)).unwrap(), b"x");
    }
    for file in ["10000000.rdc", "10000000.ranks", "10000000.loc"] {
        assert!(!root.join(file).exists());
    }
}
