//! Results of a play of osu!. V2ResultsPanel, V2ResultsFooter and
//! ScoreProgressionGraph, adapted from osu! / Ritsu.
//! Copyright (c) ppy Pty Ltd <contact@ppy.sh>. MIT licence.
use super::{
    analysis, ring,
    simulate::{self, choose_mods},
    timeline,
};
use crate::{
    Client,
    arrange::{Stage, Stand},
    chips::Chips,
    footer::{self, Tile},
    gameplay::extras::{UP, signed},
    map_panel::pill,
    shortcuts::Command as Cmd,
    song_select::modern::{
        draw::{SOFT, leaning, line, white},
        ranking::{Entry, PITCH, ROW},
        stats::{percent, thousands, time},
    },
    theme::backdrop,
};
use egui::{Align, Align2, Color32, Id, Painter, Pos2, Rect, Sense, Ui, pos2, vec2};
use ritsu_contracts::{
    Action, MapInfo, ResultReport, View,
    interface::Slot,
    profiles::{Timing, badge},
    run::{Kind, Results, Review, Run, Under},
    simulation::{Change, Part, Simulation},
    song_select::{Score, ScoreSort},
};
use ritsu_framework::ui::spot::{self, Form};
use ritsu_framework::ui::{
    Grid, Label, Panel, Region,
    colors::*,
    drawing,
    kit::{self, Button, Choice, Scroll},
    motion, press,
};
use ritsu_lang::{count, fill, tr};
use std::{cell::Cell, sync::Arc};

pub(super) const LOW: Color32 = Color32::from_rgb(255, 125, 140);
/// 300, 100, 50 and miss.
pub(super) const JUDGED: [Color32; 4] = [
    Color32::from_rgb(110, 231, 200),
    Color32::from_rgb(163, 217, 64),
    Color32::from_rgb(106, 160, 250),
    Color32::from_rgb(255, 92, 112),
];
pub(super) fn judged(grade: u32) -> Color32 {
    JUDGED[match grade {
        300 => 0,
        100 => 1,
        50 => 2,
        _ => 3,
    }]
}
/// Where a value starts, from the left.
fn column(i: usize) -> f32 {
    4.4 + 19.6 * i as f32
}
pub(super) const FACE: Color32 = Color32::from_rgba_premultiplied(27, 25, 36, 244);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Pane {
    #[default]
    None,
    Analysis,
    Scores,
}

/// What the player opened on this screen.
#[derive(Default)]
pub(crate) struct State {
    pub(super) pane: Pane,
    /// Mistake seen from close.
    pub(super) pick: usize,
    /// Only the mistakes with this cause.
    pub(super) only: Option<Kind>,
    pub(super) percent: bool,
    /// Asked for on the screen of the calculator.
    pub(super) change: Option<Change>,
}
impl State {
    /// The one its guide is about.
    pub(crate) fn guide_place(&self) -> Option<crate::guide::Place> {
        match self.pane {
            Pane::None => Some(crate::guide::Place::Results),
            Pane::Analysis => Some(crate::guide::Place::Analysis),
            Pane::Scores => None,
        }
    }
}

/// What the play is compared with.
#[derive(Clone, Debug)]
pub(super) struct Other {
    pub score: u64,
    pub accuracy: f64,
    pub combo: u32,
    pub misses: u32,
    pub pp: Option<f64>,
    pub ago: Option<u64>,
}
impl Other {
    pub fn of(s: &Score) -> Self {
        Self {
            score: s.points,
            accuracy: s.accuracy,
            combo: s.combo,
            misses: s.misses,
            pp: s.pp,
            ago: Some(s.unix_seconds),
        }
    }
}

pub(super) struct Play<'a> {
    pub view: &'a View<'a>,
    pub run: Arc<Run>,
    pub review: Option<Arc<Review>>,
    pub report: Option<ResultReport>,
    pub grade: &'static str,
    pub accuracy: f64,
    pub timing: Option<Timing>,
    /// Real pp of the play, with the cost of its pauses.
    pub pp: Option<f64>,
    pub mods: Vec<String>,
    /// Finished just now, or its own replay.
    pub fresh: bool,
    pub(super) against: Option<Other>,
    pub now: u64,
    /// It was not played.
    pub sim: Option<&'a Simulation>,
    /// What the player typed over a number.
    pub asked: Cell<Option<Change>>,
}

