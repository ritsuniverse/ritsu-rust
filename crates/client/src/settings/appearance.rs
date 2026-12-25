//! Appearance: workshops, the profile's skin library and the interface set.
//! Skin actions run at once. The options and the interface set edit the draft.
use super::form::{self, Card, Tone};
use super::{interface, overlay};
use crate::preferences::Local;
use crate::theme::TEXT;
use egui::{Id, Ui};
use ritsu_contracts::{Action, LocalAction, Settings, SkinChoice};
use std::path::{Path, PathBuf};

const ARGON: &str = "Argon (built-in)";

pub(super) struct Library<'a> {
    pub skins: &'a [SkinChoice],
    /// osu!stable folder whose skins are not listed yet.
    pub more: Option<&'a Path>,
    /// Loaded skin, empty for Argon. It may not be in the library yet.
    pub name: &'a str,
    pub manage: bool,
    pub map: bool,
    pub changed: bool,
    pub local: &'a Local,
}

#[derive(Default)]
pub(super) struct Page {
    rename: Option<String>,
    remove: bool,
    leave: bool,
    find: String,
    pinned: bool,
    /// Skin that the rename field and the removal question refer to.
    target: Option<PathBuf>,
}

impl Page {
    /// Close an open question or name field. False when there was none.
    pub fn cancel(&mut self) -> bool {
        let rename = self.rename.take().is_some();
        let remove = std::mem::take(&mut self.remove);
        let leave = std::mem::take(&mut self.leave);
        rename || remove || leave
    }

