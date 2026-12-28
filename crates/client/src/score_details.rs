//! Local attempts share a difficulty key even when their mods differ.
use crate::{Client, chips::Chips, theme::*};
use egui::{Align2, Area, Color32, Context, Id, Order, Rect, Sense, Ui, pos2, vec2};
use ritsu_contracts::{
    Action, ResultReport, View, mods,
    profiles::{Book, Play, PlayConfig, badge},
};
use ritsu_framework::ui::{
    Grid, Label, Panel, Region, drawing, escape,
    kit::{Button, Kind, List},
    motion,
};
use ritsu_lang::tr;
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
    pub(super) fn score_key(&self) -> &str {
        &self.scores.key
    }
    pub fn close_score_details(&mut self) {
        self.scores.open = None;
    }
    pub fn score_details(&mut self, index: usize) {
        if index < self.settings.host.local.book.plays.len() {
            self.scores.open = Some(index);
            self.scores.warning = false;
        }
    }
    /// The results of a play. Without its replay, only its numbers are known.
    pub(super) fn open_score(&mut self, index: usize) -> Action {
        match self.settings.host.local.book.plays.get(index) {
            Some(play) if play.replay.is_some() => Action::ShowScore(index),
            _ => {
                self.score_details(index);
                Action::None
            }
        }
    }
    pub(super) fn show_score_details(&mut self, ctx: &Context, view: &View<'_>) -> Action {
        let book = &self.settings.host.local.book;
        let Some(i) = self.scores.open else {
            return Action::None;
        };
        let Some(p) = book.plays.get(i) else {
            self.scores.open = None;
            return Action::None;
        };
        let attempts = &self.scores.index[&p.map];
        let sheet = Sheet {
            play: p,
            counts: book.eligible(p),
            book,
            attempts,
            here: i,
            who: self.settings.host.local.profile_name(),
            select: view.screen == ritsu_contracts::Screen::Select && !view.lazer_busy,
            busy: view.lazer_busy,
            warning: self.scores.warning,
        };
        match sheet.show(ctx) {
            Asked::None => {}
            Asked::Close => self.scores.open = None,
            Asked::Other(play) => self.scores.open = Some(play),
            Asked::Queue => return Action::QueueScore(i),
            Asked::Export => return Action::ExportReplay(Some(i)),
            Asked::Simulate => {
                self.scores.open = None;
                return Action::SimulateScore(i);
            }
            asked => {
                let config = match asked {
                    Asked::Mods => match p.replay_config() {
                        Ok(config) => Some(config),
                        Err(_) => return Action::None,
                    },
                    _ => None,
                };
                if !self.settings.dismiss_for_replay(view.settings) {
                    self.scores.warning = true;
                    return Action::None;
                }
                self.scores.open = None;
                self.ranked = Default::default();
                return match config {
                    Some(config) => Action::ApplyMods(config),
                    None if matches!(asked, Asked::Reveal) => Action::RevealScore(i),
                    None => Action::ReplayScore(i),
                };
            }
        }
        Action::None
    }
}

/// What the player did with the window.
enum Asked {
    None,
    Close,
    /// Another play on the same beatmap.
    Other(usize),
    Watch,
    Reveal,
    Queue,
    Mods,
    Export,
    Simulate,
}

/// One play: its numbers, what can be done with it, and the others on the same
/// beatmap.
struct Sheet<'a> {
    play: &'a Play,
    book: &'a Book,
    attempts: &'a [usize],
    here: usize,
    who: &'a str,
    counts: bool,
    select: bool,
    busy: bool,
    warning: bool,
}

/// In units.
const WIDE: f32 = 104.;
const PAD: f32 = 3.;
const LINE: f32 = 4.2;
const CELLS: f32 = 7.;

fn number(value: u64) -> String {
    crate::song_select::stats::thousands(value)
}

/// The mods as the results write them, with their speed when it is not the
/// usual one.
fn codes(play: &Play) -> Vec<String> {
    let config = play.config.clone();
    let config = config.unwrap_or_else(|| PlayConfig::standard(play.mods));
    let codes = config.codes().into_iter();
    codes
        .filter(|code| *code != "NM")
        .map(String::from)
        .collect()
}

