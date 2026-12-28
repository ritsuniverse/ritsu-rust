//! Results of osu!stable: the panel, the judgements, the digits and the grade
//! are those of the skin, where skins expect them. What a skin does not have
//! is drawn at the same place. Positions: osu! wiki, Skinning/Interface.
//!
//! Lengths are pixels of a window 768 high, whose foot is above the footer.
use super::modern::{
    COUNTED, LOW, Pane, Play, State, arranged, avatar, cells, comparison, counted, heart, judged,
    judgements, record, standing,
};
use super::{
    ring,
    simulate::{self, choose_mods},
    timeline,
};
use crate::{
    arrange::Stage,
    chips::Chips,
    gameplay::extras::UP,
    skin::{
        Skin,
        select::{Image, Part, Rank},
    },
    song_select::modern::draw::{SOFT, line, white},
};
use egui::{
    Align, Align2, Color32, CursorIcon, Id, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind,
    Ui, pos2, vec2,
};
use ritsu_contracts::{Action, interface::Slot, run::Under, simulation::Part as Changed};
use ritsu_framework::ui::spot::{self, Form};
use ritsu_framework::ui::{Grid, Label, Panel, Region, colors::*, kit, motion, press};
use ritsu_lang::{fill, tr};

const TALL: f32 = 768.;
/// Text of the other layouts, in these pixels.
const TEXT_UNIT: f32 = 7.6;
const HEADER: f32 = 96.;
const PANEL: Pos2 = pos2(0., 102.);
/// Middle of the lines of the panel.
const SCORE: f32 = 153.;
const ROWS: [f32; 3] = [256., 352., 448.];
const LAST: f32 = 556.;
const PLATE: Color32 = Color32::from_rgba_premultiplied(18, 17, 25, 222);
const EDGE: Color32 = Color32::from_rgba_premultiplied(46, 46, 46, 46);

/// The images of the skin for this play.
struct Art {
    panel: Option<Image>,
    graph: Option<Image>,
    title: Option<Image>,
    combo: Option<Image>,
    accuracy: Option<Image>,
    perfect: Option<Image>,
    grade: Option<Image>,
    /// 300, 100, 50, miss, then the two for a whole combo.
    hits: [Option<Image>; 6],
}
impl Art {
    fn new(ctx: &egui::Context, skin: &mut Skin, play: &Play<'_>) -> Self {
        let mut files = skin.selection(true);
        let mut image = |rank| files.image(ctx, Part::Results(rank));
        let silver = play.mods.iter().any(|m| m == "HD" || m == "FL");
        let hits = ["hit300", "hit100", "hit50", "hit0", "hit300g", "hit100k"];
        Self {
            panel: image(Rank::Panel),
            graph: image(Rank::Graph),
            title: image(Rank::Title),
            combo: image(Rank::Combo),
            accuracy: image(Rank::Accuracy),
            perfect: image(Rank::Perfect),
            grade: grade_name(play.grade, silver).and_then(|name| image(Rank::Grade(name))),
            hits: hits.map(|name| image(Rank::Hit(name))),
        }
    }
}

/// Skins have no E and no F.
fn grade_name(grade: &str, silver: bool) -> Option<&'static str> {
    Some(match (grade, silver) {
        ("SS" | "SSS" | "X", true) => "ranking-XH",
        ("SS" | "SSS" | "X", false) => "ranking-X",
        ("S", true) => "ranking-SH",
        ("S", false) => "ranking-S",
        ("A", _) => "ranking-A",
        ("B", _) => "ranking-B",
        ("C", _) => "ranking-C",
        ("D", _) => "ranking-D",
        _ => return None,
    })
}

fn image(p: &Painter, image: &Image, area: Rect) {
    let whole = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.));
    p.image(image.texture.id(), area, whole, Color32::WHITE);
}
fn plate(p: &Painter, area: Rect, k: f32) {
    Panel::new(PLATE)
        .rounded(8. * k)
        .paint(p, Region::new(area));
    let pen = Stroke::new((2. * k).max(1.), EDGE);
    p.rect_stroke(area, 8. * k, pen, StrokeKind::Inside);
}