impl<'a> Play<'a> {
    fn new(view: &'a View<'a>, client: &Client) -> Self {
        let run = client.run.clone();
        let fresh = !view.replay || run.again;
        let failed = view.failed;
        let report = client.scores.report.filter(|_| fresh && !failed);
        let accuracy = f64::from(view.stats.accuracy());
        let mods: Vec<String> = view.config.codes().into_iter().map(Into::into).collect();
        let against = if !fresh || failed {
            None
        } else if view.settings.play.last_attempt {
            // One that was stopped has nothing to compare.
            let finished = run.past.iter().rev().find(|p| p.at >= 1.);
            finished.map(|p| Other {
                score: p.score,
                accuracy: p.accuracy,
                combo: p.combo,
                misses: p.misses,
                pp: p.pp,
                ago: None,
            })
        } else {
            run.best().map(Other::of)
        };
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        Self {
            pp: match report {
                Some(report) => report.pp.map(|pp| pp * view.settings.play.kept(run.pauses)),
                None if fresh || failed => None,
                None => client.watched_pp(view),
            },
            timing: Timing::from_hits(view.timing, view.config.rate()),
            grade: badge(accuracy, view.stats.misses, failed, &mods),
            review: client.review.clone(),
            now: now.map_or(0, |d| d.as_secs()),
            view,
            run,
            report,
            accuracy,
            mods,
            fresh,
            against,
            sim: None,
            asked: Cell::default(),
        }
    }
    /// The score of a play that did not happen is worked out.
    pub(super) fn total_name(&self) -> &'static str {
        match self.sim {
            Some(sim) if sim.changed => tr("simulate.score"),
            _ => tr("results.total"),
        }
    }
    pub(super) fn accuracy_gap(&self) -> Option<f64> {
        let gap = self.accuracy - self.against.as_ref()?.accuracy;
        (gap.abs() >= 0.005).then_some(gap)
    }
    pub(super) fn map(&self) -> Option<&'a MapInfo> {
        self.view.maps.get(self.view.selected)
    }
    pub(super) fn length(&self) -> f64 {
        self.map().map_or(0., |m| m.duration_ms).max(1.)
    }
    /// From a moment of the beatmap to what the clock of the player said.
    pub(super) fn clock(&self, ms: f64) -> String {
        time(ms / self.view.config.rate())
    }
    pub(super) fn when(&self) -> &'static str {
        if self.sim.is_some() {
            tr("simulate.title")
        } else if self.fresh {
            tr("results.now")
        } else {
            tr("results.replay")
        }
    }
    pub(super) fn stars(&self) -> Option<f64> {
        if let Some(sim) = self.sim {
            return Some(sim.stars);
        }
        let insight = self.run.song.insight.as_deref();
        let now = insight.map(|i| i.now).or(self.map()?.difficulty);
        now.map(|d| d.stars)
    }
    pub(super) fn best(&self) -> bool {
        let best = self.run.best().map_or(0, |s| s.points);
        self.fresh && !self.view.failed && self.report.is_some() && self.view.stats.score > best
    }
    /// Every score of the difficulty with this one, and its place.
    pub(super) fn listed(&self) -> (Vec<Score>, usize) {
        let mut scores = self.run.song.scores.to_vec();
        scores.sort_by_key(|s| std::cmp::Reverse(s.points));
        if self.sim.is_some() {
            return (scores, usize::MAX);
        }
        if !self.fresh || self.report.is_none() {
            let score = self.view.stats.score;
            let here = scores.iter().position(|s| s.points == score);
            return (scores, here.unwrap_or(usize::MAX));
        }
        let stats = self.view.stats;
        let here = scores.partition_point(|s| s.points >= stats.score);
        scores.insert(
            here,
            Score {
                player: self.run.player.clone(),
                profile: self.run.profile.clone(),
                own: true,
                points: stats.score,
                accuracy: self.accuracy,
                combo: stats.max_combo,
                misses: stats.misses,
                pp: self.pp,
                grade: self.grade,
                unix_seconds: self.now,
                mods: self.mods.clone(),
                rate: None,
                index: None,
                replay: None,
            },
        );
        (scores, here)
    }
}

/// A change that is good or not, and its text. Nothing when there is none.
pub(super) fn change(gap: f64, text: String, less: bool) -> (String, Color32) {
    let sign = if gap < 0. { '−' } else { '+' };
    let good = (gap > 0.) != less;
    (format!("{sign}{text}"), if good { UP } else { LOW })
}

impl Client {
    /// Of a play that is looked at again: the ones of the profile, or worked
    /// out from its replay.
    fn watched_pp(&self, view: &View<'_>) -> Option<f64> {
        let s = view.stats;
        let known = self.settings.host.local.book.plays.iter().rev().find(|p| {
            p.score == s.score
                && p.combo == s.max_combo
                && p.misses == s.misses
                && p.stats.as_ref().is_none_or(|own| own.n100 == s.n100)
        });
        known.and_then(|p| p.pp).or_else(|| {
            let shares = &self.review.as_ref()?.shares;
            (!shares.is_empty()).then(|| shares.iter().map(|s| s.got).sum())
        })
    }

    pub(crate) fn results_screen(
        &mut self,
        ctx: &egui::Context,
        view: &View<'_>,
        action: &mut Action,
    ) {
        let play = Play::new(view, self);
        let mut state = std::mem::take(&mut self.results);
        crate::page(ctx, |ui| {
            let screen = ui.max_rect();
            let u = Grid::new(screen).unit;
            backdrop(ui.painter(), screen);
            self.heading.draw_cover(ui, screen, 0.);
            let veil = Color32::from_rgba_unmultiplied(11, 10, 18, 105);
            ui.painter().rect_filled(screen, 0., veil);
            let over = state.pane == Pane::Analysis;
            if !over {
                match view.settings.results() {
                    Results::Modern => body(ui, screen, u, &play, &mut state, action),
                    Results::Lazer => super::lazer::show(ui, screen, u, &play, &mut state, action),
                    Results::Stable => {
                        let skin = &mut self.game.skin;
                        super::stable::show(ui, screen, skin, &play, &mut state, action);
                    }
                }
            }
            let pane = screen.with_max_y(screen.bottom() - 9. * u);
            match state.pane {
                Pane::Analysis => analysis::show(ui, pane, u, &play, &mut state, action),
                Pane::Scores => scores(ui, pane, u, &play, &mut state),
                Pane::None => {}
            }
            self.results_footer(ui, screen, u, &play, &mut state, action);
            if let Some(error) = view.error {
                let label = Label::new(1.5 * u, LOW);
                let strip = pane.with_min_y(pane.bottom() - 2.8 * u);
                ui.painter().rect_filled(strip, 0., BACKGROUND);
                let cell = Region::new(strip).pad_xy(2. * u, 0.);
                label.paint(ui.painter(), cell, Align2::CENTER_CENTER, error);
            }
        });
        self.results = state;
    }

