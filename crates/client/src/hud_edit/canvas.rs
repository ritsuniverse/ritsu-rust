use super::*;
use crate::theme::{PINK, SURFACE, TEXT};
use egui::{CursorIcon, Key, LayerId, Order, PointerButton, Sense, Stroke, StrokeKind, Ui};

pub struct Canvas {
    pub selected: Vec<String>,
    pub snap: bool,
    drag: Option<Drag>,
}

impl Default for Canvas {
    fn default() -> Self {
        Self {
            selected: Vec::new(),
            snap: true,
            drag: None,
        }
    }
}

#[derive(Clone, Copy)]
enum Mode {
    Move,
    Scale(Pos2),
    Rotate(Pos2),
}

struct Drag {
    original: Edits,
    items: Vec<Item>,
    start: Pos2,
    bounds: Rect,
    mode: Mode,
    targets: Vec<Rect>,
}

#[derive(Default)]
struct Guides([Option<f32>; 2]);

fn lines(r: Rect, axis: usize) -> [f32; 3] {
    [r.min[axis], r.center()[axis], r.max[axis]]
}

pub(crate) fn snap_translation(rect: Rect, targets: &[Rect]) -> (Vec2, [Option<f32>; 2]) {
    let mut guides = Guides::default();
    let delta = snap_move(rect, targets, &mut guides);
    (delta, guides.0)
}

fn snap_move(rect: Rect, targets: &[Rect], guides: &mut Guides) -> Vec2 {
    let mut offset = Vec2::ZERO;
    for axis in 0..2 {
        let mut closest = 5.;
        for r in targets {
            for target in lines(*r, axis) {
                for edge in lines(rect, axis) {
                    let delta = target - edge;
                    if delta.abs() < closest {
                        closest = delta.abs();
                        offset[axis] = delta;
                        guides.0[axis] = Some(target);
                    }
                }
            }
        }
    }
    offset
}

fn snap_scale(factor: f32, pivot: Pos2, rect: Rect, targets: &[Rect], guides: &mut Guides) -> f32 {
    let mut closest = 5.;
    let mut result = factor;
    for axis in 0..2 {
        for r in targets {
            for target in lines(*r, axis) {
                for edge in [rect.min[axis], rect.max[axis]] {
                    let span = edge - pivot[axis];
                    let distance = (pivot[axis] + span * factor - target).abs();
                    if distance < closest && span.abs() > 1. {
                        closest = distance;
                        result = (target - pivot[axis]) / span;
                        guides.0 = [None, None];
                        guides.0[axis] = Some(target);
                    }
                }
            }
        }
    }
    result
}

impl Drag {
    fn update(&self, p: Pos2, snap: bool, edits: &mut Edits, guides: &mut Guides) -> bool {
        // Compute from the original geometry every frame so input frequency
        // does not change snapping, rounding, scale or accumulated rotation.
        let mut delta = p - self.start;
        let mut factor = 1.;
        let mut angle = 0.;
        let center = match self.mode {
            Mode::Move => {
                if snap {
                    delta += snap_move(self.bounds.translate(delta), &self.targets, guides)
                }
                self.bounds.center()
            }
            Mode::Scale(pivot) => {
                let from = self.start - pivot;
                factor = (p - pivot).dot(from) / from.length_sq().max(1.);
                if snap {
                    factor = snap_scale(factor, pivot, self.bounds, &self.targets, guides)
                }
                let mut min: f32 = 0.;
                let mut max = f32::MAX;
                for v in self.items.iter().flat_map(|i| i.edit.scale) {
                    min = min.max(0.01 / v.abs());
                    max = max.min(16. / v.abs());
                }
                factor = factor.clamp(min.min(max), max);
                delta = Vec2::ZERO;
                pivot
            }
            Mode::Rotate(pivot) => {
                angle = ((p - pivot).angle() - (self.start - pivot).angle()).to_degrees();
                if snap {
                    angle = (angle / 15.).round() * 15.
                }
                delta = Vec2::ZERO;
                pivot
            }
        };
        let mut changed = false;
        for i in independent(&self.items) {
            let g = i.geometry;
            let mut edit = i.edit;
            let pivot = center + rotate(g.pivot(edit) - center, angle) * factor + delta;
            edit.position = g.position(edit.anchor, pivot);
            edit.scale = edit.scale.map(|v| v * factor);
            edit.rotation = (edit.rotation + angle) % 360.;
            changed |= edits.set(i, edit);
        }
        changed
    }
}

