//! Under the columns: the chosen mods, what they change, and whether the play
//! counts. With a mod under the pointer, what it would change.
use super::{
    Facts, Screen, about,
    list::{self, DARK},
    slanted,
};
use crate::{
    chips::Chip,
    song_select::stats::{self, DOWN, UP},
};
use egui::{Align2, Color32, Id, Rect, Sense, Stroke, Ui, pos2, vec2};
use ritsu_contracts::{
    Difficulty,
    picked::Picked,
    song_select::{ACCURACIES, Changes, Insight},
};
use ritsu_framework::ui::spot::{self, Form};
use ritsu_framework::ui::{
    Label, Panel, Region,
    colors::*,
    cue::{self, Cue, Voice},
    drawing,
    kit::{self},
    motion, press_with,
};
use ritsu_lang::{fill, tr};
use std::cmp::Ordering;

/// While a mod is only looked at.
const LOOKING: Color32 = Color32::from_rgb(53, 49, 74);
const YES: Color32 = Color32::from_rgb(179, 255, 102);
const NO: Color32 = Color32::from_rgb(255, 157, 77);
/// More, then less, of what is neither harder nor easier.
const MORE: Color32 = GOLD;
const LESS: Color32 = Color32::from_rgb(143, 192, 251);

/// What a choice of mods makes of the beatmap.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Values {
    d: Difficulty,
    rate: f64,
    pp: Option<f64>,
    score: f64,
}

/// The last numbers, for the time it takes to work out the next ones.
pub(super) struct Kept {
    map: usize,
    from: Values,
    to: Values,
}

fn at_98(pp: Option<[f64; 4]>) -> Option<f64> {
    let index = ACCURACIES.iter().position(|a| *a == 98.)?;
    Some(pp?[index])
}

impl Values {
    fn plain(insight: &Insight) -> Self {
        Self {
            d: insight.plain,
            rate: 1.,
            pp: at_98(insight.plain_pp),
            score: 1.,
        }
    }
    fn now(insight: &Insight, picked: &Picked) -> Self {
        Self {
            d: insight.now,
            rate: picked.rate(),
            pp: at_98(insight.pp),
            score: insight.multiplier,
        }
    }
}

/// One value: its name, then the pieces of its text.
struct Cell {
    name: String,
    text: Vec<(String, Color32)>,
    least: f32,
}

struct Change<'a> {
    hard: bool,
    changes: Changes,
    write: &'a dyn Fn(f64) -> String,
}

impl Change<'_> {
    fn text(&self, from: f64, to: f64) -> Vec<(String, Color32)> {
        let same = (self.write)(from) == (self.write)(to);
        let change = if same {
            Ordering::Equal
        } else {
            to.total_cmp(&from)
        };
        let mut text = stats::pieces(from, to, change, self.changes, self.write);
        let ink = match (change, self.hard) {
            (Ordering::Equal, _) => return text,
            (Ordering::Greater, true) => UP,
            (Ordering::Less, true) => DOWN,
            (Ordering::Greater, false) => MORE,
            (Ordering::Less, false) => LESS,
        };
        for piece in &mut text {
            if piece.1 != SECONDARY {
                piece.1 = ink;
            }
        }
        text
    }
}

/// How much room the numbers take, from the most to the least.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fit {
    gap: f32,
    pad: f32,
    /// The second line of the last block.
    line: bool,
    /// Values before the change.
    before: bool,
    /// Circle size and the like.
    stats: bool,
}
const FITS: [Fit; 4] = [
    Fit {
        gap: 2.6,
        pad: 3.2,
        line: true,
        before: true,
        stats: true,
    },
    Fit {
        gap: 1.7,
        pad: 2.4,
        line: false,
        before: true,
        stats: true,
    },
    Fit {
        gap: 1.7,
        pad: 2.4,
        line: false,
        before: false,
        stats: true,
    },
    Fit {
        gap: 1.5,
        pad: 2.2,
        line: false,
        before: false,
        stats: false,
    },
];
/// Kept for the chosen mods.
const CHOSEN: f32 = 24.;
/// Between two blocks.
const APART: f32 = 0.6;

