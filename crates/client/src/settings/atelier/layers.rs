//! The parts of the screen one above the other, the front one first.
use super::*;
use ritsu_framework::ui::{kit, press_with};

const ROW: f32 = 4.2;
const STEP: f32 = 4.6;

enum Line {
    Part(Slot, bool),
    Group(usize),
}

impl Atelier {
    fn lines(&self, host: &Host) -> Vec<Line> {
        let groups = host.now.interface.groups();
        let all: Vec<_> = self.all(host).into_iter().rev().collect();
        let mut done = vec![];
        let mut lines = vec![];
        for slot in &all {
            let Some(at) = groups.iter().position(|g| g.parts.contains(slot)) else {
                lines.push(Line::Part(*slot, false));
                continue;
            };
            if done.contains(&at) {
                continue;
            }
            done.push(at);
            lines.push(Line::Group(at));
            let inside = all.iter().filter(|slot| groups[at].parts.contains(slot));
            lines.extend(inside.map(|slot| Line::Part(*slot, true)));
        }
        lines
    }
    /// In units, with its title.
    pub(super) fn layers_height(&self, host: &Host) -> f32 {
        let lines = self.lines(host).len() as f32 * STEP;
        5. + lines + if self.chosen.len() > 1 { 5. } else { 0. }
    }

    pub(super) fn layers(&mut self, ui: &mut Ui, host: &mut Host, area: Rect, u: f32) {
        let ctx = &ui.ctx().clone();
        let p = ui.painter().clone();
        let head = area.with_max_y(area.top() + 3.6 * u);
        let title = Label::new(2.2 * u, TEXT).bold();
        title.paint(
            &p,
            Region::new(head),
            Align2::LEFT_CENTER,
            tr("atelier.layers"),
        );
        if self.stacks() {
            let note = Label::new(1.5 * u, SECONDARY);
            note.paint(
                &p,
                Region::new(head),
                Align2::RIGHT_CENTER,
                tr("atelier.front_first"),
            );
        }
        let lines = self.lines(host);
        let mut y = area.top() + 4.4 * u;
        let pointer = ctx.pointer_latest_pos();
        let mut target = None;
        for line in lines {
            let left = area.left();
            let cell = Rect::from_min_size(pos2(left, y), vec2(area.width(), ROW * u));
            y += STEP * u;
            if !cell.intersects(ui.clip_rect()) {
                continue;
            }
            if pointer.is_some_and(|at| cell.contains(at)) && self.carried.is_some() {
                target = Some((
                    cell,
                    match line {
                        Line::Part(slot, _) => Ok(slot),
                        Line::Group(at) => Err(at),
                    },
                ));
            }
            match line {
                Line::Group(at) => self.group_line(ui, host, at, cell, u),
                Line::Part(slot, inside) => {
                    let cell = if inside {
                        let mark = cell.with_max_x(left + 0.3 * u).expand2(vec2(0., 0.2 * u));
                        p.rect_filled(mark, 0., LILAC);
                        cell.with_min_x(left + 1.1 * u)
                    } else {
                        cell
                    };
                    self.part_line(ui, host, slot, cell, u);
                }
            }
        }
        if let Some((cell, _)) = &target {
            let line = Stroke::new(0.3 * u, PINK);
            p.hline(cell.x_range(), cell.top() - 0.2 * u, line);
        }
        if self.carried.is_some() && !ctx.input(|i| i.pointer.primary_down()) {
            let slot = self.carried.take();
            if let (Some(slot), Some((_, to))) = (slot, target) {
                self.drop_layer(host, slot, to);
            }
        }
        if self.chosen.len() > 1 {
            let cell =
                Rect::from_min_size(pos2(area.left(), y + 0.6 * u), vec2(area.width(), 3.8 * u));
            let text = count("atelier.group_many", self.chosen.len());
            let button = kit::Button::new(&text, Tone::Normal);
            if button.show(ui, Id::new("atelier-group"), cell, u).clicked {
                self.group(host);
            }
        }
    }

    /// Before another one, and in its group if it has one.
    pub(super) fn drop_layer(&mut self, host: &mut Host, slot: Slot, to: Result<Slot, usize>) {
        if to == Ok(slot) {
            return;
        }
        let sets = &mut host.now.interface;
        sets.make_editable();
        let mut groups = sets.groups().to_vec();
        let into = match to {
            Ok(other) => groups.iter().position(|g| g.parts.contains(&other)),
            Err(at) => Some(at),
        };
        for group in &mut groups {
            group.parts.retain(|s| *s != slot);
        }
        if let Some(group) = into.and_then(|at| groups.get_mut(at)) {
            group.parts.push(slot);
        }
        groups.retain(|group| !group.parts.is_empty());
        sets.set_groups(groups);
        if let (Ok(other), true) = (to, self.stacks()) {
            let mut order = self.all(host);
            order.retain(|s| *s != slot);
            let at = order.iter().position(|s| *s == other);
            // The list goes from the front to the back, the order does not.
            order.insert(at.map_or(order.len(), |at| at + 1), slot);
            host.now.interface.set_order(&order);
        }
    }

