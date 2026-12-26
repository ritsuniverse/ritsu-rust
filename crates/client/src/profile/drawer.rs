//! The settings of the profile itself, on the right of the page.
use super::{blocks::*, *};
use egui::{Align2, Sense};
use ritsu_contracts::{mods, profiles::page::Rule};
use ritsu_framework::ui::{
    kit::{self, Button, Kind as Look9, Switch},
    motion, press_with,
};

const WIDTH: f32 = 64.;
/// The colours a page can take.
const COLOURS: [u32; 8] = [
    0xff66ab, 0xff5a5a, 0xff9f43, 0xffd966, 0x7fd66b, 0x4cc9c0, 0x5b9bff, 0xa58cf0,
];
/// Mods a rule can name, as the preview orders them.
const MODS: [&str; 10] = ["NF", "EZ", "HT", "HR", "DT", "NC", "HD", "FL", "SD", "PF"];

/// Open, or on its way out.
#[derive(Default)]
pub(super) struct Drawer {
    /// Bring the mod rules into view.
    pub rules: bool,
    pub closing: bool,
}

impl Page {
    pub(super) fn toggle_drawer(&mut self, rules: Option<bool>) {
        match &mut self.drawer {
            Some(drawer) if rules.is_none() => drawer.closing = !drawer.closing,
            _ => {
                self.drawer = Some(Drawer {
                    rules: rules == Some(true),
                    closing: false,
                });
            }
        }
    }
    fn close_drawer(&mut self) {
        if let Some(drawer) = &mut self.drawer {
            drawer.closing = true;
        }
    }

    pub(super) fn drawer(&mut self, ui: &mut Ui, body: Rect, facts: &Facts<'_>, modal: bool) {
        let ctx = ui.ctx().clone();
        let u = facts.u;
        let id = Id::new("profile-drawer");
        let wanted = self.drawer.as_ref().is_some_and(|d| !d.closing);
        let shown = motion::toggle(&ctx, id.with("open"), wanted, 0.2);
        let Some(drawer) = &mut self.drawer else {
            return;
        };
        if drawer.closing && shown == 0. {
            self.drawer = None;
            return;
        }
        let lead = std::mem::take(&mut drawer.rules);
        let width = (WIDTH * u)
            .min(body.width() * 0.6)
            .max(44. * u)
            .min(body.width());
        let bottom = body.bottom() - footer::HEIGHT * u;
        let slide = (1. - motion::out_quint(shown)) * width;
        let panel = Rect::from_min_max(
            pos2(body.right() - width, body.top()),
            pos2(body.right(), bottom),
        )
        .translate(vec2(slide, 0.));
        let clip = body.with_max_y(bottom);
        let ui = &mut ui.new_child(UiBuilder::new().max_rect(panel));
        ui.set_clip_rect(clip.intersect(ui.clip_rect()));
        if modal {
            ui.disable();
        }
        ui.interact(panel, id.with("under"), Sense::click_and_drag());
        Panel::new(Color32::from_rgb(28, 26, 39))
            .shadow(vec2(-2. * u, 0.), 6. * u, Color32::from_black_alpha(170))
            .paint(ui.painter(), Region::new(panel));
        let Some(card) = facts.card() else { return };
        let title = Label::new(2.5 * u, TEXT).bold();
        let at = pos2(panel.left() + 3. * u, panel.top() + 3.4 * u);
        line(ui.painter(), at, panel.right() - 7. * u, title, &card.name);
        let at = pos2(panel.right() - 3.9 * u, at.y);
        let close = icon(
            ui,
            id.with("close"),
            at,
            u,
            drawing::CROSS,
            tr("prof.close"),
        );
        let typing = self.naming.is_some();
        if close || wanted && !typing && !modal && escape(&ctx, id) {
            self.close_drawer();
        }
        let view = panel.with_min_y(panel.top() + 6. * u);
        let mut scroll = Scroll::load(ui, id);
        let tall = id.with("tall");
        let content = ui.data(|d| d.get_temp::<f32>(tall)).unwrap_or(0.);
        if lead {
            let to = ui
                .data(|d| d.get_temp::<f32>(id.with("rules")))
                .unwrap_or(0.);
            scroll.lead(to);
        }
        scroll.update(ui, id, view, content, u);
        let top = view.top() - scroll.offset();
        let bottom = {
            let ui = &mut ui.new_child(UiBuilder::new().max_rect(view));
            ui.set_clip_rect(view.intersect(ui.clip_rect()));
            let area = view.shrink2(vec2(3. * u, 0.));
            self.settings(ui, area, top, facts, card)
        };
        ui.data_mut(|d| d.insert_temp(tall, bottom - top + 2. * u));
        scroll.save(ui, id);
    }

