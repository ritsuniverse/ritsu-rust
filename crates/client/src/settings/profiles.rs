//! The profiles of this computer: who plays, the others, and the rules that
//! switch between them.
use super::{Host, row};
use crate::theme::*;
use egui::{Align2, Color32, Id, Rect, Sense, Ui, pos2, vec2};
use ritsu_contracts::{Action, LocalAction, mods, profiles::SwitchRule};
use ritsu_framework::ui::{
    Gradient, Label, Panel, Picture, Region,
    drawing::{self, Drawing},
    kit::{self, Button, Kind, Select, Switch},
    press_with,
};
use ritsu_lang::{fill, tr};

/// One profile, in units.
const LINE: f32 = 5.;
const GAP: f32 = 0.6;
/// The first profile is never archived.
const FIRST: &str = "local-001";
const MOST_RULES: usize = 32;

pub(super) fn renamed(host: &Host) -> bool {
    let name = host.local.rename.trim();
    !name.is_empty() && name != host.local.profile_name()
}

fn free(host: &Host) -> bool {
    host.local.manage && !host.local.busy
}

#[allow(clippy::too_many_arguments)]
fn button(ui: &Ui, id: Id, text: &str, kind: Kind, right: f32, y: f32, u: f32, on: bool) -> Rect2 {
    let label = Label::new(1.7 * u, TEXT).bold();
    let width = label.measure(ui.ctx(), text).x + 3.4 * u;
    let rect = Rect::from_min_size(pos2(right - width, y - 1.8 * u), vec2(width, 3.6 * u));
    let hit = Button::new(text, kind).enabled(on).show(ui, id, rect, u);
    Rect2(rect, on && hit.clicked)
}
/// Where a button is, and whether it was clicked.
struct Rect2(Rect, bool);

/// Who plays, with their totals and the way to their page.
pub(super) fn me(host: &mut Host, ui: &mut Ui, rect: Rect, u: f32) {
    let id = Id::new("set-me");
    row::surface(ui, id, rect, u, SURFACE, None);
    let inner = rect.shrink2(vec2(1.6 * u, 0.));
    let on = free(host);
    let text = tr("set.me.open");
    let open = button(
        ui,
        id,
        text,
        Kind::Normal,
        inner.right(),
        rect.center().y,
        u,
        on,
    );
    if open.1 {
        host.leave(Action::PlayerProfile);
    }
    let local = &host.local;
    let p = ui.painter();
    let face = Rect::from_min_size(
        pos2(inner.left(), rect.center().y - 2.8 * u),
        vec2(5.6, 5.6) * u,
    );
    let shape = Panel::new(CONTROL).rounded(0.8 * u);
    match &local.texture {
        Some(texture) => shape.picture(Picture {
            texture: texture.id(),
            size: texture.size_vec2(),
            tint: Gradient::vertical(Color32::WHITE, Color32::WHITE),
        }),
        None => shape,
    }
    .paint(p, Region::new(face));
    if local.texture.is_none() {
        drawing::USER.paint(p, face.center(), 3. * u, SECONDARY, 0.);
    }
    let left = face.right() + 1.4 * u;
    let line = |y: f32, h: f32| {
        Region::new(Rect::from_min_max(
            pos2(left, rect.center().y + y * u),
            pos2(open.0.left() - u, rect.center().y + (y + h) * u),
        ))
    };
    let name = if local.book.country.is_empty() {
        local.profile_name().to_owned()
    } else {
        format!("{} · {}", local.profile_name(), local.book.country)
    };
    let title = Label::new(2. * u, TEXT).bold();
    title.paint(p, line(-2.7, 2.7), Align2::LEFT_CENTER, &name);
    let pp = format!("{:.2}", local.summary.pp);
    let accuracy = format!("{:.2}", local.summary.accuracy);
    let mut said = fill(
        "set.me.totals",
        &[
            ("pp", &pp),
            ("accuracy", &accuracy),
            ("plays", &local.book.plays.len()),
        ],
    );
    if let Some(run) = &local.speedrun {
        said = format!("{said} · {run}");
    }
    let small = Label::new(row::NOTE * u, SECONDARY).tabular();
    small.paint(p, line(0.4, 1.9), Align2::LEFT_CENTER, &said);
}

