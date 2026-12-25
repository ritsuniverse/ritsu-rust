//! Edits the active profile's draft. Only the settings footer persists it.
mod guides;
mod transfer;
use super::{form, frame, overlay, toggle};
use crate::{
    song_select,
    theme::{PINK, SECONDARY, TEXT},
    topbar,
};
use egui::{Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind, Ui};
use ritsu_contracts::interface::{Alignment, InterfaceSettings, Preset, Slot};

pub(super) struct Editor {
    pub(super) comparing: bool,
    full: bool,
    tab: Tab,
    file_error: Option<String>,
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

/// The screens that can be arranged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tab {
    #[default]
    Select,
    Mods,
    Results,
}

impl Tab {
    const ALL: [(Self, &'static str); 3] = [
        (Self::Select, "Song Select"),
        (Self::Mods, "Mod Select"),
        (Self::Results, "Results"),
    ];
    fn slots(self) -> &'static [Slot] {
        match self {
            Self::Select => &Slot::ALL,
            Self::Mods => &Slot::MODS,
            Self::Results => &Slot::RESULTS,
        }
    }
    /// Where its parts are, for those that only show here as boxes.
    fn frames(self, screen: Rect, layout: &InterfaceSettings) -> Vec<(Slot, Rect)> {
        match self {
            Self::Select => vec![],
            Self::Mods => {
                let area = song_select::mods_area(screen, layout);
                let unit = song_select::unit(screen);
                crate::mods::frames(area, unit, layout).to_vec()
            }
            Self::Results => crate::results::workshop_frames(screen, layout).to_vec(),
        }
    }
}

