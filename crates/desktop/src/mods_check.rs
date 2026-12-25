//! Capture the mod screen over a real beatmap, in each of its styles.
use super::{
    screen_check::{click, point, press, send, Check, Stage},
    settings,
};
use egui::{Event, Id, Key, Modifiers, PointerButton, Pos2};
use ritsu_contracts::{
    presets::Preset,
    profiles::{PlayConfig, Ruleset},
    song_select::{Look, ModBadges, ModList},
    Action,
};
use std::path::PathBuf;

const STAGES: [Stage; 18] = [
    ("empty", 5000),
    ("chosen", 1200),
    ("looked", 1200),
    ("settings", 1200),
    ("adjust", 1200),
    ("many", 1200),
    ("search", 900),
    ("menu", 900),
    ("compact", 1200),
    ("tiles", 1200),
    ("icons", 1200),
    ("text", 900),
    ("mania-select", 3000),
    ("mania", 1200),
    ("mania-quick", 1200),
    ("taiko-select", 3000),
    ("taiko", 1200),
    ("select", 1500),
];

fn config(codes: &str) -> PlayConfig {
    let mut config = PlayConfig::standard(0);
    codes
        .split_whitespace()
        .for_each(|code| config.toggle(code));
    config
}

/// Where a control was with the last frame.
fn place(ctx: &egui::Context, id: Id) -> Result<Pos2, String> {
    let found = ctx.read_response(id);
    let rect = found.ok_or_else(|| format!("{id:?} is not on the screen"))?;
    Ok(rect.interact_rect.center())
}

pub(super) fn run(root: PathBuf, out: PathBuf) -> Result<(), String> {
    let mut check = Check::new(root, out)?;
    check.app.init_profiles();
    check.app.ui.reveal_map();
    check.app.selected = check.songs[1];
    let slow = {
        let mut config = config("HT");
        config.set_value("HT", "speed_change", 0.85);
        config
    };
    let named = |name: &str, config| Preset {
        name: name.into(),
        description: String::new(),
        config,
    };
    let presets = vec![
        named("Farm", config("HD DT")),
        named("Precision", config("HR HD")),
        named("Consistency", config("HD SD")),
        named("Fresh patterns", config("RDV2")),
        named("Reading", config("HFR HD")),
        named("Slower practice", slow),
    ];
    check.app.ui.set_presets(presets.clone(), None);
    check.app.presets = presets;
    check.run(&STAGES, move |stage, app, ctx, audio| {
        let f1 = || press(Key::F1, Modifiers::NONE);
        let escape = || press(Key::Escape, Modifiers::NONE);
        app.settings.song_select = Look {
            mod_list: match stage {
                "compact" => ModList::Compact,
                "tiles" => ModList::Tiles,
                _ => ModList::Detailed,
            },
            mod_badges: match stage {
                "icons" => ModBadges::Icon,
                "text" => ModBadges::Text,
                _ => ModBadges::Both,
            },
            ..Look::default()
        };
        // Choosing mods must not start the song again.
        if let Some((at, ..)) = app.preview.status() {
            println!("         music at {at:.1} s");
        }
        match stage {
            "empty" => {
                settings::apply(&app.settings, &mut audio.lock().unwrap());
                app.config = config("");
                send(app, ctx, audio, f1());
            }
            "chosen" => app.config = config("HR DT HD"),
            "looked" => point(ctx, place(ctx, Id::new(("mod", "EZ")))?),
            "settings" => {
                click(
                    ctx,
                    place(ctx, Id::new("mods-customise"))?,
                    PointerButton::Primary,
                );
            }
            "adjust" => app.config = config("DA DT HD"),
            "many" => {
                send(app, ctx, audio, escape());
                app.config = config("HR DT HD FL SD WG MR SY AL");
            }
            "search" => {
                send(app, ctx, audio, press(Key::Tab, Modifiers::NONE));
                send(app, ctx, audio, vec![]);
                send(app, ctx, audio, vec![Event::Text("ra".into())]);
            }
            "menu" => {
                send(app, ctx, audio, escape());
                app.config = config("HR DT");
                let at = ctx.screen_rect().size() * egui::vec2(0.12, 0.3);
                click(ctx, at.to_pos2(), PointerButton::Secondary);
            }
            "compact" => {
                send(app, ctx, audio, escape());
                point(ctx, ctx.screen_rect().center_top() + egui::vec2(260., 78.));
            }
            "mania-select" | "taiko-select" => {
                let mode = if stage == "mania-select" {
                    Ruleset::Mania
                } else {
                    Ruleset::Taiko
                };
                let command = app.command(Action::ChooseMode(mode), &mut audio.lock().unwrap());
                command?;
                if stage == "mania-select" {
                    let bits = ritsu_contracts::mods::HD | ritsu_contracts::mods::DT;
                    app.command(Action::ModeMods(bits, 1.3), &mut audio.lock().unwrap())?;
                }
            }
            "mania" | "taiko" => send(app, ctx, audio, f1()),
            "mania-quick" => {
                for key in [Key::A, Key::S] {
                    send(app, ctx, audio, press(key, Modifiers::NONE));
                }
            }
            "select" => {
                app.command(Action::ChooseMode(Ruleset::Osu), &mut audio.lock().unwrap())?;
                app.config = config("HR DT HD");
                app.config.set_value("DT", "speed_change", 1.3);
            }
            _ => {}
        }
        Ok(())
    })
}