impl Fit {
    fn least(self, wide: f32, short: f32) -> f32 {
        if self.before { wide } else { short }
    }
    /// Width of the numbers, in units, for this many statistics.
    fn width(self, stats: usize) -> f32 {
        let block = |least: f32, cells: usize| {
            least + cells.saturating_sub(1) as f32 * self.gap + 2. * self.pad + APART
        };
        let stats = if self.stats && stats > 0 {
            block(self.least(8.6, 4.6) * stats as f32, stats)
        } else {
            0.
        };
        block(self.least(30.4, 17.4), 3) + stats + block(self.least(21.8, 13.6), 2)
    }
    fn status(self) -> f32 {
        if self.line { 23.9 } else { 17.4 }
    }
    fn choose(width: f32, stats: usize) -> Self {
        let room = |fit: &&Self| width - fit.width(stats) - fit.status() >= CHOSEN;
        *FITS.iter().find(room).unwrap_or(&FITS[FITS.len() - 1])
    }
}

impl Screen {
    pub(super) fn effects(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        u: f32,
        facts: &Facts<'_>,
        now: &mut Picked,
    ) {
        let looked = self.peek.as_ref().map(|peek| &peek.next);
        let (from, to, picked) = if let Some(next) = looked {
            let from = facts.insight.map(|i| Values::now(i, now));
            (from, self.insight.as_deref(), next)
        } else if self.draft.is_some() || *now != facts.picked {
            let from = facts.insight.map(|i| Values::plain(i));
            (from, self.insight.as_deref(), &*now)
        } else {
            let known = facts.insight.map(|i| &**i);
            (known.map(Values::plain), known, &*now)
        };
        let fresh = from.zip(to.map(|insight| Values::now(insight, picked)));
        let row = facts.map.map(|(row, _)| row);
        if let (Some((from, to)), Some(map)) = (fresh, row) {
            self.kept = Some(Kept { map, from, to });
        }
        // Another choice may list the beatmaps again, without one for a moment.
        let values = self.kept.as_ref();
        let values = values.filter(|kept| row.is_none_or(|row| row == kept.map));
        spot::mark(ui.ctx(), "mods.effects", slanted(rect), Form::Leaning);
        let id = Id::new("mods-numbers");
        let late = if fresh.is_some() { 0. } else { 0.15 };
        let ink = if fresh.is_some() { 1. } else { 0.5 };
        let ink = motion::animate(ui.ctx(), id, ink, late, 0.12, |t| t);

        let count = values.map_or(0, |kept| {
            stats::stats(now.mode(), &kept.from.d, &kept.to.d).len()
        });
        let shown = facts.look.mod_effects;
        let units = rect.width() / u;
        let fit = if shown {
            Fit::choose(units, if values.is_some() { count } else { 4 })
        } else {
            FITS[usize::from(units < CHOSEN + FITS[0].status())]
        };
        let looking = self.peek.is_some();
        let fill = if looking { LOOKING } else { RAISED };

        let mut right = rect.right();
        right = status(ui, rect, right, u, fit, facts, picked) - APART * u;
        if shown {
            let changes = if fit.before {
                facts.look.changes
            } else {
                Changes::Colour
            };
            let blocks = numbers(ui.ctx(), now, values, facts, fit, changes);
            for cells in blocks.iter().rev() {
                right = block(ui, rect, right, u, fit, fill, ink, cells) - APART * u;
            }
        }
        let area = rect.with_max_x(right);
        if area.width() < 6. * u {
            return;
        }
        // It comes from outside the window.
        let whole = slanted(area.with_min_x(area.left() - 9. * u));
        Panel::new(fill)
            .rounded(0.6 * u)
            .slanted()
            .paint(ui.painter(), Region::new(whole));
        let inner = area
            .with_max_x(area.right() - 1.8 * u)
            .shrink2(vec2(0., 1.1 * u));
        if looking {
            self.looked(ui, inner, u, now);
        } else if now.is_empty() {
            let label = Label::new(1.55 * u, SECONDARY);
            lines(ui, inner, label, tr("mods.hint"), 1.9 * u, 3);
        } else {
            self.chosen(ui, inner, u, now);
        }
    }