impl Sheet<'_> {
    fn show(&self, ctx: &Context) -> Asked {
        let screen = ctx.screen_rect();
        let u = Grid::new(screen).unit;
        let extras = self.extras();
        let shown = (self.attempts.len() as f32).min(6.);
        let tall = 2. * PAD
            + 6.6
            + 9.6
            + 2. * CELLS
            + 1.2
            + if extras.is_empty() { 0. } else { 3. }
            + 5.4
            + 3.8
            + shown * LINE;
        let card = Rect::from_center_size(screen.center(), vec2(WIDE, tall) * u);
        let come = motion::pop(ctx, Id::new("score-come"), 0);
        let layer = egui::LayerId::new(Order::Foreground, Id::new("local-play-details"));
        let mut start = None;
        let mut asked = Asked::None;
        Area::new(Id::new("local-play-details"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .constrain(false)
            .fade_in(false)
            .show(ctx, |ui| {
                let behind = ui.allocate_rect(screen, Sense::click());
                ui.multiply_opacity(come.shown);
                let p = ui.painter();
                p.rect_filled(screen, 0., Color32::from_rgba_unmultiplied(11, 10, 18, 166));
                start = Some(motion::mark(ctx, layer));
                Panel::new(BACKGROUND)
                    .rounded(1.4 * u)
                    .shadow(vec2(0., u), 4. * u, Color32::from_black_alpha(170))
                    .paint(p, Region::new(card));
                let outside = behind
                    .interact_pointer_pos()
                    .is_some_and(|at| !card.contains(at));
                if behind.clicked() && outside {
                    asked = Asked::Close;
                }
                let inner = card.shrink(PAD * u);
                let mut y = inner.top();
                let mut take = |height: f32| {
                    let size = vec2(inner.width(), height * u);
                    let rect = Rect::from_min_size(pos2(inner.left(), y), size);
                    y = rect.bottom();
                    rect
                };
                if self.head(ui, take(6.6), u) {
                    asked = Asked::Close;
                }
                self.score(ui, take(9.6), u);
                self.cells(ui, take(2. * CELLS), u);
                take(1.2);
                if !extras.is_empty() {
                    let label = Label::new(1.45 * u, SECONDARY).tabular();
                    let cell = Region::new(take(3.));
                    label.paint(ui.painter(), cell, Align2::LEFT_CENTER, &extras);
                }
                if let Some(what) = self.buttons(ui, take(5.4), u) {
                    asked = what;
                }
                let title = take(3.8);
                let label = Label::new(1.6 * u, LILAC).bold();
                let text = ritsu_lang::fill("details.here", &[("n", &self.attempts.len())]);
                label.paint(ui.painter(), Region::new(title), Align2::LEFT_CENTER, &text);
                if let Some(other) = self.others(ui, take(shown * LINE), u) {
                    asked = Asked::Other(other);
                }
            });
        if let Some(start) = start {
            motion::place(ctx, layer, start, come.zoom(0.7, card.center()));
        }
        if escape(ctx, Id::new("score-details")) {
            asked = Asked::Close;
        }
        asked
    }

    /// Everything else that is known, on one line.
    fn extras(&self) -> String {
        let play = self.play;
        let mut all = vec![];
        if let Some(s) = &play.stats {
            let part = |hits: u32, misses: u32| format!("{hits}/{}", hits + misses);
            all.push(ritsu_lang::fill(
                "details.parts",
                &[
                    ("ticks", &part(s.tick_hits, s.tick_misses)),
                    ("ends", &part(s.tail_hits, s.tail_misses)),
                    ("bonus", &number(s.bonus.into())),
                ],
            ));
        } else {
            all.push(ritsu_lang::tr("details.old").into());
        }
        if let Some(config) = &play.config {
            if let Some(seed) = config.seed {
                all.push(ritsu_lang::fill("details.seed", &[("n", &seed)]));
            }
            for (name, values) in &config.parameters {
                for (key, value) in values {
                    all.push(format!("{name} {key} {value}"));
                }
            }
        }
        all.join(" · ")
    }

    fn head(&self, ui: &Ui, rect: Rect, u: f32) -> bool {
        let p = ui.painter();
        let button =
            Rect::from_min_size(pos2(rect.right() - 3.6 * u, rect.top()), vec2(3.6, 3.6) * u);
        let tip = ritsu_lang::tr("prof.close");
        let id = Id::new("score-close");
        let closed =
            crate::queue::icon(ui, id, button.center(), u, drawing::CROSS, TEXT, tip).clicked;
        let cell = |top: f32, height: f32| {
            let min = pos2(rect.left(), rect.top() + top * u);
            let max = pos2(button.left() - u, min.y + height * u);
            Region::new(Rect::from_min_max(min, max))
        };
        let title = Label::new(2.3 * u, TEXT).bold();
        title.paint(p, cell(-0.3, 3.2), Align2::LEFT_CENTER, &self.play.title);
        let ago = crate::menu::ago(
            crate::song_select::modern::now_seconds().saturating_sub(self.play.unix_seconds),
        );
        let small = Label::new(1.5 * u, SECONDARY);
        let text = format!("{} · {ago}", self.who);
        small.paint(p, cell(2.9, 2.2), Align2::LEFT_CENTER, &text);
        closed
    }

    /// The grade, the score, its mods and its pp.
    fn score(&self, ui: &Ui, rect: Rect, u: f32) {
        let p = ui.painter();
        let play = self.play;
        Panel::new(SURFACE)
            .rounded(u)
            .paint(p, Region::new(rect.with_max_y(rect.bottom() - 1.2 * u)));
        let rect = rect
            .with_max_y(rect.bottom() - 1.2 * u)
            .shrink2(vec2(2. * u, 0.));
        let y = rect.center().y;
        let codes = codes(play);
        let grade = badge(play.accuracy, play.misses, false, &codes);
        crate::map_panel::grade_pill(p, pos2(rect.left(), y), 1.7 * u, grade);
        let x = rect.left() + 8. * u;
        let score = Label::new(4.4 * u, TEXT).bold().tabular();
        let text = number(play.score);
        let end = score.at(p, pos2(x, y), Align2::LEFT_CENTER, &text).right();
        let mut right = rect.right();
        if let Some(pp) = play.pp {
            let big = Label::new(3. * u, LILAC).bold().tabular();
            let text = format!("{pp:.2} pp");
            let at = pos2(right, y - 0.9 * u);
            let left = big.at(p, at, Align2::RIGHT_CENTER, &text).left();
            let small = Label::new(1.35 * u, SECONDARY);
            let text = if self.counts {
                ritsu_lang::tr("details.counts")
            } else {
                ritsu_lang::tr("details.out")
            };
            let at = pos2(right, y + 1.9 * u);
            let other = small.at(p, at, Align2::RIGHT_CENTER, text).left();
            right = left.min(other);
        }
        let from = end + 2. * u;
        let room = right - from - 2. * u;
        if codes.is_empty() {
            let label = Label::new(1.6 * u, SECONDARY);
            let cell = rect.with_min_x(from).with_max_x(right - u);
            let text = ritsu_lang::tr("results.no_mods");
            label.paint(p, Region::new(cell), Align2::LEFT_CENTER, text);
        } else if room > 0. {
            Chips::new(ui.ctx(), 1.2 * u, &codes, room, 8).paint(p, from, y);
        }
    }

    /// Two lines of numbers, the judgements under the rest.
    fn cells(&self, ui: &Ui, rect: Rect, u: f32) {
        let play = self.play;
        let config = play.config.as_ref();
        let speed = config.map_or_else(|| mods::rate(play.mods), |c| c.rate());
        let factor = play.score_multiplier.unwrap_or_else(|| {
            config.map_or_else(|| mods::multiplier(play.mods), |c| c.multiplier())
        });
        let none = || "—".to_owned();
        let timing = play.timing.as_ref();
        let first = [
            (tr("results.accuracy"), format!("{:.2}%", play.accuracy)),
            (tr("play.combo"), format!("{}x", number(play.combo.into()))),
            (
                "Unstable rate",
                timing.map_or_else(none, |t| format!("{:.1}", t.ur)),
            ),
            (
                tr("details.mean"),
                timing.map_or_else(none, |t| format!("{:+.1} ms", t.mean_ms)),
            ),
            (tr("details.speed"), format!("{speed:.2}x")),
            (tr("details.factor"), format!("{factor:.2}x")),
        ];
        let hits = play.stats.as_ref().map(|s| [s.n300, s.n100, s.n50]);
        let hit = |n: usize| hits.map_or_else(none, |all| number(all[n].into()));
        let second = [
            ("300", hit(0), CYAN),
            ("100", hit(1), LIME),
            ("50", hit(2), BLUE),
            (tr("results.miss"), number(play.misses.into()), RED),
        ];
        let p = ui.painter();
        let name = Label::new(1.4 * u, SECONDARY);
        let value = Label::new(2.1 * u, TEXT).bold().tabular();
        let paint = |rect: Rect, title: &str, text: &str| {
            let half = rect.top() + 3.4 * u;
            let top = Region::new(rect.with_min_y(rect.top() + u).with_max_y(half));
            name.paint(p, top, Align2::LEFT_CENTER, title);
            let low = Region::new(rect.with_min_y(half).with_max_y(half + 2.6 * u));
            value.paint(p, low, Align2::LEFT_CENTER, text);
        };
        let cell = |row: f32, n: usize, count: usize| {
            let step = (rect.width() + 1.6 * u) / count as f32;
            let min = rect.min + vec2(n as f32 * step, row * CELLS * u);
            Rect::from_min_size(min, vec2(step - 1.6 * u, CELLS * u))
        };
        for (n, (title, text)) in first.iter().enumerate() {
            paint(cell(0., n, first.len()), title, text);
        }
        for (n, (title, text, ink)) in second.iter().enumerate() {
            let cell = cell(1., n, second.len());
            let line = cell.with_max_y(cell.top() + 0.25 * u);
            p.rect_filled(line, 0., *ink);
            paint(cell, title, text);
        }
    }

    fn buttons(&self, ui: &Ui, rect: Rect, u: f32) -> Option<Asked> {
        let mut asked = None;
        let mut x = rect.left();
        let wide = Label::new(1.7 * u, TEXT).bold();
        let mut button = |name: &'static str, kind, on: bool, what: Asked| {
            let text = tr(name);
            let width = wide.measure(ui.ctx(), text).x + 3.4 * u;
            let place = Rect::from_min_size(pos2(x, rect.top() + 0.6 * u), vec2(width, 3.8 * u));
            x += width + 0.8 * u;
            let id = Id::new(("score", name));
            if Button::new(text, kind)
                .enabled(on)
                .show(ui, id, place, u)
                .clicked
            {
                asked = Some(what);
            }
        };
        if self.play.replay.is_some() {
            button("prof.watch", Kind::Primary, !self.busy, Asked::Watch);
        }
        if self.select {
            button("details.go", Kind::Normal, true, Asked::Reveal);
            button("queue.add", Kind::Normal, true, Asked::Queue);
        }
        let can = !self.busy && self.play.replay_config().is_ok();
        button("command.use_mods", Kind::Normal, can, Asked::Mods);
        if self.play.replay.is_some() {
            button("details.export", Kind::Normal, true, Asked::Export);
        }
        button("results.simulate", Kind::Normal, can, Asked::Simulate);
        let note = if self.warning {
            Some((tr("details.saving"), RED))
        } else {
            let none = self.play.replay.is_none();
            none.then(|| (tr("details.no_replay"), SECONDARY))
        };
        if let Some((text, ink)) = note {
            let cell = rect.with_min_x(x + 0.6 * u).with_max_y(rect.top() + 5. * u);
            let label = Label::new(1.45 * u, ink);
            label.paint(ui.painter(), Region::new(cell), Align2::LEFT_CENTER, text);
        }
        asked
    }

    fn others(&self, ui: &mut Ui, rect: Rect, u: f32) -> Option<usize> {
        let plays = self.attempts;
        let mut at = plays.iter().position(|&i| i == self.here).unwrap_or(0);
        let now = crate::song_select::modern::now_seconds();
        let list = List::new(plays.len(), (LINE - 0.4) * u, 0.4 * u);
        let picked = list.show(
            ui,
            Id::new("score-attempts"),
            rect,
            u,
            &mut at,
            |ui, row, of| {
                let play = &self.book.plays[plays[of.index]];
                let p = ui.painter();
                let fill = match (of.selected, of.hovered) {
                    (true, _) => PINK.gamma_multiply(0.16),
                    (_, true) => CONTROL,
                    _ => SURFACE,
                };
                Panel::new(fill).rounded(0.7 * u).paint(p, Region::new(row));
                let y = row.center().y;
                let cell = |x: f32, width: f32| {
                    let min = pos2(row.left() + x * u, row.top());
                    Region::new(Rect::from_min_size(min, vec2(width * u, row.height())))
                };
                let soft = Label::new(1.5 * u, SECONDARY).tabular();
                let strong = Label::new(1.6 * u, TEXT).bold().tabular();
                let place = (of.index + 1).to_string();
                soft.paint(p, cell(0., 3.4), Align2::RIGHT_CENTER, &place);
                let codes = codes(play);
                let grade = badge(play.accuracy, play.misses, false, &codes);
                crate::map_panel::grade_pill(p, pos2(row.left() + 4.6 * u, y), u, grade);
                let all = [
                    (9.6, 13., number(play.score), strong),
                    (23.6, 9., format!("{:.2}%", play.accuracy), strong),
                    (33.6, 8., format!("{}x", number(play.combo.into())), soft),
                    (
                        42.6,
                        10.,
                        ritsu_lang::count("prof.misses", play.misses as usize),
                        soft,
                    ),
                ];
                for (x, width, text, label) in &all {
                    label.paint(p, cell(*x, *width), Align2::LEFT_CENTER, text);
                }
                Chips::new(ui.ctx(), 0.9 * u, &codes, 16. * u, 5).paint(
                    p,
                    row.left() + 53.6 * u,
                    y,
                );
                let end = (row.width() / u) - 1.4;
                let pp = play
                    .pp
                    .map_or_else(|| "—".into(), |pp| format!("{pp:.0} pp"));
                let ink = Label::new(1.6 * u, LILAC).bold().tabular();
                ink.paint(p, cell(end - 9., 9.), Align2::RIGHT_CENTER, &pp);
                let ago = crate::menu::ago(now.saturating_sub(play.unix_seconds));
                soft.paint(p, cell(end - 25., 15.), Align2::RIGHT_CENTER, &ago);
            },
        );
        let picked = picked.clicked.or(picked.opened)?;
        (plays[picked] != self.here).then_some(plays[picked])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritsu_framework::ui::painted;

    /// Long numbers and every mod, in every language.
    #[test]
    fn nothing_leaves_the_window_or_covers_another() {
        let play = Play {
            title: "Station Earth - Cold Green Eyes ft. Roos Denayer [Divine]".into(),
            map: "one".into(),
            score: 1_234_567,
            mods: mods::HD | mods::DT,
            accuracy: 99.48,
            combo: 2720,
            misses: 14,
            pp: Some(1111.35),
            replay: Some("x".into()),
            unix_seconds: crate::song_select::modern::now_seconds() - 2000 * 86_400,
            stats: Some(Default::default()),
            timing: Some(ritsu_contracts::profiles::Timing {
                mean_ms: -12.5,
                ur: 137.,
            }),
            ..Default::default()
        };
        let book = Book {
            plays: vec![play; 9],
            ..Default::default()
        };
        let attempts: Vec<_> = (0..9).collect();
        for (code, _) in ritsu_lang::all() {
            for size in [vec2(1920., 1080.), vec2(1024., 768.)] {
                let sheet = Sheet {
                    play: &book.plays[0],
                    book: &book,
                    attempts: &attempts,
                    here: 0,
                    who: "Somebody",
                    counts: true,
                    select: true,
                    busy: false,
                    warning: false,
                };
                let ctx = Context::default();
                let screen = Rect::from_min_size(egui::Pos2::ZERO, size);
                ritsu_lang::with(code, || {
                    for _ in 0..2 {
                        painted(&ctx);
                        let input = egui::RawInput {
                            screen_rect: Some(screen),
                            ..Default::default()
                        };
                        let _ = ctx.run(input, |ctx| {
                            sheet.show(ctx);
                        });
                    }
                });
                let texts = painted(&ctx);
                let texts: Vec<_> = texts
                    .iter()
                    .filter(|t| t.clip.contains_rect(t.rect.shrink(1.)))
                    .collect();
                assert!(texts.len() > 40);
                for (i, a) in texts.iter().enumerate() {
                    assert!(!a.cut, "{code} {size} {}", a.text);
                    for b in &texts[i + 1..] {
                        let shared = a.rect.shrink(1.5).intersect(b.rect.shrink(1.5));
                        assert!(!shared.is_positive(), "{code} {} {}", a.text, b.text);
                    }
                }
            }
        }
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
