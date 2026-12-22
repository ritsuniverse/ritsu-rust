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
                "",
                &[
                    ("Quick actions", &["Run setup wizard", "Export logs"]),
                    (
                        "Language",
                        &[
                            "Language",
                            "Prefer metadata in original language",
                            "Prefer 24-hour time display",
                        ],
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
                "lazer data source folder beatmaps",
                &[
                    (
                        "Data folders",
                        &[
                            "Open Ritsu folder",
                            "Change folder location...",
                            "Import files",
                        ],
                    ),
                    (
                        "Downloads",
                        &[
                            "Beatmap catalogue",
                            "Automatically download missing beatmaps",
                            "+Prefer downloads without video",
                            "+Show explicit content in search results",
                        ],
                    ),
                ],
            ),
            Self::Profiles => (
                "YOU",
                "Local profiles",
                "",
                &[
                    (
                        "Profiles",
                        &[
                            "Create profiles with mod rules",
                            "Switch profiles on beatmap start if rules are true",
                            "Notify when switching profiles automatically",
                            "Suggest syncing plays saved under the same name",
                            "Extend SD/PF death timer to 1 minute",
                            "Reset SD/PF/SP profile count",
                        ],
                    ),
                    (
                        "Statistics & PP",
                        &[
                            "Local profile playtime method",
                            "Count every map and play as ranked",
                            "Count LOCAL maps towards PP",
                            "Gray out scores that do not go towards PP",
                            "Show total hit accuracy",
                            "Rebuild play statistics from saved scores",
                        ],
                    ),
                    (
                        "Replays",
                        &[
                            "Import replays from a folder",
                            "Export top replays",
                            "Export all replays",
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
                "",
                &[
                    (
                        "Connection",
                        &[
                            "Read requests from Twitch chat",
                            "Connect Twitch",
                            "Reply in chat",
                            "Twitch channel",
                        ],
                    ),
                    (
                        "Requests",
                        &[
                            "Add requests automatically",
                            "Queue limit",
                            "Requests per viewer",
                            "Minimum star rating",
                            "Maximum star rating",
                        ],
                    ),
                    ("Moderation", &["Blocked viewers"]),
                ],
            ),
            Self::Controls => (
                "GAME",
                "Input",
                "controls keys keyboard shortcuts bindings configure mouse disable clicks during gameplay cursor sensitivity",
                &[
                    (
                        "Key debounce (anti-chatter)",
                        &[
                            "Filter double-taps (rapid trigger / chatter)",
                            "Threshold (ms)",
                        ],
                    ),
                    (
                        "Mouse",
                        &[
                            "High precision mouse",
                            "Confine mouse cursor to window",
                            "Disable mouse wheel adjusting volume during gameplay",
                        ],
                    ),
                    (
                        "Tablet",
                        &[
                            "Reset to full area",
                            "Width",
                            "Height",
                            "Rotation",
                            "X offset",
                            "Y offset",
                            "Aspect ratio",
                            "Lock aspect ratio",
                            "Tip pressure for click",
                        ],
                    ),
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
                "universal offset audio offset background dim gameplay cursor size",
                &[
                    (
                        "General",
                        &["Score display mode", "Hit lighting", "Star fountains"],
                    ),
                    (
                        "Audio",
                        &[
                            "Hitsound stereo separation",
                            "Always play first combo break sound",
                            "Constant hitsound volume",
                        ],
                    ),
                    (
                        "Background",
                        &[
                            "Background blur",
                            "Lighten playfield during breaks",
                            "Fade playfield to red when health is low",
                        ],
                    ),
                    (
                        "Beatmap",
                        &[
                            "Beatmap skins",
                            "Beatmap colours",
                            "Beatmap hitsounds",
                            "Storyboard / video",
                            "Combo colour normalisation",
                        ],
                    ),
                    (
                        "HUD",
                        &[
                            "HUD overlay visibility mode",
                            "Show replay settings overlay",
                            "Always show key overlay",
                            "Always show gameplay leaderboard",
                            "Require holding key to pause gameplay",
                            "Always show hold for menu button",
                            "Show health display even when you can't fail",
                        ],
                    ),
                    (
                        "Input",
                        &[
                            "Adjust gameplay cursor size based on current beatmap",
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
                    (
                        "Retries and breaks",
                        &[
                            "Confirm Retry/Quit on long attempts",
                            "Skip breaks mid-map",
                            "Skip breaks with a single confirmation",
                            "Skip directly to the end of breaks",
                        ],
                    ),
                ],
            ),
            Self::Osu => (
                "GAME",
                "osu!",
                "snaking in sliders snaking out sliders cursor trail",
                &[(
                    "Playfield",
                    &["Hit animations", "Cursor ripples", "Playfield border style"],
                )],
            ),
            Self::Taiko => (
                "GAME",
                "osu!taiko",
                "",
                &[(
                    "Gameplay",
                    &[
                        "Touch control scheme",
                        "Hit animations",
                        "Rate-adjusted hit animations",
                    ],
                )],
            ),
            Self::Mania => (
                "GAME",
                "osu!mania",
                "",
                &[(
                    "Gameplay",
                    &[
                        "Scrolling direction",
                        "Scroll speed",
                        "Timing-based note colouring",
                        "Touch overlay",
                    ],
                )],
            ),
            Self::Appearance => (
                "LOOK & SOUND",
                "Appearance",
                "current skin show hit circle numbers choose archive folder osk",
                &[
                    (
                        "Workshops",
                        &["Skin Workshop", "Interface Workshop", "Skin layout editor"],
                    ),
                    (
                        "Skin",
                        &[
                            "Rename",
                            "Export",
                            "Delete",
                            "Pin skin",
                            "Cycle through favourites only",
                        ],
                    ),
                    (
                        "Appearance",
                        &[
                            "Interface set",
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
                            "Background animation",
                            "Seasonal backgrounds",
                        ],
                    ),
                ],
            ),
            Self::Menus => (
                "LOOK & SOUND",
                "Menus",
                "",
                &[
                    (
                        "Cursor & menus",
                        &[
                            "Rotate cursor when dragging",
                            "Menu cursor size",
                            "Menu cursor style",
                            "Parallax",
                            "Parallax during gameplay",
                            "Hold-to-confirm activation time",
                            "Auto-hide toolbar",
                        ],
                    ),
                    (
                        "Main menu",
                        &[
                            "Menu tips",
                            "Interface voices",
                            "g0v0! music theme",
                            "Intro sequence",
                        ],
                    ),
                    (
                        "Song select",
                        &[
                            "Show converted beatmaps",
                            "Random selection algorithm",
                            "Mod select hotkey style",
                            "Automatically focus search text box in mod select",
                            "Song select background blur",
                            "Strictly vertical UI (no slant)",
                            "Use stable font (Aller)",
                        ],
                    ),
                ],
            ),
            Self::Audio => (
                "LOOK & SOUND",
                "Audio",
                "music effects volume mixer",
                &[
                    (
                        "Devices",
                        &[
                            "Output device",
                            "Low-latency audio (Oboe)",
                            "Use legacy audio mode",
                            "Exclusive audio device access",
                        ],
                    ),
                    (
                        "Volume",
                        &["Master", "Master (window inactive)", "Hitsound"],
                    ),
                    ("Offset", &["Adjust beatmap offset automatically"]),
                    ("Exclusive audio", &["Device period"]),
                ],
            ),
            Self::Display => (
                "LOOK & SOUND",
                "Graphics",
                "display renderer wgpu screen mode fullscreen performance frame limiter precise fps vertical sync vsync show latency counter v2",
                &[
                    (
                        "Layout",
                        &[
                            "Display",
                            "Resolution",
                            "UI scaling",
                            "Screen scaling",
                            "Horizontal position",
                            "Vertical position",
                            "Horizontal scale",
                            "Vertical scale",
                            "Minimise on focus loss",
                            "Shrink game to safe area",
                        ],
                    ),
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
                "",
                &[
                    ("General", &["Run latency certifier"]),
                    (
                        "Max PP",
                        &[
                            "Precalculate full Max PP grid",
                            "Precalculation priority",
                            "Clear Max PP cache",
                        ],
                    ),
                    (
                        "Beatmaps",
                        &[
                            "Restore all hidden difficulties",
                            "Restore all recently deleted beatmaps",
                        ],
                    ),
                    (
                        "Mod presets",
                        &[
                            "Import mod presets from JSON",
                            "Export mod presets to JSON",
                            "Restore all recently deleted mod presets",
                        ],
                    ),
                    (
                        "Danger zone",
                        &[
                            "Delete ALL skins",
                            "Delete ALL collections",
                            "Delete ALL scores",
                            "Delete ALL beatmaps",
                            "Delete ALL beatmap videos",
                            "Reset ALL beatmap offsets",
                            "Delete ALL mod presets",
                        ],
                    ),
                ],
            ),
            Self::Debug => (
                "SYSTEM",
                "Debug",
                "frame profiler capture start continuous recording stop open profiles folder spikes gpu nvidia power temperature clocks",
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
    fn matches(self, q: &str) -> bool {
        let (_, title, live, sections) = self.info();
        q.is_empty()
            || title.to_lowercase().contains(q)
            || live.contains(q)
            || sections.iter().any(|(h, rows)| {
                h.to_lowercase().contains(q) || rows.iter().any(|r| r.to_lowercase().contains(q))
            })
    }
}
