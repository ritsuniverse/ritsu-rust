use super::super::preview::snapshot;
use super::*;
use ritsu_contracts::{Settings, Stats};
use ritsu_framework::render::{self, Renderer, TextureId};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Recorder(Mutex<Vec<render::Frame>>);
impl Renderer for Recorder {
    fn submit(&self, frame: render::Frame) {
        self.0.lock().unwrap().push(frame);
    }
}

#[test]
fn legacy_paints_hd_artwork_in_requested_order_and_viewport() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    // Same logical canvas as WhiteCat 2.1 new-lite. No external files required.
    let bg = dir.join("scorebar-bg@2x.png");
    image::RgbaImage::from_pixel(2730, 160, image::Rgba([255; 4]))
        .save(&bg)
        .unwrap();
    check_artwork(Skin::load(dir).unwrap(), dir);
}

#[test]
fn whitecat_original_artwork_and_fill() {
    let Some(source) = std::env::var_os("RITSU_TEST_WHITECAT") else {
        return;
    };
    let temp = tempfile::tempdir().unwrap();
    let skin = Skin::load(std::path::Path::new(&source)).unwrap();
    assert!(skin.has("scorebar-colour"));
    check_artwork(skin, temp.path());
}

fn check_artwork(mut skin: Skin, dir: &std::path::Path) {
    assert_eq!(skin.sprite_size("scorebar-bg"), Some(vec2(1365., 80.)));
    check_progress_anchor(&skin);
    let file = dir.join("layout.json");
    std::fs::write(&file,r#"{"FormatVersion":2,"Layers":[{"Elements":[
        {"Info":{"type":"osu.Game.Skinning.LegacyHealthDisplay, osu.Game","position":{"x":5,"y":7}}},
        {"Info":{"type":"osu.Game.Skinning.LegacySongProgress, osu.Game"}}]}]}"#).unwrap();
    let custom = HudLayout::load(Some(&file), None, false);
    std::fs::write(&file, r#"{"FormatVersion":2,"Layers":[{"Elements":[]}]}"#).unwrap();
    let empty = HudLayout::load(Some(&file), None, false);
    let ctx = Context::default();
    let recorder = Arc::new(Recorder::default());
    render::set_renderer(&ctx, Some(recorder.clone()));
    let stats = Stats::default();
    let pieces = PieceSkins::default();
    for size in [
        vec2(1024., 768.),
        vec2(1280., 720.),
        vec2(1920., 1080.),
        vec2(3440., 1440.),
    ] {
        let screen = Rect::from_min_size(Pos2::new(79., 53.), size);
        let s = legacy_scale(screen);
        for (above, layout) in [
            (false, None),
            (true, None),
            (false, Some(&custom)),
            (false, Some(&empty)),
        ] {
            let settings = Settings {
                progress_above_skin: above,
                ..Default::default()
            };
            let view = snapshot(&settings, &stats, &[], 600.);
            let mut counters = LegacyAnimation::default();
            counters.advance(&view);
            let mut items = Vec::new();
            // The HD fixture is 2730 px wide, beyond egui's headless default.
            let input = egui::RawInput {
                max_texture_side: Some(4096),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                skin.prepare(ctx);
                let p = Painter::new(
                    ctx.layer_painter(egui::LayerId::background())
                        .with_clip_rect(screen),
                );
                hud(
                    &p,
                    &skin,
                    screen,
                    field(screen),
                    &view,
                    &counters,
                    &mut HudText::default(),
                    layout,
                    &pieces,
                    None,
                    Some(&mut items),
                );
            });
            let frames = std::mem::take(&mut *recorder.0.lock().unwrap());
            if layout.is_some_and(|l| l.nodes.is_empty()) {
                // It inherits no counter: only what Ritsu adds is left.
                assert!(!items.iter().any(|i| defaults(above).contains(&i.kind)));
                assert!(frames.is_empty());
                continue;
            }
            let offset = if layout.is_some() {
                vec2(5., 7.) * s
            } else {
                Vec2::ZERO
            };
            let hp = items.iter().find(|item| item.kind == Health).unwrap();
            assert_eq!(hp.geometry.base.min, screen.min + offset);
            if let Some(size) = skin.sprite_size("scorebar-colour") {
                assert_eq!(hp.hit.size(), size * s);
                assert!(hp.hit.width() < hp.geometry.base.width() / 2.);
                if layout.is_none() {
                    assert!(
                        !hp.contains(
                            items
                                .iter()
                                .find(|item| item.kind == Progress)
                                .unwrap()
                                .hit_center()
                        )
                    );
                }
            }
            if layout.is_none() {
                assert_eq!(hp.id, "hud.health");
                // Then what Ritsu adds to every skin.
                let kinds: Vec<_> = items.iter().map(|i| i.kind).collect();
                let usual = defaults(above);
                assert_eq!(&kinds[..usual.len()], usual);
            }
            let mut layers = Vec::new();
            let mut fill_drawn = false;
            for frame in &frames {
                let [x, y, right, bottom] = frame.clip.unwrap();
                let clip = Rect::from_min_max(Pos2::new(x, y), Pos2::new(right, bottom));
                assert!(screen.contains_rect(clip));
                if clip != screen {
                    let fill = skin.sprite_size("scorebar-colour").unwrap();
                    let origin = legacy::legacy_fill_origin(screen.min + offset, s, false);
                    assert!((clip.min - origin).length() < 0.001);
                    assert!((clip.width() - fill.x * s * view.health).abs() < 0.001);
                    fill_drawn = true;
                }
                for batch in &frame.batches {
                    if batch.texture == TextureId::White {
                        layers.push(false);
                        continue;
                    }
                    let index = frame.indices[batch.indices.start as usize] as usize;
                    let origin = Pos2::from(frame.vertices[index].pos);
                    let size = Pos2::from(frame.vertices[index + 2].pos) - origin;
                    if size == vec2(1365., 80.) * s {
                        assert_eq!(origin, screen.min + offset);
                        layers.push(true);
                    }
                }
            }
            assert_eq!(fill_drawn, skin.has("scorebar-colour"));
            let front = above || layout.is_some();
            assert_eq!(layers, [front, !front]);
        }
    }
}