    fn settings(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        top: f32,
        facts: &Facts<'_>,
        card: &Card,
    ) -> f32 {
        let u = facts.u;
        let id = Id::new("profile-set");
        let mut y = part(ui, area, top, u, tr("prof.set.identity"), false);
        // Its picture, its name, its flag and its banner.
        let face = Rect::from_min_size(pos2(area.left(), y), Vec2::splat(9. * u));
        self.small_face(ui, face, facts, card);
        let mut x = face.right() + 2.4 * u;
        for (name, what) in [
            (tr("prof.rename"), 0),
            (tr("prof.flag"), 1),
            (tr("prof.banner"), 2),
        ] {
            let width = Label::new(1.7 * u, TEXT).bold().measure(ui.ctx(), name).x + 3.4 * u;
            let rect =
                Rect::from_min_size(pos2(x, face.center().y - 2.1 * u), vec2(width, 4.2 * u));
            let button = Button::new(name, Look9::Normal);
            if button.show(ui, id.with(("who", what)), rect, u).clicked {
                match what {
                    0 => {
                        self.close_drawer();
                        self.start_naming(card);
                    }
                    1 => self.dialog = Some(menus::Dialog::Flag(card.country.clone())),
                    _ => self.ask(ui.ctx(), menus::Subject::Banner),
                }
            }
            x = rect.right() + 0.8 * u;
        }
        y = face.bottom() + u;
        y = self.swatches(ui, area, y, facts, card);

        y = part(ui, area, y, u, tr("prof.set.counts"), true);
        let before = facts.report.counting;
        let mut now = before;
        // The other modes have neither.
        let standard = facts.mode == Ruleset::Osu;
        if standard {
            y = switch(
                ui,
                id.with("assist"),
                area,
                y,
                u,
                tr("prof.set.assist"),
                &mut now.assist,
            );
        }
        y = switch(
            ui,
            id.with("every"),
            area,
            y,
            u,
            tr("prof.set.every"),
            &mut now.every_map,
        );
        if now.every_map {
            let mut kept = !now.skip_modified;
            y = switch(
                ui,
                id.with("modified"),
                area,
                y,
                u,
                tr("prof.set.modified"),
                &mut kept,
            );
            now.skip_modified = !kept;
        } else if standard {
            y = switch(
                ui,
                id.with("mods"),
                area,
                y,
                u,
                tr("prof.set.mods"),
                &mut now.unranked_mods,
            );
        }
        if now != before {
            self.push(Do::Ask(Ask::Rules(now)));
        }
        let (again, bottom) = deed(
            ui,
            id.with("again"),
            area,
            y,
            u,
            (tr("prof.set.again"), tr("prof.set.again_more")),
            Button::new(tr("prof.set.again_go"), Look9::Normal).enabled(!facts.busy),
        );
        if again {
            self.push(Do::Ask(Ask::Estimate));
        }
        y = bottom;

        let start = y;
        ui.data_mut(|d| d.insert_temp(Id::new("profile-drawer").with("rules"), start - top));
        y = part(ui, area, y, u, tr("prof.set.rules"), true);
        y = self.rules(ui, area, y, facts, card);

        y = part(ui, area, y, u, tr("prof.set.more"), true);
        let (go, bottom) = deed(
            ui,
            id.with("auto"),
            area,
            y,
            u,
            (tr("prof.set.auto"), tr("prof.set.auto_more")),
            Button::new(tr("prof.set.open"), Look9::Normal),
        );
        if go {
            self.push(Do::Switching);
        }
        let (go, bottom) = deed(
            ui,
            id.with("export"),
            area,
            bottom,
            u,
            (tr("prof.set.export"), tr("prof.set.export_more")),
            Button::new(tr("prof.set.export_go"), Look9::Normal),
        );
        if go {
            self.push(Do::ExportTop);
        }
        y = bottom;

        let first = facts.cards.len() < 2 || card.id == "local-001";
        y = part(ui, area, y, u, tr("prof.set.danger"), true);
        let note = if first {
            tr("prof.set.only_one")
        } else {
            tr("prof.set.archive_more")
        };
        let (go, bottom) = deed(
            ui,
            id.with("archive"),
            area,
            y,
            u,
            (tr("prof.set.archive"), note),
            Button::new(tr("prof.set.archive_go"), Look9::Danger).enabled(!first && !facts.busy),
        );
        if go {
            self.dialog = Some(menus::Dialog::Archive(card.id.clone()));
        }
        bottom
    }

