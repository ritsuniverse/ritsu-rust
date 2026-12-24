//! Skin Workshop navigation and actions, based on the Ritsu C# client (MIT).
use super::*;
use crate::controls::*;
pub(super) use crate::controls::{button, section};
use egui::{Align2, StrokeKind};
mod inspector;
#[cfg(test)]
mod tests;

#[derive(Default)]
pub(super) struct FooterActions {
    pub(super) close: bool,
    pub(super) undo: bool,
    pub(super) redo: bool,
    pub(super) reset: bool,
    pub(super) compare: bool,
    pub(super) full: bool,
    pub(super) save: bool,
    pub(super) export: bool,
    pub(super) library: bool,
}

impl Category {
    fn presentation(self) -> (&'static str, Icon) {
        match self {
            Self::Gameplay => ("Gameplay", Icon::Game),
            Self::Circles => ("Circles", Icon::Circle),
            Self::Sliders => ("Sliders", Icon::Slider),
            Self::Spinners => ("Spinners", Icon::Spinner),
            Self::Cursor => ("Cursor", Icon::Pointer),
            Self::Sounds => ("Sounds", Icon::Sounds),
            Self::Elements => ("Elements", Icon::Layers),
        }
    }

    pub(super) fn label(self) -> &'static str {
        self.presentation().0
    }
    pub(super) fn icon(self) -> Icon {
        self.presentation().1
    }

    fn changed(self, p: &Project<'_>) -> bool {
        let changed = match self {
            Self::Gameplay => !p.sources.edits.is_empty(),
            Self::Elements => {
                p.editor.as_deref().is_some_and(|e| e.is_modified())
                    || p.sources.progress_group.is_some()
            }
            Self::Sounds => !p.sources.sounds.is_empty(),
            _ => false,
        };
        changed
            || gallery::components(self)
                .iter()
                .any(|&component| p.sources.components.contains(component))
    }
}

fn skin_name(path: &Path) -> &str {
    let archive = path
        .extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("osk") || ext.eq_ignore_ascii_case("zip"));
    if archive {
        path.file_stem()
    } else {
        path.file_name()
    }
    .and_then(|s| s.to_str())
    .unwrap_or("Local skin")
}