// Use the gameplay entry point so reset, warm-up, and disabled HUD paths
// exercise the same cache as the editor.
#[test]
fn argon_capture_is_opt_in_and_restores_hidden_components() {
    let ctx = Context::default();
    let mut game = Gameplay::default();
    let mut state = GameplayState::default();
    let screen = Rect::from_min_size(Pos2::new(31., 39.), vec2(1280., 720.));
    let settings = Settings::default();
    let stats = Stats::default();
    let snapshot = snapshot(&settings, &stats, &[], 600.);
    let draw = |game: &Gameplay, state: &mut GameplayState| {
        let _ = ctx.run(Default::default(), |ctx| {
            game.draw_view(ctx, state, screen, &snapshot)
        });
    };
    draw(&game, &mut state);
    assert!(state.hud_items().is_empty());
    state.set_editing(true);
    state.reset();
    draw(&game, &mut state);
    let items = state.hud_items().to_vec();
    let shows = |kind: &HudKind| items.iter().any(|item| item.kind == *kind);
    assert!(defaults(false).iter().all(shows));
    let timing = &items[0];
    assert!(!timing.contains(screen.center()));
    assert!(timing.contains(screen.left_center() + vec2(8., 0.)));
    assert!(timing.contains(screen.right_center() - vec2(8., 0.)));
    let combo = items.iter().find(|i| i.kind == Combo).unwrap();
    let layout = game.hud_layout.get_or_insert_default();
    let edit = Edit {
        visible: false,
        order: -1,
        rotation: 30.,
        scale: [0.8, 1.3],
        ..combo.edit
    };
    assert!(layout.edits.set(combo, edit));
    draw(&game, &mut state);
    let hidden = &state.hud_items()[0];
    assert_eq!(hidden.kind, Combo);
    assert_eq!(hidden.edit, edit);
    assert!(game.hud_layout.as_mut().unwrap().edits.reset(&hidden.id));
    draw(&game, &mut state);
    assert_eq!(state.hud_items(), items);
    let mut no_hud = snapshot;
    let settings = Settings {
        show_hud: false,
        ..Default::default()
    };
    no_hud.settings = &settings;
    let _ = ctx.run(Default::default(), |ctx| {
        game.draw_view(ctx, &mut state, screen, &no_hud)
    });
    assert!(state.hud_items().is_empty());
    state.set_editing(false);
    assert!(state.hud_items().is_empty());
}

