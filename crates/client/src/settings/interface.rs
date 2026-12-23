//! Edits the active profile's draft. Only the settings footer persists it.
use super::{part, toggle};
use crate::{
    song_select,
    theme::{PINK, SECONDARY, TEXT},
    topbar,
};
use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind, Ui};
use ritsu_contracts::interface::{InterfaceSettings, Placement, Slot};

pub(super) struct Editor {
    slot: Slot,
    name: String,
    confirm: bool,
    invalid: bool,
    snap: bool,
    drag: Option<[f32; 2]>,
    undo: Vec<InterfaceSettings>,
    redo: Vec<InterfaceSettings>,
    pending: Option<InterfaceSettings>,
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            slot: Slot::List,
            name: String::new(),
            confirm: false,
            invalid: false,
            snap: true,
            drag: None,
            undo: Vec::new(),
            redo: Vec::new(),
            pending: None,
        }
    }
}

fn moved(start: [f32; 2], delta: egui::Vec2, unit: f32, snap: bool) -> [f32; 2] {
    let step = if snap { 8. } else { 1. };
    let axis =
        |v: f32, d: f32, limit: f32| (((v + d / unit) / step).round() * step).clamp(-limit, limit);
    [
        axis(start[0], delta.x, 1366.),
        axis(start[1], delta.y, 768.),
    ]
}

impl Editor {
    fn clear_selection(&mut self) {
        self.name.clear();
        self.invalid = false;
        self.confirm = false;
        self.drag = None;
    }
    fn checkpoint(&mut self, current: &InterfaceSettings) {
        if let Some(before) = self.pending.take()
            && before != *current
        {
            if self.undo.len() >= 32 {
                self.undo.remove(0);
            }
            self.undo.push(before);
            self.redo.clear();
        }
    }