/// Digits of the skin, or of the interface. `most`: their height.
fn digits(p: &Painter, skin: &Skin, text: &str, at: Pos2, k: f32, most: f32) -> f32 {
    let (prefix, overlap) = (&skin.score_prefix, skin.score_overlap);
    let number = skin.prepare_number(text, prefix, overlap, false);
    let Some(number) = number.filter(|n| skin.active && n.size().y > 2.) else {
        let label = Label::new(most * k, TEXT).bold().tabular();
        let label = label.shadow(vec2(0., 2. * k), Color32::from_black_alpha(140));
        return label.at(p, at, Align2::LEFT_CENTER, text).right();
    };
    let scale = (most / number.size().y).min(1.) * k;
    let p = ritsu_framework::render::Painter::new(p.clone());
    number
        .draw(&p, at, scale, p.opacity(), Align2::LEFT_CENTER)
        .right()
}

pub(super) fn show(
    ui: &mut Ui,
    screen: Rect,
    skin: &mut Skin,
    play: &Play<'_>,
    state: &mut State,
    action: &mut Action,
) {
    let ctx = &ui.ctx().clone();
    let unit = Grid::new(screen).unit;
    let k = (screen.height() - 8.4 * unit) / TALL;
    let whole_k = k;
    let wide = screen.width() / k;
    let at = |x: f32, y: f32| screen.min + vec2(x, y) * k;
    let area = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(at(x, y), vec2(w, h) * k);
    let art = Art::new(ctx, skin, play);
    let skin = &*skin;
    let id = Id::new("results-stable");
    let come = motion::enter(ctx, id.with("come"), 0, 0.4);
    let sets = &play.view.settings.interface;
    let stage = Stage { ctx, screen, sets };

    // The plate of a skin is one image: it stays under the parts it names.
    let mut back = ui.new_child(egui::UiBuilder::new().max_rect(screen));
    back.multiply_opacity(come);
    let p = back.painter();
    let bar = area(0., 0., wide, HEADER);
    p.rect_filled(bar, 0., Color32::from_black_alpha(204));
    let mut limit = wide - 32.;
    if let Some(title) = &art.title {
        let size = title.size;
        image(p, title, area(wide - 32. - size.x, 0., size.x, size.y));
        limit -= size.x.min(0.4 * wide) + 16.;
    }
    if let Some(panel) = &art.panel {
        let size = panel.size;
        let place = area(PANEL.x, PANEL.y, size.x, size.y);
        image(p, panel, place);
        // One made for the whole width goes on up to the edge of a wider window.
        if size.x >= 1300. && place.right() < screen.right() {
            let rest = Rect::from_min_max(place.right_top(), pos2(screen.right(), place.bottom()));
            let last = 1. - 0.5 / size.x;
            let edge = Rect::from_min_max(pos2(last, 0.), pos2(last, 1.));
            p.image(panel.texture.id(), rest, edge, Color32::WHITE);
        }
    } else {
        plate(p, area(8., 112., 592., 80.), k);
        plate(p, area(8., 200., 592., 304.), k);
        plate(p, area(8., 512., 592., 84.), k);
    }

    let right = (608., wide - 24.);
    let notes = area(right.0, 552., right.1 - right.0, 204.);
    // Over the grade, that some skins draw on the whole height.
    let mut plated = false;
    let inner = notes.shrink2(vec2(20., 14.) * k);
    let grade = pos2(wide - 192., 320.);
    let parts = [
        (
            Slot::ResultAccuracy,
            area(grade.x - 130., grade.y - 150., 260., 300.),
        ),
        (Slot::ResultHeader, area(8., 6., limit - 8., 84.)),
        (Slot::ResultScore, area(8., 116., 616., 74.)),
        (Slot::ResultJudged, area(8., 208., 616., 290.)),
        (Slot::ResultPlayer, area(grade.x - 160., 476., 320., 24.)),
        (Slot::ResultPlace, area(grade.x - 160., 510., 320., 32.)),
        (
            Slot::ResultPerformance,
            inner.with_max_y(inner.top() + 62. * k),
        ),
        (Slot::ResultCompare, inner.with_min_y(inner.top() + 82. * k)),
        (Slot::ResultTimeline, area(256., 608., 308., 148.)),
    ];
    spot::mark(
        ctx,
        "results.score",
        area(8., 112., 600., 484.),
        Form::Upright,
    );
    arranged(ui, stage, k, play, &parts, |ui, slot, stand| {
        let (area, k) = (stand.rect, stand.u);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(area));
        child.multiply_opacity(come);
        let ui = &mut child;
        let u = TEXT_UNIT * k;
        let noted = matches!(slot, Slot::ResultPerformance | Slot::ResultCompare);
        if noted && !std::mem::replace(&mut plated, true) {
            plate(ui.painter(), notes, whole_k);
        }
        match slot {
            Slot::ResultHeader => header(ui, area, k, play, action),
            Slot::ResultScore => {
                let from = area.min + vec2(202., SCORE - 116.) * k;
                let score = format!("{:08}", counted(ui.ctx(), play));
                let end = digits(ui.painter(), skin, &score, from, k, 50.);
                if play.best() {
                    record(ui.painter(), pos2(end + 12. * k, from.y), u);
                }
            }
            Slot::ResultJudged => hits(ui, area, k, play, &art, skin),
            Slot::ResultAccuracy => {
                if letter(ui, area, k, play, art.grade.as_ref()) {
                    state.pane = Pane::Analysis;
                }
            }
            Slot::ResultPlayer => {
                let chips = Chips::new(ui.ctx(), 1.2 * u, &play.mods, area.width(), 8);
                let left = area.center().x - 0.5 * chips.width(ui.ctx());
                chips.paint(ui.painter(), left, area.center().y);
                let mut own =
                    area.shrink2(vec2(area.width() * 0.5 - 0.5 * chips.width(ui.ctx()), 0.));
                if play.sim.is_some() && play.mods.is_empty() {
                    let none = Label::new(1.6 * u, SOFT);
                    let text = tr("results.no_mods");
                    own = none.at(ui.painter(), area.center(), Align2::CENTER_CENTER, text);
                }
                choose_mods(ui, play, own, u);
            }
            Slot::ResultPlace => {
                standing(ui, (area.center(), Align2::CENTER_CENTER), u, play);
            }
            Slot::ResultPerformance => {
                // The combo is on the panel.
                let all = cells(play);
                let step = area.width() / (all.len() - 1) as f32;
                for (i, cell) in all[1..].iter().enumerate() {
                    let left = area.left() + i as f32 * step;
                    let from = pos2(left, area.top() + 9. * k);
                    cell.paint(ui, play, from, left + step - 6. * k, u);
                }
            }
            Slot::ResultCompare => {
                let from = area.left_top() + vec2(0., 11. * k);
                comparison(ui, from, area.right(), u, play, action);
            }
            _ => graph(ui, area, k, play, art.graph.as_ref(), action),
        }
    });
    let whole = play.view.stats.misses == 0 && !play.view.failed;
    if let Some(perfect) = art.perfect.filter(|_| whole && full_combo(play)) {
        let size = perfect.size * k;
        let place = Rect::from_center_size(at(416., 688.), size);
        image(ui.painter(), &perfect, place);
    }
}

