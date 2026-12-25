//! Every setting that Ritsu Rust has, for the search (Ctrl+K).
use super::{Category, fps_label, overlay, performance_label};
use crate::finder::{Group, Icon, Row, Run};
use egui::Context;
#[cfg(test)]
use egui::Id;
use ritsu_contracts::song_select::{
    Best, Changes, ModBadges, ModKeys, ModList, Panels, StatsView, Titles,
};
use ritsu_contracts::{MouseConfinement, PrecalcMode, Settings, catalogue::Source};
use ritsu_framework::ui::drawing::{self, Drawing};
use ritsu_lang::tr;

/// Its name on the page, other words for it, and its value.
type Line = (&'static str, &'static str, fn(&Settings) -> String);
type Part = (&'static str, &'static [Line]);

fn yes(on: bool) -> String {
    if on { tr("find.on") } else { tr("find.off") }.into()
}
fn percent(value: f32) -> String {
    format!("{:.0}%", value * 100.)
}
fn nothing(_: &Settings) -> String {
    String::new()
}

const PAGES: &[(Category, &[Part])] = &[
    (
        Category::General,
        &[
            ("Quick actions", &[]),
            (
                "Language",
                &[
                    ("Language", "langue english french francais", |s| {
                        let mut all = ritsu_lang::all();
                        let name = all.find(|(code, _)| *code == s.language);
                        name.map_or("English", |(_, name)| name).into()
                    }),
                    ("Prefer 24-hour time display", "clock horloge", |s| {
                        yes(s.clock_24h)
                    }),
                ],
            ),
        ],
    ),
    (
        Category::Library,
        &[
            ("Data folders", &[]),
            (
                "Downloads",
                &[
                    ("Beatmap catalogue", "source torii hinai", |s| {
                        match s.catalogue_source {
                            Source::Auto => "Auto",
                            Source::Torii => "Torii",
                            Source::Hinai => "Hinai",
                        }
                        .into()
                    }),
                    ("Include video when available", "", |s| {
                        yes(s.catalogue_video)
                    }),
                    ("Show explicit content in search results", "", |s| {
                        yes(s.catalogue_explicit)
                    }),
                ],
            ),
        ],
    ),
    (
        Category::Profiles,
        &[
            (
                "Statistics & PP",
                &[
                    ("Local profile playtime method", "drain map length", |s| {
                        if s.drain_playtime {
                            "Drain length"
                        } else {
                            "Map length"
                        }
                        .into()
                    }),
                    ("Gray out scores that do not go towards PP", "", |s| {
                        yes(s.gray_excluded)
                    }),
                    ("Show total hit accuracy", "", |s| yes(s.show_hit_accuracy)),
                ],
            ),
            (
                "Profiles",
                &[
                    (
                        "Switch profiles on beatmap start if rules are true",
                        "automatic",
                        |s| yes(s.automatic_profile),
                    ),
                    ("Notify when switching profiles automatically", "", |s| {
                        yes(s.notify_profile)
                    }),
                ],
            ),
            ("Replays", &[]),
        ],
    ),
    (
        Category::Twitch,
        &[
            (
                "Connection",
                &[("Read requests from Twitch chat", "channel viewers", |s| {
                    yes(s.twitch.enabled)
                })],
            ),
            (
                "Requests",
                &[
                    ("Accept new requests", "open twitch", |s| yes(s.twitch.open)),
                    ("Pending request limits", "total viewer twitch", |s| {
                        s.twitch.limit.to_string()
                    }),
                    (
                        "Star rating",
                        "minimum maximum requests twitch difficulty",
                        |s| format!("{:.1} – {:.1}", s.twitch.min_stars, s.twitch.max_stars),
                    ),
                ],
            ),
            ("Moderation", &[("Blocked viewers", "twitch", nothing)]),
        ],
    ),
    (
        Category::Controls,
        &[
            (
                "Hit bindings",
                &[
                    ("Use mouse buttons to hit", "clicks disable", |s| {
                        yes(s.mouse_buttons)
                    }),
                    (
                        "Disable mouse wheel adjusting volume during gameplay",
                        "",
                        |s| yes(s.disable_gameplay_volume_wheel),
                    ),
                    ("Confine mouse cursor to window", "", |s| {
                        match s.confine_mouse {
                            MouseConfinement::Never => "Never",
                            MouseConfinement::DuringGameplay => "During gameplay",
                            MouseConfinement::Always => "Always while focused",
                        }
                        .into()
                    }),
                    ("Sensitivity", "cursor mouse raw", |s| {
                        format!("{:.2}×", s.sensitivity)
                    }),
                ],
            ),
            (
                "Key debounce (anti-chatter)",
                &[
                    (
                        "Filter double-taps (rapid trigger / chatter)",
                        "debounce",
                        |s| yes(s.key_debounce),
                    ),
                    ("Threshold", "debounce chatter", |s| {
                        format!("{} ms", s.key_debounce_ms)
                    }),
                ],
            ),
            ("Keyboard shortcuts", &[]),
            (
                "Tablet",
                &[
                    ("Use Windows Ink during gameplay", "tablet pen", |s| {
                        yes(s.tablet.enabled)
                    }),
                    ("Lock aspect ratio", "tablet area", |s| {
                        yes(s.tablet.lock_ratio)
                    }),
                    ("Width", "tablet area size", |s| {
                        format!("{:.0}%", s.tablet.size[0])
                    }),
                    ("Height", "tablet area size", |s| {
                        format!("{:.0}%", s.tablet.size[1])
                    }),
                    ("X offset (centre)", "tablet area position", |s| {
                        format!("{:.0}%", s.tablet.centre[0])
                    }),
                    ("Y offset (centre)", "tablet area position", |s| {
                        format!("{:.0}%", s.tablet.centre[1])
                    }),
                    ("Rotation", "tablet area angle", |s| {
                        format!("{}°", s.tablet.rotation)
                    }),
                    ("Disable pen taps during gameplay", "tablet click", |s| {
                        yes(s.tablet.disable_taps)
                    }),
                    ("Tip pressure for click", "tablet pen", |s| {
                        format!("{}%", s.tablet.pressure)
                    }),
                ],
            ),
        ],
    ),
    (
        Category::Gameplay,
        &[
            (
                "Timing",
                &[("Universal offset", "audio latency", |s| {
                    format!("{} ms", s.offset_ms)
                })],
            ),
            (
                "Playfield",
                &[
                    ("Background dim", "dark assombrir", |s| percent(s.dim)),
                    ("Background blur", "", |s| percent(s.blur)),
                    ("Skip breaks mid-map", "pause", |s| yes(s.skip_breaks)),
                    ("Skip breaks with a single confirmation", "", |s| {
                        yes(s.skip_once)
                    }),
                    ("Skip directly to the end of breaks", "", |s| {
                        yes(s.skip_to_end)
                    }),
                    ("Confirm Retry/Quit on long attempts", "", |s| {
                        yes(s.confirm_long_attempts)
                    }),
                    ("Lighten playfield during breaks", "", |s| {
                        yes(s.lighten_breaks)
                    }),
                    ("Fade playfield to red when health is low", "hp", |s| {
                        yes(s.low_health_red)
                    }),
                    ("Hit lighting", "effects", |s| yes(s.hit_lighting)),
                    (
                        "Adjust gameplay cursor size based on current beatmap",
                        "circle size",
                        |s| yes(s.auto_cursor_size),
                    ),
                    ("Cursor size", "scale", |s| {
                        format!("{:.1}×", s.cursor_scale)
                    }),
                ],
            ),
            (
                "Beatmap",
                &[
                    (
                        "Beatmap colours",
                        "combo colors",
                        |s| yes(s.beatmap_colours),
                    ),
                    ("Combo colour normalisation", "color", |s| {
                        percent(s.combo_normalisation)
                    }),
                    ("Beatmap hitsounds", "", |s| yes(s.beatmap_hitsounds)),
                    ("Slider tick sounds", "", |s| yes(s.slider_tick_sounds)),
                    ("Always play first combo break sound", "miss", |s| {
                        yes(s.first_combo_break)
                    }),
                    (
                        "Constant hitsound volume",
                        "",
                        |s| yes(s.constant_hitsounds),
                    ),
                    ("Hitsound volume", "", |s| percent(s.hitsound_volume)),
                ],
            ),
            (
                "HUD",
                &[
                    (
                        "Show gameplay HUD",
                        "interface overlay",
                        |s| yes(s.show_hud),
                    ),
                    (
                        "Show circular progress above legacy skin artwork",
                        "hud",
                        |s| yes(s.progress_above_skin),
                    ),
                    ("Always show key overlay", "hud", |s| yes(s.show_keys)),
                    ("Show replay settings overlay", "", |s| {
                        yes(s.show_replay_settings)
                    }),
                    ("Require holding key to pause gameplay", "", |s| {
                        yes(s.hold_to_pause)
                    }),
                ],
            ),
        ],
    ),
    (
        Category::Osu,
        &[(
            "Playfield",
            &[
                ("Snaking in sliders", "", |s| yes(s.snake_in)),
                ("Snaking out sliders", "", |s| yes(s.snake_out)),
                ("Cursor trail", "", |s| yes(s.trail)),
                ("Cursor ripples", "", |s| yes(s.cursor_ripples)),
                ("Hit animations", "", |s| yes(s.hit_animations)),
                ("Show playfield border", "", |s| yes(s.playfield_border)),
            ],
        )],
    ),
    (
        Category::Taiko,
        &[
            (
                "Gameplay",
                &[
                    ("Hit animations", "", |s| yes(s.taiko_hit_animations)),
                    ("Rate-adjusted hit animations", "", |s| {
                        yes(s.taiko_rate_adjusted)
                    }),
                ],
            ),
            ("Key bindings", &[]),
        ],
    ),
    (Category::Catch, &[("Key bindings", &[])]),
    (
        Category::Mania,
        &[
            (
                "Gameplay",
                &[
                    ("Scroll upwards", "direction", |s| yes(s.mania_scroll_up)),
                    ("Scroll speed", "", |s| {
                        format!("{:.1}", s.mania_scroll_speed)
                    }),
                    ("Timing-based note colouring", "colors", |s| {
                        yes(s.mania_timing_colours)
                    }),
                ],
            ),
            ("Key bindings", &[]),
        ],
    ),
    (
        Category::Appearance,
        &[
            ("Workshops", &[]),
            (
                "Skin",
                &[
                    ("Current skin", "osk import skins argon apparence", nothing),
                    ("Show hit circle numbers", "combo", |s| yes(s.numbers)),
                    ("Cycle through pinned skins only", "favourites", |s| {
                        yes(s.cycle_pinned_skins)
                    }),
                ],
            ),
            (
                "Interface",
                &[("Interface set", "layout lazer stable classic", |s| {
                    s.interface.name().into()
                })],
            ),
        ],
    ),
    (
        Category::Menus,
        &[
            (
                "Cursor & menus",
                &[
                    ("Reduce animations", "motion", |s| yes(s.reduce_motion)),
                    ("Parallax", "", |s| yes(s.menu_parallax)),
                    (
                        "Auto-hide toolbar",
                        "top bar barre",
                        |s| yes(s.hide_toolbar),
                    ),
                ],
            ),
            (
                "Main menu",
                &[
                    ("Background animation", "", |s| yes(s.menu_motion)),
                    ("Menu tips", "", |s| yes(s.menu_tips)),
                    ("Main menu buttons", "stacked side by side", |s| {
                        if s.menu_stacked {
                            "Stacked"
                        } else {
                            "Side by side"
                        }
                        .into()
                    }),
                    ("Hold Escape to exit", "confirm quit", |s| {
                        match s.exit_hold_ms {
                            0 => "Always ask".into(),
                            ms => format!("{ms} ms"),
                        }
                    }),
                ],
            ),
            (
                "Song select",
                &[
                    ("Expand all groups in Song Select", "", |s| {
                        yes(s.expand_all_groups)
                    }),
                    ("Show converted beatmaps by default", "", |s| {
                        yes(s.show_converted)
                    }),
                    ("Song select background blur", "", |s| {
                        percent(s.select_blur)
                    }),
                    ("Random selection algorithm", "shuffle", |s| {
                        if s.random_sets {
                            "By beatmap set"
                        } else {
                            "By difficulty"
                        }
                        .into()
                    }),
                    ("Beatmap panels", "slanted classic list carousel", |s| {
                        match s.song_select.panels {
                            Panels::Slanted => "Slanted",
                            Panels::Classic => "Classic",
                        }
                        .into()
                    }),
                    ("Beatmap stats", "graph circle size approach", |s| {
                        match s.song_select.stats {
                            StatsView::Swap => "Swap places",
                            StatsView::Keep => "Stay on top",
                            StatsView::Open => "Always open",
                        }
                        .into()
                    }),
                    ("Mod changes", "difference before after colour", |s| {
                        match s.song_select.changes {
                            Changes::Difference => "Difference",
                            Changes::Both => "Before and after",
                            Changes::Colour => "Colour only",
                        }
                        .into()
                    }),
                    ("Your best", "score accuracy pp", |s| {
                        match s.song_select.best {
                            Best::Follow => "Follow score sort",
                            Best::Accuracy => "Accuracy",
                            Best::Pp => "PP",
                            Best::Score => "Score",
                        }
                        .into()
                    }),
                    ("Sort titles", "group collection", |s| {
                        match s.song_select.titles {
                            Titles::Colour => "Colour",
                            Titles::Panel => "Panel",
                            Titles::Border => "Border",
                        }
                        .into()
                    }),
                    ("Mod list", "mods detailed compact tiles", |s| {
                        match s.song_select.mod_list {
                            ModList::Detailed => "Detailed",
                            ModList::Compact => "Compact",
                            ModList::Tiles => "Tiles",
                        }
                        .into()
                    }),
                    ("Mod badges", "mods icon text", |s| {
                        match s.song_select.mod_badges {
                            ModBadges::Both => "Icon and text",
                            ModBadges::Icon => "Icon",
                            ModBadges::Text => "Text",
                        }
                        .into()
                    }),
                    ("Mod select hotkey style", "mods keys shortcuts", |s| {
                        match s.song_select.mod_keys {
                            ModKeys::Classic => "Classic",
                            ModKeys::Sequential => "Sequential",
                        }
                        .into()
                    }),
                    (
                        "Automatically focus search text box in mod select",
                        "mods",
                        |s| yes(s.song_select.mod_search),
                    ),
                    (
                        "Show difficulty statistics in mod selection",
                        "mods pp stars",
                        |s| yes(s.song_select.mod_effects),
                    ),
                ],
            ),
        ],
    ),
    (
        Category::Audio,
        &[
            (
                "Audio devices",
                &[
                    ("Output device", "speakers headphones casque", |s| {
                        let output = s.audio_output.as_ref();
                        output.map_or("System default".into(), |o| o.name.clone())
                    }),
                    ("Output buffer", "latency", |s| match s.audio_buffer {
                        0 => "Driver default".into(),
                        frames => format!("{frames} frames"),
                    }),
                ],
            ),
            (
                "Volume",
                &[
                    ("Master", "volume", |s| percent(s.master)),
                    ("Master (window inactive)", "volume", |s| {
                        percent(s.inactive_master)
                    }),
                    ("Music", "volume musique", |s| percent(s.music)),
                    ("Song preview", "volume", |s| percent(s.preview_volume)),
                    ("Effects", "volume", |s| percent(s.effects)),
                    ("Hitsound stereo separation", "volume", |s| {
                        percent(s.hitsound_separation)
                    }),
                    ("Hitsound", "volume", |s| percent(s.hitsound_volume)),
                ],
            ),
        ],
    ),
    (
        Category::Display,
        &[
            (
                "Screen",
                &[
                    ("Renderer", "vulkan directx graphics", |s| {
                        s.renderer.label().into()
                    }),
                    ("Fullscreen", "plein window", |s| yes(s.fullscreen)),
                    ("Resolution", "window size", |s| {
                        s.window_size
                            .map_or("System default".into(), |[w, h]| format!("{w} × {h}"))
                    }),
                    ("Minimise on focus loss", "", |s| yes(s.minimise_unfocused)),
                    ("UI scaling", "interface size", |s| percent(s.ui_scale)),
                ],
            ),
            (
                "Screen layout",
                &[("Screen scaling", "", |s| yes(s.screen_scaling))],
            ),
            (
                "Playfield layout",
                &[
                    ("Playfield scale", "size", |s| {
                        format!("{}%", s.playfield_scale)
                    }),
                    ("Horizontal position", "playfield", |s| {
                        format!("{}%", s.playfield_x)
                    }),
                    ("Vertical position", "playfield", |s| {
                        format!("{}%", s.playfield_y)
                    }),
                ],
            ),
            (
                "Frame rate",
                &[
                    ("Frame rate limit", "fps limiter", |s| fps_label(s.fps)),
                    ("Precise 1000 FPS limiter", "", |s| yes(s.precise_limiter)),
                    ("Vertical sync", "vsync", |s| yes(s.vsync)),
                    ("Performance statistics", "fps counter latency", |s| {
                        performance_label(s.performance).into()
                    }),
                ],
            ),
        ],
    ),
    (
        Category::Maintenance,
        &[
            (
                "Max PP",
                &[
                    ("Background precalculation", "cache max pp", |s| {
                        match s.precalc_mode {
                            PrecalcMode::Active => "Active mods only",
                            PrecalcMode::Auto => "Automatic",
                            PrecalcMode::Full => "Full grid",
                        }
                        .into()
                    }),
                    ("Workers", "threads precalculation", |s| {
                        match s.precalc_workers {
                            0 => "Auto".into(),
                            workers => workers.to_string(),
                        }
                    }),
                ],
            ),
            ("Local data", &[]),
            ("Mod presets", &[]),
            ("Danger zone", &[]),
        ],
    ),
    (
        Category::Debug,
        &[("Miss sound", &[]), ("Frame profiler", &[])],
    ),
];

