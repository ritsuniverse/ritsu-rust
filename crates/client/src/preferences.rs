use crate::{
    settings::{part, subpart},
    theme::*,
};
use egui::Ui;
use ritsu_contracts::{Action, LocalAction, Settings};

#[derive(Default)]
pub(super) struct Local {
    pub manage: bool,
    pub busy: bool,
    pub linked: bool,
    profiles: Vec<(String, String)>,
    active: String,
    name: String,
    message: String,
    confirm: bool,
}
impl crate::Client {
    pub fn set_profiles(&mut self, active: String, profiles: Vec<(String, String)>) {
        let local = &mut self.settings.local;
        local.profiles = profiles;
        local.active = active;
        local.name.clear();
    }
    pub fn settings_message(&mut self, value: String) {
        self.settings.local.message = value;
    }
    pub fn select_settings_category(&mut self, name: &str) -> bool {
        self.settings.select_category(name)
    }
}
impl Local {
    pub fn profile_name(&self) -> &str {
        self.profiles
            .iter()
            .find(|(id, _)| id == &self.active)
            .map_or("Local", |(_, n)| n)
    }
    pub fn feedback(&self, ui: &mut Ui) {
        if !self.message.is_empty() {
            ui.colored_label(CYAN, &self.message);
        }
    }
    pub fn library(&self, ui: &mut Ui, command: &mut Action) {
        ui.horizontal_wrapped(|ui| {
            if action(ui, "Open Ritsu folder", false).clicked() {
                *command = Action::Local(LocalAction::Open);
            }
            if ui
                .add_enabled(
                    self.manage && !self.linked,
                    egui::Button::new("Open extracted beatmaps"),
                )
                .clicked()
                && let Some(path) = rfd::FileDialog::new()
                    .set_title("Choose a folder with extracted .osu files")
                    .pick_folder()
            {
                *command = Action::Folder(path);
            }
        });
        if self.linked {
            ui.label("Linked to osu!lazer · read-only. Disconnect before opening another library.");
        }
    }
    pub fn show(&mut self, ui: &mut Ui, category: &str, s: &mut Settings, command: &mut Action) {
        match category {
            "General" => {
                part(ui, "Quick actions", |ui| {
                    if action(ui, "Export diagnostics", false).clicked() {
                        *command = Action::Local(LocalAction::Diagnostics);
                    }
                    ui.label("Local report with renderer preferences, library size and frame limit. No filenames or account data.");
                });
                part(ui, "Language", |ui| {
                    crate::settings::toggle_default(
                        ui,
                        &mut s.clock_24h,
                        Settings::default().clock_24h,
                        "Prefer 24-hour time display",
                    );
                });
            }
            "Menus" => {
                part(ui, "Cursor & menus", |ui| {
                    crate::settings::toggle_default(
                        ui,
                        &mut s.menu_parallax,
                        Settings::default().menu_parallax,
                        "Parallax",
                    );
                    crate::settings::toggle_default(
                        ui,
                        &mut s.hide_toolbar,
                        Settings::default().hide_toolbar,
                        "Auto-hide toolbar",
                    );
                });
                part(ui, "Main menu", |ui| {
                    crate::settings::toggle_default(
                        ui,
                        &mut s.menu_motion,
                        Settings::default().menu_motion,
                        "Background animation",
                    );
                    crate::settings::toggle_default(
                        ui,
                        &mut s.menu_tips,
                        Settings::default().menu_tips,
                        "Menu tips",
                    );
                });
                part(ui, "Song select", |ui| {
                    crate::settings::setting_label(
                        ui,
                        "Song select background blur",
                        &mut s.select_blur,
                        Settings::default().select_blur,
                    );
                    ui.add(egui::Slider::new(&mut s.select_blur, 0.0..=1.0).step_by(0.01));
                    crate::settings::setting_label(
                        ui,
                        "Random selection algorithm",
                        &mut s.random_sets,
                        Settings::default().random_sets,
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut s.random_sets, false, "By difficulty");
                        ui.selectable_value(&mut s.random_sets, true, "By beatmap set");
                    });
                });
            }
            "Local profiles" => {
                part(ui, "Profiles", |ui| {
                    subpart(ui, "CURRENT PROFILE");
                    ui.colored_label(PINK, self.profile_name());
                    ui.label("Each profile has its own scores, replays, settings and library link. Switching discards unapplied changes.");
                    ui.add_enabled_ui(self.manage && !self.busy, |ui| {
                        for (id, name) in &self.profiles {
                            if id != &self.active
                                && action(ui, &format!("Switch to {name}"), false).clicked()
                            {
                                *command = Action::Local(LocalAction::Switch(id.clone()));
                            }
                        }
                        subpart(ui, "NEW LOCAL PROFILE");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.name)
                                .hint_text("Profile name")
                                .char_limit(24)
                                .desired_width(200.),
                        );
                        if ui
                            .add_enabled(
                                !self.name.trim().is_empty(),
                                egui::Button::new("Create and switch"),
                            )
                            .clicked()
                        {
                            *command = Action::Local(LocalAction::Create(self.name.clone()));
                        }
                    });
                    if !self.manage || self.busy {
                        ui.label("Available from the menu when no recording, comparison or import is running.");
                    }
                });
                part(ui, "Replays", |ui| {
                    if ui
                        .add_enabled(
                            self.manage,
                            egui::Button::new("Import local v2 replays from a folder"),
                        )
                        .clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .set_title("Choose Ritsu v2 replays")
                            .pick_folder()
                    {
                        *command = Action::Local(LocalAction::ImportReplays(path));
                    }
                    ui.label(
                        "Existing recordings are kept. Only Ritsu v2 JSON files are imported.",
                    );
                    if action(ui, "Export top 50 by last score", false).clicked() {
                        *command = Action::Local(LocalAction::ExportTop);
                    }
                    if action(ui, "Export all replays", false).clicked() {
                        *command = Action::Local(LocalAction::ExportReplays);
                    }
                    ui.label("Creates a new export folder in this profile. Includes the latest saved Ritsu v2 replay per difficulty.");
                });
            }
            "Maintenance" => {
                part(ui, "Beatmaps", |ui| {
                    ui.add_enabled_ui(self.manage, |ui| {
                        if action(ui, "Recalculate difficulty ratings", false).clicked() {
                            *command = Action::Local(LocalAction::Ratings);
                        }
                    });
                });
                part(ui, "Danger zone", |ui| {
                    ui.add_enabled_ui(self.manage,|ui|{
                        if !self.confirm {
                            if ui.button("Reset ALL beatmap offsets…").clicked(){self.confirm=true;}
                        }else{
                            ui.colored_label(RED,"Reset every offset in this profile? Original files will be kept in a backup folder.");
                            ui.horizontal_wrapped(|ui|{
                                if ui.button("Cancel").clicked(){self.confirm=false;}
                                if ui.button("Back up and reset offsets").clicked(){
                                    self.confirm=false;
                                    *command=Action::Local(LocalAction::Offsets);
                                }
                            });
                        }
                    });
                });
            }
            _ => {}
        }
    }
}