    /// The mod under the pointer and what it does.
    fn looked(&self, ui: &Ui, area: Rect, u: f32, now: &Picked) {
        let Some(peek) = &self.peek else { return };
        let p = ui.painter();
        let y = area.top() + 1.1 * u;
        let text = about::label(&peek.next, peek.code);
        let x = Chip::new(ui.ctx(), u, &text).paint(p, area.left(), y) + 1. * u;
        let name = [("name", &about::name(peek.code) as &dyn std::fmt::Display)];
        let title = if peek.on {
            fill("mods.without", &name)
        } else {
            fill("mods.with", &name)
        };
        let cell = Rect::from_x_y_ranges(x..=area.right(), y - 1.2 * u..=y + 1.2 * u);
        let label = Label::new(1.65 * u, TEXT).bold();
        let right = label
            .paint(p, Region::new(cell), Align2::LEFT_CENTER, &title)
            .right();
        if let Some(origin) = about::origin(peek.code)
            && right + 2.4 * u < area.right()
        {
            origin.icon(p, pos2(right + 1.6 * u, y), u, 0.);
            let words = Label::new(1.15 * u, origin.color()).bold();
            let start = right + 2.8 * u;
            if start + words.measure(ui.ctx(), &origin.words()).x < area.right() {
                words.at(p, pos2(start, y), Align2::LEFT_CENTER, &origin.words());
            }
        }
        let rest = area.with_min_y(area.top() + 2.6 * u);
        let replaced = if peek.on {
            vec![]
        } else {
            now.replaced(peek.code)
        };
        let alone = replaced.is_empty() && (peek.on || about::note(peek.code).is_none());
        let most = if alone { 2 } else { 1 };
        let label = Label::new(1.4 * u, Color32::from_rgb(217, 212, 238));
        lines(
            ui,
            rest,
            label,
            &about::about(now.mode(), peek.code),
            1.8 * u,
            most,
        );
        let note = about::note(peek.code).filter(|_| !peek.on);
        if !replaced.is_empty() || note.is_some() {
            let text = if replaced.is_empty() {
                note.unwrap_or_default().to_owned()
            } else {
                fill("mods.replaces", &[("mods", &list::names(&replaced))])
            };
            let last = rest.with_min_y(rest.bottom() - 1.8 * u);
            let label = Label::new(1.4 * u, GOLD).bold();
            label.paint(p, Region::new(last), Align2::LEFT_CENTER, &text);
        }
    }

    /// Every chosen mod: its settings behind it, and a cross to remove it.
    fn chosen(&mut self, ui: &mut Ui, area: Rect, u: f32, now: &mut Picked) {
        let codes = now.codes();
        let ctx = &ui.ctx().clone();
        let label = Label::new(1.45 * u, TEXT).bold();
        // Its label, the width of it, then of the whole.
        let size = |code: &'static str, tight: usize| {
            let (text, chip) = list::chip(ui, now, code, u, tight == 2);
            let name = if tight == 0 {
                label.measure(ctx, about::name(code)).x + 0.7 * u
            } else {
                0.
            };
            (code, text, chip, 0.8 * u + chip + name + 3.1 * u)
        };
        let gap = 0.5 * u;
        // With their names, then their labels alone, then only the icons.
        let fit = |tight: usize| {
            let tags: Vec<_> = codes.iter().map(|code| size(code, tight)).collect();
            let widths: Vec<_> = tags.iter().map(|tag| tag.3).collect();
            let rows = if tight == 0 { 1 } else { 2 };
            let places = pack(&widths, area.width(), gap, rows, 3.4 * u);
            (tight, tags, places)
        };
        let first = usize::from(codes.len() > 4);
        let whole = |fit: &(usize, Vec<_>, Vec<_>)| fit.2.len() == codes.len();
        let found = (first..2).map(fit).find(whole);
        let (tight, tags, places) = found.unwrap_or_else(|| fit(2));
        let left_out = codes.len() - places.len();
        let height = if tight == 0 { 3.4 } else { 3. } * u;
        let rows = places.last().map_or(1, |place| place.1 + 1) as f32;
        let total = rows * height + (rows - 1.) * gap;
        let top = area.center().y - 0.5 * total;
        let mut end = pos2(area.left(), top + 0.5 * height);
        for ((code, text, chip, width), (x, row)) in tags.into_iter().zip(places) {
            let corner = pos2(area.left() + x, top + row as f32 * (height + gap));
            let rect = Rect::from_min_size(corner, vec2(width, height));
            end = pos2(rect.right() + gap, rect.center().y);
            let split = rect.right() - 2.6 * u;
            let body = rect.with_max_x(split);
            let cross = rect.with_min_x(split);
            let shape = Panel::new(CONTROL).rounded(0.7 * u);
            let able = now.customisable(code);
            let sense = if able { Sense::click() } else { Sense::hover() };
            let id = Id::new(("mod-tag", code));
            let hit = press_with(ui, id, &shape, body, sense);
            let out = press_with(ui, id.with("out"), &shape, cross, Sense::click());
            cue::voice(ctx, out.response.id, Voice(Some(Cue::Hover), None));
            let p = ui.painter();
            let light = if able { hit.hover } else { 0. };
            Panel::new(CONTROL.lerp_to_gamma(HOVER, light))
                .rounded(0.7 * u)
                .paint(p, Region::new(rect));
            let y = rect.center().y;
            let mark = Chip::new(ctx, u, &text);
            let mark = if tight == 2 { mark.small() } else { mark };
            let start = mark.paint(p, rect.left() + 0.8 * u, y);
            if now.changed(code) {
                let at = pos2(rect.left() + 0.8 * u + chip, y - 1.1 * u);
                p.circle(at, 0.4 * u, GOLD, Stroke::new(0.2 * u, DARK));
            }
            if tight == 0 {
                let at = pos2(start + 0.7 * u, y);
                label.at(p, at, Align2::LEFT_CENTER, about::name(code));
            }
            let ink = SECONDARY.lerp_to_gamma(TEXT, out.hover);
            drawing::CROSS.paint(p, pos2(cross.center().x, y), 1.4 * u, ink, 0.);
            hit.ring(p, shape, body, u);
            out.ring(p, shape, cross, u);
            let name = [("name", &about::name(code) as &dyn std::fmt::Display)];
            if able {
                kit::tip(ui, &hit, u, &fill("mods.show_settings", &name));
            } else {
                kit::tip(ui, &hit, u, about::name(code));
            }
            kit::tip(ui, &out, u, &fill("mods.remove", &name));
            if able && hit.clicked {
                self.open_settings(ctx, Some(code));
            }
            if out.clicked {
                now.toggle(code);
                cue::play(ctx, Cue::Off);
            }
        }
        if left_out > 0 {
            let label = Label::new(1.5 * u, TEXT).bold();
            let text = format!("+{left_out}");
            label.at(ui.painter(), end, Align2::LEFT_CENTER, &text);
        }
    }
}

