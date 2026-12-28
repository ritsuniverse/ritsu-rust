//! The results of a play that is made up: the screen is the same, and what
//! goes under the numbers changes them.
use super::modern::{FACE, Other, Pane, Play, State, body, scores};
use crate::{
    Client,
    footer::{self, Tile},
    song_select::modern::draw::SOFT,
    theme::backdrop,
};
use egui::{Align2, Color32, Id, Rect, Ui, pos2, vec2};
use ritsu_contracts::{
    Action, View, mods,
    profiles::badge,
    run::{Results, Run},
    simulation::{Change, Part, Simulation},
};
use ritsu_framework::ui::{
    Grid, Label, Panel, Region,
    colors::*,
    drawing,
    kit::{Button, Kind, Slider},
};
use ritsu_lang::tr;
use std::sync::Arc;

const MODS: [(u32, &str); 6] = [
    (mods::EZ, "EZ"),
    (mods::HD, "HD"),
    (mods::HR, "HR"),
    (mods::DT, "DT"),
    (mods::HT, "HT"),
    (mods::FL, "FL"),
];

impl<'a> Play<'a> {
    fn simulated(view: &'a View<'a>, client: &Client, sim: &'a Simulation) -> Self {
        let run = Run {
            player: client.player_name().into(),
            song: client.known_song().clone(),
            ..Default::default()
        };
        let against = match &sim.from {
            Some((stats, pp)) => Some(Other {
                score: stats.score,
                accuracy: stats.accuracy().into(),
                combo: stats.max_combo,
                misses: stats.misses,
                pp: *pp,
                ago: None,
            }),
            None => run.best().map(Other::of),
        };
        let accuracy = f64::from(view.stats.accuracy());
        let mods: Vec<String> = view.config.codes().into_iter().map(Into::into).collect();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        Self {
            grade: badge(accuracy, view.stats.misses, false, &mods),
            view,
            run: Arc::new(run),
            review: None,
            report: None,
            accuracy,
            timing: None,
            pp: sim.pp,
            mods,
            fresh: true,
            against,
            now: now.map_or(0, |d| d.as_secs()),
            sim: Some(sim),
        }
    }
}

impl Client {
    /// Says what the player asked for.
    pub fn simulation(
        &mut self,
        ctx: &egui::Context,
        view: &View<'_>,
        sim: &Simulation,
        listed: &mut bool,
    ) -> (Action, Option<Change>) {
        let mut action = Action::None;
        self.heading
            .update_cover(ctx, view.cover, view.library_revision);
        let play = Play::simulated(view, self, sim);
        let mut state = State::default();
        if *listed {
            state.pane = Pane::Scores;
        }
        crate::page(ctx, |ui| {
            let screen = ui.max_rect();
            let u = Grid::new(screen).unit;
            backdrop(ui.painter(), screen);
            self.heading.draw_cover(ui, screen, 0.);
            let veil = Color32::from_rgba_unmultiplied(11, 10, 18, 105);
            ui.painter().rect_filled(screen, 0., veil);
            // The one of a skin has no place for the values.
            match view.settings.results() {
                Results::Lazer => {
                    super::lazer::show(ui, screen, u, &play, &mut state, &mut action);
                }
                _ => body(ui, screen, u, &play, &mut state, &mut action),
            }
            if state.pane == Pane::Scores {
                let pane = screen.with_max_y(screen.bottom() - 9. * u);
                scores(ui, pane, u, &play, &mut state);
            } else {
                state.pane = Pane::None;
            }
            self.simulation_footer(ui, screen, u, &mut state);
        });
        crate::arrive(ctx, u8::MAX);
        *listed = state.pane == Pane::Scores;
        (action, state.change)
    }

