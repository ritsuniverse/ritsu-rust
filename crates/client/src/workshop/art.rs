//! The background of the scorebar, cut in pieces that can be moved.
use super::*;
use crate::bench::Column;
use ritsu_framework::ui::{
    Panel as Panel2,
    kit::{Button, Slider, Switch},
    press,
};
use ritsu_lang::{count, fill as fill_text};

impl Panel {
    fn choose_part(&mut self, i: usize, toggle: bool) {
        if !toggle {
            self.select_group(i);
            return;
        }
        if self.multi.is_empty() {
            self.multi.push(self.selected);
        }
        if self.multi.contains(&i) {
            if self.multi.len() > 1 {
                self.multi.retain(|v| *v != i);
                self.selected = self.multi[0];
            }
        } else {
            self.multi.push(i);
            self.selected = i;
        }
    }

    /// The groups of pieces, then the one that is chosen.
    pub(super) fn pieces(
        &mut self,
        ui: &mut Ui,
        p: &mut Project<'_>,
        column: &mut Column,
        intent: &mut Intent,
    ) {
        let u = column.u;
        let can_link = p.can_drag;
        let Some(editor) = p.editor.as_deref_mut() else {
            self.art_mode = false;
            return;
        };
        column.title(ui, tr("skin.art.title"));
        column.note(ui, tr("skin.art.note"));
        let done = Button::new(tr("skin.art.done"), Tone::Primary);
        if done
            .show(ui, Id::new("skin-art-done"), column.next(3.8, 0.6), u)
            .clicked
        {
            self.art_mode = false;
        }
        settings::part(ui, column, tr("skin.art.groups"));
        let more = ui.input(|i| i.modifiers.shift || i.modifiers.command);
        let mut chosen = None;
        for (i, group) in editor.groups().iter().enumerate() {
            let on = self.selected == i || self.multi.contains(&i);
            let cell = column.next(4.4, 0.5);
            let shape = Panel2::new(SURFACE).rounded(0.7 * u);
            let hit = press(ui, Id::new(("skin-art", i)), &shape, cell);
            let painter = ui.painter();
            let fill = if on {
                CONTROL
            } else {
                SURFACE.lerp_to_gamma(RAISED, hit.hover)
            };
            Panel2::new(fill)
                .rounded(0.7 * u)
                .paint(painter, Region::new(cell));
            let text = Region::new(cell).pad_xy(1.6 * u, 0.);
            let name = fill_text("atelier.group_name", &[("n", &(i + 1))]);
            Label::new(1.65 * u, TEXT).paint(painter, text, Align2::LEFT_CENTER, &name);
            let parts = count("skin.art.parts", group.parts);
            Label::new(1.45 * u, SECONDARY).paint(painter, text, Align2::RIGHT_CENTER, &parts);
            if on {
                shape.ring(0.2 * u, PINK).paint(painter, Region::new(cell));
            }
            hit.ring(painter, shape, cell, u);
            if hit.clicked {
                chosen = Some(i);
            }
        }
        if let Some(i) = chosen {
            self.choose_part(i, more);
        }
        let row = column.next(3.8, 0.6);
        let (left, right) = row.split_left_right_at_fraction(0.5);
        let (left, right) = (
            left.with_max_x(left.right() - 0.3 * u),
            right.with_min_x(right.left() + 0.3 * u),
        );
        let join = Button::new(tr("atelier.group"), Tone::Normal).enabled(self.multi.len() > 1);
        let mut action = None;
        if join.show(ui, Id::new("skin-art-group"), left, u).clicked {
            action = Some(editor.group(&self.multi));
        }
        let reason = editor.ungroup_reason(self.selected);
        let split = Button::new(tr("atelier.ungroup"), Tone::Normal).enabled(reason.is_none());
        if split
            .show(ui, Id::new("skin-art-ungroup"), right, u)
            .clicked
        {
            action = Some(editor.ungroup(self.selected));
        }
        match action {
            Some(Ok(i)) => {
                self.select_group(i);
                self.changed();
            }
            Some(Err(why)) => self.message = why,
            None => {}
        }
        self.selected = self.selected.min(editor.groups().len().saturating_sub(1));
        let Some(group) = editor.groups().get(self.selected).cloned() else {
            return;
        };
        let name = fill_text("atelier.group_name", &[("n", &(self.selected + 1))]);
        settings::part(ui, column, &name);
        if self
            .detail
            .as_ref()
            .is_none_or(|(id, _)| *id != self.selected)
        {
            let rgba = editor.preview_group(self.selected, false);
            let texture = crate::load_texture(
                ui.ctx(),
                "selected artwork",
                crate::skin::sprite_image(&rgba),
                egui::TextureOptions::LINEAR,
            );
            self.detail = Some((self.selected, texture));
        }
        let view = column.next(9., 0.6);
        ui.painter().rect_filled(view, 0.7 * u, bench::DARK);
        if let Some((_, texture)) = &self.detail {
            let size = vec2(group.bounds[2] as f32, group.bounds[3] as f32);
            let inside = view.shrink(u).size() / size;
            let place = Rect::from_center_size(view.center(), size * inside.min_elem());
            let whole = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));
            ui.painter()
                .image(texture.id(), place, whole, Color32::WHITE);
        }
        let [l, t, r, b] = editor.limits(self.selected);
        let mut offset = group.offset;
        for (axis, (name, least, most)) in [("X", l, r), ("Y", t, b)].into_iter().enumerate() {
            let mut now = f64::from(offset[axis]);
            let cell = column.next(5.4, 0.6);
            if least == most {
                continue;
            }
            let slider = Slider::new(name, least.into(), most.into(), 1.)
                .suffix(" px")
                .usual(0.);
            if slider.show(ui, Id::new(("skin-art-at", axis)), cell, u, &mut now) {
                offset[axis] = now as i32;
            }
        }
        if !ui.ctx().wants_keyboard_input() {
            use crate::shortcuts::Command::*;
            let [left, right, up, down] = [Left, Right, Up, Down].map(|cmd| cmd.active(ui.ctx()));
            ui.input(|i| {
                let step = if i.modifiers.shift { 10 } else { 1 };
                offset[0] += step * (right.nudge(i) as i32 - left.nudge(i) as i32);
                offset[1] += step * (down.nudge(i) as i32 - up.nudge(i) as i32);
            });
        }
        let offset = [offset[0].clamp(l, r), offset[1].clamp(t, b)];
        if offset != group.offset {
            match editor.set_offset(self.selected, offset) {
                Ok(()) => {
                    self.changed();
                    *intent = Intent::Refresh;
                }
                Err(why) => self.message = why,
            }
        }
        let linked = p
            .sources
            .progress_group
            .and_then(|id| editor.group_for_part(id));
        let mut on = linked == Some(self.selected);
        if can_link || on {
            let switch = Switch::new(tr("skin.art.link")).tip(tr("skin.art.link_tip"));
            let cell = column.next(4.8, 0.6);
            if switch.show(ui, Id::new("skin-art-link"), cell, u, &mut on) {
                p.sources.progress_group = on.then_some(group.id());
            }
        }
    }

    pub(super) fn interact_art(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        u: f32,
        editor: &mut Editor,
        intent: &mut Intent,
        health: Option<&Item>,
    ) {
        let scale = crate::gameplay::legacy_scale(rect);
        if scale <= 0. || editor.groups().is_empty() {
            return;
        }
        let hit = ui.interact(rect, ui.id().with("bar-drag"), Sense::click_and_drag());
        let local = |p| health.map_or(p, |h| h.geometry.inverse(h.edit, p));
        let transform = |p| health.map_or(p, |h| h.geometry.transform(h.edit, p));
        let pick = |p| {
            if !rect.contains(p) {
                return None;
            }
            let point = (local(p) - rect.min) * (editor.density() as f32 / scale);
            if point.x < 0. || point.y < 0. {
                return None;
            }
            editor.group_at([point.x as u32, point.y as u32])
        };
        if let Some(pos) = hit.hover_pos()
            && pick(pos).is_some()
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if (hit.drag_started() || hit.clicked())
            && let Some(i) = ui
                .input(|s| s.pointer.press_origin())
                .or_else(|| hit.interact_pointer_pos())
                .and_then(pick)
        {
            self.choose_part(
                i,
                hit.clicked() && ui.input(|i| i.modifiers.shift || i.modifiers.command),
            );
            if hit.drag_started() {
                self.playing = false;
                self.live_drag = Some((i, editor.groups()[i].offset));
            }
        }
        let mut guides = [None; 2];
        if let Some((group, mut offset)) = self.live_drag {
            let g = &editor.groups()[group];
            if hit.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                if let Some(delta) = ui.input(|s| {
                    s.pointer
                        .interact_pos()
                        .zip(s.pointer.press_origin())
                        .map(|(p, a)| (local(p) - local(a)) / scale)
                }) {
                    let mut delta = delta;
                    if !ui.input(|s| s.modifiers.alt) {
                        let bounds = |group: &crate::fragments::Group, translation: egui::Vec2| {
                            let [x, y, w, h] = group.bounds;
                            let o = egui::Vec2::from(group.offset.map(|v| v as f32));
                            let area = Rect::from_min_size(
                                rect.min + (vec2(x as f32, y as f32) + o + translation) * scale,
                                vec2(w as f32, h as f32) * scale,
                            );
                            Rect::from_points(
                                &[
                                    area.left_top(),
                                    area.right_top(),
                                    area.right_bottom(),
                                    area.left_bottom(),
                                ]
                                .map(transform),
                            )
                        };
                        let mut targets = vec![rect];
                        targets.extend(
                            editor
                                .groups()
                                .iter()
                                .enumerate()
                                .filter(|(i, _)| *i != group)
                                .map(|(_, other)| bounds(other, egui::Vec2::ZERO)),
                        );
                        let dest = bounds(g, delta);
                        let (correction, lines) = crate::snap::snap(dest, targets.into_iter(), 5.);
                        delta += (local(dest.center() + correction) - local(dest.center())) / scale;
                        guides = lines;
                    }
                    let [l, t, r, b] = editor.limits(group);
                    offset = [
                        (g.offset[0] + delta.x.round() as i32).clamp(l, r),
                        (g.offset[1] + delta.y.round() as i32).clamp(t, b),
                    ];
                    if offset
                        != [
                            g.offset[0] + delta.x.round() as i32,
                            g.offset[1] + delta.y.round() as i32,
                        ]
                    {
                        guides = [None; 2];
                    }
                    self.live_drag = Some((group, offset));
                }
            } else {
                self.live_drag = None;
                if hit.drag_stopped() && offset != g.offset {
                    match editor.set_offset(group, offset) {
                        Ok(()) => {
                            self.changed();
                            *intent = Intent::Refresh;
                        }
                        Err(e) => self.message = e,
                    }
                }
            }
        }
        let overlay = ui.painter().with_clip_rect(rect);
        let stroke = Stroke::new((0.2 * u).max(1.), PINK);
        if let Some(x) = guides[0] {
            overlay.line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], stroke);
        }
        if let Some(y) = guides[1] {
            overlay.line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], stroke);
        }
        for (i, g) in editor.groups().iter().enumerate() {
            if i != self.selected && !self.multi.contains(&i) {
                continue;
            }
            let [x, y, w, h] = g.bounds;
            let [dx, dy] = self
                .live_drag
                .filter(|(j, _)| *j == i)
                .map_or(g.offset, |(_, o)| o);
            let dest = Rect::from_min_size(
                rect.min + vec2((x + dx) as f32, (y + dy) as f32) * scale,
                vec2(w as f32, h as f32) * scale,
            );
            let quad = [
                dest.left_top(),
                dest.right_top(),
                dest.right_bottom(),
                dest.left_bottom(),
            ]
            .map(transform);
            if self.live_drag.is_some()
                && let Some((id, tex)) = &self.detail
                && *id == i
            {
                let mut mesh = egui::Mesh::with_texture(tex.id());
                mesh.add_rect_with_uv(
                    dest,
                    Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                    Color32::from_white_alpha(192),
                );
                for vertex in &mut mesh.vertices {
                    vertex.pos = transform(vertex.pos);
                }
                overlay.add(egui::Shape::mesh(mesh));
            }
            overlay.add(egui::Shape::closed_line(quad.to_vec(), stroke));
        }
    }
}