impl Default for Editor {
    fn default() -> Self {
        Self {
            slot: Slot::List,
            comparing: false,
            full: false,
            tab: Tab::Select,
            file_error: None,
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

fn moved(start: [f32; 2], delta: egui::Vec2, unit: f32) -> [f32; 2] {
    let axis = |v: f32, d: f32, limit: f32| (v + d / unit).round().clamp(-limit, limit);
    [
        axis(start[0], delta.x, 1366.),
        axis(start[1], delta.y, 768.),
    ]
}

impl Editor {
    /// Whether the choices of the 4.0 Song Select belong under the preview.
    pub(super) fn shows_song_select(&self, current: &InterfaceSettings) -> bool {
        self.tab != Tab::Results && !self.comparing && current.preset() != Preset::Stable
    }

    pub(super) fn preview_input(&mut self, ctx: &egui::Context, escape: bool) -> bool {
        use egui::Key;
        if self.full {
            if escape || ctx.input(|i| i.key_pressed(Key::Tab) || i.key_pressed(Key::F4)) {
                self.full = false;
                ctx.request_repaint();
            }
            return true;
        }
        if ctx.memory(|m| m.any_popup_open()) {
            return false;
        }
        if escape && self.comparing {
            self.comparing = false;
            return true;
        }
        if escape && self.confirm {
            self.confirm = false;
            return true;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::F3)) {
            self.comparing = !self.comparing;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::F4)) {
            self.full = true;
            return true;
        }
        false
    }

    pub(super) fn show_mods(&mut self) {
        self.tab = Tab::Mods;
        self.slot = Slot::ModList;
    }

    pub(super) fn preview_boxes(&self, ctx: &egui::Context, layout: &InterfaceSettings) {
        if self.tab == Tab::Select || !self.full {
            return;
        }
        let p = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("result-layout"),
        ));
        let screen = ctx.screen_rect();
        p.rect_filled(screen, 0., Color32::from_rgb(21, 19, 32));
        for (slot, r) in self.tab.frames(screen, layout) {
            if layout.placement(slot).visible {
                p.rect_filled(r, 5., Color32::from_rgb(57, 49, 78));
                p.rect_stroke(r, 5., Stroke::new(1_f32, PINK), StrokeKind::Inside);
                p.text(
                    r.center(),
                    Align2::CENTER_CENTER,
                    slot.label(),
                    FontId::proportional(17.),
                    TEXT,
                );
            }
        }
        p.text(
            screen.center_bottom() - egui::vec2(0., 24.),
            Align2::CENTER_CENTER,
            "Layout · Esc to return",
            FontId::proportional(15.),
            TEXT,
        );
    }
    fn clear_selection(&mut self) {
        self.file_error = None;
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

    /// Interface set choice, shared by the Interface section and the editor.
    pub(super) fn choose(&mut self, ui: &mut Ui, current: &mut InterfaceSettings) {
        let mut selected = None;
        let row = form::dropdown(ui, "Interface set", current.name(), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("interface-list")
                .max_height(230. * overlay::unit(ui.ctx()))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for name in current.names() {
                        if form::option(ui, name, "", current.name() == name, false) {
                            selected = Some(name.to_owned());
                        }
                    }
                });
        });
        let default = InterfaceSettings::default();
        if current.name() != default.name() && form::revert(ui, row, "Interface set") {
            selected = Some(default.name().to_owned());
        }
        if let Some(name) = selected
            && name != current.name()
        {
            let before = current.clone();
            current.select(&name);
            self.clear_selection();
            self.pending = Some(before);
            self.checkpoint(current);
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        current: &mut InterfaceSettings,
        saved: &InterfaceSettings,
    ) {
        form::group(ui, "Interface Workshop");
        ui.horizontal_wrapped(|ui| {
            let previous = self.tab;
            for (tab, name) in Tab::ALL {
                ui.selectable_value(&mut self.tab, tab, name);
            }
            if self.tab != previous {
                self.drag = None;
                self.slot = match self.tab {
                    Tab::Select => Slot::List,
                    Tab::Mods => Slot::ModList,
                    Tab::Results => Slot::ResultScore,
                };
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.toggle_value(&mut self.comparing, "Compare saved · F3");
            if ui
                .button("Full preview · F4")
                .on_hover_text("Escape or Tab to return")
                .clicked()
            {
                self.full = true;
            }
        });
        if self.comparing {
            ui.colored_label(SECONDARY, format!("Saved layout · {}", saved.name()));
            self.canvas(ui, &mut saved.clone());
            return;
        }
        if !ui.ctx().wants_keyboard_input() && !ui.input(|i| i.pointer.primary_down()) {
            if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z)) {
                self.history(current, false);
            } else if ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y)) {
                self.history(current, true);
            }
        }
        self.choose(ui, current);
        frame(ui, |ui| {
            let before = current.clone();
            ui.colored_label(
                SECONDARY,
                if current.editable() {
                    format!(
                        "Based on {} · Apply to save to this profile.",
                        current.preset().label()
                    )
                } else {
                    "Protected preset · Editing creates a copy.".into()
                },
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.name)
                    .hint_text("New name")
                    .char_limit(40)
                    .desired_width(f32::INFINITY),
            );
            ui.horizontal_wrapped(|ui| {
                if ui.button("Import…").clicked() {
                    let result = transfer::import(current);
                    self.clear_selection();
                    self.file_error = result.err();
                }
                if ui.button("Export…").clicked() {
                    self.file_error = transfer::export(current).err();
                }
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
            if let Some(error) = &self.file_error {
                ui.colored_label(PINK, error);
            }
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
            {
                let mut priority = current.skin_priority();
                if self.tab == Tab::Select {
                    toggle(ui, &mut priority, "Use skin artwork for beatmap panels");
                }
                if priority != current.skin_priority() {
                    current.make_editable();
                    current.set_skin_priority(priority);
                }
            }
            self.canvas(ui, current);
            self.inspector(ui, current);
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
        ui.label("Layers");
        ui.horizontal_wrapped(|ui| {
            for &slot in self.tab.slots() {
                let ink = if current.placement(slot).visible {
                    TEXT
                } else {
                    overlay::MUTED
                };
                ui.selectable_value(
                    &mut self.slot,
                    slot,
                    egui::RichText::new(slot.label()).color(ink),
                );
            }
        });
        ui.separator();
        ui.colored_label(PINK, self.slot.label());
        let mut p = current.placement(self.slot);
        if !ui.ctx().wants_keyboard_input() && !ui.input(|i| i.pointer.primary_down()) {
            let delta = ui.input(|i| {
                let pressed = |key| if i.key_pressed(key) { 1. } else { 0. };
                let step = if i.modifiers.shift { 10. } else { 1. };
                egui::vec2(
                    pressed(egui::Key::ArrowRight) - pressed(egui::Key::ArrowLeft),
                    pressed(egui::Key::ArrowDown) - pressed(egui::Key::ArrowUp),
                ) * step
            });
            if delta != egui::Vec2::ZERO {
                p.offset = moved(p.offset, delta, 1.);
            }
        }
        toggle(ui, &mut p.visible, "Visible");
        toggle(
            ui,
            &mut self.snap,
            "Snap to edges and centres · Alt to bypass",
        );
        if self.slot == Slot::TopBar {
            bar_order(ui, current);
        } else {
            let previous = current.alignment(self.slot);
            let mut custom = previous.is_some();
            toggle(ui, &mut custom, "Custom anchor and origin");
            let mut a = previous.unwrap_or(Alignment {
                anchor: 4,
                origin: 4,
            });
            if custom {
                ui.horizontal_wrapped(|ui| {
                    for (title, index) in [("Anchor", &mut a.anchor), ("Origin", &mut a.origin)] {
                        ui.vertical(|ui| {
                            ui.label(title);
                            egui::Grid::new(title).spacing([3., 3.]).show(ui, |ui| {
                                for i in 0..9 {
                                    let fill = if *index == i { PINK } else { overlay::MUTED };
                                    if ui
                                        .add_sized([22., 22.], egui::Button::new("").fill(fill))
                                        .clicked()
                                    {
                                        *index = i;
                                    }
                                    if i % 3 == 2 {
                                        ui.end_row();
                                    }
                                }
                            });
                        });
                    }
                });
            }
            let next = custom.then_some(a);
            if previous != next {
                current.make_editable();
                current.set_alignment(self.slot, next);
            }
        }
        ui.colored_label(SECONDARY, "Arrow keys move 1 unit · Shift moves 10");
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
            current.make_editable();
            current.set_placement(self.slot, p);
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Reset component").clicked() {
                current.reset_component(self.slot);
            }
            if ui
                .add_enabled(current.editable(), egui::Button::new("Reset layout"))
                .clicked()
            {
                current.reset();
            }
        });
    }

    fn canvas(&mut self, ui: &mut Ui, current: &mut InterfaceSettings) {
        let screen = ui.ctx().screen_rect();
        let scale = (ui.available_width() / screen.width())
            .min(270. * overlay::unit(ui.ctx()) / screen.height())
            .max(0.001);
        let (area, response) =
            ui.allocate_exact_size(screen.size() * scale, Sense::click_and_drag());
        let bar = current.placement(Slot::TopBar);
        let height = topbar::selection_height(ui.ctx(), bar);
        let frames = if self.tab != Tab::Select {
            self.tab.frames(screen, current)
        } else {
            let mut list = song_select::frames(screen, height, current, song_select::OPEN).to_vec();
            list.push((Slot::TopBar, topbar::bar_rect(screen, height, bar)));
            list
        };
        let rects = frames.into_iter().map(|(slot, r)| {
            (
                slot,
                Rect::from_min_size(area.min + (r.min - screen.min) * scale, r.size() * scale),
            )
        });
        let rects: Vec<_> = rects.collect();
        let paint = ui.painter().with_clip_rect(ui.clip_rect().intersect(area));
        paint.rect_filled(area, 3., Color32::from_rgb(21, 19, 32));
        let pointer = ui.input(|i| i.pointer.press_origin());
        let mut target = None;
        for &(slot, rect) in &rects {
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
        if self.comparing {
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
            let unit = (area.width() / 1366.).min(area.height() / 768.).max(0.001);
            let mut delta = pos - origin;
            if self.snap
                && !ui.input(|i| i.modifiers.alt)
                && let Some((_, rect)) = rects.iter().find(|(slot, _)| *slot == self.slot)
            {
                let prior = egui::Vec2::from(p.offset) - egui::Vec2::from(start);
                let moving = rect.translate(delta - prior * unit);
                let targets = rects
                    .iter()
                    .filter(|(slot, _)| *slot != self.slot && current.placement(*slot).visible)
                    .map(|(_, r)| *r);
                let (correction, guides) =
                    guides::snap(moving, std::iter::once(area).chain(targets));
                delta += correction;
                if let Some(x) = guides[0] {
                    paint.vline(x, area.y_range(), Stroke::new(1_f32, PINK));
                }
                if let Some(y) = guides[1] {
                    paint.hline(area.x_range(), y, Stroke::new(1_f32, PINK));
                }
            }
            p.offset = moved(start, delta, unit);
            if p != current.placement(self.slot) {
                current.make_editable();
                current.set_placement(self.slot, p);
            }
        }
        if !response.dragged() {
            self.drag = None;
        }
    }
}

