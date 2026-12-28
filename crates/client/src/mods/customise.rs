//! The settings of the chosen mods, over the right of the columns.
use super::{
    Answer, Facts, Screen,
    about::{self, Kind},
    list,
};
use crate::chips::Chip;
use egui::{Align2, Color32, Id, Rect, Sense, Ui, pos2, vec2};
use ritsu_contracts::{
    Difficulty,
    advanced::Setting,
    picked::{Picked, SEED_MAX},
};
use ritsu_framework::ui::{
    Label, Panel, Region,
    colors::*,
    cue::{self, Cue, Voice},
    drawing,
    kit::{self, Button, Field, Scroll, Select, Slider, Switch},
    press_with,
};
use ritsu_lang::{fill, tr};
use std::hash::{BuildHasher, Hasher};

const LINE: f32 = 4.4;
const NUMBER: f32 = 5.4;
const GAP: f32 = 0.6;
const HEAD: f32 = 4.6;

fn random_seed() -> u64 {
    // Each RandomState has its own keys, so no extra dependency is needed.
    let state = std::collections::hash_map::RandomState::new();
    state.build_hasher().finish() & SEED_MAX
}

/// What Difficulty Adjust starts from, as it keeps the beatmap's own values.
fn own(code: &str, setting: &Setting, map: Option<Difficulty>) -> Option<f64> {
    if code != "DA" {
        return None;
    }
    let map = map?;
    Some(match setting.key {
        "CS" => map.cs,
        "AR" => map.ar,
        "OD" => map.od,
        _ => map.hp,
    })
}

/// Its name on one line, with the numbers under it when there are two.
fn height(kind: &Kind) -> f32 {
    match kind {
        Kind::Number { .. } => NUMBER,
        _ => LINE,
    }
}

impl Screen {
    pub(super) fn settings(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        u: f32,
        facts: &Facts<'_>,
        now: &mut Picked,
        answer: &mut Answer,
    ) {
        let _ = answer;
        let ctx = &ui.ctx().clone();
        let mut codes = now.codes();
        codes.retain(|code| now.customisable(code));
        ui.interact(area, Id::new("mods-settings"), Sense::click());
        let p = ui.painter().clone();
        Panel::new(BACKGROUND)
            .rounded(u)
            .shadow(vec2(-0.6 * u, 0.), 2.4 * u, Color32::from_black_alpha(170))
            .paint(&p, Region::new(area));

        // Its title, then a chip for each mod.
        let mut rows = vec![];
        let (mut x, mut row) = (0., 0);
        let room = area.width() - 2.8 * u;
        for code in codes.iter().filter(|_| codes.len() > 1) {
            let (text, width) = list::chip(ui, now, code, u, false);
            if x > 0. && x + width > room {
                (x, row) = (0., row + 1);
            }
            rows.push((
                *code,
                text,
                Rect::from_min_size(pos2(x, row as f32 * 3. * u), vec2(width, 2.2 * u)),
            ));
            x += width + 0.8 * u;
        }
        let tabs = if rows.is_empty() {
            0.
        } else {
            (row + 1) as f32 * 3. + 0.4
        };
        let head = area.with_max_y(area.top() + (5.6 + tabs) * u);
        Panel::new(RAISED)
            .corners([u, u, 0., 0.])
            .paint(&p, Region::new(head));
        let y = area.top() + 2.8 * u;
        let title = Label::new(2. * u, TEXT).weight(800);
        let left = area.left() + 1.4 * u;
        title.at(&p, pos2(left, y), Align2::LEFT_CENTER, tr("mods.customise"));
        let cross = Rect::from_center_size(pos2(area.right() - 3. * u, y), vec2(3.2, 3.2) * u);
        if button(ui, Id::new("mods-settings-close"), cross, u, |p, ink| {
            drawing::CROSS.paint(p, cross.center(), 1.8 * u, ink, 0.);
        }) {
            self.customise = false;
            cue::play(ctx, Cue::PanelOut);
        }
        for (code, text, at) in &rows {
            let at = at.translate(vec2(left, area.top() + 5.6 * u));
            let id = Id::new(("mods-settings-tab", code));
            let shape = Panel::new(CONTROL).rounded(0.6 * u);
            let around = at.expand(0.3 * u);
            let hit = press_with(ui, id, &shape, around, Sense::click());
            Panel::new(HOVER.gamma_multiply(hit.hover))
                .rounded(0.6 * u)
                .paint(&p, Region::new(around));
            Chip::new(ctx, u, text).paint(&p, at.left(), at.center().y);
            hit.ring(&p, shape, around, u);
            let name = fill("mods.go_to", &[("name", &about::name(code))]);
            kit::tip(ui, &hit, u, &name);
            if hit.clicked {
                self.lead = Some(code);
                self.show = Some(code);
            }
        }

        let view = Rect::from_min_max(
            pos2(left, head.bottom()),
            pos2(area.right() - 0.6 * u, area.bottom()),
        );
        let id = Id::new("mods-settings-scroll");
        let mut scroll = Scroll::load(ui, id);
        if self.lead.is_none() && scroll.offset() > 0. && codes.len() == 1 {
            scroll.reveal(0., 0., view.height());
        }
        let plain = facts.insight.map(|i| i.plain);
        let map = plain.or(facts.map.and_then(|(_, map)| map.difficulty));
        let mut inside = list::child(ui, view);
        let width = view.width() - 1.4 * u;
        let mut top = 0.;
        let before = now.clone();
        for code in &codes {
            if self.lead == Some(*code) {
                scroll.lead(top);
                self.lead = None;
            }
            let at = pos2(view.left(), view.top() + top - scroll.offset());
            top += section(&mut inside, at, width, view, u, code, map, now);
        }
        // A change that hides a row does not move the others under the pointer.
        if *now != before {
            ctx.request_repaint();
        }
        scroll.update(ui, id, view, top + 1.2 * u, u);
        scroll.save(ui, id);
        if ui.rect_contains_pointer(area) {
            // What is under does not turn with it.
            ctx.input_mut(|i| i.smooth_scroll_delta = egui::Vec2::ZERO);
        }
    }
}

