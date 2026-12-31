//! Exercise the real render path without a window, player or score store.
use super::*;
use ritsu_contracts::{Settings, Stats};
use ritsu_framework::render::{Frame, Renderer, set_renderer};
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Recorder(Mutex<Vec<Frame>>);

impl Renderer for Recorder {
    fn submit(&self, frame: Frame) {
        self.0.lock().unwrap().push(frame);
    }
}

pub(super) fn snapshot<'a>(
    settings: &'a Settings,
    stats: &'a Stats,
    objects: &'a [Object],
    t: f64,
) -> GameplaySnapshot<'a> {
    GameplaySnapshot {
        mods: 0,
        config: &ritsu_contracts::advanced::NONE,
        settings,
        stats,
        objects,
        time_ms: t,
        replay: true,
        duration_ms: 5000.,
        first_hit_ms: 100.,
        preempt_ms: 450.,
        radius: 25.,
        cursor: [80. + t as f32 * 0.3, 125.],
        show_cursor: true,
        timing: &[],
        windows: [30., 80., 140.],
        health: (1. - t as f32 / 1000.).max(0.),
        break_progress: 0.,
        failed: false,
        tracking: false,
        pressed: t >= 100.,
        keys: u8::from(t >= 100.),
        spinner_progress: 0.,
        spinner_angle: 0.,
        spinner_rpm: 0.,
        leaving: &[],
        beat: None,
        presses: [0; 4],
        hits: &[],
        last_hit: None,
    }
}

#[test]
fn automatic_cursor_size_tracks_effective_circle_size() {
    let settings = Settings {
        auto_cursor_size: true,
        ..Default::default()
    };
    let stats = Stats::default();
    let mut view = snapshot(&settings, &stats, &[], 0.);
    for (cs, expected) in [(4., 1.), (5., 0.86), (7., 0.58)] {
        view.radius = (54.4 - 4.48 * cs) * 1.00041;
        assert!((cursor_size(&view) - expected).abs() < 0.001);
    }
}

