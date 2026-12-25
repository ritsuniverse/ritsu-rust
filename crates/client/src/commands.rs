//! Song Select menu preferences, adapted from RitsuMenuOrdering (MIT).
use super::*;
use std::collections::{BTreeMap, BTreeSet};

impl Client {
    pub fn mode_preset_file(export: bool) -> Option<std::path::PathBuf> {
        let dialog = rfd::FileDialog::new().add_filter("Ritsu mode presets", &["json"]);
        if export {
            dialog.set_file_name("ritsu-mode-presets.json").save_file()
        } else {
            dialog.pick_file()
        }
    }
    pub fn mode_replay_folder() -> Option<std::path::PathBuf> {
        rfd::FileDialog::new()
            .set_title("Choose a Ritsu profile folder with native replays")
            .pick_folder()
    }

    pub fn session_mode_label(
        ruleset: ritsu_contracts::profiles::Ruleset,
        mods: u32,
        options: &'static [(u32, &'static str)],
    ) -> String {
        let mode = mode_select::ModeSelect {
            ruleset,
            mods,
            rate: 1.,
            options,
        };
        let label = if mods == 0 {
            "No mods".into()
        } else {
            mode.label()
        };
        format!("{} · {label}", mode.name())
    }

    pub fn session_mode_filters(&self) -> (Option<bool>, Option<u8>) {
        let mut filter = self.search_index.mode_filter;
        filter.sync(&self.mode);
        (filter.converted, filter.keys)
    }

    pub fn prepare_mode_filters(
        ruleset: ritsu_contracts::profiles::Ruleset,
        mods: u32,
        converted: Option<bool>,
        keys: Option<u8>,
    ) -> Result<impl FnOnce(&mut Self), String> {
        use ritsu_contracts::profiles::Ruleset;
        let mut filter = mode_select::ModeFilter::default();
        filter.sync(&mode_select::ModeSelect {
            ruleset,
            mods,
            rate: 1.,
            options: &[],
        });
        if (converted.is_some() && (ruleset == Ruleset::Osu || filter.conversions_only))
            || keys.is_some_and(|k| ruleset != Ruleset::Mania || !(1..=18).contains(&k))
        {
            return Err("Invalid difficulty filters for this mode.".into());
        }
        filter.converted = converted;
        filter.keys = keys;
        Ok(move |client: &mut Self| client.search_index.mode_filter = filter)
    }

    pub fn commands_available(&self, ctx: &Context) -> bool {
        !self.settings_open()
            && !self.catalogue_open()
            && !self.collections_open()
            && !self.ranked_open()
            && !self.queue.open
            && self.scores.open.is_none()
            && !self.song.modal()
            && !self.data_source.open
            && !self.menu.confirming_exit()
            && !topbar::is_open(ctx)
    }
    pub fn command_book(&self) -> &ritsu_contracts::profiles::Book {
        &self.settings.local.book
    }

    pub fn command_import(&self) -> Option<Action> {
        rfd::FileDialog::new()
            .set_title("Import Ritsu v2/v3 JSON replays into the current profile")
            .pick_folder()
            .map(|path| Action::Local(ritsu_contracts::LocalAction::ImportReplays(path)))
    }
}

#[derive(Default, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
enum Mode {
    #[default]
    Manual,
    Alphabetical,
    MostUsed,
}

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct MenuOrder {
    mode: Mode,
    pinned: BTreeSet<String>,
    uses: BTreeMap<String, u64>,
    manual: Vec<String>,
}

