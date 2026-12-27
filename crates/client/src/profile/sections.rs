//! What the tabs hold: the scores, the badges, the history and the rest.
use super::{blocks::*, rows::*, *};
use egui::Align2;
use ritsu_contracts::profiles::{mastery, page::ScoreRows};
use ritsu_framework::ui::press_with;

/// Badges shown before the player asks for all of them.
const FIRST: usize = 10;

impl Page {
    /// Returns its bottom.
    pub(super) fn section_body(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        y: f32,
        facts: &Facts<'_>,
        tab: Tab,
    ) -> f32 {
        match tab {
            Tab::Front if facts.look.layout == Layout::Journal => self.journal(ui, area, y, facts),
            Tab::Front => self.progress(ui, area, y, facts),
            Tab::Of(Section::Scores) => self.scores(ui, area, y, facts),
            Tab::Of(Section::Mastery) => self.mastery(ui, area, y, facts),
            Tab::Of(Section::History) => self.history(ui, area, y, facts),
            Tab::Of(Section::Changes) => {
                let u = facts.u;
                let at = pos2(area.left(), y + 1.65 * u);
                let last = words::last(facts.look.period);
                let last = capital(&last);
                heading(ui.painter(), at, u, &last, "");
                self.periods(ui, pos2(area.right(), at.y), facts, "changes");
                self.changes(ui, area, y + 4.4 * u, facts, 8)
            }
            Tab::Of(Section::Goals) => self.achievements(ui, area, y, facts),
            Tab::Of(Section::Ranking) => self.ranking(ui, area, y, facts),
        }
    }

    fn scores(&mut self, ui: &mut Ui, area: Rect, mut y: f32, facts: &Facts<'_>) -> f32 {
        let u = facts.u;
        let report = facts.report;
        let mut best = report.best.clone();
        if facts.without_pp {
            best.extend(&report.without_pp);
        }
        let recent: Vec<_> = (0..report.entries.len()).rev().collect();
        let empty = if facts.reading {
            tr("prof.reading")
        } else {
            tr("prof.no_pp_yet")
        };
        let lists = [
            (Scores::Best, List::Best, tr("prof.best"), best, empty),
            (
                Scores::Recent,
                List::Recent,
                tr("prof.recent"),
                recent,
                tr("prof.no_plays"),
            ),
        ];
        if facts.look.layout == Layout::Page {
            for (_, list, name, rows, empty) in lists {
                let at = pos2(area.left(), y + 1.3 * u);
                let many = words::whole(rows.len() as f64);
                heading(ui.painter(), at, u, name, &many);
                y = self.plays(ui, area, y + 3.6 * u, facts, list, &rows, empty, 5) + 1.8 * u;
            }
            return y - 1.8 * u;
        }
        let mut x = area.left();
        for (scores, _, name, rows, _) in &lists {
            let on = self.scores == *scores;
            let title = Label::new(1.65 * u, TEXT).bold();
            let note = Label::new(1.4 * u, SECONDARY);
            let many = words::whole(rows.len() as f64);
            let wide = title.measure(ui.ctx(), name).x;
            let width = wide + note.measure(ui.ctx(), &many).x + 4. * u;
            let rect = Rect::from_min_size(pos2(x, y), vec2(width, 3.6 * u));
            let shape = Panel::new(facts.tone.control).rounded(0.8 * u);
            let id = Id::new("profile-list").with(name);
            let hit = press_with(ui, id, &shape, rect, Sense::click());
            let p = ui.painter();
            if on {
                shape.paint(p, Region::new(rect));
            }
            let light = if on { 1. } else { hit.hover };
            let ink = SECONDARY.lerp_to_gamma(TEXT, light);
            let at = pos2(x + 1.6 * u, rect.center().y);
            title.ink(ink).at(p, at, Align2::LEFT_CENTER, name);
            let at = pos2(at.x + wide + 0.8 * u, at.y);
            note.at(p, at, Align2::LEFT_CENTER, &many);
            hit.ring(p, shape, rect, u);
            if hit.clicked {
                self.scores = *scores;
            }
            x = rect.right() + 0.6 * u;
        }
        let shown = lists.into_iter().find(|list| list.0 == self.scores);
        let Some((_, list, _, rows, empty)) = shown else {
            return y;
        };
        self.plays(ui, area, y + 5. * u, facts, list, &rows, empty, 50)
    }

