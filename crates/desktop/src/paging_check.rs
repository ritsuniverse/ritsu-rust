//! Isolated Song Select benchmark. No live profile, audio preview or score writes.
use super::*;
pub(crate) fn mem() {
    use windows_sys::Win32::System::{
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::GetCurrentProcess,
    };
    let mut m = PROCESS_MEMORY_COUNTERS {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    unsafe {
        K32GetProcessMemoryInfo(GetCurrentProcess(), &mut m, m.cb);
    }
    eprintln!(
        "RAM {:.2} {:.2} {:.2}",
        m.WorkingSetSize as f64 / 1048576.,
        m.PeakWorkingSetSize as f64 / 1048576.,
        m.PeakPagefileUsage as f64 / 1048576.
    );
}
pub(super) fn run() -> Result<(), String> {
    let origin = std::time::Instant::now();
    use lazer::catalogue_cache::{eager, order::Browser};
    let root = PathBuf::from(
        std::env::args_os()
            .nth(2)
            .ok_or("Pass a prepared fixture directory")?,
    );
    let mode = std::env::args()
        .nth(3)
        .ok_or("Pass fixture, build, A, B or C")?;
    if mode == "fixture" {
        for n in [42400, 424000, 10000000] {
            if root.join(format!("{n}.rdc")).exists() {
                return Err("Use an empty fixture directory with a base file".into());
            }
            lazer::catalogue_cache::fixture(&root, n).map_err(|e| e.to_string())?;
        }
        return Ok(());
    }

    if mode == "build" {
        for n in [42400, 424000, 10000000] {
            let b = Browser::open(&root, n, false).unwrap();
            eprintln!("SETS {n} {}", b.len());
        }
        return Ok(());
    }
    let n: usize = std::env::args()
        .nth(4)
        .and_then(|v| v.parse().ok())
        .ok_or("Pass a row count")?;
    if mode == "threads" {
        let workers: usize = std::env::args()
            .nth(5)
            .and_then(|v| v.parse().ok())
            .ok_or("Pass thread count")?;
        return lazer::catalogue_cache::order::benchmark(&root, n, workers)
            .map_err(|e| e.to_string());
    }
    if !matches!(n, 42400 | 424000 | 10000000)
        || !matches!(mode.as_str(), "A" | "B" | "C" | "D" | "E")
    {
        return Err("Unknown benchmark".into());
    }

    let bench_mode = mode;

    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut app = App::new(temp.path().join("RitsuRust"), None)?;
    app.ui.prepare_menu();
    app.init_profiles();
    app.synthetic = true;
    app.settings.master = 0.;
    app.settings.fps = 0;
    app.settings.vsync = false;
    let mut tick = 0usize;
    let mut last = origin;
    let mut browser = None;
    let mut set_count = 0;
    let mut phase = 0;
    let mut scroll = Vec::new();
    let mut first = 0;
    let mut measure = None;
    let mut collection = None;
    let mut queued = None;
    let mut misses = 0;

    let directory = app.lib.dir.clone();

    let slot = live::Slot::default();
    let mut init = false;
    ritsu_framework::run_shared_with_input(
        settings::options(&app.settings),
        move |ctx, audio| {
            if !init {
                settings::apply(&app.settings, &mut audio.lock().unwrap());
                live::spawn(&slot, audio);
                init = true;
            }
            ctx.request_repaint();
            ctx.input_mut(|i| {
                i.events.clear();
                i.pointer = Default::default();
            });
            if phase >= 6 {
                let step = tick - first;
                if (1..=144).contains(&step) {
                    scroll.push(last.elapsed().as_secs_f64() * 1000.);
                    if !app.ui.benchmark_visible() {
                        misses += 1
                    }
                }
                if step < 144 {
                    last = std::time::Instant::now();
                    app.ui.benchmark_scroll(step * 2);
                }
                if step == 144 {
                    scroll.sort_by(f64::total_cmp);
                    eprintln!(
                        "SCROLL {:.3} {:.3} {:.3} {} {} {}",
                        scroll[72],
                        scroll[142],
                        scroll[143],
                        misses,
                        app.ui.page_offset(),
                        app.lib.maps.len()
                    );
                    mem();
                    assert!(app.ui.page_offset() >= 280 || bench_mode == "A");
                    // Everything below belongs to this disposable profile.
                    queued = Some(app.lib.files[app.selected].clone());
                    let rev = app.browser_revision();
                    use ritsu_contracts::collections::Edit;
                    let id = app
                        .collections
                        .edit(&app.lib, rev, Edit::Create(None, "Practice".into()))
                        .unwrap()
                        .unwrap();
                    app.collections
                        .edit(&app.lib, rev, Edit::Put(id, vec![app.selected]))
                        .unwrap();
                    collection = Some(id);
                    app.queue_command(
                        ritsu_contracts::QueueAction::Add,
                        &mut audio.lock().unwrap(),
                    )
                    .unwrap();
                    app.ui.reveal_map();
                    app.ui.benchmark_window(0, None);
                }
                if step == 149 {
                    last = std::time::Instant::now();
                    app.ui.benchmark_filter("love", None);
                }
                if step == 150 {
                    measure = Some(last.elapsed().as_secs_f64() * 1000.);
                }
                if step == 153 {
                    eprintln!(
                        "FILTER {:.3} {}",
                        measure.unwrap(),
                        app.ui.benchmark_matches()
                    );
                    last = std::time::Instant::now();
                    app.ui.benchmark_filter("", collection);
                }
                if step == 154 {
                    eprintln!(
                        "COLLECTION {:.3} {}",
                        last.elapsed().as_secs_f64() * 1000.,
                        app.ui.benchmark_matches()
                    );
                    assert_eq!(app.ui.benchmark_matches(), 1);
                }
                if step == 157 {
                    app.ui.benchmark_filter("", None);
                    last = std::time::Instant::now();
                    app.queue_command(
                        ritsu_contracts::QueueAction::Reveal(0),
                        &mut audio.lock().unwrap(),
                    )
                    .unwrap();
                }
                if step == 158 {
                    eprintln!(
                        "QUEUE {:.3} {}",
                        last.elapsed().as_secs_f64() * 1000.,
                        queued.as_ref() == app.lib.files.get(app.selected)
                    );
                    assert_eq!(queued.as_ref(), app.lib.files.get(app.selected));
                    mem();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
            }
            if phase < 6 && tick % 5 == 1 {
                assert!(app.ui.in_selection());
                eprintln!("VISIBLE {}", app.ui.selection_painted());
                eprintln!(
                    "STEP {} {:.3} {:.3} {}",
                    phase,
                    origin.elapsed().as_secs_f64() * 1000.,
                    last.elapsed().as_secs_f64() * 1000.,
                    app.ui.in_selection()
                );
                mem();
                phase += 1;
                if phase == 6 {
                    if !matches!(bench_mode.as_str(), "A" | "D" | "E") {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        return;
                    }
                    first = tick + 1;
                }
            }
            if phase < 6 && tick.is_multiple_of(5) {
                last = std::time::Instant::now();
                let sort = [0, 0, 0, 0, 1, 2][phase];
                if phase == 0 {
                    if bench_mode == "A" {
                        if n > 1_000_000 {
                            let (rows, partial) =
                                lazer::catalogue_cache::partial(&root, &directory, n)
                                    .expect("guard");
                            eprintln!("GUARD {} {:.2}", rows, last.elapsed().as_secs_f64() * 1000.);
                            mem();
                            std::hint::black_box(partial);
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            return;
                        }
                        app.lib = eager(&root, &directory, n).unwrap();
                    } else {
                        browser = Some(Browser::open(&root, n, bench_mode == "B").unwrap());
                    }
                }
                app.ui.reveal_map();
                if matches!(bench_mode.as_str(), "D" | "E") {
                    if phase == 0 {
                        let b = browser.take().unwrap();
                        set_count = b.len();
                        app.lib = lazer::catalogue_cache::order::Pager::start(
                            b,
                            &directory,
                            &directory,
                            std::sync::Arc::from("RDC"),
                        )
                        .unwrap();
                        app.link.revision += 1;
                        app.selected = 0;
                    }
                    app.lib.pager.as_mut().unwrap().reuse = bench_mode == "D";
                    app.lib.pager.as_mut().unwrap().jump =
                        Some([0, set_count / 2, set_count - 1, 0, 0, 0][phase]);
                    app.ui.benchmark_window(sort, None);
                } else if let Some(b) = browser.as_mut() {
                    let count = b.len();
                    let center = [0, count / 2, count - 1, 0, 0, 0][phase];
                    let (lib, sel, start) = b.window(&directory, sort, center).unwrap();
                    app.lib = lib;
                    app.selected = sel;
                    app.ui.benchmark_window(sort, Some((start, count, n)));
                    app.link.revision += 1;
                } else {
                    if phase == 0 {
                        app.link.revision += 1;
                    }
                    app.selected = [0, n / 2, n - 1, 0, 0, 0][phase];
                    app.ui.benchmark_window(sort, None);
                }
                eprintln!("PREP {} {:.3}", phase, last.elapsed().as_secs_f64() * 1000.);
            }
            tick += 1;

            app.volume_frame(ctx, audio);
            app.spawn_frame(ctx, audio, &slot);
            app.volume_after(ctx, audio);
        },
        Some(volume::capture),
    )
}
