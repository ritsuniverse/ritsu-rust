//! Who the profile is: its picture, its name, the other profiles and its
//! badges. Then the tabs, and the layout with all of it on the side.
use super::{blocks::*, *};
use egui::{Align2, Sense};
use ritsu_contracts::profiles::{calendar, mastery, page::Showcase};
use ritsu_framework::ui::{
    Gradient, Press,
    kit::{self, Button, Field, Kind as Button9},
    press_with,
};

/// Something dragged to another place of its row.
#[derive(Clone, Debug)]
pub(super) enum Drag {
    Profile(String, Vec<String>),
    Tab(Section, Vec<Section>),
}

/// Where a cell goes when the pointer is at `x`: past the middle of another one.
pub(super) fn target(cells: &[Rect], from: usize, x: f32) -> usize {
    let Some(over) = cells.iter().position(|c| c.x_range().contains(x)) else {
        return from;
    };
    let middle = cells[over].center().x;
    if over > from && x > middle || over < from && x < middle {
        over
    } else {
        from
    }
}
fn shift<T>(list: &mut Vec<T>, from: usize, to: usize) {
    if from != to && from < list.len() && to < list.len() {
        let moved = list.remove(from);
        list.insert(to, moved);
    }
}

impl Page {
    /// Returns where the rest of the page starts.
    pub(super) fn head(
        &mut self,
        ui: &mut Ui,
        view: Rect,
        area: Rect,
        top: f32,
        facts: &Facts<'_>,
    ) -> f32 {
        let u = facts.u;
        let small = facts.look.layout != Layout::Page;
        let slim = area.width() < 120. * u;
        let (over, face_size, under) = if small {
            (3., 8.4, 1.4)
        } else {
            (15., 14.4, 2.2)
        };
        // The badges go under the name when there is no room next to it.
        let extra = if slim && facts.look.showcase != Showcase::Hidden {
            9.
        } else {
            0.
        };
        let face_top = top + over * u;
        let bottom = face_top + (face_size + under + extra) * u;
        let banner = Rect::from_min_max(
            pos2(view.left(), top),
            pos2(
                view.right(),
                bottom - if small { 0. } else { (8.4 + extra) * u },
            ),
        );
        self.banner(ui, banner, facts, if small { 0.75 } else { 1. });
        let face_rect =
            Rect::from_min_size(pos2(area.left(), face_top), Vec2::splat(face_size * u));
        self.face(ui, face_rect, facts);
        let mut right = area.right();
        if facts.look.showcase != Showcase::Hidden {
            let size = if small || slim { 8. } else { 9.6 };
            if slim {
                let y = bottom - 5.2 * u;
                let line = Rect::from_min_max(
                    pos2(area.left() - 2.4 * u, y - 4. * u),
                    pos2(right, y + 4. * u),
                );
                self.showcase(ui, line, facts, size, true);
            } else {
                let y = if small {
                    face_rect.center().y
                } else {
                    face_rect.bottom() - 3.8 * u
                };
                let line =
                    Rect::from_min_max(pos2(area.left(), y - 5. * u), pos2(right, y + 5. * u));
                right = self.showcase(ui, line, facts, size, false) - 2.6 * u;
            }
        }
        let id = Rect::from_min_max(
            pos2(face_rect.right() + 2.6 * u, face_top),
            pos2(right, face_rect.bottom()),
        );
        let name = if small { 3.8 } else { 4.8 } * u;
        let first = if small {
            id.top()
        } else {
            id.bottom() - 12.8 * u
        };
        self.name(ui, id.with_min_y(first).with_max_y(first + name), facts);
        let chips = first + name + 0.7 * u;
        self.chips(ui, id.with_min_y(chips).with_max_y(chips + 3.8 * u), facts);
        if !small {
            let y = chips + 5.6 * u;
            self.about(ui, pos2(id.left(), y), id.right(), facts);
        }
        self.strip(ui, area, bottom, facts)
    }

