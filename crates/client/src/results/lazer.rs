//! Results of osu!lazer: the play on one card, the scores around it on
//! others. ScorePanel and ScorePanelList, adapted from osu!.
//! Copyright (c) ppy Pty Ltd <contact@ppy.sh>. MIT licence.
use super::{
    modern::{
        COUNTED, FACE, JUDGED, Pane, Play, State, arranged, avatar, cells, comparison, counted,
        heart, judgements, record, standing, under,
    },
    ring,
    simulate::{self, choose_mods},
};
use crate::{
    arrange::Stage,
    chips::Chips,
    map_panel::{grade_pill, pill, pill_width},
    song_select::modern::{
        draw::{SOFT, line},
        stats::{percent, thousands},
    },
};
use egui::{Align, Align2, Color32, Id, Painter, Pos2, Rect, Ui, pos2, vec2};
use ritsu_contracts::{Action, interface::Slot, run::Under, song_select::Score};
use ritsu_framework::ui::spot::{self, Form};
use ritsu_framework::ui::{Label, Panel, Region, colors::*, kit, motion, press};
use ritsu_lang::{count, fill, tr};

const WIDE: f32 = 56.;
const HIGH: f32 = 70.4;
const AROUND: f32 = 30.;
const APART: f32 = 1.6;
/// Of the circle of the other layout.
const RING: f32 = 0.6;

pub(super) fn show(
    ui: &mut Ui,
    screen: Rect,
    u: f32,
    play: &Play<'_>,
    state: &mut State,
    action: &mut Action,
) {
    let ctx = &ui.ctx().clone();
    let id = Id::new("results-lazer");
    let come = motion::enter(ctx, id.with("come"), 0, 0.5);
    // A high window leaves the same air above and below.
    let air = (screen.height() / u - 108.).max(0.) * 0.5;
    let x = screen.center().x;
    let top = screen.top() + (2.4 + air) * u;
    let card = Rect::from_min_size(pos2(x - 0.5 * WIDE * u, top), vec2(WIDE, HIGH) * u);
    let band = Rect::from_min_max(
        pos2(screen.left() + 3. * u, card.bottom() + 1.4 * u),
        pos2(screen.right() - 3. * u, card.bottom() + 24.8 * u),
    );
    let sets = &play.view.settings.interface;
    let stage = Stage { ctx, screen, sets };
    let mut back = ui.new_child(egui::UiBuilder::new().max_rect(screen));
    back.multiply_opacity(come);
    if sets.placement(Slot::ResultPlace).visible && others(&back, card, screen, u, play, come) {
        state.pane = Pane::Scores;
    }
    for area in [card, band] {
        let shape = Panel::new(FACE).rounded(1.6 * u);
        shape.paint(back.painter(), Region::new(area));
    }
    spot::mark(ctx, "results.score", card.shrink(0.6 * u), Form::Upright);

    let part = |from: f32, to: f32| {
        Rect::from_min_max(
            pos2(card.left() + 3.4 * u, card.top() + from * u),
            pos2(card.right() - 3.4 * u, card.top() + to * u),
        )
    };
    let under_it = play.view.settings.play.under != Under::Nothing;
    let middle = if under_it { x } else { band.right() };
    let compare = Rect::from_min_max(
        band.min + vec2(3., 3.6) * u,
        pos2(middle - 2. * u, band.top() + 14.6 * u),
    );
    let place = Rect::from_min_size(band.min + vec2(3., 16.4) * u, vec2(38., 3.9) * u);
    let circle = Rect::from_center_size(
        pos2(x, card.top() + 25.6 * u),
        egui::Vec2::splat(2. * RING * (ring::RADIUS + 5.) * u),
    );
    let parts = [
        (Slot::ResultHeader, part(1.2, 10.4)),
        (Slot::ResultAccuracy, circle),
        (Slot::ResultScore, part(41., 48.6)),
        (Slot::ResultPerformance, part(49.4, 56.4)),
        (Slot::ResultJudged, part(57.4, 63.2)),
        (Slot::ResultPlayer, part(64.8, 68.6)),
        (Slot::ResultCompare, compare),
        (Slot::ResultPlace, place),
        (Slot::ResultTimeline, band.with_min_x(x - 1.4 * u)),
    ];
    arranged(ui, stage, u, play, &parts, |ui, slot, stand| {
        let (area, u) = (stand.rect, stand.u);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        child.multiply_opacity(come);
        let ui = &mut child;
        match slot {
            Slot::ResultHeader => header(ui, area, u, play, action),
            Slot::ResultAccuracy => {
                if ring::show(ui, area.center(), u, RING, play, come) {
                    state.pane = Pane::Analysis;
                }
            }
            Slot::ResultScore => total(ui, area, u, play),
            Slot::ResultPerformance => numbers(ui, area, u, play),
            Slot::ResultJudged => counts(ui, area, u, play),
            Slot::ResultPlayer => player(ui, area, u, play),
            Slot::ResultCompare => {
                let first = area.left_top() + vec2(0., 1.6 * u);
                comparison(ui, first, area.right(), u, play, action);
            }
            Slot::ResultPlace => {
                // Its own plate cannot be told from the one under it.
                let from = area.left_top() - vec2(1.8 * u, 0.);
                standing(ui, (from, Align2::LEFT_TOP), u, play);
            }
            _ => under(ui, area, u, play, state, action),
        }
    });
}

