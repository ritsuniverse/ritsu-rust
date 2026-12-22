use super::*;
use egui::{Event, Modifiers, PointerButton, RawInput, pos2};
fn item(id: &str, x: f32) -> Item {
    let base = Rect::from_min_size(pos2(x, 180.), vec2(80., 40.));
    let g = Geometry::new(base, Rect::from_min_size(Pos2::ZERO, vec2(600., 400.)), 0.5);
    Item {
        id: id.into(),
        kind: HudKind::Score,
        geometry: g,
        edit: g.initial,
        hit: base,
        secondary_hit: None,
    }
}
#[test]
fn mirrored_transform_picks_only_content_and_roundtrips() {
    let mut i = item("test", 100.);
    i.edit.rotation = 47.;
    i.edit.scale = [-1.6, 0.75];
    i.hit.max.x -= 60.;
    i.secondary_hit = Some(i.hit.translate(vec2(60., 0.)));
    assert!(i.contains(i.hit_center()));
    let g = i.geometry;
    assert!(!i.contains(g.transform(i.edit, g.base.center())));
    let p = i.secondary_hit.unwrap().center();
    let mapped = g.transform(i.edit, p);
    assert!(i.contains(mapped));
    assert!(g.inverse(i.edit, mapped).distance(p) < 0.001);
}

#[test]
fn changing_anchor_or_origin_does_not_move_rotated_art() {
    let i = item("test", 50.);
    let mut edits = Edits::default();
    let mut e = i.edit;
    e.rotation = 32.;
    e.scale = [-1.25, 1.8];
    edits.set(&i, e);
    let g = i.geometry;
    for x in [0., 0.5, 1.] {
        for y in [0., 0.5, 1.] {
            let next = Edit {
                anchor: [x, y],
                origin: [y, 1. - x],
                ..e
            };
            edits.set(&i, next);
            for p in [g.base.min, g.base.max] {
                assert!(
                    g.transform(e, p)
                        .distance(g.transform(edits.get(&i.id, g), p))
                        < 0.001
                );
            }
        }
    }
}

#[test]
fn relative_placement_survives_reload_and_layout_changes() {
    let i = item("test", 20.);
    let mut edits = Edits::default();
    assert!(edits.set(
        &i,
        Edit {
            position: [i.edit.position[0] + 10., 0.],
            ..i.edit
        }
    ));
    let restored: Edits = serde_json::from_slice(&serde_json::to_vec(&edits).unwrap()).unwrap();
    restored.validate().unwrap();
    let other = item("test", 210.);
    let mut g = other.geometry;
    g.initial.order = 7;
    assert_eq!(restored.get("test", g).order, 7);
    assert_eq!(
        g.pivot(restored.get("test", g)),
        g.base.center() + vec2(5., 0.)
    );
    assert!(!edits.set(
        &i,
        Edit {
            rotation: f32::NAN,
            ..i.edit
        }
    ));
    let mut invalid = restored;
    invalid
        .0
        .get_mut("test")
        .unwrap()
        .edit
        .as_mut()
        .unwrap()
        .scale = [0., 1.];
    assert!(invalid.validate().is_err());
    assert!(edits.reset("test"));
    assert!(edits.is_empty());
}

#[derive(Default)]
struct Fixture {
    ctx: egui::Context,
    canvas: Canvas,
    edits: Edits,
}
impl Fixture {
    fn frame(&mut self, items: &[Item], modifiers: Modifiers, events: Vec<Event>) {
        let rect = items[0].geometry.reference;
        let _ = self.ctx.run(
            RawInput {
                screen_rect: Some(rect),
                events,
                modifiers,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        self.canvas.show(ui, rect, items, &mut self.edits);
                    });
            },
        );
    }
    fn button(&mut self, items: &[Item], pos: Pos2, pressed: bool) {
        self.frame(
            items,
            Modifiers::NONE,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ],
        );
    }
    fn movement(&mut self, items: &[Item], p: Pos2, free: bool) {
        self.frame(
            items,
            Modifiers {
                alt: free,
                ..Modifiers::NONE
            },
            vec![Event::PointerMoved(p)],
        );
    }
    fn center(&self, i: &Item) -> Pos2 {
        i.geometry.pivot(self.edits.get(&i.id, i.geometry))
    }
}