    fn results_footer(
        &mut self,
        ui: &Ui,
        screen: Rect,
        u: f32,
        play: &Play<'_>,
        state: &mut State,
        action: &mut Action,
    ) {
        let ctx = ui.ctx();
        let view = play.view;
        let id = Id::new("results-foot");
        let rgb = Color32::from_rgb;
        footer::bar(ui, screen, u);
        // Escape closes a panel first.
        let open = state.pane != Pane::None;
        let leave = ritsu_framework::ui::escape(ctx, id);
        if footer::back(ui, id.with("back"), footer::back_place(screen, u), u) || leave {
            if open {
                state.pane = Pane::None;
                state.only = None;
            } else {
                *action = Action::Back;
            }
        }
        #[derive(Clone, Copy, PartialEq)]
        enum Do {
            Next,
            Retry,
            Watch,
            Analysis,
            Scores,
            Simulate,
            Save,
            Library,
        }
        let queue = play.run.queue.as_ref().filter(|(left, _)| *left > 0);
        let queue = queue.filter(|_| view.settings.play.next_up && play.fresh);
        let next = queue.map(|(_, name)| fill("results.next_tip", &[("name", name)]));
        let retry = Cmd::Retry.active(ctx).label();
        let mut tiles = vec![];
        if let Some(next) = &next {
            let tile = Tile::new(id.with("next"), tr("results.next"), drawing::NEXT, PINK);
            let tile = Tile {
                hint: next,
                key: "N",
                ..tile
            };
            tiles.push((Do::Next, tile));
        }
        let mut add = |what, name: &'static str, icon, color, key| {
            let tile = Tile::new(id.with(name), tr(name), icon, color);
            tiles.push((what, Tile { key, ..tile }));
        };
        if view.can_replay {
            add(Do::Watch, "results.watch", drawing::EYE, GOLD, "F1");
        }
        add(
            Do::Analysis,
            "results.analysis",
            drawing::CHART,
            rgb(102, 204, 255),
            "A",
        );
        add(Do::Scores, "results.scores", drawing::TROPHY, LILAC, "S");
        if !view.failed {
            add(
                Do::Simulate,
                "results.simulate",
                drawing::CALCULATOR,
                PINK,
                "",
            );
        }
        if view.can_replay {
            add(Do::Save, "results.save", drawing::DOWNLOAD, BLUE, "F2");
        }
        add(
            Do::Library,
            "results.library",
            drawing::FOLDER,
            rgb(255, 153, 102),
            "",
        );
        let count = tiles.len();
        let tile = Tile::new(
            id.with("results.retry"),
            tr("results.retry"),
            drawing::RETRY,
            PINK,
        );
        tiles.push((
            Do::Retry,
            Tile {
                strong: true,
                key: &retry,
                ..tile
            },
        ));
        let pressed = |key| ctx.input(|i| i.modifiers.is_none() && i.key_pressed(key));
        let free = ui.is_enabled() && !ctx.wants_keyboard_input();
        for (i, (what, mut tile)) in tiles.into_iter().enumerate() {
            tile.open = match what {
                Do::Analysis => state.pane == Pane::Analysis,
                Do::Scores => state.pane == Pane::Scores,
                _ => false,
            };
            let key = match what {
                Do::Next => pressed(egui::Key::N),
                Do::Watch => pressed(egui::Key::F1),
                Do::Analysis => pressed(egui::Key::A) || pressed(egui::Key::D),
                Do::Scores => pressed(egui::Key::S),
                Do::Save => pressed(egui::Key::F2),
                Do::Retry => Cmd::Retry.pressed(ctx),
                Do::Simulate | Do::Library => false,
            };
            let area = if what == Do::Retry {
                Rect::from_min_size(
                    screen.right_bottom() - vec2(20., 8.4) * u,
                    vec2(18., 8.4) * u,
                )
            } else {
                // Keep the logo corner free even when the queue adds a seventh action.
                let first = footer::place(screen, u, 0, 6);
                let pitch = (first.width() + 0.8 * u)
                    .min((screen.right() - 24. * u - first.left()) / count as f32);
                Rect::from_min_size(
                    first.min + vec2(i as f32 * pitch, 0.),
                    vec2(pitch - 0.8 * u, first.height()),
                )
            };
            let name = match what {
                Do::Retry => "results.retry",
                Do::Watch => "results.watch",
                _ => "",
            };
            if !name.is_empty() {
                spot::mark(
                    ctx,
                    name,
                    crate::song_select::modern::draw::slanted(area),
                    Form::Leaning,
                );
            }
            if !tile.show(ui, area, u).0 && !(free && key) {
                continue;
            }
            let mut toggle = |pane| {
                state.pane = if state.pane == pane { Pane::None } else { pane };
                state.only = None;
            };
            match what {
                // Leaving the results of a queued beatmap starts the next one.
                Do::Next => *action = Action::Back,
                Do::Retry => *action = Action::Retry,
                Do::Watch => *action = Action::Replay,
                Do::Analysis => toggle(Pane::Analysis),
                Do::Scores => toggle(Pane::Scores),
                Do::Simulate => *action = Action::Simulate,
                Do::Save => *action = Action::ExportReplay(None),
                Do::Library => self.result_collections.open = true,
            }
        }
    }
}

