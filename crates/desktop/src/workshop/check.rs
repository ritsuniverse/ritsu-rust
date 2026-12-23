//! Real wgpu readback in an isolated profile. No score or user configuration.
use super::*;
use egui::ViewportCommand;
use ritsu_client::workshop::Category;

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
    let (map, skin) = (map.clone(), skin.clone());
    let out = out.clone();
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let (tx, rx) = std::sync::mpsc::channel();
    let mut stage = 0;
    let mut warm = 0;
    let mut waiting = false;
    let mut reference = None;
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
        "hud-selected",
        "transformed",
        "regrouped",
        "hud-group",
        "argon",
        "argon-transformed",
        "library-hud",
        "circles",
        "sliders",
        "spinners",
        "cursor",
        "sounds",
        "elements",
        "menu",
        "menu-narrow",
        "circles-narrow",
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
            if stage == 2 {
                reference = Some(image.clone());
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
                let mut above_noise = 0;
                let previous = reference.take().unwrap();
                if previous.size != image.size {
                    return close(Err("Window resized during check".into()));
                }
                for y in 0..h {
                    for x in 0..w {
                        let left = image[(ox + x, oy + y)].to_array();
                        let right = image[(bx + x, by + y)].to_array();
                        // The same viewport after resetting the simulation must match exactly.
                        if previous[(ox + x, oy + y)].to_array() != left {
                            return close(Err(format!("Rebuilt preview changed at {x},{y}")));
                        }
                        if left != right {
                            changed += 1;
                        }
                        let delta = left
                            .into_iter()
                            .zip(right)
                            .map(|(a, b)| a.abs_diff(b))
                            .max()
                            .unwrap();
                        max_delta = max_delta.max(delta);
                        above_noise += usize::from(delta > 4);
                    }
                }
                eprintln!("Matched playfields {w}x{h}: {changed} differing pixels, {above_noise} above 4, max channel difference {max_delta}, identical same-position rebuild");
                // Different screen positions can dither and blend differently,
                // especially where the timing marks stack on top of one another.
                if above_noise > w * h / 5000 || max_delta > 16 {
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
                3 => {
                    workshop.heads[0] = Head::default();
                    workshop.panel.time[1] = workshop.panel.time[0];
                }
                4 | 5 => {
                    workshop.panel.pair = false;
                    workshop.panel.aspect = stage - 3;
                }
                6 => {
                    workshop.panel.category = Category::Elements;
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
                9 | 10 => {
                    use ritsu_client::layout::HudKind;
                    workshop.panel.full = false;
                    workshop.panel.category = Category::Gameplay;
                    let items = workshop.heads[0].state.hud_items();
                    let Some(score) = items.iter().find(|i| i.kind == HudKind::Score) else {
                        return close(Err("No score to edit".into()));
                    };
                    workshop.panel.canvas.select(&score.id, false);
                    if stage == 10 {
                        for i in items {
                            let (dx, dy, degrees) = match i.kind {
                                HudKind::Score => (-114., 120., -15.),
                                HudKind::Replay => (-95., -110., 18.),
                                _ => continue,
                            };
                            let mut edit = i.edit;
                            edit.position[0] += dx;
                            edit.position[1] += dy;
                            edit.rotation = degrees;
                            edit.scale = [1.35, 1.2];
                            workshop.sources.edits.set(i, edit);
                        }
                        if let Err(e) = workshop.visuals.set_hud_edits(&workshop.sources.edits) {
                            return close(Err(e));
                        }
                    }
                }
                11 => {
                    workshop.panel.category = Category::Elements;
                    if let Some((editor, index)) = workshop.editor.as_mut().and_then(|editor| {
                        let index = (0..editor.groups().len())
                            .find(|&i| editor.ungroup_reason(i).is_none())?;
                        Some((editor, index))
                    }) {
                        if let Err(e) = editor.ungroup(index) {
                            return close(Err(e));
                        }
                        match editor.group(&[0, 1]) {
                            Ok(group) => workshop.panel.select_group(group),
                            Err(e) => return close(Err(e)),
                        }
                    }
                }
                12 => {
                    workshop.panel.category = Category::Gameplay;
                    let items = workshop.heads[0].state.hud_items();
                    let ids: Vec<_> = items
                        .iter()
                        .filter(|i| {
                            matches!(
                                i.kind,
                                ritsu_client::layout::HudKind::Accuracy
                                    | ritsu_client::layout::HudKind::Score
                            )
                        })
                        .map(|i| i.id.clone())
                        .collect();
                    if !workshop.sources.edits.group(items, &ids) {
                        return close(Err("Unable to group HUD".into()));
                    }
                    workshop.panel.canvas.select_item(
                        &ids[0],
                        false,
                        &workshop.sources.edits,
                        items,
                    );
                    if let Err(e) = workshop.save(&mut app.ui) {
                        return close(Err(e));
                    }
                    match saved_visuals(&workshop.root, workshop.skin.as_deref()) {
                        Ok(visuals) => workshop.visuals = visuals,
                        Err(e) => return close(Err(e)),
                    }
                }
                13 => {
                    workshop.skin = None;
                    workshop.skin_name = "Built-in Argon".into();
                    workshop.sources = Sources::default();
                    workshop.editor = None;
                    workshop.key = source_key(None);
                    workshop.panel = Panel::default();
                    workshop.panel.time = [workshop.timeline.chart.info.duration_ms * 0.35; 2];
                    workshop.heads = Default::default();
                    match workshop.build(true) {
                        Ok(visuals) => workshop.visuals = visuals,
                        Err(e) => return close(Err(e)),
                    }
                }
                14 => {
                    let items = workshop.heads[0].state.hud_items();
                    let Some(score) = items
                        .iter()
                        .find(|i| i.kind == ritsu_client::layout::HudKind::Score)
                    else {
                        return close(Err("Argon HUD missing".into()));
                    };
                    let mut e = score.edit;
                    e.position[0] += 160.;
                    e.position[1] += 135.;
                    e.rotation = 20.;
                    e.scale = [1.3, 1.3];
                    workshop.sources.edits.set(score, e);
                    workshop.panel.canvas.select(&score.id, false);
                    if let Err(e) = workshop.visuals.set_hud_edits(&workshop.sources.edits) {
                        return close(Err(e));
                    }
                }
                15 => {
                    let chart = match Chart::load_with_media(&map, Some((PathBuf::new(), None))) {
                        Ok(c) => c,
                        Err(e) => return close(Err(e)),
                    };
                    workshop = match Session::new(
                        temp.path().to_owned(),
                        Some(skin.clone()),
                        chart,
                        None,
                        None,
                        Settings::default(),
                    ) {
                        Ok(s) => s,
                        Err(e) => return close(Err(e)),
                    };
                    workshop.panel.library = true;
                }
                16 | 24 => workshop.panel.category = Category::Circles,
                17 => workshop.panel.category = Category::Sliders,
                18 => workshop.panel.category = Category::Spinners,
                19 => workshop.panel.category = Category::Cursor,
                20 => workshop.panel.category = Category::Sounds,
                21 => workshop.panel.category = Category::Elements,
                22 => app.ui.home(),
                23 => ctx.send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(800., 600.))),
                _ => {}
            }
        }
        if matches!(stage, 22 | 23) {
            let _ = app.draw(ctx);
        } else if let Err(e) = workshop.update(ctx, &mut app.ui, &mut app.sounds_dirty) {
            return close(Err(e));
        }
        warm += 1;
        if warm >= if stage >= 15 { 30 } else { 4 }
            && !waiting
            && !workshop.panel.loading_pictures()
        {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
            waiting = true;
        }
    })?;
    rx.try_recv().map_err(|_| "Missing workshop result")?
}
