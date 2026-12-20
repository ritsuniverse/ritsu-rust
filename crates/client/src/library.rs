use crate::{action_button, theme::*};
use egui::{Context, RichText, Ui};
use ritsu_contracts::{Action, MapInfo, View};
use std::path::PathBuf;

/// Search results are indexed by library revision (including same-length replacements).
/// Lowercase metadata is built once per library and queried only when the filter changes.
#[derive(Default)]
pub(super) struct SearchIndex {
    revision: Option<u64>,
    query: String,
    metadata: Vec<String>,
    pub matches: Vec<usize>,
}

impl SearchIndex {
    pub fn update(&mut self, maps: &[MapInfo], revision: u64, query: &str) -> bool {
        let rebuild = self.revision != Some(revision) || self.metadata.len() != maps.len();
        if rebuild {
            self.metadata = maps
                .iter()
                .map(|map| {
                    // NUL separators retain the prior per-field substring behavior.
                    format!(
                        "{}\0{}\0{}\0{}",
                        map.title, map.artist, map.version, map.creator
                    )
                    .to_lowercase()
                })
                .collect();
            self.revision = Some(revision);
        }

        let query = query.to_lowercase();
        if rebuild || query != self.query {
            self.query = query;
            self.matches.clear();
            self.matches.extend(
                self.metadata
                    .iter()
                    .enumerate()
                    .filter(|(_, key)| self.query.is_empty() || key.contains(&self.query))
                    .map(|(index, _)| index),
            );
            return true;
        }
        false
    }

    pub fn position(&self, index: usize) -> Option<usize> {
        self.matches.binary_search(&index).ok()
    }
}

#[derive(Default)]
pub(super) struct DataSourceDialog {
    pub open: bool,
    choice: Option<PathBuf>,
}

impl DataSourceDialog {
    pub fn open(&mut self) {
        self.choice = None;
        self.open = true;
    }

    pub fn show(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) {
        if !self.open {
            return;
        }

        let response = egui::Modal::new(egui::Id::new("data_source"))
            .frame(egui::Frame::popup(&ctx.style()).fill(SURFACE).inner_margin(22))
            .show(ctx, |ui| {
                let width = (ctx.screen_rect().width() - 72.0).clamp(200.0, 480.0);
                ui.set_width(width);
                ui.label(RichText::new("Beatmap library").strong().size(25.0));
                ui.add_space(5.0);

                if let Some(path) = view.lazer_linked {
                    ui.label(RichText::new("osu!lazer linked").strong().color(LIME));
                    path_label(ui, path);
                } else {
                    ui.label(RichText::new("Local beatmaps").strong());
                }
                ui.label("Use beatmaps directly from an existing osu!lazer data folder. The shared music and maps are read-only in Ritsu. Scores and replays are stored separately in Ritsu.");
                ui.label(RichText::new("Disconnecting returns to your local extracted library without removing files.").color(SECONDARY));
                ui.add_space(8.0);

                if view.lazer_busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Reading osu!lazer library…");
                    });
                } else {
                    self.source_actions(ui, view, action);
                }
                if let Some(error) = view.error {
                    ui.colored_label(RED, error);
                }
                if ui.button("Close").clicked() {
                    self.open = false;
                }
            });
        if response.should_close() {
            self.open = false;
        }
        if !self.open {
            self.choice = None;
        }
    }
    fn source_actions(&mut self, ui: &mut Ui, view: &View<'_>, action: &mut Action) {
        if view.lazer_linked.is_some() {
            ui.horizontal_wrapped(|ui| {
                if action_button(ui, "Refresh library", false) {
                    *action = Action::RefreshLazer;
                    self.open = false;
                }
                if action_button(ui, "Disconnect", false) {
                    *action = Action::UnlinkLazer;
                    self.open = false;
                }
            });
            ui.add_space(8.0);
        }

        ui.separator();
        ui.label(RichText::new("Detected folders").size(17.0).strong());

        if view.lazer_detected.is_empty() {
            ui.colored_label(SECONDARY, "No osu!lazer folder detected automatically.");
        } else {
            egui::ScrollArea::vertical()
                .max_height(140.0)
                .id_salt("detected_lazer")
                .show(ui, |ui| {
                    for path in view.lazer_detected {
                        let linked = view.lazer_linked == Some(path.as_path());
                        let selected = self.choice.as_ref() == Some(path);
                        let label = path.display().to_string();
                        let compact = compact_path(&label);
                        let text = if linked {
                            format!("{compact} · Linked")
                        } else {
                            compact
                        };
                        if ui
                            .add_enabled_ui(!linked, |ui| ui.selectable_label(selected, text))
                            .inner
                            .on_hover_text(label)
                            .clicked()
                        {
                            self.choice = Some(path.clone());
                        }
                    }
                });
        }

        if action_button(ui, "Choose folder…", false) {
            let dialog = rfd::FileDialog::new()
                .set_title("Select the osu!lazer folder containing client.realm");
            if let Some(path) = dialog.pick_folder() {
                self.choice = Some(path);
            }
        }

        if let Some(path) = self.choice.as_ref() {
            ui.add_space(5.0);
            ui.label(RichText::new("Selected folder").color(SECONDARY));
            path_label(ui, path);
            ui.add_space(10.0);
            if action_button(ui, "Link read-only", true) {
                *action = Action::LinkLazer(path.clone());
                self.open = false;
            }
        }
    }
}

fn compact_path(path: &str) -> String {
    let chars: Vec<_> = path.chars().collect();
    if chars.len() <= 43 {
        return path.to_owned();
    }
    let head: String = chars[..16].iter().collect();
    let tail: String = chars[chars.len() - 26..].iter().collect();
    format!("{head}…{tail}")
}

fn path_label(ui: &mut Ui, path: &std::path::Path) {
    ui.add(
        egui::Label::new(
            RichText::new(path.display().to_string())
                .color(SECONDARY)
                .size(12.0),
        )
        .wrap(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    fn map(title: &str, artist: &str) -> MapInfo {
        MapInfo {
            title: title.into(),
            artist: artist.into(),
            version: "Hard".into(),
            creator: "Mapper".into(),
            duration_ms: 1000.0,
            count: 20,
            best: 0,
        }
    }

    #[test]
    fn search_index_refreshes_on_identical_length_revision_and_filter() {
        let mut index = SearchIndex::default();
        let initial = [map("Alpha", "Example"), map("Beta", "MUSIC")];
        assert!(index.update(&initial, 1, "music"));
        assert_eq!(index.matches, [1]);
        assert!(!index.update(&initial, 1, "MUSIC"));
        assert_eq!(index.position(1), Some(0));
        let replacement = [map("New", "Music"), map("Other", "Example")];
        assert!(index.update(&replacement, 2, "MUSIC"));
        assert_eq!(index.matches, [0]);
        assert!(index.update(&replacement, 2, "Hard"));
        assert_eq!(index.matches, [0, 1]);
        assert!(index.update(&replacement, 2, "no matches"));
        assert!(index.matches.is_empty());
    }
}