fn handles(bounds: Rect, view: Rect) -> [(Pos2, Mode); 5] {
    let above = bounds.top() - 22.;
    let y = if above >= view.top() + 6. {
        above
    } else {
        bounds.bottom() + 22.
    };
    let knob = view.shrink(5.).clamp(egui::pos2(bounds.center().x, y));
    [
        (bounds.left_top(), Mode::Scale(bounds.right_bottom())),
        (bounds.right_top(), Mode::Scale(bounds.left_bottom())),
        (bounds.left_bottom(), Mode::Scale(bounds.right_top())),
        (bounds.right_bottom(), Mode::Scale(bounds.left_top())),
        (knob, Mode::Rotate(bounds.center())),
    ]
}

// A linked progress circle receives the group transform through its parent.
fn independent(items: &[Item]) -> impl Iterator<Item = &Item> {
    let health = items.iter().any(|i| i.id == HudKind::Health.id());
    items
        .iter()
        .filter(move |i| !health || !i.geometry.follows_health)
}

fn union(items: &[Item]) -> Option<Rect> {
    items.iter().map(Item::bounds).reduce(Rect::union)
}

impl Canvas {
    pub fn dragging(&self) -> bool {
        self.drag.is_some()
    }
    pub fn is_selected(&self, id: &str) -> bool {
        self.selected.iter().any(|key| key == id)
    }
    pub fn clear(&mut self) {
        self.selected.clear();
        self.drag = None;
    }
    pub fn select(&mut self, id: &str, toggle: bool) {
        if toggle && self.is_selected(id) {
            self.selected.retain(|key| key != id);
            return;
        }
        if !toggle {
            self.selected.clear()
        }
        self.selected.push(id.to_owned());
    }
    pub fn cancel(&mut self, edits: &mut Edits) -> bool {
        if let Some(drag) = self.drag.take() {
            *edits = drag.original;
            true
        } else {
            false
        }
    }

    fn editable(&self, items: &[Item], edits: &Edits) -> Vec<Item> {
        items
            .iter()
            .filter(|i| self.is_selected(&i.id))
            .filter_map(|i| {
                let edit = edits.get(&i.id, i.geometry);
                (edit.visible && !edit.locked && i.geometry.unit > 0. && i.hit.is_positive())
                    .then(|| Item { edit, ..i.clone() })
            })
            .collect()
    }

    fn nudge(&self, items: &[Item], edits: &mut Edits, delta: Vec2) -> bool {
        let mut changed = false;
        let selection = self.editable(items, edits);
        for i in independent(&selection) {
            let mut e = i.edit;
            e.position = (Vec2::from(e.position) + delta).into();
            changed |= edits.set(i, e);
        }
        changed
    }