    /// Returns true when the interface editor should open.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        lib: &Library<'_>,
        draft: &mut Settings,
        editor: &mut interface::Editor,
        command: &mut Action,
    ) -> bool {
        let defaults = Settings::default();
        form::heading(ui, "Workshops", TEXT);
        let edit = self.workshops(ui, lib, command);
        form::heading(ui, "Skin", TEXT);
        form::group(ui, "Current skin");
        self.skin(ui, lib, command, draft.cycle_pinned_skins);
        lib.local.feedback(ui);
        form::group(ui, "Options");
        form::switch(
            ui,
            &mut draft.numbers,
            defaults.numbers,
            "Show hit circle numbers",
            "",
        );
        form::switch(
            ui,
            &mut draft.cycle_pinned_skins,
            defaults.cycle_pinned_skins,
            "Cycle through pinned skins only",
            "Skin cycling skips the skins you have not pinned.",
        );
        form::heading(ui, "Interface", TEXT);
        editor.choose(ui, &mut draft.interface);
        edit
    }

    fn workshops(&mut self, ui: &mut Ui, lib: &Library<'_>, command: &mut Action) -> bool {
        let ready = lib.manage && lib.map;
        let clicked = form::cards(
            ui,
            [
                Card {
                    title: "Skin Workshop",
                    text: if ready {
                        "Colours, cursor, sounds and the gameplay layout of your skin"
                    } else if lib.manage {
                        "Select a beatmap first to preview your skin"
                    } else {
                        "Available from the menu or Song Select"
                    },
                    columns: false,
                    enabled: ready,
                },
                Card {
                    title: "Interface Workshop",
                    text: "Arrange the components of Song Select",
                    columns: true,
                    enabled: true,
                },
            ],
        );
        if clicked == Some(0) {
            self.cancel();
            if lib.changed {
                self.leave = true;
            } else {
                *command = Action::Workshop;
            }
        }
        if self.leave && ready {
            ui.label("Opening Skin Workshop discards the settings you have not applied.");
            let choices = [
                ("Discard and open", Tone::Danger, None),
                ("Cancel", Tone::Plain, None),
            ];
            match form::buttons(ui, &choices) {
                Some(0) => *command = Action::Workshop,
                Some(_) => self.leave = false,
                None => {}
            }
        }
        clicked == Some(1)
    }

    fn skin(&mut self, ui: &mut Ui, lib: &Library<'_>, command: &mut Action, pinned_only: bool) {
        let active = lib.skins.iter().find(|s| s.active);
        if active.map(|s| &s.path) != self.target.as_ref() {
            self.target = active.map(|s| s.path.clone());
            self.rename = None;
            self.remove = false;
        }
        let name = match active {
            Some(skin) => skin.name.as_str(),
            None if lib.name.is_empty() => ARGON,
            None => lib.name,
        };
        if !lib.manage {
            form::value(ui, "Current skin", name);
            ui.colored_label(
                overlay::MUTED,
                "Change the active skin from the menu or Song Select.",
            );
            return;
        }
        let argon = active.is_none() && lib.name.is_empty();
        let row = form::dropdown(ui, "Current skin", name, |ui| {
            let cycle = matching(lib.skins, "", pinned_only);
            if !cycle.is_empty() {
                ui.horizontal(|ui| {
                    for (forward, label) in [(false, "Previous skin"), (true, "Next skin")] {
                        if ui.button(label).clicked() {
                            let n = cycle.len();
                            let index = cycle.iter().position(|s| s.active).map_or(
                                if forward { 0 } else { n - 1 },
                                |i| {
                                    if forward {
                                        (i + 1) % n
                                    } else {
                                        (i + n - 1) % n
                                    }
                                },
                            );
                            *command = Action::Skin(Some(cycle[index].path.clone()));
                            ui.memory_mut(|m| m.close_popup());
                        }
                    }
                });
            }
            self.list(ui, lib.skins, argon, command);
        });
        if !argon && form::revert(ui, row, "Current skin") {
            *command = Action::Skin(None);
        }
        if let Some(folder) = lib.more {
            if form::buttons(ui, &[("Add my osu!stable skins", Tone::Main, None)]).is_some() {
                *command = Action::Local(LocalAction::IndexSkins(folder.to_owned()));
            }
            ui.colored_label(
                overlay::MUTED,
                "Lists them here. The files stay where they are.",
            );
        }
        // Argon and skins outside the library have nothing to rename or remove.
        let Some(skin) = active else {
            return;
        };
        let pin = if skin.pinned { "Unpin" } else { "Pin" };
        let choices = [
            ("Rename", Tone::Main, None),
            ("Export", Tone::Main, None),
            (pin, Tone::Main, Some(skin.pinned)),
        ];
        match form::buttons(ui, &choices) {
            Some(0) => {
                self.cancel();
                self.rename = Some(skin.name.clone());
                ui.memory_mut(|m| m.request_focus(Id::new("settings-skin-name")));
            }
            Some(1) => {
                if let Some(path) = export_path(&skin.name) {
                    *command = Action::ExportSkin(path);
                }
            }
            Some(_) => *command = Action::PinSkin,
            None => {}
        }
        self.name_field(ui, skin, command);
        self.removal(ui, skin, command);
    }

    fn name_field(&mut self, ui: &mut Ui, skin: &SkinChoice, command: &mut Action) {
        let Some(name) = &mut self.rename else {
            return;
        };
        let response = ui.add(
            egui::TextEdit::singleline(name)
                .id(Id::new("settings-skin-name"))
                .hint_text("Skin name")
                .char_limit(80)
                .margin(egui::Margin::symmetric(10, 8))
                .desired_width(f32::INFINITY),
        );
        let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.colored_label(
            overlay::MUTED,
            "Changes the name shown in Ritsu. The skin's files stay as they are.",
        );
        let choices = [
            ("Save name", Tone::Main, None),
            ("Cancel", Tone::Plain, None),
        ];
        let clicked = form::buttons(ui, &choices);
        let value = name.trim();
        if (enter || clicked == Some(0)) && !value.is_empty() {
            if value != skin.name {
                *command = Action::RenameSkin(value.to_owned());
            }
            self.rename = None;
        } else if clicked == Some(1) {
            self.rename = None;
        }
    }

    fn removal(&mut self, ui: &mut Ui, skin: &SkinChoice, command: &mut Action) {
        if !self.remove {
            if form::buttons(ui, &[("Remove from library", Tone::Danger, None)]).is_some() {
                self.cancel();
                self.remove = true;
            }
            return;
        }
        ui.label(format!(
            "Remove “{}” from this profile's library? The original files are kept.",
            skin.name
        ));
        let choices = [
            ("Remove skin", Tone::Danger, None),
            ("Cancel", Tone::Plain, None),
        ];
        if let Some(choice) = form::buttons(ui, &choices) {
            self.remove = false;
            if choice == 0 {
                *command = Action::RemoveSkin;
            }
        }
    }

    fn list(&mut self, ui: &mut Ui, skins: &[SkinChoice], argon: bool, command: &mut Action) {
        ui.add(
            egui::TextEdit::singleline(&mut self.find)
                .hint_text("Search skins")
                .margin(egui::Margin::symmetric(8, 6))
                .desired_width(f32::INFINITY),
        );
        super::toggle(ui, &mut self.pinned, "Pinned only");
        let find = self.find.trim().to_lowercase();
        if !self.pinned
            && ARGON.to_lowercase().contains(&find)
            && form::option(ui, ARGON, "", argon, false)
            && !argon
        {
            *command = Action::Skin(None);
        }
        let found = matching(skins, &find, self.pinned);
        let u = overlay::unit(ui.ctx());
        egui::ScrollArea::vertical()
            .id_salt("skin-list")
            .max_height(230. * u)
            .auto_shrink([false, true])
            .show_rows(ui, form::OPTION * u, found.len(), |ui, range| {
                for skin in &found[range] {
                    ui.push_id(&skin.path, |ui| {
                        let from = if skin.lazer { "osu!lazer" } else { "" };
                        if form::option(ui, &skin.name, from, skin.active, skin.pinned)
                            && !skin.active
                        {
                            *command = Action::Skin(Some(skin.path.clone()));
                        }
                    });
                }
            });
        if found.is_empty() {
            let text = if self.pinned {
                "No matching pinned skin"
            } else {
                "No other matching skin"
            };
            ui.colored_label(overlay::MUTED, text);
        }
        ui.separator();
        let mut picked = None;
        if ui.button("Import .osk archive…").clicked() {
            picked = Some(
                rfd::FileDialog::new()
                    .set_title("Choose an osu! skin")
                    .add_filter("osu! skin", &["osk", "zip"])
                    .pick_file(),
            );
        }
        if ui.button("Import skin folder…").clicked() {
            picked = Some(
                rfd::FileDialog::new()
                    .set_title("Choose an extracted osu! skin folder")
                    .pick_folder(),
            );
        }
        if let Some(path) = picked {
            ui.memory_mut(|m| m.close_popup());
            if path.is_some() {
                *command = Action::Skin(path);
            }
        }
    }
}