fn full_combo(play: &Play<'_>) -> bool {
    let insight = play.run.song.insight.as_deref();
    insight.is_some_and(|i| i.now.max_combo > 0 && play.view.stats.max_combo >= i.now.max_combo)
}

fn header(ui: &Ui, area: Rect, k: f32, play: &Play<'_>, action: &mut Action) {
    let p = ui.painter();
    let at = |y: f32| pos2(area.left(), area.top() + y * k);
    if let Some(map) = play.map() {
        let label = Label::new(28. * k, TEXT);
        let title = format!("{} - {} [{}]", map.artist, map.title, map.version);
        let end = line(p, at(16.), area.right() - 40. * k, label, &title);
        heart(ui, pos2(end + 22. * k, at(16.).y), 7.6 * k, play, action);
        let label = Label::new(18. * k, TEXT);
        let by = fill("results.mapped", &[("name", &map.creator)]);
        let mut by = by;
        if let Some(stars) = play.stars() {
            by += &format!("  ·  ★ {stars:.2}");
        }
        line(p, at(43.), area.right(), label, &by);
    }
    let square = Rect::from_min_size(at(56.), vec2(24., 24.) * k);
    avatar(p, square, 6. * k, play);
    let who = fill("results.played", &[("name", &play.run.player)]);
    let text = format!("{who}  ·  {}", play.when());
    let from = pos2(square.right() + 8. * k, square.center().y);
    line(p, from, area.right(), Label::new(18. * k, TEXT), &text);
}

