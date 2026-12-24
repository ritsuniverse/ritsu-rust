//! Profile-owned standard presets and Ritsu C# JSON transfers.
use crate::{advanced, mods, profiles::PlayConfig};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    path::PathBuf,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub config: PlayConfig,
}

#[derive(Debug, Clone)]
pub enum Edit {
    Save(String, PlayConfig),
    Rename(usize, String),
    Delete(usize),
    Import(PathBuf),
    Export(usize, PathBuf),
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Transfer {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    ruleset_short_name: String,
    mods_json: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ApiMod {
    acronym: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    settings: BTreeMap<String, serde_json::Value>,
}

fn api_key(key: &str) -> String {
    match key {
        "CS" => "circle_size".into(),
        "AR" => "approach_rate".into(),
        "OD" => "overall_difficulty".into(),
        "HP" => "drain_rate".into(),
        _ => {
            let mut out = String::new();
            for c in key.chars() {
                if c.is_ascii_uppercase() && !out.is_empty() {
                    out.push('_');
                }
                out.push(c.to_ascii_lowercase());
            }
            out
        }
    }
}

fn boolean(key: &str) -> bool {
    if matches!(
        key,
        "break"
            | "full_map"
            | "increasing"
            | "kickslider"
            | "no_slider_head_accuracy"
            | "classic_note_lock"
            | "always_play_tail_sample"
            | "fade_hit_circle_early"
    ) {
        return true;
    }
    matches!(
        key,
        "combo_based_size"
            | "remove_stacks"
            | "only_fade_approach_circles"
            | "inverse_muting"
            | "enable_metronome"
            | "metronome"
            | "use_note_samples"
            | "affects_hit_sounds"
            | "show_approach_circles"
            | "deathstreams_slowing_down"
            | "fast_parts_slowing_down"
    )
}

impl Transfer {
    fn decode(self) -> Result<Preset, String> {
        if !matches!(
            self.ruleset_short_name.as_str(),
            "" | "osu" | "mosu" | "modosu"
        ) {
            return Err("Only osu!standard is supported".into());
        }
        let items: Vec<ApiMod> =
            serde_json::from_str(&self.mods_json).map_err(|e| e.to_string())?;
        let mut config = PlayConfig::standard(0);
        let mut seen = HashSet::new();
        for item in items {
            let code = item.acronym.as_str();
            // Never toggle away a conflicting mod to make an invalid import fit.
            if !seen.insert(code.to_owned()) {
                return Err(format!("Duplicate mod {code}"));
            }
            if let Some(&(bit, _, _)) = mods::ALL.iter().find(|m| m.1 == code) {
                if config.mods & bit != 0 {
                    return Err(format!("Overlapping mod {code}"));
                }
                config.mods |= bit;
            } else if advanced::spec(code).is_some() {
                config.parameters.entry(code.into()).or_default();
            } else {
                return Err(format!("Unknown mod {code}"));
            }
            for (key, raw) in item.settings {
                if advanced::seeded(code) && key == "seed" {
                    config.seed = Some(raw.as_u64().ok_or("Invalid seed")?);
                    continue;
                }
                let setting = advanced::spec(code)
                    .and_then(|s| s.settings.iter().find(|p| api_key(p.key) == key))
                    .ok_or_else(|| format!("Unknown setting {code}.{key}"))?;
                let value = if boolean(&key) {
                    f64::from(raw.as_bool().ok_or("Expected boolean")?)
                } else {
                    let n = raw.as_f64().ok_or("Expected number")?;
                    if code == "AC" && key == "minimum_accuracy" {
                        let steps = n * 1000.;
                        if (steps - steps.round()).abs() > 1e-6 {
                            return Err("Invalid accuracy precision".into());
                        }
                        steps.round() / 10.
                    } else {
                        n
                    }
                };
                config.set_value(code, setting.key, value);
            }
        }
        config.validate()?;
        Ok(Preset {
            name: self.name.trim().to_owned(),
            description: self.description,
            config,
        })
    }
}

impl Preset {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty()
            || self.name.chars().any(char::is_control)
            || self.name.chars().count() > 80
        {
            return Err("Enter a preset name of 1–80 characters".into());
        }
        self.config.validate()
    }

    /// Ritsu's maintenance importer expects an array and a nested APIMod JSON string.
    pub fn export_json(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let c = &self.config;
        let mut items = vec![];
        for code in mods::ALL
            .iter()
            .map(|m| m.1)
            .chain(advanced::all().map(|s| s.code))
            .filter(|code| c.active(code))
        {
            let mut settings = BTreeMap::new();
            if let Some(params) = c.parameters.get(code) {
                for key in params.keys() {
                    let value = c.value(code, key);
                    let field = api_key(key);
                    if code == "DA" && value < 0. {
                        continue;
                    }
                    let raw = if boolean(&field) {
                        (value != 0.).into()
                    } else if code == "AC" && field == "minimum_accuracy" {
                        (value / 100.).into()
                    } else if value.fract() == 0. {
                        (value as i64).into()
                    } else {
                        value.into()
                    };
                    settings.insert(field, raw);
                }
            }
            if advanced::seeded(code) {
                if let Some(seed) = c.seed {
                    settings.insert("seed".into(), seed.into());
                }
            }
            items.push(ApiMod {
                acronym: code.into(),
                settings,
            });
        }
        serde_json::to_vec_pretty(&[Transfer {
            name: self.name.clone(),
            description: self.description.clone(),
            ruleset_short_name: "osu".into(),
            mods_json: serde_json::to_string(&items).map_err(|e| e.to_string())?,
        }])
        .map_err(|e| e.to_string())
    }
}

/// Return accepted entries and the number skipped, without changing existing presets.
pub fn import_json(data: &[u8], existing: &[Preset]) -> Result<(Vec<Preset>, usize), String> {
    let data = data.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(data);
    let rows: Vec<serde_json::Value> = serde_json::from_slice(data).map_err(|e| e.to_string())?;
    let mut names: HashSet<_> = existing.iter().map(|p| p.name.to_lowercase()).collect();
    let total = rows.len();
    let accepted: Vec<_> = rows
        .into_iter()
        .filter_map(|row| serde_json::from_value::<Transfer>(row).ok()?.decode().ok())
        .filter(|p| p.validate().is_ok() && names.insert(p.name.to_lowercase()))
        .collect();
    let skipped = total - accepted.len();
    Ok((accepted, skipped))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn new_variant_seeds_and_switches_roundtrip() {
        for code in ["RD", "CG", "CL", "TP", "HS"] {
            let mut config = PlayConfig::standard(0);
            config.toggle(code);
            if code == "TP" {
                config.set_value(code, "metronome", 0.);
            }
            if code == "HS" {
                config.set_value(code, "use_note_samples", 0.);
            }
            if code == "CG" {
                config.set_value(code, "Kickslider", 1.);
            }
            if code == "CL" {
                config.set_value(code, "classic_note_lock", 0.);
            }
            let p = Preset {
                name: code.into(),
                description: Default::default(),
                config,
            };
            assert_eq!(
                import_json(&p.export_json().unwrap(), &[]).unwrap(),
                (vec![p], 0)
            );
        }
    }
    #[test]
    fn nested_csharp_transfer_preserves_settings_and_seed() {
        let mods = json!([
            {"acronym":"FL","settings":{"combo_based_size":false}},
            {"acronym":"NC","settings":{"speed_change":1.35}},
            {"acronym":"RDV2","settings":{"seed":123,"remove_stacks":true,"aim_distance_multiplier":1.25}},
            {"acronym":"DA","settings":{"approach_rate":8.5}},
            {"acronym":"AC","settings":{"minimum_accuracy":0.981,"accuracy_judge_mode":1}},
            {"acronym":"ST"}
        ]);
        let data = json!([{
            "Name":"Jumps",
            "Description":"Été",
            "RulesetShortName":"modosu",
            "ModsJson":mods.to_string()
        }]);
        let (list, n) = import_json(data.to_string().as_bytes(), &[]).unwrap();
        assert_eq!(n, 0);
        let c = &list[0].config;
        assert_eq!(c.mods, mods::NC | mods::FL);
        assert_eq!(c.value("FL", "combo_based_size"), 0.);
        assert_eq!(c.rate(), 1.35);
        assert_eq!(c.seed, Some(123));
        assert_eq!(c.value("AC", "minimum_accuracy"), 98.1);
        assert!(c.active("ST"));
        let bytes = list[0].export_json().unwrap();
        let outer: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(outer[0]["RulesetShortName"], "osu");
        let mods: serde_json::Value =
            serde_json::from_str(outer[0]["ModsJson"].as_str().unwrap()).unwrap();
        assert_eq!(mods.as_array().unwrap().len(), 6);
        assert!(mods
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["settings"]["combo_based_size"] == false));
        assert!(mods
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["settings"]["remove_stacks"] == true));
        assert_eq!(import_json(&bytes, &[]).unwrap(), (list, 0));
    }
    #[test]
    fn standard_and_pitch_shifted_speed_settings_round_trip() {
        for (code, speed) in [("DT", 1.3), ("NC", 1.8), ("HT", 0.6), ("DC", 0.85)] {
            let mut config = PlayConfig::standard(mods::PF);
            config.toggle(code);
            config.set_value(code, "speed_change", speed);
            let preset = Preset {
                name: code.into(),
                description: String::new(),
                config,
            };
            let bytes = preset.export_json().unwrap();
            assert_eq!(import_json(&bytes, &[]).unwrap(), (vec![preset], 0));
        }
    }

    #[test]
    fn unsupported_or_duplicate_rows_do_not_change_supported_entries() {
        let row =
            |name: &str, mods: serde_json::Value| json!({"Name":name,"ModsJson":mods.to_string()});
        let data = json!([
            row("Fast",json!([{"acronym":"DT"}])),
            row(" fast ",json!([{"acronym":"NC"}])),
            row("unknown",json!([{"acronym":"XYZ"}])),
            row("bad option",json!([{"acronym":"HD","settings":{"unknown":true}}])),
            row("overlap",json!([{"acronym":"SD"},{"acronym":"PF"}])),
            row("conflict",json!([{"acronym":"HT"},{"acronym":"DT"}])),
            row("out of range",json!([{"acronym":"DT","settings":{"speed_change":3}}])),
            {"Name":"mania","RulesetShortName":"mania","ModsJson":"[]"},
            {"Name":"bad","ModsJson":"not json"},
        ]);
        let raw = data.to_string();
        let (list, skipped) = import_json(raw.as_bytes(), &[]).unwrap();
        assert_eq!(skipped, 8);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Fast");
        assert_eq!(import_json(raw.as_bytes(), &list).unwrap().1, 9);
        assert!(import_json(b"{}", &[]).is_err());
    }
}