/// Pinned skins first, otherwise in library order.
fn matching<'a>(skins: &'a [SkinChoice], find: &str, pinned: bool) -> Vec<&'a SkinChoice> {
    let mut found: Vec<_> = skins
        .iter()
        .filter(|s| (s.pinned || !pinned) && s.name.to_lowercase().contains(find))
        .collect();
    found.sort_by_key(|s| !s.pinned);
    found
}

fn export_path(name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Export skin")
        .add_filter("osu! skin", &["osk"])
        .set_file_name(file_name(name))
        .save_file()
        .map(with_osk)
}

fn file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let clean = clean.trim().trim_end_matches('.');
    format!("{}.osk", if clean.is_empty() { "skin" } else { clean })
}

fn with_osk(path: PathBuf) -> PathBuf {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("osk"))
    {
        return path;
    }
    // Names such as "skin 1.0" keep their last part.
    let mut path = path.into_os_string();
    path.push(".osk");
    path.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skin(name: &str, pinned: bool) -> SkinChoice {
        SkinChoice {
            path: name.into(),
            name: name.into(),
            active: false,
            pinned,
            lazer: false,
        }
    }

    #[test]
    fn pinned_skins_lead_and_filter_the_list() {
        let skins = [
            skin("Alpha", false),
            skin("Beta", true),
            skin("Bravo", false),
        ];
        let names = |find: &str, pinned| -> Vec<String> {
            matching(&skins, find, pinned)
                .iter()
                .map(|s| s.name.clone())
                .collect()
        };
        assert_eq!(names("", false), ["Beta", "Alpha", "Bravo"]);
        assert_eq!(names("b", false), ["Beta", "Bravo"]);
        assert_eq!(names("", true), ["Beta"]);
        assert!(names("alpha", true).is_empty());
    }

    #[test]
    fn exports_use_a_valid_osk_name() {
        assert_eq!(file_name("- a/b: (1.0)"), "- a_b_ (1.0).osk");
        assert_eq!(file_name(" ... "), "skin.osk");
        assert_eq!(with_osk("a 1.0".into()), PathBuf::from("a 1.0.osk"));
        assert_eq!(with_osk("a.OSK".into()), PathBuf::from("a.OSK"));
    }

    #[test]
    fn escape_closes_one_question_only_once() {
        let mut page = Page {
            remove: true,
            ..Default::default()
        };
        assert!(page.cancel());
        assert!(!page.cancel());
    }
}
