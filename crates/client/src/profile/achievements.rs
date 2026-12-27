//! What is close and what was done, step by step.
use super::{blocks::*, rows::*, sections::halves, *};
use egui::{Align2, Sense};
use ritsu_contracts::profiles::achievements::{Achievement, Kind};
use ritsu_framework::ui::{drawing::Drawing, press_with};

/// Height of a kind with its steps, in units.
const CARD: f32 = 10.6;
/// Lines of the two lists above them.
const LINES: usize = 5;

struct About {
    drawing: Drawing,
    ink: Color32,
    name: &'static str,
    /// What the steps count, after their number.
    unit: &'static str,
}

fn about(kind: Kind) -> About {
    let (drawing, ink, name, unit) = match kind {
        Kind::Plays => (drawing::PLAY, PINK, tr("prof.did.plays"), ""),
        Kind::Hours => (drawing::CLOCK, BLUE, tr("prof.did.hours"), " h"),
        Kind::Beatmaps => (drawing::NOTE, CYAN, tr("prof.did.beatmaps"), ""),
        Kind::Pp => (drawing::TROPHY, GOLD, tr("prof.did.pp"), "pp"),
        Kind::BestPp => (drawing::CHART, LILAC, tr("prof.did.best_pp"), "pp"),
        Kind::Passed => (drawing::STAR, GOLD, tr("prof.did.passed"), "★"),
        Kind::Clean => (drawing::STAR, LIME, tr("prof.did.clean"), "★"),
        Kind::FullCombos => (drawing::LINK, LIME, tr("prof.did.full_combos"), ""),
        Kind::Great => (drawing::CHECK, CYAN, tr("prof.did.great"), ""),
        Kind::Perfect => (drawing::TARGET, GOLD, tr("prof.did.perfect"), ""),
        Kind::Combo => (drawing::RINGS, PINK, tr("prof.did.combo"), "x"),
        Kind::Streak => (drawing::HEART, RED, tr("prof.did.streak"), ""),
        Kind::Badges => (drawing::MODS, LILAC, tr("prof.did.badges"), ""),
    };
    About {
        drawing,
        ink,
        name,
        unit,
    }
}

/// "2.5k", for a place without room.
fn short(step: u32) -> String {
    match step {
        0..1000 => step.to_string(),
        _ if step.is_multiple_of(1000) => format!("{}k", step / 1000),
        _ => format!("{:.1}k", f64::from(step) / 1000.),
    }
}
/// A step, or where the player is: never rounded up to a step.
fn number(kind: Kind, value: f64) -> String {
    let unit = about(kind).unit;
    if matches!(kind, Kind::Passed | Kind::Clean) && value.fract() > 0. {
        return format!("{:.2}{unit}", (value * 100.).floor() / 100.);
    }
    format!("{}{unit}", words::thousands(value.max(0.).floor() as u64))
}

impl Page {
    pub(super) fn achievements(&mut self, ui: &Ui, area: Rect, y: f32, facts: &Facts<'_>) -> f32 {
        let u = facts.u;
        let report = facts.report;
        if report.entries.is_empty() {
            return nothing(ui, area, y - 1.2 * u, u, tr("prof.no_goals"));
        }
        let (left, right) = halves(area, u);
        let head = y + 1.65 * u;
        let at = pos2(left.left(), head);
        heading(ui.painter(), at, u, tr("prof.goals"), "");
        let first = self.goals(ui, left, y + 4.4 * u, facts, LINES);
        let y = if left == right { first + 2. * u } else { y };
        let at = pos2(right.left(), y + 1.65 * u);
        heading(ui.painter(), at, u, tr("prof.did.latest"), "");
        let mut top = y + 4.4 * u;
        let latest = report.latest(LINES);
        for &(one, step) in &latest {
            let rect = right.with_min_y(top).with_max_y(top + EVENT * u);
            if near(ui, rect) {
                latest_step(ui, rect, facts, one, step);
            }
            top = rect.bottom() + GAP * u;
        }
        if latest.is_empty() {
            top = nothing(ui, right, top - 1.2 * u, u, tr("prof.did.none"));
        }

        let y = first.max(top) + 2.4 * u;
        let (done, all) = report.reached();
        let note = fill("prof.did.total", &[("n", &done), ("all", &all)]);
        let at = pos2(area.left(), y + 1.65 * u);
        heading(ui.painter(), at, u, tr("prof.did.all"), &note);
        let top = y + 4.4 * u;
        let gap = 1.2 * u;
        let across = if area.width() < 84. * u { 1 } else { 2 };
        let wide = (area.width() - gap * (across - 1) as f32) / across as f32;
        for (i, one) in report.achievements.iter().enumerate() {
            let place = vec2((i % across) as f32, (i / across) as f32);
            let min = pos2(area.left(), top) + place * vec2(wide + gap, CARD * u + gap);
            let rect = Rect::from_min_size(min, vec2(wide, CARD * u));
            if near(ui, rect) {
                steps(ui, rect, facts, one);
            }
        }
        let rows = report.achievements.len().div_ceil(across) as f32;
        top + rows * (CARD * u + gap)
    }
}

