//! The main numbers, the curve behind them, the statistics and the grades.
use super::{blocks::*, *};
use egui::{Align2, Sense, Shape, Stroke};
use ritsu_contracts::profiles::{calendar, page::GradesView, report::GRADES};
use ritsu_framework::ui::{kit, press_with};

const BLUE_BAR: Color32 = Color32::from_rgb(140, 182, 255);
/// Labels under the bars, at most.
const LABELS: usize = 13;

/// Its look, its answer to the pointer, and the marks on it.
#[derive(Clone, Copy)]
pub(super) struct Plot {
    pub metric: Metric,
    /// The news are marked on it.
    pub marks: bool,
}

/// One bar: what it is, its short name and its days.
struct Bar {
    name: String,
    short: String,
    from: u64,
    to: u64,
}

impl Page {
    /// Numbers, curve and statistics of the main layout. Returns its bottom.
    pub(super) fn summary(&mut self, ui: &mut Ui, area: Rect, top: f32, facts: &Facts<'_>) -> f32 {
        let u = facts.u;
        let stacked = area.width() < 100. * u;
        let small = area.width() < 150. * u;
        let (side, gap) = if small { (34., 3.) } else { (40., 4.) };
        let left = if stacked {
            area
        } else {
            area.with_max_x(area.right() - (side + gap) * u)
        };
        let start = top + 1.2 * u;
        let mut y = self.numbers(ui, left, start, facts, small);
        let line = y + 3.65 * u;
        heading(
            ui.painter(),
            pos2(left.left(), line),
            u,
            tr("prof.pp_history"),
            "",
        );
        if !facts.report.entries.is_empty() {
            self.periods(ui, pos2(left.right(), line), facts, "page");
        }
        y = line + 2.65 * u;
        let rect = Rect::from_min_max(pos2(left.left(), y), pos2(left.right(), y + 19. * u));
        let plot = Plot {
            metric: Metric::Pp,
            marks: false,
        };
        self.curve(ui, rect, facts, plot);
        y = self.judged(ui, left, rect.bottom(), facts);
        spot::mark(
            ui.ctx(),
            "profile.numbers",
            Rect::from_min_max(pos2(left.left(), start), pos2(left.right(), y)).expand(0.8 * u),
            Form::Upright,
        );
        let card = if stacked {
            Rect::from_min_size(pos2(area.left(), y + 2. * u), vec2(area.width(), 0.))
        } else {
            Rect::from_min_size(pos2(area.right() - side * u, start), vec2(side * u, 0.))
        };
        let bottom = self.statistics(ui, card, facts, true);
        y.max(bottom) + 2.4 * u
    }

    /// The choice of a period. It says the same everywhere it is.
    pub(super) fn periods(&mut self, ui: &Ui, right: Pos2, facts: &Facts<'_>, place: &str) {
        let names: Vec<_> = Period::ALL.iter().map(|p| words::period(*p)).collect();
        let now = facts.look.period;
        let at = Period::ALL.iter().position(|p| *p == now).unwrap_or(0);
        let id = Id::new("profile-period").with(place);
        if let Some(to) = segments(ui, id, right, facts, &names, at) {
            self.picked = None;
            self.more.remove(&List::Changes);
            self.push(Do::Look(Look {
                period: Period::ALL[to],
                ..facts.look
            }));
        }
    }

    /// The largest numbers, on one line or more. Returns their bottom.
    pub(super) fn numbers(
        &mut self,
        ui: &Ui,
        area: Rect,
        top: f32,
        facts: &Facts<'_>,
        small: bool,
    ) -> f32 {
        let u = facts.u;
        let aside = facts.look.layout == Layout::Card;
        let pp = 0;
        let order = if facts.look.performance_first {
            [pp, 1, 2]
        } else {
            [1, pp, 2]
        };
        let gap = if small { 3.2 } else { 5. } * u;
        let (mut x, mut y, mut tall) = (area.left(), top, 0f32);
        for (place, what) in order.into_iter().enumerate() {
            let size = match (aside, place, small) {
                (true, ..) => 2.8,
                (_, 0, false) => 4.4,
                (_, 0, true) => 3.6,
                (_, _, false) => 3.2,
                _ => 2.7,
            };
            let number = self.number(facts, what);
            let width = number.width(ui.ctx(), u, size);
            if aside {
                x = area.left() + (place % 2) as f32 * (area.width() + 2. * u) * 0.5;
                if place > 0 && place.is_multiple_of(2) {
                    y += tall + 1.4 * u;
                    tall = 0.;
                }
            } else if x + width > area.right() && x > area.left() {
                x = area.left();
                y += tall + 1.4 * u;
                tall = 0.;
            }
            let height = (1.9 + size * 1.15 + 2.) * u;
            let rect = Rect::from_min_size(pos2(x, y), vec2(width, height));
            self.show_number(ui, rect, facts, &number, size, what == pp);
            x += width + gap;
            tall = tall.max(height);
        }
        y + tall
    }