/// Text on the middle of its line, smaller when it is a little too long.
fn centered(p: &Painter, at: Pos2, room: f32, size: f32, label: impl Fn(f32) -> Label, text: &str) {
    let width = label(size).measure(p.ctx(), text).x;
    let size = size * (room / width.max(1.)).clamp(0.8, 1.);
    let width = label(size).measure(p.ctx(), text).x.min(room);
    let from = pos2(at.x - 0.5 * width, at.y);
    line(p, from, from.x + width + 1., label(size), text);
}

fn header(ui: &Ui, area: Rect, u: f32, play: &Play<'_>, action: &mut Action) {
    let Some(map) = play.map() else { return };
    let p = ui.painter();
    let y = |y: f32| pos2(area.center().x, area.top() + y * u);
    let title = |size| Label::new(size, TEXT).bold();
    // The heart follows the title, and both are in the middle.
    let room = area.width() - 5. * u;
    let width = title(2.8 * u).measure(ui.ctx(), &map.title).x.min(room);
    let from = pos2(area.center().x - 0.5 * (width + 4. * u), y(2.).y);
    let end = line(p, from, from.x + width + 1., title(2.8 * u), &map.title);
    heart(ui, pos2(end + 2.4 * u, from.y), u, play, action);
    let artist = |size| Label::new(size, SOFT);
    centered(p, y(5.), area.width(), 1.8 * u, artist, &map.artist);

    let stars = play.stars();
    let text = stars.map(|stars| format!("★ {stars:.2}"));
    let first = text
        .as_ref()
        .map_or(0., |text| pill_width(ui.ctx(), u, text, 1.4) + 1. * u);
    let bold = Label::new(1.6 * u, GOLD).bold();
    let soft = Label::new(1.6 * u, TEXT);
    let by = fill("results.mapped", &[("name", &map.creator)]);
    let words = [bold.measure(ui.ctx(), &map.version).x, {
        u + soft.measure(ui.ctx(), &by).x
    }];
    let width = (first + words[0] + words[1]).min(area.width());
    let mut at = pos2(area.center().x - 0.5 * width, y(8.).y);
    if let (Some(stars), Some(text)) = (stars, text) {
        let fill = crate::carousel::star_color(stars);
        let ink = crate::presentation::lazer::star_ink(stars);
        pill(p, at, u, &text, 1.4, fill, ink);
        at.x += first;
    }
    let limit = area.right() + 1.;
    at.x = line(p, at, limit, bold, &map.version) + u;
    line(p, at, limit, soft, &by);
}

