//! The first page of two layouts: the numbers one at a time, or the days one
//! after the other.
use super::{blocks::*, numbers::*, rows::*, sections::*, *};
use egui::{Align2, Sense};
use ritsu_contracts::profiles::{
    calendar,
    report::{Day, News},
};
use ritsu_framework::ui::press_with;

/// Weeks of the calendar.
const WEEKS: u64 = 53;
/// Plays in a day for the lightest square.
const BUSY: usize = 26;
const SHADES: [Color32; 4] = [
    Color32::from_rgb(77, 66, 112),
    Color32::from_rgb(117, 98, 168),
    Color32::from_rgb(160, 136, 220),
    Color32::from_rgb(213, 194, 255),
];

fn shade(plays: usize) -> Color32 {
    SHADES[(plays * SHADES.len() / BUSY).min(SHADES.len() - 1)]
}

impl Page {
    pub(super) fn progress(&mut self, ui: &mut Ui, area: Rect, top: f32, facts: &Facts<'_>) -> f32 {
        let u = facts.u;
        let report = facts.report;
        let period = facts.look.period;
        let gap = 0.8 * u;
        let across = if area.width() < 100. * u { 3 } else { 5 };
        let wide = (area.width() - gap * (across - 1) as f32) / across as f32;
        let tall = 10. * u;
        for (i, metric) in Metric::ALL.into_iter().enumerate() {
            let min = pos2(
                area.left() + (i % across) as f32 * (wide + gap),
                top + (i / across) as f32 * (tall + gap),
            );
            let cell = Rect::from_min_size(min, vec2(wide, tall));
            let shape = Panel::new(facts.tone.surface).rounded(0.8 * u);
            let id = Id::new("profile-metric").with(metric);
            let hit = press_with(ui, id, &shape, cell, Sense::click());
            let on = self.metric == metric;
            let fill = if on {
                facts.tone.control
            } else {
                facts
                    .tone
                    .surface
                    .lerp_to_gamma(facts.tone.raised, hit.hover)
            };
            let p = &ui.painter().with_clip_rect(cell.intersect(ui.clip_rect()));
            Panel::new(fill)
                .rounded(0.8 * u)
                .paint(p, Region::new(cell));
            if on {
                let edge = cell.with_max_y(cell.top() + 0.35 * u);
                Panel::new(GOLD)
                    .corners([0.35 * u, 0.35 * u, 0., 0.])
                    .paint(p, Region::new(edge));
            }
            let pad = if wide < 28. * u { 1. } else { 1.6 } * u;
            let (x, right) = (cell.left() + pad, cell.right() - 0.6 * u);
            let small = Label::new(1.5 * u, SECONDARY);
            let at = pos2(x, cell.top() + 2. * u);
            line(p, at, right, small, words::metric(metric));
            let known = report.value(metric, period);
            let known = known.filter(|_| !report.entries.is_empty());
            let (value, unit) = known.map_or(("-".into(), ""), |v| words::value(metric, v));
            let size = if wide < 28. * u { 2.6 } else { 3.2 };
            let large = Label::new(size * u, TEXT).bold().tabular();
            let y = cell.top() + 5. * u;
            let end = line(p, pos2(x, y), right, large, &value);
            let unit_label = Label::new(size * 0.55 * u, SECONDARY).bold();
            let at = pos2(end + 0.4 * u, y + 0.45 * u);
            unit_label.at(p, at, Align2::LEFT_CENTER, unit);
            if known.is_some() {
                let change = words::change(metric, report.change(metric, period), period);
                said(p, pos2(x, cell.top() + 7.9 * u), right, u, 1.4, &change);
            }
            hit.ring(p, shape, cell, u);
            if hit.clicked {
                self.metric = metric;
                self.picked = None;
            }
        }
        let lines = Metric::ALL.len().div_ceil(across) as f32;
        let mut y = top + lines * (tall + gap) + 2.5 * u;
        spot::mark(
            ui.ctx(),
            "profile.numbers",
            Rect::from_min_max(pos2(area.left(), top), pos2(area.right(), y - 3.3 * u)),
            Form::Upright,
        );
        let at = pos2(area.left(), y);
        heading(ui.painter(), at, u, words::metric(self.metric), "");
        self.periods(ui, pos2(area.right(), y), facts, "progress");
        y += 3. * u;
        let plot = Plot {
            metric: self.metric,
            marks: true,
        };
        let rect = area.with_min_y(y).with_max_y(y + 34. * u);
        self.curve(ui, rect, facts, plot);
        let (left, right) = halves(area, u);
        let y = rect.bottom() + 4. * u;
        let last = words::last(facts.look.period);
        let at = pos2(left.left(), y);
        heading(ui.painter(), at, u, tr("prof.changes"), &last);
        let first = self.changes(ui, left, y + 2.7 * u, facts, 6);
        let y = if left == right { first + 3. * u } else { y };
        let at = pos2(right.left(), y);
        heading(ui.painter(), at, u, tr("prof.goals"), "");
        self.goals(ui, right, y + 2.7 * u, facts, 5).max(first)
    }

