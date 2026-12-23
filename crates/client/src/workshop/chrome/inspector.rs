use super::*;
use crate::{
    controls::{icon_scaled, scale},
    hud_edit::{Edits, Item},
};
use std::ops::RangeInclusive;

fn layer_action(
    ui: &Ui,
    r: Rect,
    symbol: Icon,
    label: &str,
    active: bool,
    accent: Color32,
) -> bool {
    let response = ui
        .interact(r, ui.id().with(label), Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label);
    if response.hovered() {
        ui.painter().rect_filled(r.shrink(2.), 4, BACKGROUND);
    }
    icon_scaled(
        ui.painter(),
        r.center(),
        symbol,
        if active {
            accent
        } else if response.hovered() {
            TEXT
        } else {
            SECONDARY
        },
        scale(ui) * 0.72,
    );
    response.clicked()
}

impl Panel {
    pub(in crate::workshop) fn hud_inspector(
        &mut self,
        ui: &mut Ui,
        items: &[Item],
        edits: &mut Edits,
    ) {
        egui::ScrollArea::vertical()
            .id_salt("hud_inspector")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.controls(ui, items, edits);
            });
    }

    fn controls(&mut self, ui: &mut Ui, items: &[Item], edits: &mut Edits) {
        let accent = self.accent();
        let s = scale(ui);
        ui.spacing_mut().item_spacing = vec2(5., 4.) * s;
        heading(ui, "Layers", &items.len().to_string(), Icon::Layers, accent);
        if items.is_empty() {
            ui.colored_label(SECONDARY, "No HUD elements in this preview.");
            return;
        }
        ui.add_enabled_ui(!self.original, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("layer_list")
                .max_height(204. * s)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4. * s;
                    for item in items.iter().rev() {
                        ui.push_id(&item.id, |ui| self.layer(ui, item, edits));
                    }
                });
        });
        if self.original {
            ui.colored_label(
                SECONDARY,
                format!(
                    "Comparing the original. Press {} to resume editing.",
                    crate::shortcuts::Command::Compare.active(ui.ctx()).label()
                ),
            );
            return;
        }
        ui.add_space(10. * s);
        let selected = items
            .iter()
            .find(|i| self.canvas.is_selected(&i.id))
            .filter(|_| self.canvas.selected.len() == 1);
        let same_group = self.canvas.selected.first().is_some_and(|id| {
            let members = edits.members(id);
            members.len() == self.canvas.selected.len()
                && members.iter().all(|member| self.canvas.is_selected(member))
        });
        heading(
            ui,
            if same_group {
                "Group"
            } else if self.canvas.selected.len() > 1 {
                "Selection"
            } else {
                "Element"
            },
            selected.map_or("", |i| i.kind.workshop_name()),
            Icon::Pointer,
            accent,
        );
        let grouped = self
            .canvas
            .selected
            .iter()
            .any(|id| !edits.members(id).is_empty());
        if grouped || self.canvas.selected.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                if !same_group
                    && self.canvas.selected.len() > 1
                    && button(ui, "Group", false)
                        .on_hover_text(crate::shortcuts::Command::Group.active(ui.ctx()).label())
                        .clicked()
                {
                    edits.group(items, &self.canvas.selected);
                }
                if grouped
                    && button(ui, "Ungroup", false)
                        .on_hover_text(crate::shortcuts::Command::Ungroup.active(ui.ctx()).label())
                        .clicked()
                {
                    edits.ungroup(&self.canvas.selected);
                }
            });
        }
        if let Some(item) = selected {
            ui.push_id(&item.id, |ui| self.element(ui, items, item, edits));
        } else if self.canvas.selected.len() > 1 {
            ui.label(format!("{} elements selected", self.canvas.selected.len()));
            ui.colored_label(
                SECONDARY,
                "Drag the selection on the preview. Use Layers to edit one member.",
            );
        } else {
            ui.add_space(4. * s);
            ui.label(
                RichText::new("Select an element on the preview")
                    .size(12. * s)
                    .color(SECONDARY),
            );
        }
    }

    fn layer(&mut self, ui: &mut Ui, item: &Item, edits: &mut Edits) {
        let mut edit = edits.get(&item.id, item.geometry);
        let before = edit;
        let accent = self.accent();
        let s = scale(ui);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 30. * s), Sense::hover());
        if !ui.is_rect_visible(r) {
            return;
        }
        let action_width = (24. * s).max(28.);
        let main = r.with_max_x(r.right() - 2. * action_width);
        let members = edits.members(&item.id);
        let select = ui
            .interact(main, ui.id().with("select"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(format!(
                "{}\nCtrl+click to select multiple elements{}",
                item.id,
                if members.is_empty() {
                    String::new()
                } else {
                    format!(
                        "\nGroup of {} · Click the preview to select all",
                        members.len()
                    )
                }
            ));
        if select.clicked() {
            self.canvas.select(
                &item.id,
                ui.input(|i| i.modifiers.command || i.modifiers.shift),
            );
        }
        let selected = self.canvas.is_selected(&item.id);
        let p = ui.painter();
        p.rect_filled(
            r,
            5,
            if selected || select.hovered() {
                CONTROL
            } else {
                RAISED
            },
        );
        if selected {
            p.rect_stroke(r, 5, Stroke::new(1.5_f32, accent), StrokeKind::Inside);
        }
        if edit != item.geometry.initial {
            p.circle_filled(r.left_center() + vec2(9., 0.) * s, 2.8 * s, accent);
        }
        caption(
            ui,
            main.with_min_x(main.left() + 17. * s)
                .with_max_x(main.right() - if members.is_empty() { 0. } else { 22. * s }),
            item.kind.workshop_name(),
            12.5 * s,
            if selected {
                accent
            } else if edit.visible {
                TEXT
            } else {
                SECONDARY
            },
        );
        let eye = r
            .with_min_x(main.right())
            .with_max_x(r.right() - action_width);
        let lock = r.with_min_x(eye.right());
        if !members.is_empty() {
            icon_scaled(
                p,
                main.right_center() - vec2(12., 0.) * s,
                Icon::Layers,
                accent,
                0.72 * s,
            );
        }
        if layer_action(
            ui,
            eye,
            Icon::Eye(edit.visible),
            if edit.visible {
                "Hide element"
            } else {
                "Show element"
            },
            !edit.visible,
            accent,
        ) {
            edit.visible = !edit.visible;
        }
        if layer_action(
            ui,
            lock,
            Icon::Lock(edit.locked),
            if edit.locked {
                "Unlock element"
            } else {
                "Lock element"
            },
            edit.locked,
            accent,
        ) {
            edit.locked = !edit.locked;
        }
        if edit != before {
            edits.set(item, edit);
        }
    }

    fn element(&mut self, ui: &mut Ui, items: &[Item], item: &Item, edits: &mut Edits) {
        let mut edit = edits.get(&item.id, item.geometry);
        let before = edit;
        let initial = item.geometry.initial;
        let accent = self.accent();
        if edit.locked {
            if button(ui, "Unlock element", true).clicked() {
                edit.locked = false;
                edits.set(item, edit);
            }
            return;
        }
        let s = scale(ui);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 95. * s), Sense::hover());
        let left = r.with_max_x(r.center().x - 3.);
        let right = r.with_min_x(r.center().x + 3.);
        grid(ui, left, "Anchor", &mut edit.anchor, initial.anchor, accent);
        grid(
            ui,
            right,
            "Origin",
            &mut edit.origin,
            initial.origin,
            accent,
        );
        if button(ui, "Closest anchor", false)
            .on_hover_text("Use the closest screen or playfield anchor without moving the element")
            .clicked()
        {
            let frame = item.geometry.reference;
            let uv =
                (item.geometry.pivot(edit) - frame.min) / frame.size().max(egui::Vec2::splat(1.));
            edit.anchor = [uv.x, uv.y].map(|v| (v.clamp(0., 1.) * 2.).round() * 0.5);
        }
        section(ui, "Transform");
        pair(
            ui,
            "Position",
            &mut edit.position,
            initial.position,
            1.,
            -16384. ..=16384.,
            accent,
        );
        pair(
            ui,
            "Scale",
            &mut edit.scale,
            initial.scale,
            0.01,
            -16. ..=16.,
            accent,
        );
        for value in &mut edit.scale {
            if value.abs() < 0.01 {
                *value = 0.01_f32.copysign(*value);
            }
        }
        scalar(
            ui,
            "Rotation",
            &mut edit.rotation,
            initial.rotation,
            1.,
            -360. ..=360.,
            ("°", accent),
        );
        let mut opacity = edit.opacity * 100.;
        let old_opacity = opacity;
        scalar(
            ui,
            "Opacity",
            &mut opacity,
            initial.opacity * 100.,
            1.,
            0. ..=100.,
            ("%", accent),
        );
        if old_opacity != opacity {
            edit.opacity = opacity / 100.;
        }
        if edit != before {
            edits.set(item, edit);
        }
        section(ui, "Paint order");
        if let Some(index) = items.iter().position(|i| i.id == item.id) {
            ui.horizontal_wrapped(|ui| {
                for (other, title) in [
                    (index.checked_add(1), "Forward"),
                    (index.checked_sub(1), "Backward"),
                ] {
                    let neighbor = other.and_then(|i| items.get(i));
                    let movable =
                        neighbor.is_some_and(|n| !n.edit.locked && n.edit.order != edit.order);
                    if ui
                        .add_enabled_ui(movable, |ui| button(ui, title, false))
                        .inner
                        .clicked()
                        && let Some(n) = neighbor
                    {
                        let mut adjacent = edits.get(&n.id, n.geometry);
                        std::mem::swap(&mut edit.order, &mut adjacent.order);
                        edits.set(item, edit);
                        edits.set(n, adjacent);
                    }
                }
            });
        }
        let mut reset = initial;
        reset.order = edit.order;
        if edit != reset
            && button(ui, "Reset properties", false)
                .on_hover_text("Restore this element without changing layer order")
                .clicked()
        {
            edits.reset(&item.id);
            edits.set(item, reset);
        }
    }
}

