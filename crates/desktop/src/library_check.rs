//! Capture the Library, its collections and the catalogues, without a network.
use super::discover::Staged;
use super::screen_check::{click, mouse, point, press, send, Check, Stage};
use egui::{pos2, vec2, Event, Id, Key, Modifiers, PointerButton, Pos2, Rect};
use ritsu_contracts::{
    catalogue::{Chart, Media, Page, Set, Source, UNREACHABLE},
    collections::Edit,
    profiles::Ruleset,
    shelf::{Catalogue, Details, Rows, Spread},
};
use ritsu_framework::ui::spot;
use std::path::PathBuf;

const STAGES: [Stage; 23] = [
    ("installed", 5000),
    ("collection", 1200),
    ("several", 900),
    ("choose", 900),
    ("drag", 900),
    ("folder", 900),
    ("delete", 700),
    ("rename", 700),
    ("smart", 900),
    ("conditions", 900),
    ("conditions-add", 700),
    ("conditions-set", 700),
    ("compact", 900),
    ("cards", 1200),
    ("under", 1200),
    ("get", 2500),
    ("get-set", 900),
    ("get-filters", 900),
    ("get-into", 900),
    ("get-drag", 1200),
    ("get-list", 1200),
    ("get-down", 700),
    ("settings", 1200),
];

/// Where a control was with the last frame.
fn place(ctx: &egui::Context, id: impl std::hash::Hash + std::fmt::Debug) -> Result<Pos2, String> {
    let name = format!("{id:?} is not on the screen");
    let rect = ctx.read_response(Id::new(id)).ok_or(name)?;
    Ok(rect.interact_rect.center())
}
fn part(ctx: &egui::Context, name: &str) -> Result<Rect, String> {
    let found = spot::find(ctx, name);
    Ok(found.ok_or_else(|| format!("no {name}"))?.rect)
}
fn button(pos: Pos2, pressed: bool, modifiers: Modifiers) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers,
    }
}

/// What a catalogue could answer, from the beatmaps of the library.
pub(super) fn staged(app: &super::App, songs: &[usize]) -> Staged {
    let covers = songs.iter().filter_map(|&at| app.lib.covers[at].clone());
    Staged {
        covers: covers.collect(),
        page: Ok(page(app, songs)),
    }
}
fn page(app: &super::App, songs: &[usize]) -> Page {
    let mut sets = vec![];
    for id in 0..48_u64 {
        let map = &app.lib.maps[songs[id as usize % songs.len()]];
        let many = 1 + (id * 7 % 6) as usize;
        let charts = (0..many).map(|at| Chart {
            name: ["Easy", "Normal", "Hard", "Insane", "Extra", "Expert"][at].into(),
            stars: 1.6 + at as f64 * 1.15,
            mode: Ruleset::Osu,
        });
        sets.push(Set {
            id: 900_000 + id,
            title: map.title.clone(),
            artist: map.artist.clone(),
            // Two in three are not in the library.
            creator: match id % 3 {
                0 => map.creator.clone(),
                _ => format!("Mapper {id}"),
            },
            status: Some([1, 4, 3, 1][id as usize % 4]),
            charts: charts.collect(),
            seconds: 95 + 13 * id as u32,
            bpm: 160. + id as f64,
            media: Media {
                source: Source::Torii,
                id: 900_000 + id,
                local: false,
            },
        });
    }
    Page {
        source: Source::Torii,
        sets,
        next: None,
        total: Some(48),
    }
}

