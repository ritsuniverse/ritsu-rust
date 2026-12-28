//! Scores of the local profiles on the selected difficulty.
use super::{
    Choice, Scene,
    draw::{BLOCK, DARK, line, slanted},
    stats,
};
use crate::{chips::Chips, map_panel::grade_pill, sorting::Sorting};
use egui::{Align2, Color32, Id, Rect, Sense, Ui, pos2, vec2};
use ritsu_contracts::song_select::{Look, Score, ScoreSort};
use ritsu_framework::ui::{
    Gradient, Label, Panel, Region,
    colors::*,
    cue::{self, Cue, Voice},
    kit::{self, Scroll, Select},
    motion, press, press_with,
};
use ritsu_lang::tr;

const TABS: f32 = 3.4;
pub(crate) const ROW: f32 = 5.2;
pub(crate) const PITCH: f32 = 5.6;

/// The row of tabs. Returns where the rest goes.
pub(super) fn tabs(
    ui: &Ui,
    area: Rect,
    scene: &Scene<'_>,
    details: &mut bool,
) -> (Rect, Option<Look>) {
    let u = scene.u;
    let p = ui.painter();
    let row = area.with_max_y(area.top() + TABS * u);
    let body = area.with_min_y(row.bottom() + 0.8 * u);
    let label = Label::new(1.7 * u, TEXT);
    let mut x = row.left() + 1.6 * u;
    let names = [
        (false, "ranking", tr("select.ranking")),
        (true, "details", tr("select.details")),
    ];
    for (value, key, name) in names {
        let width = label.measure(ui.ctx(), name).x + 5.2 * u;
        let cell = Rect::from_min_size(pos2(x, row.top()), vec2(width, row.height()));
        x = cell.right() + 0.6 * u;
        let on = *details == value;
        let shape = Panel::new(DARK).rounded(0.6 * u).slanted();
        let hit = press(ui, Id::new(("song-tab", key)), &shape, slanted(cell));
        let voice = Voice(Some(Cue::HoverButton), Some(Cue::Tab));
        cue::voice(ui.ctx(), hit.response.id, voice);
        let fill = if on {
            CONTROL
        } else {
            DARK.lerp_to_gamma(CONTROL, 0.6 * hit.hover)
        };
        tab(p, cell, fill, on, u);
        label.at(p, cell.center(), Align2::CENTER_CENTER, name);
        hit.ring(p, shape, slanted(cell), u);
        if hit.clicked {
            *details = value;
        }
    }
    if *details {
        return (body, None);
    }

    // Whose scores, in which order, and with which mods.
    let mut look = *scene.look;
    let room = row.right() - x;
    let same = tr("select.same_mods");
    let small = Label::new(1.5 * u, TEXT);
    let names = [tr("select.current_profile"), tr("select.all_profiles")];
    let shown = Label::new(1.6 * u, TEXT).measure(ui.ctx(), names[usize::from(look.all_profiles)]);
    let mut widths = [
        (shown.x + 4.8 * u).max(13.6 * u),
        18.9 * u,
        small.measure(ui.ctx(), same).x + 2.4 * u,
    ];
    let wanted: f32 = widths.iter().sum::<f32>() + u;
    if wanted > room {
        widths[1] -= 5.4 * u;
        let wanted: f32 = widths.iter().sum::<f32>() + u;
        let part = (room / wanted).clamp(0.1, 1.);
        widths = widths.map(|w| w * part);
    }
    let mut right = row.right();
    let mut cell = |width: f32| {
        let cell = Rect::from_min_max(pos2(right - width, row.top()), pos2(right, row.bottom()));
        right = cell.left() - 0.5 * u;
        cell
    };
    let button = cell(widths[2]);
    let sort = cell(widths[1]);
    let scope = cell(widths[0]);

    let mut who = usize::from(look.all_profiles);
    let list = Select::new(&names).fill(DARK);
    if list.show(ui, Id::new("song-scope"), scope, u, &mut who) {
        look.all_profiles = who == 1;
    }
    let names = ScoreSort::ALL.map(stats::sort_name);
    let at = |sort| ScoreSort::ALL.iter().position(|s| *s == sort);
    let mut chosen = at(look.sort).unwrap_or(0);
    let low = look.reversed != (look.sort == ScoreSort::Misses);
    let order = match (look.sort, low) {
        (ScoreSort::Date, false) => tr("select.newest"),
        (ScoreSort::Date, true) => tr("select.oldest"),
        (_, false) => tr("select.highest"),
        (_, true) => tr("select.lowest"),
    };
    let sorting = Sorting {
        title: tr("select.sort"),
        order,
        options: &names,
        style: look.titles,
        fill: DARK,
    };
    let id = Id::new("song-scores-sort");
    if sorting.show(ui, id, sort, u, &mut chosen, Some(&mut look.reversed)) {
        look.sort = ScoreSort::ALL[chosen];
    }
    let on = look.same_mods;
    let shape = Panel::new(DARK).rounded(0.6 * u);
    let hit = press(ui, Id::new("song-same-mods"), &shape, button);
    let fill = if on {
        PINK
    } else {
        DARK.lerp_to_gamma(CONTROL, hit.hover)
    };
    Panel::new(fill)
        .rounded(0.6 * u)
        .paint(p, Region::new(button));
    let cell = Region::new(button).pad_xy(0.6 * u, 0.);
    small
        .ink(if on { INK } else { TEXT })
        .paint(p, cell, Align2::CENTER_CENTER, same);
    hit.ring(p, shape, button, u);
    kit::tip(ui, &hit, u, tr("select.same_mods_tip"));
    if hit.clicked {
        look.same_mods = !on;
    }
    (body, Some(look).filter(|next| next != scene.look))
}