    fn number(&self, facts: &Facts<'_>, what: usize) -> Number {
        let report = facts.report;
        let has = report.pp > 0.;
        let period = facts.look.period;
        let of = |metric| {
            let value = report.value(metric, period).filter(|_| has);
            let change = report.change(metric, period);
            let (value, unit) = value.map_or(("-".into(), ""), |v| words::value(metric, v));
            let said = words::change(metric, change, period);
            Number {
                name: words::metric(metric),
                value,
                unit,
                change: if has { said } else { (None, String::new()) },
                tip: String::new(),
            }
        };
        match what {
            0 => Number {
                tip: self.counts(facts),
                ..of(Metric::Pp)
            },
            1 => Number {
                tip: tr("prof.rank_tip").into(),
                ..of(Metric::Rank)
            },
            _ => {
                let place = facts.cards.iter().filter(|c| c.pp > report.pp).count() + 1;
                Number {
                    name: tr("prof.local_rank"),
                    value: if has { format!("#{place}") } else { "-".into() },
                    unit: "",
                    change: (
                        None,
                        ritsu_lang::count("prof.of_profiles", facts.cards.len()),
                    ),
                    tip: tr("prof.local_tip").into(),
                }
            }
        }
    }
    /// What counts for the pp, in a few words.
    fn counts(&self, facts: &Facts<'_>) -> String {
        let counting = facts.report.counting;
        let maps = if counting.every_map {
            tr("prof.counts_all")
        } else {
            tr("prof.counts_ranked")
        };
        let assist = if counting.assist {
            tr("prof.counts_assist")
        } else {
            tr("prof.counts_no_assist")
        };
        format!("{maps} {assist}\n{}", tr("prof.counts_change"))
    }

    fn show_number(
        &mut self,
        ui: &Ui,
        rect: Rect,
        facts: &Facts<'_>,
        number: &Number,
        size: f32,
        pp: bool,
    ) {
        let u = facts.u;
        let p = ui.painter();
        let x = rect.left();
        let row = |y: f32| pos2(x, rect.top() + y * u);
        let small = Label::new(1.5 * u, SECONDARY);
        small.at(p, row(0.95), Align2::LEFT_CENTER, number.name);
        let y = 1.9 + size * 0.575;
        let value = Label::new(size * u, TEXT).bold().tabular();
        let end = value.at(p, row(y), Align2::LEFT_CENTER, &number.value);
        if !number.unit.is_empty() {
            let unit = Label::new(size * 0.55 * u, SECONDARY).bold();
            let at = pos2(end.right() + 0.4 * u, rect.top() + (y + size * 0.14) * u);
            unit.at(p, at, Align2::LEFT_CENTER, number.unit);
        }
        let y = 1.9 + size * 1.15 + 1.;
        said(p, row(y), rect.right() + 40. * u, u, 1.5, &number.change);
        let id = Id::new("profile-number").with(number.name);
        let hit = press_with(ui, id, &Panel::new(CONTROL), rect, Sense::CLICK);
        kit::tip(ui, &hit, u, &number.tip);
        if pp && hit.secondary {
            self.ask(ui.ctx(), menus::Subject::Counting);
        }
    }