pub(super) fn run(root: PathBuf, out: PathBuf) -> Result<(), String> {
    let mut check = Check::new(root, out)?;
    check.app.init_profiles();
    let songs = check.songs.clone();
    check.app.discover.staged = Some(staged(&check.app, &songs));
    check.app.ui.reveal_map();
    check.app.selected = songs[1];
    let [mut collection, mut folder, mut smart] = [0; 3];
    check.run(&STAGES, move |stage, app, ctx, audio| {
        let escape = || press(Key::Escape, Modifiers::NONE);
        let u = part(ctx, "library.rows").map_or(10., |_| ctx.screen_rect().height() / 108.);
        // The middle of a line of the list, and of the tree.
        let line = |at: usize| {
            let rows = part(ctx, "library.rows")?;
            let left = rows.left() + 0.25 * rows.width();
            Ok::<_, String>(pos2(left, rows.top() + (2.9 + 5.7 * at as f32) * u))
        };
        match stage {
            "installed" => {
                super::settings::apply(&app.settings, &mut audio.lock().unwrap());
                let maps = app.lib.maps.len();
                let _ = app.collections.sync(&app.lib, app.browser_revision());
                let mut edit = |edit| {
                    let made = app
                        .collections
                        .edit(&app.lib, app.browser_revision(), edit)?;
                    Ok::<_, String>(made.unwrap_or_default())
                };
                let rows = |from: usize, many: usize| (from..(from + many).min(maps)).collect();
                let stream = edit(Edit::Create(None, "Stream practice".into()))?;
                let aim = edit(Edit::Create(None, "Aim".into()))?;
                let chill = edit(Edit::Create(None, "Chill".into()))?;
                let jumps = edit(Edit::Create(Some(aim), "Jumps".into()))?;
                let wide = edit(Edit::Create(Some(jumps), "Wide angles".into()))?;
                edit(Edit::Create(Some(aim), "Flow".into()))?;
                let short = edit(Edit::CreateSmart {
                    name: "Short ones".into(),
                    query: "length<90".into(),
                })?;
                for (id, from, many) in [
                    (aim, 0, 14),
                    (jumps, 14, 5),
                    (wide, 20, 4),
                    (stream, 6, 9),
                    (chill, 30, 6),
                ] {
                    edit(Edit::Put(id, rows(from, many)))?;
                }
                [collection, folder, smart] = [aim, jumps, short];
                app.ui.open_library();
            }
            "collection" => {
                let row = app.lib.maps.len().min(2) - 1;
                app.settings.library.grouped = false;
                app.ui.open_collection(collection, Some(row));
            }
            "several" => send(
                app,
                ctx,
                audio,
                press(Key::A, Modifiers::COMMAND | Modifiers::CTRL),
            ),
            "choose" => click(
                ctx,
                place(ctx, ("library-do", "collections"))?,
                PointerButton::Primary,
            ),
            "drag" => {
                send(app, ctx, audio, escape());
                let from = line(1)?;
                let tree = part(ctx, "library.tree")?;
                let to = pos2(tree.center().x, tree.top() + 32. * u);
                let step = |part: f32| Event::PointerMoved(from + (to - from) * part);
                let none = Modifiers::NONE;
                mouse(
                    ctx,
                    [
                        step(0.),
                        button(from, true, none),
                        step(0.3),
                        step(0.8),
                        step(1.),
                    ],
                );
            }
            "folder" => {
                send(app, ctx, audio, escape());
                let at = ctx.input(|i| i.pointer.latest_pos()).unwrap_or_default();
                mouse(ctx, [button(at, false, Modifiers::NONE)]);
                app.ui.open_collection(folder, None);
            }
            "delete" => click(ctx, place(ctx, "library-delete")?, PointerButton::Primary),
            "rename" => {
                send(app, ctx, audio, escape());
                send(app, ctx, audio, vec![]);
                send(app, ctx, audio, press(Key::F2, Modifiers::NONE));
            }
            "smart" => {
                send(app, ctx, audio, escape());
                app.ui.open_collection(smart, None);
            }
            "conditions" => {
                let query = "mod=HR acc>=97 misses<=4 | stars>=2 stars<=6 mapper!=nora".into();
                let revision = app.browser_revision();
                app.collections
                    .edit(&app.lib, revision, Edit::SetQuery(smart, query))?;
                let name = ritsu_lang::tr("lib.edit_rule");
                let edit = place(ctx, ("library-act", name))?;
                click(ctx, edit, PointerButton::Primary);
            }
            "conditions-add" => {
                let plus = place(ctx, ("library-rule-add", 1_usize))?;
                click(ctx, plus, PointerButton::Primary);
            }
            "conditions-set" => {
                send(app, ctx, audio, escape());
                send(app, ctx, audio, vec![]);
                let stars = place(ctx, ("library-rule", 1_usize, 0_usize))?;
                click(ctx, stars, PointerButton::Primary);
            }
            "compact" => {
                app.settings.library.rows = Rows::Compact;
                app.settings.library.grouped = true;
                app.ui.open_collection(collection, Some(1));
            }
            "cards" => {
                app.settings.library.rows = Rows::Cards;
                app.settings.library.spread = Spread::Range;
                app.ui.open_collection(collection, Some(1));
            }
            "under" => {
                app.settings.library = Default::default();
                app.settings.library.details = Details::Under;
                app.ui.open_collection(collection, Some(1));
            }
            "get" => {
                app.settings.library = Default::default();
                app.ui.open_catalogue();
            }
            "get-set" => {
                let card = part(ctx, "get.card")?;
                let at = card.center() + vec2(card.width() + u, 0.);
                click(ctx, at, PointerButton::Primary);
            }
            "get-filters" => click(ctx, place(ctx, "get-more")?, PointerButton::Primary),
            "get-into" => click(ctx, place(ctx, "get-into")?, PointerButton::Primary),
            "get-drag" => {
                send(app, ctx, audio, escape());
                let from = part(ctx, "get.card")?.center();
                let to = from + vec2(-20., 24.) * u;
                let step = |part: f32| Event::PointerMoved(from + (to - from) * part);
                let none = Modifiers::NONE;
                mouse(
                    ctx,
                    [step(0.), button(from, true, none), step(0.3), step(1.)],
                );
            }
            "get-list" => {
                send(app, ctx, audio, escape());
                let at = ctx.input(|i| i.pointer.latest_pos()).unwrap_or_default();
                mouse(ctx, [button(at, false, Modifiers::NONE)]);
                app.settings.library.catalogue = Catalogue::List;
            }
            "get-down" => {
                point(ctx, part(ctx, "library.rows")?.center());
                if let Some(staged) = &mut app.discover.staged {
                    staged.page = Err(UNREACHABLE.into());
                }
                app.ui.open_catalogue_search("freedom dive".into());
            }
            "settings" => {
                app.ui.open_library();
                app.ui.open_settings(&app.settings);
                app.ui.find_setting(&app.settings, "beatmap list");
            }
            _ => {}
        }
        Ok(())
    })
}