fn grid(ui: &Ui, r: Rect, title: &str, value: &mut [f32; 2], initial: [f32; 2], accent: Color32) {
    let s = scale(ui);
    let cx = r.center().x;
    text(
        ui.painter(),
        pos2(cx, r.top() + 10. * s),
        Align2::CENTER_CENTER,
        title,
        13. * s,
        TEXT,
    );
    if *value != initial {
        ui.painter()
            .circle_filled(pos2(cx - 31. * s, r.top() + 10. * s), 3., accent);
    }
    let step = ((r.width() - 4.) / 3.).min(23. * s);
    let base = pos2(cx - step, r.top() + 34. * s);
    for row in 0..3 {
        for col in 0..3 {
            let uv = [col as f32 * 0.5, row as f32 * 0.5];
            let center = base + vec2(col as f32, row as f32) * step;
            let cell = Rect::from_center_size(center, egui::Vec2::splat(step - 2.));
            let response = ui
                .interact(cell, ui.id().with((title, row, col)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            if response.clicked() {
                *value = uv;
            }
            let on = *value == uv;
            ui.painter().rect_filled(
                cell,
                4,
                if on {
                    accent
                } else if response.hovered() {
                    CONTROL
                } else {
                    RAISED
                },
            );
            ui.painter().circle_filled(
                center,
                if on { 3.5 * s } else { 2. * s },
                if on { BACKGROUND } else { SECONDARY },
            );
            response.on_hover_text(format!(
                "{} · {} {}",
                title,
                ["Top", "Centre", "Bottom"][row],
                ["left", "centre", "right"][col]
            ));
        }
    }
}

fn field(
    ui: &mut Ui,
    r: Rect,
    value: &mut f32,
    speed: f32,
    range: RangeInclusive<f32>,
    suffix: &str,
) {
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r));
    let ui = &mut child;
    ui.spacing_mut().button_padding = vec2(2., 2.);
    ui.spacing_mut().interact_size = vec2(r.width(), r.height());
    ui.visuals_mut().widgets.inactive.weak_bg_fill = RAISED;
    ui.visuals_mut().widgets.hovered.weak_bg_fill = CONTROL;
    ui.visuals_mut().widgets.active.weak_bg_fill = CONTROL;
    ui.add_sized(
        r.size(),
        egui::DragValue::new(value)
            .speed(speed)
            .max_decimals(2)
            .range(range)
            .clamp_existing_to_range(false)
            .suffix(suffix),
    )
    .on_hover_text("Drag to adjust or click to type");
}

