//! Headless timing from input to the first UI frame with current ratings.
//! The linked catalogue, beatmaps and optional disk cache are read only.
use super::*;
use egui::{Event, Key, Modifiers, RawInput};
use std::time::{Duration, Instant};

fn frame(app: &mut App, ctx: &Context, key: Option<Key>, wheel: f32, origin: Instant) -> Action {
    let mut raw = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1920., 1080.),
        )),
        time: Some(origin.elapsed().as_secs_f64()),
        ..Default::default()
    };
    if wheel != 0. {
        raw.events
            .push(Event::PointerMoved(egui::pos2(1700., 600.)));
        raw.events.push(Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0., wheel),
            modifiers: Modifiers::NONE,
        });
    }
    if let Some(key) = key {
        raw.modifiers = Modifiers::CTRL;
        for pressed in [true, false] {
            raw.events.push(Event::Key {
                key,
                physical_key: Some(key),
                pressed,
                repeat: false,
                modifiers: Modifiers::CTRL,
            });
        }
    }
    let mut action = Action::None;
    let _ = ctx.run(raw, |ctx| {
        let cmd = app.draw(ctx);
        if !matches!(cmd, Action::None) {
            action = cmd;
        }
    });
    action
}

#[test]
#[ignore = "Set RITSU_LATENCY_PROFILE to a profile containing a linked catalogue"]
fn linked_song_latency() {
    let profile = PathBuf::from(std::env::var_os("RITSU_LATENCY_PROFILE").unwrap());
    let root = PathBuf::from(
        std::fs::read_to_string(profile.join("lazer.txt"))
            .unwrap()
            .trim(),
    );
    let files = root.join("files").canonicalize().unwrap();
    let bytes = std::fs::read(snapshot_path(&profile, &files)).unwrap();
    let temp = tempfile::tempdir().unwrap();
    let mut app = App::new(temp.path().to_owned(), None).unwrap();
    app.lib = catalogue(temp.path(), &files, &bytes, true).unwrap();
    let settings = settings::load(&profile).unwrap();
    app.settings.song_select = settings.song_select;
    app.settings.precalc_mode = settings.precalc_mode;
    app.settings.precalc_workers = settings.precalc_workers;
    app.ratings
        .configure(app.settings.precalc_mode, app.settings.precalc_workers);
    app.ratings.calculate(app.settings.song_select.pp_calc);
    if std::env::var_os("RITSU_COPY_RATINGS").is_some() {
        let folder = "ratings-ritsu-20261109-v1";
        let target = temp.path().join(folder);
        std::fs::create_dir_all(&target).unwrap();
        for i in 0..64 {
            let name = format!("{i:02}.rdc");
            let path = profile.join(folder).join(&name);
            if path.is_file() {
                std::fs::copy(path, target.join(name)).unwrap();
            }
        }
    }
    app.ui = Default::default();
    app.screen = Screen::Select;
    app.link.root = Some(root);
    app.link.revision = 1;
    app.selected = app
        .lib
        .maps
        .iter()
        .position(|m| m.title.eq_ignore_ascii_case("Aim Slop Practice"))
        .unwrap_or(app.lib.maps.len() / 2);
    println!(
        "reference_pack={}",
        app.lib.maps[app.selected]
            .title
            .eq_ignore_ascii_case("Aim Slop Practice")
    );
    app.lib.select_linked(app.selected).unwrap();
    let total = app
        .lib
        .pager
        .as_ref()
        .map_or(app.lib.maps.len(), |p| p.total());
    let ctx = Context::default();
    let origin = Instant::now();
    for _ in 0..8 {
        app.lib.page_update(&mut app.selected, &mut app.ui).unwrap();
        frame(&mut app, &ctx, None, 0., origin);
    }
    println!(
        "total={total} page={} mode={:?} priority={}",
        app.lib.maps.len(),
        app.settings.precalc_mode,
        app.ui.rating_priority().len()
    );
    assert!(!app.ui.rating_priority().is_empty());
    use Key::{ArrowDown as D, ArrowUp as U};
    for (key, scroll) in [
        (None, None),
        (Some(U), None),
        (Some(U), None),
        (Some(D), None),
        (Some(D), None),
        (Some(D), None),
        (None, Some(100)),
        (None, Some(250)),
        (None, Some(500)),
        (None, Some(750)),
        (None, Some(1000)),
        (None, Some(1500)),
        (None, Some(100)),
    ] {
        let start = Instant::now();
        if let Some(rank) = scroll {
            app.ui.benchmark_scroll(rank);
        }
        if let Some(key) = key {
            let Action::ApplyMods(config) = frame(&mut app, &ctx, Some(key), 0., origin) else {
                panic!("missing speed action")
            };
            app.config = config;
            app.filter_revision += 1;
        }
        let mut selected = None;
        let mut first = None;
        let mut frames = 0;
        let mut worst = 0_f64;
        loop {
            let tick = Instant::now();
            app.lib.page_update(&mut app.selected, &mut app.ui).unwrap();
            let revision = app.lib.page_revision(app.link.revision);
            app.ratings.tick_config(
                &mut app.lib,
                revision,
                &app.config,
                app.selected,
                app.ui.rating_priority(),
            );
            frame(&mut app, &ctx, None, 0., origin);
            let ms = start.elapsed().as_secs_f64() * 1000.;
            worst = worst.max(tick.elapsed().as_secs_f64() * 1000.);
            frames += 1;
            let ids = app.ui.benchmark_ratings();
            let ready = |i: usize| {
                app.lib.maps[i]
                    .difficulty
                    .is_some_and(|d| (d.clock_rate - app.config.rate()).abs() < 1e-5)
            };
            if ready(app.selected) {
                selected.get_or_insert(ms);
            }
            if ids.iter().any(|&i| ready(i) && i != app.selected) {
                first.get_or_insert(ms);
            }
            if (frames >= 2
                && !ids.is_empty()
                && ids.iter().all(|&i| ready(i))
                && selected.is_some())
                || ms > 3500.
            {
                let mut unique = ids.to_vec();
                unique.sort_unstable();
                unique.dedup();
                let offset = app.ui.page_offset();
                println!("offset={offset} rate={:.2} scroll={scroll:?} selected={:.2} first_other={:.2} all={ms:.2} frames={frames} worst={worst:.2} ready={}/{}",app.config.rate(),selected.unwrap_or(-1.),first.unwrap_or(-1.),unique.iter().filter(|&&i|ready(i)).count(),unique.len());
                break;
            }
            if tick.elapsed() < Duration::from_millis(1) {
                std::thread::yield_now();
            }
        }
    }
    // Inject actual wheel events over the list and track newly exposed stars.
    for phase in ["wheel", "fast", "burst"] {
        let mut paging = Vec::new();
        let mut scheduling = Vec::new();
        let mut drawing = Vec::new();
        let mut changed = 0;
        let mut last_input = Instant::now();
        let mut settle = None;
        let begin = app.ui.page_offset();
        let mut frames = Vec::new();
        let mut times = std::collections::HashMap::new();
        let mut delays = Vec::new();
        let mut blank = 0;
        let mut missed = 0;
        for step in 0..240 {
            let start = Instant::now();
            app.lib.page_update(&mut app.selected, &mut app.ui).unwrap();
            let paged = Instant::now();
            let revision = app.lib.page_revision(app.link.revision);
            if app.ratings.tick_config(
                &mut app.lib,
                revision,
                &app.config,
                app.selected,
                app.ui.rating_priority(),
            ) {
                app.ratings_dirty.get_or_insert(start);
            }
            if app
                .ratings_dirty
                .is_some_and(|t| t.elapsed() >= Duration::from_millis(250))
            {
                app.filter_revision += 1;
                app.ratings_dirty = None;
            }
            let scheduled = Instant::now();
            let key = (phase == "burst" && step < 180 && step % 3 == 0)
                .then_some(if step % 36 < 18 { U } else { D });
            let wheel = match phase {
                "wheel" if step < 180 => -45.,
                "fast" if step < 180 => -135.,
                _ => 0.,
            };
            let action = frame(&mut app, &ctx, key, wheel, origin);
            if key.is_some() {
                let Action::ApplyMods(config) = action else {
                    panic!("missing burst input")
                };
                app.config = config;
                app.filter_revision = app.filter_revision.wrapping_add(1);
                changed += 1;
                last_input = start;
                settle = None;
            }
            let now = Instant::now();
            paging.push((paged - start).as_secs_f64() * 1000.);
            scheduling.push((scheduled - paged).as_secs_f64() * 1000.);
            drawing.push((now - scheduled).as_secs_f64() * 1000.);
            frames.push((now - start).as_secs_f64() * 1000.);
            let ids = app.ui.benchmark_ratings();
            if phase == "burst"
                && !ids.is_empty()
                && ids.iter().all(|&i| {
                    app.lib.maps[i]
                        .difficulty
                        .is_some_and(|d| (d.clock_rate - app.config.rate()).abs() < 1e-5)
                })
            {
                settle.get_or_insert((now - last_input).as_secs_f64() * 1000.);
            }
            if ids.is_empty() {
                blank += 1;
            }
            for &i in ids {
                let time = times.entry(app.lib.files[i].clone()).or_insert(Some(start));
                if app.lib.maps[i].difficulty.is_some() {
                    if let Some(at) = time.take() {
                        delays.push((now - at).as_secs_f64() * 1000.);
                    }
                }
            }
            if !ids.is_empty() && ids.iter().any(|&i| app.lib.maps[i].difficulty.is_none()) {
                missed += 1;
            }
            if let Some(left) = Duration::from_secs_f64(1. / 144.).checked_sub(start.elapsed()) {
                std::thread::sleep(left);
            }
        }
        let end = app.ui.page_offset();
        frames.sort_by(f64::total_cmp);
        delays.sort_by(f64::total_cmp);
        let p = |v: &[f64], n: usize| v[(v.len() - 1) * n / 100];
        assert!((end > begin || changed == 60) && !delays.is_empty());
        for x in [&mut paging, &mut scheduling, &mut drawing] {
            x.sort_by(f64::total_cmp);
        }
        println!("timing {phase} page99={:.2} schedule99={:.2} draw99={:.2} max={:.2} over7={} keys={changed} settle={:.2}",p(&paging,99),p(&scheduling,99),p(&drawing,99),frames.last().unwrap(),frames.iter().filter(|&&ms|ms>1000./144.).count(),settle.unwrap_or(-1.));
        println!("{phase} {begin}..{end} frames={} blank={blank} incomplete={missed} stars={}/{} cpu50={:.2} cpu95={:.2} cpu99={:.2} star50={:.2} star95={:.2}",frames.len(),delays.len(),times.len(),p(&frames,50),p(&frames,95),p(&frames,99),p(&delays,50),p(&delays,95));
    }
    app.ratings.suspend();
}
