use super::*;
use ritsu_contracts::{mods, profiles::SwitchRule};

pub(super) fn hit_accuracy(book: &Book) -> Option<f64> {
    let (earned, possible) = book
        .plays
        .iter()
        .filter_map(|play| play.stats.as_ref())
        .fold((0., 0.), |(earned, possible), stats| {
            let n300 = f64::from(stats.n300);
            let n100 = f64::from(stats.n100);
            let n50 = f64::from(stats.n50);
            (
                earned + 300. * n300 + 100. * n100 + 50. * n50,
                possible + 300. * (n300 + n100 + n50 + f64::from(stats.misses)),
            )
        });
    (possible > 0.).then(|| earned * 100. / possible)
}

impl Local {
    pub(super) fn switch_rules(&self, ui: &mut Ui, s: &mut Settings) {
        subpart(ui, "AUTOMATIC PROFILE SWITCHING");
        crate::settings::toggle_default(
            ui,
            &mut s.automatic_profile,
            false,
            "Switch profiles on beatmap start if rules are true",
        );
        if !s.automatic_profile {
            return;
        }
        crate::settings::toggle_default(
            ui,
            &mut s.notify_profile,
            true,
            "Notify when switching profiles automatically",
        );
        ui.label("Manual standard starts only. The first matching rule switches to the target’s settings and library. Both profiles need the same difficulty. Switch back manually. Queues and speedruns keep their profile.");
        let other = self.profiles.iter().find(|(id, _)| id != &self.active);
        let mut remove = None;
        let mut up = None;
        for (i, rule) in s.profile_rules.iter_mut().enumerate() {
            ui.push_id(("switch-rule", i), |ui| {
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("Rule {}", i + 1));
                    let current = self.profiles.iter().find(|(id, _)| id == &rule.target);
                    egui::ComboBox::from_id_salt("target")
                        .selected_text(current.map_or("Unavailable", |(_, n)| n.as_str()))
                        .show_ui(ui, |ui| {
                            for (id, name) in &self.profiles {
                                if id != &self.active {
                                    ui.selectable_value(&mut rule.target, id.clone(), name);
                                }
                            }
                        });
                    if i > 0 && ui.button("Move up").clicked() {
                        up = Some(i);
                    }
                    if ui.button("Remove rule").clicked() {
                        remove = Some(i);
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for &(bit, code, label) in mods::ALL {
                        if ui
                            .selectable_label(mods::selected(rule.required, bit), code)
                            .on_hover_text(label)
                            .clicked()
                        {
                            rule.required = mods::toggle(rule.required, bit);
                        }
                    }
                });
                if rule.required == 0 {
                    ui.label("No mods only");
                } else {
                    ritsu_framework::ui::controls::checkbox(
                        ui,
                        &mut rule.exact,
                        "Require exactly these mods",
                    );
                }
            });
        }
        if let Some(i) = remove {
            s.profile_rules.remove(i);
        } else if let Some(i) = up {
            s.profile_rules.swap(i, i - 1);
        }
        if let Some((id, _)) = other {
            if ui
                .add_enabled(
                    s.profile_rules.len() < 32,
                    egui::Button::new("Add mod rule"),
                )
                .clicked()
            {
                s.profile_rules.push(SwitchRule {
                    target: id.clone(),
                    required: 0,
                    exact: true,
                });
            }
        } else {
            ui.label("Create another profile to add a rule.");
        }
    }
}

pub(super) fn presets(ui: &mut Ui, command: &mut Action) {
    let dialog = || rfd::FileDialog::new().add_filter("Mod presets", &["json"]);
    ui.horizontal_wrapped(|ui| {
        if ui.button("Import mod presets from JSON").clicked()
            && let Some(path) = dialog().pick_file()
        {
            *command = Action::Local(LocalAction::ImportPresets(path));
        }
        if ui.button("Export mod presets to JSON").clicked()
            && let Some(path) = dialog().set_file_name("ritsu-mod-presets.json").save_file()
        {
            *command = Action::Local(LocalAction::ExportPresets(path));
        }
    });
    if ui
        .button("Restore all recently deleted mod presets")
        .clicked()
    {
        *command = Action::Local(LocalAction::RestorePresets);
    }
    ui.label("Standard presets in this profile. Import and restore keep existing names. Export needs a new filename.");
}

#[test]
fn hit_accuracy_weights_objects_and_includes_misses() {
    use ritsu_contracts::{Stats, profiles::Play};
    let mut book = Book::default();
    assert_eq!(hit_accuracy(&book), None);
    for (n300, misses) in [(3, 0), (0, 1)] {
        book.plays.push(Play {
            stats: Some(Stats {
                n300,
                misses,
                ..Default::default()
            }),
            ..Default::default()
        });
    }
    assert_eq!(hit_accuracy(&book), Some(75.));
}