fn icon(page: Category) -> Drawing {
    use Category::*;
    match page {
        General => drawing::GEAR,
        Library => drawing::FOLDER,
        Profiles => drawing::USER,
        Twitch => drawing::CHAT,
        Controls => drawing::KEYBOARD,
        Gameplay => drawing::PLAY,
        Osu | Taiko | Catch | Mania => drawing::TARGET,
        Appearance => drawing::BRUSH,
        Menus => drawing::WINDOW,
        Audio => drawing::SOUND,
        Display => drawing::WINDOW,
        Maintenance => drawing::RETRY,
        Debug => drawing::CHART,
    }
}

/// Other words for a whole page or one of its parts.
fn words(name: &str) -> &'static str {
    match name {
        "Input" => "controls keyboard mouse clavier souris",
        "Graphics" => "display graphismes affichage video",
        "Audio" => "sound son volume",
        "Keyboard shortcuts" => "key configuration raccourcis bindings touches",
        "Hit bindings" => "keys touches",
        "Key bindings" => "keys touches",
        "Local profiles" => "profils",
        "Replays" => "export import osr",
        "Local data" => "restore hidden skins beatmaps clear cache statistics",
        "Mod presets" => "import export restore deleted",
        "Danger zone" => "reset beatmap offsets",
        "Library" => "bibliotheque",
        "Appearance" => "apparence skins",
        _ => "",
    }
}