/// One of the last steps, on a line.
fn latest_step(ui: &Ui, rect: Rect, facts: &Facts<'_>, one: &Achievement, step: usize) {
    let u = facts.u;
    let p = ui.painter();
    Panel::new(facts.tone.surface)
        .rounded(0.8 * u)
        .paint(p, Region::new(rect));
    let about = about(one.kind);
    let y = rect.center().y;
    let icon = pos2(rect.left() + 4. * u, y);
    about.drawing.paint(p, icon, 2.4 * u, about.ink, 0.);
    let small = Label::new(1.5 * u, SECONDARY);
    let when = words::since(one.days[step], facts.report.today);
    let at = pos2(rect.right() - 1.6 * u, y);
    let right = small.at(p, at, Align2::RIGHT_CENTER, &when).left();
    let bold = Label::new(1.65 * u, TEXT).bold();
    let value = number(one.kind, one.kind.steps()[step].into());
    let at = pos2(rect.left() + 8. * u, y);
    let all = [(bold, value.as_str()), (small, about.name)];
    super::blocks::words(p, at, right - 1.4 * u, 0.8 * u, &all);
}

/// A kind, how far it is, and each of its steps.
fn steps(ui: &Ui, rect: Rect, facts: &Facts<'_>, one: &Achievement) {
    let u = facts.u;
    let p = ui.painter();
    Panel::new(facts.tone.surface)
        .rounded(u)
        .paint(p, Region::new(rect));
    let about = about(one.kind);
    let steps = one.kind.steps();
    let done = one.days.len();
    let complete = done == steps.len();
    let inner = rect.shrink2(vec2(1.8 * u, 0.));
    let y = rect.top() + 2.7 * u;
    let icon = pos2(inner.left() + 1.2 * u, y);
    about.drawing.paint(p, icon, 2.2 * u, about.ink, 0.);
    let bold = Label::new(1.75 * u, TEXT).bold();
    let next = match one.next() {
        Some(next) => format!("/ {}", number(one.kind, next.into())),
        None => tr("prof.did.complete").into(),
    };
    let ink = if complete { about.ink } else { SECONDARY };
    let at = pos2(inner.right(), y);
    let label = Label::new(1.45 * u, ink).tabular();
    let x = label.at(p, at, Align2::RIGHT_CENTER, &next).left();
    let at = pos2(x - 0.6 * u, y);
    let value = number(one.kind, one.value);
    let x = bold.at(p, at, Align2::RIGHT_CENTER, &value).left();
    line(p, pos2(inner.left() + 3.4 * u, y), x - u, bold, about.name);

    let gap = 0.5 * u;
    let wide = (inner.width() + gap) / steps.len() as f32;
    for (i, &step) in steps.iter().enumerate() {
        let min = pos2(inner.left() + i as f32 * wide, rect.top() + 5. * u);
        let cell = Rect::from_min_size(min, vec2(wide - gap, 4.6 * u));
        let bar = cell.with_max_y(cell.top() + 1.1 * u);
        let round = 0.55 * u;
        Panel::new(facts.tone.veil(28))
            .rounded(round)
            .paint(p, Region::new(bar));
        let part = match i {
            _ if i < done => 1.,
            _ if i == done => one.progress(),
            _ => 0.,
        };
        if part > 0. {
            let width = (bar.width() * part).max(2. * round);
            let ink = if i < done {
                about.ink
            } else {
                about.ink.gamma_multiply(0.55)
            };
            Panel::new(ink)
                .rounded(round)
                .paint(p, Region::new(bar.with_max_x(bar.left() + width)));
        }
        let ink = if i < done { TEXT } else { SECONDARY };
        let label = Label::new(1.3 * u, ink).tabular();
        let label = if i < done { label.bold() } else { label };
        let at = pos2(cell.center().x, cell.bottom() - 1.4 * u);
        label.at(p, at, Align2::CENTER_CENTER, &short(step));

        let id = Id::new("profile-step").with((one.kind, i));
        let hit = press_with(ui, id, &Panel::new(CONTROL), cell, Sense::HOVER);
        let state = match one.days.get(i) {
            Some(&day) => words::since(day, facts.report.today),
            None => {
                let left = (f64::from(step) - one.value).max(0.01);
                // Up, so that nothing says "0 left".
                let left = match one.kind {
                    Kind::Passed | Kind::Clean => format!("{:.2}★", (left * 100.).ceil() / 100.),
                    _ => number(one.kind, left.ceil()),
                };
                fill("prof.did.left", &[("n", &left)])
            }
        };
        let text = format!("{} · {state}", number(one.kind, step.into()));
        tip(ui, &hit, u, &text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_number_never_says_that_a_step_was_reached_too_early() {
        assert_eq!(number(Kind::Passed, 5.999), "5.99★");
        assert_eq!(number(Kind::Passed, 6.), "6★");
        assert_eq!(number(Kind::Pp, 999.9), "999pp");
        assert_eq!(short(2500), "2.5k");
        assert_eq!(short(10000), "10k");
        assert_eq!(short(365), "365");
    }
}