#[test]
fn detached_argon_counters_keep_their_local_clip() {
    let ctx = Context::default();
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.));
    let settings = Settings::default();
    let stats = Stats::default();
    let view = snapshot(&settings, &stats, &[], 600.);
    let skin = Skin::default();
    let animation = LegacyAnimation::default();
    let mut text = HudText::default();
    text.update(&view, 0, false, true);
    let hud = argon::Layout::new(screen, field(screen));
    for kind in [Score, Accuracy, Combo] {
        let base = hud.region(kind, screen);
        let mut items = Vec::new();
        let output = ctx.run(Default::default(), |ctx| {
            let p = Painter::new(
                ctx.layer_painter(egui::LayerId::background())
                    .with_clip_rect(screen),
            );
            let frame = Frame {
                painter: &p,
                skin: &skin,
                screen,
                field: field(screen),
                view: &view,
                animation: &animation,
                text: &text,
                opacity: 1.,
                layout: Hud::Lazer,
                extras: None,
                editing: false,
            };
            let part = frame.inherited(kind, base, hud.scale, Drawing::Ritsu);
            let edit = Edit {
                position: [0.; 2],
                rotation: 20.,
                scale: [1.3, 1.3],
                ..part.geometry.initial
            };
            part.paint(&frame, edit, [255; 3], Some(&mut items));
        });
        let item = &items[0];
        // Argon plates and glyphs are egui meshes at the end of the pass.
        let mut count = 0;
        for primitive in ctx.tessellate(output.shapes, output.pixels_per_point) {
            let egui::epaint::Primitive::Mesh(mesh) = primitive.primitive else {
                continue;
            };
            for v in mesh.vertices {
                count += 1;
                let local = item.geometry.inverse(item.edit, v.pos);
                assert!(
                    base.expand(0.002).contains(local),
                    "{kind:?} {local:?} outside {base:?}"
                );
            }
        }
        assert!(count > 0);
    }
}

