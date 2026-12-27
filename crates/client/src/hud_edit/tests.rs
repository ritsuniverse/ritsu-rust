use super::*;
use egui::pos2;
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

#[test]
fn linked_progress_keeps_parent_scale_after_offset() {
    let mut items = [item("hud.health", 80.), item("hud.progress", 240.)];
    items[0].kind = HudKind::Health;
    items[1].kind = HudKind::Progress;
    items[1].geometry.follows_health = true;
    let mut edits = Edits::default();
    let p = &items[1];
    let mut e = p.edit;
    e.position[0] += 10.;
    assert!(edits.set(p, e));
    let mut g = p.geometry;
    g.initial.scale = [2., 2.];
    g.initial.rotation = 25.;
    let after = edits.get(&p.id, g);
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
    edits.set(
        &items[2],
        Edit {
            locked: true,
            ..items[2].edit
        },
    );
    assert_eq!(edits.members("b"), ["b", "c"]);
    assert!(edits.ungroup(&["b".into()]));
    assert!(edits.get("c", items[2].geometry).locked);
}