    /// 300, 100, 50 and misses of every play, where they are known.
    fn judged(&self, ui: &Ui, area: Rect, top: f32, facts: &Facts<'_>) -> f32 {
        if facts.report.hits.iter().all(|n| *n == 0) {
            return top;
        }
        let u = facts.u;
        let inks = [
            Color32::from_rgb(110, 231, 200),
            Color32::from_rgb(164, 224, 90),
            Color32::from_rgb(102, 166, 255),
            Color32::from_rgb(255, 107, 107),
        ];
        let names = ["300", "100", "50", tr("prof.miss")];
        let mut x = area.left();
        for ((n, ink), name) in facts.report.hits.into_iter().zip(inks).zip(names) {
            let small = Label::new(1.5 * u, ink).bold();
            let large = Label::new(2.2 * u, TEXT).bold().tabular();
            let first = small.at(
                ui.painter(),
                pos2(x, top + 2.4 * u),
                Align2::LEFT_CENTER,
                name,
            );
            let at = pos2(x, top + 4.8 * u);
            let text = words::thousands(n);
            let second = large.at(ui.painter(), at, Align2::LEFT_CENTER, &text);
            x = first.right().max(second.right()) + 4. * u;
        }
        top + 6.2 * u
    }

    /// Names and values, one under the other. Returns the bottom.
    pub(super) fn statistics(&self, ui: &Ui, at: Rect, facts: &Facts<'_>, framed: bool) -> f32 {
        let u = facts.u;
        let r = facts.report;
        let n = r.entries.len();
        let dash = || "-".to_owned();
        let some = |text: String| if n > 0 { text } else { dash() };
        let struck = r.struck;
        let mut time = words::hours(r.seconds);
        if r.untimed > 0 && n > 0 {
            time = format!("≥ {time}");
        }
        let hit = if r.pp > 0. {
            words::percent(r.accuracy)
        } else {
            dash()
        };
        let mut rows = vec![
            (tr("prof.stats.ranked"), words::large(r.ranked_score)),
            (tr("prof.stats.hit"), hit),
            (
                tr("prof.stats.total_accuracy"),
                r.judged.map_or_else(dash, |v| words::percent(v * 100.)),
            ),
            (tr("prof.stats.plays"), words::whole(n as f64)),
            (tr("prof.stats.time"), some(time)),
            (tr("prof.stats.score"), words::large(r.total_score)),
            (tr("prof.stats.hits"), words::thousands(struck)),
            (
                tr("prof.stats.per_play"),
                some(words::whole(struck as f64 / n.max(1) as f64)),
            ),
            (
                tr("prof.stats.combo"),
                format!("{}x", words::whole(r.combo.into())),
            ),
        ];
        if !facts.judged {
            rows.remove(2);
        }
        let line = if framed { 3.4 } else { 3.05 } * u;
        let pad = if framed { vec2(2.2, 1.4) } else { vec2(0., 1.) } * u;
        let height = rows.len() as f32 * line + 2. * pad.y;
        let rect = Rect::from_min_size(at.min, vec2(at.width(), height));
        let p = ui.painter();
        if framed {
            Panel::new(facts.tone.surface)
                .rounded(u)
                .paint(p, Region::new(rect));
        } else {
            let ink = facts.tone.veil(31);
            p.hline(rect.x_range(), rect.top(), Stroke::new(1f32, ink));
        }
        for (i, (name, value)) in rows.iter().enumerate() {
            let y = rect.top() + pad.y + (i as f32 + 0.5) * line;
            let label = Label::new(1.6 * u, TEXT).bold().tabular();
            let right = pos2(rect.right() - pad.x, y);
            let left = label.at(p, right, Align2::RIGHT_CENTER, value).left();
            let name_label = Label::new(1.6 * u, SECONDARY);
            let at = pos2(rect.left() + pad.x, y);
            super::blocks::line(p, at, left - u, name_label, name);
        }
        rect.bottom()
    }

    /// Best grade on each beatmap, across the whole page.
    pub(super) fn grades(
        &self,
        ui: &Ui,
        view: Rect,
        area: Rect,
        top: f32,
        facts: &Facts<'_>,
    ) -> f32 {
        let u = facts.u;
        let bars = facts.look.grades == GradesView::Bars;
        let height = if bars { 16.2 } else { 8.9 } * u;
        let band = Rect::from_min_size(pos2(view.left(), top), vec2(view.width(), height));
        let p = ui.painter();
        p.rect_filled(band, 0., facts.tone.veil(10));
        let y = band.center().y;
        let title = Label::new(1.9 * u, TEXT).bold();
        title.at(
            p,
            pos2(area.left(), y - 1.1 * u),
            Align2::LEFT_CENTER,
            tr("prof.grades"),
        );
        let lead = if area.width() < 150. * u { 14. } else { 21. } * u;
        let small = Label::new(1.4 * u, SECONDARY);
        super::blocks::line(
            p,
            pos2(area.left(), y + 1.3 * u),
            area.left() + lead - u,
            small,
            tr("prof.grades_note"),
        );
        let room = area
            .with_min_x(area.left() + lead)
            .with_min_y(band.top() + 1.6 * u)
            .with_max_y(band.bottom() - 1.6 * u);
        self.grade_cells(ui, room, facts, 12);
        band.bottom()
    }