/// Left side and row of each width, for as many as there is room. When some are
/// left out, `more` is kept free for their number.
fn pack(widths: &[f32], room: f32, gap: f32, rows: usize, more: f32) -> Vec<(f32, usize)> {
    let mut places = Vec::new();
    let (mut x, mut row) = (0., 0);
    for (i, width) in widths.iter().enumerate() {
        if x > 0. && x + width > room && row + 1 < rows {
            (x, row) = (0., row + 1);
        }
        let last = i + 1 == widths.len() || row + 1 < rows;
        if x + width > room - if last { 0. } else { more } {
            break;
        }
        places.push((x, row));
        x += width + gap;
    }
    places
}

/// Two or three groups of values that belong together.
fn numbers(
    ctx: &egui::Context,
    now: &Picked,
    values: Option<&Kept>,
    facts: &Facts<'_>,
    fit: Fit,
    changes: Changes,
) -> Vec<Vec<Cell>> {
    let none = || vec![("—".to_owned(), SECONDARY)];
    let cell = |name: &str, wide: f32, short: f32, text| Cell {
        name: name.into(),
        text,
        least: fit.least(wide, short),
    };
    let text = |hard, write: &dyn Fn(f64) -> String, pick: &dyn Fn(&Values) -> Option<f64>| {
        let change = Change {
            hard,
            changes,
            write,
        };
        let pair = values.and_then(|kept| Some((pick(&kept.from), pick(&kept.to)?)));
        match pair {
            Some((Some(from), to)) => change.text(from, to),
            Some((None, to)) => change.text(to, to),
            None => none(),
        }
    };
    let length = facts.map.map_or(0., |(_, map)| map.duration_ms);
    let two = |v: f64| format!("{v:.2}");
    let round = |v: f64| format!("{v:.0}");
    let times = |v: f64| format!("{v:.2}×");
    let mut blocks = vec![vec![
        cell(
            tr("mods.stars"),
            10.8,
            5.6,
            text(true, &two, &|v| Some(v.d.stars)),
        ),
        cell("BPM", 9.2, 5., text(true, &round, &|v| Some(v.d.bpm))),
        cell(
            tr("mods.length"),
            10.4,
            6.8,
            text(false, &stats::time, &|v| Some(length / v.rate.max(0.01))),
        ),
    ]];
    if fit.stats {
        let list = values.map_or(vec![], |kept| {
            stats::stats(now.mode(), &kept.from.d, &kept.to.d)
        });
        let label = Label::new(1.4, TEXT);
        let fits = |name| label.measure(ctx, name).x <= 9.4;
        let whole = fit.line && list.iter().all(|stat| fits(stat.kind.name()));
        let cells: Vec<_> = list
            .iter()
            .map(|stat| {
                // Red and green, as in Song Select.
                let name = if whole {
                    stat.kind.name()
                } else {
                    stat.kind.short()
                };
                cell(name, 8.6, 4.6, stat.pieces(changes))
            })
            .collect();
        if !cells.is_empty() {
            blocks.push(cells);
        }
    }
    blocks.push(vec![
        cell(tr("mods.pp_at"), 9.2, 7.2, text(false, &round, &|v| v.pp)),
        cell(
            tr("mods.score"),
            12.6,
            6.4,
            text(false, &times, &|v| Some(v.score)),
        ),
    ]);
    blocks
}