    fn history(&mut self, current: &mut InterfaceSettings, redo: bool) {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(snapshot) = from.pop() {
            to.push(std::mem::replace(current, snapshot));
            self.clear_selection();
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, current: &mut InterfaceSettings) {
        part(ui, "Interface Workshop", |ui| {
            ui.label("Song Select");
            let mut selected = None;
            egui::ComboBox::from_id_salt("interface-set")
                .selected_text(current.name())
                .width(ui.available_width())
                .show_ui(ui, |ui| {
                    for name in current.names() {
                        if ui.selectable_label(current.name() == name, name).clicked() {
                            selected = Some(name.to_owned());
                        }
                    }
                });
            let before = current.clone();
            if let Some(name) = selected {
                current.select(&name);
                self.clear_selection();
            }
            ui.colored_label(
                SECONDARY,
                if current.editable() {
                    format!(
                        "Based on {} · Apply to save to this profile.",
                        current.preset().label()
                    )
                } else {
                    "Protected preset · Create a copy to edit it.".into()
                },
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.name)
                    .hint_text("New name")
                    .char_limit(40)
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal_wrapped(|ui| {
                if ui.button("Create copy").clicked() {
                    if current.create(self.name.trim()) {
                        self.clear_selection();
                    } else {
                        self.invalid = true;
                    }
                }
                if current.editable() {
                    if ui.button("Rename").clicked() {
                        if current.rename(self.name.trim()) {
                            self.clear_selection();
                        } else {
                            self.invalid = true;
                        }
                    }
                    if ui.button("Delete…").clicked() {
                        self.confirm = true;
                    }
                }
            });
            if self.confirm {
                ui.label(format!("Remove “{}” from this profile?", current.name()));
                ui.horizontal(|ui| {
                    if ui.button("Remove copy").clicked() {
                        current.delete();
                        self.clear_selection();
                    }
                    if ui.button("Cancel").clicked() {
                        self.confirm = false;
                    }
                });
            }
            if self.invalid {
                ui.colored_label(PINK, "Choose a unique name of 1–40 characters.");
            }
            if current.editable() {
                let mut priority = current.skin_priority();
                toggle(ui, &mut priority, "Use skin artwork for beatmap panels");
                if priority != current.skin_priority() {
                    current.set_skin_priority(priority);
                }
            }
            self.canvas(ui, current);
            if current.editable() {
                self.inspector(ui, current);
            }
            if before != *current && self.pending.is_none() {
                self.pending = Some(before);
            }
            if !ui.input(|i| i.pointer.primary_down()) {
                self.checkpoint(current);
            }
            if current.editable() || !self.undo.is_empty() || !self.redo.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(!self.undo.is_empty(), egui::Button::new("Undo"))
                        .clicked()
                    {
                        self.history(current, false);
                    }
                    if ui
                        .add_enabled(!self.redo.is_empty(), egui::Button::new("Redo"))
                        .clicked()
                    {
                        self.history(current, true);
                    }
                });
            }
        });
    }

    fn inspector(&mut self, ui: &mut Ui, current: &mut InterfaceSettings) {
        egui::ComboBox::from_id_salt("song-slot")
            .selected_text(self.slot.label())
            .show_ui(ui, |ui| {
                for slot in Slot::ALL {
                    ui.selectable_value(&mut self.slot, slot, slot.label());
                }
            });
        let mut p = current.placement(self.slot);
        toggle(ui, &mut p.visible, "Visible");
        toggle(ui, &mut self.snap, "Snap drag to 8 units");
        ui.horizontal_wrapped(|ui| {
            for (label, x, limit) in [("X", 0, 1366.), ("Y", 1, 768.)] {
                ui.label(label);
                ui.add(
                    egui::DragValue::new(&mut p.offset[x])
                        .range(-limit..=limit)
                        .speed(1.),
                );
            }
        });
        ui.add(
            egui::Slider::new(&mut p.scale, 0.5..=2.)
                .text("Scale")
                .step_by(0.01),
        );
        if p != current.placement(self.slot) {
            current.set_placement(self.slot, p);
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Reset component").clicked() {
                current.set_placement(self.slot, Placement::default());
            }
            if ui.button("Reset layout").clicked() {
                current.reset();
            }
        });
    }

    fn canvas(&mut self, ui: &mut Ui, current: &mut InterfaceSettings) {
        let screen = ui.ctx().screen_rect();
        let scale = (ui.available_width() / screen.width())
            .min(210. / screen.height())
            .max(0.001);
        let (area, response) =
            ui.allocate_exact_size(screen.size() * scale, Sense::click_and_drag());
        let bar = current.placement(Slot::TopBar);
        let height = topbar::selection_height(ui.ctx(), bar);
        let frames = song_select::frames(screen, height, current);
        let rects = frames
            .into_iter()
            .chain([(Slot::TopBar, topbar::bar_rect(screen, height, bar))])
            .map(|(slot, r)| {
                (
                    slot,
                    Rect::from_min_size(area.min + (r.min - screen.min) * scale, r.size() * scale),
                )
            });
        let paint = ui.painter().with_clip_rect(ui.clip_rect().intersect(area));
        paint.rect_filled(area, 3., Color32::from_rgb(21, 19, 32));
        let pointer = ui.input(|i| i.pointer.press_origin());
        let mut target = None;
        for (slot, rect) in rects {
            if !current.placement(slot).visible {
                continue;
            }
            if pointer.is_some_and(|p| rect.contains(p)) {
                target = Some(slot);
            }
            let color = if self.slot == slot { PINK } else { SECONDARY };
            paint.rect_filled(rect.shrink(1.), 2., color.gamma_multiply(0.35));
            paint.rect_stroke(
                rect.shrink(1.),
                2.,
                Stroke::new(1_f32, color),
                StrokeKind::Inside,
            );
            if rect.height() > 13. && rect.width() > slot.label().len() as f32 * 6. {
                paint.text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    slot.label(),
                    FontId::proportional(11.),
                    TEXT,
                );
            }
        }
        if !current.editable() {
            return;
        }
        if (response.clicked() || response.drag_started())
            && let Some(slot) = target
        {
            self.slot = slot;
            self.drag = Some(current.placement(slot).offset);
        }
        if response.dragged()
            && let (Some(start), Some(origin), Some(pos)) =
                (self.drag, pointer, response.interact_pointer_pos())
        {
            let mut p = current.placement(self.slot);
            p.offset = moved(
                start,
                pos - origin,
                (area.width() / 1366.).min(area.height() / 768.),
                self.snap,
            );
            current.set_placement(self.slot, p);
        }
        if !response.dragged() {
            self.drag = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;
    #[test]
    fn drag_uses_reference_coordinates_and_optional_snap() {
        assert_eq!(moved([0., 0.], vec2(5., -6.), 0.5, true), [8., -16.]);
        assert_eq!(moved([0., 0.], vec2(5., -6.), 0.5, false), [10., -12.]);
    }

    #[test]
    fn undo_restores_removed_copy_and_new_edit_invalidates_redo() {
        let mut sets = InterfaceSettings::default();
        sets.select("Stable");
        assert!(sets.create("A"));
        let mut editor = Editor {
            pending: Some(sets.clone()),
            ..Default::default()
        };
        sets.delete();
        editor.checkpoint(&sets);
        editor.history(&mut sets, false);
        assert_eq!(sets.name(), "A");
        editor.pending = Some(sets.clone());
        sets.rename("B");
        editor.checkpoint(&sets);
        assert!(editor.redo.is_empty());
    }
}