/// The setting, or what it belongs to when the page leaves it out for now.
fn place(part: &'static str, label: &'static str, s: &Settings) -> &'static str {
    let hidden = match label {
        "Threshold" => !s.key_debounce,
        "Skip breaks with a single confirmation" | "Skip directly to the end of breaks" => {
            !s.skip_breaks
        }
        "Show circular progress above legacy skin artwork" | "Always show key overlay" => {
            !s.show_hud
        }
        "Rate-adjusted hit animations" => !s.taiko_hit_animations,
        "Notify when switching profiles automatically" => !s.automatic_profile,
        "Resolution" => s.fullscreen,
        "Minimise on focus loss" => !s.fullscreen,
        "Frame rate limit" => s.vsync,
        "Precise 1000 FPS limiter" => s.vsync || s.fps != 1000,
        "Tip pressure for click" => !s.tablet.enabled || s.tablet.disable_taps,
        "Use Windows Ink during gameplay" => !cfg!(windows),
        _ => part == "Tablet" && !s.tablet.enabled,
    };
    match label {
        // The whole page is one switch.
        "Accept new requests" | "Pending request limits" | "Star rating" | "Blocked viewers"
            if !s.twitch.enabled =>
        {
            "Connection"
        }
        // The screen has settings of the same name.
        "Horizontal position" | "Vertical position" => "Playfield scale",
        _ if hidden => part,
        _ => label,
    }
}