    fn group_line(&mut self, ui: &Ui, host: &mut Host, at: usize, cell: Rect, u: f32) {
        let ctx = ui.ctx();
        let Some(group) = host.now.interface.groups().get(at).cloned() else {
            return;
        };
        let p = ui.painter();
        p.rect_filled(cell.with_max_x(cell.left() + 0.3 * u), 0., LILAC);
        let cell = cell.with_min_x(cell.left() + 1.1 * u);
        let shape = Panel::new(SURFACE).rounded(0.6 * u);
        let id = Id::new(("atelier-group", at));
        let hit = press_with(ui, id, &shape, cell, Sense::click());
        Panel::new(SURFACE.gamma_multiply(hit.hover))
            .rounded(0.6 * u)
            .paint(p, Region::new(cell));
        let middle = pos2(cell.left() + 1.9 * u, cell.center().y);
        drawing::GROUP.paint(p, middle, 1.8 * u, LILAC, 0.);
        let text = cell
            .with_min_x(cell.left() + 3.8 * u)
            .with_max_x(cell.right() - 3. * u);
        let label = Label::new(1.6 * u, LILAC).bold();
        label.paint(p, Region::new(text), Align2::LEFT_CENTER, &group.name);
        let number = Region::new(cell).pad_xy(u, 0.);
        let small = Label::new(1.45 * u, SECONDARY);
        small.paint(
            p,
            number,
            Align2::RIGHT_CENTER,
            &group.parts.len().to_string(),
        );
        hit.ring(p, shape, cell, u);
        if hit.clicked {
            self.chosen.clone_from(&group.parts);
        }
        if hit.response.double_clicked() {
            self.ask = Some(Ask::Name(Naming::Group(at), group.name.clone()));
        }
        if hit.secondary
            && let Some(at) = ctx.pointer_latest_pos()
        {
            self.chosen = group.parts;
            Menu::open(ctx, Id::new("atelier-part-menu"), at);
        }
    }

    fn part_line(&mut self, ui: &Ui, host: &mut Host, slot: Slot, cell: Rect, u: f32) {
        let ctx = ui.ctx();
        let p = ui.painter();
        let on = self.chosen.contains(&slot);
        let shown = parts::shows(host, slot);
        let locked = host.now.interface.placement(slot).locked;
        let shape = Panel::new(SURFACE).rounded(0.7 * u);
        let carries = self.stacks() && !slot.pinned();
        let sense = if carries {
            Sense::click_and_drag()
        } else {
            Sense::click()
        };
        let wide = cell.with_max_x(cell.right() - 6.8 * u);
        let id = Id::new(("atelier-layer", slot));
        let hit = press_with(ui, id, &shape, wide, sense);
        let over = ui.rect_contains_pointer(cell);
        let fill = if over || on { RAISED } else { SURFACE };
        Panel::new(fill)
            .rounded(0.7 * u)
            .paint(p, Region::new(cell));
        if on {
            shape.ring(0.2 * u, PINK).paint(p, Region::new(cell));
        }
        let mut left = cell.left() + u;
        if carries {
            let at = pos2(left + 0.8 * u, cell.center().y);
            drawing::GRIP.paint(p, at, 1.6 * u, SECONDARY, 0.);
            left += 2.6 * u;
            if hit.response.drag_started() {
                self.carried = Some(slot);
            }
            if hit.response.dragged() {
                ctx.set_cursor_icon(CursorIcon::Grabbing);
            }
        }
        let ink = if shown {
            TEXT
        } else {
            TEXT.gamma_multiply(0.45)
        };
        let text = Region::new(wide.with_min_x(left));
        Label::new(1.6 * u, ink).paint(p, text, Align2::LEFT_CENTER, parts::name(slot));
        hit.ring(p, shape, cell, u);
        if hit.clicked {
            let more = ctx.input(|i| i.modifiers.command);
            self.take(host, slot, more, false);
        }
        if hit.secondary
            && let Some(at) = ctx.pointer_latest_pos()
        {
            if !on {
                self.take(host, slot, false, false);
            }
            Menu::open(ctx, Id::new("atelier-part-menu"), at);
        }
        let button = |n: f32| {
            let middle = pos2(cell.right() - (1.9 + 3.4 * n) * u, cell.center().y);
            Rect::from_center_size(middle, vec2(3.2, 3.2) * u)
        };
        let small = |n, icon: drawing::Drawing, name: &str, stays: bool, tint| {
            let id = Id::new(("atelier-layer", slot, n as u8));
            let hit = press_with(ui, id, &shape, button(n), Sense::click());
            if stays || over || hit.focused {
                let ink = if hit.hover > 0.5 { TEXT } else { tint };
                icon.paint(p, button(n).center(), 1.8 * u, ink, 0.);
            }
            kit::tip(ui, &hit, u, name);
            hit.clicked
        };
        let (icon, name) = if shown {
            (drawing::EYE, tr("atelier.hide"))
        } else {
            (drawing::EYE_CLOSED, tr("atelier.show"))
        };
        if small(0., icon, name, !shown, SECONDARY) {
            parts::show(host, slot, !shown);
        }
        let name = tr(if locked {
            "atelier.unlock"
        } else {
            "atelier.lock"
        });
        let gold = Color32::from_rgb(255, 217, 102);
        let tint = if locked { gold } else { SECONDARY };
        if !slot.pinned() && small(1., drawing::LOCK, name, locked, tint) {
            parts::change(&mut host.now.interface, slot, |p| p.locked = !locked);
        }
    }
}