#[test]
fn imported_and_native_transforms_match_submitted_vertices() {
    let dir = tempfile::tempdir().unwrap();
    image::RgbaImage::from_pixel(120, 30, image::Rgba([255; 4]))
        .save(dir.path().join("scorebar-bg.png"))
        .unwrap();
    let mut skin = Skin::load(dir.path()).unwrap();
    let file = dir.path().join("layout.json");
    std::fs::write(
        &file,
        r#"{"FormatVersion":2,"Layers":[{"Elements":[
        {"Info":{"type":"osu.Game.Skinning.LegacyHealthDisplay, osu.Game",
        "anchor":18,"origin":18,"scale":{"x":-1.25,"y":0.8},"rotation":35}}
    ]}]}"#,
    )
    .unwrap();
    let mut layout = HudLayout::load(Some(&file), None, false);
    let ctx = Context::default();
    let recorder = Arc::new(Recorder::default());
    render::set_renderer(&ctx, Some(recorder.clone()));
    let screen = Rect::from_min_size(Pos2::new(83., 59.), vec2(1920., 1080.));
    let settings = Settings::default();
    let stats = Stats::default();
    let view = snapshot(&settings, &stats, &[], 600.);
    let mut draw = |layout: &HudLayout| {
        let mut items = Vec::new();
        let _ = ctx.run(Default::default(), |ctx| {
            skin.prepare(ctx);
            let p = Painter::new(
                ctx.layer_painter(egui::LayerId::background())
                    .with_clip_rect(screen),
            );
            hud(
                &p,
                &skin,
                screen,
                field(screen),
                &view,
                &LegacyAnimation::default(),
                &mut HudText::default(),
                Some(layout),
                &PieceSkins::default(),
                None,
                Some(&mut items),
            );
        });
        items.retain(|item| item.kind == Health);
        assert_eq!(items.len(), 1);
        let item = items.pop().unwrap();
        let frames = std::mem::take(&mut *recorder.0.lock().unwrap());
        let points: Vec<_> = frames
            .iter()
            .flat_map(|frame| frame.vertices.iter().map(|v| Pos2::from(v.pos)))
            .collect();
        let rect = item.geometry.base;
        for corner in [
            rect.left_top(),
            rect.left_bottom(),
            rect.right_top(),
            rect.right_bottom(),
        ] {
            let expected = item.geometry.transform(item.edit, corner);
            assert!(
                points.iter().any(|&p| (p - expected).length() < 0.001),
                "{expected:?} missing in {points:?}"
            );
        }
        assert!(item.contains(item.hit_center()));
        item
    };
    let imported = draw(&layout);
    assert_eq!(imported.edit.scale, [-1.25, 0.8]);
    assert_eq!(imported.edit.rotation, 35.);
    let edit = Edit {
        position: [45., 19.],
        scale: [1.5, 2.],
        rotation: -12.,
        opacity: 0.6,
        ..imported.edit
    };
    assert!(layout.edits.set(&imported, edit));
    assert_eq!(draw(&layout).edit, edit);
    assert!(layout.edits.reset(&imported.id));
    assert_eq!(draw(&layout), imported);
}

#[test]
fn legacy_link_transforms_the_progress_center_once_before_individual_edits() {
    let ctx = Context::default();
    let mut game = Gameplay::default();
    game.skin.active = true;
    let settings = Settings::default();
    let stats = Stats::default();
    let view = snapshot(&settings, &stats, &[], 600.);
    let screen = Rect::from_min_size(Pos2::new(52., 30.), vec2(1280., 720.));
    let s = legacy_scale(screen);
    let mut state = GameplayState::default();
    state.set_editing(true);
    let mut draw = |game: &Gameplay| {
        let _ = ctx.run(Default::default(), |ctx| {
            game.draw_view(ctx, &mut state, screen, &view)
        });
        [Health, Progress].map(|kind| {
            state
                .hud_items()
                .iter()
                .find(|i| i.kind == kind)
                .unwrap()
                .clone()
        })
    };
    let [hp, progress] = draw(&game);
    let layout = game.hud_layout.get_or_insert_default();
    layout.progress_linked = true;
    layout.progress_offset = [-120, 8];
    let mut edit = hp.edit;
    edit.position[0] += 15.;
    edit.rotation = 10.;
    edit.scale = [0.7, 1.2];
    assert!(layout.edits.set(&hp, edit));
    let [_, linked] = draw(&game);
    let target = hp
        .geometry
        .transform(edit, progress.hit_center() + vec2(-120., 8.) * s);
    assert!(linked.geometry.follows_health);
    assert!(linked.hit_center().distance(target) < 0.001);
    assert_eq!(linked.edit.rotation, edit.rotation);
    assert_eq!(linked.edit.scale, edit.scale);
    let mut individual = linked.edit;
    individual.position[0] += 10.;
    assert!(
        game.hud_layout
            .as_mut()
            .unwrap()
            .edits
            .set(&linked, individual)
    );
    let [_, moved] = draw(&game);
    assert!(moved.hit_center().distance(target + vec2(10. * s, 0.)) < 0.001);
}

