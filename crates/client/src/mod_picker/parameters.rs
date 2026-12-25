//! Settings of the selected mods, including the seed shared by the random mods.
use super::*;
use egui::{DragValue, Slider};
use std::hash::{BuildHasher, Hasher};

const SEED_MAX: u64 = 2_147_483_647;

fn toggles(setting: &Setting) -> bool {
    setting.min == 0. && setting.max == 1. && setting.step == 1.
}

/// Difficulty Adjust uses -1 to keep the value of the beatmap.
fn keeps_map(code: &str, setting: &Setting) -> bool {
    code == "DA" && setting.min == -1.
}

/// Circle Generation hides these until the option they refine is chosen, as in C#.
fn applies(draft: &PlayConfig, code: &str, setting: &Setting) -> bool {
    match (code, setting.key) {
        ("CG", "BreakInterval") => draft.value(code, "Break") != 0.,
        ("CG", "Offset" | "Count") => draft.value(code, "FullMap") == 0.,
        _ => true,
    }
}

fn choices(code: &str, setting: &Setting) -> Option<&'static [&'static str]> {
    let key = setting.key.to_ascii_lowercase();
    let names: &'static [&'static str] = match code {
        "MR" if key.contains("reflection") => &["Horizontal", "Vertical", "Both"],
        "NL" if key.contains("target") => &["All", "Short", "Long", "Repeats"],
        "NL" if key.contains("conversion") => &["Streams", "Head only", "Head and tail"],
        _ => return None,
    };
    (setting.min == 0. && setting.max as usize + 1 == names.len()).then_some(names)
}

/// The contract labels list the numbers, which the named buttons already explain.
pub(super) fn label(code: &str, setting: &Setting) -> &'static str {
    match setting.key {
        "Target" if choices(code, setting).is_some() => "Sliders to convert",
        "Conversion" if choices(code, setting).is_some() => "Replace with",
        key if choices(code, setting).is_some() => key,
        _ => setting.label,
    }
}

fn decimals(setting: &Setting) -> usize {
    (0..6)
        .find(|&count| {
            let scale = 10_f64.powi(count);
            [setting.step, setting.min]
                .iter()
                .all(|value| (value * scale - (value * scale).round()).abs() < 1e-6)
        })
        .unwrap_or(6) as usize
}

pub(super) fn display(code: &str, setting: &Setting, value: f64) -> String {
    if keeps_map(code, setting) && value < 0. {
        return "Beatmap value".into();
    }
    if let Some(name) = choices(code, setting).and_then(|names| names.get(value as usize)) {
        return (*name).into();
    }
    if toggles(setting) {
        return if value == 0. { "Off" } else { "On" }.into();
    }
    format!("{value:.*}", decimals(setting))
}

/// Snap to the setting's step. Defaults are not stored, so equal choices compare equal.
pub(super) fn store(draft: &mut PlayConfig, code: &str, setting: &Setting, value: f64) {
    let mut value = value.clamp(setting.min, setting.max);
    if setting.step > 0. && value != setting.max {
        value = setting.min + ((value - setting.min) / setting.step).round() * setting.step;
    }
    let scale = 10_f64.powi(decimals(setting) as i32);
    let value = ((value * scale).round() / scale).clamp(setting.min, setting.max);
    if (value - setting.default).abs() > 1e-9 {
        draft.set_value(code, setting.key, value);
        return;
    }
    if let Some(values) = draft.parameters.get_mut(code) {
        values.remove(setting.key);
        // For the other mods, the empty entry is what keeps them active.
        if values.is_empty() && is_bit(code) {
            draft.parameters.remove(code);
        }
    }
}

fn random_seed() -> u64 {
    // Each RandomState has its own keys, so no extra dependency is needed.
    std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish()
        & SEED_MAX
}

pub(super) fn show(ui: &mut Ui, draft: &mut PlayConfig, s: f32) {
    let active: Vec<_> = entries()
        .into_iter()
        .filter(|entry| entry.customisable() && draft.active(entry.code))
        .collect();
    ScrollArea::vertical()
        .id_salt("mod-settings")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 10.);
            if active.is_empty() {
                ui.label(
                    RichText::new("Select a mod with settings to customise it here.")
                        .color(SECONDARY),
                );
            }
            for entry in active {
                ui.push_id(entry.code, |ui| section(ui, draft, entry, s));
                ui.add_space(8. * s);
            }
        });
}

fn section(ui: &mut Ui, draft: &mut PlayConfig, entry: Entry, s: f32) {
    let settings = entry.settings();
    ui.horizontal_wrapped(|ui| {
        let (_, tint) = GROUPS[group(entry.code)];
        ui.label(
            RichText::new(format!("{}  {}", entry.code, entry.name))
                .size(16. * s)
                .strong()
                .color(tint),
        );
        let changed = settings
            .iter()
            .any(|setting| draft.value(entry.code, setting.key) != setting.default);
        if changed && controls::button(ui, "Reset all", false).clicked() {
            for setting in settings {
                store(draft, entry.code, setting, setting.default);
            }
        }
    });
    if advanced::seeded(entry.code) && draft.uses_seed() {
        seed(ui, draft);
    }
    for setting in settings {
        if applies(draft, entry.code, setting) {
            ui.push_id(setting.key, |ui| row(ui, draft, entry.code, setting, s));
        }
    }
}

