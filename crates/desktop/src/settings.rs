use super::*;
use ritsu_framework::RunOptions;
pub(super) fn pause_requested(
    ctx: &Context,
    s: &Settings,
    since: &mut Option<std::time::Instant>,
) -> bool {
    let key = ritsu_client::shortcuts::Command::Pause.binding(s);
    ctx.input(|i| {
        if !i.focused {
            return true;
        }
        if !s.hold_to_pause {
            return key.once(i);
        }
        if !key.held(i) {
            *since = None;
            return false;
        }
        since.get_or_insert_with(std::time::Instant::now).elapsed()
            >= std::time::Duration::from_millis(300)
    })
}

pub fn validate(s: &Settings) -> Result<(), String> {
    if !s.interface.valid() {
        return Err("Invalid interface set or placement.".into());
    }
    ritsu_client::shortcuts::validate(s)?;
    if !ritsu_framework::output::BUFFER_SIZES.contains(&s.audio_buffer)
        || s.audio_output.as_ref().is_some_and(|d| d.id.is_empty())
        || s.keys[0] == s.keys[1]
        || s.keys.iter().any(|k| !ritsu_framework::keyboard::valid(*k))
        || !(1..=50).contains(&s.key_debounce_ms)
        || !(-300..=300).contains(&s.offset_ms)
        || !(0.25..=3.).contains(&s.sensitivity)
        || !(50..=100).contains(&s.playfield_scale)
        || s.playfield_x > 100
        || s.playfield_y > 100
        || !s.tablet.valid()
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
#[test]
fn legacy_profile_and_new_controls_round_trip() {
    let mut s: Settings = serde_json::from_str(r#"{"offset_ms":17,"keys":[90,88]}"#).unwrap();
    validate(&s).unwrap();
    assert_eq!(s.playfield_scale, 100);
    assert!(!s.tablet.enabled);
    assert!(s.shortcuts.is_empty() && s.audio_output.is_none());
    s.tablet.enabled = true;
    s.tablet.rotation = 90;
    s.audio_buffer = 256;
    s.audio_output = Some(ritsu_contracts::AudioOutput {
        id: "missing".into(),
        name: "Test".into(),
    });
    s.playfield_scale = 72;
    s.playfield_x = 0;
    s.shortcuts.insert("Mods".into(), "F1".into());
    let bytes = serde_json::to_vec(&s).unwrap();
    let mut restored: Settings = serde_json::from_slice(&bytes).unwrap();
    validate(&restored).unwrap();
    assert_eq!(restored, s);
    restored.playfield_x = 101;
    assert!(validate(&restored).is_err());
    restored.playfield_x = 0;
    restored.audio_buffer = 123;
    assert!(validate(&restored).is_err());
}

#[test]
fn interface_is_profile_local_and_validated_before_apply() {
    use ritsu_contracts::interface::{Placement, Preset, Slot};
    let mut s: Settings = serde_json::from_str("{}").unwrap();
    assert_eq!(s.interface.preset(), Preset::Lazer);
    assert!(s.interface.select("Stable"));
    assert!(s.interface.create("Tournament"));
    let placement = Placement {
        offset: [-4., 12.],
        scale: 0.9,
        visible: false,
    };
    assert!(s.interface.set_placement(Slot::Info, placement));
    let bytes = serde_json::to_vec(&s).unwrap();
    let mut restored: Settings = serde_json::from_slice(&bytes).unwrap();
    validate(&restored).unwrap();
    assert_eq!(restored.interface.placement(Slot::Info), placement);
    assert!(restored.interface.select("Stable"));
    assert_eq!(
        restored.interface.placement(Slot::Info),
        Placement::default()
    );
    let mut bad = serde_json::to_value(&s).unwrap();
    bad["interface"]["version"] = 999.into();
    if let Ok(invalid) = serde_json::from_value::<Settings>(bad) {
        assert!(validate(&invalid).is_err());
    }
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
    audio.configure_output(s.audio_output.clone(), s.audio_buffer);
    audio.set_master(s.master, s.inactive_master, s.preview_volume);
    audio.set_volumes(s.music, s.effects);
    audio.set_fps_limit(options(s).fps_limit);
    audio.set_precise_limiter(s.precise_limiter);
    audio.set_fullscreen(s.fullscreen);
}
