use super::*;

fn screen() -> Region {
    Region::new(Rect::from_min_size(pos2(10., 10.), vec2(600., 40.)))
}

fn frame<R>(ctx: &Context, mut run: impl FnMut(&Painter) -> R) -> (R, egui::FullOutput) {
    let mut out = None;
    let output = ctx.run(Default::default(), |ctx| {
        out = Some(run(&ctx.layer_painter(egui::LayerId::background())));
    });
    (out.unwrap(), output)
}

const TEXT: Label = Label::new(20., Color32::WHITE);

#[test]
fn weight_really_changes_the_letters() {
    let ctx = Context::default();
    let (widths, _) = frame(&ctx, |p| {
        [300, 600, 900].map(|w| TEXT.weight(w).measure(p.ctx(), "Kaleido Rain").x)
    });
    assert!(widths[0] < widths[1] && widths[1] < widths[2], "{widths:?}");
}

#[test]
fn japanese_korean_and_symbols_have_real_glyphs() {
    let ctx = Context::default();
    frame(&ctx, |p| {
        Engine::with(p.ctx(), |e| {
            let style = Style::new(20., 600, false);
            for text in ["終電の海", "夜行列車 feat. 初音ミク", "Ünïcødé Привет"]
            {
                let line = e.line(text, style, None);
                assert!(line.glyphs.iter().all(|g| g.glyph_id != 0), "{text}");
                assert!(!e.system_loaded(), "{text}");
            }
            #[cfg(windows)]
            for text in ["한국어", "★ ♪ →"] {
                let line = e.line(text, style, None);
                assert!(line.glyphs.iter().all(|g| g.glyph_id != 0), "{text}");
            }
        });
    });
}

#[test]
fn long_names_end_with_an_ellipsis_inside_their_region() {
    let ctx = Context::default();
    let long = "The Long Way Home (feat. everyone we met on the road that summer)";
    let ((short, full), _) = frame(&ctx, |p| {
        let cell = screen().anchor(Align2::LEFT_CENTER, vec2(150., 40.));
        let short = TEXT.paint(p, cell, Align2::LEFT_CENTER, long);
        (short, TEXT.measure(p.ctx(), long).x)
    });
    assert!(full > 400.);
    assert!(short.width() <= 151. && short.width() > 110., "{short:?}");
}

#[test]
fn alignment_keeps_one_baseline_for_every_script() {
    let ctx = Context::default();
    frame(&ctx, |p| {
        let a = TEXT.paint(p, screen(), Align2::RIGHT_CENTER, "Rain");
        let b = TEXT.paint(p, screen(), Align2::RIGHT_CENTER, "雨");
        assert_eq!(a.y_range(), b.y_range());
        assert!((a.right() - 610.).abs() < 0.01 && (b.right() - 610.).abs() < 0.01);
        assert!((a.center().y - 30.).abs() < 0.01);
    });
}

#[test]
fn glyphs_sit_on_physical_pixels_and_upload_once() {
    let ctx = Context::default();
    ctx.set_pixels_per_point(1.25);
    frame(&ctx, |_| ());
    let paint = |p: &Painter| TEXT.paint(p, screen(), Align2::LEFT_CENTER, "Glass Harbor");
    let (_, first) = frame(&ctx, paint);
    let uploads = |o: &egui::FullOutput| o.textures_delta.set.len();
    assert!(uploads(&first) > 5);
    let mut corners = 0;
    for shape in &first.shapes {
        if let Shape::Mesh(mesh) = &shape.shape {
            for v in &mesh.vertices {
                let px = v.pos * 1.25;
                assert!((px - px.round()).length() < 0.01, "{px:?}");
                corners += 1;
            }
        }
    }
    // Eleven letters: the space has no picture.
    assert_eq!(corners, 11 * 4);
    let (_, second) = frame(&ctx, paint);
    assert_eq!(uploads(&second), 0);
}