    /// Returns whether the document changed this frame. Selection is local UI state.
    pub fn show(&mut self, ui: &mut Ui, rect: Rect, items: &[Item], edits: &mut Edits) -> bool {
        if rect.width() < 12. || rect.height() < 12. {
            return false;
        }
        let id = ui.id().with("hud-canvas");
        let hit = ui.interact(rect, id, Sense::click_and_drag());
        let modifiers = ui.input(|s| s.modifiers);
        let mut changed = false;
        let mut guides = Guides::default();
        let pointer = ui.input(|s| s.pointer.interact_pos());
        let selection = self.editable(items, edits);
        let bounds = union(&selection);
        let handle_at = |pos: Pos2| {
            bounds.and_then(|r| {
                handles(r, rect)
                    .into_iter()
                    .find(|(p, _)| p.distance(pos) < 8.)
                    .map(|(_, m)| m)
            })
        };
        let item_at = |pos: Pos2| {
            items
                .iter()
                .rev()
                .find(|i| i.edit.visible && !i.edit.locked && i.contains(pos))
        };
        if hit.hovered()
            && let Some(p) = pointer
        {
            let cursor = match handle_at(p) {
                Some(Mode::Rotate(_)) => CursorIcon::Grab,
                Some(Mode::Scale(o)) if (p.x - o.x) * (p.y - o.y) < 0. => CursorIcon::ResizeNeSw,
                Some(Mode::Scale(_)) => CursorIcon::ResizeNwSe,
                _ if item_at(p).is_some() => CursorIcon::Move,
                _ => CursorIcon::Default,
            };
            ui.ctx().set_cursor_icon(cursor);
        }
        let started = hit.drag_started_by(PointerButton::Primary);
        if (started || hit.clicked_by(PointerButton::Primary))
            && let Some(p) = ui.input(|s| s.pointer.press_origin()).or(pointer)
        {
            let handle = handle_at(p);
            if handle.is_none() {
                if let Some(i) = item_at(p) {
                    if !started || !self.is_selected(&i.id) {
                        self.select_item(
                            &i.id,
                            modifiers.command || modifiers.ctrl || modifiers.shift,
                            edits,
                            items,
                        );
                    }
                } else if !modifiers.command && !modifiers.shift {
                    self.clear()
                }
            }
            if started && (handle.is_some() || item_at(p).is_some()) {
                let selected = self.editable(items, edits);
                if let Some(bounds) = union(&selected) {
                    let mut targets = vec![rect];
                    targets.extend(
                        items
                            .iter()
                            .filter(|i| i.edit.visible && !self.is_selected(&i.id))
                            .map(Item::bounds),
                    );
                    self.drag = Some(Drag {
                        original: edits.clone(),
                        items: selected,
                        start: p,
                        bounds,
                        mode: handle.unwrap_or(Mode::Move),
                        targets,
                    });
                }
            }
        }
        if let Some(d) = &self.drag
            && let Some(p) = pointer
        {
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            changed |= d.update(p, self.snap && !modifiers.alt, edits, &mut guides);
        }
        if hit.drag_stopped() || !ui.input(|s| s.pointer.primary_down()) {
            self.drag = None
        }
        if !self.dragging()
            && !self.selected.is_empty()
            && !ui.ctx().wants_keyboard_input()
            && !modifiers.command
            && !modifiers.alt
        {
            let delta = ui.input_mut(|input| {
                let mut d = Vec2::ZERO;
                for (key, step) in [
                    (Key::ArrowLeft, -Vec2::X),
                    (Key::ArrowRight, Vec2::X),
                    (Key::ArrowUp, -Vec2::Y),
                    (Key::ArrowDown, Vec2::Y),
                ] {
                    if input.consume_key(modifiers, key) {
                        d += step
                    }
                }
                d
            });
            if delta != Vec2::ZERO {
                changed |= self.nudge(items, edits, delta * if modifiers.shift { 10. } else { 1. })
            }
        }
        let painter = ui
            .ctx()
            .layer_painter(LayerId::new(Order::Middle, id))
            .with_clip_rect(rect.intersect(ui.clip_rect()));
        let line = Stroke::new(1.5_f32, PINK);
        let active = self.editable(items, edits);
        if let Some(b) = union(&active) {
            for i in &active {
                painter.rect_stroke(i.bounds(), 0., Stroke::new(1_f32, TEXT), StrokeKind::Inside);
            }
            painter.rect_stroke(b, 0., line, StrokeKind::Inside);
            for (p, mode) in handles(b, rect) {
                if matches!(mode, Mode::Rotate(_)) {
                    let from = if p.y < b.top() {
                        b.center_top()
                    } else {
                        b.center_bottom()
                    };
                    painter.line_segment([from, p], line);
                    painter.circle(p, 4.5, SURFACE, line);
                } else {
                    painter.rect_filled(Rect::from_center_size(p, Vec2::splat(7.)), 1., PINK);
                }
            }
        }
        if let Some(x) = guides.0[0] {
            painter.vline(x, rect.y_range(), line);
        }
        if let Some(y) = guides.0[1] {
            painter.hline(rect.x_range(), y, line);
        }
        if changed {
            ui.ctx().request_repaint()
        }
        changed
    }
}
