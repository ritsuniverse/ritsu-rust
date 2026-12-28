//! The queued difficulties in order. A row is dragged to its new place while
//! the others make room.
use super::panel::{
    Ask, Facts, Frame, Look, badge, badge_width, chips, difficulty, icon, line, who,
};
use super::*;
use egui::{Align2, Color32, CursorIcon, PointerButton, Ui, Vec2, pos2, vec2};
use ritsu_framework::ui::{
    Gradient, Label, Panel, Picture, Press, Region,
    colors::*,
    cue::{self, Cue},
    drawing,
    kit::{self, Entry, Menu, Scroll},
    motion::{animate, out_quint},
    press_with,
};

const OVER: Color32 = Color32::from_rgb(48, 45, 64);
const ART: Color32 = Color32::from_rgb(68, 68, 68);
const GAP: f32 = 0.7;

/// Kept here rather than by egui: a row that scrolls out of sight stops
/// existing for it.
#[derive(Clone, Copy)]
pub(super) struct Drag {
    from: usize,
    item: Option<usize>,
    count: usize,
    /// From the top of the row to the pointer.
    grab: f32,
    top: f32,
    to: usize,
}

/// Where each row starts, then the end of the last one.
fn tops(facts: &Facts<'_>, u: f32) -> Vec<f32> {
    let mut top = 0.;
    let mut tops = Vec::with_capacity(facts.items.len() + 1);
    tops.push(0.);
    for i in 0..facts.items.len() {
        let height = if facts.viewer(i).is_some() { 8.4 } else { 7. };
        top += (height + GAP) * u;
        tops.push(top);
    }
    tops
}

pub(super) fn show(
    ui: &mut Ui,
    frame: &Frame,
    look: &mut Look,
    covers: &mut Cache,
    facts: &Facts<'_>,
) -> Option<Ask> {
    let (u, view) = (frame.u, frame.list);
    let count = facts.items.len();
    let tops = tops(facts, u);
    let gap = GAP * u;
    let height = |i: usize| tops[i + 1] - tops[i] - gap;
    let content = tops[count] - gap;
    let id = Id::new("queue-rows");
    let mut scroll = Scroll::load(ui, id);
    let mut ask = None;

    // Another queue than the one that was picked up.
    look.drag = look
        .drag
        .filter(|d| d.count == count && facts.items.get(d.from) == Some(&d.item));
    let (at, down, dt) = ui.input(|i| {
        let pointer = &i.pointer;
        (pointer.latest_pos(), pointer.primary_down(), i.stable_dt)
    });
    let mut drag = look.drag;
    if let (Some(d), Some(at)) = (&mut drag, at) {
        // Faster near an edge, as far as the queue goes.
        let edge = 4. * u;
        let push = if at.y < view.top() + edge {
            -1.
        } else if at.y > view.bottom() - edge {
            1.
        } else {
            0.
        };
        if push != 0. && content > view.height() {
            let next = scroll.offset() + push * 42. * u * dt.min(0.05);
            scroll.set(next.clamp(0., content - view.height()));
            ui.ctx().request_repaint();
        }
        let last = (content - height(d.from)).max(0.);
        d.top = (at.y - view.top() + scroll.offset() - d.grab).clamp(0., last);
        let middle = d.top + height(d.from) * 0.5;
        let above = |i: &usize| *i != d.from && tops[*i] + height(*i) * 0.5 < middle;
        d.to = (0..count).filter(above).count();
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        if !down {
            if d.to != d.from {
                cue::play(ui.ctx(), Cue::Tick);
                ask = Some(Ask::Queue(Command::Move(d.from, d.to)));
            }
            drag = None;
        }
    }
    look.drag = drag;
    scroll.update(ui, id, view, content, u);
    let bar = if content > view.height() + 0.5 {
        1.2 * u
    } else {
        0.
    };

    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(view));
    inside.set_clip_rect(view.intersect(ui.clip_rect()));
    let place = |i: usize, top: f32| {
        Rect::from_min_size(
            pos2(view.left() + 0.2 * u, view.top() + top - scroll.offset()),
            vec2(view.width() - 0.4 * u - bar, height(i)),
        )
    };
    let first = tops.partition_point(|&top| top < scroll.offset() - 10. * u);
    let first = first.saturating_sub(1);
    let end = scroll.offset() + view.height() + 10. * u;
    for i in (first..count).take_while(|&i| tops[i] < end) {
        let mut top = tops[i];
        if let Some(d) = look.drag {
            if d.from == i {
                continue;
            }
            let step = height(d.from) + gap;
            let away = if i > d.from && i <= d.to {
                -step
            } else if i < d.from && i >= d.to {
                step
            } else {
                0.
            };
            let id = id.with((look.drags, i));
            top += animate(ui.ctx(), id, away, 0., 0.15, out_quint);
        }
        let row = Row {
            index: i,
            rect: place(i, top),
            u,
            facts,
            moving: false,
        };
        ask = row.show(&inside, look, covers).or(ask);
    }
    if let Some(d) = look.drag {
        let row = Row {
            index: d.from,
            rect: place(d.from, d.top),
            u,
            facts,
            moving: true,
        };
        row.paint(&inside, 1., None, covers);
    }
    scroll.save(ui, id);
    menu(ui, u, look, facts).or(ask)
}