#[test]
fn changing_digits_do_not_move_their_neighbours() {
    let ctx = Context::default();
    frame(&ctx, |p| {
        let w = |t| TEXT.tabular().measure(p.ctx(), t).x;
        assert!((w("111,111") - w("888,888")).abs() < 0.01);
    });
}

#[test]
fn control_characters_stay_on_one_line() {
    let ctx = Context::default();
    frame(&ctx, |p| {
        let broken = TEXT.measure(p.ctx(), "Red\nMarble\u{0}").x;
        let clean = TEXT.measure(p.ctx(), "Red Marble ").x;
        assert!((broken - clean).abs() < 0.01);
    });
}

#[test]
fn unused_lines_leave_the_cache() {
    let ctx = Context::default();
    let count = |ctx: &Context| Engine::with(ctx, |e| e.cached_lines());
    frame(&ctx, |p| {
        for i in 0..50 {
            TEXT.measure(p.ctx(), &i.to_string());
        }
    });
    assert_eq!(count(&ctx), 50);
    for _ in 0..600 {
        frame(&ctx, |p| TEXT.measure(p.ctx(), "kept"));
    }
    assert_eq!(count(&ctx), 1);
}

#[test]
fn long_texts_wrap_and_long_words_are_cut() {
    let ctx = Context::default();
    frame(&ctx, |p| {
        let width = TEXT.measure(p.ctx(), "0123456789").x;
        for text in [
            "Could not read the beatmap of this folder",
            "C:/a/very/long/path/without/any/space/to/cut/it",
            "終電の海終電の海終電の海終電の海",
        ] {
            let lines = TEXT.lines(p.ctx(), text, width);
            assert!(lines.len() > 1, "{lines:?}");
            for line in &lines {
                assert!(TEXT.measure(p.ctx(), line).x <= width + 0.01, "{line}");
            }
            let joined: String = lines.concat();
            assert_eq!(joined.replace(' ', ""), text.replace(' ', ""));
        }
        assert_eq!(TEXT.lines(p.ctx(), "short", width), ["short"]);
        assert!(TEXT.lines(p.ctx(), "", width).is_empty());
    });
}

/// cargo test --release -p ritsu-framework --lib text_cost -- --ignored --nocapture
#[test]
#[ignore = "prints timings, no fixed limit"]
fn text_cost() {
    use std::time::Instant;
    let ctx = Context::default();
    let start = Instant::now();
    frame(&ctx, |p| TEXT.measure(p.ctx(), "a"));
    eprintln!("first line, fonts included: {:?}", start.elapsed());
    let names: Vec<_> = (0..200)
        .map(|i| format!("終電の海 Kaleido Rain {i}"))
        .collect();
    let paint = |p: &Painter| {
        for name in &names {
            TEXT.paint(p, screen(), Align2::LEFT_CENTER, name);
        }
    };
    for label in ["200 new lines", "200 known lines"] {
        let start = Instant::now();
        frame(&ctx, paint);
        eprintln!("{label}: {:?}", start.elapsed());
    }
}

#[test]
fn the_edges_of_letters_are_not_brighter_than_their_coverage() {
    let ctx = Context::default();
    let (_, output) = frame(&ctx, |p| {
        TEXT.at(p, pos2(20., 20.), Align2::LEFT_TOP, "Search")
    });
    let mut soft = 0;
    for (_, delta) in &output.textures_delta.set {
        let egui::ImageData::Color(image) = &delta.image else {
            continue;
        };
        for c in &image.pixels {
            assert_eq!([c.r(), c.g(), c.b()], [c.a(); 3], "an edge that glows");
            soft += usize::from(c.a() > 0 && c.a() < 255);
        }
    }
    assert!(soft > 20, "{soft}");
}