/// Drawn from its right side. Returns its left side.
#[allow(clippy::too_many_arguments)]
fn block(
    ui: &Ui,
    rect: Rect,
    right: f32,
    u: f32,
    fit: Fit,
    fill: Color32,
    ink: f32,
    cells: &[Cell],
) -> f32 {
    let ctx = ui.ctx();
    let name = Label::new(1.4 * u, SECONDARY);
    let value = Label::new(2. * u, TEXT).bold().tabular();
    let small = Label::new(1.6 * u, TEXT).tabular();
    let label = |(_, color): &(String, Color32)| if *color == SECONDARY { small } else { value };
    let gap = 0.5 * u;
    let width = |cell: &Cell| {
        let pieces: f32 = cell
            .text
            .iter()
            .map(|piece| label(piece).measure(ctx, &piece.0).x + gap)
            .sum();
        let words = name.measure(ctx, &cell.name).x;
        (pieces - gap).max(words).max(cell.least * u)
    };
    let widths: Vec<_> = cells.iter().map(width).collect();
    let gaps = cells.len().saturating_sub(1) as f32 * fit.gap * u;
    let whole = widths.iter().sum::<f32>() + gaps + 2. * fit.pad * u;
    let area = rect.with_max_x(right).with_min_x(right - whole);
    let mut p = ui.painter().clone();
    Panel::new(fill)
        .rounded(0.6 * u)
        .slanted()
        .paint(&p, Region::new(slanted(area)));
    let mut x = area.left() + fit.pad * u;
    let y = area.center().y;
    for (cell, width) in cells.iter().zip(widths) {
        name.at(&p, pos2(x, y - 1.35 * u), Align2::LEFT_CENTER, &cell.name);
        let mut at = x;
        p.set_opacity(ui.painter().opacity() * ink);
        for piece in &cell.text {
            let label = label(piece).ink(piece.1);
            at = label
                .at(&p, pos2(at, y + 1.2 * u), Align2::LEFT_CENTER, &piece.0)
                .right()
                + gap;
        }
        p.set_opacity(ui.painter().opacity());
        x += width + fit.gap * u;
    }
    area.left()
}