fn total(ui: &Ui, area: Rect, u: f32, play: &Play<'_>) {
    let p = ui.painter();
    let center = Align2::CENTER_CENTER;
    let at = |y: f32| pos2(area.center().x, area.top() + y * u);
    let small = Label::new(1.45 * u, SOFT);
    if play.best() {
        let width = pill_width(ui.ctx(), u, tr("results.record"), 1.3);
        record(p, at(1.) - vec2(0.5 * width, 0.), u);
    } else {
        small.at(p, at(1.), center, play.total_name());
    }
    let label = Label::new(5.4 * u, Color32::from_rgb(232, 249, 255)).tabular();
    label.at(p, at(4.8), center, &thousands(counted(ui.ctx(), play)));
}

fn numbers(ui: &Ui, area: Rect, u: f32, play: &Play<'_>) {
    let p = ui.painter();
    // There is no room for a fourth one: the slider ends wait in the analysis.
    // A simulation has no clicks, but its slider ends can be changed.
    let mut all = cells(play);
    if play.sim.is_some() && all.len() > 3 {
        all.remove(2);
    }
    let step = area.width() / 3.;
    for (i, cell) in all.iter().take(3).enumerate() {
        let x = area.left() + (i as f32 + 0.5) * step;
        let at = |y: f32| pos2(x, area.top() + y * u);
        let room = step - 0.8 * u;
        let small = |size| Label::new(size, SOFT).tabular();
        centered(p, at(1.), room, 1.45 * u, small, cell.name);
        let value = Label::new(2.5 * u, TEXT).bold().tabular();
        let more = Label::new(1.4 * u, SOFT).bold().tabular();
        let (gap, ink) = cell.gap.clone().unwrap_or_default();
        let widths = [
            (value, cell.main.as_str(), 0.),
            (more, cell.unit, 0.3 * u),
            (more.ink(ink), &gap, 0.7 * u),
        ]
        .map(|(label, text, before)| match text {
            "" => (label, text, 0., 0.),
            _ => (label, text, before, label.measure(p.ctx(), text).x),
        });
        let width: f32 = widths.iter().map(|w| w.2 + w.3).sum();
        let mut left = x - 0.5 * width;
        for (label, text, before, width) in widths {
            let from = pos2(left + before, at(3.4).y);
            let area = label.at(p, from, Align2::LEFT_CENTER, text);
            if let Some(part) = cell.part.filter(|_| text == cell.main) {
                simulate::value(ui, play, part, (area, Align::Min), 2.5, u);
            }
            left += before + width;
        }
        centered(p, at(5.9), room, 1.3 * u, small, &cell.note);
    }
}

fn counts(ui: &Ui, area: Rect, u: f32, play: &Play<'_>) {
    let p = ui.painter();
    let step = (area.width() + 1.6 * u) / 4.;
    for (i, (name, n, gap)) in judgements(play).into_iter().enumerate() {
        let left = area.left() + i as f32 * step;
        let bar = Rect::from_min_size(pos2(left, area.top()), vec2(step - 1.6 * u, 0.35 * u));
        p.rect_filled(bar, 0., JUDGED[i]);
        let at = |y: f32| pos2(bar.center().x, area.top() + y * u);
        let center = Align2::CENTER_CENTER;
        let small = Label::new(1.4 * u, JUDGED[i]);
        small.at(p, at(1.9), center, name);
        let value = Label::new(2.3 * u, TEXT).bold().tabular();
        let text = value.at(p, at(4.4), center, &thousands(n.into()));
        simulate::value(ui, play, COUNTED[i], (text, Align::Center), 2.3, u);
        let end = text.right();
        if let Some((text, ink)) = gap {
            let more = Label::new(1.4 * u, ink).bold().tabular();
            let from = pos2(end + 0.6 * u, at(4.7).y);
            more.at(p, from, Align2::LEFT_CENTER, &text);
        }
    }
}