#[test]
fn separate_views_rebuild_the_same_frame_after_a_seek() {
    let ctx = Context::default();
    let recorder = Arc::new(Recorder::default());
    set_renderer(&ctx, Some(recorder.clone()));
    let mut game = Gameplay::default();
    game.skin.cursor_expand = true;
    let settings = Settings::default();
    let before = Stats::default();
    let after = Stats {
        score: 300,
        combo: 1,
        n300: 1,
        ..Stats::default()
    };
    let notes = [
        Object {
            index: 0,
            combo_start: 0.,
            decoy: None,
            flick: None,
            pos: [40., 125.],
            start: 100.,
            end: 100.,
            number: 1,
            combo_index: 0,
            map_colour: None,
            marks: Default::default(),
            kind: Kind::Circle,
        },
        Object {
            index: 0,
            combo_start: 0.,
            decoy: None,
            flick: None,
            pos: [160., 125.],
            start: 200.,
            end: 1000.,
            number: 2,
            combo_index: 0,
            map_colour: None,
            marks: Default::default(),
            kind: Kind::Slider {
                path: [[160., 125.], [320., 125.], [400., 220.]].into(),
                repeats: 1,
                tick_positions: vec![],
            },
        },
    ];
    let early = snapshot(&settings, &before, &notes, 80.);
    let hit = snapshot(&settings, &after, &notes[1..], 110.);
    let target = snapshot(&settings, &after, &notes[1..], 150.);
    let late = snapshot(&settings, &after, &notes[1..], 800.);
    let left = Rect::from_min_size(Pos2::new(17., 29.), vec2(640., 480.));
    let right = left.translate(vec2(672., 0.));
    // Without notes: the letters of the counters have their own texture.
    let empty = ctx.run(Default::default(), |ctx| {
        game.prepare(ctx);
        for (stats, area, t) in [(&before, left, 80.), (&after, right, 800.)] {
            let empty = snapshot(&settings, stats, &[], t);
            game.draw_view(ctx, &mut GameplayState::default(), area, &empty);
        }
    });
    let (mut a, mut b) = (GameplayState::default(), GameplayState::default());
    let first = ctx.run(Default::default(), |ctx| {
        game.prepare(ctx);
        game.draw_view(ctx, &mut a, left, &early);
        game.draw_view(ctx, &mut b, right, &late);
    });
    let tracks: Vec<_> = first
        .textures_delta
        .set
        .iter()
        .filter(|(id, _)| {
            empty
                .textures_delta
                .set
                .iter()
                .all(|(other, _)| other != id)
        })
        .collect();
    assert_eq!(tracks.len(), 2);
    assert_ne!(
        tracks[0].0, tracks[1].0,
        "mutable sliders must own distinct textures"
    );
    assert_ne!(a.trail, b.trail);
    assert_ne!(a.counters, b.counters);
    let _ = ctx.run(Default::default(), |ctx| {
        game.draw_view(ctx, &mut a, left, &hit);
    });
    recorder.0.lock().unwrap().clear();
    b.reset();
    game.advance(&mut b, right, &early);
    game.advance(&mut b, right, &hit);
    assert!(recorder.0.lock().unwrap().is_empty());
    let output = ctx.run(Default::default(), |ctx| {
        game.draw_view(ctx, &mut a, left, &target);
        game.draw_view(ctx, &mut b, right, &target);
    });
    assert_eq!(a.trail, b.trail);
    assert!(a.trail.len() > 2);
    assert_eq!(a.cursor_expansion, b.cursor_expansion);
    assert!(a.cursor_expansion > 1.);
    assert_eq!(a.counters, b.counters);
    assert_eq!(b.previous_note.as_ref().unwrap().start, 100.);
    assert_eq!(a.slider_metrics().live_textures, 1);
    assert_eq!(a.slider_metrics().projected_points, 0);
    assert_eq!(a.slider_metrics().projection_hits, 1);
    assert_eq!(b.slider_metrics().projected_points, 3);
    assert_eq!(a.slider_metrics().cache_hits, 1);
    assert_eq!(b.slider_metrics().created, 1);
    assert_eq!(b.slider_metrics().partial_updates, 1);
    assert!(b.slider_metrics().rasterized_pixels > 0);
    assert_eq!(
        output.platform_output.cursor_icon,
        egui::CursorIcon::Default
    );
    for shape in output.shapes {
        assert!(left.contains_rect(shape.clip_rect) || right.contains_rect(shape.clip_rect));
    }

    let frames = recorder.0.lock().unwrap();
    let geometry = |r: Rect| {
        frames
            .iter()
            .filter(|f| f.clip == Some([r.left(), r.top(), r.right(), r.bottom()]))
            .flat_map(|f| f.vertices.iter())
            .map(|v| (Pos2::from(v.pos) - r.min, v.uv, v.color))
            .collect::<Vec<_>>()
    };
    let (l, r) = (geometry(left), geometry(right));
    assert!(!l.is_empty());
    assert_eq!(l.len(), r.len());
    for ((xy, uv, color), (other, other_uv, other_color)) in l.iter().zip(&r) {
        assert!((*xy - *other).length() < 0.001);
        assert_eq!(uv, other_uv);
        assert_eq!(color, other_color);
    }
    drop(frames);
    let _ = ctx.run(Default::default(), |ctx| {
        game.draw_view(ctx, &mut b, right, &target);
    });
    assert_eq!(a.trail, b.trail);
    assert_eq!(a.counters, b.counters);
    assert_eq!(a.cursor_expansion, b.cursor_expansion);
    assert_eq!(b.slider_metrics().created, 0);
    assert_eq!(b.slider_metrics().partial_updates, 0);
    assert_eq!(b.slider_metrics().rasterized_pixels, 0);
    assert_eq!(b.slider_metrics().cache_hits, 1);
}

