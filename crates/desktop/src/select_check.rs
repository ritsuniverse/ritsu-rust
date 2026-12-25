//! Capture the normal offline menu path with read-only lazer media and a fresh profile.
use super::{lazer, settings, App};
use egui::{Event, Key, ViewportCommand};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn hover_input(ctx: &egui::Context, raw: &mut egui::RawInput) {
    raw.events.retain(|e| {
        !matches!(
            e,
            Event::PointerMoved(_) | Event::PointerButton { .. } | Event::PointerGone
        )
    });
    let target = ctx.data(|d| d.get_temp::<egui::Pos2>(egui::Id::new("capture-hover")));
    raw.events
        .push(target.map_or(Event::PointerGone, Event::PointerMoved));
    if let Some(pos) = target {
        let id = egui::Id::new("capture-click");
        if let Some(pressed) = ctx.data_mut(|d| d.remove_temp::<bool>(id)) {
            raw.events.push(Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            if pressed {
                ctx.data_mut(|d| d.insert_temp(id, false));
            }
        }
    }
}

pub(super) fn run(root: PathBuf, out: PathBuf) -> Result<(), String> {
    // Optional physical pixel size after <skin> <title> <difficulty>.
    let mut dimensions = std::env::args_os().skip(8);
    let pixels = match (dimensions.next(), dimensions.next()) {
        (None, None) => [1280, 720],
        (Some(w), Some(h)) => {
            let w = w
                .to_string_lossy()
                .parse::<usize>()
                .map_err(|_| "Invalid width")?;
            let h = h
                .to_string_lossy()
                .parse::<usize>()
                .map_err(|_| "Invalid height")?;
            if !(640..=8192).contains(&w) || !(480..=4320).contains(&h) {
                return Err("Invalid capture dimensions".into());
            }
            [w, h]
        }
        _ => return Err("Specify both width and height".into()),
    };
    let viewport = egui::vec2(pixels[0] as f32, pixels[1] as f32);
    let temp = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut app = App::new(temp.path().to_owned(), None)?;
    app.lib = lazer::load(temp.path().to_owned(), &root)?;
    lazer::skins::refresh(temp.path(), &root)?;
    app.link.root = Some(root.clone());
    app.link.revision += 1;
    // Prefer the difficulty in the reference recording when it is available.
    let title = std::env::args()
        .nth(6)
        .unwrap_or_else(|| "jump pack 3".into());
    let version = std::env::args()
        .nth(7)
        .unwrap_or_else(|| "A Match Into Water".into());
    let reference = app.lib.maps.iter().position(|m| {
        m.title.eq_ignore_ascii_case(&title) && m.version.eq_ignore_ascii_case(&version)
    });
    let candidates = reference.into_iter().chain(0..app.lib.maps.len());
    let mut fallback = None;
    for index in candidates {
        app.lib.select_cover(index)?;
        if (app.lib.covers[index].is_some() || fallback.is_none())
            && app.lib.select_linked(index).is_ok()
        {
            fallback = Some(index);
            if app.lib.covers[index].is_some() {
                break;
            }
        }
    }
    app.selected = fallback.ok_or("No readable lazer beatmaps")?;
    app.ui.home();

    let parent = out
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if parent
        .canonicalize()
        .map_err(|e| e.to_string())?
        .starts_with(root.canonicalize().map_err(|e| e.to_string())?)
    {
        return Err("Choose a capture folder outside the lazer installation".into());
    }
    std::fs::create_dir(&out).map_err(|e| e.to_string())?;
    let pause = std::env::args_os()
        .nth(4)
        .is_some_and(|s| s == "--pause-settings");
    let setup = std::env::args_os().nth(4).is_some_and(|s| s == "--setup");
    let hover = std::env::args_os().nth(4).is_some_and(|s| s == "--hover");
    let interfaces = hover
        || std::env::args_os()
            .nth(4)
            .is_some_and(|s| s == "--interfaces");
    if let Some(skin) = std::env::args_os().nth(5).filter(|s| s != "-").filter(|_| {
        interfaces
            || pause
            || std::env::args_os()
                .nth(4)
                .is_some_and(|s| s == "--settings")
    }) {
        let skin = lazer::skins::asked(temp.path(), skin.into());
        app.ui.set_skin(Some(&skin))?;
        app.skin_source = Some(skin);
    }
    app.list_skins();
    let settings_check = std::env::args_os()
        .nth(4)
        .is_some_and(|s| s == "--settings");
    let services = std::env::args_os()
        .nth(4)
        .is_some_and(|s| s == "--services");
    let competition = std::env::args_os()
        .nth(4)
        .is_some_and(|s| s == "--competition");
    let names: &[&str] = if competition {
        &[
            "menu.png",
            "play.png",
            "select.png",
            "mods-picker.png",
            "results.png",
            "detail.png",
            "ranked.png",
        ]
    } else if services {
        &[
            "menu.png",
            "play.png",
            "select.png",
            "queue.png",
            "collections.png",
            "catalogue.png",
            "profiles.png",
        ]
    } else if pause {
        &[
            "menu.png",
            "play.png",
            "select.png",
            "paused.png",
            "paused-input.png",
            "paused-back.png",
            "fall-start.png",
            "fall-mid.png",
            "failed.png",
            "failed-input.png",
            "failed-back.png",
        ]
    } else if setup {
        &[
            "menu.png",
            "play.png",
            "select.png",
            "library.png",
            "display.png",
            "beatmaps.png",
            "skins.png",
            "behaviour.png",
            "back.png",
        ]
    } else if hover {
        &[
            "menu.png",
            "play.png",
            "lazer.png",
            "stable.png",
            "mode.png",
            "mods.png",
            "random.png",
            "options.png",
            "back.png",
            "profile.png",
            "launch.png",
            "limit.png",
            "slide-start.png",
            "slide-middle.png",
            "slide-end.png",
            "more.png",
            "more-open.png",
            "more-fade.png",
            "more-closed.png",
            "mode-picker.png",
        ]
    } else if interfaces {
        &[
            "menu.png",
            "play.png",
            "lazer.png",
            "stable.png",
            "workshop.png",
            "copy.png",
            "individual.png",
            "restored.png",
        ]
    } else if settings_check {
        &[
            "menu.png",
            "play.png",
            "select.png",
            "input.png",
            "gameplay.png",
            "graphics.png",
            "audio.png",
            "appearance.png",
            "profiles.png",
            "debug.png",
            "menus.png",
            "library.png",
            "general.png",
            "back.png",
        ]
    } else {
        &["menu.png", "play.png", "select.png"]
    };
    let mut stage = 0;
    let mut waiting = false;
    let mut resize = true;
    let started = Instant::now();
    let mut since = started;
    let (tx, rx) = std::sync::mpsc::channel();

    ritsu_framework::run_shared_with_input(
        settings::options(&app.settings),
        move |ctx, _| {
            let close = |result| {
                let _ = tx.send(result);
                ctx.send_viewport_cmd(ViewportCommand::Close);
            };
            if started.elapsed().as_secs() > 45 || ctx.input(|i| i.key_pressed(Key::Escape)) {
                return close(Err("Song Select check interrupted or timed out".into()));
            }
            ctx.request_repaint();
            if resize {
                let size = viewport / ctx.pixels_per_point();
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
                resize = false;
            }
            let captured = ctx.input_mut(|input| {
                let shot = input.events.iter().find_map(|e| match e {
                    Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                });
                input.events.clear();
                // The player's own mouse must not change the captures.
                if !hover {
                    input.pointer = Default::default();
                }
                shot
            });
            if let Some(image) = captured.filter(|_| waiting) {
                if image.size != pixels {
                    resize = true;
                    waiting = false;
                    since = Instant::now();
                    return;
                }
                let bytes: Vec<_> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                if let Err(e) = image::save_buffer(
                    out.join(names[stage]),
                    &bytes,
                    image.width() as u32,
                    image.height() as u32,
                    image::ColorType::Rgba8,
                ) {
                    return close(Err(e.to_string()));
                }
                stage += 1;
                if stage == names.len() {
                    return close(Ok(()));
                }
                since = Instant::now();
                waiting = false;
                if competition && stage >= 3 {
                    use ritsu_contracts::{
                        mods,
                        profiles::{Book, Play},
                        Stats,
                    };
                    match stage {
                        3 => {
                            app.config.mods = mods::HD | mods::DT;
                            app.config.toggle("AP");
                            ctx.input_mut(|input| {
                                input.events.push(Event::Key {
                                    key: Key::F1,
                                    physical_key: None,
                                    pressed: true,
                                    repeat: false,
                                    modifiers: egui::Modifiers::NONE,
                                })
                            });
                        }
                        4 => {
                            app.config.toggle("AP");
                            app.ui = Default::default();
                            app.lib.dir = temp.path().join("local-001");
                            app.screen = super::Screen::Results;
                            app.game.stats = Stats {
                                score: 860000,
                                max_combo: 134,
                                n300: 131,
                                n100: 3,
                                tick_hits: 17,
                                tail_hits: 12,
                                ..Default::default()
                            };
                            app.game.result_timing = (0..134)
                                .map(|i| (i as f64 * 500., ((i * 11) % 31) as f64 - 14.))
                                .collect();
                            app.ui.set_profile_book(Book {
                                plays: vec![Play {
                                    map: app.lib.ids[app.selected].clone(),
                                    title: app.lib.maps[app.selected].title.clone(),
                                    score: 860000,
                                    mods: app.config.mods,
                                    combo: 134,
                                    accuracy: app.game.stats.accuracy() as f64,
                                    stats: Some(app.game.stats.clone()),
                                    timing: ritsu_contracts::profiles::Timing::from_hits(
                                        &app.game.result_timing,
                                        mods::rate(app.config.mods),
                                    ),
                                    pp: Some(42.),
                                    unix_seconds: 1798000000,
                                    ..Default::default()
                                }],
                                ..Default::default()
                            });
                        }
                        5 => {
                            app.screen = super::Screen::Select;
                            app.ui.score_details(0);
                        }
                        6 => {
                            app.ui.close_score_details();
                            app.ui.open_ranked();
                        }
                        _ => unreachable!(),
                    }
                } else if services && stage >= 3 {
                    // Independent panels on a temporary profile. Never issue a remote request.
                    app.ui = Default::default();
                    match stage {
                        3 => {
                            app.sync_queue();
                            let indices = (0..app.lib.maps.len().min(12)).collect();
                            if let Err(e) = app.queue_command(
                                super::QueueAction::AddMany(indices),
                                &mut super::Audio::default(),
                            ) {
                                return close(Err(e));
                            }
                            ctx.input_mut(|input| {
                                input.events.push(Event::Key {
                                    key: Key::Tab,
                                    physical_key: None,
                                    pressed: true,
                                    repeat: false,
                                    modifiers: egui::Modifiers::NONE,
                                })
                            });
                        }
                        4 => app.ui.open_collections(),
                        5 => app.ui.open_catalogue(),
                        6 => {
                            app.init_profiles();
                            app.ui.open_settings(&app.settings);
                            app.ui.select_settings_category("Local profiles");
                        }
                        _ => unreachable!(),
                    }
                } else if pause && stage >= 3 {
                    match stage {
                        3 => {
                            let chart = match app.lib.load_chart(app.selected) {
                                Ok(chart) => chart,
                                Err(e) => return close(Err(e)),
                            };
                            app.game = super::Game::prepared(&chart);
                            app.game.input.ms = chart.objects.first().map_or(0., |o| o.start);
                            app.chart = Some(chart.into());
                            app.screen = super::Screen::Paused;
                        }
                        4 | 9 => {
                            app.ui.open_settings(&app.settings);
                            if !app.ui.select_settings_category("Input") {
                                return close(Err("Missing Input settings".into()));
                            }
                        }
                        6 => {
                            app.game.health.failed = true;
                            app.failure = Some(Instant::now());
                        }
                        7 => {}
                        8 => app.failure = None,
                        _ => ctx.input_mut(|input| {
                            input.events.push(Event::Key {
                                key: Key::Escape,
                                physical_key: None,
                                pressed: true,
                                repeat: false,
                                modifiers: egui::Modifiers::NONE,
                            })
                        }),
                    }
                } else if setup && stage >= 3 {
                    if stage == 3 {
                        app.ui.first_run_setup(&app.settings);
                    } else {
                        ctx.input_mut(|input| {
                            input.events.push(Event::Key {
                                key: if stage == names.len() - 1 {
                                    Key::Escape
                                } else {
                                    Key::Enter
                                },
                                physical_key: None,
                                pressed: true,
                                repeat: false,
                                modifiers: egui::Modifiers::NONE,
                            })
                        });
                    }
                } else if hover && stage >= 16 {
                    if ctx.screen_rect().aspect_ratio() >= 1.14 {
                        match stage {
                            16 => ctx
                                .data_mut(|d| d.insert_temp(egui::Id::new("capture-click"), true)),
                            19 => {
                                let r = ctx.screen_rect();
                                let unit = (r.width() / 1366.).min(r.height() / 768.);
                                ctx.data_mut(|d| {
                                    d.insert_temp(
                                        egui::Id::new("capture-hover"),
                                        r.center_bottom() + egui::vec2(290. - 683., -70.) * unit,
                                    );
                                    d.insert_temp(egui::Id::new("capture-click"), true);
                                });
                            }
                            17 => {
                                if !ctx.memory(|m| m.any_popup_open()) {
                                    return close(Err("More didn’t open".into()));
                                }
                                ctx.memory_mut(|m| m.close_popup());
                            }
                            _ => {}
                        }
                    }
                } else if hover && stage >= 4 {
                    let (x, y) = [
                        (290., 70.),
                        (353., 45.),
                        (431., 45.),
                        (510., 45.),
                        (120., 40.),
                        (740., 55.),
                        (1250., 118.),
                        (1070., 37.),
                        (1070., 360.),
                        (1070., 360.),
                        (1070., 360.),
                        (1120., 728.),
                    ][stage - 4];
                    let r = ctx.screen_rect();
                    let unit = (r.width() / 1366.).min(r.height() / 768.);
                    let pos = match stage {
                        12..=14 => r.center() + egui::vec2(x - 683., 30.) * unit,
                        15 => r.center_top() + egui::vec2(x - 683., 40.) * unit,
                        _ => r.center_bottom() + egui::vec2(x - 683., -y) * unit,
                    };
                    ctx.data_mut(|d| d.insert_temp(egui::Id::new("capture-hover"), pos));
                } else if interfaces && stage > 2 {
                    use ritsu_contracts::interface::{Placement, Slot};
                    match stage {
                        3 => {
                            if !app.settings.interface.select("Stable") {
                                return close(Err("Missing Stable".into()));
                            }
                        }
                        4 => {
                            let sets = &mut app.settings.interface;
                            if !(sets.create("Capture")
                                && sets.set_placement(
                                    Slot::Ranking,
                                    Placement {
                                        visible: false,
                                        ..Default::default()
                                    },
                                )
                                && sets.set_placement(
                                    Slot::Info,
                                    Placement {
                                        offset: [16., 32.],
                                        scale: 0.9,
                                        visible: true,
                                    },
                                ))
                            {
                                return close(Err("Failed to edit copy".into()));
                            }
                            app.ui.open_settings(&app.settings);
                            if !app.ui.select_settings_category("Appearance") {
                                return close(Err("Missing workshop".into()));
                            }
                        }
                        5 => ctx.input_mut(|input| {
                            input.events.push(Event::Key {
                                key: Key::Escape,
                                physical_key: None,
                                pressed: true,
                                repeat: false,
                                modifiers: egui::Modifiers::NONE,
                            })
                        }),
                        6 => {
                            app.settings.interface.select("Stable");
                            app.ui.set_difficulty_grouping(true);
                        }
                        7 => {
                            app.ui.set_difficulty_grouping(false);
                            if !app.settings.interface.select("Lazer") {
                                return close(Err("Missing Lazer".into()));
                            }
                        }
                        _ => unreachable!(),
                    }
                } else if stage > 2 {
                    if stage == names.len() - 1 {
                        ctx.input_mut(|input| {
                            input.events.push(Event::Key {
                                key: Key::Escape,
                                physical_key: None,
                                pressed: true,
                                repeat: false,
                                modifiers: egui::Modifiers::NONE,
                            })
                        });
                    } else {
                        if stage == 3 {
                            app.ui.open_settings(&app.settings);
                        }
                        let label = [
                            "Input",
                            "Gameplay",
                            "Graphics",
                            "Audio",
                            "Appearance",
                            "Local profiles",
                            "Debug",
                            "Menus",
                            "Library",
                            "General",
                        ][stage - 3];
                        // The list of skins, open.
                        if label == "Appearance" {
                            let list = egui::Id::new(("settings-dropdown", "Current skin"));
                            ctx.memory_mut(|m| m.open_popup(list.with("popup")));
                        } else {
                            ctx.memory_mut(|m| m.close_popup());
                        }
                        if !app.ui.select_settings_category(label) {
                            return close(Err(format!("Missing {label}")));
                        }
                    }
                } else {
                    // P brings the buttons out, the next P goes to song selection.
                    ctx.input_mut(|input| {
                        input.events.push(Event::Key {
                            key: Key::P,
                            physical_key: None,
                            pressed: true,
                            repeat: false,
                            modifiers: egui::Modifiers::NONE,
                        })
                    });
                }
            }
            if stage == 2
                && app.ratings.tick_config(
                    &mut app.lib,
                    app.link.revision,
                    &app.config,
                    app.selected,
                )
            {
                app.filter_revision += 1;
            }
            let cmd = app.draw(ctx);
            if interfaces
                && stage >= 3
                && (!matches!(cmd, super::Action::None)
                    || app.selected != fallback.unwrap()
                    || app.ui.settings_open() != (!hover && stage == 4)
                    || !app.ui.preview_enabled()
                    || ((stage != 4 || hover) && !app.ui.in_selection()))
            {
                return close(Err(format!(
                    "Interface switch changed map, preview or navigation at stage {stage}"
                )));
            }
            if pause
                && stage >= 3
                && (!matches!(cmd, super::Action::None)
                    || app.screen != super::Screen::Paused
                    || app.ui.settings_open() != matches!(stage, 4 | 9)
                    || app.game.health.failed != (stage >= 6))
            {
                return close(Err(format!(
                    "Pause settings changed the session at stage {stage}"
                )));
            }
            if !interfaces
                && !services
                && !competition
                && !pause
                && stage >= 3
                && (!matches!(cmd, super::Action::None)
                    || app.selected != fallback.unwrap()
                    || app.ui.settings_open() != (stage < names.len() - 1)
                    || (stage == names.len() - 1 && !app.ui.in_selection()))
            {
                return close(Err(format!(
                    "Settings leaked input or navigation at stage {stage}"
                )));
            }
            let ready = stage != 2
                || (app.lib.maps[app.selected].difficulty.is_some()
                    && (app.ratings.settled() || since.elapsed() >= Duration::from_secs(12)));
            if !waiting
                && ready
                && since.elapsed()
                    >= Duration::from_millis(if stage == 2 {
                        3800
                    } else if pause && stage == 6 {
                        160
                    } else if pause && stage == 7 {
                        380
                    } else if hover && stage >= 4 {
                        match stage {
                            12 | 17 => 40,
                            13 => 120,
                            14 => 1300,
                            _ => 400,
                        }
                    } else {
                        900
                    })
                && (ctx.screen_rect().size() * ctx.pixels_per_point()).round() == viewport
            {
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(Default::default()));
                waiting = true;
            }
        },
        hover.then_some(hover_input),
    )?;
    rx.try_recv().map_err(|_| "Missing Song Select result")?
}