struct Row<'a> {
    index: usize,
    rect: Rect,
    u: f32,
    facts: &'a Facts<'a>,
    moving: bool,
}

impl Row<'_> {
    fn show(&self, ui: &Ui, look: &mut Look, covers: &mut Cache) -> Option<Ask> {
        let (i, u) = (self.index, self.u);
        let map = self.facts.map(i);
        let shape = Panel::new(SURFACE).rounded(0.8 * u);
        let id = Id::new(("queue-row", i));
        let sense = Sense::click_and_drag();
        let hit = press_with(ui, id, &shape, self.rect, sense);
        let (now, del) = (Id::new(("queue-now", i)), Id::new(("queue-del", i)));
        let busy = look.drag.is_some() || Menu::is_open(ui.ctx());
        let keyed = ui.memory(|m| [id, now, del].iter().any(|id| m.has_focus(*id)));
        let over = !busy && (ui.rect_contains_pointer(self.rect) || keyed);
        self.paint(ui, f32::from(over), Some(&hit), covers);
        let mut ask = None;
        if over {
            let at = pos2(self.rect.right() - 2.7 * u, self.rect.center().y);
            let tip = ritsu_lang::tr("queue.remove");
            if icon(ui, del, at, u, drawing::CROSS, RED, tip).clicked {
                ask = Some(Command::Remove(i));
            }
            if map.is_some() {
                let at = at - vec2(3.4 * u, 0.);
                let tip = ritsu_lang::tr("queue.now");
                if icon(ui, now, at, u, drawing::PLAY, TEXT, tip).clicked {
                    ask = Some(Command::Play(i));
                }
                // In Song Select, a tip on every row would only hide the next one.
                if self.facts.home {
                    kit::tip(ui, &hit, u, ritsu_lang::tr("queue.show_map"));
                }
            }
        }
        if hit.clicked && map.is_some() {
            ask = Some(Command::Reveal(i));
        }
        if hit.secondary {
            look.menu = Some(i);
            let at = ui.input(|i| i.pointer.latest_pos());
            Menu::open(ui.ctx(), owner(), at.unwrap_or(self.rect.center()));
        }
        let picked_up = hit.response.drag_started_by(PointerButton::Primary);
        if picked_up && self.facts.items.len() > 1 && look.drag.is_none() {
            let from = ui.input(|i| i.pointer.press_origin());
            let from = from.unwrap_or(self.rect.center());
            look.drags = look.drags.wrapping_add(1);
            look.drag = Some(Drag {
                from: i,
                item: self.facts.items[i],
                count: self.facts.items.len(),
                grab: from.y - self.rect.top(),
                top: 0.,
                to: i,
            });
            ui.ctx().request_repaint();
        }
        ask.map(Ask::Queue)
    }

    fn paint(&self, ui: &Ui, over: f32, hit: Option<&Press>, covers: &mut Cache) {
        let (i, u, rect) = (self.index, self.u, self.rect);
        let (map, viewer) = (self.facts.map(i), self.facts.viewer(i));
        let first = i == 0 && !self.moving;
        let fill = if self.moving {
            CONTROL
        } else {
            SURFACE.lerp_to_gamma(OVER, over)
        };
        let mut shape = Panel::new(fill).rounded(0.8 * u);
        if first {
            shape = shape.border(0.2 * u, PINK);
        }
        if self.moving {
            shape = shape.shadow(vec2(0., 0.8 * u), 2.4 * u, Color32::from_black_alpha(170));
        }
        let p = ui.painter();
        shape.paint(p, Region::new(rect));
        if let Some(hit) = hit {
            hit.ring(p, shape, rect, u);
        }
        let mut p = p.clone();
        let middle = rect.center().y;
        if over > 0. && self.facts.items.len() > 1 {
            for (x, y) in (0..8).map(|i| (i % 2, i / 2)) {
                let at = vec2(0.93 + 0.45 * x as f32, 0.5 * y as f32 - 0.75) * u;
                let dot = Color32::from_rgb(168, 164, 190);
                p.circle_filled(pos2(rect.left(), middle) + at, 0.15 * u, dot);
            }
        }
        if map.is_none() {
            p.multiply_opacity(0.55);
        }
        let ink = if first { PINK } else { SECONDARY };
        let number = Label::new(1.7 * u, ink).bold().tabular();
        let at = pos2(rect.left() + 3. * u, middle);
        number.at(&p, at, Align2::CENTER_CENTER, &(i + 1).to_string());
        let at = pos2(rect.left() + 7.9 * u, middle);
        let art = Rect::from_center_size(at, Vec2::splat(5.6 * u));
        let mut shape = Panel::new(ART).rounded(0.6 * u);
        if let Some(cover) = map.and_then(|map| covers.get(ui.ctx(), &map.catalogue)) {
            shape = shape.picture(Picture {
                texture: cover.texture,
                size: cover.size,
                tint: Gradient::vertical(Color32::WHITE, Color32::WHITE),
            });
        }
        shape.paint(&p, Region::new(art));

        let mut right = rect.right() - u;
        if over > 0. && !self.moving {
            right -= if map.is_some() { 7.4 } else { 4. } * u;
        } else if first {
            let text = ritsu_lang::tr("queue.first").to_uppercase();
            right -= badge_width(ui.ctx(), u, &text);
            badge(&p, pos2(right, middle), u, &text, PINK);
            right -= u;
        }
        let x = art.right() + u;
        let lines = if viewer.is_some() { -2.15 } else { -1.25 };
        let mut at = pos2(x, middle + lines * u);
        let title = Label::new(1.8 * u, TEXT).bold();
        let label = self.facts.labels.get(i).map_or("", |l| l.title.as_str());
        let name = match map {
            Some(map) => &map.title,
            None if label.is_empty() => ritsu_lang::tr("queue.unknown"),
            None => label,
        };
        let from = x + 0.45 * (right - x);
        let left = match map {
            Some(_) => chips(&p, pos2(right, at.y), from, u, self.facts.mods(i)),
            None => right,
        };
        line(&p, at, left, title, name);
        at.y += 2.5 * u;
        match map {
            Some(map) => difficulty(&p, at, right, u, map, self.facts.stars(i)),
            None => {
                let label = Label::new(1.5 * u, RED);
                line(&p, at, right, label, ritsu_lang::tr("queue.missing"));
            }
        }
        if let Some(name) = viewer {
            at.y += 2.1 * u;
            who(&p, at, right, u, name);
        }
    }
}