/// Order of what is on the right of the top bar, on every screen.
fn bar_order(ui: &mut Ui, current: &mut InterfaceSettings) {
    let mut order = current.bar();
    ui.label("Right of the bar, from left to right · Drag to move");
    let mut cells = Vec::with_capacity(order.len());
    let mut held = None;
    let mut moves = None;
    ui.horizontal_wrapped(|ui| {
        for (i, part) in order.into_iter().enumerate() {
            let button = egui::Button::new(part.label()).sense(Sense::click_and_drag());
            // The name stays with the part, so a drag goes on when it moves.
            let hit = ui
                .push_id(("bar-part", part.label()), |ui| ui.add(button))
                .inner;
            let hit = hit.on_hover_cursor(egui::CursorIcon::Grab);
            if hit.has_focus() {
                let step = ui.input_mut(|k| {
                    let mut key = |key| k.consume_key(egui::Modifiers::ALT, key);
                    i32::from(key(egui::Key::ArrowRight)) - i32::from(key(egui::Key::ArrowLeft))
                });
                let to = i.saturating_add_signed(step as isize);
                if step != 0 && to < order.len() {
                    moves = Some((i, to));
                }
            }
            if hit.dragged() {
                held = Some((i, hit.interact_pointer_pos()));
            }
            cells.push(hit.rect);
        }
    });
    if let Some((from, Some(at))) = held
        && let Some(to) = cells.iter().position(|cell| cell.contains(at))
        && from != to
    {
        moves = Some((from, to));
    }
    if let Some((from, to)) = moves {
        if from < to {
            order[from..=to].rotate_left(1);
        } else {
            order[to..=from].rotate_right(1);
        }
        current.make_editable();
        current.set_bar(order);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;
    #[test]
    fn drag_uses_reference_coordinates_and_clamps_to_limits() {
        assert_eq!(moved([0., 0.], vec2(5., -6.), 0.5), [10., -12.]);
        assert_eq!(moved([1365., -760.], vec2(5., -6.), 0.5), [1366., -768.]);
    }

    #[test]
    fn full_preview_leaves_comparison_and_draft_intact_until_second_escape() {
        let ctx = egui::Context::default();
        let mut editor = Editor::default();
        let frame = |editor: &mut Editor, key: egui::Key| {
            let mut hidden = false;
            let _ = ctx.run(
                egui::RawInput {
                    events: vec![egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    ..Default::default()
                },
                |ctx| hidden = editor.preview_input(ctx, key == egui::Key::Escape),
            );
            hidden
        };
        assert!(!frame(&mut editor, egui::Key::F3));
        assert!(editor.comparing);
        assert!(frame(&mut editor, egui::Key::F4));
        assert!(editor.full);
        assert!(frame(&mut editor, egui::Key::Escape));
        assert!(!editor.full && editor.comparing);
        assert!(frame(&mut editor, egui::Key::Escape));
        assert!(!editor.comparing);
        assert!(!frame(&mut editor, egui::Key::Escape));
    }

    #[test]
    fn dragging_a_part_of_the_bar_moves_it() {
        use ritsu_contracts::interface::BarPart::{Clock, Music, Notices, Profile};
        let ctx = egui::Context::default();
        let mut sets = InterfaceSettings::default();
        let mut places = std::collections::HashMap::new();
        let mut frame = |sets: &mut InterfaceSettings, events: Vec<egui::Event>| {
            let output = ctx.run(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::pos2(0., 0.), vec2(900., 300.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| bar_order(ui, sets));
                },
            );
            for shape in output.shapes {
                if let egui::Shape::Text(text) = shape.shape {
                    let at = text.visual_bounding_rect().center();
                    places.insert(text.galley.text().to_owned(), at);
                }
            }
            places.clone()
        };
        let places = frame(&mut sets, vec![]);
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let (bell, music) = (places["Notifications"], places["Music"]);
        frame(&mut sets, vec![egui::Event::PointerMoved(bell)]);
        frame(&mut sets, vec![button(bell, true)]);
        frame(&mut sets, vec![egui::Event::PointerMoved(music)]);
        frame(&mut sets, vec![egui::Event::PointerMoved(music)]);
        assert_eq!(sets.bar(), [Notices, Music, Clock, Profile]);
        assert!(sets.editable(), "a preset is copied first");
        frame(&mut sets, vec![button(music, false)]);
        assert_eq!(sets.bar(), [Notices, Music, Clock, Profile]);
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