/// One mod and all its settings. Returns its height.
#[allow(clippy::too_many_arguments)]
fn section(
    ui: &mut Ui,
    at: egui::Pos2,
    width: f32,
    view: Rect,
    u: f32,
    code: &'static str,
    map: Option<Difficulty>,
    now: &mut Picked,
) -> f32 {
    let base = Id::new(("mod-settings", code));
    let mut y = at.y;
    let head = Rect::from_min_size(at, vec2(width, HEAD * u));
    y += HEAD * u;
    if head.intersects(view) {
        let p = ui.painter().clone();
        let middle = head.center().y + 0.2 * u;
        let text = about::label(now, code);
        let x = Chip::new(ui.ctx(), u, &text).paint(&p, at.x, middle) + u;
        let name = Label::new(1.7 * u, TEXT).bold();
        let reset = Label::new(1.4 * u, LILAC).bold();
        let words = tr("mods.reset");
        let side = reset.measure(ui.ctx(), words).x + 1.6 * u;
        let cell = Rect::from_x_y_ranges(
            x..=head.right() - side - 0.6 * u,
            middle - 1.4 * u..=middle + 1.4 * u,
        );
        name.paint(
            &p,
            Region::new(cell),
            Align2::LEFT_CENTER,
            about::name(code),
        );
        if now.changed(code) {
            let area = Rect::from_center_size(
                pos2(head.right() - 0.5 * side, middle),
                vec2(side, 2.6 * u),
            );
            if button(ui, base.with("reset"), area, u, |p, _| {
                reset.at(p, area.center(), Align2::CENTER_CENTER, words);
            }) {
                for setting in now.settings(code) {
                    now.store(code, setting, setting.default);
                }
                cue::play(ui.ctx(), Cue::Off);
            }
        }
    }
    if let Some(seed) = now.seed(code) {
        let rect = Rect::from_min_size(pos2(at.x, y), vec2(width, LINE * u));
        y += (LINE + GAP) * u;
        if rect.intersects(view)
            && let Some(seed) = seed_row(ui, base.with("seed"), rect, u, seed)
        {
            now.set_seed(seed);
        }
    }
    for setting in now.settings(code) {
        if !about::applies(now, code, setting) {
            continue;
        }
        let (name, kind) = about::setting(code, setting);
        let rect = Rect::from_min_size(pos2(at.x, y), vec2(width, height(&kind) * u));
        y += rect.height() + GAP * u;
        if !rect.intersects(view) {
            continue;
        }
        let id = base.with(setting.key);
        let value = now.value(code, setting);
        let next = match kind {
            Kind::Switch => {
                let mut on = value != 0.;
                let row = Switch::new(name).usual(setting.default != 0.);
                row.show(ui, id, rect, u, &mut on)
                    .then_some(f64::from(u8::from(on)))
            }
            Kind::List(names) => pick(ui, id, rect, u, name, &names, setting.default, value),
            Kind::Number { unit } => {
                let own = own(code, setting, map);
                // -1 keeps the beatmap's value: show it, from zero.
                let usual = own.unwrap_or(setting.default);
                let min = if own.is_some() { 0. } else { setting.min };
                let mut shown = if own.is_some() && value < 0. {
                    usual
                } else {
                    value
                };
                let row = Slider::new(name, min, setting.max, setting.step)
                    .decimals(setting.decimals())
                    .suffix(unit)
                    .usual(usual);
                let moved = row.show(ui, id, rect, u, &mut shown);
                let back = (shown - usual).abs() < 1e-9;
                moved.then_some(if back { setting.default } else { shown })
            }
        };
        if let Some(next) = next {
            now.store(code, setting, next);
        }
    }
    y - at.y
}

