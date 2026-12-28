//! The rules that switch between the profiles of this computer. The profiles
//! themselves are managed on their own page.
use super::{Host, row};
use crate::theme::*;
use egui::{Align2, Id, Rect, Sense, Ui, pos2, vec2};
use ritsu_contracts::{mods, profiles::SwitchRule};
use ritsu_framework::ui::{
    Label, Panel, Region,
    drawing::{self, Drawing},
    kit::{self, Button, Kind, Select, Switch},
    press_with,
};
use ritsu_lang::tr;

/// Between two rules, in units.
const GAP: f32 = 0.6;
const MOST_RULES: usize = 32;

fn free(host: &Host) -> bool {
    host.local.manage && !host.local.busy
}

fn elsewhere(host: &Host) -> Vec<(String, String)> {
    let all = host.local.profiles.iter();
    all.filter(|(id, _)| *id != host.local.active)
        .cloned()
        .collect()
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
