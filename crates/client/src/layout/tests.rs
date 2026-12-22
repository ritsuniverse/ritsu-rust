use super::*;
use serde_json::json;
use std::fs;
use tempfile::tempdir;

// Serialized by RitsuInterfaceLayer.Add and JsonConvert.SerializeObject using
// the local Ritsu C# debug build (net11.0). No player data or assets.
const SET: &[u8] = include_bytes!("set.json");

#[test]
fn active_set_keeps_bytes_and_resolves_portable_piece() {
    let root = tempdir().unwrap();
    let sets = root.path().join("sets");
    fs::create_dir(&sets).unwrap();
    let id = "78c5d78e-ea44-4d73-955b-5d0e05fded4b";
    let file = sets.join(format!("{id}.json"));
    fs::write(&file, SET).unwrap();
    fs::write(sets.join("active.json"), json!({"ID":id}).to_string()).unwrap();
    let missing = HudLayout::load(Some(root.path()), None, false);
    assert_eq!(missing.nodes[1].piece, None);
    assert!(missing.report().contains("using active skin"));
    let dir = root.path().join("pieces/0123456789abcdef");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("piece.json"),
        json!({
            "ID":"0123456789abcdef","SourceName":"Test","ImageSet":"HealthBar",
            "SourceSkinID":"00000000-0000-0000-0000-000000000000",
            "ComponentType":"osu.Game.Skinning.LegacyHealthDisplay, osu.Game"
        })
        .to_string(),
    )
    .unwrap();
    let layout = HudLayout::load(Some(root.path()), None, false);
    assert!(layout.diagnostics.is_empty(), "{:?}", layout.diagnostics);
    assert!(ORDER.iter().all(|&z| !layout.inherits(z)));
    assert_eq!(layout.nodes.len(), 2);
    assert_eq!(layout.nodes[1].kind, HudKind::Health);
    assert_eq!(layout.nodes[1].zone, HudZone::Playfield);
    assert_eq!(layout.nodes[1].piece, Some(0));
    assert_eq!(layout.pieces[0].directory, dir);
    let score = &layout.nodes[0];
    assert_eq!(score.id, missing.nodes[0].id);
    assert_eq!(score.kind.id(), "hud.score");
    assert_eq!(score.position, [-15., 8.]);
    assert_eq!(score.anchor, [1., 0.]);
    assert_eq!(score.origin, score.anchor);
    assert_eq!(score.zone, HudZone::Osu);
    assert_eq!(layout.documents[1].1, SET);
    assert_eq!(fs::read(file).unwrap(), SET);
    let mut broken = layout.clone();
    let skins = PieceSkins::load(&mut broken);
    assert!(skins.for_piece(Some(0)).is_none());
    assert_eq!(broken.nodes[1].piece, None);
    image::RgbaImage::new(8, 8)
        .save(dir.join("scorebar-bg.png"))
        .unwrap();
    let mut layout = layout;
    let skins = PieceSkins::load(&mut layout);
    assert!(
        skins
            .for_piece(layout.nodes[1].piece)
            .unwrap()
            .has("scorebar-bg")
    );
}

fn load(v: Value) -> HudLayout {
    let temp = tempdir().unwrap();
    let file = temp.path().join("layout.json");
    fs::write(&file, v.to_string()).unwrap();
    HudLayout::load(Some(&file), None, false)
}

#[test]
fn partial_v1_and_converted_v2_leave_other_zones_to_skin() {
    let info = json!({"type":"osu.Game.Skinning.LegacyRankDisplay, osu.Game"});
    for layout in [
        load(json!({"FormatVersion":1,"Zones":{"SharedHud":[{"Elements":[info]}]}})),
        load(
            json!({"FormatVersion":2,"LegacyScreenZone":0,"PlayfieldFromSkin":true,"Layers":[{"Elements":[{"Info":info}]}]}),
        ),
    ] {
        assert!(layout.inherits(HudZone::Osu));
        assert!(layout.inherits(HudZone::Playfield));
        assert!(!layout.inherits(HudZone::Shared));
        assert_eq!(layout.nodes[0].zone, HudZone::Shared);
    }
    let empty = load(json!({"FormatVersion":1,"Zones":{"RulesetHud":[]}}));
    assert!(!empty.inherits(HudZone::Osu));
    assert!(empty.inherits(HudZone::Shared));
}

#[test]
fn no_layers_reverts_but_empty_layer_owns_undelegated_zones() {
    let revert = load(json!({"FormatVersion":2,"Layers":[]}));
    assert!(ORDER.iter().all(|&z| revert.inherits(z)));
    let blank = load(json!({"FormatVersion":2,"Layers":[{"Elements":[]}],"ScreenFromSkin":true}));
    assert!(blank.inherits(HudZone::Shared) && blank.inherits(HudZone::Osu));
    assert!(!blank.inherits(HudZone::Playfield));
}

#[test]
fn skin_priority_is_per_screen_and_independent_of_playfield() {
    let dir = tempdir().unwrap();
    fs::write(
        dir.path().join("MainHUDComponents.json"),
        json!({"version":1,"drawable_info":{"global":[],"mania":[{}]}}).to_string(),
    )
    .unwrap();
    let file = dir.path().join("set.json");
    fs::write(&file, SET).unwrap();
    let selected = HudLayout::load(Some(&file), Some(dir.path()), false);
    assert_eq!(selected.nodes.len(), 2);
    let priority = HudLayout::load(Some(&file), Some(dir.path()), true);
    assert_eq!(priority.nodes.len(), 1);
    assert_eq!(priority.nodes[0].zone, HudZone::Playfield);
    assert!(priority.inherits(HudZone::Osu));
    assert!(!priority.inherits(HudZone::Shared));
}

#[test]
fn unknown_types_and_bad_transforms_stay_in_order_without_execution() {
    let t = "osu.Game.Skinning.LegacyHealthDisplay, osu.Game";
    let layout = load(json!({"FormatVersion":2,"Layers":[
        {"Locked":true,"Elements":[{"Info":{"type":t}},{"Info":{"type":"osu.Game.Skinning.LegacyHealthDisplay, other","extra":14}}]},
        {"Elements":[{"Info":{"type":t,"position":{"x":1e80,"y":0}}},{"Info":{"type":t,"rotation":45}}]},
        {"Hidden":true,"Elements":[{"Info":{"type":t}}]}
    ]}));
    assert!(layout.nodes[0].visible && layout.nodes[0].locked);
    assert_eq!(layout.nodes[1].info["extra"], 14);
    assert_eq!(layout.nodes[1].kind, HudKind::Unknown);
    assert!(!layout.nodes[2].visible);
    assert!(layout.nodes[3].visible);
    assert!(!layout.nodes[4].visible);
    assert_eq!(layout.nodes[3].rotation, 45.);
    assert_eq!(layout.diagnostics.len(), 2);
}

#[test]
fn future_documents_and_untrusted_active_paths_are_not_applied() {
    let layout = load(json!({"FormatVersion":3,"Layers":[{"Elements":[]}]}));
    assert!(layout.inherits(HudZone::Shared));
    assert_eq!(layout.documents.len(), 1);
    assert_eq!(layout.diagnostics.len(), 1);
    let temp = tempdir().unwrap();
    fs::write(temp.path().join("active.json"), br#"{"ID":"../external"}"#).unwrap();
    let layout = HudLayout::load(Some(temp.path()), None, false);
    assert_eq!(layout.documents.len(), 1);
    assert!(layout.report().contains("Invalid active ID"));
}