#[test]
fn slider_projection_tracks_curve_identity_field_and_lifetime() {
    let ctx = Context::default();
    let game = Gameplay::default();
    let settings = Settings {
        snake_out: true,
        ..Default::default()
    };
    let stats = Stats::default();
    let mut state = GameplayState::default();
    let mut draw = |screen, notes: &[Object], t| {
        let _ = ctx.run(Default::default(), |ctx| {
            game.draw_view(
                ctx,
                &mut state,
                screen,
                &snapshot(&settings, &stats, notes, t),
            );
        });
        state.slider_metrics()
    };
    let mut notes = [Object {
        index: 0,
        combo_start: 0.,
        decoy: None,
        flick: None,
        pos: [40., 125.],
        start: 100.,
        end: 1000.,
        number: 1,
        combo_index: 0,
        map_colour: None,
        marks: Default::default(),
        kind: Kind::Slider {
            path: [[40., 125.], [40., 125.], [120., 225.], [200., 225.]].into(),
            repeats: 1,
            tick_positions: vec![[120., 225.]],
        },
    }];
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(640., 480.));
    assert_eq!(draw(screen, &notes, 100.).projected_points, 4);
    let animated = draw(screen, &notes, 500.);
    assert_eq!(animated.projection_hits, 1);
    assert_eq!(animated.partial_updates, 1);
    assert_eq!(draw(screen, &notes, 500.).partial_updates, 0);
    let bigger = Rect::from_min_size(Pos2::ZERO, vec2(800., 600.));
    assert_eq!(draw(bigger, &notes, 500.).projected_points, 4);
    let moved = bigger.translate(vec2(1., 2.));
    assert_eq!(draw(moved, &notes, 500.).projected_points, 4);
    // Same start, number of samples and bounds, different interior.
    if let Kind::Slider { path, .. } = &mut notes[0].kind {
        Arc::make_mut(path)[2] = [120., 125.];
    }
    let replaced = draw(moved, &notes, 500.);
    assert_eq!(replaced.projected_points, 4);
    assert_eq!(replaced.live_projections, 1);
    assert_eq!(replaced.created, 1);
    assert_eq!(draw(moved, &notes, 499.).projected_points, 4);
    assert_eq!(draw(moved, &[], 501.).live_projections, 0);
    assert_eq!(draw(moved, &notes, 502.).projected_points, 4);
}

#[test]
fn first_circle_renders_during_negative_approach_time() {
    let ctx = Context::default();
    let recorder = Arc::new(Recorder::default());
    set_renderer(&ctx, Some(recorder.clone()));
    let mut game = Gameplay::default();
    let settings = Settings {
        show_hud: false,
        playfield_border: false,
        ..Default::default()
    };
    let stats = Stats::default();
    let notes = [Object {
        index: 0,
        combo_start: 0.,
        decoy: None,
        flick: None,
        pos: [256., 192.],
        start: 100.,
        end: 100.,
        number: 1,
        combo_index: 0,
        map_colour: None,
        marks: Default::default(),
        kind: Kind::Circle,
    }];
    let mut draw = |objects: &[Object], time| {
        let mut view = snapshot(&settings, &stats, objects, time);
        view.show_cursor = false;
        let _ = ctx.run(Default::default(), |ctx| game.draw(ctx, &view));
        recorder
            .0
            .lock()
            .unwrap()
            .drain(..)
            .map(|frame| frame.vertices.len())
            .sum::<usize>()
    };
    let empty = draw(&[], -351.);
    assert!(draw(&notes, -200.) > empty);
    assert!(draw(&notes, 0.) > empty);
}

