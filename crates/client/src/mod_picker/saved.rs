//! Personal presets: saving, comparison with the draft and JSON files.
use super::*;
use std::path::PathBuf;

pub(super) struct Difference {
    label: String,
    draft: String,
    preset: String,
}

/// Compare what is played, so an unset value equals an explicit default.
pub(super) fn differences(draft: &PlayConfig, preset: &PlayConfig) -> Vec<Difference> {
    let mut found = Vec::new();
    let state = |on| if on { "On" } else { "Off" }.to_owned();
    for entry in entries() {
        let (left, right) = (draft.active(entry.code), preset.active(entry.code));
        if !left && !right {
            continue;
        }
        if left != right {
            found.push(Difference {
                label: format!("{} {}", entry.code, entry.name),
                draft: state(left),
                preset: state(right),
            });
        }
        for setting in entry.settings() {
            let read = |config: &PlayConfig, on: bool| {
                if on {
                    config.value(entry.code, setting.key)
                } else {
                    setting.default
                }
            };
            let (a, b) = (read(draft, left), read(preset, right));
            if (a - b).abs() > 1e-9 {
                let show = |value, on| {
                    if on {
                        parameters::display(entry.code, setting, value)
                    } else {
                        "Off".into()
                    }
                };
                found.push(Difference {
                    label: format!(
                        "{} · {}",
                        entry.code,
                        parameters::label(entry.code, setting)
                    ),
                    draft: show(a, left),
                    preset: show(b, right),
                });
            }
        }
    }
    if draft.seed != preset.seed {
        let show = |seed: Option<u64>| seed.map_or("None".into(), |seed| seed.to_string());
        found.push(Difference {
            label: "Seed".into(),
            draft: show(draft.seed),
            preset: show(preset.seed),
        });
    }
    found
}

/// Same limits as `Preset::validate`.
fn usable_name(name: &str) -> bool {
    !name.is_empty() && name.chars().count() <= 80 && !name.chars().any(char::is_control)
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
    let stem = if clean.is_empty() { "mods" } else { clean };
    format!("{stem}.json")
}

fn open_file() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Import mod presets")
        .add_filter("Mod presets", &["json"])
        .pick_file()
}

fn save_file(name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Export mod preset")
        .add_filter("Mod preset", &["json"])
        .set_file_name(file_name(name))
        .save_file()
}

fn submitted(ui: &Ui, field: &egui::Response) -> bool {
    field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
}

