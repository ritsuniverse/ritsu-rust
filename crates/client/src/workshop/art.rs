use super::*;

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

    pub(super) fn groups(&mut self, ui: &mut Ui, p: &mut Project<'_>) {
        let Some(editor) = p.editor.as_deref_mut() else {
            return;
        };
        section(ui, "Artwork groups");
        ui.add_enabled_ui(!self.original, |ui| {
            let extend = ui.input(|i| i.modifiers.shift || i.modifiers.command);
            ui.colored_label(SECONDARY, "Ctrl or Shift selects multiple pieces.");
            let mut action = None;
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled_ui(self.multi.len() > 1, |ui| button(ui, "Group", false))
                    .inner
                    .clicked()
                {
                    action = Some(editor.group(&self.multi));
                }
                let reason = editor.ungroup_reason(self.selected);
                let ungroup = ui
                    .add_enabled_ui(reason.is_none(), |ui| button(ui, "Ungroup", false))
                    .inner;
                if let Some(why) = reason {
                    ungroup.on_disabled_hover_text(why);
                } else if ungroup.clicked() {
                    action = Some(editor.ungroup(self.selected));
                }
            });
            match action {
                Some(Ok(i)) => {
                    self.select_group(i);
                    self.changed();
                    self.message.clear();
                }
                Some(Err(e)) => self.message = e,
                None => {}
            }
            ui.spacing_mut().item_spacing.y = 3.;
            for (i, g) in editor.groups().iter().enumerate() {
                let selected = self.selected == i || self.multi.contains(&i);
                let label = format!("Group {}   ·   {} px", i + 1, g.bounds[2]);
                if button(ui, &label, selected).clicked() {
                    self.choose_part(i, extend);
                }
            }
        });
    }

    pub(super) fn art_inspector(
        &mut self,
        ui: &mut Ui,
        p: &mut Project<'_>,
        intent: &mut Intent,
        shortcuts: bool,
    ) {
        let Some(editor) = p.editor.as_deref_mut() else {
            section(ui, "Scorebar");
            ui.label(p.editor_error);
            if self.export_revision.is_some() {
                ui.add_enabled_ui(!self.original, |ui| self.legacy_copy(ui, intent));
            }
            return;
        };
        ui.add_enabled_ui(!self.original, |ui| {
            self.inspect(ui, editor, intent, shortcuts);
            if let Some(g) = editor.groups().get(self.selected) {
                let mut linked = p
                    .sources
                    .progress_group
                    .and_then(|id| editor.group_for_part(id))
                    == Some(self.selected);
                if (p.can_drag || linked)
                    && ritsu_framework::ui::controls::checkbox(
                        ui,
                        &mut linked,
                        "Move progress with group",
                    )
                    .on_hover_text("Move the default Legacy progress circle with this artwork.")
                    .changed()
                {
                    p.sources.progress_group = linked.then_some(g.id());
                }
            }
            self.legacy_copy(ui, intent);
        });
    }

    fn legacy_copy(&mut self, ui: &mut Ui, intent: &mut Intent) {
        section(ui, "Legacy copy");
        ui.text_edit_singleline(&mut self.export_name);
        if button(ui, "Open exports folder", false).clicked() {
            *intent = Intent::OutputFolder;
        }
        ui.colored_label(
                SECONDARY,
                "Exports artwork, images, fonts and sounds. Animations use the skin’s frame rate. HUD edits, links and C# edits stay in Ritsu.",
            );
    }

    pub(super) fn interact_art(
        &mut self,
        ui: &mut Ui,
        index: usize,
        rect: Rect,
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
                self.live_drag = Some((index, i, editor.groups()[i].offset));
            }
        }
        let mut guides = [None; 2];
        if let Some((view, group, mut offset)) = self.live_drag
            && index == view
        {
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
                    if self.canvas.snap && !ui.input(|s| s.modifiers.alt) {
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
                        let (correction, lines) = crate::hud_edit::snap_translation(dest, &targets);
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
                    self.live_drag = Some((view, group, offset));
                }
            } else {
                self.live_drag = None;
                if hit.drag_stopped() && offset != g.offset {
                    match editor.set_offset(group, offset) {
                        Ok(()) => {
                            self.changed();
                            *intent = Intent::Refresh;
                            self.message.clear();
                        }
                        Err(e) => self.message = e,
                    }
                }
            }
        }
        let overlay = ui
            .ctx()
            .layer_painter(egui::LayerId::new(egui::Order::Middle, hit.id))
            .with_clip_rect(rect);
        let stroke = Stroke::new(1_f32, self.accent());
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
                .filter(|(_, j, _)| *j == i)
                .map_or(g.offset, |(_, _, o)| o);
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
            overlay.add(egui::Shape::closed_line(
                quad.to_vec(),
                Stroke::new(1.3_f32, self.accent()),
            ));
        }
    }
    fn inspect(&mut self, ui: &mut Ui, editor: &mut Editor, intent: &mut Intent, shortcuts: bool) {
        section(ui, "Scorebar background");
        let accent = self.accent();
        let texture = self.texture.get_or_insert_with(|| {
            let rgba = editor.preview(self.original);
            crate::load_texture(
                ui.ctx(),
                "scorebar-editor",
                crate::skin::sprite_image(&rgba),
                egui::TextureOptions::LINEAR,
            )
        });
        let (canvas, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 54.), Sense::click_and_drag());
        ui.painter()
            .rect_filled(canvas, 4, Color32::from_rgb(15, 14, 21));
        let size = texture.size_vec2();
        let k = ((canvas.width() - 8.) / size.x).min((canvas.height() - 8.) / size.y);
        let art = Rect::from_center_size(canvas.center(), size * k);
        let ratio = k * editor.density() as f32;
        let paint = ui.painter().with_clip_rect(canvas);
        paint.image(
            texture.id(),
            art,
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            Color32::WHITE,
        );
        if (response.drag_started() || response.clicked())
            && let Some(p) = ui
                .input(|i| i.pointer.press_origin())
                .or_else(|| response.interact_pointer_pos())
        {
            let at = (p - art.min) / k;
            if at.x >= 0.
                && at.y >= 0.
                && let Some(i) = editor.group_at([at.x as u32, at.y as u32])
            {
                self.choose_part(
                    i,
                    response.clicked() && ui.input(|s| s.modifiers.command || s.modifiers.shift),
                );
            }
        }
        let Some(g) = editor.groups().get(self.selected) else {
            return;
        };
        let [x, y, w, h] = if self.original {
            g.original_bounds()
        } else {
            g.bounds
        };
        let mut offset = if self.original { [0, 0] } else { g.offset };
        let [l, t, r, b] = editor.limits(self.selected);
        if response.drag_started() {
            self.drag = Some(g.offset);
        }
        if let Some(start) = self.drag {
            let d = ui
                .input(|i| {
                    i.pointer
                        .interact_pos()
                        .zip(i.pointer.press_origin())
                        .map(|(p, a)| p - a)
                })
                .unwrap_or_default()
                / ratio;
            if response.dragged() {
                self.drag = Some(start);
                offset = [
                    (start[0] + d.x.round() as i32).clamp(l, r),
                    (start[1] + d.y.round() as i32).clamp(t, b),
                ];
                ui.data_mut(|a| a.insert_temp(response.id, offset));
            }
            if response.drag_stopped() {
                offset = ui
                    .data_mut(|a| a.remove_temp::<[i32; 2]>(response.id))
                    .unwrap_or(offset);
                self.drag = None;
            }
        }
        let pos = art.min + vec2((x + offset[0]) as f32, (y + offset[1]) as f32) * ratio;
        let bounds = Rect::from_min_size(pos, vec2(w as f32, h as f32) * ratio);
        paint.rect_stroke(
            bounds.expand(2.),
            1,
            Stroke::new(1.5_f32, accent),
            egui::StrokeKind::Outside,
        );
        let (detail, _) = ui.allocate_exact_size(vec2(ui.available_width(), 108.), Sense::hover());
        let target = vec2(w as f32, h as f32);
        let factor = ((detail.width() - 16.) / target.x).min((detail.height() - 16.) / target.y);
        ui.painter()
            .rect_filled(detail, 4, Color32::from_rgb(15, 14, 21));
        if self
            .detail
            .as_ref()
            .is_none_or(|(id, _)| *id != self.selected)
        {
            let rgba = editor.preview_group(self.selected, self.original);
            self.detail = Some((
                self.selected,
                crate::load_texture(
                    ui.ctx(),
                    "selected artwork",
                    crate::skin::sprite_image(&rgba),
                    egui::TextureOptions::LINEAR,
                ),
            ));
        }
        if let Some((_, tex)) = &self.detail {
            ui.painter().image(
                tex.id(),
                Rect::from_center_size(detail.center(), target * factor),
                Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                Color32::WHITE,
            );
        }
        ui.label(
            RichText::new(format!(
                "Group {}   ·   {} parts",
                self.selected + 1,
                g.parts
            ))
            .strong(),
        );
        ui.colored_label(SECONDARY, format!("{w} × {h}   /   @{}x", editor.density()));
        ui.horizontal(|ui| {
            ui.label("X");
            ui.add(egui::DragValue::new(&mut offset[0]).range(l..=r).speed(1));
            ui.label("Y");
            ui.add(egui::DragValue::new(&mut offset[1]).range(t..=b).speed(1));
        });
        if shortcuts && !self.original {
            use crate::shortcuts::Command::*;
            let [left, right, up, down] = [Left, Right, Up, Down].map(|cmd| cmd.active(ui.ctx()));
            ui.input(|i| {
                let step = if i.modifiers.shift { 10 } else { 1 };
                offset[0] =
                    (offset[0] + step * (right.nudge(i) as i32 - left.nudge(i) as i32)).clamp(l, r);
                offset[1] =
                    (offset[1] + step * (down.nudge(i) as i32 - up.nudge(i) as i32)).clamp(t, b);
            });
        }
        if !self.original && self.drag.is_none() && offset != g.offset {
            match editor.set_offset(self.selected, offset) {
                Ok(()) => {
                    self.changed();
                    *intent = Intent::Refresh;
                    self.message.clear();
                }
                Err(e) => self.message = e,
            }
        }
    }
}