/// Whether a play with these mods gives local pp. Returns its left side.
fn status(
    ui: &Ui,
    rect: Rect,
    right: f32,
    u: f32,
    fit: Fit,
    facts: &Facts<'_>,
    picked: &Picked,
) -> f32 {
    let (blocked, line) = why_not(facts, picked);
    let area = rect.with_max_x(right).with_min_x(right - fit.status() * u);
    let id = Id::new("mods-status");
    let hit = press_with(ui, id, &Panel::new(YES), area, Sense::hover());
    let off = motion::toggle(ui.ctx(), id.with("off"), blocked, 0.15);
    let p = ui.painter();
    Panel::new(YES.lerp_to_gamma(NO, off))
        .rounded(0.6 * u)
        .slanted()
        .paint(p, Region::new(slanted(area)));
    let ink = Color32::from_rgb(21, 36, 10).lerp_to_gamma(Color32::from_rgb(43, 20, 4), off);
    let icon = if blocked {
        drawing::CROSS
    } else {
        drawing::CHECK
    };
    let y = area.center().y;
    let left = area.left() + 1.9 * u;
    icon.paint(p, pos2(left + 1.2 * u, y), 2.4 * u, ink, 0.);
    let title = if blocked {
        tr("mods.no_local_pp")
    } else {
        tr("mods.local_pp")
    };
    let words = area
        .with_min_x(left + 3.4 * u)
        .with_max_x(area.right() - 1.2 * u);
    let cell = |y: f32| {
        Region::new(Rect::from_x_y_ranges(
            words.x_range(),
            y - 1.5 * u..=y + 1.5 * u,
        ))
    };
    let big = Label::new(if fit.line { 2.1 } else { 1.9 } * u, ink).weight(800);
    if fit.line {
        big.paint(p, cell(y - 1. * u), Align2::LEFT_CENTER, title);
        let small = Label::new(1.25 * u, ink).bold();
        small.paint(p, cell(y + 1.3 * u), Align2::LEFT_CENTER, &line);
    } else {
        big.paint(p, cell(y), Align2::LEFT_CENTER, title);
    }
    kit::tip(ui, &hit, u, &line);
    area.left()
}

fn why_not(facts: &Facts<'_>, picked: &Picked) -> (bool, String) {
    let codes = match picked {
        Picked::Standard(config) => facts.book.mods_without_pp(config),
        Picked::Flags { .. } => vec![],
    };
    if !codes.is_empty() {
        let mods = codes.join(", ");
        return (true, fill("mods.because", &[("mods", &mods)]));
    }
    let status = facts.map.and_then(|(_, map)| map.catalogue.status);
    if facts.book.ranked_only && !matches!(status, Some(1 | 2)) {
        return (true, tr("mods.unranked_map").into());
    }
    (false, tr("mods.counts").into())
}

/// Several lines from the top, the last one cut if there is more.
fn lines(ui: &Ui, area: Rect, label: Label, text: &str, height: f32, most: usize) {
    let all = label.lines(ui.ctx(), text, area.width());
    let fits = ((area.height() / height + 0.01) as usize).min(most).max(1);
    for (i, line) in all.iter().take(fits).enumerate() {
        let top = area.top() + i as f32 * height;
        let cell = Rect::from_x_y_ranges(area.x_range(), top..=top + height);
        // Whatever remains, on the last one.
        let rest = (i + 1 == fits && all.len() > fits).then(|| all[i..].join(" "));
        let line = rest.as_deref().unwrap_or(line);
        label.paint(ui.painter(), Region::new(cell), Align2::LEFT_CENTER, line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_numbers_leave_room_for_the_chosen_mods() {
        // 1920×1080, 1024×768, then a window taller than wide.
        for (width, fit) in [(186., 0), (138., 2), (90., 3)] {
            let chosen = Fit::choose(width, 4);
            assert_eq!(chosen, FITS[fit], "{width}");
            assert!(width - chosen.width(4) - chosen.status() >= 14., "{width}");
        }
        assert!(Fit::choose(150., 2).before);
    }

    #[test]
    fn chosen_mods_fill_their_lines_then_are_counted() {
        let places = |n: usize| pack(&vec![10.; n], 34., 1., 2, 4.);
        assert_eq!(places(3), [(0., 0), (11., 0), (22., 0)]);
        assert_eq!(places(6).last(), Some(&(22., 1)));
        // The seventh leaves the place of the sixth to "+2".
        assert_eq!(places(7).len(), 5);
        assert!(pack(&[40.], 34., 1., 2, 4.).is_empty());
    }

    #[test]
    fn harder_is_red_and_longer_is_gold() {
        let write = |v: f64| format!("{v:.1}");
        let text = |hard, from, to| {
            let change = Change {
                hard,
                changes: Changes::Both,
                write: &write,
            };
            change.text(from, to)
        };
        assert_eq!(text(true, 5., 6.).last(), Some(&("6.0".into(), UP)));
        assert_eq!(text(true, 5., 4.).last(), Some(&("4.0".into(), DOWN)));
        assert_eq!(text(false, 5., 6.).last(), Some(&("6.0".into(), MORE)));
        assert_eq!(text(false, 5., 4.).last(), Some(&("4.0".into(), LESS)));
        assert_eq!(text(false, 5., 5.01).len(), 1, "too little to read");
    }
}