#[test]
fn drag_snap_free_move_then_cancel_with_real_pointer() {
    let items = [item("score", 80.), item("combo", 400.)];
    let mut f = Fixture::default();
    let start = items[0].hit_center();
    f.movement(&items, start, false);
    f.button(&items, start, true);
    f.movement(&items, pos2(302., 201.), false);
    assert!(f.canvas.dragging());
    assert_eq!(f.center(&items[0]), pos2(300., 200.));
    f.movement(&items, pos2(302., 201.), true);
    assert_eq!(f.center(&items[0]), pos2(302., 201.));
    f.movement(&items, pos2(357., 199.), false);
    assert_eq!(f.center(&items[0]), pos2(360., 200.));
    assert!(f.canvas.cancel(&mut f.edits));
    assert!(f.edits.is_empty());
}

#[test]
fn group_scale_and_rotate_keep_locked_items_unchanged() {
    let mut items = [item("a", 80.), item("b", 240.), item("c", 400.)];
    items[2].geometry.initial.locked = true;
    items[2].edit.locked = true;
    let mut f = Fixture::default();
    for i in &items {
        f.canvas.select(&i.id, true);
    }
    let start = items[1].hit.max;
    f.movement(&items, start, false);
    f.button(&items, start, true);
    f.movement(&items, pos2(440., 240.), true);
    assert_eq!(f.edits.get("a", items[0].geometry).scale, [1.5; 2]);
    assert_eq!(f.center(&items[1]), pos2(380., 210.));
    assert_eq!(f.center(&items[2]), items[2].hit_center());
    f.button(&items, pos2(440., 240.), false);
    assert!(!f.canvas.dragging());
    let knob = pos2(260., 158.);
    f.button(&items, knob, true);
    f.movement(&items, pos2(312., 210.), false);
    assert_eq!(f.edits.get("b", items[1].geometry).rotation, 90.);
    assert!(f.center(&items[1]).distance(pos2(260., 330.)) < 0.01);
}
#[test]
fn click_topmost_shift_select_then_nudge_in_logical_units() {
    let items = [item("back", 80.), item("front", 80.), item("other", 400.)];
    let mut f = Fixture::default();
    let start = items[0].hit_center();
    f.movement(&items, start, false);
    f.button(&items, start, true);
    f.button(&items, start, false);
    assert_eq!(f.canvas.selected, ["front"]);
    let modifiers = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    let pos = items[2].hit_center();
    for pressed in [true, false] {
        f.frame(
            &items,
            modifiers,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers,
                },
            ],
        );
    }
    assert_eq!(f.canvas.selected, ["front", "other"]);
    for modifiers in [modifiers, Modifiers::NONE] {
        f.frame(
            &items,
            modifiers,
            vec![Event::Key {
                key: egui::Key::ArrowRight,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
        );
    }
    assert_eq!(f.center(&items[0]), start);
    assert_eq!(f.center(&items[1]), start + vec2(5.5, 0.));
    assert_eq!(f.center(&items[2]), pos + vec2(5.5, 0.));
}
#[test]
fn linked_progress_moves_once_and_keeps_parent_scale_after_offset() {
    let mut items = [item("hud.health", 80.), item("hud.progress", 240.)];
    items[0].kind = HudKind::Health;
    items[1].kind = HudKind::Progress;
    items[1].geometry.follows_health = true;
    let mut f = Fixture::default();
    for i in &items {
        f.canvas.select(&i.id, true);
    }
    let start = items[0].hit_center();
    f.movement(&items, start, false);
    f.button(&items, start, true);
    f.movement(&items, start + vec2(20., 40.), true);
    assert_eq!(f.center(&items[0]), start + vec2(20., 40.));
    assert!(!f.edits.0.contains_key("hud.progress"));
    let p = &items[1];
    let mut e = p.edit;
    e.position[0] += 10.;
    assert!(f.edits.set(p, e));
    let mut g = p.geometry;
    g.initial.scale = [2., 2.];
    g.initial.rotation = 25.;
    let after = f.edits.get(&p.id, g);
    assert_eq!(after.rotation, 25.);
    assert_eq!(after.scale, [2., 2.]);
}

#[test]
fn grouping_preserves_transforms_and_inheritance_through_undo_reset_and_serde() {
    let items = [
        item("score", 80.),
        item("combo", 240.),
        item("health", 400.),
    ];
    let ids = ["score".to_owned(), "combo".to_owned()];
    let mut edits = Edits::default();
    let altered = Edit {
        opacity: 0.3,
        ..items[0].edit
    };
    edits.set(&items[0], altered);
    let old = serde_json::to_value(&edits).unwrap();
    assert!(old["score"].get("group").is_none());
    let before: Edits = serde_json::from_value(old).unwrap();
    assert!(edits.group(&items, &ids));
    assert!(!edits.group(&items, &ids));
    let grouped = edits.clone();
    let json = serde_json::to_string(&edits).unwrap();
    let mut restored: Edits = serde_json::from_str(&json).unwrap();
    restored.validate().unwrap();
    assert_eq!(restored, grouped);
    let mut changed = items[1].geometry;
    changed.initial.visible = false;
    changed.initial.anchor = [0., 0.];
    assert_eq!(restored.get("combo", changed), changed.initial);
    assert_eq!(restored.get("score", items[0].geometry), altered);
    assert!(restored.reset("score"));
    assert_eq!(restored.members("score"), ["combo", "score"]);
    assert!(!restored.reset("score"));
    assert!(restored.ungroup(&ids[..1]));
    assert!(restored.is_empty());
    let mut undo = grouped;
    assert!(undo.ungroup(&ids));
    assert_eq!(undo, before);
}

#[test]
fn partial_regroup_removes_singletons_and_ignores_absent_or_locked_items() {
    let mut items = [
        item("a", 80.),
        item("b", 240.),
        item("c", 400.),
        item("d", 480.),
    ];
    items[3].geometry.initial.locked = true;
    items[3].edit.locked = true;
    let mut edits = Edits::default();
    assert!(!edits.group(
        &items,
        &["a".into(), "a".into(), "ghost".into(), "d".into()]
    ));
    assert!(edits.group(&items, &["a".into(), "b".into(), "d".into()]));
    assert!(edits.members("d").is_empty());
    assert!(edits.group(&items, &["b".into(), "c".into()]));
    assert!(edits.members("a").is_empty());
    assert_eq!(edits.members("c"), ["b", "c"]);
    edits.validate().unwrap();
    let mut invalid = edits.clone();
    invalid.0.remove("b");
    assert!(invalid.validate().is_err());
    invalid.0.values_mut().for_each(|a| a.group = Some(0));
    assert!(invalid.validate().is_err());
    let mut canvas = Canvas::default();
    canvas.select_item("b", false, &edits, &items[..2]);
    assert_eq!(canvas.selected, ["b"]);
    edits.set(
        &items[2],
        Edit {
            locked: true,
            ..items[2].edit
        },
    );
    canvas.select_item("b", false, &edits, &items);
    assert_eq!(canvas.selected, ["b"]);
    assert_eq!(edits.members("b"), ["b", "c"]);
    assert!(edits.ungroup(&["b".into()]));
    assert!(edits.get("c", items[2].geometry).locked);
}

#[test]
fn persistent_group_click_ctrl_toggle_and_drag() {
    let items = [item("a", 80.), item("b", 240.), item("c", 400.)];
    let mut f = Fixture::default();
    assert!(f.edits.group(&items, &["a".into(), "b".into()]));
    let start = items[0].hit_center();
    f.movement(&items, start, false);
    f.button(&items, start, true);
    f.button(&items, start, false);
    assert_eq!(f.canvas.selected, ["a", "b"]);
    let modifiers = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };
    for pressed in [true, false] {
        f.frame(
            &items,
            modifiers,
            vec![Event::PointerButton {
                pos: start,
                button: PointerButton::Primary,
                pressed,
                modifiers,
            }],
        );
    }
    assert!(f.canvas.selected.is_empty());
    f.button(&items, start, true);
    f.movement(&items, start + vec2(30., 10.), true);
    assert_eq!(f.center(&items[0]), start + vec2(30., 10.));
    assert_eq!(f.center(&items[1]), items[1].hit_center() + vec2(30., 10.));
    assert_eq!(f.center(&items[2]), items[2].hit_center());
    assert_eq!(f.edits.members("a"), ["a", "b"]);
    f.canvas.select("b", false);
    assert_eq!(f.canvas.selected, ["b"]);
}