fn seed(ui: &mut Ui, draft: &mut PlayConfig) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Seed");
        let mut value = draft.seed.unwrap_or_default();
        let field = ui
            .add(DragValue::new(&mut value).range(0..=SEED_MAX).speed(1.))
            .on_hover_text("The same seed and settings give the same layout.");
        if field.changed() {
            draft.seed = Some(value.min(SEED_MAX));
        }
        if controls::button(ui, "Randomize", false).clicked() {
            draft.seed = Some(random_seed());
        }
    });
}

fn row(ui: &mut Ui, draft: &mut PlayConfig, code: &str, setting: &Setting, s: f32) {
    let value = draft.value(code, setting.key);
    let mut next = None;
    ui.horizontal_wrapped(|ui| {
        if toggles(setting) {
            let mut on = value != 0.;
            if ritsu_framework::ui::controls::checkbox(ui, &mut on, setting.label).changed() {
                next = Some(f64::from(u8::from(on)));
            }
        } else if keeps_map(code, setting) {
            let mut custom = value >= 0.;
            if ritsu_framework::ui::controls::checkbox(ui, &mut custom, setting.label)
                .on_hover_text("Leave unchecked to keep the beatmap value.")
                .changed()
            {
                next = Some(if custom { 5_f64.min(setting.max) } else { -1. });
            }
            if value < 0. {
                ui.label(RichText::new("Beatmap value").color(SECONDARY));
            }
        } else {
            ui.label(label(code, setting));
        }
        if value != setting.default && controls::button(ui, "Reset", false).clicked() {
            next = Some(setting.default);
        }
    });
    if let Some(names) = choices(code, setting) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6., 6.);
            for (index, name) in names.iter().enumerate() {
                if controls::button(ui, name, value == index as f64).clicked() {
                    next = Some(index as f64);
                }
            }
        });
    } else if !toggles(setting) && (value >= 0. || !keeps_map(code, setting)) {
        let min = if keeps_map(code, setting) {
            0.
        } else {
            setting.min
        };
        // Leave room for the number field next to the track.
        ui.spacing_mut().slider_width = (ui.available_width() - 90. * s).max(80.);
        let mut edited = value;
        let slider = Slider::new(&mut edited, min..=setting.max)
            .step_by(setting.step)
            .max_decimals(decimals(setting));
        if ui.add(slider).changed() {
            next = Some(edited);
        }
    }
    if let Some(next) = next {
        store(draft, code, setting, next);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_values_follow_the_step_and_defaults_are_dropped() {
        let speed = &advanced::spec("DT").unwrap().settings[0];
        let mut draft = PlayConfig::standard(mods::DT);
        store(&mut draft, "DT", speed, 1.2999999);
        assert_eq!(draft.parameters["DT"][speed.key], "1.3");
        assert_eq!(display("DT", speed, 1.3), "1.30");
        store(&mut draft, "DT", speed, 9.);
        assert_eq!(draft.value("DT", speed.key), speed.max);
        store(&mut draft, "DT", speed, speed.default);
        assert_eq!(draft, PlayConfig::standard(mods::DT));

        let mut slow = PlayConfig::standard(0);
        slow.toggle("DC");
        let rate = &advanced::spec("DC").unwrap().settings[0];
        store(&mut slow, "DC", rate, 0.8);
        store(&mut slow, "DC", rate, rate.default);
        assert!(slow.active("DC"));
    }

    #[test]
    fn circle_generation_only_shows_settings_in_use() {
        let mut draft = PlayConfig::standard(0);
        draft.toggle("CG");
        let settings = advanced::spec("CG").unwrap().settings;
        let find = |key: &str| settings.iter().find(|setting| setting.key == key).unwrap();
        for key in ["BreakInterval", "Offset", "Count"] {
            assert!(!applies(&draft, "CG", find(key)));
        }
        store(&mut draft, "CG", find("Break"), 1.);
        store(&mut draft, "CG", find("FullMap"), 0.);
        for key in ["BreakInterval", "Offset", "Count"] {
            assert!(applies(&draft, "CG", find(key)));
        }
    }

    #[test]
    fn both_random_mods_use_the_shared_seed() {
        for code in ["RD", "RDV2"] {
            let mut draft = PlayConfig::standard(0);
            draft.toggle(code);
            assert!(advanced::seeded(code) && draft.uses_seed());
            draft.seed = Some(random_seed());
            draft.validate().unwrap();
        }
    }

    #[test]
    fn named_values_and_seeds_stay_in_range() {
        let setting = Setting {
            key: "reflection",
            label: "Reflection",
            min: 0.,
            max: 2.,
            step: 1.,
            default: 0.,
        };
        assert_eq!(display("MR", &setting, 2.), "Both");
        assert!((0..100).all(|_| random_seed() <= SEED_MAX));
    }
}