#[test]
fn visibility_mods_render_with_approach_and_flashlight() {
    use ritsu_contracts::profiles::PlayConfig;
    let ctx = Context::default();
    let recorder = Arc::new(Recorder::default());
    set_renderer(&ctx, Some(recorder.clone()));
    let settings = Settings {
        show_hud: false,
        playfield_border: false,
        ..Default::default()
    };
    let stats = Stats::default();
    let notes = [Object {
        index: 0,
        combo_start: 0.,
        decoy: None,
        flick: None,
        pos: [256., 192.],
        start: 1000.,
        end: 1000.,
        number: 2,
        combo_index: 1,
        map_colour: None,
        marks: Default::default(),
        kind: Kind::Circle,
    }];
    let draw = |code: &str, time: f64| {
        let mut game = Gameplay::default();
        let mut c = PlayConfig::standard(0);
        c.toggle(code);
        let mut notes = notes.clone();
        if code == "DFK" {
            notes[0].flick = Some(ritsu_contracts::visual_mods::Flick {
                direction: [0., 1.],
                rejected_at: Some(760.),
            });
        }
        let mut view = snapshot(&settings, &stats, &notes, time);
        view.show_cursor = false;
        view.config = &c;
        view.mods = c.mods;
        if code == "BU" {
            view.hits = &[([130., 130.], 300, 500.)];
        }
        let amount = visibility::scale(&view, &notes[0]).unwrap_or(1.);
        let _ = ctx.run(Default::default(), |ctx| game.draw(ctx, &view));
        let vertices = recorder
            .0
            .lock()
            .unwrap()
            .drain(..)
            .map(|frame| frame.vertices.len())
            .sum::<usize>();
        (vertices, amount)
    };
    let normal = draw("", 775.).0;
    assert!(draw("BU", 775.).0 > normal);
    assert_eq!(draw("TP", 775.).1, 0.75);
    assert!(draw("DFK", 775.).0 > 0);
    for code in ["BR", "FR", "SY", "SI", "AD", "TR", "DP", "WG", "MG", "RP"] {
        assert!(draw(code, 775.).0 > 0, "{code}");
    }
    let trace = draw("TC", 775.).0;
    assert!(trace > 0 && trace < normal);
    assert!(draw("FL", 775.).0 > normal);
    assert!(draw("GR", 775.).1 < 1.);
    assert!(draw("DF", 775.).1 > 1.);
    assert_eq!(draw("DF", 1000.).1, 1.);
}

#[test]
fn the_cursor_moves_without_a_trail_while_the_play_waits() {
    let ctx = Context::default();
    set_renderer(&ctx, Some(Arc::new(Recorder::default())));
    let mut game = Gameplay::default();
    let (settings, stats) = (Settings::default(), Stats::default());
    let mut trail = |back: Option<extras::Back>| {
        game.extras = Some(extras::Extras {
            back,
            ..Default::default()
        });
        for x in 0..20 {
            let mut view = snapshot(&settings, &stats, &[], 1000.);
            view.cursor = [x as f32 * 20., 100.];
            let _ = ctx.run(Default::default(), |ctx| game.draw(ctx, &view));
        }
        game.player.trail.len()
    };
    assert!(trail(None) > 0);
    let back = extras::Back {
        at: [100., 100.],
        elapsed: 1.,
    };
    assert_eq!(trail(Some(back)), 0);
}

#[test]
fn cinema_only_renders_the_background() {
    let ctx = Context::default();
    let recorder = Arc::new(Recorder::default());
    set_renderer(&ctx, Some(recorder.clone()));
    let mut game = Gameplay::default();
    let settings = Settings::default();
    let stats = Stats::default();
    let mut config = ritsu_contracts::profiles::PlayConfig::standard(0);
    config.toggle("CN");
    let mut view = snapshot(&settings, &stats, &[], 100.);
    view.config = &config;
    let output = ctx.run(Default::default(), |ctx| game.draw(ctx, &view));
    assert!(game.player.trail.is_empty());
    assert!(output.shapes.len() <= 1);
    assert!(
        recorder
            .0
            .lock()
            .unwrap()
            .iter()
            .map(|f| f.vertices.len())
            .sum::<usize>()
            <= 4
    );
}