fn tab(p: &egui::Painter, cell: Rect, fill: Color32, on: bool, u: f32) {
    let area = slanted(cell);
    let line = if on { PINK } else { fill };
    Panel::new(fill)
        .gradient(Gradient::foot(fill, line, area, 0.3 * u))
        .rounded(0.6 * u)
        .slanted()
        .paint(p, Region::new(area));
}

pub(super) fn show(ui: &mut Ui, area: Rect, scene: &Scene<'_>) -> Choice {
    let u = scene.u;
    let look = scene.look;
    let mut scores = scene.listed();
    scores.sort_by(|a, b| stats::order(look.sort, look.reversed, a, b));
    let area = area.with_min_x(area.left() + 1.6 * u);
    if scores.is_empty() {
        let text = if scene.song.scores.is_empty() {
            tr("select.no_records")
        } else {
            tr("select.no_match")
        };
        let cell = area.with_max_y(area.top() + 5.6 * u);
        Panel::new(DARK)
            .rounded(0.8 * u)
            .paint(ui.painter(), Region::new(cell));
        let label = Label::new(1.65 * u, SECONDARY);
        let inner = Region::new(cell).pad_xy(1.6 * u, 0.);
        label.paint(ui.painter(), inner, Align2::CENTER_CENTER, text);
        return Choice::None;
    }

    let id = Id::new("song-scores");
    let mut scroll = Scroll::load(ui, id);
    let key = Id::new((scene.view.selected, look.sort as u8, look.reversed));
    let last = id.with("of");
    if ui.data(|d| d.get_temp::<Id>(last)) != Some(key) {
        ui.data_mut(|d| d.insert_temp(last, key));
        scroll.set(0.);
    }
    scroll.update(ui, id, area, scores.len() as f32 * PITCH * u - 0.4 * u, u);
    scroll.save(ui, id);
    let mut choice = Choice::None;
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
    // Rows lean out of the list on both sides.
    let clip = area.expand2(vec2(1.6 * u, 0.));
    child.set_clip_rect(clip.intersect(ui.clip_rect()));
    let first = (scroll.offset() / (PITCH * u)).floor() as usize;
    let shown = (area.height() / (PITCH * u)).ceil() as usize + 1;
    for (i, score) in scores.iter().enumerate().skip(first).take(shown) {
        let top = area.top() + i as f32 * PITCH * u - scroll.offset();
        let row = Rect::from_min_max(
            pos2(area.left(), top),
            pos2(area.right() - u, top + ROW * u),
        );
        let entry = Entry {
            id: Id::new(("song-score", i)),
            place: i + 1,
            score,
            sort: look.sort,
            clock: scene.clock,
            open: Choice::of(score).is_some(),
            here: false,
        };
        // They come one after the other when the difficulty changes.
        let late = 0.03 * (i - first) as f32;
        let come = motion::enter_after(ui.ctx(), entry.id.with("come"), key, late, 0.3);
        let row = row.translate(vec2(-4. * u * motion::reach(ui.ctx()) * (1. - come), 0.));
        child.set_opacity(come * ui.opacity());
        let (clicked, secondary) = entry.show(&child, row, u);
        if let Some(next) = Choice::asked(score, clicked, secondary) {
            choice = next;
        }
    }
    choice
}

/// One score, here and in the results.
pub(crate) struct Entry<'a> {
    pub id: Id,
    pub place: usize,
    pub score: &'a Score,
    /// Its value is in gold.
    pub sort: ScoreSort,
    pub clock: u64,
    /// A click does something.
    pub open: bool,
    /// The one on the screen.
    pub here: bool,
}

impl Entry<'_> {
    /// Whether it was clicked, and with the right button.
    pub fn show(&self, ui: &Ui, row: Rect, u: f32) -> (bool, bool) {
        entry(ui, row, u, self)
    }
}