    /// `across` of them on a line. Returns the bottom.
    pub(super) fn grade_cells(&self, ui: &Ui, area: Rect, facts: &Facts<'_>, across: usize) -> f32 {
        let u = facts.u;
        let bars = facts.look.grades == GradesView::Bars;
        let across = if bars { 12 } else { across };
        let most = facts.report.grades.into_iter().max().unwrap_or(0).max(1) as f32;
        let wide = area.width() / across as f32;
        let height = if bars { area.height() } else { 5.7 * u };
        for (i, n) in facts.report.grades.into_iter().enumerate() {
            let min = pos2(
                area.left() + (i % across) as f32 * wide,
                area.top() + (i / across) as f32 * (height + 0.9 * u),
            );
            let cell = Rect::from_min_size(min, vec2(wide, height));
            let mut p = ui.painter().clone();
            if n == 0 {
                p.multiply_opacity(0.45);
            }
            let x = cell.center().x;
            let scale = (wide / (4.4 * u)).min(1.42) * u;
            let small = scale.min(1.2 * u);
            let label = Label::new(1.7 * u, TEXT).bold().tabular();
            let text = words::whole(n as f64);
            let place = |y: f32, u: f32| pos2(x - 1.8 * u, y);
            if bars {
                let y = cell.bottom() - 0.9 * small;
                crate::map_panel::grade_pill(&p, place(y, small), small, GRADES[i]);
                let foot = y - 1.5 * small;
                let room = foot - cell.top() - 2.7 * u;
                let tall = (n as f32 / most * room).max(0.2 * u);
                let bar = Rect::from_min_max(
                    pos2(x - (wide * 0.35).min(3. * u), foot - tall),
                    pos2(x + (wide * 0.35).min(3. * u), foot),
                );
                Panel::new(BLUE_BAR)
                    .corners([0.4 * u, 0.4 * u, 0., 0.])
                    .paint(&p, Region::new(bar));
                let at = pos2(x, bar.top() - 1.3 * u);
                label.at(&p, at, Align2::CENTER_CENTER, &text);
            } else {
                let y = cell.top() + 1.35 * u;
                crate::map_panel::grade_pill(&p, place(y, scale), scale, GRADES[i]);
                let at = pos2(x, cell.bottom() - 1.2 * u);
                label.at(&p, at, Align2::CENTER_CENTER, &text);
            }
            let id = Id::new("profile-grade").with(i);
            let hit = press_with(ui, id, &Panel::new(CONTROL), cell, Sense::HOVER);
            let grade = GRADES[i].trim_end_matches('H');
            let plain = ritsu_lang::count("prof.grade_tip", n);
            let mut text = plain.replace("{grade}", grade);
            if GRADES[i].ends_with('H') {
                text = format!("{text} {}", tr("prof.with_hidden"));
            }
            kit::tip(ui, &hit, u, &text);
        }
        let lines = 12_usize.div_ceil(across) as f32;
        area.top() + lines * height + (lines - 1.) * 0.9 * u
    }