/// Name and button of each of them, one under the other.
fn list(
    host: &mut Host,
    ui: &Ui,
    rect: Rect,
    u: f32,
    all: Vec<(String, String)>,
    mut draw: impl FnMut(&mut Host, &Ui, &str, &str, Rect),
) {
    for (n, (id, name)) in all.iter().enumerate() {
        let top = rect.top() + n as f32 * (LINE + GAP) * u;
        let line = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), LINE * u));
        draw(host, ui, id, name, line);
    }
}
fn lines(count: usize) -> f32 {
    (count as f32 * (LINE + GAP) - GAP).max(0.)
}
fn named(ui: &Ui, line: Rect, right: f32, u: f32, text: &str) {
    let cell = Region::new(line.with_max_x(right - u).with_min_x(line.left() + 1.6 * u));
    Label::new(row::NAME * u, TEXT).paint(ui.painter(), cell, Align2::LEFT_CENTER, text);
}

fn elsewhere(host: &Host) -> Vec<(String, String)> {
    let all = host.local.profiles.iter();
    all.filter(|(id, _)| *id != host.local.active)
        .cloned()
        .collect()
}
pub(super) fn others_height(host: &Host, _: f32) -> f32 {
    lines(elsewhere(host).len())
}
pub(super) fn others(host: &mut Host, ui: &mut Ui, rect: Rect, u: f32) {
    let all = elsewhere(host);
    let on = free(host);
    list(host, ui, rect, u, all, |host, ui, id, name, line| {
        let at = Id::new(("set-profile", id));
        row::surface(ui, at, line, u, SURFACE, None);
        let right = line.right() - 1.6 * u;
        let text = tr("set.others.go");
        let go = button(ui, at, text, Kind::Normal, right, line.center().y, u, on);
        named(ui, line, go.0.left(), u, name);
        if go.1 {
            host.ask(Action::Local(LocalAction::Switch(id.to_owned())));
        }
    });
}

fn archived(host: &Host) -> Vec<(String, String)> {
    let mut all = elsewhere(host);
    all.retain(|(id, _)| id != FIRST);
    all
}
pub(super) fn archives_height(host: &Host, _: f32) -> f32 {
    lines(archived(host).len())
}
pub(super) fn archives(host: &mut Host, ui: &mut Ui, rect: Rect, u: f32) {
    let all = archived(host);
    let on = free(host);
    list(host, ui, rect, u, all, |host, ui, id, name, line| {
        let at = Id::new(("set-archive", id));
        row::surface(ui, at, line, u, row::ALERT, None);
        let (right, y) = (line.right() - 1.6 * u, line.center().y);
        let asked = host.local.archive.as_deref() == Some(id);
        if !asked {
            let go = button(ui, at, tr("set.archive.go"), Kind::Danger, right, y, u, on);
            let text = fill("set.archive.one", &[("name", &name)]);
            named(ui, line, go.0.left(), u, &text);
            if go.1 {
                host.local.archive = Some(id.to_owned());
                host.asking = Some("archive");
            }
            return;
        }
        let yes = tr("set.archive.yes");
        let sure = button(ui, at.with("yes"), yes, Kind::Danger, right, y, u, on);
        let left = sure.0.left() - 0.8 * u;
        let no = button(
            ui,
            at.with("no"),
            tr("set.cancel"),
            Kind::Normal,
            left,
            y,
            u,
            true,
        );
        let text = fill("set.archive.question", &[("name", &name)]);
        named(ui, line, no.0.left(), u, &text);
        if sure.1 {
            host.ask(Action::Local(LocalAction::ArchiveProfile(id.to_owned())));
        }
        if sure.1 || no.1 {
            host.local.archive = None;
            host.asking = None;
        }
    });
}

/// One rule: its profile, its mods, and how strict it is.
const RULE: f32 = 11.8;
const CHIP: f32 = 3.;
const ADD: f32 = 4.;

pub(super) fn rules_height(host: &Host, _: f32) -> f32 {
    host.now.profile_rules.len() as f32 * (RULE + GAP) + ADD
}

