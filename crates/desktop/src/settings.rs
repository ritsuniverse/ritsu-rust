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
    if !(1.0..=40.0).contains(&s.mania_scroll_speed)
        || !crate::native_hub::valid(s.native_keys.taiko)
        || !crate::native_hub::valid(s.native_keys.catch)
    {
        return Err("Invalid scrolling speed or native key layout.".into());
    }
    if s.profile_rules.len() > 32
        || s.profile_rules.iter().any(|rule| {
            !crate::preferences::valid(&rule.target) || !ritsu_contracts::mods::valid(rule.required)
        })
    {
        return Err("Invalid profile switch rule.".into());
    }
    if !s.interface.valid() {
        return Err("Invalid interface set or placement.".into());
    }
    s.twitch.validate()?;
    ritsu_client::shortcuts::validate(s)?;
    if !ritsu_framework::output::BUFFER_SIZES.contains(&s.audio_buffer)
        || s.audio_output.as_ref().is_some_and(|d| d.id.is_empty())
        || s.keys[0] == s.keys[1]
        || s.keys.iter().any(|k| !ritsu_framework::keyboard::valid(*k))
        || !(1..=50).contains(&s.key_debounce_ms)
        || !(-300..=300).contains(&s.offset_ms)
        || s.exit_hold_ms > 500
        || !(0.25..=3.).contains(&s.sensitivity)
        || !(50..=100).contains(&s.playfield_scale)
        || !(0.0..=1.).contains(&s.hitsound_separation)
        || s.screen_size.iter().any(|v| !(50..=100).contains(v))
        || s.screen_anchor.iter().any(|v| *v > 100)
        || s.playfield_x > 100
        || s.playfield_y > 100
        || s.precalc_workers > ritsu_contracts::MAX_PRECALC_WORKERS
        || !s.tablet.valid()
        || !(0.5..=2.).contains(&s.cursor_scale)
        || s.window_size
            .is_some_and(|[w, h]| !(800..=7680).contains(&w) || !(600..=4320).contains(&h))
        || (s.fps != 0 && !(30..=ritsu_framework::MAX_FPS).contains(&s.fps))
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
/// A profile older than one of these volumes heard it at full. New profiles
/// start lower, like the C# client.
fn at_full(bytes: &[u8]) -> Result<serde_json::Value, String> {
    let mut saved: serde_json::Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if let Some(saved) = saved.as_object_mut() {
        for name in [
            "master",
            "inactive_master",
            "music",
            "effects",
            "hitsound_volume",
        ] {
            saved.entry(name).or_insert_with(|| 1.0.into());
        }
    }
    Ok(saved)
}

pub fn load(dir: &std::path::Path) -> Result<Settings, String> {
    let mut s: Settings = match std::fs::read(dir.join("settings.json")) {
        Ok(bytes) => serde_json::from_value(at_full(&bytes)?).map_err(|e| e.to_string())?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Settings::default(),
        Err(e) => return Err(e.to_string()),
    };
    fn read<T: serde::de::DeserializeOwned>(dir: &std::path::Path, name: &str) -> Option<T> {
        serde_json::from_slice(&std::fs::read(dir.join(name)).ok()?).ok()
    }
    let keys = &mut s.native_keys;
    if let Some(k) = read(dir, "taiko-keys.json").filter(|k| crate::native_hub::valid(*k)) {
        keys.taiko = k;
    }
    if let Some(k) = read(dir, "catch-keys.json").filter(|k| crate::native_hub::valid(*k)) {
        keys.catch = k;
    }
    keys.mania = read(dir, "mania-keys.json").unwrap_or_default();
    validate(&s)?;
    Ok(s)
}