fn property(ui: &mut Ui, label: &str, changed: bool, accent: Color32) -> Rect {
    let s = scale(ui);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28. * s), Sense::hover());
    if changed {
        ui.painter()
            .circle_filled(r.left_center() + vec2(4., 0.), 3., accent);
    }
    text(
        ui.painter(),
        r.left_center() + vec2(13., 0.) * s,
        Align2::LEFT_CENTER,
        label,
        12.5 * s,
        TEXT,
    );
    r.with_min_x(r.left() + 74. * s)
}

fn pair(
    ui: &mut Ui,
    label: &str,
    value: &mut [f32; 2],
    initial: [f32; 2],
    speed: f32,
    range: RangeInclusive<f32>,
    accent: Color32,
) {
    let r = property(ui, label, *value != initial, accent);
    field(
        ui,
        r.with_max_x(r.center().x - 2.),
        &mut value[0],
        speed,
        range.clone(),
        "",
    );
    field(
        ui,
        r.with_min_x(r.center().x + 2.),
        &mut value[1],
        speed,
        range,
        "",
    );
}

fn scalar(
    ui: &mut Ui,
    label: &str,
    value: &mut f32,
    initial: f32,
    speed: f32,
    range: RangeInclusive<f32>,
    style: (&str, Color32),
) {
    let r = property(ui, label, *value != initial, style.1);
    field(ui, r, value, speed, range, style.0);
}