#[test]
fn a_plain_backdrop_hides_the_picture_of_the_beatmap() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bg.png");
    image::RgbaImage::from_pixel(8, 8, image::Rgba([200, 10, 10, 255]))
        .save(&path)
        .unwrap();
    let recorder = Arc::new(Recorder::default());
    let ctx = Context::default();
    set_renderer(&ctx, Some(recorder.clone()));
    let mut game = Gameplay::default();
    let picture = crate::background::PreparedBackground::load(Some(&path));
    game.background.install(picture, None);
    let (settings, stats) = (Settings::default(), Stats::default());
    let mut shown = |backdrop| {
        recorder.0.lock().unwrap().clear();
        game.backdrop = backdrop;
        let _ = ctx.run(Default::default(), |ctx| {
            game.draw(ctx, &snapshot(&settings, &stats, &[], 0.));
        });
        let egui::TextureId::Managed(id) = game.background.texture().unwrap().id() else {
            unreachable!()
        };
        let picture = ritsu_framework::render::TextureId::Managed(id);
        let frames = recorder.0.lock().unwrap();
        frames
            .iter()
            .flat_map(|f| &f.batches)
            .any(|b| b.texture == picture)
    };
    assert!(shown(None));
    assert!(!shown(Some(Color32::from_rgb(15, 14, 22))));
}

#[test]
fn the_background_follows_the_cursor_and_never_leaves_the_window() {
    let ctx = Context::default();
    let mut game = Gameplay::default();
    let (settings, stats) = (Settings::default(), Stats::default());
    for step in 0..100 {
        let mut view = snapshot(&settings, &stats, &[], f64::from(step) * 16.);
        view.cursor = [900., 192.];
        let _ = ctx.run(Default::default(), |ctx| game.draw(ctx, &view));
    }
    let sway = game.player.sway;
    // Against the cursor, and no further than the edge of the playfield.
    assert!(
        (-1. ..-0.99).contains(&sway.x) && sway.y.abs() < 0.01,
        "{sway:?}"
    );
}

#[test]
fn a_judged_circle_or_head_goes_away_over_time() {
    use ritsu_contracts::{HitEffect, Judged, Marks};
    let ctx = Context::default();
    let recorder = Arc::new(Recorder::default());
    set_renderer(&ctx, Some(recorder.clone()));
    let stats = Stats::default();
    let circle = Object {
        index: 0,
        combo_start: 0.,
        decoy: None,
        flick: None,
        pos: [256., 192.],
        start: 1000.,
        end: 1000.,
        number: 1,
        combo_index: 0,
        map_colour: None,
        kind: Kind::Circle,
        marks: Marks {
            head: Some(Judged {
                result: 300,
                at: 990.,
            }),
            ..Default::default()
        },
    };
    let draw = |objects: &[Object], leaving: &[Object], time, hit_effect| {
        let settings = Settings {
            show_hud: false,
            playfield_border: false,
            hit_effect,
            hit_lighting: false,
            ..Default::default()
        };
        let mut view = snapshot(&settings, &stats, objects, time);
        view.show_cursor = false;
        view.leaving = leaving;
        let mut game = Gameplay::default();
        let _ = ctx.run(Default::default(), |ctx| game.draw(ctx, &view));
        let frames = recorder.0.lock().unwrap().drain(..).collect::<Vec<_>>();
        frames.iter().map(|f| f.vertices.len()).sum::<usize>()
    };
    let gone = std::slice::from_ref(&circle);
    let empty = draw(&[], &[], 1000., HitEffect::Burst);
    assert!(draw(&[], gone, 1000., HitEffect::Burst) > empty);
    assert!(draw(&[], gone, 1500., HitEffect::Burst) > empty);
    assert_eq!(draw(&[], gone, 1700., HitEffect::Burst), empty);
    assert_eq!(draw(&[], gone, 990., HitEffect::Instant), empty);
    // The usual fade, without the animation.
    assert!(draw(&[], gone, 1040., HitEffect::Classic) > empty);
    assert_eq!(draw(&[], gone, 1055., HitEffect::Classic), empty);

    // Grey first, then a flash on the beats of a chorus.
    let colours = |time: f64, kiai| {
        let settings = Settings {
            show_hud: false,
            playfield_border: false,
            ..Default::default()
        };
        let mut waiting = circle.clone();
        waiting.marks = Marks::default();
        let objects = [waiting];
        let mut view = snapshot(&settings, &stats, &objects, time);
        (view.show_cursor, view.preempt_ms) = (false, 1200.);
        view.beat = Some(ritsu_contracts::home::Beat {
            index: 0,
            phase: 0.,
            length_ms: 400.,
            kiai,
        });
        let mut game = Gameplay::default();
        let _ = ctx.run(Default::default(), |ctx| game.draw(ctx, &view));
        let frames = recorder.0.lock().unwrap().drain(..).collect::<Vec<_>>();
        let all = frames.iter().flat_map(|f| &f.vertices);
        let whitest = all
            .clone()
            .map(|v| v.color[0].min(v.color[1]).min(v.color[2]));
        let lights = all.filter(|v| v.color[3] == 0 && v.color != [0; 4]).count();
        (whitest.max().unwrap(), lights)
    };
    assert!((190..200).contains(&colours(500., false).0));
    assert_eq!(colours(800., false), (255, 0));
    assert!(colours(800., true).1 > 0);

    // The head of a slider hit early loses its approach circle at once, and
    // one that is not judged yet stays after its start.
    let mut slider = circle.clone();
    slider.end = 3000.;
    slider.kind = Kind::Slider {
        path: [[256., 192.], [356., 192.]].into(),
        repeats: 1,
        tick_positions: vec![],
    };
    let mut waiting = slider.clone();
    waiting.marks = Marks::default();
    let count =
        |slider: &Object, time| draw(std::slice::from_ref(slider), &[], time, HitEffect::Burst);
    assert!(count(&waiting, 1100.) > count(&slider, 1700.));
    let body = count(&slider, 2900.);
    slider.end = 2900.;
    let ended = [slider];
    assert!(body > empty);
    assert!(draw(&[], &ended, 2920., HitEffect::Burst) > empty);
    // Argon has no end circle left once the ball fades.
    assert_eq!(draw(&[], &ended, 3000., HitEffect::Burst), empty);
    assert_eq!(draw(&[], &ended, 3141., HitEffect::Burst), empty);
}

