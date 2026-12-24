//! Stable stores only the mod mask. A custom clock needs the lazer
//! LegacyReplaySoloScoreInfo extension after the replay ID.
use super::{block, err, json, PlayConfig, Value};
use ritsu_contracts::mods::{native_rate, selected, validate_native_rate, DT, HT, NC};

pub(crate) fn rate(config: &PlayConfig) -> f64 {
    if config.parameters.is_empty() {
        native_rate(config.mods)
    } else {
        config.rate()
    }
}

pub(crate) fn config(bits: u32, rate: f64) -> Result<PlayConfig, String> {
    validate_native_rate(bits, rate)?;
    let mut config = PlayConfig::standard(bits);
    if rate != native_rate(bits) {
        let code = match bits & (NC | HT) {
            NC => "NC",
            DT => "DT",
            HT => "HT",
            _ => return Err("Incomplete replay speed mod".into()),
        };
        config.set_value(code, "speed_change", rate);
    }
    Ok(config)
}

pub(super) fn decode(text: &str, table: &[(u32, &str)]) -> Result<PlayConfig, String> {
    let info: Value = serde_json::from_str(text).map_err(err)?;
    let mut bits = 0;
    let mut rate = None;
    for m in info["mods"].as_array().ok_or("Missing replay mods")? {
        let code = m["acronym"].as_str().ok_or("Missing replay mod acronym")?;
        let flag = table
            .iter()
            .find(|(_, name)| *name == code)
            .ok_or("Unsupported replay mod")?
            .0;
        if bits & flag != 0 {
            return Err("Duplicate replay mod".into());
        }
        bits |= flag;
        if let Some(settings) = m.get("settings").filter(|v| !v.is_null()) {
            let fields = settings.as_object().ok_or("Invalid replay mod settings")?;
            if !fields.is_empty() {
                if fields.len() != 1 || !matches!(flag, DT | HT | NC) {
                    return Err("Unsupported replay mod settings".into());
                }
                rate = Some(
                    settings["speed_change"]
                        .as_f64()
                        .ok_or("Invalid replay speed")?,
                );
            }
        }
    }
    config(bits, rate.unwrap_or_else(|| native_rate(bits)))
}

pub(super) fn append(
    out: &mut Vec<u8>,
    config: &PlayConfig,
    table: &[(u32, &str)],
    statistics: Value,
    maximum: Value,
) -> Result<(), String> {
    let mut mods = vec![];
    let mut mask = 0;
    for &(flag, code) in table {
        if selected(config.mods, flag) {
            mask |= flag;
            let mut item = json!({"acronym":code});
            if matches!(flag, DT | HT | NC) {
                item["settings"] = json!({"speed_change":config.rate()});
            }
            mods.push(item);
        }
    }
    if mask != config.mods {
        return Err("Unsupported replay mod combination".into());
    }
    let info = json!({
        "online_id":-1, "user_id":-1, "mods":mods,
        "statistics":statistics, "maximum_statistics":maximum,
        "client_version":"Ritsu Rust","pauses":[]
    });
    block(out, &info.to_string())
}

#[cfg(test)]
mod tests {
    use crate::{catch_scores as c, mania_scores as m, taiko_scores as t};
    use ritsu_contracts::mods::{DT, HD, HT, NC, PF};
    use ritsu_core::{catch, mania, taiko};

    #[test]
    fn native_custom_speed_osr_and_orr_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let bytes=b"osu file format v14\n[General]\nMode: 0\n[Difficulty]\nCircleSize:4\nOverallDifficulty:5\nHPDrainRate:5\nSliderMultiplier:1.4\nSliderTickRate:1\n[TimingPoints]\n0,500,4,2,1,50,1,0\n[HitObjects]\n64,96,1000,1,0\n448,96,1500,1,0\n";
        let md5 = format!("{:x}", md5::compute(bytes));
        let id = blake3::hash(bytes).to_hex().to_string();
        let fixture = |name: &str, data: Vec<u8>| {
            assert_eq!(data[1..5], super::super::LAZER_VERSION.to_le_bytes());
            ["osr", "orr"].map(|ext| {
                crate::files::export_source(dir.path().join(format!("{name}.{ext}")), &data, false)
                    .unwrap()
            })
        };

        let bits = HD | DT | PF;
        let engine = taiko::Engine::with_rate(bytes, bits, 1.27).unwrap();
        let score = t::Score::from_engine(&engine, id.clone(), md5.clone(), bits);
        let strikes = [t::Strike(1000., 1, true), t::Strike(1010., 1, false)];
        for path in fixture("taiko", score.export(&strikes).unwrap()) {
            let r = t::import(&path, &md5).unwrap();
            assert_eq!((r.mods, r.rate), (bits, 1.27));
            assert_eq!(r.events, strikes);
        }

        let bits = catch::MIRROR | HT;
        let engine = catch::Engine::with_rate(bytes, bits, 0.84).unwrap();
        let score = c::Score::from_engine(&engine, id.clone(), md5.clone(), bits);
        let samples = [
            c::Strike(1000., 3, true, 128.5),
            c::Strike(1250., 3, false, 244.),
        ];
        for path in fixture("catch", score.export(&samples).unwrap()) {
            let r = c::import(&path, &md5).unwrap();
            assert_eq!((r.mods, r.rate), (bits, 0.84));
            assert_eq!(r.events[1..], samples);
        }

        let bits = mania::KEY_FLAGS[3] | mania::DS | NC;
        let engine = mania::Engine::with_rate(bytes, bits, 1.35).unwrap();
        let score = m::Score::from_engine(&engine, id, md5.clone(), bits, engine.keys());
        let keys = [m::Strike(1000., 129), m::Strike(1020., 0)];
        for path in fixture("mania", score.export(&keys).unwrap()) {
            let r = m::import(&path, &md5, bytes).unwrap();
            assert_eq!((r.mods, r.rate, r.keys), (bits, 1.35, 8));
            assert_eq!(r.events, keys);
            let (reconstructed, cursor) = crate::mania_playback::seek(bytes, &r, 1010.).unwrap();
            assert_eq!((reconstructed.rate, cursor), (1.35, 1));
        }
    }
}
