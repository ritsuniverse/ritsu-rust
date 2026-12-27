//! Capture the Skin Workshop: each category, the comparison, the library.
use super::*;
use crate::screen_check::{click, point, send, Check, Shared};
use egui::Id;
use std::path::PathBuf;

const STAGES: [(&str, u64); 44] = [
    ("circles", 2600),
    ("circles-colour", 1500),
    ("circles-gradient", 1500),
    ("compare", 1600),
    ("compare-alone", 1200),
    ("sliders", 2200),
    ("spinners", 2600),
    ("cursor", 1800),
    ("sounds", 1500),
    ("elements", 1500),
    ("pieces", 1500),
    ("light", 1500),
    ("map", 2500),
    ("full", 1500),
    ("library", 3500),
    ("library-sounds", 1500),
    ("skins", 1500),
    ("versions", 1200),
    ("closed", 600),
    ("folded", 600),
    ("leave", 1200),
    ("argon", 2600),
    ("argon-library", 1200),
    ("editor", 1200),
    ("editor-draft", 1500),
    ("editor-timing", 1000),
    ("editor-song", 1000),
    ("editor-kept", 1000),
    ("mapper-missing", 1000),
    ("editor-drafts", 1000),
    ("ui-open", 1000),
    ("ui-play", 1500),
    ("ui-play-layer", 1000),
    ("ui-play-library", 1200),
    ("ui-pause", 1200),
    ("ui-results", 1500),
    ("ui-launch", 1200),
    ("ui-home", 1200),
    ("ui-select", 1500),
    ("ui-mods", 1200),
    ("ui-profile", 1500),
    ("ui-library", 1200),
    ("ui-back", 800),
    ("edit", 1500),
];

pub(crate) fn run(root: PathBuf, out: PathBuf) -> Result<(), String> {
    let mut check = Check::new(root, out)?;
    check.app.init_profiles();
    // Two runs, each under a minute.
    let cut = STAGES.iter().position(|s| s.0 == "ui-open").unwrap_or(0);
    let interface = std::env::args()
        .nth(7)
        .is_some_and(|what| what == "interface");
    let stages: &'static [_] = &STAGES;
    check.run(
        if interface {
            &stages[cut..]
        } else {
            &stages[..cut]
        },
        enter,
    )
}

