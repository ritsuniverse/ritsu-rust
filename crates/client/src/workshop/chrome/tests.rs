use super::*;
use crate::{
    hud_edit::{Edits, Geometry, Item},
    layout::HudKind,
};
use egui::{Event, Modifiers, PointerButton, RawInput};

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
        let pos = pos2(x, 55.);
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
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 200.))),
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