    pub(super) fn journal(&mut self, ui: &mut Ui, area: Rect, top: f32, facts: &Facts<'_>) -> f32 {
        let u = facts.u;
        let report = facts.report;
        if report.entries.is_empty() {
            let text = if facts.reading {
                tr("prof.reading")
            } else {
                tr("prof.no_days")
            };
            return nothing(ui, area, top, u, text);
        }
        let mut y = self.calendar(ui, area, top, facts) + 2.6 * u;
        let side = if area.width() < 150. * u { 38. } else { 48. } * u;
        let stacked = area.width() < 100. * u;
        let (days, aside) = if stacked {
            (area, area)
        } else {
            (
                area.with_max_x(area.right() - side - 4. * u),
                area.with_min_x(area.right() - side),
            )
        };
        let start = y;
        if self.day.is_some() {
            let text = tr("prof.back_today");
            let size = vec2(22., 3.6) * u;
            let rect = Rect::from_min_size(pos2(days.left(), y), size);
            let button = kit_button(text);
            if button.show(ui, Id::new("profile-today"), rect, u).clicked {
                self.day = None;
            }
            y += 5. * u;
        }
        let last = self.day.unwrap_or(report.today);
        let until = report.days.partition_point(|day| day.day <= last);
        let shown = self.count(List::Days, 14).min(until);
        for index in (until - shown..until).rev() {
            y = self.one_day(ui, days, y, facts, &report.days[index]);
        }
        if shown < until {
            let id = Id::new("profile-more").with("days");
            let (clicked, end) = more(ui, id, days, y - 2. * u, facts, tr("prof.earlier"), 0);
            if clicked {
                self.more.insert(List::Days, shown + 30);
            }
            y = end + 2. * u;
        }
        let top = if stacked { y } else { start };
        let bottom = self.aside(ui, aside, top, facts);
        y.max(bottom)
    }