pub(super) fn body(
    ui: &mut Ui,
    screen: Rect,
    u: f32,
    play: &Play<'_>,
    state: &mut State,
    action: &mut Action,
) {
    let id = Id::new("results");
    let ctx = &ui.ctx().clone();
    let come = motion::come(ctx, id.with("come"), 0, 0., 0.3, 0.6);
    let (come, left) = (come.shown, come.left);
    let at = |x: f32, y: f32| screen.min + vec2(x, y) * u;
    // The panel comes from the left.
    let sets = &play.view.settings.interface;
    let stage = Stage { ctx, screen, sets };
    let slide = left * -21. * u;
    let face = Rect::from_min_max(at(-18., 2.7), at(87.3, 63.8)).translate(vec2(slide, 0.));
    Panel::new(FACE)
        .rounded(1.6 * u)
        .slanted()
        .paint(ui.painter(), Region::new(leaning(face)));
    let pen = egui::Stroke::new((0.1 * u).max(1.), white(28).gamma_multiply(come));
    let rule = at(4.4, 0.).x + slide..=at(88.3, 0.).x + slide;
    ui.painter().hline(rule, at(0., 16.8).y, pen);
    let origin = screen.min + vec2(slide, 0.);
    let wide = screen.width() / u;
    let center = at(0.5 * (wide + 94.8), 30.6);
    let ring = Rect::from_center_size(center, egui::Vec2::splat(2. * ring::RADIUS * u));
    let band = Rect::from_min_max(at(0., 65.7), pos2(screen.right(), screen.bottom() - 9. * u));
    let left = |x: f32, y: f32, to: f32, down: f32| Rect::from_min_max(at(x, y), at(to, down));
    // From the back to the front.
    let parts = [
        (Slot::ResultHeader, left(4.4, 5., 76., 15.4)),
        (Slot::ResultPlayer, left(78.4, 6.4, 93.5, 14.6)),
        (Slot::ResultScore, left(4.4, 23.6, 41., 34.4)),
        (Slot::ResultCompare, left(43.6, 24., 87., 34.)),
        (Slot::ResultPerformance, left(4.4, 41., 82., 48.6)),
        (Slot::ResultJudged, left(4.4, 55.2, 81., 61.6)),
        (Slot::ResultAccuracy, ring),
        (
            Slot::ResultPlace,
            Rect::from_center_size(center + vec2(0., 28.1 * u), vec2(30., 3.9) * u),
        ),
        (Slot::ResultTimeline, band),
    ];
    arranged(ui, stage, u, play, &parts, |ui, slot, stand| {
        let (u, origin) = (stand.u, stand.at(origin));
        let fades = !matches!(
            slot,
            Slot::ResultAccuracy | Slot::ResultPlace | Slot::ResultTimeline
        );
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(face));
        if fades {
            child.multiply_opacity(come);
        }
        match slot {
            Slot::ResultHeader => header(&child, origin, u, play, action),
            Slot::ResultPlayer => player(&child, origin, u, play),
            Slot::ResultScore => total(&child, origin, u, play),
            Slot::ResultCompare => {
                let from = origin + vec2(43.6, 25.9) * u;
                comparison(&child, from, origin.x + 87. * u, u, play, action);
            }
            Slot::ResultPerformance => numbers(&child, origin, u, play),
            Slot::ResultJudged => counts(&child, origin, u, play),
            Slot::ResultAccuracy => {
                if ring::show(&child, stand.rect.center(), u, 1., play, come) {
                    state.pane = Pane::Analysis;
                }
            }
            Slot::ResultPlace => {
                let at = (stand.rect.center(), Align2::CENTER_CENTER);
                standing(&child, at, u, play);
            }
            _ => {
                child.painter().rect_filled(stand.rect, 0., FACE);
                under(&mut child, stand.rect, u, play, state, action);
            }
        }
    });
    let score = Rect::from_min_max(at(3., 23.), at(87., 40.));
    spot::mark(ctx, "results.score", score, Form::Upright);
}

/// The parts of a layout that are shown, each where the player put it.
pub(super) fn arranged(
    ui: &mut Ui,
    stage: Stage<'_>,
    u: f32,
    play: &Play<'_>,
    parts: &[(Slot, Rect)],
    mut draw: impl FnMut(&mut Ui, Slot, Stand),
) {
    let usual: Vec<_> = parts.iter().map(|part| part.0).collect();
    let mut turn = 0;
    for slot in stage.sets.order(&usual) {
        let Some((_, base)) = parts.iter().find(|part| part.0 == slot) else {
            continue;
        };
        let shown = match slot {
            Slot::ResultTimeline => play.view.settings.play.under != Under::Nothing,
            Slot::ResultPlace => play.report.is_some(),
            _ => true,
        };
        if !shown {
            continue;
        }
        if let Some(stand) = stage.stand(slot, *base, u) {
            // One after the other, only with lively animations.
            let ctx = ui.ctx().clone();
            let id = Id::new(("result-come", slot));
            let late = 0.05 * turn as f32;
            turn += 1;
            if !motion::lively(&ctx) {
                stand.show(ui, |ui| draw(ui, slot, stand));
                continue;
            }
            let come = motion::come(&ctx, id, 0, late, 0.3, 0.5);
            let (layer, usual) = (ui.layer_id(), ui.opacity());
            let start = motion::mark(&ctx, layer);
            ui.multiply_opacity(come.shown);
            stand.show(ui, |ui| draw(ui, slot, stand));
            ui.set_opacity(usual);
            motion::place(&ctx, layer, start, come.slide(vec2(0., 5. * u)));
        }
    }
}

/// What goes under the numbers.
pub(super) fn under(
    ui: &mut Ui,
    band: Rect,
    u: f32,
    play: &Play<'_>,
    state: &mut State,
    action: &mut Action,
) {
    // Nothing was clicked in a simulation.
    if play.view.settings.play.under == Under::Timing && play.sim.is_none() {
        let area = band.shrink2(vec2(4.4, 2.4) * u);
        let label = Label::new(1.6 * u, LILAC);
        let top = area.left_top() + vec2(0., 0.8 * u);
        label.at(ui.painter(), top, Align2::LEFT_CENTER, tr("results.timing"));
        let low = (band.height() - 9. * u).min(26. * u);
        let bars = Rect::from_min_size(area.min + vec2(0., 3. * u), vec2(area.width(), low));
        timeline::bars(ui.painter(), bars, u, play);
        return;
    }
    let ctx = ui.ctx().clone();
    spot::mark(
        &ctx,
        "results.timeline",
        band.shrink(0.9 * u),
        Form::Upright,
    );
    timeline::show(ui, band, u, play, state, action);
}