    /// Plays under each other, then the button for more of them.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn plays(
        &mut self,
        ui: &Ui,
        area: Rect,
        y: f32,
        facts: &Facts<'_>,
        list: List,
        rows: &[usize],
        empty: &str,
        first: usize,
    ) -> f32 {
        let u = facts.u;
        if rows.is_empty() {
            return nothing(ui, area, y, u, empty);
        }
        let height = match facts.look.rows {
            ScoreRows::Detailed => DETAILED,
            ScoreRows::Compact => COMPACT,
        };
        let shown = self.count(list, first).min(rows.len());
        let pitch = (height + GAP) * u;
        for (i, &index) in rows[..shown].iter().enumerate() {
            let top = y + i as f32 * pitch;
            let rect = Rect::from_min_size(pos2(area.left(), top), vec2(area.width(), height * u));
            if !near(ui, rect) {
                continue;
            }
            // Only what gives pp has a place.
            let place = (list == List::Best && i < facts.report.best.len()).then_some(i + 1);
            self.score(ui, Id::new(list).with(index), rect, facts, index, place);
        }
        let mut bottom = y + shown as f32 * pitch - GAP * u;
        if shown < rows.len() {
            let left = rows.len() - shown;
            let id = Id::new("profile-more").with(list);
            let (clicked, end) = more(ui, id, area, bottom, facts, tr("prof.more"), left);
            if clicked {
                self.more.insert(
                    list,
                    if first < 50 && shown <= first {
                        50
                    } else {
                        shown + 50
                    },
                );
            }
            bottom = end;
        }
        bottom
    }

    fn mastery(&mut self, ui: &Ui, area: Rect, mut y: f32, facts: &Facts<'_>) -> f32 {
        let u = facts.u;
        let steps: Vec<_> = mastery::STEPS[1..]
            .iter()
            .map(|n| words::thousands((*n).into()))
            .collect();
        let text = fill("prof.mastery_more", &[("steps", &steps.join(" / "))]);
        y = nothing(ui, area, y - 1.2 * u, u, &text) + 0.4 * u;
        let whole = facts.look.layout != Layout::Page || self.more.contains_key(&List::Mastery);
        if !whole {
            let keys = facts.report.highest();
            y = self.cells(ui, area, y, facts, &keys[..FIRST]);
            let id = Id::new("profile-more").with("mastery");
            let left = mastery::KEYS.len() - FIRST;
            let (clicked, bottom) = more(ui, id, area, y, facts, tr("prof.all_badges"), left);
            if clicked {
                self.more.insert(List::Mastery, usize::MAX);
            }
            return bottom;
        }
        let names = [
            tr("prof.group.difficulty"),
            tr("prof.group.combinations"),
            tr("prof.group.safety"),
            tr("prof.group.variants"),
            tr("prof.group.ritsu"),
        ];
        for ((from, to), name) in mastery::GROUPS.into_iter().zip(names) {
            let label = Label::new(1.5 * u, SECONDARY).bold();
            let at = pos2(area.left(), y + 1.8 * u);
            label.at(ui.painter(), at, Align2::LEFT_CENTER, name);
            let keys: Vec<_> = (from..to).collect();
            y = self.cells(ui, area, y + 3.4 * u, facts, &keys) + 0.6 * u;
        }
        y
    }
    /// Badges with their count, side by side.
    fn cells(&self, ui: &Ui, area: Rect, y: f32, facts: &Facts<'_>, keys: &[usize]) -> f32 {
        let u = facts.u;
        let gap = u;
        let across = ((area.width() + gap) / (23.6 * u + gap)).floor().max(1.) as usize;
        let wide = (area.width() - gap * (across - 1) as f32) / across as f32;
        let (tall, step) = (9.4 * u, 10. * u);
        for (i, &key) in keys.iter().enumerate() {
            let min = pos2(
                area.left() + (i % across) as f32 * (wide + gap),
                y + (i / across) as f32 * step,
            );
            let cell = Rect::from_min_size(min, vec2(wide, tall));
            if !near(ui, cell) {
                continue;
            }
            let plays = facts.report.mastery[key];
            let tier = mastery::tier(plays);
            let p = ui.painter();
            // The picture has room around the badge itself.
            let center = pos2(cell.left() + 6.2 * u, cell.center().y);
            self.badges.paint(p, center, 8.8 * u, key, plays);
            let ink = crate::mods::family(mastery::codes(mastery::KEYS[key])[0]).color();
            let dots = 7. * 1. + 6. * 0.35;
            for n in 0..mastery::LAST {
                let x = center.x - dots * 0.5 * u + n as f32 * 1.35 * u;
                let dot = Rect::from_min_size(pos2(x, cell.bottom() - 0.5 * u), vec2(1., 0.4) * u);
                let ink = if n < tier { ink } else { facts.tone.veil(36) };
                p.rect_filled(dot, 0.2 * u, ink);
            }
            let x = center.x + 7.2 * u;
            let ink = if tier > 0 { TEXT } else { SECONDARY };
            let label = Label::new(1.9 * u, ink).bold().tabular();
            let at = pos2(x, cell.center().y - 1.1 * u);
            label.at(p, at, Align2::LEFT_CENTER, &words::whole(plays.into()));
            let text = match mastery::next(plays) {
                Some(next) => format!("/ {}", words::thousands(next.into())),
                None => tr("prof.max").into(),
            };
            let small = Label::new(1.4 * u, SECONDARY);
            let at = pos2(x, cell.center().y + 1.1 * u);
            small.at(p, at, Align2::LEFT_CENTER, &text);
            let id = Id::new("profile-badge").with(key);
            let hit = press_with(ui, id, &Panel::new(CONTROL), cell, Sense::HOVER);
            tip(ui, &hit, u, &words::mastery_tip(key, plays));
        }
        y + keys.len().div_ceil(across) as f32 * step
    }

    fn history(&mut self, ui: &Ui, area: Rect, y: f32, facts: &Facts<'_>) -> f32 {
        let u = facts.u;
        let report = facts.report;
        if report.entries.is_empty() {
            return nothing(ui, area, y - 1.2 * u, u, tr("prof.no_history"));
        }
        let (left, right) = halves(area, u);
        let head = y + 1.7 * u;
        heading(
            ui.painter(),
            pos2(left.left(), head),
            u,
            tr("prof.play_history"),
            "",
        );
        let names = [tr("prof.by_month"), tr("prof.by_week")];
        let id = Id::new("profile-weekly");
        let now = usize::from(facts.look.weekly);
        if let Some(to) = segments(ui, id, pos2(left.right(), head), facts, &names, now) {
            self.push(Do::Look(Look {
                weekly: to == 1,
                ..facts.look
            }));
        }
        let top = y + 4.4 * u;
        let plot = left.with_min_y(top).with_max_y(top + 33. * u);
        if near(ui, plot) {
            self.history_bars(ui, plot, facts);
        }
        let below = right.left() == left.left();
        let y = if below { plot.bottom() + 2. * u } else { y };
        let at = pos2(right.left(), y + 1.7 * u);
        let many = words::whole(report.most.len() as f64);
        heading(ui.painter(), at, u, tr("prof.most_played"), &many);
        let shown = self.count(List::Most, 6).min(report.most.len());
        let mut top = y + 4.4 * u;
        for (i, &(entry, plays)) in report.most[..shown].iter().enumerate() {
            let rect = right.with_min_y(top).with_max_y(top + BEATMAP * u);
            if near(ui, rect) {
                let id = Id::new("profile-most").with(i);
                self.beatmap(ui, id, rect, facts, entry, plays);
            }
            top = rect.bottom() + GAP * u;
        }
        let mut bottom = top - GAP * u;
        if shown < report.most.len() {
            let id = Id::new("profile-more").with("most");
            let left = report.most.len() - shown;
            let (clicked, end) = more(ui, id, right, bottom, facts, tr("prof.more"), left);
            if clicked {
                self.more.insert(List::Most, shown + 24);
            }
            bottom = end;
        }
        bottom.max(plot.bottom())
    }

    pub(super) fn changes(
        &mut self,
        ui: &Ui,
        area: Rect,
        y: f32,
        facts: &Facts<'_>,
        first: usize,
    ) -> f32 {
        let u = facts.u;
        let news: Vec<_> = facts
            .report
            .news(facts.look.period)
            .into_iter()
            .copied()
            .collect();
        if news.is_empty() {
            let text = if facts.reading {
                tr("prof.reading")
            } else {
                tr("prof.no_changes")
            };
            return nothing(ui, area, y - 1.2 * u, u, text);
        }
        let shown = self.count(List::Changes, first).min(news.len());
        let mut top = y;
        for (i, event) in news[..shown].iter().enumerate() {
            let rect = area.with_min_y(top).with_max_y(top + EVENT * u);
            if near(ui, rect) {
                self.event(ui, Id::new("profile-news").with(i), rect, facts, event);
            }
            top = rect.bottom() + GAP * u;
        }
        let bottom = top - GAP * u;
        if shown == news.len() {
            return bottom;
        }
        let id = Id::new("profile-more").with("changes");
        let left = news.len() - shown;
        let (clicked, end) = more(ui, id, area, bottom, facts, tr("prof.more"), left);
        if clicked {
            self.more.insert(List::Changes, usize::MAX);
        }
        end
    }

    pub(super) fn goals(
        &mut self,
        ui: &Ui,
        area: Rect,
        y: f32,
        facts: &Facts<'_>,
        most: usize,
    ) -> f32 {
        let u = facts.u;
        let goals = facts.report.goals();
        if goals.is_empty() {
            return nothing(ui, area, y - 1.2 * u, u, tr("prof.no_goals"));
        }
        let mut top = y;
        for (i, goal) in goals.into_iter().take(most).enumerate() {
            let rect = area.with_min_y(top).with_max_y(top + EVENT * u);
            if near(ui, rect) {
                self.goal(ui, Id::new("profile-goal").with(i), rect, facts, goal);
            }
            top = rect.bottom() + GAP * u;
        }
        top - GAP * u
    }
}

/// Two columns, or the same one twice in a narrow place.
pub(super) fn halves(area: Rect, u: f32) -> (Rect, Rect) {
    if area.width() < 100. * u {
        return (area, area);
    }
    let gap = if area.width() < 150. * u { 2.4 } else { 4. } * u;
    let half = (area.width() - gap) * 0.5;
    (
        area.with_max_x(area.left() + half),
        area.with_min_x(area.right() - half),
    )
}
pub(super) fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}