fn player(ui: &Ui, area: Rect, u: f32, play: &Play<'_>) {
    let p = ui.painter();
    let square = Rect::from_min_size(area.min, vec2(3.7, 3.7) * u);
    avatar(p, square, u, play);
    let middle = area.center().x - u;
    let at = |y: f32| pos2(square.right() + 0.9 * u, area.top() + y * u);
    let name = Label::new(1.65 * u, TEXT).bold();
    line(p, at(0.9), middle, name, &play.run.player);
    line(p, at(2.7), middle, Label::new(1.35 * u, SOFT), play.when());
    let y = area.top() + 1.85 * u;
    if play.mods.is_empty() {
        let none = Label::new(1.4 * u, SOFT);
        let from = pos2(area.right(), y);
        let area = none.at(p, from, Align2::RIGHT_CENTER, tr("results.no_mods"));
        choose_mods(ui, play, area, u);
    } else {
        let chips = Chips::new(ui.ctx(), u, &play.mods, area.right() - middle, 6);
        let left = area.right() - chips.width(ui.ctx());
        chips.paint(p, left, y);
        let area = Rect::from_min_max(pos2(left, y - 1.3 * u), pos2(area.right(), y + 1.3 * u));
        choose_mods(ui, play, area, u);
    }
}

/// The scores just above and below, as many as there is room for. True when
/// the player wants to see all of them.
fn others(ui: &Ui, card: Rect, screen: Rect, u: f32, play: &Play<'_>, come: f32) -> bool {
    let (scores, here) = play.listed();
    if here >= scores.len() {
        return false;
    }
    let room = card.left() - screen.left() - 2. * u;
    let each = ((room / u + APART) / (AROUND + APART)).floor().max(0.) as usize;
    let mut asked = false;
    for step in 1..=each {
        let from = 0.5 * WIDE + 2. + (step - 1) as f32 * (AROUND + APART);
        let from = (from + 0.5 * AROUND) * (0.9 + 0.1 * come) * u;
        let around = [(-1., here.checked_sub(step)), (1., Some(here + step))];
        for (side, i) in around {
            let Some((i, score)) = i.and_then(|i| Some((i, scores.get(i)?))) else {
                continue;
            };
            let center = pos2(card.center().x + side * from, card.top() + 34. * u);
            let area = Rect::from_center_size(center, egui::Vec2::splat(AROUND * u));
            asked |= other(ui, area, u, i, score, play.now);
        }
    }
    asked
}

fn other(ui: &Ui, area: Rect, u: f32, place: usize, score: &Score, now: u64) -> bool {
    let shape = Panel::new(FACE).rounded(1.6 * u);
    let id = Id::new("results-other").with(place);
    let hit = press(ui, id, &shape, area);
    let p = ui.painter();
    let face = Panel::new(FACE.lerp_to_gamma(CONTROL, 0.45 * hit.hover));
    face.rounded(1.6 * u).paint(p, Region::new(area));
    let at = |y: f32| pos2(area.center().x, area.top() + y * u);
    let room = area.width() - 3. * u;
    let number = format!("#{}", place + 1);
    let bold = Label::new(1.8 * u, TEXT).bold().tabular();
    let width = 5.4 * u + 1.2 * u + bold.measure(ui.ctx(), &number).x;
    let from = at(6.6) - vec2(0.5 * width, 0.);
    grade_pill(p, from, 1.5 * u, score.grade);
    let after = from + vec2(6.6 * u, 0.);
    bold.at(p, after, Align2::LEFT_CENTER, &number);
    let name = |size| Label::new(size, TEXT).bold();
    centered(p, at(11.2), room, 2. * u, name, &score.player);
    let value = |size| Label::new(size, TEXT).bold().tabular();
    centered(p, at(15.4), room, 3. * u, value, &thousands(score.points));
    let soft = |size| Label::new(size, SOFT).tabular();
    let misses = match score.misses {
        0 => "FC".into(),
        n => count("select.misses", n as usize),
    };
    let combo = thousands(score.combo.into());
    let text = format!("{} · {combo}x · {misses}", percent(score.accuracy));
    centered(p, at(19.4), room, 1.4 * u, soft, &text);
    let ago = crate::menu::ago(now.saturating_sub(score.unix_seconds));
    centered(p, at(22.4), room, 1.4 * u, soft, &ago);
    let chips = Chips::new(ui.ctx(), 0.9 * u, &score.mods, room, 5);
    if !score.mods.is_empty() {
        let left = area.center().x - 0.5 * chips.width(ui.ctx());
        chips.paint(p, left, at(25.8).y);
    }
    hit.ring(p, shape, area, u);
    kit::tip(ui, &hit, u, tr("results.scores"));
    hit.clicked
}