/// Puts the beatmap among the favourites, or takes it back.
pub(super) fn heart(ui: &Ui, center: Pos2, u: f32, play: &Play<'_>, action: &mut Action) {
    let Some(map) = play.map() else { return };
    let p = ui.painter();
    let heart = Rect::from_center_size(center, vec2(3., 3.) * u);
    let shape = Panel::new(Color32::TRANSPARENT).rounded(1.5 * u);
    let hit = press(ui, Id::new("results-heart"), &shape, heart);
    let (icon, ink) = if map.favorite {
        (drawing::HEART, PINK)
    } else {
        (drawing::HEART_LINE, SOFT.lerp_to_gamma(PINK, hit.hover))
    };
    icon.paint(p, heart.center(), 2.2 * u, ink, 0.);
    hit.ring(p, shape, heart, u);
    let tip = if map.favorite {
        tr("results.unlike")
    } else {
        tr("results.like")
    };
    kit::tip(ui, &hit, u, tip);
    if hit.clicked {
        *action = Action::Favorite(play.view.selected);
    }
}

/// Title and difficulty.
fn header(ui: &Ui, origin: Pos2, u: f32, play: &Play<'_>, action: &mut Action) {
    let p = ui.painter();
    let at = |x: f32, y: f32| origin + vec2(x, y) * u;
    let limit = at(76., 0.).x;
    if let Some(map) = play.map() {
        let title = Label::new(3.6 * u, TEXT).bold();
        let right = line(p, at(4.4, 7.), limit - 4. * u, title, &map.title);
        heart(ui, pos2(right + 2.6 * u, at(0., 7.2).y), u, play, action);
        let artist = Label::new(2. * u, SOFT);
        line(p, at(4.4, 10.5), limit, artist, &map.artist);
        let stars = play.stars();
        let y = at(0., 13.6).y;
        let mut x = at(4.4, 0.).x;
        if let Some(stars) = stars {
            let fill = crate::carousel::star_color(stars);
            let ink = crate::presentation::lazer::star_ink(stars);
            x = pill(p, pos2(x, y), u, &format!("★ {stars:.2}"), 1.45, fill, ink) + 1.1 * u;
        }
        let bold = Label::new(1.7 * u, GOLD).bold();
        x = line(p, pos2(x, y), limit, bold, &map.version) + 1.1 * u;
        let by = fill("results.mapped", &[("name", &map.creator)]);
        line(p, pos2(x, y), limit, Label::new(1.7 * u, TEXT), &by);
    }
}

pub(super) fn avatar(p: &Painter, badge: Rect, u: f32, play: &Play<'_>) {
    crate::faces::paint(p, badge, 0.7 * u, &play.run.profile, &play.run.player);
}

fn player(ui: &Ui, origin: Pos2, u: f32, play: &Play<'_>) {
    let p = ui.painter();
    let at = |x: f32, y: f32| origin + vec2(x, y) * u;
    let square = Rect::from_min_size(at(78.4, 6.8), vec2(3.7, 3.7) * u);
    avatar(p, square, u, play);
    let right = at(93.5, 0.).x;
    let name = Label::new(1.65 * u, TEXT).bold();
    line(p, at(83., 7.7), right, name, &play.run.player);
    line(
        p,
        at(83., 9.5),
        right,
        Label::new(1.35 * u, SOFT),
        play.when(),
    );
    if play.mods.is_empty() {
        let none = Label::new(1.4 * u, SOFT);
        let text = tr("results.no_mods");
        let area = none.at(p, at(78.4, 12.2), Align2::LEFT_CENTER, text);
        choose_mods(ui, play, area, u);
    } else {
        let chips = Chips::new(ui.ctx(), 0.9 * u, &play.mods, 16. * u, 4);
        chips.paint(p, at(78.4, 0.).x, at(0., 13.1).y);
        let size = vec2(chips.width(ui.ctx()), 2.4 * u);
        let area = Rect::from_min_size(at(78.4, 11.9), size);
        choose_mods(ui, play, area, u);
    }
}

/// Says that the score is a new best.
pub(super) fn record(p: &Painter, from: Pos2, u: f32) -> f32 {
    let gold = Color32::from_rgb(255, 212, 80);
    let ink = Color32::from_rgb(41, 52, 43);
    pill(p, from, u, tr("results.record"), 1.3, gold, ink)
}
/// The score counts up once for each play.
pub(super) fn counted(ctx: &egui::Context, play: &Play<'_>) -> u64 {
    let score = play.view.stats.score;
    // It changes with every value.
    if play.sim.is_some() {
        return score;
    }
    let run = Arc::as_ptr(&play.run) as usize;
    let key = Id::new(("results-count", score, run));
    let part = motion::count(ctx, key);
    (score as f64 * f64::from(part)).round() as u64
}

fn total(ui: &Ui, origin: Pos2, u: f32, play: &Play<'_>) {
    let ctx = ui.ctx();
    let p = ui.painter();
    let at = |x: f32, y: f32| origin + vec2(x, y) * u;
    let small = Label::new(1.45 * u, SOFT);
    let left = Align2::LEFT_CENTER;
    let end = small.at(p, at(4.4, 25.1), left, play.total_name()).right();
    if play.best() {
        record(p, pos2(end + 1.2 * u, at(0., 25.1).y), u);
    }
    let score = counted(ctx, play);
    let label = Label::new(7.6 * u, Color32::from_rgb(232, 249, 255)).tabular();
    label.at(p, at(4., 30.1), left, &thousands(score));
}

/// Every value of the play.
fn numbers(ui: &Ui, origin: Pos2, u: f32, play: &Play<'_>) {
    for (i, cell) in cells(play).iter().enumerate() {
        let at = origin + vec2(column(i), 42.1) * u;
        cell.paint(ui, play, at, at.x + 18.8 * u, u);
    }
}

