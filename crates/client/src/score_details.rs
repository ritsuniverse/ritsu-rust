//! Local attempts share a difficulty key even when their mods differ.
use crate::{Client, theme::*};
use egui::{Context, RichText};
use ritsu_contracts::{
    Action, ResultReport, View, mods,
    profiles::{Book, Play},
};
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct State {
    index: HashMap<String, Vec<usize>>,
    key: String,
    pub open: Option<usize>,
    pub report: Option<ResultReport>,
    warning: bool,
}

impl State {
    pub fn update(&mut self, book: &Book, appended: bool, delta: f64) {
        self.index.clear();
        for (i, p) in book.plays.iter().enumerate() {
            self.index.entry(p.map.clone()).or_default().push(i);
        }
        for scores in self.index.values_mut() {
            scores.sort_by_key(|&i| std::cmp::Reverse((book.plays[i].score, i)));
        }
        self.report = None;
        if appended && let Some(p) = book.plays.last() {
            let entries = &self.index[&p.map];
            let prev = entries
                .iter()
                .copied()
                .find(|&i| i + 1 != book.plays.len())
                .map_or(0, |i| book.plays[i].score);
            self.report = Some(ResultReport {
                pp: p.pp,
                pp_delta: delta,
                previous_best: prev,
                best: p.score > prev,
                attempts: entries.len(),
                rank: 1 + entries
                    .iter()
                    .take_while(|&&i| book.plays[i].score > p.score)
                    .count(),
            });
        }
    }
}