#[allow(clippy::too_many_arguments)]
fn pick(
    ui: &Ui,
    id: Id,
    rect: Rect,
    u: f32,
    name: &str,
    names: &[String],
    usual: f64,
    value: f64,
) -> Option<f64> {
    let free = kit::row(ui, id, rect, u, name);
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let mut row = value.max(0.) as usize;
    let cell = free.anchor(Align2::RIGHT_CENTER, vec2(18., 3.2) * u);
    let changed = Select::new(&names).show(ui, id.with("list"), cell.rect, u, &mut row);
    if value != usual {
        let at = cell.rect.left_center() - vec2(0.6 * u, 0.);
        if kit::reset(ui, id, at, u) {
            return Some(usual);
        }
    }
    changed.then_some(row as f64)
}

/// The same seed gives the same beatmap: it can be typed, or drawn again.
fn seed_row(ui: &mut Ui, id: Id, rect: Rect, u: f32, seed: u64) -> Option<u64> {
    let free = kit::row(ui, id, rect, u, tr("mods.seed")).rect;
    let words = tr("mods.new_seed");
    let label = Label::new(1.7 * u, TEXT).bold();
    let width = label.measure(ui.ctx(), words).x + 2.8 * u;
    let new = Rect::from_center_size(
        pos2(free.right() - 0.5 * width, free.center().y),
        vec2(width, 3.2 * u),
    );
    let field = new
        .with_max_x(new.left() - 0.6 * u)
        .with_min_x((new.left() - 14.6 * u).max(free.left()));
    let typing = ui.memory(|m| m.has_focus(id.with("text")));
    let known = ui.data(|d| d.get_temp::<String>(id));
    let mut text = known.filter(|_| typing).unwrap_or_else(|| seed.to_string());
    Panel::new(FIELD)
        .rounded(0.6 * u)
        .outline(0.2 * u, if typing { LILAC } else { Color32::TRANSPARENT })
        .paint(ui.painter(), Region::new(field));
    let cell = field.shrink2(vec2(1. * u, 0.));
    let hit =
        Field::new("")
            .size(1.5)
            .bare()
            .most(10)
            .show(ui, id.with("text"), cell, u, &mut text);
    text.retain(|c| c.is_ascii_digit());
    ui.data_mut(|d| d.insert_temp(id, text.clone()));
    let button = Button::new(words, kit::Kind::Normal).show(ui, id.with("new"), new, u);
    if button.clicked {
        return Some(random_seed());
    }
    let typed = text.parse::<u64>().ok().map(|v| v.min(SEED_MAX));
    typed.filter(|v| hit.lost_focus() && *v != seed)
}

fn button(ui: &Ui, id: Id, rect: Rect, u: f32, draw: impl FnOnce(&egui::Painter, Color32)) -> bool {
    let shape = Panel::new(CONTROL).rounded(0.7 * u);
    let hit = press_with(ui, id, &shape, rect, Sense::click());
    cue::voice(ui.ctx(), id, Voice(Some(Cue::HoverButton), None));
    let p = ui.painter();
    Panel::new(CONTROL.gamma_multiply(hit.hover))
        .rounded(0.7 * u)
        .paint(p, Region::new(rect));
    draw(p, SECONDARY.lerp_to_gamma(TEXT, hit.hover));
    hit.ring(p, shape, rect, u);
    hit.clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn difficulty_adjust_starts_from_the_beatmap() {
        let spec = ritsu_contracts::advanced::spec("DA").unwrap();
        let map = Difficulty {
            cs: 4.2,
            ar: 9.3,
            od: 8.5,
            hp: 6.,
            ..Default::default()
        };
        let all: Vec<_> = spec
            .settings
            .iter()
            .map(|s| own("DA", s, Some(map)))
            .collect();
        for value in [4.2, 9.3, 8.5, 6.] {
            assert!(all.contains(&Some(value)), "{value}");
        }
        assert_eq!(own("DA", &spec.settings[0], None), None);
        let speed = &ritsu_contracts::advanced::spec("DT").unwrap().settings[0];
        assert_eq!(own("DT", speed, Some(map)), None);
    }

    #[test]
    fn a_seed_is_drawn_within_its_limits() {
        let seeds: Vec<_> = (0..20).map(|_| random_seed()).collect();
        assert!(seeds.iter().all(|seed| *seed <= SEED_MAX));
        assert!(seeds.iter().any(|seed| *seed != seeds[0]));
    }
}