#[test]
fn every_letter_has_its_place_on_the_line() {
    let ctx = Context::default();
    let label = Label::new(24., egui::Color32::WHITE);
    let _ = ctx.run(Default::default(), |ctx| {
        for text in ["", "office Wi", "愛のスキマ", "e\u{301}a"] {
            let columns = label.columns(ctx, text);
            assert_eq!(columns.len(), text.chars().count() + 1, "{text}");
            assert!(columns.is_sorted(), "{text}: {columns:?}");
            assert_eq!(columns.last(), Some(&label.measure(ctx, text).x));
        }
        let columns = label.columns(ctx, "Wi");
        assert!(columns[1] - columns[0] > 2. * (columns[2] - columns[1]));
    });
}

#[test]
fn small_texts_grow_and_keep_their_order() {
    let reading = Reading {
        larger: true,
        clearer: false,
        unit: 10.,
    };
    assert_eq!(reading.height(16.), 16. * Reading::GROWTH);
    assert_eq!(reading.height(30.), 30.);
    let sizes: Vec<_> = (10..40).map(|s| reading.height(s as f32)).collect();
    assert!(sizes.windows(2).all(|w| w[0] < w[1]));
    let label = Label::new(16., Color32::WHITE);
    let usual = label.line_height();
    set_reading(reading);
    assert!((label.line_height() / usual - Reading::GROWTH).abs() < 1e-4);
    set_reading(Reading::default());
    assert_eq!(label.line_height(), usual);
}

#[test]
fn clearer_greys_are_whiter_and_keep_their_opacity() {
    let grey = Color32::from_rgb(157, 153, 179);
    assert_eq!(readable(grey), grey);
    set_reading(Reading {
        clearer: true,
        ..Default::default()
    });
    let seen = readable(grey);
    assert!(
        seen.r() > 195 && seen.g() > 195 && seen.b() > 200,
        "{seen:?}"
    );
    let ink = Color32::from_rgb(43, 6, 22);
    assert_eq!(readable(ink), ink);
    let pink = readable(Color32::from_rgb(255, 102, 171));
    assert!(pink.r() == 255 && pink.g() < 140);
    let faded = readable(grey.gamma_multiply(0.5));
    assert!(faded.a().abs_diff(grey.gamma_multiply(0.5).a()) <= 1);
    set_reading(Reading::default());
}

#[test]
fn a_larger_text_shrinks_before_it_is_cut() {
    let ctx = Context::default();
    let paint = |larger| {
        painted(&ctx);
        let _ = ctx.run(Default::default(), |ctx| {
            let label = Label::new(16., Color32::WHITE);
            let room = label.measure(ctx, "Best score").x + 2.;
            set_reading(Reading {
                larger,
                clearer: false,
                unit: 10.,
            });
            let place = Rect::from_min_size(pos2(5., 5.), vec2(room, 20.));
            let p = ctx.layer_painter(egui::LayerId::background());
            label.paint(&p, Region::new(place), Align2::LEFT_CENTER, "Best score");
            set_reading(Reading::default());
        });
        painted(&ctx).pop().unwrap()
    };
    let (usual, larger) = (paint(false), paint(true));
    assert!(!usual.cut && !larger.cut);
    assert!(larger.rect.height() >= usual.rect.height());
}

#[test]
#[cfg(windows)]
fn chinese_texts_keep_one_font_and_japanese_comes_back() {
    let ctx = Context::default();
    let fonts = |ctx: &Context| {
        let mut found = Vec::new();
        frame(ctx, |p| {
            Engine::with(p.ctx(), |e| {
                let line = e.line("设置直接骨", Style::new(20., 600, false), None);
                found = line.glyphs.iter().map(|g| g.font_id).collect::<Vec<_>>();
            });
        });
        found
    };
    let mixed = fonts(&ctx);
    assert!(mixed.iter().any(|id| *id != mixed[0]));
    super::prefer_chinese(&ctx, true);
    let one = fonts(&ctx);
    assert!(one.iter().all(|id| *id == one[0]));
    super::prefer_chinese(&ctx, false);
    let back = fonts(&ctx);
    assert!(back.iter().any(|id| *id != back[0]));
}