    /// One square for each day of a year. Returns the bottom.
    fn calendar(&mut self, ui: &Ui, area: Rect, top: f32, facts: &Facts<'_>) -> f32 {
        let u = facts.u;
        let report = facts.report;
        let today = report.today;
        let side = 26. * u;
        let grid = area.with_max_x(area.right() - side);
        let gap = 0.3 * u;
        let wide = (grid.width() - gap * (WEEKS - 1) as f32) / WEEKS as f32;
        let tall = 1.6 * u;
        let first = top + 2.5 * u;
        let from_monday = calendar::weekday(today) as u64;
        let monday = (today - from_monday.min(today)).saturating_sub((WEEKS - 1) * 7);
        let p = ui.painter();
        let small = Label::new(1.4 * u, SECONDARY);
        let mut month = 0;
        let mut over = None;
        for week in 0..WEEKS {
            let x = grid.left() + week as f32 * (wide + gap);
            let start = monday + week * 7;
            let now = calendar::date(start).1;
            // Not on the edges, where its name has no room.
            if now != month && week > 0 && week + 2 < WEEKS {
                let at = pos2(x, top + 1.1 * u);
                small.at(p, at, Align2::LEFT_CENTER, words::short_month(start));
            }
            month = now;
            for n in 0..7 {
                let day = start + n;
                if day > today {
                    break;
                }
                let min = pos2(x, first + n as f32 * (tall + gap));
                let cell = Rect::from_min_size(min, vec2(wide, tall));
                let known = report.days.binary_search_by_key(&day, |d| d.day).ok();
                let known = known.map(|i| &report.days[i]);
                let ink = known.map_or(facts.tone.veil(18), |d| shade(d.entries.len()));
                p.rect_filled(cell, 0.3 * u, ink);
                let hovered = ui.rect_contains_pointer(cell.expand(gap * 0.5));
                if hovered {
                    over = Some((cell, day, known));
                }
                if hovered && known.is_some() || self.day == Some(day) {
                    Panel::new(ink)
                        .rounded(0.3 * u)
                        .outline(0.2 * u, Color32::WHITE)
                        .paint(p, Region::new(cell));
                }
            }
        }
        let bottom = first + 7. * (tall + gap) - gap;
        let squares = grid.with_min_y(first).with_max_y(bottom);
        let hit = ui.interact(squares, Id::new("profile-calendar"), Sense::CLICK);
        if let Some((cell, day, known)) = over {
            let text = match known {
                Some(day) => day_text(day),
                None => tr("prof.no_plays_day").into(),
            };
            let title = words::long(day, today);
            bubble(ui.ctx(), cell.center_top(), u, &title, &text);
            if hit.clicked() && known.is_some() {
                self.day = (self.day != Some(day)).then_some(day);
                self.more.remove(&List::Days);
            }
        }
        let year = report.days.iter().filter(|d| d.day + 365 > today).count();
        let x = area.right() - side + 4. * u;
        let bold = Label::new(1.9 * u, TEXT).bold();
        let plain = Label::new(1.55 * u, SECONDARY);
        let mut y = bottom - 7. * u;
        for (n, name) in [
            (year, tr("prof.in_a_year")),
            (report.streak(), tr("prof.in_a_row")),
        ] {
            let days = ritsu_lang::count("prof.days_n", n);
            super::blocks::words(
                p,
                pos2(x, y),
                area.right(),
                0.6 * u,
                &[(bold, &days), (plain, name)],
            );
            y += 2.9 * u;
        }
        let small = Label::new(1.45 * u, SECONDARY);
        let mut x = small
            .at(p, pos2(x, y), Align2::LEFT_CENTER, tr("prof.fewer"))
            .right()
            + 0.6 * u;
        for ink in SHADES {
            let square = Rect::from_min_size(pos2(x, y - 0.8 * u), Vec2::splat(1.6 * u));
            p.rect_filled(square, 0.3 * u, ink);
            x = square.right() + 0.4 * u;
        }
        small.at(
            p,
            pos2(x + 0.2 * u, y),
            Align2::LEFT_CENTER,
            tr("prof.more_plays"),
        );
        bottom
    }

