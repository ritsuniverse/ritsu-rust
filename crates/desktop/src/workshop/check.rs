//! Real wgpu readback in an isolated profile. No score or user configuration.
use super::*;
use egui::ViewportCommand;

pub(crate) fn run() -> Result<(), String> {
    let mut args: Vec<_> = std::env::args_os().skip(2).map(PathBuf::from).collect();
    let dx12 = args.len() == 4 && args[3] == Path::new("--dx12");
    if dx12 {
        args.pop();
    }
    let [map, skin, out] = args.as_slice() else {
        return Err("--self-test-workshop MAP SKIN NEW_OUTPUT_DIR".into());
    };
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut app = App::new(temp.path().to_owned(), None)?;
    if dx12 {
        app.settings.renderer = RendererPreference::DirectX12;
    }
    let chart = Chart::load_with_media(map, Some((PathBuf::new(), None)))?;
    let mut workshop = Session::new(
        temp.path().to_owned(),
        Some(skin.clone()),
        chart,
        None,
        None,
        Settings::default(),
    )?;
    let out = out.clone();
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let (tx, rx) = std::sync::mpsc::channel();
    let mut stage = 0;
    let mut warm = 0;
    let mut waiting = false;
    let started = std::time::Instant::now();
    let names = [
        "original",
        "alternate",
        "two-times",
        "sync",
        "four-three",
        "ultrawide",
        "edited",
        "linked",
        "full",
    ];
    ritsu_framework::run_with_options(settings::options(&app.settings), move |ctx, _| {
        let close = |r| {
            let _ = tx.send(r);
            ctx.send_viewport_cmd(ViewportCommand::Close);
        };
        if started.elapsed().as_secs() > 45 || ctx.input(|i| i.key_pressed(Key::Escape)) {
            return close(Err("Workshop check interrupted".into()));
        }
        ctx.request_repaint();
        if warm == 0 && stage == 0 {
            let _ = app.draw(ctx);
            warm += 1;
            return;
        }
        if let Some(image) = ctx.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot { image, .. } = e {
                    Some(image.clone())
                } else {
                    None
                }
            })
        }) {
            let bytes: Vec<_> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
            let file = out.join(format!("{}.png", names[stage]));
            if let Err(e) = image::save_buffer(
                file,
                &bytes,
                image.width() as u32,
                image.height() as u32,
                image::ColorType::Rgba8,
            ) {
                return close(Err(e.to_string()));
            }
            if stage == 3
                && (workshop.heads[0].game.stats != workshop.heads[1].game.stats
                    || workshop.heads[0].game.input != workshop.heads[1].game.input
                    || workshop.heads[0].game.health.value != workshop.heads[1].game.health.value)
            {
                return close(Err("Synchronized previews diverged".into()));
            }
            if stage == 3 {
                let [a, b] = workshop.heads.each_ref().map(|h| h.rect.unwrap());
                let ratio = ctx.pixels_per_point();
                let [ox, oy, bx, by, w, h] =
                    [a.left(), a.top(), b.left(), b.top(), a.width(), a.height()]
                        .map(|p| (p * ratio).round() as usize);
                if ox + w > image.width()
                    || bx + w > image.width()
                    || oy + h > image.height()
                    || by + h > image.height()
                {
                    return close(Err("Clipped screenshot".into()));
                }
                let mut changed = 0usize;
                let mut max_delta = 0;
                for y in 0..h {
                    for x in 0..w {
                        let left = image[(ox + x, oy + y)].to_array();
                        let right = image[(bx + x, by + y)].to_array();
                        if left != right {
                            changed += 1;
                        }
                        for (a, b) in left.into_iter().zip(right) {
                            max_delta = max_delta.max(a.abs_diff(b));
                        }
                    }
                }
                eprintln!("Matched playfields {w}x{h}: {changed} differing pixels, max channel difference {max_delta}");
                if changed > w * h / 50 && max_delta > 4 {
                    return close(Err("Synchronized images differ significantly".into()));
                }
            }
            stage += 1;
            warm = 0;
            waiting = false;
            if stage == names.len() {
                return close(Ok(()));
            }
            match stage {
                1 => workshop.panel.alternate = true,
                2 => workshop.panel.pair = true,
                3 => workshop.panel.time[1] = workshop.panel.time[0],
                4 | 5 => {
                    workshop.panel.pair = false;
                    workshop.panel.aspect = stage - 3;
                }
                6 => {
                    workshop.panel.aspect = 0;
                    workshop.panel.alternate = false;
                    if let Some(editor) = &mut workshop.editor {
                        if editor.groups().len() > 1 && editor.set_offset(1, [-125, 8]).is_ok() {
                            if let Err(e) = workshop.visuals.apply_bar(editor) {
                                return close(Err(e));
                            }
                            workshop.panel.select_group(1);
                            workshop.panel.changed();
                        }
                    }
                }
                7 => {
                    if let Some(editor) = &workshop.editor {
                        workshop.sources.progress_group = Some(1);
                        workshop.visuals.bind_progress(editor, Some(1));
                    }
                }
                8 => workshop.panel.full = true,
                _ => {}
            }
        }
        if let Err(e) = workshop.update(ctx, &mut app.ui, &mut app.sounds_dirty) {
            return close(Err(e));
        }
        warm += 1;
        if warm >= 4 && !waiting {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            waiting = true;
        }
    })?;
    rx.try_recv().map_err(|_| "Missing workshop result")?
}