    /// The picture above, or the colours of the profile.
    fn banner(&mut self, ui: &mut Ui, rect: Rect, facts: &Facts<'_>, opacity: f32) {
        let u = facts.u;
        let mut p = ui.painter().clone();
        p.multiply_opacity(opacity);
        let id = Id::new("profile-banner");
        let framing = self.framing.is_some();
        if let Some(banner) = &self.banner {
            let (focal, zoom) = self.framing.unwrap_or((banner.focal, banner.zoom));
            let size = banner.texture.size_vec2();
            let uv = framed(rect.size(), size, zoom, focal);
            p.image(banner.texture.id(), rect, uv, Color32::WHITE);
            if let Some((focal, zoom)) = &mut self.framing {
                let hit = ui.interact(rect, id, Sense::drag());
                let hit = hit.on_hover_cursor(egui::CursorIcon::Grab);
                if hit.dragged() {
                    let by = hit.drag_delta() * uv.size() / rect.size();
                    let to = uv.center() - by;
                    let to = framed(rect.size(), size, *zoom, [to.x, to.y]).center();
                    *focal = [to.x, to.y];
                }
                if ui.rect_contains_pointer(rect) {
                    let wheel = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y));
                    *zoom = (*zoom * (wheel / 400.).exp()).clamp(1., 4.);
                }
            }
        } else if let Some(card) = facts.card() {
            let fill = Panel::new(CONTROL).gradient(three(colours(card)));
            fill.paint(&p, Region::new(rect));
        }
        if !framing {
            let clear = facts.tone.back.gamma_multiply(0.);
            // A low one has the name and the badges over all of it.
            let low = self.banner.is_some() && rect.height() < 16. * facts.u;
            let top = if low { 0.5 } else { 0. };
            let shade = Gradient::vertical(clear, facts.tone.back).stops(&[
                (0., facts.tone.back.gamma_multiply(top)),
                (0.35, facts.tone.back.gamma_multiply(top)),
                (1., facts.tone.back.gamma_multiply(0.85)),
            ]);
            Panel::new(clear)
                .gradient(shade)
                .paint(&p, Region::new(rect));
            // What is drawn over it comes later, and answers first.
            let hit = ui.interact(rect, id, Sense::CLICK);
            if hit.secondary_clicked() {
                self.ask(ui.ctx(), menus::Subject::Banner);
            }
            return;
        }
        let ring = Panel::new(CONTROL).ring(0.3 * u, LILAC);
        ring.paint(&p, Region::new(rect.shrink(0.3 * u)));
        let hint = Label::new(1.6 * u, TEXT).bold();
        let text = tr("prof.frame");
        let wide = hint.measure(ui.ctx(), text).x;
        let box_size = vec2(wide + 26. * u, 5.2 * u);
        let min = pos2(rect.right() - box_size.x - 3. * u, rect.top() + 1.6 * u);
        let panel = Rect::from_min_size(min, box_size);
        ui.interact(panel, id.with("bar"), Sense::click_and_drag());
        Panel::new(facts.tone.back.gamma_multiply(0.92))
            .rounded(u)
            .paint(&p, Region::new(panel));
        let at = pos2(panel.left() + 1.8 * u, panel.center().y);
        hint.at(&p, at, Align2::LEFT_CENTER, text);
        let cell = |from_right: f32| {
            Rect::from_min_size(
                pos2(panel.right() - from_right * u, panel.top() + 0.7 * u),
                vec2(10., 3.8) * u,
            )
        };
        let save = Button::new(tr("prof.save"), Button9::Primary);
        let save = save.show(ui, id.with("save"), cell(10.8), u).clicked;
        let cancel = Button::new(tr("set.cancel"), Button9::Normal);
        let cancel = cancel.show(ui, id.with("cancel"), cell(21.8), u).clicked;
        if save && let Some((focal, zoom)) = self.framing.take() {
            if let Some(banner) = &mut self.banner {
                (banner.focal, banner.zoom) = (focal, zoom);
            }
            let ask = ritsu_contracts::profiles::page::Banner::Frame(focal, zoom);
            self.push(Do::Ask(Ask::Banner(ask)));
        }
        if cancel {
            self.framing = None;
        }
    }

    pub(super) fn face(&mut self, ui: &Ui, rect: Rect, facts: &Facts<'_>) {
        let u = facts.u;
        let Some(card) = facts.card() else { return };
        let round = rect.height() / 6.;
        let shape = Panel::new(CONTROL).rounded(round);
        let hit = press_with(ui, Id::new("profile-face"), &shape, rect, Sense::click());
        let p = ui.painter();
        shape
            .shadow(vec2(0., 0.8 * u), 2.4 * u, Color32::from_black_alpha(136))
            .paint(p, Region::new(rect));
        blocks::face(p, rect, round, card, self.faces.get(&card.id));
        if hit.hover > 0. {
            Panel::new(Color32::WHITE.gamma_multiply(0.05 * hit.hover))
                .rounded(round)
                .paint(p, Region::new(rect));
        }
        hit.ring(p, shape, rect, u);
        kit::tip(ui, &hit, u, tr("prof.picture_tip"));
        if hit.clicked || hit.secondary {
            self.ask(ui.ctx(), menus::Subject::Picture);
        }
    }

    /// Flag, name and the pencil that changes it.
    pub(super) fn name(&mut self, ui: &mut Ui, rect: Rect, facts: &Facts<'_>) {
        let u = facts.u;
        let y = rect.center().y;
        let Some(card) = facts.card() else { return };
        let flag = Rect::from_center_size(pos2(rect.left() + 1.6 * u, y), vec2(3.2, 2.2) * u);
        let shape = Panel::new(CONTROL).rounded(0.4 * u);
        let hit = press_with(ui, Id::new("profile-flag"), &shape, flag, Sense::click());
        flags::paint(ui.painter(), flag, &card.country);
        hit.ring(ui.painter(), shape, flag, u);
        kit::tip(ui, &hit, u, tr("prof.flag_tip"));
        if hit.clicked || hit.secondary {
            self.dialog = Some(menus::Dialog::flag(&card.country));
        }
        let x = flag.right() + u;
        let size = (rect.height() / u * 0.73).min(3.5);
        if let Some(naming) = &mut self.naming {
            let field = Rect::from_min_max(
                pos2(x, y - 2.2 * u),
                pos2((x + 34. * u).min(rect.right() - 4. * u), y + 2.2 * u),
            );
            let id = Id::new("profile-rename");
            let edit = Field::new(tr("prof.name"))
                .size(2.4)
                .most(32)
                .fill(facts.tone.control);
            let answer = edit.show(ui, id, field, u, &mut naming.text);
            if std::mem::take(&mut naming.fresh) {
                menus::take_all(ui.ctx(), id, &naming.text);
            }
            let enter = answer.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let left = answer.lost_focus() && !enter;
            let at = pos2(field.right() + 2.2 * u, y);
            let ok = icon(ui, id.with("save"), at, u, drawing::CHECK, tr("prof.save"));
            let back = escape(ui.ctx(), id.with("escape"));
            if back {
                self.naming = None;
            } else if ok || enter {
                self.rename(facts);
            } else if left
                && ui.input(|i| i.pointer.any_pressed())
                && !ui.rect_contains_pointer(rect)
            {
                self.naming = None;
            }
            return;
        }
        let label = Label::new(size * u, TEXT).bold();
        let end = line(
            ui.painter(),
            pos2(x, y),
            rect.right() - 4. * u,
            label,
            &card.name,
        );
        let at = pos2(end + 2.2 * u, y);
        let id = Id::new("profile-pencil");
        if icon(ui, id, at, u, drawing::PENCIL, tr("prof.rename")) {
            self.start_naming(card);
        }
    }

    /// The profiles side by side, then the button for a new one. The last ones
    /// are in a menu when there is no room.
    pub(super) fn chips(&mut self, ui: &Ui, rect: Rect, facts: &Facts<'_>) {
        let u = facts.u;
        let mut order: Vec<&Card> = facts.cards.iter().collect();
        if let Some(Drag::Profile(_, ids)) = &self.drag {
            let place = |card: &&Card| ids.iter().position(|id| *id == card.id);
            order.sort_by_key(place);
        }
        let name = Label::new(1.65 * u, TEXT).bold();
        let small = Label::new(1.45 * u, SECONDARY);
        let pp = |card: &Card| {
            if card.known {
                format!("{}pp", words::whole(card.pp))
            } else {
                "…".to_owned()
            }
        };
        let marked =
            |card: &Card| card.sheet.death != Death::Never || card.speedrun || card.sheet.ruled();
        let width = |card: &Card| {
            let icon = if marked(card) { 3.4 } else { 0. };
            let name = name.measure(ui.ctx(), &card.name).x.min(20. * u);
            name + small.measure(ui.ctx(), &pp(card)).x + (4. + icon) * u
        };
        let gap = 0.8 * u;
        let plus = 3.8 * u;
        let more = 6.4 * u;
        let widths: Vec<_> = order.iter().map(|card| width(card)).collect();
        let whole: f32 = widths.iter().map(|w| w + gap).sum::<f32>() + plus;
        let mut shown = order.len();
        if whole > rect.width() {
            let room = rect.width() - plus - gap - more;
            let mut used = 0.;
            shown = widths
                .iter()
                .take_while(|w| {
                    used += *w + gap;
                    used <= room
                })
                .count()
                .max(1);
        }
        let mut picked: Vec<usize> = (0..shown).collect();
        // The one in use is always there.
        if let Some(at) = order.iter().position(|card| card.id == facts.active)
            && at >= shown
        {
            picked[shown - 1] = at;
        }
        let mut x = rect.left();
        let mut cells = vec![];
        let mut hits: Vec<(usize, Press)> = vec![];
        for &i in &picked {
            let card = order[i];
            let room = rect.right() - plus - gap - x;
            let cell = Rect::from_min_size(
                pos2(x, rect.top()),
                vec2(widths[i].min(room), rect.height()),
            );
            x = cell.right() + gap;
            let on = card.id == facts.active;
            let shape = Panel::new(facts.tone.control).rounded(1.9 * u);
            let id = Id::new("profile-chip").with(&card.id);
            let hit = press_with(ui, id, &shape, cell, Sense::click_and_drag());
            let mut p = ui.painter().clone();
            if matches!(&self.drag, Some(Drag::Profile(id, _)) if *id == card.id) {
                p.multiply_opacity(0.55);
            }
            let fill = if on {
                facts.tone.accent
            } else {
                facts.tone.control.lerp_to_gamma(HOVER, hit.hover)
            };
            let fill = Panel::new(fill).rounded(1.9 * u);
            fill.paint(&p, Region::new(cell));
            let (ink, note) = if on { (INK, INK) } else { (TEXT, SECONDARY) };
            let y = cell.center().y;
            let mut left = cell.left() + 1.6 * u;
            if marked(card) {
                kind(&p, pos2(left + 1.3 * u, y), u, card);
                left += 3.4 * u;
            }
            let text = pp(card);
            let end = cell.right() - 1.6 * u;
            let wide = small.measure(ui.ctx(), &text).x;
            line(
                &p,
                pos2(left, y),
                end - wide - 0.6 * u,
                name.ink(ink),
                &card.name,
            );
            small
                .ink(note)
                .at(&p, pos2(end, y), Align2::RIGHT_CENTER, &text);
            hit.ring(&p, shape, cell, u);
            let said = if on {
                tr("prof.chip_active").to_owned()
            } else {
                fill_name("prof.play_as", &card.name)
            };
            kit::tip(ui, &hit, u, &format!("{said}\n{}", tr("prof.chip_more")));
            cells.push(cell);
            hits.push((i, hit));
        }
        let hidden = order.len() - picked.len();
        if hidden > 0 {
            let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(more, rect.height()));
            x = cell.right() + gap;
            let shape = Panel::new(facts.tone.control).rounded(1.9 * u);
            let id = Id::new("profile-chips-more");
            let hit = press_with(ui, id, &shape, cell, Sense::click());
            let p = ui.painter();
            let fill = facts.tone.control.lerp_to_gamma(HOVER, hit.hover);
            Panel::new(fill)
                .rounded(1.9 * u)
                .paint(p, Region::new(cell));
            name.at(
                p,
                cell.center(),
                Align2::CENTER_CENTER,
                &format!("+{hidden}"),
            );
            hit.ring(p, shape, cell, u);
            kit::tip(ui, &hit, u, tr("prof.chips_more"));
            if hit.clicked {
                self.ask(ui.ctx(), menus::Subject::Profiles);
            }
        }
        let add = Rect::from_min_size(pos2(x, rect.top()), Vec2::splat(plus));
        let shape = Panel::new(facts.tone.control).rounded(1.9 * u);
        let hit = press_with(ui, Id::new("profile-add"), &shape, add, Sense::click());
        let p = ui.painter();
        let fill = facts.tone.control.lerp_to_gamma(HOVER, hit.hover);
        Panel::new(fill).rounded(1.9 * u).paint(p, Region::new(add));
        drawing::PLUS.paint(p, add.center(), 1.9 * u, TEXT, 0.);
        hit.ring(p, shape, add, u);
        kit::tip(ui, &hit, u, tr("prof.new"));
        if hit.clicked && !facts.busy {
            self.plus = add;
            self.creating = true;
        }
        spot::mark(
            ui.ctx(),
            "profile.chips",
            rect.with_max_x(add.right()).expand(0.4 * u),
            Form::Upright,
        );
        for (cell, (i, hit)) in hits.iter().enumerate() {
            let card = order[*i];
            if hit.clicked && card.id != facts.active && self.drag.is_none() {
                self.push(Do::Switch(card.id.clone()));
            }
            if hit.secondary {
                self.ask(ui.ctx(), menus::Subject::Profile(card.id.clone()));
            }
            if hit.response.drag_started_by(egui::PointerButton::Primary) {
                let ids = order.iter().map(|card| card.id.clone()).collect();
                self.drag = Some(Drag::Profile(card.id.clone(), ids));
            }
            if hit.response.dragged()
                && let Some(at) = hit.response.interact_pointer_pos()
                && let Some(Drag::Profile(_, ids)) = &mut self.drag
            {
                shift(ids, *i, picked[target(&cells, cell, at.x)]);
            }
            if hit.response.drag_stopped()
                && let Some(Drag::Profile(_, ids)) = self.drag.take()
                && ids.iter().ne(facts.cards.iter().map(|card| &card.id))
            {
                // Shown at once, before it is saved.
                let place = |card: &Card| ids.iter().position(|id| *id == card.id);
                self.cards.sort_by_key(place);
                self.push(Do::Ask(Ask::Order(ids)));
            }
        }
    }

    /// Since when it exists, its last play and its rule.
    pub(super) fn about(&self, ui: &Ui, at: Pos2, right: f32, facts: &Facts<'_>) {
        let u = facts.u;
        let Some(card) = facts.card() else { return };
        let small = Label::new(1.5 * u, SECONDARY);
        let bold = Label::new(1.5 * u, TEXT).bold();
        let today = facts.report.today;
        let mut all = vec![];
        if card.sheet.created > 0 {
            let day = calendar::day(card.sheet.created, 0);
            all.push((tr("prof.created"), words::since(day, today)));
        }
        let last = facts.report.entries.last();
        let last = last.map_or_else(
            || tr("prof.never").to_owned(),
            |entry| words::since(entry.day, today),
        );
        all.push((tr("prof.last_played"), last));
        if let Some(rule) = words::ruled(&card.sheet) {
            all.push(rule);
        }
        let mut x = at.x;
        for (name, value) in all {
            x = line(ui.painter(), pos2(x, at.y), right, small, name) + 0.5 * u;
            x = line(ui.painter(), pos2(x, at.y), right, bold, &value) + 2.4 * u;
        }
    }

    /// What a profile that can be lost, or that is timed, always says. Returns
    /// where the rest starts.
    pub(super) fn strip(&self, ui: &Ui, area: Rect, y: f32, facts: &Facts<'_>) -> f32 {
        let u = facts.u;
        let Some(card) = facts.card() else { return y };
        let (title, text) = match card.sheet.death {
            Death::Sudden => (tr("prof.kind.sudden"), tr("prof.sudden_strip").to_owned()),
            Death::Perfect => (tr("prof.kind.perfect"), tr("prof.perfect_strip").to_owned()),
            Death::Never => match facts.speedrun {
                Some(run) => (tr("prof.kind.speedrun"), run.to_owned()),
                None => return y,
            },
        };
        let rect = Rect::from_min_size(pos2(area.left(), y), vec2(area.width(), 4.6 * u));
        let ink = facts.tone.own.unwrap_or(Color32::from_rgb(140, 182, 255));
        let fill = BACKGROUND.lerp_to_gamma(ink, 0.22);
        let p = ui.painter();
        Panel::new(fill)
            .rounded(0.8 * u)
            .paint(p, Region::new(rect));
        let y = rect.center().y;
        blocks::kind(p, pos2(rect.left() + 3.2 * u, y), 1.2 * u, card);
        let bold = Label::new(1.65 * u, TEXT).bold();
        let small = Label::new(1.65 * u, Color32::from_rgb(214, 210, 230));
        let at = pos2(rect.left() + 6. * u, y);
        super::blocks::words(p, at, rect.right() - u, u, &[(bold, title), (small, &text)]);
        rect.bottom() + 1.6 * u
    }

    /// Up to four badges and the way to all of them, from the right side or
    /// from the left. Returns its left side.
    pub(super) fn showcase(
        &mut self,
        ui: &Ui,
        line: Rect,
        facts: &Facts<'_>,
        size: f32,
        from_left: bool,
    ) -> f32 {
        let u = facts.u;
        let report = facts.report;
        let closest = facts.look.showcase == Showcase::Closest;
        let mut keys = if closest {
            report.closest()
        } else {
            report.highest()
        };
        keys.retain(|&key| closest || mastery::tier(report.mastery[key]) > 0);
        keys.truncate(4);
        let bold = Label::new(1.65 * u, TEXT).bold();
        let small = Label::new(1.4 * u, SECONDARY);
        let got = report.mastery.iter().filter(|n| mastery::tier(**n) > 0);
        let text = format!("{} / {}", got.count(), mastery::KEYS.len());
        let name = tr("prof.mastery");
        let first = bold.measure(ui.ctx(), name).x;
        let wide = first + small.measure(ui.ctx(), &text).x + 4.5 * u;
        let step = size * 200. / 96. * u - 4.7 * u;
        let badges = keys.len() as f32 * step + if keys.is_empty() { 0. } else { 1.6 * u };
        let left = if from_left {
            line.left()
        } else {
            line.right() - wide - badges
        };
        let y = line.center().y;
        for (i, &key) in keys.iter().enumerate() {
            let at = pos2(left + (i as f32 + 0.5) * step, y);
            let cell = Rect::from_center_size(at, vec2(step, (size - 1.4) * u));
            let shape = Panel::new(CONTROL).rounded(3. * u);
            let id = Id::new("profile-show").with(i);
            let hit = press_with(ui, id, &shape, cell, Sense::click());
            let plays = report.mastery[key];
            let zoom = 1. + 0.04 * hit.hover;
            let size = size * u;
            self.badges.larger(ui.painter(), at, size, zoom, key, plays);
            if closest && let Some(next) = mastery::next(plays) {
                let text = format!("{plays} / {next}");
                let at = pos2(at.x, y + size * 0.5 + 0.2 * u);
                small.at(ui.painter(), at, Align2::CENTER_CENTER, &text);
            }
            hit.ring(ui.painter(), shape, cell, u);
            kit::tip(ui, &hit, u, &words::mastery_tip(key, plays));
            if hit.clicked {
                self.go(Tab::Of(Section::Mastery));
            }
        }
        let button = Rect::from_min_size(pos2(left + badges, y - 2.1 * u), vec2(wide, 4.2 * u));
        let shape = Panel::new(facts.tone.control).rounded(0.8 * u);
        let id = Id::new("profile-mastery");
        let hit = press_with(ui, id, &shape, button, Sense::click());
        let p = ui.painter();
        let fill = facts.tone.control.lerp_to_gamma(HOVER, hit.hover);
        Panel::new(fill)
            .rounded(0.8 * u)
            .paint(p, Region::new(button));
        let x = button.left() + 1.8 * u;
        bold.at(p, pos2(x, y), Align2::LEFT_CENTER, name);
        let at = pos2(x + first + 0.9 * u, y);
        small.at(p, at, Align2::LEFT_CENTER, &text);
        hit.ring(p, shape, button, u);
        if hit.clicked {
            self.go(Tab::Of(Section::Mastery));
        }
        let all = Rect::from_min_max(
            pos2(left, y - size * 0.4 * u),
            pos2(button.right(), y + size * 0.4 * u),
        );
        spot::mark(ui.ctx(), "profile.mastery", all, Form::Upright);
        left
    }

    /// The sections, on a line that stays at the top. A tab can be dragged.
    pub(super) fn tabs(
        &mut self,
        ui: &Ui,
        rect: Rect,
        area: Rect,
        facts: &Facts<'_>,
        list: &[Tab],
    ) {
        let u = facts.u;
        let p = ui.painter();
        p.rect_filled(rect, 0., facts.tone.bar);
        // Nothing under it answers.
        ui.interact(rect, Id::new("profile-tabs"), Sense::hover());
        let edge = facts.tone.veil(31);
        p.hline(rect.x_range(), rect.bottom(), egui::Stroke::new(1f32, edge));
        let mut list = list.to_vec();
        if let Some(Drag::Tab(_, order)) = &self.drag {
            list.sort_by_key(|tab| match tab {
                Tab::Front => 0,
                Tab::Of(of) => 1 + order.iter().position(|s| s == of).unwrap_or(9),
            });
        }
        let now = self.current(&facts.look);
        let label = Label::new(1.75 * u, SECONDARY).bold();
        let name = |tab: Tab| words::tab(tab, facts.look.layout);
        let wide: f32 = list
            .iter()
            .map(|t| label.measure(ui.ctx(), name(*t)).x)
            .sum();
        let pad = ((area.width() - wide) / list.len().max(1) as f32 / 2.).clamp(0.4 * u, 1.8 * u);
        let mut x = area.left();
        let mut cells = vec![];
        let mut hits = vec![];
        for &tab in &list {
            let width = label.measure(ui.ctx(), name(tab)).x + 2. * pad;
            let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(width, rect.height()));
            x = cell.right() + 0.6 * u.min(pad);
            let shape = Panel::new(facts.tone.bar).rounded(0.6 * u);
            let id = Id::new("profile-tab").with(tab);
            let hit = press_with(ui, id, &shape, cell, Sense::click_and_drag());
            let on = now == Some(tab);
            let mut p = p.clone();
            if matches!(self.drag, Some(Drag::Tab(of, _)) if tab == Tab::Of(of)) {
                p.multiply_opacity(0.55);
            }
            let ink = SECONDARY.lerp_to_gamma(TEXT, if on { 1. } else { hit.hover });
            label
                .ink(ink)
                .at(&p, cell.center(), Align2::CENTER_CENTER, name(tab));
            if on {
                let under = cell.with_min_y(cell.bottom() - 0.35 * u);
                p.rect_filled(under, 0., facts.tone.accent);
            }
            hit.ring(&p, shape, cell, u);
            cells.push(cell);
            hits.push(hit);
        }
        for (i, hit) in hits.iter().enumerate() {
            let tab = list[i];
            if hit.clicked && self.drag.is_none() {
                self.go(tab);
            }
            let Tab::Of(section) = tab else { continue };
            if hit.response.drag_started_by(egui::PointerButton::Primary) {
                self.drag = Some(Drag::Tab(section, facts.look.shown()));
            }
            if hit.response.dragged()
                && let Some(at) = hit.response.interact_pointer_pos()
                && let Some(Drag::Tab(_, order)) = &mut self.drag
                && let Tab::Of(other) = list[target(&cells, i, at.x)]
                && let Some(from) = order.iter().position(|s| *s == section)
                && let Some(to) = order.iter().position(|s| *s == other)
            {
                shift(order, from, to);
            }
            if hit.response.drag_stopped()
                && let Some(Drag::Tab(_, order)) = self.drag.take()
                && order != facts.look.shown()
            {
                let mut look = facts.look;
                for section in order.iter().rev() {
                    let first = look.sections[0].0;
                    look.move_section(*section, Some(first));
                }
                self.push(Do::Look(look));
            }
        }
    }

    /// Everything about the profile on the left, one section on the right.
    pub(super) fn card(&mut self, ui: &mut Ui, view: Rect, facts: &Facts<'_>) {
        let u = facts.u;
        let foot = footer::HEIGHT * u;
        let slim = view.width() < 150. * u;
        let wide = if slim { 44. } else { 54. } * u;
        let side = view.with_max_x(view.left() + wide);
        ui.painter().rect_filled(side, 0., facts.tone.bar);
        let rest = view.with_min_x(side.right());
        {
            let ui = &mut ui.new_child(UiBuilder::new().max_rect(side));
            ui.set_clip_rect(side.intersect(ui.clip_rect()));
            let id = Id::new("profile-side");
            let mut scroll = Scroll::load(ui, id);
            let tall = ui
                .data(|d| d.get_temp::<f32>(id.with("tall")))
                .unwrap_or(0.);
            scroll.update(ui, id, side, tall + foot + 3. * u, u);
            let top = side.top() - scroll.offset();
            let pad = if slim { 2.4 } else { 4. } * u;
            let area = side.shrink2(vec2(pad, 0.));
            let banner = Rect::from_min_size(pos2(side.left(), top), vec2(wide, 17. * u));
            self.banner(ui, banner, facts, 1.);
            let face = Rect::from_min_size(pos2(area.left(), top + 9. * u), Vec2::splat(14.4 * u));
            self.face(ui, face, facts);
            let mut y = face.bottom() + u;
            self.name(ui, area.with_min_y(y).with_max_y(y + 4.2 * u), facts);
            y += 5.4 * u;
            self.about(ui, pos2(area.left(), y), area.right(), facts);
            y = self.strip(ui, area, y + 2.6 * u, facts);
            y = self.numbers(ui, area, y, facts, true) + 2. * u;
            let cells = area.with_min_y(y).with_max_y(y + 13. * u);
            y = self.grade_cells(ui, cells, facts, 6) + 1.8 * u;
            let at = area.with_min_y(y);
            y = self.statistics(ui, at, facts, false);
            ui.data_mut(|d| d.insert_temp(id.with("tall"), y - top));
            scroll.save(ui, id);
        }
        let pad = if slim { 2.4 } else { 3. } * u;
        let area = Rect::from_min_max(
            pos2(rest.left() + pad, rest.top()),
            pos2(rest.right() - pad - 0.6 * u, rest.bottom()),
        );
        let mut y = area.top() + 1.4 * u;
        let shown = facts.look.showcase != Showcase::Hidden;
        let mut right = area.right();
        if shown && !slim {
            let line = area.with_min_y(y).with_max_y(y + 5.8 * u);
            right = self.showcase(ui, line, facts, 7.6, false) - 2. * u;
        }
        let mid = y + 2.9 * u;
        let chips = area.with_max_x(right);
        self.chips(
            ui,
            chips.with_min_y(mid - 1.9 * u).with_max_y(mid + 1.9 * u),
            facts,
        );
        y += 6.4 * u;
        if shown && slim {
            let line = area.with_min_y(y).with_max_y(y + 5.8 * u);
            self.showcase(ui, line, facts, 7.6, true);
            y += 6.4 * u;
        }
        let strip = Rect::from_min_size(pos2(rest.left(), y), vec2(rest.width(), 5. * u));
        let view = rest.with_min_y(strip.bottom());
        let id = Id::new("profile-scroll").with(facts.look.layout);
        let mut scroll = Scroll::load(ui, id);
        if let Some(tab) = self.lead.take() {
            self.tab = Some(tab);
            scroll.set(0.);
        }
        scroll.update(ui, id, view, self.tall + foot + 4. * u, u);
        {
            let ui = &mut ui.new_child(UiBuilder::new().max_rect(view));
            ui.set_clip_rect(view.intersect(ui.clip_rect()));
            let top = view.top() - scroll.offset();
            if let Some(tab) = self.current(&facts.look) {
                let bottom = self.section_body(ui, area, top + 2. * u, facts, tab);
                self.tall = bottom - top;
            }
        }
        let list = super::tabs(&facts.look);
        self.tabs(ui, strip, area, facts, &list);
        scroll.save(ui, id);
        spot::mark(
            ui.ctx(),
            "profile.tabs",
            strip.with_max_x(rest.right()),
            Form::Upright,
        );
    }
}

fn fill_name(key: &'static str, name: &str) -> String {
    fill(key, &[("name", &name)])
}

/// The part of a picture that shows, always inside it.
pub(super) fn framed(area: Vec2, size: Vec2, zoom: f32, focal: [f32; 2]) -> Rect {
    let draw = size * (area.x / size.x).max(area.y / size.y) * zoom.clamp(1., 4.);
    let margin = (area / draw * 0.5).min(Vec2::splat(0.5));
    let center = vec2(focal[0], focal[1])
        .max(margin)
        .min(Vec2::splat(1.) - margin);
    Rect::from_center_size(center.to_pos2(), area / draw)
}
