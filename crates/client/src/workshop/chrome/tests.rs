use super::*;
use crate::{
    hud_edit::{Edits, Geometry, Item},
    layout::HudKind,
};
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput};

fn sample() -> Item {
    let base = Rect::from_center_size(pos2(100., 50.), vec2(60., 20.));
    let geometry = Geometry::new(base, Rect::from_min_size(Pos2::ZERO, vec2(600., 400.)), 1.);
    Item {
        id: "hud.score".into(),
        kind: HudKind::Score,
        geometry,
        edit: geometry.initial,
        hit: base,
        secondary_hit: None,
    }
}

#[test]
fn narrow_layer_row_clicks_keep_selection_visibility_and_lock_separate() {
    let ctx = Context::default();
    let mut panel = Panel::default();
    let item = sample();
    let mut edits = Edits::default();
    let mut draw = |pos: Pos2, pressed: bool| {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(218., 680.))),
                events: vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        panel.hud_inspector(ui, std::slice::from_ref(&item), &mut edits);
                        assert!(ui.min_rect().width() <= 218.1);
                    });
            },
        );
        (
            panel.canvas.is_selected(&item.id),
            edits.get(&item.id, item.geometry),
        )
    };
    draw(Pos2::ZERO, false);
    let mut click = |x| {
        let pos = pos2(x, 44.);
        draw(pos, true);
        draw(pos, false)
    };
    let (selected, e) = click(50.);
    assert!(selected && e.visible && !e.locked);
    let (selected, e) = click(175.);
    assert!(selected && !e.visible && !e.locked);
    let (selected, e) = click(203.);
    assert!(selected && !e.visible && e.locked);
}

#[test]
fn chrome_fits_narrow_and_wide_workshop_bars() {
    for width in [420., 800., 1280., 1920.] {
        let ctx = Context::default();
        let mut panel = Panel::default();
        let mut sources = Sources::default();
        let long = "A very long title with a difficulty and an artist".repeat(4);
        let project = Project {
            items: &[],
            item_view: None,
            title: &long,
            skin: &long,
            skins: &[],
            active_skin: None,
            until: 1000.,
            sources: &mut sources,
            editor: None,
            editor_error: "",
            dirty: true,
            has_recording: false,
            local_map: false,
            can_drag: false,
        };
        let out = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, width * 0.5625))),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        panel.header(ui, &project);
                        let actions = panel.footer(ui, &project);
                        assert!(!actions.close && !actions.save);
                        assert!(ui.min_rect().width() <= width + 0.1);
                    });
            },
        );
        for shape in out.shapes {
            if let egui::Shape::Text(t) = shape.shape {
                assert!(
                    t.pos.x >= -1. && t.pos.x + t.galley.size().x <= width + 1.,
                    "{} at {}",
                    t.galley.text(),
                    t.pos.x
                );
            }
        }
    }
}

#[test]
fn category_and_footer_clicks_match_the_workshop_layout() {
    let ctx = Context::default();
    let mut panel = Panel::default();
    let mut sources = Sources::default();
    let project = Project {
        items: &[],
        item_view: None,
        title: "Sample",
        skin: "Argon",
        skins: &[],
        active_skin: None,
        until: 1000.,
        sources: &mut sources,
        editor: None,
        editor_error: "",
        dirty: false,
        has_recording: false,
        local_map: false,
        can_drag: false,
    };
    let mut frame = |pos: Pos2, pressed: bool| {
        let mut actions = FooterActions::default();
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.))),
                events: vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        let mut child = |x, y, w, h| {
                            ui.new_child(
                                egui::UiBuilder::new()
                                    .max_rect(Rect::from_min_size(pos2(x, y), vec2(w, h))),
                            )
                        };
                        panel.categories(&mut child(39., 143., 194., 506.), &project);
                        actions = panel.footer(&mut child(0., 662., 1280., 58.), &project);
                    });
            },
        );
        (panel.category, actions, panel.library)
    };
    frame(Pos2::ZERO, false);
    let mut click = |x, y| {
        frame(pos2(x, y), true);
        frame(pos2(x, y), false)
    };
    for (y, category) in [
        (251., Category::Circles),
        (295., Category::Sliders),
        (339., Category::Spinners),
        (382., Category::Cursor),
        (425., Category::Sounds),
        (469., Category::Elements),
        (207., Category::Gameplay),
    ] {
        let (selected, _, library) = click(106., y);
        assert_eq!(selected, category);
        assert_eq!(library, category != Category::Gameplay);
    }
    assert!(click(112., 686.).1.close);
    assert!(click(322., 685.).1.reset);
    assert!(click(431., 686.).1.compare);
    assert!(!click(541., 686.).1.save);
    assert!(click(650., 685.).1.library);
    assert!(click(760., 685.).1.full);
}

#[test]
fn picker_names_keep_dotted_folder_names_and_strip_archive_extensions() {
    assert_eq!(crate::skin_name(Path::new("WhiteCat 2.1")), "WhiteCat 2.1");
    assert_eq!(
        crate::skin_name(Path::new("WhiteCat 2.1.OSK")),
        "WhiteCat 2.1"
    );
    assert_eq!(crate::skin_name(Path::new("Amber.zip")), "Amber");
}
