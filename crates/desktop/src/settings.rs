use super::*;
use ritsu_framework::RunOptions;
pub fn validate(s: &Settings) -> Result<(), String> {
    if s.keys[0] == s.keys[1]
        || s.keys.iter().any(|k| !k.is_ascii_uppercase() || *k == 'R')
        || !(-300..=300).contains(&s.offset_ms)
        || !(0.25..=3.).contains(&s.sensitivity)
        || !(0.5..=2.).contains(&s.cursor_scale)
        || (s.fps != 0 && !(30..=1000).contains(&s.fps))
        || [s.music, s.effects, s.dim]
            .iter()
            .any(|v| !(0.0..=1.0).contains(v))
    {
        return Err(
            "Invalid settings. Use two different keys (A-Z except R) and valid ranges.".into(),
        );
    }
    Ok(())
}
pub fn load(dir: &std::path::Path) -> Result<Settings, String> {
    let file = dir.join("settings.json");
    if !file.exists() {
        return Ok(Settings::default());
    }
    let s = serde_json::from_slice(&std::fs::read(file).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    validate(&s)?;
    Ok(s)
}
pub fn options(s: &Settings) -> RunOptions {
    RunOptions {
        vsync: s.vsync,
        fullscreen: s.fullscreen,
        fps_limit: (!s.vsync && s.fps != 0).then_some(s.fps),
    }
}
pub fn apply(s: &Settings, audio: &mut Audio) {
    audio.set_gameplay_keys(s.keys.map(|k| k as u16));
    audio.set_volumes(s.music, s.effects);
    audio.set_fps_limit(options(s).fps_limit);
    audio.set_fullscreen(s.fullscreen);
}
