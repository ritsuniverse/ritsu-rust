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
                    &counters,
                    layout,
                    &pieces,
                );
            });
            let frames = std::mem::take(&mut *recorder.0.lock().unwrap());
            if layout.is_some_and(|l| l.nodes.is_empty()) {
                assert!(frames.is_empty());
                continue;
            }
            let offset = if layout.is_some() {
                vec2(5., 7.) * s
            } else {
                Vec2::ZERO
            };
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