    /// A value over the period, as a line or as bars.
    pub(super) fn curve(&mut self, ui: &Ui, rect: Rect, facts: &Facts<'_>, plot: Plot) {
        let u = facts.u;
        let period = facts.look.period;
        let points = match plot.metric {
            Metric::Plays | Metric::Time => {
                self.period_bars(ui, rect, facts, plot.metric);
                return;
            }
            metric => facts.report.curve(metric, period),
        };
        if points.len() < 2 || facts.report.entries.len() < 2 {
            Panel::new(facts.tone.surface)
                .rounded(u)
                .paint(ui.painter(), Region::new(rect));
            let text = if facts.reading && facts.report.entries.is_empty() {
                tr("prof.reading")
            } else {
                tr("prof.no_curve")
            };
            let label = Label::new(1.65 * u, SECONDARY);
            let cell = Region::new(rect).pad(2. * u);
            label.paint(ui.painter(), cell, Align2::CENTER_CENTER, text);
            return;
        }
        let accuracy = plot.metric == Metric::Accuracy;
        let (least, half) = if accuracy { (0.2, 0.1) } else { (4., 2.) };
        let mut low = points.iter().map(|p| p.1).fold(f64::MAX, f64::min);
        let mut high = points.iter().map(|p| p.1).fold(f64::MIN, f64::max);
        if high - low < least {
            low -= half;
            high += half;
        }
        let pad = (high - low) * 0.06;
        let (low, high) = (low - pad, high + pad);
        let step = nice(high - low);
        let inner = inside(rect, u);
        let report = facts.report;
        let span = report.span(period).max(1);
        let start = report.today - span.min(report.today);
        let turned = plot.metric == Metric::Rank;
        let y = |value: f64| {
            let part = ((value - low) / (high - low)) as f32;
            let part = if turned { part } else { 1. - part };
            egui::lerp(inner.y_range(), part)
        };
        let x = |day: u64| {
            let part = day.saturating_sub(start) as f32 / span as f32;
            egui::lerp(inner.x_range(), part)
        };
        let p = ui.painter();
        let mut tick = (low / step).ceil() * step;
        while tick < high {
            let text = match plot.metric {
                Metric::Accuracy if step < 0.1 => format!("{tick:.2}%"),
                Metric::Accuracy => format!("{tick:.1}%"),
                Metric::Rank => format!("#{}", words::whole(tick)),
                _ => words::whole(tick),
            };
            if tick >= 0. {
                level(p, inner, y(tick), u, &text);
            }
            tick += step;
        }
        let line: Vec<_> = points.iter().map(|p| pos2(x(p.0), y(p.1))).collect();
        let mut fill = egui::Mesh::default();
        let ink = GOLD.gamma_multiply(0.08);
        for (i, at) in line.iter().enumerate() {
            fill.colored_vertex(*at, ink);
            fill.colored_vertex(pos2(at.x, inner.bottom()), ink);
            if i > 0 {
                let n = 2 * i as u32;
                fill.add_triangle(n - 2, n - 1, n);
                fill.add_triangle(n - 1, n, n + 1);
            }
        }
        p.add(Shape::mesh(fill));
        p.add(Shape::line(line.clone(), Stroke::new(0.25 * u, GOLD)));
        let foot = inner.bottom() + 1.7 * u;
        let small = Label::new(1.4 * u, SECONDARY);
        let middle = words::short(start + span / 2);
        for (at, align, text) in [
            (inner.left(), Align2::LEFT_CENTER, words::short(start)),
            (inner.center().x, Align2::CENTER_CENTER, middle),
            (inner.right(), Align2::RIGHT_CENTER, tr("prof.today").into()),
        ] {
            small.at(p, pos2(at, foot), align, &text);
        }
        let near = |day: u64| {
            let at = points.partition_point(|p| p.0 < day).min(points.len() - 1);
            line[at]
        };
        let mut over = false;
        if plot.marks {
            let news: Vec<_> = report.news(period).into_iter().take(14).copied().collect();
            for event in news {
                let Some(place) = report.events.iter().position(|e| *e == event) else {
                    continue;
                };
                let at = near(event.day);
                let cell = Rect::from_center_size(at, Vec2::splat(2.4 * u));
                let round = Panel::new(CONTROL).rounded(1.2 * u);
                let id = Id::new("profile-mark").with(place);
                let hit = press_with(ui, id, &round, cell, Sense::click());
                let on = self.picked == Some(place);
                let size = if on { 0.7 } else { 0.55 } * u;
                p.circle_filled(at, size + 0.25 * u, GOLD);
                let light = if on { 1. } else { hit.hover };
                p.circle_filled(
                    at,
                    size,
                    facts.tone.back.lerp_to_gamma(Color32::WHITE, light),
                );
                hit.ring(p, round, cell, u);
                if hit.response.hovered() {
                    over = true;
                    let entry = &report.entries[event.entry];
                    let (title, text) = words::news(entry, facts, self, event.news);
                    bubble(ui.ctx(), at, u, &title, &text);
                }
                if hit.clicked {
                    self.picked = (!on).then_some(place);
                    let first = self.count(List::Changes, 6);
                    let listed = report.news(period).iter().take(first).any(|e| **e == event);
                    if !on && !listed {
                        self.more.insert(List::Changes, usize::MAX);
                    }
                }
            }
        }
        let zone = inner.expand2(vec2(0.8 * u, 0.));
        if !over && ui.rect_contains_pointer(zone) {
            let at = ui.input(|i| i.pointer.latest_pos()).unwrap_or_default();
            let part = ((at.x - inner.left()) / inner.width()).clamp(0., 1.);
            let day = start + (part * span as f32).round() as u64;
            let i = points.partition_point(|p| p.0 < day).min(points.len() - 1);
            let dot = line[i];
            let ink = facts.tone.veil(96);
            p.vline(dot.x, inner.y_range(), Stroke::new(1f32, ink));
            p.circle_filled(dot, 0.9 * u, facts.tone.back);
            p.circle_filled(dot, 0.6 * u, GOLD);
            let (value, unit) = words::value(plot.metric, points[i].1);
            let when = words::long(points[i].0, report.today);
            bubble(ui.ctx(), dot, u, &format!("{value}{unit}"), &when);
        }
    }