/// One value, what changed and what it means.
pub(super) struct Value {
    pub name: &'static str,
    pub main: String,
    pub unit: &'static str,
    pub gap: Option<(String, Color32)>,
    pub note: String,
    /// A simulation can change it.
    pub part: Option<Part>,
}
impl Value {
    pub fn paint(&self, ui: &Ui, play: &Play<'_>, at: Pos2, right: f32, u: f32) {
        let p = ui.painter();
        let small = Label::new(1.45 * u, SOFT);
        let value = Label::new(2.9 * u, TEXT).bold().tabular();
        let more = Label::new(1.45 * u, TEXT).bold().tabular();
        let y = |y: f32| at.y + y * u;
        line(p, at, right, small, self.name);
        let mut end = line(p, pos2(at.x, y(2.6)), right, value, &self.main);
        if let Some(part) = self.part {
            let text = Rect::from_min_max(pos2(at.x, y(0.9)), pos2(end, y(4.3)));
            simulate::value(ui, play, part, (text, Align::Min), 2.9, u);
        }
        if !self.unit.is_empty() {
            let from = pos2(end + 0.3 * u, y(3.));
            end = line(p, from, right, more.ink(SOFT), self.unit);
        }
        if let Some((text, ink)) = &self.gap {
            let from = pos2(end + 0.8 * u, y(3.1));
            line(p, from, right, more.ink(*ink), text);
        }
        let soft = Label::new(1.35 * u, SOFT).tabular();
        line(p, pos2(at.x, y(5.5)), right, soft, &self.note);
    }
}

/// Combo, pp, unstable rate and slider ends.
pub(super) fn cells(play: &Play<'_>) -> Vec<Value> {
    let mut all = Vec::with_capacity(4);
    let mut cell = |name, main: &str, unit, gap, note: &str, part| {
        all.push(Value {
            name,
            main: main.into(),
            unit,
            gap,
            note: note.into(),
            part,
        });
    };
    let stats = play.view.stats;
    let against = play.against.as_ref();
    let combo = against.map(|b| f64::from(stats.max_combo) - f64::from(b.combo));
    let combo = combo.filter(|gap| *gap != 0.);
    let combo = combo.map(|gap| change(gap, format!("{}x", gap.abs()), false));
    let insight = play.run.song.insight.as_deref();
    let top = insight.map_or(0, |i| i.now.max_combo);
    let top = play.sim.map_or(top, |sim| sim.limits.combo);
    let note = if top > 0 {
        fill("results.of", &[("n", &thousands(top.into()))])
    } else {
        String::new()
    };
    let text = format!("{}x", thousands(stats.max_combo.into()));
    cell(
        tr("select.max_combo"),
        &text,
        "",
        combo,
        &note,
        Some(Part::Combo),
    );

    let main = play.pp.map_or("—".into(), |pp| format!("{pp:.0}"));
    let gap = against.and_then(|b| Some(play.pp?.round() - b.pp?.round()));
    let gap = gap.filter(|gap| *gap != 0.);
    let gap = gap.map(|gap| change(gap, format!("{:.0}", gap.abs()), false));
    let full = play.review.as_ref().and_then(|r| r.full_combo_pp);
    let perfect = insight.and_then(|i| i.pp).map(|pp| pp[3]);
    let perfect = play.sim.map_or(perfect, |sim| sim.full);
    let kept = play.view.settings.play.kept(play.run.pauses);
    let note = match (play.pp, full, perfect) {
        _ if play.view.failed => tr("results.pp_failed").into(),
        (None, ..) => tr("results.pp_none").into(),
        _ if kept < 1. => {
            let lost = 100. * (1. - kept);
            let lost = format!("{lost:.1}");
            let n = count("results.pauses", play.run.pauses as usize);
            let values: [(&str, &dyn std::fmt::Display); 2] =
                [("part", &lost.trim_end_matches(".0")), ("pauses", &n)];
            fill("results.pp_paused", &values)
        }
        (_, Some(full), _) if stats.misses > 0 => {
            fill("results.pp_full", &[("n", &format!("{full:.0}"))])
        }
        (Some(pp), _, Some(most)) if most > pp + 0.5 => {
            fill("results.pp_perfect", &[("n", &format!("{most:.0}"))])
        }
        _ => String::new(),
    };
    let unit = if play.pp.is_some() { "pp" } else { "" };
    let part = play.pp.map(|_| Part::Pp);
    cell(tr("results.performance"), &main, unit, gap, &note, part);

    let (main, note) = play
        .timing
        .as_ref()
        .map_or(("—".into(), String::new()), |t| {
            let ms = format!("{:.1}", t.mean_ms.abs());
            let key = if t.mean_ms < 0. {
                "quick.early"
            } else {
                "quick.late"
            };
            (format!("{:.1}", t.ur), fill(key, &[("n", &ms)]))
        });
    cell(tr("results.unstable"), &main, "", None, &note, None);
    // Results without nested judgements say nothing about sliders.
    if stats.possible > 0 {
        let ends = stats.tail_hits + stats.tail_misses;
        let note = fill("results.of", &[("n", &ends)]);
        let main = stats.tail_hits.to_string();
        let part = (ends > 0).then_some(Part::Ends);
        cell(tr("results.ends"), &main, "", None, &note, part);
    }
    all
}

