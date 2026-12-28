//! What the settings of another client become here. Only the names listed here
//! are read: the account of the player is in the same files.
use ritsu_contracts::{run::Board, MouseConfinement, Settings};
use serde::Deserialize;
use std::collections::HashMap;

/// The "Name = Value" files of all the clients.
#[derive(Default)]
pub struct Ini(HashMap<String, String>);

impl Ini {
    pub fn parse(text: &str) -> Self {
        let lines = text.trim_start_matches('\u{feff}').lines();
        let pairs = lines.filter_map(|line| line.split_once('='));
        Self(
            pairs
                .map(|(name, value)| (name.trim().into(), value.trim().into()))
                .collect(),
        )
    }
    pub fn open(path: &std::path::Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        Ok(Self::parse(&String::from_utf8_lossy(&bytes)))
    }
    /// Empty when there is none.
    pub fn read(path: &std::path::Path) -> Self {
        Self::open(path).unwrap_or_else(|_| Self::parse(""))
    }
    pub fn text(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }
    fn on(&self, name: &str) -> Option<bool> {
        truth(self.text(name)?)
    }
    fn number(&self, name: &str) -> Option<f32> {
        number(self.text(name)?)
    }
}

fn truth(text: &str) -> Option<bool> {
    match text {
        "1" => Some(true),
        "0" => Some(false),
        _ => text.to_ascii_lowercase().parse().ok(),
    }
}
fn number(text: &str) -> Option<f32> {
    text.parse().ok().filter(|v: &f32| v.is_finite())
}

/// A line of the lazer reader: a key, or a setting of a mode.
#[derive(Deserialize)]
#[serde(untagged)]
pub enum Row {
    Key {
        ruleset: String,
        variant: i32,
        action: usize,
        keys: String,
    },
    Setting {
        ruleset: String,
        key: String,
        value: String,
    },
}

/// Keeps the changes that are valid, and counts the ones that change something.
struct Taking {
    now: Settings,
    taken: usize,
}

impl Taking {
    fn put(&mut self, change: impl FnOnce(&mut Settings)) {
        let mut next = self.now.clone();
        change(&mut next);
        if next != self.now && crate::settings::validate(&next).is_ok() {
            self.now = next;
            self.taken += 1;
        }
    }
    fn set<T>(&mut self, value: Option<T>, change: impl FnOnce(&mut Settings, T)) {
        if let Some(value) = value {
            self.put(|s| change(s, value));
        }
    }
    fn board(&mut self, shown: Option<bool>) {
        self.set(shown, |s, on| match (on, s.play.board) {
            (false, _) => s.play.board = Board::Hidden,
            (true, Board::Hidden) => s.play.board = Board::Compact,
            _ => {}
        });
    }
    fn frames(&mut self, sync: Option<&str>) {
        self.set(sync, |s, sync| {
            s.vsync = sync == "VSync";
            if sync == "Unlimited" {
                s.fps = 0;
            }
        });
    }
    fn mouse(&mut self, confined: Option<&str>) {
        let confined = confined.and_then(|text| match text {
            "Never" => Some(MouseConfinement::Never),
            "DuringGameplay" | "Fullscreen" => Some(MouseConfinement::DuringGameplay),
            "Always" => Some(MouseConfinement::Always),
            _ => None,
        });
        self.set(confined, |s, v| s.confine_mouse = v);
    }
    fn keys(&mut self, all: &HashMap<(&str, i32, usize), Vec<u16>>) {
        let first = |mode, variant, action| all.get(&(mode, variant, action))?.first().copied();
        if let (Some(a), Some(b)) = (first("osu", 0, 0), first("osu", 0, 1)) {
            self.put(|s| s.keys = [a, b]);
        }
        let taiko: Vec<_> = (0..4).filter_map(|i| first("taiko", 0, i)).collect();
        if let Ok(keys) = taiko.try_into() {
            self.put(|s| s.native_keys.taiko = keys);
        }
        let catch: Vec<_> = (0..3).filter_map(|i| first("fruits", 0, i)).collect();
        if let [left, right, dash] = catch[..] {
            let second = |i| all.get(&("fruits", 0, i))?.get(1).copied();
            let old = self.now.native_keys.catch;
            let mut keys = [left, right, dash, old[3], old[4], old[5]];
            for i in 0..3 {
                keys[i + 3] = second(i).unwrap_or(old[i + 3]);
                // One that was only the second key here gives way.
                if keys[..3].contains(&keys[i + 3]) {
                    let spare = old.into_iter().find(|key| !keys.contains(key));
                    keys[i + 3] = spare.unwrap_or(keys[i + 3]);
                }
            }
            self.put(|s| s.native_keys.catch = keys);
        }
        for count in 1..=10 {
            let keys: Vec<_> = (0..count)
                .filter_map(|i| first("mania", count as i32, i))
                .collect();
            if keys.len() == count {
                self.put(|s| {
                    // The usual ones are not written down.
                    if s.native_keys.mania.keys(count as u8) != keys {
                        s.native_keys.mania.set(keys);
                    }
                });
            }
        }
    }
}