    fn simulation_footer(&mut self, ui: &Ui, screen: Rect, u: f32, state: &mut State) {
        let ctx = ui.ctx();
        let id = Id::new("simulate-foot");
        footer::bar(ui, screen, u);
        let leave = ritsu_framework::ui::escape(ctx, id);
        if footer::back(ui, id.with("back"), footer::back_place(screen, u), u) || leave {
            if state.pane == Pane::None {
                state.change = Some(Change::Close);
            }
            state.pane = Pane::None;
        }
        let tiles = [
            ("simulate.reset", drawing::RETRY, LILAC),
            ("simulate.perfect", drawing::STAR, GOLD),
            ("results.scores", drawing::TROPHY, PINK),
        ];
        let count = tiles.len();
        for (i, (name, icon, color)) in tiles.into_iter().enumerate() {
            let tile = Tile::new(id.with(name), tr(name), icon, color);
            let open = i == 2 && state.pane == Pane::Scores;
            let area = footer::place(screen, u, i, count);
            if !(Tile { open, ..tile }).show(ui, area, u).0 {
                continue;
            }
            match i {
                0 => state.change = Some(Change::Reset),
                1 => state.change = Some(Change::Perfect),
                _ if open => state.pane = Pane::None,
                _ => state.pane = Pane::Scores,
            }
        }
    }
}

/// The values, where the timeline of a real play is.
pub(super) fn controls(ui: &Ui, band: Rect, u: f32, sim: &Simulation, state: &mut State) {
    let area = band.shrink2(vec2(4.4, 1.8) * u);
    Panel::new(FACE).paint(ui.painter(), Region::new(band));
    let usual = |part| match &sim.from {
        Some((stats, _)) => {
            let real = Simulation {
                stats: stats.clone(),
                ..Default::default()
            };
            real.get(part)
        }
        None => match part {
            Part::Accuracy => 100.,
            Part::Combo => sim.limits.combo.into(),
            _ => 0.,
        },
    };
    let mut parts = vec![
        (Part::Accuracy, tr("results.accuracy")),
        (Part::Combo, tr("select.max_combo")),
        (Part::N100, "100"),
        (Part::N50, "50"),
        (Part::Misses, tr("results.miss")),
    ];
    if sim.limits.ticks > 0 {
        parts.push((Part::Ticks, tr("simulate.ticks")));
    }
    if sim.limits.ends > 0 {
        parts.push((Part::Ends, tr("simulate.ends")));
    }
    let gap = 1. * u;
    // The mods keep the last line. The rest takes the fewest columns that fit.
    let room = area.height() - 5. * u;
    let most = ((area.width() + gap) / (38. * u)).floor().clamp(1., 4.) as usize;
    let rows = |across: usize| parts.len().div_ceil(across) as f32;
    let across = (2..most)
        .find(|&across| rows(across) * (5.4 * u + gap) <= room)
        .unwrap_or(most);
    let rows = rows(across);
    let high = (room / rows - gap).clamp(2.6 * u, 5.4 * u);
    // In between, the name and the line would touch.
    let high = if high < 5. * u {
        high.min(3.8 * u)
    } else {
        high
    };
    let wide = (area.width() + gap) / across as f32 - gap;
    for (i, (part, name)) in parts.into_iter().enumerate() {
        let place = vec2((i % across) as f32, (i / across) as f32);
        let cell = Rect::from_min_size(
            area.min + place * vec2(wide + gap, high + gap),
            vec2(wide, high),
        );
        let slider = if part == Part::Accuracy {
            Slider::new(name, 0., 100., 0.01).decimals(2).suffix("%")
        } else {
            Slider::new(name, 0., sim.most(part).max(1.), 1.)
        };
        let mut value = sim.get(part);
        let id = Id::new("simulate").with(part);
        if slider.usual(usual(part)).show(ui, id, cell, u, &mut value) {
            state.change = Some(Change::Set(part, value));
        }
    }
    let y = area.top() + rows * (high + gap) + 1.9 * u;
    let label = Label::new(1.6 * u, SOFT);
    let left = Align2::LEFT_CENTER;
    let end = label
        .at(
            ui.painter(),
            pos2(area.left(), y),
            left,
            tr("simulate.mods"),
        )
        .right();
    for (i, (bit, name)) in MODS.into_iter().enumerate() {
        let on = mods::selected(sim.config.mods, bit);
        let kind = if on { Kind::Primary } else { Kind::Normal };
        let from = pos2(end + (1.4 + i as f32 * 6.8) * u, y - 1.7 * u);
        let cell = Rect::from_min_size(from, vec2(6., 3.4) * u);
        let id = Id::new("simulate-mod").with(bit);
        if Button::new(name, kind).show(ui, id, cell, u).clicked {
            state.change = Some(Change::Mod(bit));
        }
    }
}