fn owner() -> Id {
    Id::new("queue-row-menu")
}

/// What a right click on a row offers.
fn menu(ui: &Ui, u: f32, look: &mut Look, facts: &Facts<'_>) -> Option<Ask> {
    let row = look.menu.filter(|&row| row < facts.items.len());
    if row.is_none() {
        look.menu = None;
    }
    let row = row?;
    let tr = ritsu_lang::tr;
    let mut entries = vec![];
    if facts.map(row).is_some() {
        let now = Entry::new(tr("queue.now"), drawing::PLAY);
        entries.push((now, Command::Play(row)));
        if row > 0 {
            let after = Entry::new(tr("queue.after"), drawing::QUEUE);
            entries.push((after, Command::Move(row, 0)));
        }
        let show = Entry::new(tr("queue.show_map"), drawing::LIST);
        entries.push((show, Command::Reveal(row)));
        if *facts.mods(row) != facts.now {
            let mods = Entry::new(tr("queue.use_mods"), drawing::MODS);
            entries.push((mods, Command::Mods(row)));
        }
    }
    let remove = Entry::new(tr("queue.remove"), drawing::CROSS).danger();
    entries.push((remove, Command::Remove(row)));
    let lines: Vec<_> = entries.iter().map(|e| e.0).collect();
    let chosen = Menu::show(ui, owner(), u, &lines)?;
    Some(Ask::Queue(entries.swap_remove(chosen).1))
}