/// From osu!lazer and the clients made from it.
pub fn lazer(now: &Settings, game: &Ini, framework: &Ini, rows: &[Row]) -> (Settings, usize) {
    let mut to = Taking {
        now: now.clone(),
        taken: 0,
    };
    let level = |ini: &Ini, name| ini.number(name).map(|v| v.clamp(0., 1.));
    to.set(level(framework, "VolumeUniversal"), |s, v| s.master = v);
    to.set(level(framework, "VolumeMusic"), |s, v| s.music = v);
    to.set(level(framework, "VolumeEffect"), |s, v| s.effects = v);
    to.set(level(game, "VolumeInactive"), |s, v| s.inactive_master = v);
    to.set(level(game, "HitsoundVolume"), |s, v| s.hitsound_volume = v);
    to.set(level(game, "PositionalHitsoundsLevel"), |s, v| {
        s.hitsound_separation = v;
    });
    // It is added to the time of the song there, and taken from it here.
    to.set(game.number("AudioOffset"), |s, v| {
        s.offset_ms = -(v.round() as i32);
    });
    to.set(level(game, "DimLevel"), |s, v| s.dim = v);
    to.set(level(game, "BlurLevel"), |s, v| s.blur = v);
    to.set(level(game, "ComboColourNormalisationAmount"), |s, v| {
        s.combo_normalisation = v;
    });
    to.set(game.number("GameplayCursorSize"), |s, v| {
        s.cursor_scale = v.clamp(0.5, 2.);
    });

    type Switch = (&'static str, fn(&mut Settings, bool));
    let switches: [Switch; 24] = [
        ("AutoCursorSize", |s, v| s.auto_cursor_size = v),
        ("MouseDisableButtons", |s, v| s.mouse_buttons = !v),
        ("MouseDisableWheel", |s, v| {
            s.disable_gameplay_volume_wheel = v;
        }),
        ("BeatmapColours", |s, v| s.beatmap_colours = v),
        ("BeatmapHitsounds", |s, v| s.beatmap_hitsounds = v),
        ("MenuParallax", |s, v| s.menu_parallax = v),
        ("Prefer24HourTime", |s, v| s.clock_24h = v),
        ("LightenDuringBreaks", |s, v| s.lighten_breaks = v),
        ("HitLighting", |s, v| s.hit_lighting = v),
        ("KeyOverlay", |s, v| s.show_keys = v),
        ("FadePlayfieldWhenHealthLow", |s, v| s.low_health_red = v),
        ("ReplaySettingsOverlay", |s, v| s.show_replay_settings = v),
        ("AlwaysPlayFirstComboBreak", |s, v| s.first_combo_break = v),
        ("AlwaysRequireHoldingForPause", |s, v| s.hold_to_pause = v),
        ("ShowConvertedBeatmaps", |s, v| s.show_converted = v),
        ("MenuTips", |s, v| s.menu_tips = v),
        ("PreferNoVideo", |s, v| s.catalogue_video = !v),
        ("ShowOnlineExplicitContent", |s, v| s.catalogue_explicit = v),
        ("ToriiKeyDebounceEnabled", |s, v| s.key_debounce = v),
        ("CycleSkinsThroughFavoritesOnly", |s, v| {
            s.cycle_pinned_skins = v;
        }),
        ("ShowHitCircleNumbers", |s, v| s.numbers = v),
        ("SongSelectBackgroundBlur", |s, v| match v {
            false => s.select_blur = 0.,
            true if s.select_blur == 0. => s.select_blur = Settings::default().select_blur,
            true => {}
        }),
        ("GameplayParallax", |s, v| match v {
            false => s.play_parallax = 0.,
            true if s.play_parallax == 0. => s.play_parallax = Settings::default().play_parallax,
            true => {}
        }),
        ("HUDVisibilityMode", |s, v| s.show_hud = v),
    ];
    for (name, change) in switches {
        let on = match game.text(name) {
            Some("Always") => Some(true),
            Some("Never") => Some(false),
            _ => game.on(name),
        };
        to.set(on, change);
    }
    to.set(game.number("ToriiKeyDebounceThresholdMs"), |s, v| {
        s.key_debounce_ms = v.round() as u32;
    });
    to.board(game.on("GameplayLeaderboard"));
    to.mouse(game.text("ConfineMouseMode"));
    to.set(framework.on("MinimiseOnFocusLossInFullscreen"), |s, v| {
        s.minimise_unfocused = v;
    });
    to.set(framework.text("WindowMode"), |s, v| {
        s.fullscreen = v != "Windowed";
    });
    to.frames(framework.text("FrameSync"));

    let mut keys = HashMap::<(&str, i32, usize), Vec<u16>>::new();
    for row in rows {
        match row {
            Row::Key {
                ruleset,
                variant,
                action,
                keys: combination,
            } => {
                if let Some(code) = combination.parse().ok().and_then(lazer_key) {
                    let id = (&**ruleset, *variant, *action);
                    keys.entry(id).or_default().push(code);
                }
            }
            Row::Setting {
                ruleset,
                key,
                value,
            } => {
                let on = truth(value);
                match (&**ruleset, &**key) {
                    ("osu", "SnakingInSliders") => to.set(on, |s, v| s.snake_in = v),
                    ("osu", "SnakingOutSliders") => to.set(on, |s, v| s.snake_out = v),
                    ("osu", "ShowCursorTrail") => to.set(on, |s, v| s.trail = v),
                    ("osu", "ShowCursorRipples") => to.set(on, |s, v| s.cursor_ripples = v),
                    ("osu", "PlayfieldBorderStyle") => {
                        to.put(|s| s.playfield_border = value != "None");
                    }
                    ("mania", "ScrollSpeed") => {
                        to.set(number(value), |s, v| s.mania_scroll_speed = v);
                    }
                    ("mania", "ScrollDirection") => to.put(|s| s.mania_scroll_up = value == "Up"),
                    ("mania", "TimingBasedNoteColouring") => {
                        to.set(on, |s, v| s.mania_timing_colours = v);
                    }
                    _ => {}
                }
            }
        }
    }
    to.keys(&keys);
    (to.now, to.taken)
}

/// From osu!stable. Its offset stays there: its direction is not certain.
pub fn stable(now: &Settings, cfg: &Ini) -> (Settings, usize) {
    let mut to = Taking {
        now: now.clone(),
        taken: 0,
    };
    let level = |name| cfg.number(name).map(|v| (v / 100.).clamp(0., 1.));
    to.set(level("VolumeUniversal"), |s, v| s.master = v);
    to.set(level("VolumeMusic"), |s, v| s.music = v);
    to.set(level("VolumeEffect"), |s, v| s.effects = v);
    to.set(level("DimLevel"), |s, v| s.dim = v);
    to.set(cfg.number("CursorSize"), |s, v| {
        s.cursor_scale = v.clamp(0.5, 2.);
    });
    to.set(cfg.number("ManiaSpeed"), |s, v| s.mania_scroll_speed = v);
    type Switch = (&'static str, fn(&mut Settings, bool));
    let switches: [Switch; 13] = [
        ("AutomaticCursorSizing", |s, v| s.auto_cursor_size = v),
        ("CursorRipple", |s, v| s.cursor_ripples = v),
        ("KeyOverlay", |s, v| s.show_keys = v),
        ("MouseDisableButtons", |s, v| s.mouse_buttons = !v),
        ("MouseDisableWheel", |s, v| {
            s.disable_gameplay_volume_wheel = v;
        }),
        ("IgnoreBeatmapSamples", |s, v| s.beatmap_hitsounds = !v),
        ("HitLighting", |s, v| s.hit_lighting = v),
        ("SnakingSliders", |s, v| s.snake_in = v),
        ("Fullscreen", |s, v| s.fullscreen = v),
        ("ShowMenuTips", |s, v| s.menu_tips = v),
        ("ShowInterface", |s, v| s.show_hud = v),
        ("MenuParallax", |s, v| s.menu_parallax = v),
        ("AutomaticDownloadNoVideo", |s, v| s.catalogue_video = !v),
    ];
    for (name, change) in switches {
        to.set(cfg.on(name), change);
    }
    to.board(cfg.on("ScoreboardVisible"));
    to.mouse(cfg.text("ConfineMouse"));
    to.frames(cfg.text("FrameSync"));

    let mut keys = HashMap::new();
    for (name, mode, action) in [
        ("keyOsuLeft", "osu", 0),
        ("keyOsuRight", "osu", 1),
        ("keyTaikoOuterLeft", "taiko", 0),
        ("keyTaikoInnerLeft", "taiko", 1),
        ("keyTaikoInnerRight", "taiko", 2),
        ("keyTaikoOuterRight", "taiko", 3),
        ("keyFruitsLeft", "fruits", 0),
        ("keyFruitsRight", "fruits", 1),
        ("keyFruitsDash", "fruits", 2),
    ] {
        if let Some(code) = cfg.text(name).and_then(stable_key) {
            keys.insert((mode, 0, action), vec![code]);
        }
    }
    to.keys(&keys);
    (to.now, to.taken)
}

/// osu!framework numbers its keys. The mouse buttons are not in this list.
fn lazer_key(key: u16) -> Option<u16> {
    Some(match key {
        1 => 160,
        3 => 162,
        5 => 164,
        10..=33 => key - 10 + 112,
        45 => 38,
        46 => 40,
        47 => 37,
        48 => 39,
        49 => 13,
        50 => 27,
        51 => 32,
        52 => 9,
        53 => 8,
        54 => 45,
        55 => 46,
        56 => 33,
        57 => 34,
        58 => 36,
        59 => 35,
        60 => 20,
        67..=76 => key - 67 + 96,
        77 => 111,
        78 => 106,
        79 => 109,
        80 => 107,
        81 => 110,
        82 => 0x10d,
        83..=108 => key - 83 + 65,
        109..=118 => key - 109 + 48,
        119 => 192,
        120 => 189,
        121 => 187,
        122 => 219,
        123 => 221,
        124 => 186,
        125 => 222,
        126 => 188,
        127 => 190,
        128 => 191,
        129 => 220,
        130 => 226,
        263 => 160,
        264 => 161,
        265 => 162,
        266 => 163,
        267 => 164,
        268 => 165,
        _ => return None,
    })
}

/// osu!stable writes the names of XNA, whose numbers are those of Windows.
fn stable_key(name: &str) -> Option<u16> {
    let digit = |text: &str| text.parse::<u16>().ok();
    if let [letter @ b'A'..=b'Z'] = name.as_bytes() {
        return Some((*letter).into());
    }
    if let Some(n) = name.strip_prefix("NumPad").and_then(digit) {
        return (n < 10).then_some(96 + n);
    }
    if let Some(n) = name.strip_prefix('D').and_then(digit) {
        return (n < 10).then_some(48 + n);
    }
    if let Some(n) = name.strip_prefix('F').and_then(digit) {
        return (1..=24).contains(&n).then_some(111 + n);
    }
    Some(match name {
        "Back" => 8,
        "Tab" => 9,
        "Enter" => 13,
        "CapsLock" => 20,
        "Space" => 32,
        "PageUp" => 33,
        "PageDown" => 34,
        "End" => 35,
        "Home" => 36,
        "Left" => 37,
        "Up" => 38,
        "Right" => 39,
        "Down" => 40,
        "Insert" => 45,
        "Delete" => 46,
        "Multiply" => 106,
        "Add" => 107,
        "Subtract" => 109,
        "Decimal" => 110,
        "Divide" => 111,
        "LeftShift" => 160,
        "RightShift" => 161,
        "LeftControl" => 162,
        "RightControl" => 163,
        "LeftAlt" => 164,
        "RightAlt" => 165,
        "OemSemicolon" => 186,
        "OemPlus" => 187,
        "OemComma" => 188,
        "OemMinus" => 189,
        "OemPeriod" => 190,
        "OemQuestion" => 191,
        "OemTilde" => 192,
        "OemOpenBrackets" => 219,
        "OemPipe" => 220,
        "OemCloseBrackets" => 221,
        "OemQuotes" => 222,
        "OemBackslash" => 226,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(text: &str) -> Vec<Row> {
        let lines = text.lines().filter(|l| !l.trim().is_empty());
        lines.map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    #[test]
    fn the_settings_of_lazer_become_the_ones_of_ritsu() {
        let game = Ini::parse(
            "\u{feff}VolumeInactive = 0.1\r\nAudioOffset = 12.0\r\nMouseDisableButtons = True\r\n\
             GameplayCursorSize = 0.3\r\nDimLevel = 0.97\r\nGameplayLeaderboard = False\r\n\
             HUDVisibilityMode = Never\r\nConfineMouseMode = Always\r\nBlurLevel = NaN\r\n\
             SongSelectBackgroundBlur = False\r\nToriiKeyDebounceThresholdMs = 900\r\n\
             Username = someone\r\nToken = secret\r\n",
        );
        let framework = Ini::parse("VolumeUniversal = 0.75\nWindowMode = Borderless\nLocale = ja");
        let old = Settings::default();
        let (new, taken) = lazer(&old, &game, &framework, &[]);
        assert_eq!(
            (new.inactive_master, new.master, new.dim),
            (0.1, 0.75, 0.97)
        );
        // The same correction, whose sign is the other way round here.
        assert_eq!(new.offset_ms, -12);
        assert!(!new.mouse_buttons && !new.show_hud && new.fullscreen);
        assert_eq!(new.cursor_scale, 0.5);
        assert_eq!(new.play.board, Board::Hidden);
        assert_eq!(new.confine_mouse, MouseConfinement::Always);
        assert_eq!(new.select_blur, 0.);
        // What makes no sense here stays as it was, and so does the language.
        assert_eq!(
            (new.blur, new.key_debounce_ms),
            (old.blur, old.key_debounce_ms)
        );
        assert_eq!(new.language, old.language);
        assert!(taken > 8);
        assert!(!serde_json::to_string(&new).unwrap().contains("secret"));
        assert_eq!(lazer(&new, &game, &framework, &[]), (new, 0));
    }

    #[test]
    fn the_keys_of_every_mode_come_along() {
        let rows = rows(
            r#"
{"ruleset":"osu","variant":0,"action":0,"keys":"132"}
{"ruleset":"osu","variant":0,"action":0,"keys":"96"}
{"ruleset":"osu","variant":0,"action":1,"keys":"126"}
{"ruleset":"osu","variant":2147483647,"action":10000,"keys":"111"}
{"ruleset":"taiko","variant":0,"action":0,"keys":"93"}
{"ruleset":"taiko","variant":0,"action":1,"keys":"92"}
{"ruleset":"taiko","variant":0,"action":2,"keys":"88"}
{"ruleset":"taiko","variant":0,"action":3,"keys":"86"}
{"ruleset":"fruits","variant":0,"action":0,"keys":"47"}
{"ruleset":"fruits","variant":0,"action":0,"keys":"108"}
{"ruleset":"fruits","variant":0,"action":1,"keys":"48"}
{"ruleset":"fruits","variant":0,"action":2,"keys":"1"}
{"ruleset":"fruits","variant":0,"action":2,"keys":"132"}
{"ruleset":"mania","variant":4,"action":0,"keys":"88"}
{"ruleset":"mania","variant":4,"action":1,"keys":"86"}
{"ruleset":"mania","variant":4,"action":2,"keys":"92"}
{"ruleset":"mania","variant":4,"action":3,"keys":"93"}
{"ruleset":"mania","variant":2,"action":0,"keys":"88"}
{"ruleset":"mania","variant":2,"action":1,"keys":"88"}
{"ruleset":"mania","key":"ScrollSpeed","value":"21.5"}
{"ruleset":"mania","key":"ScrollDirection","value":"Up"}
{"ruleset":"osu","key":"ShowCursorTrail","value":"False"}
"#,
        );
        let none = Ini::default();
        let old = Settings::default();
        let (new, taken) = lazer(&old, &none, &none, &rows);
        assert_eq!(new.keys, [78, 188], "the keyboard, not the mouse");
        assert_eq!(new.native_keys.taiko, [75, 74, 70, 68]);
        let catch = new.native_keys.catch;
        assert_eq!(catch[..4], [37, 39, 160, 90]);
        assert!(crate::native_hub::valid(catch));
        assert_eq!(new.native_keys.mania.keys(4), [70, 68, 74, 75]);
        assert_eq!(new.native_keys.mania.keys(2), old.native_keys.mania.keys(2));
        assert_eq!(new.mania_scroll_speed, 21.5);
        assert!(new.mania_scroll_up && !new.trail);
        assert_eq!(taken, 7);
        assert_eq!(lazer(&new, &none, &none, &rows).1, 0);
    }

    #[test]
    fn the_settings_of_stable_come_without_its_offset() {
        let cfg = Ini::parse(
            "# osu! configuration\nVolumeUniversal = 40\nDimLevel = 100\nCursorSize = 0.9\n\
             Offset = -30\nMouseSpeed = 3\nLanguage = fr\nSnakingSliders = 0\nManiaSpeed = 12\n\
             ScoreboardVisible = 0\nMouseDisableWheel = 1\nFrameSync = VSync\n\
             keyOsuLeft = LeftShift\nkeyOsuRight = X\nkeyTaikoInnerLeft = X\n\
             keyTaikoInnerRight = C\nkeyTaikoOuterLeft = Z\nkeyTaikoOuterRight = V\n\
             keyFruitsDash = LeftShift\nkeyFruitsLeft = Left\nkeyFruitsRight = Right\n",
        );
        let old = Settings::default();
        let (new, _) = stable(&old, &cfg);
        assert_eq!((new.master, new.dim, new.cursor_scale), (0.4, 1., 0.9));
        assert_eq!((new.offset_ms, new.sensitivity), (0, old.sensitivity));
        assert_eq!(new.language, old.language);
        assert!(!new.snake_in && new.vsync && new.disable_gameplay_volume_wheel);
        assert_eq!(new.mania_scroll_speed, 12.);
        assert_eq!(new.keys, [160, 88]);
        assert_eq!(new.native_keys.taiko, [90, 88, 67, 86]);
        assert_eq!(new.native_keys.catch[..3], [37, 39, 160]);
        assert_eq!(stable(&new, &cfg).1, 0);
    }
}
