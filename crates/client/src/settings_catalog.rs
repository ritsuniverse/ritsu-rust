// Inventory adapted from the Ritsu settings panel, 14 December 2026.
// Only unavailable rows live here. Interactive controls are built in settings.rs.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Category {
    General,
    Library,
    Profiles,
    Twitch,
    #[default]
    Controls,
    Gameplay,
    Osu,
    Taiko,
    Catch,
    Mania,
    Appearance,
    Menus,
    Audio,
    Display,
    Online,
    Maintenance,
    Debug,
}
type Section = (&'static str, &'static [&'static str]);
impl Category {
    const ALL: &'static [Self] = &[
        Self::General,
        Self::Library,
        Self::Profiles,
        Self::Twitch,
        Self::Controls,
        Self::Gameplay,
        Self::Osu,
        Self::Taiko,
        Self::Catch,
        Self::Mania,
        Self::Appearance,
        Self::Menus,
        Self::Audio,
        Self::Display,
        Self::Online,
        Self::Maintenance,
        Self::Debug,
    ];
    fn info(self) -> (&'static str, &'static str, &'static str, &'static [Section]) {
        match self {
            Self::General => (
                "YOU",
                "General",
                "language langue english français french prefer 24-hour time display clock export diagnostics run setup wizard skins folder",
                &[
                    ("Quick actions", &["Export logs"]),
                    (
                        "Language",
                        &["Prefer metadata in original language"],
                    ),
                    (
                        "Updates",
                        &[
                            "Release stream",
                            "Automatically check for and download Ritsu updates",
                            "Check for updates",
                        ],
                    ),
                ],
            ),
            Self::Library => (
                "YOU",
                "Library",
                "lazer data source folder beatmaps open ritsu folder extracted downloads beatmap import files osr orr osz osu osk catalogue torii hinai video explicit content search results",
                &[
                    ("Data folders", &["Change folder location..."]),
                    ("Downloads", &["Automatically download missing beatmaps"]),
                ],
            ),
            Self::Profiles => (
                "YOU",
                "Local profiles",
                "local profile playtime method drain length map length rename archive country best recent plays accuracy pp exclusions create and switch export all replays import replays from a folder export top replays 50 automatic switch profiles on beatmap start if rules are true notify when switching automatically mod rule count every map and play as ranked count local maps towards pp gray out scores that do not go towards pp show total hit accuracy relax autopilot unranked mods",
                &[
                    (
                        "Profiles",
                        &[
                            "Create profiles with mod rules",
                            "Suggest syncing plays saved under the same name",
                            "Extend SD/PF death timer to 1 minute",
                            "Reset SD/PF/SP profile count",
                        ],
                    ),
                    ("Profile colours", &["Color profile pages"]),
                    (
                        "Danger zone",
                        &[
                            "Delete profiles without asking. Keeps their scores",
                            "Delete profiles without asking WITH their scores",
                            "Remove scores for beatmaps that can't be calculated",
                            "Remove every play dated before the year 2000",
                        ],
                    ),
                ],
            ),
            Self::Twitch => (
                "YOU",
                "Twitch",
                "chat channel read anonymous requests blocked viewers queue limit stars moderation open",
                &[],
            ),
            Self::Controls => (
                "GAME",
                "Input",
                "disable mouse wheel adjusting volume during gameplay controls keys keyboard shortcuts bindings configure mouse disable clicks during gameplay cursor sensitivity key debounce anti-chatter filter double-taps rapid trigger chatter threshold confine mouse cursor to window tablet pen pressure click tip width height rotation offset aspect ratio lock area reset stylus taps retry pause replay seek fullscreen profiler statistics navigation",
                &[
                    ("Mouse", &["High precision mouse"]),
                    (
                        "Devices",
                        &[
                            "Joystick deadzone threshold",
                            "Pen sensitivity",
                            "Disable taps during gameplay",
                        ],
                    ),
                ],
            ),
            Self::Gameplay => (
                "GAME",
                "Gameplay",
                "universal offset audio offset background dim gameplay cursor size hud overlay visibility mode show gameplay hud circular progress above legacy skin artwork beatmap colours background blur beatmap hitsounds slider tick sounds always play first combo break sound hitsound volume combo colour normalisation constant hitsound volume lighten playfield during breaks fade playfield to red when health is low hit lighting adjust gameplay cursor size based on current beatmap show replay settings overlay always show key overlay require holding key to pause gameplay confirm retry quit on long attempts skip breaks mid-map with a single confirmation directly to the end of breaks",
                &[
                    ("General", &["Score display mode", "Star fountains"]),
                    ("Beatmap", &["Beatmap skins", "Storyboard / video"]),
                    (
                        "HUD",
                        &[
                            "Always show gameplay leaderboard",
                            "Always show hold for menu button",
                            "Show health display even when you can't fail",
                        ],
                    ),
                    (
                        "Input",
                        &[
                            "Show gameplay cursor during touch input",
                            "Disable Windows key during gameplay",
                        ],
                    ),
                    (
                        "Mods",
                        &[
                            "Show difficulty statistics in mod selection",
                            "Increase first object visibility on visual impairment mods",
                        ],
                    ),
                ],
            ),
            Self::Osu => (
                "GAME",
                "osu!",
                "snaking in sliders snaking out sliders cursor trail hit animations playfield border style cursor ripples",
                &[],
            ),
            Self::Taiko => (
                "GAME",
                "osu!taiko",
                "taiko gameplay hit animations rate-adjusted key bindings keyboard rim centre",
                &[("Gameplay", &["Touch control scheme"])],
            ),
            Self::Catch => (
                "GAME",
                "osu!catch",
                "catch gameplay key bindings keyboard left right dash alternate",
                &[],
            ),
            Self::Mania => (
                "GAME",
                "osu!mania",
                "mania gameplay scrolling direction scroll speed timing-based note colouring key bindings keyboard columns",
                &[("Gameplay", &["Touch overlay"])],
            ),
            Self::Appearance => (
                "LOOK & SOUND",
                "Appearance",
                "current skin show hit circle numbers choose archive folder osk import argon skin workshop editor rename export delete remove pin pinned favourites cycle through only interface set lazer stable song select layout placement position visibility scale priority copy duplicate modèle copie atelier renommer exporter épingler",
                &[
                    (
                        "Theme",
                        &[
                            "Skin interfaces override the current interface when they exist",
                            "Interface style",
                            "UI theme",
                            "Custom UI hue",
                            "UI hue",
                            "Separate accent hue",
                            "Accent hue",
                        ],
                    ),
                    (
                        "Backgrounds",
                        &[
                            "Interface background",
                            "Background source",
                            "Ritsu background",
                            "Seasonal backgrounds",
                        ],
                    ),
                ],
            ),
            Self::Menus => (
                "LOOK & SOUND",
                "Menus",
                "reduce animations motion parallax auto-hide toolbar menu tips main menu buttons side by side stacked hold escape to exit confirm background animation random selection algorithm song select background blur show converted beatmaps expand all groups",
                &[
                    (
                        "Cursor & menus",
                        &[
                            "Rotate cursor when dragging",
                            "Menu cursor size",
                            "Menu cursor style",
                            "Parallax during gameplay",
                        ],
                    ),
                    (
                        "Main menu",
                        &["Interface voices", "g0v0! music theme", "Intro sequence"],
                    ),
                    (
                        "Song select",
                        &[
                            "Mod select hotkey style",
                            "Automatically focus search text box in mod select",
                            "Strictly vertical UI (no slant)",
                            "Use stable font (Aller)",
                        ],
                    ),
                ],
            ),
            Self::Audio => (
                "LOOK & SOUND",
                "Audio",
                "hitsound stereo separation music effects volume mixer master master (window inactive) hitsound song preview output device audio buffer latency refresh speakers",
                &[
                    (
                        "Devices",
                        &[
                            "Low-latency audio (Oboe)",
                            "Use legacy audio mode",
                            "Exclusive audio device access",
                        ],
                    ),
                    ("Offset", &["Adjust beatmap offset automatically"]),
                    ("Exclusive audio", &["Device period"]),
                ],
            ),
            Self::Display => (
                "LOOK & SOUND",
                "Graphics",
                "screen scaling horizontal vertical scale position display renderer wgpu vulkan directx 11 directx 12 screen mode fullscreen performance frame limiter precise fps vertical sync vsync show latency counter v2 resolution ui scaling minimise on focus loss playfield layout scale horizontal vertical position",
                &[
                    ("Layout", &["Display", "Shrink game to safe area"]),
                    (
                        "Renderer",
                        &[
                            "Input/audio thread rate",
                            "Threading mode",
                            "Override frame rate warnings",
                            "Force SDL3",
                        ],
                    ),
                    ("Video playback", &["Use hardware acceleration"]),
                    (
                        "Screenshots",
                        &["Screenshot format", "Show menu cursor in screenshots"],
                    ),
                ],
            ),
            Self::Online => (
                "SYSTEM",
                "Online",
                "",
                &[
                    (
                        "Alerts and privacy",
                        &[
                            "Notify on friend presence changes",
                            "Notify on mentions",
                            "Notify on private messages",
                            "Allow private messages from friends only",
                            "Hide country flags",
                            "External link warning",
                        ],
                    ),
                    ("Integration", &["Discord Rich Presence"]),
                    (
                        "Torii",
                        &[
                            "Show user auras",
                            "My equipped aura",
                            "Show server pulse on toolbar",
                            "Show NSFW profile media",
                            "Generate new briefing",
                        ],
                    ),
                ],
            ),
            Self::Maintenance => (
                "SYSTEM",
                "Maintenance",
                "reset all beatmap offsets recalculate difficulty ratings max pp precalculate precalculation active mods automatic full grid workers threads pause resume clear cache import export mod presets from to json restore all recently deleted mod presets rebuild play statistics from saved scores restore hidden skins restore all hidden difficulties",
                &[
                    ("General", &["Run latency certifier"]),
                    ("Beatmaps", &["Restore all recently deleted beatmaps"]),
                    (
                        "Danger zone",
                        &[
                            "Delete ALL skins",
                            "Delete ALL collections",
                            "Delete ALL scores",
                            "Delete ALL beatmaps",
                            "Delete ALL beatmap videos",
                            "Delete ALL mod presets",
                        ],
                    ),
                ],
            ),
            Self::Debug => (
                "SYSTEM",
                "Debug",
                "compare renderers benchmark replay vulkan dx12 directx frame profiler capture start continuous recording stop open profiles folder spikes gpu nvidia power temperature clocks",
                &[
                    ("Memory", &["Clear all caches", "GC mode"]),
                    (
                        "Interface inspector",
                        &["Open interface inspector (Ctrl+F1)"],
                    ),
                    (
                        "Rendering",
                        &["Bypass front-to-back render pass", "Show log overlay"],
                    ),
                ],
            ),
        }
    }
    fn title(self) -> &'static str {
        self.info().1
    }
    fn live_matches(self, q: &str) -> bool {
        words(self.info().2, q) || self == Self::Controls && shortcuts::searchable(q)
    }
    fn matches(self, q: &str) -> bool {
        let (_, title, _, sections) = self.info();
        q.is_empty()
            || title.to_lowercase().contains(q)
            || self.live_matches(q)
            || sections.iter().any(|(h, rows)| {
                h.to_lowercase().contains(q) || rows.iter().any(|r| words(&r.to_lowercase(), q))
            })
    }
}
fn words(text: &str, q: &str) -> bool {
    q.split_whitespace().all(|word| text.contains(word))
}