impl Panel {
    pub(super) fn header(&mut self, ui: &mut Ui, p: &Project<'_>) {
        let s = scale(ui);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34. * s), Sense::hover());
        let narrow = r.width() < 700. * s;
        let title = if narrow {
            "Workshop"
        } else if self.alternate {
            "Ritsu Studio"
        } else {
            "Skin Workshop"
        };
        let wedge = r.with_max_x(r.left() + if narrow { 116. } else { 218. } * s);
        heading_at(ui, wedge, title, "", Icon::Brush, self.accent());
        let picker = r
            .shrink2(vec2(0., 3. * s))
            .with_min_x(wedge.right() + 6. * s)
            .with_max_x(
                (wedge.right() + 687. * s).min(r.right() - if narrow { 80. } else { 172. } * s),
            );
        dropdown(ui, picker, "Skin", p.skin, |ui| {
            ui.set_width((picker.width() - 16.).max(185. * s));
            ui.spacing_mut().item_spacing = vec2(4., 3.) * s;
            ui.horizontal_wrapped(|ui| {
                if button(ui, "+ Folder", false).clicked() {
                    ui.memory_mut(|m| m.close_popup());
                    self.browse_skin = rfd::FileDialog::new()
                        .set_title("Choose a skin folder")
                        .pick_folder();
                }
                if button(ui, "+ Archive", false)
                    .on_hover_text("Choose an .osk or .zip skin")
                    .clicked()
                {
                    ui.memory_mut(|m| m.close_popup());
                    self.browse_skin = rfd::FileDialog::new()
                        .add_filter("Skin", &["osk", "zip"])
                        .pick_file();
                }
                if button(ui, "Refresh", false).clicked() {
                    self.refresh_skins = true;
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().max_height(280. * s).show_rows(
                ui,
                27. * s,
                p.skins.len() + 1,
                |ui, range| {
                    for i in range {
                        let path = i.checked_sub(1).map(|idx| p.skins[idx].as_path());
                        let label = path.map_or("Argon", skin_name);
                        let (row, response) = ui.allocate_exact_size(
                            vec2(ui.available_width(), 27. * s),
                            Sense::click(),
                        );
                        if response.hovered() || response.has_focus() {
                            ui.painter().rect_filled(row, 4, CONTROL);
                        }
                        caption(
                            ui,
                            row.shrink2(vec2(9. * s, 0.)),
                            label,
                            13. * s,
                            if path == p.active_skin {
                                self.accent()
                            } else {
                                TEXT
                            },
                        );
                        if response.clicked() {
                            if path != p.active_skin {
                                self.switch_skin =
                                    Some(path.map(Path::to_path_buf).unwrap_or_default());
                            }
                            ui.memory_mut(|m| m.close_popup());
                        }
                        if let Some(path) = path {
                            response.on_hover_text(path.display().to_string());
                        }
                    }
                },
            );
        });
        let status = r.with_min_x(picker.right() + 10. * s);
        let label = if p.dirty { "Unsaved" } else { "Saved" };
        caption(
            ui,
            status,
            label,
            11.8 * s,
            if p.dirty { self.accent() } else { SECONDARY },
        );
        if !self.message.is_empty() {
            let info = status.with_min_x(status.left() + 65. * s);
            if info.width() > 72. * s {
                caption(ui, info, &self.message, 11.8 * s, TEXT);
            }
            ui.interact(status, ui.id().with("status"), Sense::hover())
                .on_hover_text(&self.message);
        }
    }

    pub(super) fn categories(&mut self, ui: &mut Ui, p: &Project<'_>) {
        let s = scale(ui);
        let accent = self.accent();
        ui.spacing_mut().item_spacing.y = 5. * s;
        heading(ui, "Categories", "", Icon::List, accent);
        ui.add_space(5. * s);
        egui::ScrollArea::vertical()
            .id_salt("categories")
            .max_height((ui.available_height() - 38. * s).max(38.7 * s))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for category in [
                    Category::Gameplay,
                    Category::Circles,
                    Category::Sliders,
                    Category::Spinners,
                    Category::Cursor,
                    Category::Sounds,
                    Category::Elements,
                ] {
                    let (r, response) = ui
                        .allocate_exact_size(vec2(ui.available_width(), 38.7 * s), Sense::click());
                    if response.clicked() {
                        if self.category != category
                            && (self.category == Category::Gameplay
                                || category == Category::Gameplay)
                        {
                            self.library = category != Category::Gameplay;
                        }
                        self.category = category;
                    }
                    let selected = self.category == category;
                    let hovered = response.hovered() || response.has_focus();
                    let t = ritsu_framework::ui::motion::toggle(
                        ui.ctx(),
                        response.id,
                        selected || hovered,
                        0.15,
                    );
                    ui.painter()
                        .rect_filled(r, 5, RAISED.lerp_to_gamma(CONTROL, t));
                    if selected {
                        ui.painter().rect_stroke(
                            r,
                            5,
                            Stroke::new(1.5 * s, accent),
                            StrokeKind::Inside,
                        );
                    }
                    icon_scaled(
                        ui.painter(),
                        r.left_center() + vec2(20. * s, 0.),
                        category.icon(),
                        SECONDARY,
                        0.8 * s,
                    );
                    caption(
                        ui,
                        r.with_min_x(r.left() + 39. * s)
                            .with_max_x(r.right() - 24. * s),
                        category.label(),
                        12.8 * s,
                        TEXT,
                    );
                    if category.changed(p) {
                        ui.painter().circle_filled(
                            r.right_center() - vec2(17. * s, 0.),
                            3.8 * s,
                            accent,
                        );
                    }
                    response
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .on_hover_text("A dot means this category differs from the skin");
                }
            });
        ui.add_space((ui.available_height() - 32. * s).max(0.));
        let (r, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 32. * s), Sense::click());
        let color = if response.hovered() || response.has_focus() {
            accent
        } else {
            SECONDARY
        };
        icon_scaled(
            ui.painter(),
            r.left_center() + vec2(20. * s, 0.),
            Icon::Settings,
            color,
            0.86 * s,
        );
        caption(
            ui,
            r.with_min_x(r.left() + 39. * s),
            "Sources",
            12.8 * s,
            color,
        );
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Layout sources, saved versions and map preview settings")
            .clicked()
        {
            self.configure = true;
        }
    }

    pub(super) fn footer(&mut self, ui: &mut Ui, p: &Project<'_>) -> FooterActions {
        let s = scale(ui);
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 58. * s), Sense::hover());
        let unit = s.min(r.width() / 882.);
        let enabled = !self.original;
        let module = |kind, label, key, color, active, enabled, x: f32| {
            let (y, w, h) = if matches!(kind, Icon::Back) {
                (3., 220., 44.)
            } else {
                (1., 113., 57.)
            };
            let rect = Rect::from_min_size(r.min + vec2(x * unit, y * s), vec2(w * unit, h * s));
            FooterModule {
                kind,
                label,
                key,
                color,
                active,
                enabled,
            }
            .show(ui, rect)
        };
        use crate::shortcuts::Command as Cmd;
        let mut actions = FooterActions {
            close: module(Icon::Back, "Back", "Esc", PINK, false, true, 14.),
            reset: module(
                Icon::Reset,
                "Reset",
                &Cmd::Reset.active(ui.ctx()).label(),
                BLUE,
                false,
                enabled,
                266.,
            ),
            compare: module(
                Icon::Compare,
                "Compare",
                &Cmd::Compare.active(ui.ctx()).label(),
                Color32::from_rgb(157, 122, 255),
                self.original,
                true,
                375.,
            ),
            save: module(
                Icon::Save,
                "Save",
                &Cmd::Save.active(ui.ctx()).label(),
                self.accent(),
                false,
                enabled && p.dirty,
                484.,
            ),
            library: module(
                Icon::Library,
                "Library",
                &Cmd::Library.active(ui.ctx()).label(),
                LIME,
                self.library,
                true,
                593.,
            ),
            full: module(
                Icon::Full,
                "Full preview",
                &Cmd::Full.active(ui.ctx()).label(),
                Color32::from_rgb(255, 215, 112),
                false,
                true,
                702.,
            ),
            ..Default::default()
        };
        let more = Rect::from_center_size(
            r.left_center() + vec2(850. * unit, 0.),
            vec2(40. * unit, 34. * s),
        );
        let response = ui
            .interact(more, ui.id().with("more"), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let id = response.id.with("popup");
        if response.clicked() {
            ui.memory_mut(|m| m.toggle_popup(id));
        }
        icon_scaled(
            ui.painter(),
            more.center(),
            Icon::More,
            if response.hovered() || response.has_focus() {
                TEXT
            } else {
                SECONDARY
            },
            s,
        );
        egui::popup_above_or_below_widget(
            ui,
            id,
            &response,
            egui::AboveOrBelow::Above,
            egui::PopupCloseBehavior::CloseOnClick,
            |ui| {
                ui.set_min_width(155. * s);
                if enabled && self.can_undo() {
                    actions.undo = ui
                        .button(format!("Undo   {}", Cmd::Undo.active(ui.ctx()).label()))
                        .clicked();
                }
                if enabled && self.can_redo() {
                    actions.redo = ui
                        .button(format!("Redo   {}", Cmd::Redo.active(ui.ctx()).label()))
                        .clicked();
                }
                if enabled
                    && !self.original
                    && p.active_skin.is_some()
                    && (p.editor.is_some() || self.export_revision.is_some())
                {
                    actions.export = ui.button("Export .osk").clicked();
                }
                if ui.button("Source report").clicked() {
                    self.show_report = true;
                }
                if ui
                    .button(if self.alternate {
                        "Classic appearance"
                    } else {
                        "Studio appearance"
                    })
                    .clicked()
                {
                    self.alternate = !self.alternate;
                }
            },
        );
        response.on_hover_text("More actions");
        actions
    }
}