    /// The plays of the period: by day, by week, then by month.
    fn period_bars(&self, ui: &Ui, rect: Rect, facts: &Facts<'_>, metric: Metric) {
        let report = facts.report;
        let today = report.today;
        let span = report.span(facts.look.period);
        let start = today - span.min(today);
        let bars = match span {
            0..=14 => (start..=today)
                .map(|day| Bar {
                    name: words::long(day, today),
                    short: words::short(day),
                    from: day,
                    to: day + 1,
                })
                .collect(),
            15..=120 => weeks_until(start, today),
            _ => {
                let mut all = months(start, today);
                let extra = all.len().saturating_sub(13);
                if facts.look.period != Period::All {
                    all.drain(..extra);
                }
                all
            }
        };
        self.bars(ui, rect, facts, metric, &bars);
    }
    /// Every play since the first one, or as much as fits.
    pub(super) fn history_bars(&self, ui: &Ui, rect: Rect, facts: &Facts<'_>) {
        let today = facts.report.today;
        let first = facts.report.days.first().map_or(today, |day| day.day);
        let (mut bars, most) = if facts.look.weekly {
            (weeks_until(first, today), 52)
        } else {
            (months(first, today), 18)
        };
        let extra = bars.len().saturating_sub(most);
        bars.drain(..extra);
        self.bars(ui, rect, facts, Metric::Plays, &bars);
    }

    fn bars(&self, ui: &Ui, rect: Rect, facts: &Facts<'_>, metric: Metric, bars: &[Bar]) {
        let u = facts.u;
        let inner = inside(rect, u);
        let timed = metric == Metric::Time;
        let known: Vec<_> = bars
            .iter()
            .map(|bar| facts.report.between(bar.from, bar.to))
            .collect();
        let of = |(plays, seconds): (usize, f64)| {
            if timed { seconds / 3600. } else { plays as f64 }
        };
        let most = known.iter().map(|k| of(*k)).fold(1., f64::max);
        let step = if timed {
            nice(most)
        } else {
            nice(most).max(1.)
        };
        let top = (most / step).ceil() * step;
        let y = |value: f64| inner.bottom() - (value / top) as f32 * inner.height();
        let p = ui.painter();
        for i in 0..=(top / step).round() as usize {
            let value = step * i as f64;
            let text = if timed {
                format!("{}h", (value * 10.).round() / 10.)
            } else {
                words::whole(value)
            };
            level(p, inner, y(value), u, &text);
        }
        let pitch = inner.width() / bars.len().max(1) as f32;
        let every = bars.len().div_ceil(LABELS).max(1);
        let small = Label::new(1.4 * u, SECONDARY);
        for (i, (bar, known)) in bars.iter().zip(known).enumerate() {
            let x = inner.left() + (i as f32 + 0.5) * pitch;
            let half = ((pitch - 0.3 * u) * 0.5).min(1.8 * u);
            let column = Rect::from_min_max(
                pos2(x - half, y(of(known)).min(inner.bottom() - 0.2 * u)),
                pos2(x + half, inner.bottom()),
            );
            let whole = inner
                .with_min_x(x - pitch * 0.5)
                .with_max_x(x + pitch * 0.5);
            let over = ui.rect_contains_pointer(whole);
            let ink = if over {
                Color32::from_rgb(195, 223, 255)
            } else {
                BLUE_BAR
            };
            let round = (0.4 * u).min(half);
            Panel::new(ink)
                .corners([round, round, 0., 0.])
                .paint(p, Region::new(column));
            if (bars.len() - 1 - i).is_multiple_of(every) {
                let at = pos2(x, inner.bottom() + 1.7 * u);
                small.at(p, at, Align2::CENTER_CENTER, &bar.short);
            }
            if over {
                let plays = ritsu_lang::count("prof.plays_n", known.0);
                let text = format!("{plays} · {}", words::hours(known.1));
                bubble(ui.ctx(), column.center_top(), u, &bar.name, &text);
            }
        }
    }
}