#[test]
fn click_lighting_is_behind_the_next_circle() {
    let ctx = Context::default();
    let recorder = Arc::new(Recorder::default());
    set_renderer(&ctx, Some(recorder.clone()));
    let settings = Settings {
        hit_effect: HitEffect::Instant,
        hit_lighting: true,
        show_hud: false,
        playfield_border: false,
        ..Default::default()
    };
    let stats = Stats::default();
    let mut object = Object {
        index: 0,
        combo_start: 0.,
        decoy: None,
        flick: None,
        pos: [256., 192.],
        start: 1000.,
        end: 1000.,
        number: 1,
        combo_index: 1,
        map_colour: None,
        kind: Kind::Circle,
        marks: Default::default(),
    };
    let objects = [object.clone()];
    object.marks.head = Some(Judged {
        at: 600.,
        result: 300,
    });
    let leaving = [object];
    let mut view = snapshot(&settings, &stats, &objects, 900.);
    view.show_cursor = false;
    view.leaving = &leaving;
    view.preempt_ms = 1200.;
    let mut game = Gameplay::default();
    game.skin.active = true;
    let _ = ctx.run(Default::default(), |ctx| game.draw(ctx, &view));
    let frames = recorder.0.lock().unwrap();
    let mut vertices = frames.iter().flat_map(|f| &f.vertices);
    let light = vertices
        .clone()
        .position(|v| v.color[3] == 0 && v.color != [0; 4])
        .unwrap();
    let solid = vertices.position(|v| v.color == [255; 4]).unwrap();
    assert!(light < solid);
}

#[test]
fn followpoints_settle_at_the_target_circle_scale() {
    let (offset, scale) = follow_transform(0.5, 32.);
    assert_eq!((offset, scale), (0.025, 0.5625));
    assert_eq!(follow_transform(0., 32.), (0.1, 0.75));
    assert_eq!(follow_transform(1., 32.), (0., 0.5));
    assert_eq!(follow_transform(1., 16.), (0., 0.25));
}