/// How many of each judgement, then the combo and the accuracy.
fn hits(ui: &Ui, area: Rect, k: f32, play: &Play<'_>, art: &Art, skin: &Skin) {
    let p = ui.painter();
    let u = TEXT_UNIT * k;
    let typed = |part, from: Pos2, end: f32| {
        let half = 20. * k;
        let text = Rect::from_min_max(from - vec2(0., half), pos2(end, from.y + half));
        simulate::value(ui, play, part, (text, Align::Min), 4.6, u);
    };
    let from = area.min - vec2(8., 208.) * k;
    let at = |x: f32, y: f32| from + vec2(x, y) * k;
    let named = art.panel.is_some();
    let sign = |i: usize, name: &str, ink: Color32, at: Pos2| match &art.hits[i] {
        Some(hit) => {
            let most = (100. / hit.size.x).min(80. / hit.size.y).min(1.);
            image(p, hit, Rect::from_center_size(at, hit.size * most * k));
        }
        // The panel of a skin may carry the names itself.
        None if named => {}
        None => {
            let label = Label::new(if name.len() > 4 { 20. } else { 28. } * k, ink).weight(800);
            label.at(p, at, Align2::CENTER_CENTER, name);
        }
    };
    let whole = play.review.as_ref().map(|r| r.whole_combos());
    let [great, good, meh, miss] = judgements(play);
    for (i, (name, n, gap)) in [great, good, meh, miss].into_iter().enumerate() {
        // The misses are in the second column.
        let (x, row) = if i == 3 { (384., 2) } else { (64., i) };
        let grade = [300, 100, 50, 0][i];
        sign(i, name, judged(grade), at(x, ROWS[row]));
        let from = at(x + 64., ROWS[row]);
        let end = digits(p, skin, &format!("{n}x"), from, k, 42.);
        typed(COUNTED[i], from, end);
        if let Some((text, ink)) = gap {
            let more = Label::new(16. * k, ink).bold().tabular();
            let from = pos2(end + 8. * k, at(0., ROWS[row]).y);
            more.at(p, from, Align2::LEFT_CENTER, &text);
        }
    }
    for (i, n) in [whole.map(|w| w.0), whole.map(|w| w.1)]
        .into_iter()
        .enumerate()
    {
        let name = [tr("results.geki"), tr("results.katu")][i];
        sign(4 + i, name, judged([300, 100][i]), at(384., ROWS[i]));
        let text = n.map_or("-".into(), |n| format!("{n}x"));
        if n.is_some() {
            digits(p, skin, &text, at(448., ROWS[i]), k, 42.);
        } else {
            let label = Label::new(28. * k, SOFT);
            label.at(p, at(448., ROWS[i]), Align2::LEFT_CENTER, &text);
        }
    }

    // The next two are under the panel of the judgements.
    let stats = play.view.stats;
    let names = [
        (&art.combo, tr("select.max_combo"), 8.),
        (&art.accuracy, tr("results.accuracy"), 291.),
    ];
    for (i, (file, name, x)) in names.into_iter().enumerate() {
        if let Some(file) = file {
            let size = file.size * k;
            image(p, file, Rect::from_min_size(at(x, 480.), size));
        } else if !named {
            let label = Label::new(16. * k, SOFT);
            label.at(p, at(x + 16., 527.), Align2::LEFT_CENTER, name);
        }
        let text = match i {
            0 => format!("{}x", stats.max_combo),
            _ => format!("{:.2}%", play.accuracy),
        };
        let from = at(x + 16., LAST);
        let end = digits(p, skin, &text, from, k, 42.);
        typed([Changed::Combo, Changed::Accuracy][i], from, end);
    }
}

/// True when the player asks for the analysis.
fn letter(ui: &Ui, area: Rect, k: f32, play: &Play<'_>, file: Option<&Image>) -> bool {
    let id = Id::new("results-ring");
    let shape = Panel::new(Color32::TRANSPARENT).rounded(12. * k);
    let hit = play.sim.is_none().then(|| press(ui, id, &shape, area));
    let hover = hit.as_ref().map_or(0., |hit| hit.hover);
    spot::mark(ui.ctx(), "results.grade", area, Form::Upright);
    let p = ui.painter();
    if let Some(file) = file {
        // A skin may fill the whole height with it: then it is not cut.
        let size = file.size * k * (1. + 0.02 * hover);
        image(p, file, Rect::from_center_size(area.center(), size));
    } else {
        let size = match play.grade.len() {
            1 => 250.,
            2 => 200.,
            _ => 140.,
        };
        let ink = ring::color(play.grade).lerp_to_gamma(Color32::WHITE, 0.3 + 0.15 * hover);
        let label = Label::new(size * k, ink).weight(800);
        let label = label.shadow(vec2(0., 6. * k), Color32::from_black_alpha(130));
        label.at(p, area.center(), Align2::CENTER_CENTER, play.grade);
    }
    let Some(hit) = hit else { return false };
    hit.ring(p, shape, area, TEXT_UNIT * k);
    let tip = format!("{}  A", tr("results.open"));
    kit::tip(ui, &hit, TEXT_UNIT * k, &tip);
    hit.clicked
}