    fn small_face(&mut self, ui: &Ui, rect: Rect, facts: &Facts<'_>, card: &Card) {
        let u = facts.u;
        let shape = Panel::new(CONTROL).rounded(1.6 * u);
        let id = Id::new("profile-set-face");
        let hit = press_with(ui, id, &shape, rect, Sense::click());
        face(ui.painter(), rect, 1.6 * u, card, self.faces.get(&card.id));
        hit.ring(ui.painter(), shape, rect, u);
        kit::tip(ui, &hit, u, tr("prof.picture_tip"));
        if hit.clicked || hit.secondary {
            self.ask(ui.ctx(), menus::Subject::Picture);
        }
    }

    /// The colour of the profile, which its page can take.
    fn swatches(&mut self, ui: &Ui, area: Rect, y: f32, facts: &Facts<'_>, card: &Card) -> f32 {
        let u = facts.u;
        let fixed = card.sheet.death != Death::Never;
        let note = if fixed {
            tr("prof.set.colour_fixed")
        } else if facts.look.coloured {
            tr("prof.set.colour_on")
        } else {
            tr("prof.set.colour_off")
        };
        let step = 3.5 * u;
        let wide = step * COLOURS.len() as f32;
        let room = area.with_max_x(area.right() - wide - u);
        let bottom = named(ui, room, y, u, tr("prof.set.colour"), note);
        if fixed {
            return bottom;
        }
        let now = colours(card)[1];
        for (i, hex) in COLOURS.into_iter().enumerate() {
            let rgb = [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8];
            let ink = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
            let x = area.right() - wide + (i as f32 + 0.5) * step;
            let cell = Rect::from_center_size(pos2(x, (y + bottom) * 0.5), Vec2::splat(2.8 * u));
            let shape = Panel::new(ink).rounded(1.4 * u);
            let id = Id::new("profile-colour").with(i);
            let hit = press_with(ui, id, &shape, cell, Sense::click());
            let size = 1.4 * u * (1. - 0.08 * hit.held);
            let p = ui.painter();
            p.circle_filled(cell.center(), size, ink);
            if ink == now {
                let ring = egui::Stroke::new(0.25 * u, Color32::WHITE);
                p.circle_stroke(cell.center(), 1.68 * u, ring);
            }
            hit.ring(p, shape, cell, u);
            // A click on the one in use takes it away again.
            if hit.clicked || hit.secondary {
                let clear = hit.secondary || card.sheet.colour == Some(rgb);
                let sheet = Sheet {
                    colour: (!clear).then_some(rgb),
                    ..card.sheet
                };
                self.push(Do::Ask(Ask::Sheet(sheet)));
                if !clear && !facts.look.coloured {
                    self.push(Do::Look(Look {
                        coloured: true,
                        ..facts.look
                    }));
                }
            }
        }
        bottom
    }