impl Client {
    pub fn clear_result_report(&mut self) {
        self.scores.report = None;
    }
    pub fn set_score_key(&mut self, key: Option<&str>) {
        let key = key.unwrap_or_default();
        if self.scores.key != key {
            self.scores.key.clear();
            self.scores.key.push_str(key);
        }
    }
    pub(super) fn best_record(&self, score: u64) -> Option<usize> {
        let &i = self.scores.index.get(&self.scores.key)?.first()?;
        (self.settings.local.book.plays[i].score == score).then_some(i)
    }
    pub(super) fn score_mods(&self, index: usize) -> String {
        self.settings.local.book.plays[index].mods_label()
    }
    pub fn close_score_details(&mut self) {
        self.scores.open = None;
    }
    pub fn score_details(&mut self, index: usize) {
        if index < self.settings.local.book.plays.len() {
            self.scores.open = Some(index);
            self.scores.warning = false;
        }
    }
    pub(super) fn show_score_details(&mut self, ctx: &Context, view: &View<'_>) -> Action {
        let book = &self.settings.local.book;
        let Some(i) = self.scores.open else {
            return Action::None;
        };
        let Some(p) = book.plays.get(i) else {
            self.scores.open = None;
            return Action::None;
        };
        let attempts = &self.scores.index[&p.map];
        let mut close = false;
        let mut export = false;
        let mut replay = false;
        let mut reuse = false;
        let mut reveal = false;
        let mut enqueue = false;
        let response = egui::Modal::new("local-play-details".into())
            .frame(
                egui::Frame::NONE
                    .fill(SURFACE)
                    .corner_radius(12.)
                    .inner_margin(18),
            )
            .show(ctx, |ui| {
                let size = ctx.screen_rect().size();
                ui.set_width((size.x - 72.).clamp(200., 660.));
                ui.horizontal(|ui| {
                    ui.heading("Score details");
                    ui.colored_label(CYAN, self.settings.local.profile_name());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = ui.button("Close").clicked();
                    });
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("score-main")
                    .max_height((size.y - 150.).max(100.))
                    .show(ui, |ui| {
                        details(ui, p);
                        if self.scores.warning {
                            ui.colored_label(
                                RED,
                                "Apply or cancel your settings changes before continuing.",
                            );
                        }
                        ui.horizontal_wrapped(|ui| {
                            if ui
                                .add_enabled(
                                    !view.lazer_busy && p.replay_config().is_ok(),
                                    egui::Button::new("Use mods"),
                                )
                                .clicked()
                            {
                                reuse = true;
                            }
                            if view.screen == ritsu_contracts::Screen::Select && !view.lazer_busy {
                                reveal = ui.button("Go to map").clicked();
                                enqueue = ui.button("Add to queue").clicked();
                            }
                            if p.replay.is_some() {
                                export = ui.button("Export replay…").clicked();
                                replay = ui
                                    .add_enabled(
                                        !view.lazer_busy,
                                        egui::Button::new("Watch replay"),
                                    )
                                    .clicked();
                            } else {
                                ui.weak("No individual replay saved for this play");
                            }
                            ui.weak(if book.eligible(p) {
                                "Eligible for local PP"
                            } else {
                                "Excluded from local PP"
                            });
                        });
                        ui.separator();
                        ui.label(
                            RichText::new(format!("On this difficulty  ·  {}", attempts.len()))
                                .color(CYAN)
                                .strong(),
                        );
                        egui::ScrollArea::vertical()
                            .id_salt("attempts")
                            .max_height(190.)
                            .show_rows(ui, 30., attempts.len(), |ui, range| {
                                for n in range {
                                    let j = attempts[n];
                                    let score = &book.plays[j];
                                    let title = format!(
                                        "#{}    {:08}     {:.2}%     {}×     {}    {}",
                                        n + 1,
                                        score.score,
                                        score.accuracy,
                                        score.combo,
                                        score.mods_label(),
                                        score.pp.map_or_else(String::new, |v| format!("{v:.2} pp"))
                                    );
                                    if ui
                                        .add_sized(
                                            [ui.available_width(), 30.],
                                            egui::Button::new(title).selected(i == j).truncate(),
                                        )
                                        .clicked()
                                    {
                                        self.scores.open = Some(j);
                                    }
                                }
                            });
                    });
            });
        if enqueue {
            return Action::QueueScore(i);
        }
        if export {
            return Action::ExportReplay(Some(i));
        }
        if close || response.should_close() {
            self.scores.open = None;
        } else if replay || reuse || reveal {
            let chosen = if reuse {
                match p.replay_config() {
                    Ok(cfg) => Some(cfg),
                    Err(_) => return Action::None,
                }
            } else {
                None
            };
            if self.settings.dismiss_for_replay(view.settings) {
                self.scores.open = None;
                self.ranked = Default::default();
                if let Some(config) = chosen {
                    return Action::ApplyMods(config);
                }
                if reveal {
                    return Action::RevealScore(i);
                }
                return Action::ReplayScore(i);
            }
            self.scores.warning = true;
        }
        Action::None
    }
}
fn details(ui: &mut egui::Ui, p: &Play) {
    ui.label(RichText::new(&p.title).size(18.).strong());
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(
            PINK,
            RichText::new(format!("{:08}", p.score)).size(32.).strong(),
        );
        ui.label(format!(
            "{}   ·   {:.2}%   ·   {}×   ·   {} misses",
            ritsu_contracts::profiles::grade(p.accuracy, p.misses, false),
            p.accuracy,
            p.combo,
            p.misses
        ));
        if let Some(pp) = p.pp {
            ui.colored_label(CYAN, format!("{pp:.2} pp"));
        }
    });
    ui.label(format!(
        "{}    ·    {:.2}× speed    ·    {:.2}× score",
        p.mods_label(),
        p.config
            .as_ref()
            .map_or_else(|| mods::rate(p.mods), |c| c.rate()),
        p.score_multiplier.unwrap_or_else(|| p
            .config
            .as_ref()
            .map_or_else(|| mods::multiplier(p.mods), |c| c.multiplier()))
    ));
    if let Some(cfg) = &p.config {
        if let Some(seed) = cfg.seed {
            ui.label(format!("Random seed   {seed}"));
        }
        for (name, params) in &cfg.parameters {
            for (key, value) in params {
                ui.label(format!("{name} · {key}   {value}"));
            }
        }
    }
    if let Some(hit) = &p.timing {
        ui.label(format!(
            "Mean {:+.1} ms   ·   UR {:.1}",
            hit.mean_ms, hit.ur
        ));
    }
    if let Some(s) = &p.stats {
        ui.horizontal_wrapped(|ui| {
            for (name, value, color) in [
                ("300", s.n300, CYAN),
                ("100", s.n100, LIME),
                ("50", s.n50, TEXT),
                ("Miss", s.misses, RED),
            ] {
                egui::Frame::NONE
                    .fill(BACKGROUND)
                    .corner_radius(6.)
                    .inner_margin(9)
                    .show(ui, |ui| {
                        ui.colored_label(color, format!("{name}    {value}"));
                    });
            }
        });
        ui.label(format!(
            "Ticks  {}/{}     Slider ends  {}/{}     Bonus  {}",
            s.tick_hits,
            s.tick_hits + s.tick_misses,
            s.tail_hits,
            s.tail_hits + s.tail_misses,
            s.bonus
        ));
    } else {
        ui.weak("Judgement details unavailable for this older score.");
    }
}
#[test]
fn report_ranks_only_the_difficulty_and_preserves_a_higher_record() {
    let mut book = Book::default();
    let mut state = State::default();
    for (map, score) in [("first", 800), ("other", 900), ("first", 500)] {
        book.plays.push(Play {
            map: map.into(),
            score,
            ..Default::default()
        });
        state.update(&book, true, 0.);
    }
    let report = state.report.unwrap();
    assert_eq!(
        (report.rank, report.attempts, report.previous_best),
        (2, 2, 800)
    );
    assert!(!report.best);
    state.update(&book, false, 0.);
    assert!(state.report.is_none());
}