impl MenuOrder {
    /// The entries as the player ordered them.
    pub(crate) fn arrange<T: Copy + serde::Serialize>(&self, options: &mut Vec<(T, String)>) {
        let mut rows: Vec<_> = options
            .iter()
            .enumerate()
            .map(|(i, (v, name))| {
                let key = serde_json::to_string(v).unwrap_or_default();
                (key, name.as_str(), i)
            })
            .collect();
        self.sorted(&mut rows);
        let order: Vec<_> = rows.into_iter().map(|row| row.2).collect();
        *options = order.into_iter().map(|i| options[i].clone()).collect();
    }
    pub(crate) fn used<T: serde::Serialize>(&mut self, value: &T) {
        let key = serde_json::to_string(value).unwrap_or_default();
        let count = self.uses.entry(key).or_default();
        *count = count.saturating_add(1);
    }
    fn sorted(&self, rows: &mut [(String, &str, usize)]) {
        let ranks: BTreeMap<_, _> = self
            .manual
            .iter()
            .enumerate()
            .map(|(i, k)| (k, i))
            .collect();
        rows.sort_by(|(a, label, _), (b, other, _)| {
            self.pinned
                .contains(b)
                .cmp(&self.pinned.contains(a))
                .then_with(|| match self.mode {
                    Mode::Manual => ranks
                        .get(a)
                        .copied()
                        .unwrap_or(usize::MAX)
                        .cmp(&ranks.get(b).copied().unwrap_or(usize::MAX)),
                    Mode::Alphabetical => label.to_lowercase().cmp(&other.to_lowercase()),
                    Mode::MostUsed => self.uses.get(b).cmp(&self.uses.get(a)),
                })
        });
    }
    pub(crate) fn show<T: Copy + PartialEq + serde::Serialize>(
        &mut self,
        ui: &mut Ui,
        value: &mut T,
        options: &[(T, &str)],
    ) -> bool {
        let mut changed = false;
        ui.spacing_mut().button_padding = vec2(4., 3.);
        ui.horizontal_wrapped(|ui| {
            for (mode, label) in [
                (Mode::Manual, "Manual"),
                (Mode::Alphabetical, "A–Z"),
                (Mode::MostUsed, "Most used"),
            ] {
                changed |= ui.selectable_value(&mut self.mode, mode, label).changed();
            }
        });
        let mut rows: Vec<_> = options
            .iter()
            .enumerate()
            .map(|(i, (v, name))| (serde_json::to_string(v).unwrap_or_default(), *name, i))
            .collect();
        self.sorted(&mut rows);
        egui::ScrollArea::vertical()
            .max_height(280.)
            .show(ui, |ui| {
                for (n, (key, name, i)) in rows.iter().enumerate() {
                    ui.push_id(key, |ui| {
                        ui.horizontal(|ui| {
                            let pinned = self.pinned.contains(key);
                            if ui
                                .selectable_label(pinned, if pinned { "★" } else { "☆" })
                                .on_hover_text(if pinned { "Unpin" } else { "Pin" })
                                .clicked()
                            {
                                if pinned {
                                    self.pinned.remove(key);
                                } else {
                                    self.pinned.insert(key.clone());
                                }
                                changed = true;
                            }
                            if self.mode == Mode::Manual {
                                for (m, arrow) in [(n.wrapping_sub(1), "⬆"), (n + 1, "⬇")] {
                                    let enabled = rows
                                        .get(m)
                                        .is_some_and(|row| self.pinned.contains(&row.0) == pinned);
                                    if ui
                                        .add_enabled(enabled, egui::Button::new(arrow).small())
                                        .clicked()
                                    {
                                        self.manual =
                                            rows.iter().map(|row| row.0.clone()).collect();
                                        self.manual.swap(n, m);
                                        changed = true;
                                    }
                                }
                            }
                            if ui.selectable_value(value, options[*i].0, *name).clicked() {
                                let count = self.uses.entry(key.clone()).or_default();
                                *count = count.saturating_add(1);
                                changed = true;
                                ui.memory_mut(|m| m.close_popup());
                            }
                        })
                    });
                }
            });
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pins_override_manual_alpha_and_frequency() {
        let mut menu = MenuOrder::default();
        menu.pinned.insert("b".into());
        menu.manual = vec!["c".into(), "a".into()];
        menu.uses.insert("c".into(), 3);
        let mut rows = [
            ("a".into(), "A", 0),
            ("b".into(), "B", 1),
            ("c".into(), "C", 2),
        ];
        for (mode, order) in [
            (Mode::Manual, [1, 2, 0]),
            (Mode::Alphabetical, [1, 0, 2]),
            (Mode::MostUsed, [1, 2, 0]),
        ] {
            menu.mode = mode;
            menu.sorted(&mut rows);
            assert_eq!(rows.each_ref().map(|r| r.2), order);
        }
    }
}