/// How many of each judgement.
fn counts(ui: &Ui, origin: Pos2, u: f32, play: &Play<'_>) {
    let p = ui.painter();
    let at = |x: f32, y: f32| origin + vec2(x, y) * u;
    let left = Align2::LEFT_CENTER;
    let small = Label::new(1.45 * u, SOFT);
    let value = Label::new(2.9 * u, TEXT).bold().tabular();
    let more = Label::new(1.45 * u, TEXT).bold().tabular();
    for (i, (name, n, gap)) in judgements(play).into_iter().enumerate() {
        let x = column(i);
        let bar = Rect::from_min_size(at(x, 55.7), vec2(17.8, 0.3) * u);
        p.rect_filled(bar, 0., JUDGED[i]);
        small.at(p, at(x, 57.4), left, name);
        let text = value.at(p, at(x, 59.8), left, &thousands(n.into()));
        simulate::value(ui, play, COUNTED[i], (text, Align::Min), 2.9, u);
        let end = text.right();
        if let Some((text, ink)) = gap {
            let from = pos2(end + 0.8 * u, at(0., 60.3).y);
            more.ink(ink).at(p, from, left, &text);
        }
    }
}
/// The same four, to change them.
pub(super) const COUNTED: [Part; 4] = [Part::N300, Part::N100, Part::N50, Part::Misses];
/// Its name, how many, and what changed since the other play.
type Judged = (&'static str, u32, Option<(String, Color32)>);
/// 300, 100, 50 and misses, with what changed.
pub(super) fn judgements(play: &Play<'_>) -> [Judged; 4] {
    let stats = play.view.stats;
    let against = play.against.as_ref();
    let gap = against.map(|b| f64::from(stats.misses) - f64::from(b.misses));
    let gap = gap.filter(|gap| *gap != 0.);
    let gap = gap.map(|gap| change(gap, format!("{}", gap.abs()), true));
    [
        ("300", stats.n300, None),
        ("100", stats.n100, None),
        ("50", stats.n50, None),
        (tr("results.miss"), stats.misses, gap),
    ]
}

/// `top`: the middle of its first line.
pub(super) fn comparison(
    ui: &Ui,
    top: Pos2,
    right: f32,
    u: f32,
    play: &Play<'_>,
    action: &mut Action,
) {
    let p = ui.painter();
    let (head, ink, note) = verdict(play);
    let label = Label::new(2.6 * u, ink).bold().tabular();
    line(p, top, right, label, &head);
    let below = top + vec2(0., 2.8 * u);
    line(p, below, right, Label::new(1.5 * u, SOFT), &note);
    if !play.view.failed && play.fresh && play.sim.is_none() {
        against(ui, top + vec2(0., 4.9 * u), u, play, action);
    }
}
/// How the play did against the other one, and which one that is.
fn verdict(play: &Play<'_>) -> (String, Color32, String) {
    let last = play.view.settings.play.last_attempt;
    let stats = play.view.stats;
    let mut ink = TEXT;
    let (head, note) = if play.view.failed {
        let part = (100. * play.view.time_ms / play.length()).clamp(0., 100.);
        let head = fill("results.failed", &[("n", &format!("{part:.0}"))]);
        (head, count("select.misses", stats.misses as usize))
    } else if !play.fresh {
        (tr("results.replay").to_owned(), play.run.player.to_string())
    } else if let Some(other) = &play.against {
        let gap = stats.score as i64 - other.score as i64;
        let head = if gap == 0 {
            tr("results.same").into()
        } else {
            let (text, color) = signed(gap);
            ink = if gap < 0 { LOW } else { color };
            fill("results.points", &[("n", &text)])
        };
        let note = match other.ago {
            None if play.sim.is_some() => tr("simulate.against").into(),
            Some(seconds) => {
                let ago = crate::menu::ago(play.now.saturating_sub(seconds));
                fill("results.against_best", &[("ago", &ago)])
            }
            None => tr("results.against_last").into(),
        };
        (head, note)
    } else if play.sim.is_some() {
        let texts = ("simulate.title", "simulate.hint");
        (tr(texts.0).into(), tr(texts.1).into())
    } else if last {
        let texts = ("results.no_last", "results.no_last_note");
        (tr(texts.0).into(), tr(texts.1).into())
    } else {
        (tr("results.first").into(), tr("results.first_note").into())
    };
    (head, ink, note)
}
/// The other play: the best one, or the one before.
fn against(ui: &Ui, at: Pos2, u: f32, play: &Play<'_>, action: &mut Action) {
    let last = play.view.settings.play.last_attempt;
    let names = [tr("results.your_best"), tr("results.last_attempt")];
    let label = Label::new(1.5 * u, TEXT);
    let each = names.map(|name| label.measure(ui.ctx(), name).x);
    let width = 2. * each[0].max(each[1]) + 6. * u;
    let area = Rect::from_min_size(at, vec2(width, 2.9 * u));
    let mut chosen = usize::from(last);
    if Choice::new(&names).show(ui, Id::new("results-against"), area, u, &mut chosen) {
        let mut settings = play.view.settings.clone();
        settings.play.last_attempt = chosen == 1;
        *action = Action::Quick(settings);
    }
}

/// The place of the play among the others of its difficulty.
pub(super) fn standing(ui: &Ui, (at, align): (Pos2, Align2), u: f32, play: &Play<'_>) {
    let Some(report) = &play.report else { return };
    let p = ui.painter();
    let (scores, here) = play.listed();
    let place = format!("#{}", here + 1);
    let mut rest = fill("results.place", &[("n", &scores.len())]);
    if report.pp_delta >= 0.05 {
        let gain = format!("{:.1}", report.pp_delta);
        rest += &format!("  ·  {}", fill("results.gain", &[("n", &gain)]));
    }
    let bold = Label::new(1.75 * u, TEXT).weight(800).tabular();
    let soft = Label::new(1.6 * u, SOFT).tabular();
    let first = bold.measure(ui.ctx(), &place).x;
    let width = first + 0.6 * u + soft.measure(ui.ctx(), &rest).x;
    let area = align.anchor_size(at, vec2(width + 3.6 * u, 3.9 * u));
    let center = area.center();
    Panel::new(FACE)
        .rounded(0.8 * u)
        .paint(p, Region::new(area));
    let from = pos2(center.x - width * 0.5, center.y);
    bold.at(p, from, Align2::LEFT_CENTER, &place);
    let from = pos2(from.x + first + 0.6 * u, center.y);
    soft.at(p, from, Align2::LEFT_CENTER, &rest);
}

/// The title of a panel over the results. True when it closes.
pub(super) fn close(ui: &Ui, id: Id, at: Pos2, u: f32) -> bool {
    let area = Rect::from_center_size(at, vec2(3.8, 3.8) * u);
    spot::mark(ui.ctx(), "results.close", area, Form::Upright);
    let shape = Panel::new(CONTROL).rounded(0.8 * u);
    let hit = press(ui, id, &shape, area);
    let p = ui.painter();
    Panel::new(CONTROL.gamma_multiply(hit.hover))
        .rounded(0.8 * u)
        .paint(p, Region::new(area));
    drawing::CROSS.paint(p, at, 1.9 * u, TEXT, 0.);
    hit.ring(p, shape, area, u);
    kit::tip(ui, &hit, u, &format!("{}  Esc", tr("results.close")));
    hit.clicked
}

pub(super) fn scores(ui: &mut Ui, area: Rect, u: f32, play: &Play<'_>, state: &mut State) {
    let id = Id::new("results-scores");
    let ctx = &ui.ctx().clone();
    let come = motion::come(ctx, id.with("come"), 0, 0., 0.3, 0.4);
    let width = (86. * u).min(area.width() * 0.5);
    let from = area.right() - width + come.left.max(0.) * 20. * u;
    let pane = Rect::from_min_max(pos2(from, area.top() + 3. * u), {
        pos2(area.right() + 12. * u, area.bottom() - 0.8 * u)
    });
    // Nothing behind it reacts.
    ui.interact(pane, id.with("behind"), Sense::click_and_drag());
    Panel::new(Color32::from_rgb(25, 24, 34))
        .rounded(1.6 * u)
        .paint(ui.painter(), Region::new(pane));
    let head = Label::new(2.4 * u, TEXT).bold();
    let at = pane.left_top() + vec2(2.7, 3.3) * u;
    head.at(ui.painter(), at, Align2::LEFT_CENTER, tr("results.scores"));
    let cross = pos2(area.right() - 4.1 * u, at.y);
    if close(ui, id.with("close"), cross, u) {
        state.pane = Pane::None;
    }
    let list = Rect::from_min_max(
        pos2(pane.left() + 2.7 * u, pane.top() + 5.9 * u),
        pos2(area.right() - 2.8 * u, pane.bottom() - u),
    );
    let (scores, here) = play.listed();
    if scores.is_empty() {
        let label = Label::new(1.65 * u, SECONDARY);
        let text = tr("select.no_records");
        label.at(
            ui.painter(),
            list.left_top() + vec2(0., 2. * u),
            Align2::LEFT_CENTER,
            text,
        );
        return;
    }
    let mut scroll = Scroll::load(ui, id);
    scroll.update(ui, id, list, scores.len() as f32 * PITCH * u, u);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(list));
    child.set_clip_rect(list.expand2(vec2(1.2 * u, 0.3 * u)));
    for (i, score) in scores.iter().enumerate() {
        let top = list.top() + i as f32 * PITCH * u - scroll.offset();
        let row = Rect::from_min_size(pos2(list.left(), top), vec2(list.width() - u, ROW * u));
        if !row.intersects(list) {
            continue;
        }
        let entry = Entry {
            id: id.with(i),
            place: i + 1,
            score,
            sort: ScoreSort::Score,
            clock: play.now,
            open: play.sim.is_some() && score.index.is_some(),
            here: i == here,
        };
        if entry.show(&child, row, u).0 {
            state.change = score.index.map(Change::From);
            state.pane = Pane::None;
        }
    }
    scroll.save(ui, id);
}