pub(super) fn rules(host: &mut Host, ui: &mut Ui, rect: Rect, u: f32) {
    let targets = elsewhere(host);
    let names: Vec<_> = targets.iter().map(|(_, name)| name.as_str()).collect();
    let on = free(host);
    let mut moved = None;
    let mut removed = None;
    for (n, rule) in host.now.profile_rules.iter_mut().enumerate() {
        let id = Id::new(("set-rule", n));
        let top = rect.top() + n as f32 * (RULE + GAP) * u;
        let line = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), RULE * u));
        row::surface(ui, id, line, u, SURFACE, None);
        let inner = line.shrink2(vec2(1.6, 0.7) * u);
        let head = inner.with_max_y(inner.top() + 3.6 * u);
        let mut right = head.right();
        let mut small = |icon: Drawing, name: &str, tip: &'static str| {
            let at = Rect::from_min_size(pos2(right - 3.6 * u, head.top()), vec2(3.6, 3.6) * u);
            right = at.left() - 0.6 * u;
            icon_button(ui, id.with(name), at, u, icon, tip)
        };
        if small(drawing::CROSS, "remove", tr("set.rules.remove")) {
            removed = Some(n);
        }
        if n > 0 && small(drawing::UP, "up", tr("set.rules.up")) {
            moved = Some(n);
        }
        let mut at = targets.iter().position(|(id, _)| *id == rule.target);
        let gone = at.is_none();
        let mut shown = names.clone();
        if gone {
            shown.push(tr("set.rules.gone"));
        }
        let mut chosen = at.take().unwrap_or(names.len());
        let list = head.with_max_x(right);
        if Select::new(&shown).show(ui, id, list, u, &mut chosen)
            && let Some((target, _)) = targets.get(chosen)
        {
            rule.target.clone_from(target);
        }
        chips(ui, id, inner.with_min_y(head.bottom() + 0.7 * u), u, rule);
        let foot = Rect::from_min_max(pos2(inner.left(), inner.bottom() - 2.4 * u), inner.max);
        let cell = Region::new(foot.with_max_x(foot.right() - 6. * u));
        let label = Label::new(row::NOTE * u, SECONDARY);
        if rule.required == 0 {
            label.paint(
                ui.painter(),
                cell,
                Align2::LEFT_CENTER,
                tr("set.rules.none"),
            );
        } else {
            label.paint(
                ui.painter(),
                cell,
                Align2::LEFT_CENTER,
                tr("set.rules.exact"),
            );
            let size = vec2(4.8, 2.2) * u;
            let track = Align2::RIGHT_CENTER.align_size_within_rect(size, foot);
            Switch::bare().show(ui, id.with("exact"), track, u, &mut rule.exact);
        }
    }
    let rules = &mut host.now.profile_rules;
    if let Some(n) = removed {
        rules.remove(n);
    } else if let Some(n) = moved {
        rules.swap(n, n - 1);
    }
    let add = rect.with_min_y(rect.bottom() - ADD * u);
    let text = if targets.is_empty() {
        tr("set.rules.alone")
    } else {
        tr("set.rules.add")
    };
    let can = on && !targets.is_empty() && rules.len() < MOST_RULES;
    let id = Id::new("set-rule-add");
    let hit = Button::new(text, Kind::Normal)
        .enabled(can)
        .show(ui, id, add, u);
    if can && hit.clicked {
        rules.push(SwitchRule {
            target: targets[0].0.clone(),
            required: 0,
            exact: true,
        });
    }
}

/// Every mod of a rule, in pink when it is asked for.
fn chips(ui: &Ui, id: Id, rect: Rect, u: f32, rule: &mut SwitchRule) {
    let count = mods::ALL.len() as f32;
    let gap = 0.4 * u;
    let width = (rect.width() - gap * (count - 1.)) / count;
    for (n, &(bit, code, name)) in mods::ALL.iter().enumerate() {
        let left = rect.left() + n as f32 * (width + gap);
        let at = Rect::from_min_size(pos2(left, rect.top()), vec2(width, CHIP * u));
        let on = mods::selected(rule.required, bit);
        let shape = Panel::new(CONTROL).rounded(0.6 * u);
        let hit = press_with(ui, id.with(code), &shape, at, Sense::click());
        let fill = if on { PINK } else { CONTROL };
        let shown = Panel::new(fill.lerp_to_gamma(HOVER, if on { 0. } else { hit.hover }));
        shown.rounded(0.6 * u).paint(ui.painter(), Region::new(at));
        hit.ring(ui.painter(), shape, at, u);
        let ink = if on { INK } else { TEXT };
        let label = Label::new(1.35 * u, ink).bold();
        label.paint(ui.painter(), Region::new(at), Align2::CENTER_CENTER, code);
        kit::tip(ui, &hit, u, name);
        if hit.clicked {
            rule.required = mods::toggle(rule.required, bit);
        }
    }
}

/// A small square with a drawing.
pub(super) fn icon_button(
    ui: &Ui,
    id: Id,
    rect: Rect,
    u: f32,
    icon: Drawing,
    tip: &'static str,
) -> bool {
    let shape = Panel::new(CONTROL).rounded(0.7 * u);
    let hit = press_with(ui, id, &shape, rect, Sense::click());
    let fill = CONTROL.lerp_to_gamma(HOVER, hit.hover);
    Panel::new(fill)
        .rounded(0.7 * u)
        .paint(ui.painter(), Region::new(rect));
    icon.paint(ui.painter(), rect.center(), 1.8 * u, TEXT, 0.);
    hit.ring(ui.painter(), shape, rect, u);
    kit::tip(ui, &hit, u, tip);
    hit.clicked
}