fn entry(ui: &Ui, row: Rect, u: f32, of: &Entry<'_>) -> (bool, bool) {
    let p = ui.painter();
    let score = of.score;
    let shown = slanted(row);
    let shape = Panel::new(BLOCK).rounded(0.8 * u).slanted();
    let sense = if of.open {
        Sense::CLICK
    } else {
        Sense::hover()
    };
    let hit = press_with(ui, of.id, &shape, shown, sense);
    let idle = if of.place == 1 {
        Color32::from_rgba_unmultiplied(58, 42, 63, 238)
    } else {
        Color32::from_rgba_unmultiplied(35, 33, 47, 232)
    };
    let face = Panel::new(idle.lerp_to_gamma(CONTROL, hit.hover))
        .rounded(0.8 * u)
        .slanted();
    let face = if of.here {
        face.outline(0.2 * u, GOLD)
    } else {
        face
    };
    face.paint(p, Region::new(shown));

    let y = row.center().y;
    let sort = of.sort;
    let ink = |name: ScoreSort, usual: Color32| if sort == name { GOLD } else { usual };
    let normal = Label::new(1.65 * u, TEXT).tabular();
    let place = Rect::from_min_size(row.min + vec2(1.2 * u, 0.), vec2(3. * u, row.height()));
    let center = Align2::CENTER_CENTER;
    normal
        .ink(SECONDARY)
        .paint(p, Region::new(place), center, &of.place.to_string());
    grade_pill(p, pos2(place.right() + 1.2 * u, y), 1.28 * u, score.grade);

    // From the right: pp, accuracy, combo, then the mods next to the name.
    let mut right = row.right() - 2.6 * u;
    let mut column = |width: f32| {
        let cell = Rect::from_min_max(
            pos2(right - width * u, row.top()),
            pos2(right, row.bottom()),
        );
        right = cell.left() - 1.2 * u;
        cell
    };
    // Narrow windows keep the name readable.
    let wide = row.width() > 62. * u;
    let pp = column(if wide { 9. } else { 6. });
    let text = score.pp.map_or("—".into(), |pp| format!("{pp:.0}pp"));
    let label = Label::new(1.8 * u, ink(ScoreSort::Pp, LILAC)).bold();
    let end = Align2::RIGHT_CENTER;
    label.tabular().paint(p, Region::new(pp), end, &text);
    let value = |cell: Rect, name: &str, text: &str, ink: Color32| {
        let small = Label::new(1.3 * u, SECONDARY);
        line(p, pos2(cell.left(), y - 1. * u), cell.right(), small, name);
        let label = normal.ink(ink);
        line(
            p,
            pos2(cell.left(), y + 0.75 * u),
            cell.right(),
            label,
            text,
        );
    };
    let cell = column(if wide { 9.5 } else { 7. });
    let text = stats::percent(score.accuracy);
    let gold = ink(ScoreSort::Accuracy, TEXT);
    value(cell, tr("select.accuracy"), &text, gold);
    let cell = column(if wide { 9. } else { 5.5 });
    let text = format!("{}x", score.combo);
    value(cell, tr("select.combo"), &text, ink(ScoreSort::Combo, TEXT));

    let mut left = place.right() + 7.4 * u;
    // A narrow list keeps its room for the name.
    if row.width() > 50. * u {
        let face = Rect::from_center_size(pos2(left + 1.9 * u, y), vec2(3.8, 3.8) * u);
        crate::faces::paint(p, face, 0.7 * u, &score.profile, &score.player);
        left = face.right() + 1.1 * u;
    }
    let mut mods = score.mods.clone();
    if let Some(rate) = score.rate {
        mods.push(format!("{rate:.2}×"));
    }
    let room = (right - left - 14. * u).max(0.);
    let chips = Chips::new(ui.ctx(), u, &mods, room, 6);
    if !mods.is_empty() && room > 3. * u {
        let x = right - chips.width(ui.ctx());
        chips.paint(p, x, y);
        right = x - 1.2 * u;
    }
    let name = normal.bold();
    line(p, pos2(left, y - 0.85 * u), right, name, &score.player);
    let small = Label::new(1.3 * u, SECONDARY).tabular();
    let parts = [
        (stats::thousands(score.points), ScoreSort::Score),
        (stats::misses(score), ScoreSort::Misses),
        (stats::ago(score, of.clock), ScoreSort::Date),
    ];
    let mut x = left;
    for (n, (text, name)) in parts.into_iter().enumerate() {
        if n > 0 {
            x = line(p, pos2(x - 0.6 * u, y + 1.05 * u), right, small, "·") + 0.4 * u;
        }
        let label = small.ink(ink(name, SECONDARY));
        x = line(p, pos2(x, y + 1.05 * u), right, label, &text) + 1. * u;
    }
    (of.open && hit.clicked, of.open && hit.secondary)
}