/// Only update layouts changed explicitly. Keep the previous bytes until all
/// atomic replacements succeed so a failed Apply can restore the old profile.
pub fn save(dir: &std::path::Path, old: &Settings, new: &Settings) -> Result<(), String> {
    validate(new)?;
    let mut files = Vec::new();
    let mut stage = |name: &str, data: serde_json::Result<Vec<u8>>| -> Result<(), String> {
        let path = dir.join(name);
        let before = match std::fs::read(&path) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.to_string()),
        };
        files.push((path, before, data.map_err(|e| e.to_string())?));
        Ok(())
    };
    let (a, b) = (&old.native_keys, &new.native_keys);
    if a.taiko != b.taiko {
        stage("taiko-keys.json", serde_json::to_vec(&b.taiko))?;
    }
    if a.catch != b.catch {
        stage("catch-keys.json", serde_json::to_vec(&b.catch))?;
    }
    if a.mania != b.mania {
        stage("mania-keys.json", serde_json::to_vec(&b.mania))?;
    }
    stage("settings.json", serde_json::to_vec_pretty(new))?;
    for (i, (path, _, data)) in files.iter().enumerate() {
        if let Err(mut error) = atomic(path, data) {
            for (file, before, _) in files[..i].iter().rev() {
                let restored = match before {
                    Some(bytes) => atomic(file, bytes),
                    None => std::fs::remove_file(file).map_err(|e| e.to_string()),
                };
                if let Err(e) = restored {
                    error.push_str(&format!(" Could not restore {} ({e})", file.display()));
                }
            }
            return Err(error);
        }
    }
    Ok(())
}

#[test]
fn advanced_keys_are_shared_without_implicit_migration() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    let file = path.join("taiko-keys.json");
    std::fs::write(&file, b"[ 65,70,74,75 ]").unwrap();
    let old = load(path).unwrap();
    assert_eq!(old.native_keys.taiko[0], 65);
    let mut next = old.clone();
    next.mania_scroll_up = true;
    next.mania_scroll_speed = 15.5;
    next.taiko_hit_animations = false;
    next.native_keys.catch[0] = 65;
    assert!(next.native_keys.mania.bind(4, 0, 65));
    save(path, &old, &next).unwrap();
    assert_eq!(load(path).unwrap(), next);
    assert_eq!(std::fs::read(file).unwrap(), b"[ 65,70,74,75 ]");
    next.mania_scroll_speed = 0.;
    assert!(validate(&next).is_err());
    next.mania_scroll_speed = 8.;
    next.native_keys.catch[0] = 32;
    assert!(validate(&next).is_err());
}
#[test]
fn legacy_profile_and_new_controls_round_trip() {
    let mut s: Settings = serde_json::from_str(r#"{"offset_ms":17,"keys":[90,88]}"#).unwrap();
    validate(&s).unwrap();
    assert_eq!(s.offset_ms, -17);
    assert_eq!(serde_json::to_value(&s).unwrap()["offset_ms"], 17);
    assert_eq!(s.precalc_mode, ritsu_contracts::PrecalcMode::Auto);
    assert_eq!(s.precalc_workers, 0);
    s.precalc_mode = ritsu_contracts::PrecalcMode::Full;
    s.precalc_workers = ritsu_contracts::MAX_PRECALC_WORKERS;
    assert_eq!(s.playfield_scale, 100);
    assert!(!s.tablet.enabled);
    assert!(!s.reduce_motion && s.menu_moves());
    s.reduce_motion = true;
    assert!(!s.menu_moves());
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
    restored.precalc_workers += 1;
    assert!(validate(&restored).is_err());
    restored.precalc_workers = 0;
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
    assert_eq!(s.interface.preset(), Preset::Ritsu);
    assert!(s.interface.select("Stable"));
    assert!(s.interface.create("Tournament"));
    let placement = Placement {
        offset: [-4., 12.],
        scale: 0.9,
        visible: false,
        ..Default::default()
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
    audio.set_levels(s.into());
    audio.set_fps_limit(options(s).fps_limit);
    audio.set_precise_limiter(s.precise_limiter);
    audio.set_fullscreen(s.fullscreen);
}