/// The pages, their parts, then each setting with its value.
pub(crate) fn rows(settings: &Settings) -> Vec<Row> {
    let mut rows = vec![];
    for &(page, parts) in PAGES {
        let title = page.title();
        let new = |id: String, name: &str, label| Row {
            group: Group::Settings,
            icon: Icon::Drawing(icon(page)),
            words: words(name).into(),
            run: Run::Setting(title, label),
            ..Row::new(id, name)
        };
        rows.push(new(format!("page:{title}"), title, ""));
        for &(part, lines) in parts {
            if part != title && !lines.iter().any(|line| line.0 == part) {
                rows.push(Row {
                    note: title.into(),
                    ..new(format!("part:{title}/{part}"), part, part)
                });
            }
            for &(label, words, value) in lines {
                let to = place(part, label, settings);
                rows.push(Row {
                    note: format!("{title} › {part}"),
                    words: words.into(),
                    value: value(settings),
                    ..new(format!("set:{title}/{label}"), label, to)
                });
            }
        }
    }
    rows
}

impl crate::Client {
    /// Opens the settings on this page, at this setting or part.
    pub fn open_setting(&mut self, ctx: &Context, current: &Settings, page: &str, label: &str) {
        self.open_settings(current);
        self.settings.select_category(page);
        overlay::go_to(ctx, label);
    }
    /// Opens the settings with this search.
    pub fn find_setting(&mut self, current: &Settings, text: &str) {
        self.open_settings(current);
        self.settings.search = text.into();
    }
}