impl Picker {
    pub(super) fn presets(
        &mut self,
        ui: &mut Ui,
        draft: &mut PlayConfig,
        presets: &[Preset],
        s: f32,
    ) -> Option<Action> {
        let mut edit = None;
        let savable = !empty(draft) && draft.validate().is_ok();
        let width = ui.available_width();
        let field = controls::search(ui, &mut self.name, "Name for the current mods", width);
        let mut name = self.name.trim().to_owned();
        // Names are unique without regard to case. Replacing keeps the stored spelling.
        let known = presets
            .iter()
            .find(|preset| preset.name.to_lowercase() == name.to_lowercase());
        let exists = known.is_some();
        if let Some(preset) = known {
            name.clone_from(&preset.name);
        }
        ui.horizontal_wrapped(|ui| {
            let ready = savable && usable_name(&name);
            let label = if exists {
                "Replace preset"
            } else {
                "Save preset"
            };
            let clicked = ui
                .add_enabled_ui(ready, |ui| controls::button(ui, label, false))
                .inner
                .on_disabled_hover_text(
                    "Select at least one mod and enter a name of up to 80 characters.",
                )
                .clicked();
            // Enter never overwrites an existing preset.
            if ready && (clicked || !exists && submitted(ui, &field)) {
                edit = Some(Edit::Save(name.clone(), draft.clone()));
            }
            if controls::button(ui, "Import…", false).clicked()
                && let Some(path) = open_file()
            {
                edit = Some(Edit::Import(path));
            }
        });
        ScrollArea::vertical()
            .id_salt("mod-presets")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width() - 10.);
                if presets.is_empty() {
                    ui.label(RichText::new("No presets yet.").color(SECONDARY));
                }
                for (index, preset) in presets.iter().enumerate() {
                    ui.push_id(index, |ui| {
                        if let Some(next) = self.preset(ui, draft, index, preset, savable, s) {
                            edit = Some(next);
                        }
                    });
                }
            });
        edit.map(Action::Preset)
    }

    fn preset(
        &mut self,
        ui: &mut Ui,
        draft: &mut PlayConfig,
        index: usize,
        preset: &Preset,
        savable: bool,
        s: f32,
    ) -> Option<Edit> {
        let mut edit = None;
        let changes = differences(draft, &preset.config);
        let same = changes.is_empty();
        let valid = preset.config.validate();
        egui::Frame::NONE
            .fill(RAISED)
            .stroke(egui::Stroke::new(
                1.5_f32,
                if same { PINK } else { Color32::TRANSPARENT },
            ))
            .corner_radius(8.)
            .inner_margin(10)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                let title = if index < 10 {
                    format!("{}  {}", (index + 1) % 10, preset.name)
                } else {
                    preset.name.clone()
                };
                ui.label(RichText::new(title).size(15. * s).strong());
                ui.label(RichText::new(preset.config.label()).color(PINK));
                if !preset.description.is_empty() {
                    ui.label(RichText::new(&preset.description).color(SECONDARY));
                }
                if let Err(error) = &valid {
                    ui.colored_label(RED, error);
                }
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6., 6.);
                    self.row_actions(ui, draft, index, preset, savable, same, &mut edit);
                });
                if self.compare == Some(index) {
                    comparison(ui, &changes);
                }
            });
        edit
    }

    #[allow(clippy::too_many_arguments)]
    fn row_actions(
        &mut self,
        ui: &mut Ui,
        draft: &mut PlayConfig,
        index: usize,
        preset: &Preset,
        savable: bool,
        same: bool,
        edit: &mut Option<Edit>,
    ) {
        let mut done = false;
        match &mut self.pending {
            Pending::Rename(row, name) if *row == index => {
                let width = ui.available_width();
                let field = controls::search(ui, name, "Preset name", width);
                let ready = usable_name(name.trim());
                let save = ui
                    .add_enabled_ui(ready, |ui| controls::button(ui, "Save name", false))
                    .inner
                    .clicked();
                if ready && (save || submitted(ui, &field)) {
                    let name = name.trim();
                    if name != preset.name {
                        *edit = Some(Edit::Rename(index, name.to_owned()));
                    }
                    done = true;
                }
                done |= controls::button(ui, "Cancel", false).clicked();
            }
            Pending::Replace(row) if *row == index => {
                ui.label("Replace its mods with the current ones?");
                let replace = ui
                    .add_enabled_ui(savable, |ui| controls::button(ui, "Replace", false))
                    .inner
                    .clicked();
                if replace && savable {
                    *edit = Some(Edit::Save(preset.name.clone(), draft.clone()));
                    done = true;
                }
                done |= controls::button(ui, "Cancel", false).clicked();
            }
            Pending::Delete(row) if *row == index => {
                ui.label("Delete this preset?");
                if controls::button(ui, "Delete", false).clicked() {
                    *edit = Some(Edit::Delete(index));
                    done = true;
                }
                done |= controls::button(ui, "Keep", false).clicked();
            }
            _ => {
                let usable = !same && preset.config.validate().is_ok();
                let apply = ui
                    .add_enabled_ui(usable, |ui| {
                        controls::button(ui, if same { "Selected" } else { "Use" }, same)
                    })
                    .inner
                    .clicked();
                if apply && usable {
                    *draft = preset.config.clone();
                }
                let open = self.compare == Some(index);
                if controls::button(ui, "Compare", open).clicked() {
                    self.compare = (!open).then_some(index);
                }
                let update = ui
                    .add_enabled_ui(savable && !same, |ui| controls::button(ui, "Update", false))
                    .inner
                    .clicked();
                if update && savable && !same {
                    self.pending = Pending::Replace(index);
                }
                if controls::button(ui, "Rename", false).clicked() {
                    self.pending = Pending::Rename(index, preset.name.clone());
                }
                if controls::button(ui, "Export…", false).clicked()
                    && let Some(path) = save_file(&preset.name)
                {
                    *edit = Some(Edit::Export(index, path));
                }
                if controls::button(ui, "Delete", false).clicked() {
                    self.pending = Pending::Delete(index);
                }
            }
        }
        if done {
            self.pending = Pending::None;
        }
    }
}

fn comparison(ui: &mut Ui, changes: &[Difference]) {
    if changes.is_empty() {
        ui.label(RichText::new("Identical to the current mods.").color(SECONDARY));
        return;
    }
    for change in changes {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(&change.label).strong());
            ui.label(RichText::new(format!("Current: {}", change.draft)).color(SECONDARY));
            ui.label(RichText::new(format!("Preset: {}", change.preset)).color(CYAN));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comparison_uses_effective_values() {
        let mut draft = PlayConfig::standard(mods::DT | mods::HD);
        let mut preset = PlayConfig::standard(mods::DT | mods::HD);
        preset.set_value("DT", "speed_change", 1.5);
        assert_ne!(draft, preset);
        assert!(differences(&draft, &preset).is_empty());

        draft.set_value("DT", "speed_change", 1.3);
        preset.toggle("HD");
        let found = differences(&draft, &preset);
        assert_eq!(found.len(), 2);
        let speed = found.iter().find(|d| d.label == "DT · Speed").unwrap();
        assert_eq!(
            (speed.draft.as_str(), speed.preset.as_str()),
            ("1.30", "1.50")
        );
        let hidden = found.iter().find(|d| d.label == "HD Hidden").unwrap();
        assert_eq!(
            (hidden.draft.as_str(), hidden.preset.as_str()),
            ("On", "Off")
        );
    }

    #[test]
    fn exported_names_are_valid_files() {
        assert_eq!(file_name("Jumps: 1/2"), "Jumps_ 1_2.json");
        assert_eq!(file_name(" .. "), "mods.json");
    }
}
