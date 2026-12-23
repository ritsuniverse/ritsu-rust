use super::*;
use ritsu_framework::RunOptions;
pub(super) fn just_pressed(i: &egui::InputState, key: Key) -> bool {
    i.events
        .iter()
        .any(|e| matches!(e, Event::Key { key: k, pressed: true, repeat: false, .. } if *k == key))
}
pub(super) fn pause_requested(
    ctx: &Context,
    s: &Settings,
    since: &mut Option<std::time::Instant>,
) -> bool {
    let key = ritsu_client::pause_key(s);
    ctx.input(|i| {
        if !i.focused {
            return true;
        }
        if !s.hold_to_pause {
            return just_pressed(i, key);
        }
        if !i.key_down(key) {
            *since = None;
            return false;
        }
        since.get_or_insert_with(std::time::Instant::now).elapsed()
            >= std::time::Duration::from_millis(300)
    })
}

pub fn validate(s: &Settings) -> Result<(), String> {
    if s.keys[0] == s.keys[1]
        || s.keys.iter().any(|k| !ritsu_framework::keyboard::valid(*k))
        || !(1..=50).contains(&s.key_debounce_ms)
        || !(-300..=300).contains(&s.offset_ms)
        || !(0.25..=3.).contains(&s.sensitivity)
        || !(0.5..=2.).contains(&s.cursor_scale)
        || !(0.75..=1.5).contains(&s.ui_scale)
        || s.window_size
            .is_some_and(|[w, h]| !(800..=7680).contains(&w) || !(600..=4320).contains(&h))
        || (s.fps != 0 && !(30..=1000).contains(&s.fps))
        || [
            s.master,
            s.inactive_master,
            s.preview_volume,
            s.music,
            s.effects,
            s.dim,
            s.select_blur,
            s.blur,
            s.hitsound_volume,
            s.combo_normalisation,
        ]
        .iter()
        .any(|v| !(0.0..=1.0).contains(v))
    {
        return Err("Invalid settings. Use two different keys and valid ranges.".into());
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
        renderer: s.renderer,
        vsync: s.vsync,
        fullscreen: s.fullscreen,
        precise_without_audio: false,
        fps_limit: (!s.vsync && s.fps != 0).then_some(s.fps),
    }
}
pub fn apply(s: &Settings, audio: &mut Audio) {
    audio.set_gameplay_keys(s.keys);
    audio.configure_window(s);
    audio.set_master(s.master, s.inactive_master, s.preview_volume);
    audio.set_volumes(s.music, s.effects);
    audio.set_fps_limit(options(s).fps_limit);
    audio.set_precise_limiter(s.precise_limiter);
    audio.set_fullscreen(s.fullscreen);
}