struct Number {
    name: &'static str,
    value: String,
    unit: &'static str,
    change: (Option<(String, Color32)>, String),
    tip: String,
}
impl Number {
    fn width(&self, ctx: &Context, u: f32, size: f32) -> f32 {
        let small = Label::new(1.5 * u, SECONDARY);
        let value = Label::new(size * u, TEXT).bold().tabular();
        let unit = Label::new(size * 0.55 * u, SECONDARY).bold();
        let value = value.measure(ctx, &self.value).x + unit.measure(ctx, self.unit).x;
        let change = said_width(ctx, u, 1.5, &self.change);
        let name = small.measure(ctx, self.name).x;
        (value + 0.4 * u).max(name).max(change)
    }
}

/// How a number changed. Returns where it ends.
pub(super) fn said(
    p: &egui::Painter,
    at: Pos2,
    right: f32,
    u: f32,
    size: f32,
    change: &(Option<(String, Color32)>, String),
) -> f32 {
    let mut x = at.x;
    let label = Label::new(size * u, SECONDARY);
    if let Some((text, ink)) = &change.0 {
        x = super::blocks::line(p, at, right, label.bold().ink(*ink), text) + 0.5 * u;
    }
    super::blocks::line(p, pos2(x, at.y), right, label, &change.1)
}
fn said_width(
    ctx: &Context,
    u: f32,
    size: f32,
    change: &(Option<(String, Color32)>, String),
) -> f32 {
    let label = Label::new(size * u, SECONDARY);
    let first = change.0.as_ref();
    let first = first.map_or(0., |c| label.bold().measure(ctx, &c.0).x + 0.5 * u);
    first + label.measure(ctx, &change.1).x
}

/// Where the values are: names on the left and under.
fn inside(rect: Rect, u: f32) -> Rect {
    Rect::from_min_max(
        rect.min + vec2(6.4 * u, 0.6 * u),
        rect.max - vec2(0.6 * u, 2.8 * u),
    )
}
fn level(p: &egui::Painter, inner: Rect, y: f32, u: f32, text: &str) {
    let ink = veil(BACK, 20);
    p.hline(inner.x_range(), y, Stroke::new(1f32, ink));
    let label = Label::new(1.4 * u, SECONDARY).tabular();
    label.at(
        p,
        pos2(inner.left() - 0.8 * u, y),
        Align2::RIGHT_CENTER,
        text,
    );
}

/// Weeks that end today.
fn weeks_until(first: u64, today: u64) -> Vec<Bar> {
    let mut bars = vec![];
    let mut to = today + 1;
    while to > first {
        let from = to.saturating_sub(7);
        let last = if to > today {
            tr("prof.today").to_owned()
        } else {
            words::short(to - 1)
        };
        bars.push(Bar {
            name: fill(
                "prof.from_to",
                &[("from", &words::short(from)), ("to", &last)],
            ),
            short: words::short(from),
            from,
            to,
        });
        to = from;
    }
    bars.reverse();
    bars
}
fn months(first: u64, today: u64) -> Vec<Bar> {
    let starts = calendar::months(first, today);
    let ends = starts.iter().skip(1).copied().chain([today + 1]);
    starts
        .iter()
        .zip(ends)
        .map(|(from, to)| Bar {
            name: words::month(*from),
            short: words::short_month(*from).into(),
            from: *from,
            to,
        })
        .collect()
}