    /// Its date and totals, then what it changed and its best plays.
    fn one_day(&mut self, ui: &Ui, area: Rect, top: f32, facts: &Facts<'_>, day: &Day) -> f32 {
        let u = facts.u;
        let report = facts.report;
        let mut best: Vec<_> = day
            .entries
            .clone()
            .filter(|i| !report.entries[*i].failed)
            .collect();
        best.sort_by(|&a, &b| {
            let value = |i: usize| {
                let entry = &report.entries[i];
                (entry.gain, entry.pp.unwrap_or(0.))
            };
            value(b)
                .partial_cmp(&value(a))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        best.truncate(3);
        let news = report.events.iter();
        let news = news.filter(|e| e.day == day.day && !matches!(e.news, News::Top { .. }));
        let news: Vec<_> = news.take(4).copied().collect();
        let compact = facts.look.rows == ritsu_contracts::profiles::page::ScoreRows::Compact;
        let height = if compact { COMPACT } else { DETAILED };
        let slim = area.width() < 100. * u;
        let (left, list_top) = if slim {
            (area.left(), top + 3.4 * u)
        } else {
            (area.left() + 24.4 * u, top)
        };
        let events = news.len() as f32 * (EVENT + GAP) * u;
        let plays = best.len() as f32 * (height + GAP) * u;
        let empty = if best.is_empty() { 3. * u } else { 0. };
        let bottom = (list_top + events + plays + empty - GAP * u).max(top + 7.6 * u) + 2. * u;
        let whole = area.with_min_y(top).with_max_y(bottom);
        if !near(ui, whole) {
            return bottom + 2. * u;
        }
        let p = ui.painter();
        let bold = Label::new(1.9 * u, TEXT).bold();
        let small = Label::new(1.55 * u, SECONDARY);
        let title = words::long(day.day, report.today);
        let gain = day.gain >= 1.;
        let gained = if gain {
            format!("+{}pp", words::whole(day.gain))
        } else {
            tr("prof.no_gain").into()
        };
        let gained_label = if gain { small.bold().ink(LIME) } else { small };
        let totals = format!(
            "{} · {}",
            ritsu_lang::count("prof.plays_n", day.entries.len()),
            words::hours(day.seconds)
        );
        if slim {
            let all = [
                (bold, title.as_str()),
                (small, totals.as_str()),
                (gained_label, gained.as_str()),
            ];
            let at = pos2(area.left(), top + 1.4 * u);
            super::blocks::words(p, at, area.right(), 2. * u, &all);
        } else {
            let right = left - u;
            let mut y = top + 1.4 * u;
            for text in bold.lines(ui.ctx(), &title, right - area.left()) {
                line(p, pos2(area.left(), y), right, bold, &text);
                y += 2.4 * u;
            }
            line(p, pos2(area.left(), y), right, small, &totals);
            y += 2.4 * u;
            line(p, pos2(area.left(), y), right, gained_label, &gained);
        }
        let rows = area.with_min_x(left);
        let mut y = list_top;
        let id = Id::new("profile-day").with(day.day);
        for (i, event) in news.iter().enumerate() {
            let rect = rows.with_min_y(y).with_max_y(y + EVENT * u);
            self.event(ui, id.with(("news", i)), rect, facts, event);
            y = rect.bottom() + GAP * u;
        }
        for index in best {
            let rect = rows.with_min_y(y).with_max_y(y + height * u);
            self.score(ui, id.with(index), rect, facts, index, None);
            y = rect.bottom() + GAP * u;
        }
        if empty > 0. {
            nothing(ui, rows, y - 1.2 * u, u, tr("prof.only_failed"));
        }
        let edge = facts.tone.veil(20);
        ui.painter()
            .hline(area.x_range(), bottom, egui::Stroke::new(1f32, edge));
        bottom + 2. * u
    }

    /// The numbers and the goals, next to the days.
    fn aside(&mut self, ui: &Ui, area: Rect, top: f32, facts: &Facts<'_>) -> f32 {
        let u = facts.u;
        let report = facts.report;
        let period = facts.look.period;
        let card = area.with_min_y(top).with_max_y(top + 29.6 * u);
        let p = ui.painter();
        Panel::new(facts.tone.surface)
            .rounded(u)
            .paint(p, Region::new(card));
        let x = card.left() + 2.2 * u;
        let right = card.right() - 2. * u;
        for (i, metric) in [Metric::Pp, Metric::Rank, Metric::Accuracy]
            .into_iter()
            .enumerate()
        {
            let y = card.top() + (1.8 + i as f32 * 8.9) * u;
            let small = Label::new(1.5 * u, SECONDARY);
            line(p, pos2(x, y + u), right, small, words::metric(metric));
            let known = report.value(metric, period).filter(|_| report.pp > 0.);
            let (value, unit) = known.map_or(("-".into(), ""), |v| words::value(metric, v));
            let large = Label::new(3.2 * u, TEXT).bold().tabular();
            let end = large.at(p, pos2(x, y + 3.8 * u), Align2::LEFT_CENTER, &value);
            let unit_label = Label::new(1.75 * u, SECONDARY).bold();
            let at = pos2(end.right() + 0.4 * u, y + 4.25 * u);
            unit_label.at(p, at, Align2::LEFT_CENTER, unit);
            let change = words::change(metric, report.change(metric, period), period);
            said(p, pos2(x, y + 6.4 * u), right, u, 1.5, &change);
        }
        spot::mark(ui.ctx(), "profile.numbers", card, Form::Upright);
        let y = card.bottom() + 3.8 * u;
        let at = pos2(area.left(), y);
        heading(p, at, u, tr("prof.goals"), "");
        self.goals(ui, area, y + 2.7 * u, facts, 5)
    }
}

fn kit_button(text: &str) -> ritsu_framework::ui::kit::Button<'_> {
    use ritsu_framework::ui::kit::{Button, Kind};
    Button::new(text, Kind::Normal)
}
fn day_text(day: &Day) -> String {
    let plays = ritsu_lang::count("prof.plays_n", day.entries.len());
    let mut text = format!("{plays} · {}", words::hours(day.seconds));
    if day.gain >= 1. {
        text = format!("{text} · +{}pp", words::whole(day.gain));
    }
    text
}