/// Names met while a page is drawn.
#[cfg(test)]
pub(super) fn met(ctx: &Context) -> Vec<String> {
    ctx.data_mut(|d| d.remove_temp(met_id()).unwrap_or_default())
}
#[cfg(test)]
pub(super) fn met_id() -> Id {
    Id::new("settings-met")
}

#[cfg(test)]
mod tests {
    use super::super::SettingsPanel;
    use super::*;
    use egui::{Pos2, RawInput, Rect, vec2};

    fn page(panel: &mut SettingsPanel, ctx: &Context, settings: &Settings) -> f32 {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 800.))),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| {
            panel.show(ctx, settings);
        });
        ctx.data(|d| d.get_temp(Id::new("settings-landed")).unwrap_or(-1.))
    }
    fn everything() -> Settings {
        let mut s = Settings {
            key_debounce: true,
            screen_scaling: true,
            automatic_profile: true,
            fps: 1000,
            vsync: false,
            ..Default::default()
        };
        s.tablet.enabled = true;
        s.twitch.enabled = true;
        s
    }

    #[test]
    fn each_row_names_something_on_its_page_and_none_is_left_out() {
        let mut lost = vec![];
        for fullscreen in [false, true] {
            let settings = Settings {
                fullscreen,
                ..everything()
            };
            for &(category, parts) in PAGES {
                let ctx = Context::default();
                let mut panel = SettingsPanel::default();
                panel.open(&settings);
                assert!(panel.select_category(category.title()));
                page(&mut panel, &ctx, &settings);
                let met = met(&ctx);
                let has = |name: &str| met.iter().any(|met| met == name);
                for (part, lines) in parts {
                    assert!(has(part), "{part} is not in {category:?}");
                    for (label, ..) in *lines {
                        let name = place(part, label, &settings);
                        assert!(has(name), "{name} is not in {category:?}");
                    }
                }
                let known = |name: &str| {
                    let lines = |(part, lines): &Part| {
                        *part == name || lines.iter().any(|line| line.0 == name)
                    };
                    parts.iter().any(lines)
                };
                // Parts of a larger setting, or of a tool.
                let inside = ["Horizontal scale", "Vertical scale"];
                let tools = ["Renderer benchmark", "Repeat in reverse order"];
                // In gray, for what Ritsu Rust does not have yet.
                let missing = |name: &str| {
                    let mut all = category.info().3.iter();
                    all.any(|(part, _)| *part == name)
                };
                for name in &met {
                    let name = name.as_str();
                    if !known(name)
                        && !missing(name)
                        && !inside.contains(&name)
                        && !tools.contains(&name)
                        && !name.starts_with("Include NVIDIA")
                    {
                        lost.push(format!("{category:?} {name}"));
                    }
                }
            }
        }
        assert!(lost.is_empty(), "cannot be found: {lost:#?}");
    }

    #[test]
    fn the_workshop_also_has_the_choices_of_song_select() {
        use ritsu_contracts::interface::Preset;
        for preset in [Preset::Lazer, Preset::Stable] {
            let mut settings = Settings::default();
            settings.interface.select(preset.label());
            let ctx = Context::default();
            let mut panel = SettingsPanel::default();
            panel.open(&settings);
            panel.open_interface();
            page(&mut panel, &ctx, &settings);
            let met = met(&ctx);
            for name in ["Beatmap panels", "Beatmap stats", "Sort titles"] {
                let there = met.iter().any(|met| met == name);
                assert_eq!(there, preset == Preset::Lazer, "{name} {preset:?}");
            }
        }
    }

    #[test]
    fn a_row_opens_its_setting_in_view() {
        let settings = Settings::default();
        let ctx = Context::default();
        let mut client = crate::Client::default();
        client.open_setting(&ctx, &settings, "Gameplay", "Show gameplay HUD");
        for _ in 0..60 {
            page(&mut client.settings, &ctx, &settings);
        }
        let y = page(&mut client.settings, &ctx, &settings);
        assert!((100. ..700.).contains(&y), "{y}");
        assert_eq!(client.settings.category, Category::Gameplay);
    }

    #[test]
    fn a_setting_left_out_for_now_opens_what_it_belongs_to() {
        let mut s = Settings::default();
        let to = |s: &Settings| {
            let mut rows = rows(s).into_iter();
            let row = rows.find(|row| row.name == "Threshold").unwrap();
            row.run
        };
        let part = "Key debounce (anti-chatter)";
        s.key_debounce = false;
        assert_eq!(to(&s), Run::Setting("Input", part));
        s.key_debounce = true;
        assert_eq!(to(&s), Run::Setting("Input", "Threshold"));
    }
}