/// A button with a cause and its number, for the mistakes.
pub(super) fn chip(
    ui: &Ui,
    id: Id,
    at: Pos2,
    u: f32,
    icon: drawing::Drawing,
    n: usize,
    text: &str,
) -> (f32, bool) {
    let bold = Label::new(1.55 * u, TEXT).weight(800).tabular();
    let label = Label::new(1.5 * u, TEXT);
    let first = if n > 0 { n.to_string() } else { String::new() };
    let number = bold.measure(ui.ctx(), &first).x;
    let gap = if n > 0 { 0.6 * u } else { 0. };
    let width = number + gap + label.measure(ui.ctx(), text).x + 4.4 * u;
    let area = Rect::from_min_size(at - vec2(0., 1.45 * u), vec2(width, 2.9 * u));
    let shape = Panel::new(CONTROL).rounded(0.6 * u);
    let hit = press(ui, id, &shape, area);
    let p = ui.painter();
    Panel::new(CONTROL.lerp_to_gamma(TEXT, 0.12 * hit.hover))
        .rounded(0.6 * u)
        .paint(p, Region::new(area));
    let ink = if n > 0 { LOW } else { UP };
    icon.paint(p, pos2(area.left() + 1.8 * u, at.y), 1.6 * u, ink, 0.);
    let from = pos2(area.left() + 3.2 * u, at.y);
    bold.at(p, from, Align2::LEFT_CENTER, &first);
    let from = pos2(from.x + number + gap, at.y);
    label.at(p, from, Align2::LEFT_CENTER, text);
    hit.ring(p, shape, area, u);
    (area.right(), hit.clicked)
}

/// To watch the play from there.
pub(super) fn watch(ui: &Ui, id: Id, area: Rect, u: f32, text: &str) -> bool {
    let button = Button::new(text, kit::Kind::Primary);
    button.show(ui, id, area, u).clicked
}

pub(super) fn head(p: &Painter, at: Pos2, u: f32, text: &str) -> f32 {
    let label = Label::new(1.6 * u, LILAC);
    label.at(p, at, Align2::LEFT_CENTER, text).right()
}

pub(super) fn shown(play: &Play<'_>) -> String {
    percent(play.accuracy)
}