/// The health along the play, green above the half. A click watches from there.
fn graph(ui: &Ui, area: Rect, k: f32, play: &Play<'_>, file: Option<&Image>, action: &mut Action) {
    let p = ui.painter();
    let frame = Rect::from_min_size(area.min + vec2(7., 7.) * k, vec2(301., 141.) * k);
    if let Some(file) = file {
        image(p, file, Rect::from_min_size(area.min, file.size * k));
    } else {
        plate(p, frame, k);
    }
    let inner = frame.shrink(10. * k);
    if play.view.settings.play.under == Under::Timing && play.sim.is_none() {
        timeline::bars(p, inner, TEXT_UNIT * k, play);
        return;
    }
    let Some(review) = &play.review else {
        let label = Label::new(13. * k, SOFT);
        let text = if play.view.can_replay {
            tr("results.reading")
        } else {
            tr("results.nothing")
        };
        let text = if play.sim.is_some() {
            tr("simulate.hint")
        } else {
            text
        };
        let lines = label.lines(ui.ctx(), text, inner.width());
        let first = -0.5 * (lines.len() as f32 - 1.);
        for (i, line) in lines.iter().enumerate() {
            let from = inner.center() + vec2(0., (first + i as f32) * 18. * k);
            label.at(p, from, Align2::CENTER_CENTER, line);
        }
        return;
    };
    let length = play.length();
    let x = |ms: f64| inner.left() + inner.width() * (ms / length).clamp(0., 1.) as f32;
    let y = |health: f32| inner.bottom() - inner.height() * health.clamp(0., 1.);
    let stop = play.view.failed.then_some(play.view.time_ms);
    let played = |ms: f64| stop.is_none_or(|stop| ms <= stop);
    // One point for each pixel is enough.
    let mut points: Vec<Pos2> = vec![];
    for moment in review.moments.iter().filter(|m| played(m.ms)) {
        let point = pos2(x(moment.ms), y(moment.health));
        match points.last_mut() {
            Some(last) if point.x - last.x < 1. => last.y = last.y.max(point.y),
            _ => points.push(point),
        }
    }
    let half = y(0.5);
    let color = |point: &Pos2| if point.y <= half { UP } else { LOW };
    let mut from = 0;
    for i in 1..=points.len() {
        let same = points
            .get(i)
            .is_some_and(|p| color(p) == color(&points[from]));
        if !same && !points.is_empty() {
            // The next colour starts where this one ends.
            let to = (i + 1).min(points.len());
            let pen = Stroke::new((3. * k).max(1.5), color(&points[from]));
            p.add(Shape::line(points[from..to].to_vec(), pen));
            from = i;
        }
    }
    spot::mark(ui.ctx(), "results.timeline", frame, Form::Upright);
    let id = Id::new("results-line").with("graph");
    let hit = ui.interact(frame, id, Sense::CLICK);
    let Some(pointer) = hit.hover_pos() else {
        return;
    };
    let ms = f64::from((pointer.x - inner.left()) / inner.width()).clamp(0., 1.) * length;
    if !played(ms) || !play.view.can_replay {
        return;
    }
    p.vline(
        pointer.x.clamp(inner.left(), inner.right()),
        inner.y_range(),
        Stroke::new(k.max(1.), white(150)),
    );
    let label = Label::new(13. * k, TEXT).bold().tabular();
    let corner = inner.right_bottom();
    label.at(p, corner, Align2::RIGHT_BOTTOM, &play.clock(ms));
    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    if hit.clicked() {
        *action = Action::WatchFrom(ms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_grade_that_skins_do_not_have_keeps_its_letter() {
        assert_eq!(grade_name("SSS", true), Some("ranking-XH"));
        assert_eq!(grade_name("S", false), Some("ranking-S"));
        assert_eq!(grade_name("E", false), None);
        assert_eq!(grade_name("F", true), None);
    }
}
