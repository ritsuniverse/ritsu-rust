use super::{HudKind, HudLayout, HudNode, HudZone};
use serde_json::Value;

pub(super) fn type_name(info: &Value) -> &str {
    info.get("type")
        .or(info.get("Type"))
        .and_then(Value::as_str)
        .unwrap_or_default()
}

pub(super) fn kind(name: &str) -> HudKind {
    use HudKind::*;
    // Ignore assembly version metadata, never resolve arbitrary CLR types.
    let mut fields = name.split(',').map(str::trim);
    let Some(class) = fields.next().and_then(|s| s.strip_prefix("osu.Game.")) else {
        return Unknown;
    };
    if fields.next() != Some("osu.Game") {
        return Unknown;
    }
    match class {
        "Skinning.LegacyHealthDisplay"
        | "Screens.Play.HUD.ArgonHealthDisplay"
        | "Screens.Play.HUD.DefaultHealthDisplay" => Health,
        "Skinning.LegacyScoreCounter"
        | "Screens.Play.HUD.ArgonScoreCounter"
        | "Screens.Play.HUD.DefaultScoreCounter" => Score,
        "Skinning.LegacyAccuracyCounter"
        | "Screens.Play.HUD.ArgonAccuracyCounter"
        | "Screens.Play.HUD.DefaultAccuracyCounter" => Accuracy,
        "Skinning.LegacySongProgress"
        | "Screens.Play.HUD.ArgonSongProgress"
        | "Screens.Play.SongProgress"
        | "Screens.Play.HUD.DefaultSongProgress" => Progress,
        "Skinning.LegacyDefaultComboCounter"
        | "Skinning.LegacyComboCounter"
        | "Screens.Play.HUD.LegacyComboCounter"
        | "Screens.Play.HUD.ArgonComboCounter"
        | "Screens.Play.HUD.DefaultComboCounter" => Combo,
        "Skinning.LegacyRankDisplay" | "Screens.Play.HUD.DefaultRankDisplay" => Rank,
        "Skinning.LegacyKeyCounterDisplay"
        | "Screens.Play.ArgonKeyCounterDisplay"
        | "Screens.Play.HUD.DefaultKeyCounterDisplay" => Keys,
        "Screens.Play.HUD.HitErrorMeters.LegacyBarHitErrorMeter"
        | "Screens.Play.HUD.HitErrorMeters.BarHitErrorMeter"
        | "Screens.Play.HUD.HitErrorMeters.ColourHitErrorMeter" => Timing,
        "Skinning.Components.ArgonJudgementCounterDisplay"
        | "Screens.Play.HUD.JudgementCounter.JudgementCounterDisplay" => Judgments,
        _ => Unknown,
    }
}

pub(super) fn is_piece(info: &Value) -> bool {
    type_name(info)
        .split(',')
        .map(str::trim)
        .take(2)
        .eq(["osu.Game.Skinning.Interfaces.RitsuSkinPiece", "osu.Game"])
}

// osu.Framework.Graphics.Anchor packs independent axis bits (y0..2, x0..2).
fn anchor(value: &Value) -> Option<[f32; 2]> {
    if value.is_null() {
        return Some([0.; 2]);
    }
    let bits = value.as_u64()?;
    let axis = |v| match v {
        1 => Some(0.),
        2 => Some(0.5),
        4 => Some(1.),
        _ => None,
    };
    Some([axis(bits >> 3)?, axis(bits & 7)?])
}

fn vector(value: &Value, default: f32, max: f32) -> Option<[f32; 2]> {
    if value.is_null() {
        return Some([default; 2]);
    }
    let x = value.get("x").or(value.get("X"))?.as_f64()? as f32;
    let y = value.get("y").or(value.get("Y"))?.as_f64()? as f32;
    (x.abs() <= max && y.abs() <= max).then_some([x, y])
}

impl HudLayout {
    pub(super) fn node(&mut self, info: &Value, zone: HudZone, id: String) -> HudNode {
        let name = if is_piece(info) {
            info["settings"]["component_type"]
                .as_str()
                .unwrap_or_default()
        } else {
            type_name(info)
        };
        let kind = kind(name);
        if kind == HudKind::Unknown {
            self.diagnostics
                .push(format!("{id}: unsupported drawable {name}"));
        }
        let get = |snake: &str, pascal: &str| info.get(snake).unwrap_or(&info[pascal]);
        let anchor_pos = anchor(get("anchor", "Anchor"));
        let origin = anchor(get("origin", "Origin"));
        let position = vector(get("position", "Position"), 0., 16384.);
        let scale = vector(get("scale", "Scale"), 1., 16.);
        let rotation = get("rotation", "Rotation");
        let rotation = if rotation.is_null() {
            Some(0.)
        } else {
            rotation
                .as_f64()
                .map(|v| v as f32)
                .filter(|v| v.is_finite())
        };
        let valid = anchor_pos.is_some()
            && origin.is_some()
            && position.is_some()
            && scale.is_some()
            && rotation.is_some();
        let rotation = rotation.unwrap_or_default();
        let scale = scale.unwrap_or([1.; 2]);
        if !valid {
            self.diagnostics
                .push(format!("{id}: invalid transform, skipped"));
        } else if rotation != 0. || scale[0] != scale[1] || scale[0] < 0. {
            self.diagnostics.push(format!(
                "{id}: rendering without rotation or reflection, using uniform horizontal scale"
            ));
        }
        HudNode {
            id,
            kind,
            zone,
            anchor: anchor_pos.unwrap_or_default(),
            origin: origin.unwrap_or_default(),
            position: position.unwrap_or_default(),
            scale,
            rotation,
            opacity: 1.,
            visible: valid && kind != HudKind::Unknown && !scale.contains(&0.),
            locked: false,
            piece: None,
            info: info.clone(),
        }
    }
}