#[test]
fn labels_reuse_unchanged_values_and_follow_each_preview() {
    let settings = Settings::default();
    let mut stats = Stats {
        score: 125,
        combo: 2,
        n300: 2,
        ..Default::default()
    };
    let mut a = HudText::default();
    let mut b = HudText::default();
    let mut view = snapshot(&settings, &stats, &[], 1200.);
    view.duration_ms = 61000.;
    a.update(&view, 100, true, true);
    assert_eq!(a.score.value, "125");
    assert_eq!(a.legacy_score.value, "100");
    assert_eq!(a.combo.value, "2x");
    assert_eq!(a.accuracy.value, "100.00%");
    assert_eq!(a.left.value, "−0:59");
    assert_eq!(a.percent.value, "1%");
    view.time_ms = 1999.;
    let previous = a.elapsed.value.as_ptr();
    a.update(&view, 101, true, true);
    assert_eq!(previous, a.elapsed.value.as_ptr());
    assert_eq!(a.legacy_score.value, "101");
    stats.misses = 1;
    let mut next = snapshot(&settings, &stats, &[], 2000.);
    next.duration_ms = 120000.;
    b.update(&next, 110, true, true);
    assert_eq!(b.elapsed.value, "0:02");
    assert_eq!(a.elapsed.value, "0:01");
    a.update(&next, 110, true, true);
    assert_eq!(a.judgments[3].value, "1");
    assert_eq!(a.accuracy.value, "66.67%");
    assert_eq!(a.left.value, "−1:58");
}

fn check_progress_anchor(skin: &Skin) {
    let ctx = Context::default();
    let settings = Settings::default();
    let mut text = HudText::default();
    for size in [vec2(1280., 720.), vec2(1920., 1080.), vec2(3440., 1440.)] {
        let screen = Rect::from_min_size(Pos2::new(79., 53.), size);
        let mut reference = None;
        for earned in [10000, 9801, 501, 0, 10000] {
            let stats = Stats {
                earned,
                possible: 10000,
                ..Default::default()
            };
            let view = snapshot(&settings, &stats, &[], 600.);
            let mut items = Vec::new();
            let _ = ctx.run(Default::default(), |ctx| {
                let p = Painter::new(
                    ctx.layer_painter(egui::LayerId::background())
                        .with_clip_rect(screen),
                );
                hud(
                    &p,
                    skin,
                    screen,
                    field(screen),
                    &view,
                    &LegacyAnimation::default(),
                    &mut text,
                    None,
                    &PieceSkins::default(),
                    None,
                    Some(&mut items),
                );
            });
            let center = items
                .iter()
                .find(|i| i.kind == Progress)
                .unwrap()
                .hit_center();
            let expected = *reference.get_or_insert(center);
            assert!(
                center.distance(expected) < 0.001,
                "{earned} at {size:?}: {center:?} vs {expected:?}"
            );
        }
    }
}

#[test]
fn the_keys_always_show_in_a_replay_and_otherwise_follow_the_setting() {
    let ctx = Context::default();
    render::set_renderer(&ctx, Some(Arc::new(Recorder::default())));
    let stats = Stats::default();
    for skinned in [false, true] {
        let mut game = Gameplay::default();
        game.skin.active = skinned;
        let shown = |show_keys, replay| {
            let settings = Settings {
                show_keys,
                ..Default::default()
            };
            let mut view = snapshot(&settings, &stats, &[], 600.);
            view.replay = replay;
            let mut state = GameplayState::default();
            state.set_editing(true);
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.));
            let _ = ctx.run(Default::default(), |ctx| {
                game.draw_view(ctx, &mut state, screen, &view)
            });
            let keys = state.hud_items().iter().find(|i| i.kind == Keys).unwrap();
            keys.edit.visible
        };
        assert!(shown(true, false) && shown(false, true) && !shown(false, false));
    }
    assert!(Settings::default().show_keys);
}