fn enter(stage: &str, app: &mut App, ctx: &Context, audio: &Shared) -> Result<(), String> {
    let hit = |id: Id| -> Result<(), String> {
        let found = ctx.read_response(id).ok_or(format!("no {id:?}"))?;
        click(ctx, found.interact_rect.center(), PointerButton::Primary);
        Ok(())
    };
    if stage == "circles" {
        // The one with the most to show, or any other.
        let skins = choices(&app.lib.dir, None);
        let wanted = std::env::args().nth(7).unwrap_or_else(|| "WhiteCat".into());
        let found = skins.iter().find(|skin| skin.name.contains(&wanted));
        let there = PathBuf::from(&wanted);
        let path = if there.is_dir() {
            Some(there)
        } else {
            found.or(skins.first()).map(|skin| skin.path.clone())
        };
        app.command(Action::Skin(path), &mut audio.lock().unwrap())?;
        app.command(Action::Workshop, &mut audio.lock().unwrap())?;
        let session = app.workshop.as_mut().ok_or("Workshop did not open")?;
        // Something to compare.
        session
            .sources
            .look
            .sizes
            .insert(ritsu_client::look::Size::Circle, 1.2);
        return Ok(());
    }
    if stage == "argon" {
        app.workshop = None;
        app.command(Action::Skin(None), &mut audio.lock().unwrap())?;
        return app.command(Action::Workshop, &mut audio.lock().unwrap());
    }
    if stage == "editor" {
        app.workshop = None;
        return app.command(Action::BeatmapEditor, &mut audio.lock().unwrap());
    }
    if let Some(screen) = stage.strip_prefix("ui-") {
        match screen {
            "open" => {
                app.editor = None;
                app.ui.open_interface_workshop(&app.settings);
            }
            // Its layers follow its name.
            "play-layer" => {
                let area = ctx.screen_rect();
                let at = area.center_top() + egui::vec2(0., 0.3) * area.size();
                click(ctx, at, PointerButton::Primary);
            }
            "back" => hit(Id::new("atelier-foot").with("back"))?,
            "play-library" => hit(Id::new("atelier-foot").with(3usize))?,
            other => {
                let key = match other {
                    "pause" => "edit.screen.pause",
                    "results" => "edit.screen.results",
                    "launch" => "edit.screen.launch",
                    "home" => "edit.screen.home",
                    "select" => "edit.screen.select",
                    "mods" => "edit.screen.mods",
                    "profile" => "edit.screen.profile",
                    "library" => "edit.screen.library",
                    _ => "edit.screen.play",
                };
                let name = ritsu_lang::tr(key);
                hit(Id::new(("bench-category", name)))?;
            }
        }
        return Ok(());
    }
    if stage == "edit" {
        app.ui.edit_screen(&app.settings, None);
        return Ok(());
    }
    if let Some(editor) = &mut app.editor {
        match stage {
            "editor-draft" => {
                editor.fork(&app.lib, app.selected)?;
                let sheet = editor.sheet().ok_or("No draft")?;
                let slider = |n: &ritsu_client::editor::Note| n.kind & 2 != 0;
                let index = sheet.doc.notes.iter().position(slider).unwrap_or(0);
                sheet.cursor = sheet.doc.notes[index].time - 250;
                sheet.selected = Some(index);
            }
            "editor-kept" => hit(Id::new("editor-foot").with(0usize))?,
            "editor-timing" => hit(Id::new("editor-tab").with(1usize))?,
            "editor-song" => hit(Id::new("editor-tab").with(2usize))?,
            "mapper-missing" => editor.open_mapper(),
            _ => {
                *editor = crate::editor::Editor::open(&app.lib.dir);
            }
        }
        return Ok(());
    }
    let session = app.workshop.as_mut().ok_or("The workshop was closed")?;
    let panel = &mut session.panel;
    let foot = |i: usize| hit(Id::new("skin-foot").with(i));
    match stage {
        "circles-colour" => hit(Id::new("skin-combos").with(1usize))?,
        "circles-gradient" => {
            let combo = ritsu_client::workshop::first_colour();
            hit(combo)?;
        }
        "compare" => foot(1)?,
        "compare-alone" => hit(Id::new("skin-compare-way").with(1usize)).or_else(|_| {
            panel.compare_alone();
            Ok::<_, String>(())
        })?,
        "sliders" => {
            panel.original = false;
            panel.category = Category::Sliders;
        }
        "spinners" => panel.category = Category::Spinners,
        "cursor" => {
            panel.category = Category::Cursor;
            let area = ctx.screen_rect();
            point(ctx, area.right_top() + egui::vec2(-0.1, 0.18) * area.size());
        }
        "sounds" => panel.category = Category::Sounds,
        "elements" => panel.category = Category::Elements,
        "pieces" => panel.art_mode = true,
        "light" => {
            panel.art_mode = false;
            panel.category = Category::Circles;
            panel.backdrop = Backdrop::Light;
        }
        "map" => {
            panel.backdrop = Backdrop::Map;
            panel.show = Show::Map;
        }
        "full" => foot(4)?,
        "library" => {
            panel.full = false;
            panel.show = Show::One;
            panel.backdrop = Backdrop::Dark;
            panel.library = true;
        }
        "library-sounds" => panel.category = Category::Sounds,
        "skins" => {
            panel.library = false;
            panel.category = Category::Circles;
            hit(Id::new("bench-picker"))?;
        }
        "versions" => panel.open_versions(),
        // The list first, then the colour, then the workshop.
        "closed" | "folded" | "leave" => {
            let event = |pressed| Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Default::default(),
            };
            send(app, ctx, audio, vec![event(true), event(false)]);
        }
        "argon-library" => panel.library = true,
        _ => {}
    }
    Ok(())
}
