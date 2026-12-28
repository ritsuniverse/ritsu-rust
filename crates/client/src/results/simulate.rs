//! The results of a play that is made up: the same screen, whose numbers can
//! be typed over.
use super::modern::{Other, Pane, Play, State, body, scores};
use crate::{
    Client,
    footer::{self, Tile},
    theme::backdrop,
};
use egui::{Align, Color32, Id, Rect, Ui, vec2};
use ritsu_contracts::{
    Action, View, mods,
    profiles::badge,
    run::{Results, Run},
    simulation::{Change, Part, Simulation},
};
use ritsu_framework::ui::{
    Grid, Panel,
    colors::*,
    drawing,
    kit::{Entry, Menu, Typed, tip},
    press,
};
use ritsu_lang::tr;
use std::sync::Arc;

const MODS: [u32; 6] = [mods::EZ, mods::HD, mods::HR, mods::DT, mods::HT, mods::FL];

impl<'a> Play<'a> {
    fn simulated(view: &'a View<'a>, client: &Client, sim: &'a Simulation) -> Self {
        let run = Run {
            player: client.player_name().into(),
            profile: client.player_list().0.into(),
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
            timing: sim.timing.clone().filter(|_| !sim.changed),
            pp: sim.pp,
            mods,
            fresh: true,
            against,
            now: now.map_or(0, |d| d.as_secs()),
            sim: Some(sim),
            asked: Default::default(),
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
            match view.settings.results() {
                Results::Lazer => {
                    super::lazer::show(ui, screen, u, &play, &mut state, &mut action);
                }
                Results::Modern => body(ui, screen, u, &play, &mut state, &mut action),
                Results::Stable => {
                    let skin = &mut self.game.skin;
                    super::stable::show(ui, screen, skin, &play, &mut state, &mut action);
                }
            }
            if state.pane == Pane::Scores {
                let pane = screen.with_max_y(screen.bottom() - 9. * u);
                scores(ui, pane, u, &play, &mut state);
            } else {
                state.pane = Pane::None;
            }
            state.change = state.change.or(play.asked.take());
            self.simulation_footer(ui, screen, u, &mut state);
        });
        crate::arrive(ctx, u8::MAX, crate::From::Near);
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

/// What a number of the screen would be without any change.
fn usual(sim: &Simulation, part: Part) -> f64 {
    let mut real = Simulation {
        limits: sim.limits,
        ..Default::default()
    };
    match &sim.from {
        Some((stats, _)) => real.stats = stats.clone(),
        None => real.perfect(),
    }
    if part == Part::Pp {
        return sim
            .from
            .as_ref()
            .map_or(sim.full, |from| from.1)
            .unwrap_or(0.);
    }
    real.get(part)
}

/// Lets the player type another value over a number of the results. `text` is
/// where it is painted, `size` its height in units.
pub(super) fn value(
    ui: &Ui,
    play: &Play<'_>,
    part: Part,
    (text, align): (Rect, Align),
    size: f32,
    u: f32,
) {
    let Some(sim) = play.sim else { return };
    let (decimals, suffix) = match part {
        Part::Accuracy => (2, "%"),
        Part::Combo => (0, "x"),
        _ => (0, ""),
    };
    // The screen says how many slider ends were hit, not missed.
    let ends = f64::from(sim.limits.ends);
    let turn = |value: f64| match part {
        Part::Ends => ends - value,
        _ => value,
    };
    let field = Typed {
        value: turn(sim.get(part)),
        usual: turn(usual(sim, part)),
        max: sim.most(part),
        decimals,
        suffix,
        size,
        align,
        tip: tr("simulate.edit"),
    };
    let id = Id::new("simulate").with(part);
    if let Some(value) = field.show(ui, id, text, u) {
        // These pp are those of one play, not of the nearest one.
        let back = part == Part::Pp && value == field.usual;
        let change = Change::Set(part, turn(value));
        play.asked
            .set(Some(if back { Change::Reset } else { change }));
    }
}

/// The mods of the results open the list of those that can be changed.
pub(super) fn choose_mods(ui: &Ui, play: &Play<'_>, area: Rect, u: f32) {
    let Some(sim) = play.sim else { return };
    let id = Id::new("simulate-mods");
    let shape = Panel::new(Color32::TRANSPARENT).rounded(0.5 * u);
    let area = area.expand2(vec2(0.6, 0.4) * u);
    let hit = press(ui, id, &shape, area);
    let p = ui.painter();
    p.rect_filled(area, 0.5 * u, TEXT.gamma_multiply(0.12 * hit.hover));
    let line = Rect::from_min_max(area.left_bottom() - vec2(0., 0.15 * u), area.right_bottom());
    p.rect_filled(line, 0., LILAC.gamma_multiply(0.45 + 0.55 * hit.hover));
    hit.ring(p, shape, area, u);
    tip(ui, &hit, u, tr("simulate.edit_mods"));
    let at = area.left_bottom() + vec2(0., 0.6 * u);
    if hit.clicked {
        Menu::open(ui.ctx(), id, at);
    }
    if hit.response.secondary_clicked() {
        play.asked.set(Some(Change::NoMods));
    }
    let names = MODS.map(|bit| {
        let known = mods::ALL.iter().find(|m| m.0 == bit);
        known.map_or(String::new(), |m| format!("{}  {}", m.1, m.2))
    });
    let entries: Vec<_> = MODS
        .iter()
        .zip(&names)
        .map(|(&bit, name)| {
            Entry::new(name, drawing::DOTS).checked(mods::selected(sim.config.mods, bit))
        })
        .collect();
    if let Some(row) = Menu::show(ui, id, u, &entries) {
        play.asked.set(Some(Change::Mod(MODS[row])));
        // There may be others to choose.
        Menu::open(ui.ctx(), id, at);
    }
}