    fn rules(&mut self, ui: &Ui, area: Rect, y: f32, facts: &Facts<'_>, card: &Card) -> f32 {
        let u = facts.u;
        let sheet = card.sheet;
        let names: Vec<_> = Rule::ALL.iter().map(|rule| words::rule(*rule)).collect();
        let mut at = Rule::ALL.iter().position(|r| *r == sheet.rule).unwrap_or(0);
        let rect = Rect::from_min_size(
            pos2(area.right() - 32. * u, y + 0.4 * u),
            vec2(32., 4.2) * u,
        );
        let label = Label::new(1.7 * u, TEXT);
        let at_name = pos2(area.left(), rect.center().y);
        line(
            ui.painter(),
            at_name,
            rect.left() - u,
            label,
            tr("prof.set.this"),
        );
        let select = Select::new(&names);
        if select.show(ui, Id::new("profile-rule"), rect, u, &mut at) {
            self.push(Do::Ask(Ask::Sheet(Sheet {
                rule: Rule::ALL[at],
                ..sheet
            })));
        }
        let mut y = rect.bottom() + 1.2 * u;
        if sheet.rule == Rule::Free {
            return y;
        }
        let mut x = area.left();
        for code in MODS {
            let Some(&(bit, _, name)) = mods::ALL.iter().find(|m| m.1 == code) else {
                continue;
            };
            let chip = crate::chips::Chip::new(ui.ctx(), 1.15 * u, code);
            let width = chip.width(ui.ctx());
            if x + width > area.right() {
                x = area.left();
                y += 3.4 * u;
            }
            let cell = Rect::from_min_size(pos2(x, y), vec2(width, 2.55 * u));
            let on = mods::selected(sheet.mods, bit);
            let shape = Panel::new(CONTROL).rounded(0.7 * u).slanted();
            let id = Id::new("profile-rule-mod").with(code);
            let hit = press_with(ui, id, &shape, cell, Sense::click());
            let mut p = ui.painter().clone();
            let light = if on { 1. } else { 0.45 + 0.3 * hit.hover };
            p.multiply_opacity(light);
            crate::chips::Chip::new(ui.ctx(), 1.15 * u, code).paint(&p, x, cell.center().y);
            if on {
                shape
                    .outline(0.22 * u, Color32::WHITE)
                    .paint(&p, Region::new(cell));
                crate::chips::Chip::new(ui.ctx(), 1.15 * u, code).paint(&p, x, cell.center().y);
            }
            hit.ring(ui.painter(), shape, cell, u);
            kit::tip(ui, &hit, u, name);
            if hit.clicked {
                self.push(Do::Ask(Ask::Sheet(Sheet {
                    mods: mods::toggle(sheet.mods, bit),
                    ..sheet
                })));
            }
            x = cell.right() + 0.9 * u;
        }
        y += 3.6 * u;
        if sheet.mods == 0 {
            y = nothing(ui, area, y - 1.2 * u, u, tr("prof.set.no_rule"));
        }
        y
    }
}

/// The name of a group of settings. Returns where they start.
fn part(ui: &Ui, area: Rect, y: f32, u: f32, name: &str, edge: bool) -> f32 {
    let y = if edge { y + 1.4 * u } else { y };
    let p = ui.painter();
    if edge {
        let ink = veil(BACK, 20);
        p.hline(area.x_range(), y, egui::Stroke::new(1f32, ink));
    }
    let label = Label::new(1.7 * u, SECONDARY).bold();
    let at = pos2(area.left(), y + 2.4 * u);
    label.at(p, at, Align2::LEFT_CENTER, name);
    y + 4.4 * u
}

/// A name and what it does. Returns its bottom.
fn named(ui: &Ui, area: Rect, y: f32, u: f32, name: &str, note: &str) -> f32 {
    let p = ui.painter();
    let at = pos2(area.left(), y + 1.5 * u);
    line(p, at, area.right(), Label::new(1.7 * u, TEXT), name);
    let small = Label::new(1.4 * u, SECONDARY);
    let mut y = y + 3.6 * u;
    for text in small.lines(ui.ctx(), note, area.width()) {
        line(p, pos2(area.left(), y), area.right(), small, &text);
        y += 1.9 * u;
    }
    y + 0.2 * u
}

fn switch(
    ui: &Ui,
    id: Id,
    area: Rect,
    y: f32,
    u: f32,
    name: &'static str,
    value: &mut bool,
) -> f32 {
    let rect = Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), 4.4 * u));
    Switch::new(name).show(ui, id, rect, u, value);
    rect.bottom() + 0.5 * u
}

/// Something to do, with its button on the right.
fn deed(
    ui: &Ui,
    id: Id,
    area: Rect,
    y: f32,
    u: f32,
    (name, note): (&str, &str),
    button: Button<'_>,
) -> (bool, f32) {
    let wide = 15. * u;
    let room = area.with_max_x(area.right() - wide - 1.6 * u);
    let bottom = named(ui, room, y + 0.4 * u, u, name, note);
    let middle = (y + 0.4 * u + bottom) * 0.5;
    let rect = Rect::from_min_size(
        pos2(area.right() - wide, middle - 2.1 * u),
        vec2(wide, 4.2 * u),
    );
    (button.show(ui, id, rect, u).clicked, bottom + 0.6 * u)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::head::framed;
    #[test]
    fn a_banner_never_shows_past_its_edges() {
        for size in [vec2(1., 500.), vec2(500., 1.), vec2(1920., 1080.)] {
            for focal in [[0., 0.], [1., 1.]] {
                let uv = framed(vec2(780., 160.), size, 3.8, focal);
                let whole = Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)).expand(1e-4);
                assert!(whole.contains_rect(uv), "{size:?} {focal:?} {uv:?}");
            }
        }
    }
}
