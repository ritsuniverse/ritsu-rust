use crate::{action_button, theme::*};
use egui::{Context, RichText, Ui};
#[cfg(test)]
use ritsu_contracts::MapInfo;
use ritsu_contracts::{Action, View};
use std::path::PathBuf;

mod header;
pub(crate) use header::panel::Choices;
pub(crate) mod rule;
mod saved;
pub use header::saved_ui::Saved as SavedSearches;

pub(crate) fn pick_osz() -> Option<Action> {
    rfd::FileDialog::new()
        .set_title(ritsu_lang::tr("source.import"))
        .add_filter(ritsu_lang::tr("source.archive"), &["osz"])
        .pick_file()
        .map(Action::ImportOsz)
}
mod search;
pub(crate) use search::pp_group_name;
impl crate::Client {
    pub(crate) fn reverse_sort(&mut self) -> &mut bool {
        &mut self.search_index.filters.reverse
    }
    pub fn set_difficulty_grouping(&mut self, enabled: bool) {
        self.search_index.filters.group = if enabled {
            search::Group::Difficulty
        } else {
            search::Group::None
        };
        self.search_index.filters.sort = if enabled {
            search::Sort::LastPlayed
        } else {
            search::Sort::Title
        };
    }
}
pub(super) use search::SearchIndex;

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
            .frame(
                egui::Frame::popup(&ctx.style())
                    .fill(SURFACE)
                    .inner_margin(22),
            )
            .show(ctx, |ui| {
                let width = (ctx.screen_rect().width() - 72.0).clamp(200.0, 480.0);
                ui.set_width(width);
                ui.label(
                    RichText::new(ritsu_lang::tr("source.title"))
                        .strong()
                        .size(25.0),
                );
                ui.add_space(5.0);

                if let Some(path) = view.lazer_linked {
                    let label = view
                        .maps
                        .iter()
                        .find_map(|m| m.catalogue.linked_library.as_deref())
                        .unwrap_or(ritsu_lang::tr("source.linked"));
                    ui.label(RichText::new(label).strong().color(LIME));
                    path_label(ui, path);
                } else {
                    ui.label(RichText::new(ritsu_lang::tr("source.own")).strong());
                }
                ui.label(ritsu_lang::tr("source.about"));
                ui.label(RichText::new(ritsu_lang::tr("source.leave")).color(SECONDARY));
                ui.add_space(8.0);

                if view.lazer_busy {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(ritsu_lang::tr("source.reading"));
                    });
                } else {
                    self.source_actions(ui, view, action);
                }
                if let Some(error) = view.error {
                    ui.colored_label(RED, error);
                }
                if ui.button(ritsu_lang::tr("prof.close")).clicked() {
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
    pub(crate) fn source_actions(&mut self, ui: &mut Ui, view: &View<'_>, action: &mut Action) {
        if view.lazer_linked.is_some() {
            ui.horizontal_wrapped(|ui| {
                if action_button(ui, ritsu_lang::tr("source.refresh"), false) {
                    *action = Action::RefreshLazer;
                    self.open = false;
                }
                if action_button(ui, ritsu_lang::tr("source.unlink"), false) {
                    *action = Action::UnlinkLazer;
                    self.open = false;
                }
            });
            ui.add_space(8.0);
        }

        ui.separator();
        ui.label(
            RichText::new(ritsu_lang::tr("source.found"))
                .size(17.0)
                .strong(),
        );

        if view.lazer_detected.is_empty() {
            ui.colored_label(SECONDARY, ritsu_lang::tr("source.none"));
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
                            ritsu_lang::fill("source.in_use", &[("path", &compact)])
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

        if action_button(ui, ritsu_lang::tr("source.choose"), false) {
            let dialog = rfd::FileDialog::new().set_title(ritsu_lang::tr("source.pick"));
            if let Some(path) = dialog.pick_folder() {
                self.choice = Some(path);
            }
        }

        if let Some(path) = self.choice.as_ref() {
            ui.add_space(5.0);
            ui.label(RichText::new(ritsu_lang::tr("source.chosen")).color(SECONDARY));
            path_label(ui, path);
            ui.add_space(10.0);
            if action_button(ui, ritsu_lang::tr("source.link"), true) {
                *action = Action::LinkLazer(path.clone());
                self.open = false;
            }
        }
    }
}

pub(crate) fn compact_path(path: &str) -> String {
    let chars: Vec<_> = path.chars().collect();
    if chars.len() <= 43 {
        return path.to_owned();
    }
    let head: String = chars[..16].iter().collect();
    let tail: String = chars[chars.len() - 26..].iter().collect();
    format!("{head}…{tail}")
}

pub(crate) fn path_label(ui: &mut Ui, path: &std::path::Path) {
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
            catalogue: Default::default(),
            source: String::new(),
            title: title.into(),
            artist: artist.into(),
            version: "Hard".into(),
            creator: "Mapper".into(),
            duration_ms: 1000.0,
            count: 20,
            best: 0,
            difficulty: None,
            favorite: false,
        }
    }

    #[test]
    fn indexed_search_preserves_tags_filters_local_tail_and_order() {
        struct Prefix;
        impl crate::CatalogueSearch for Prefix {
            fn rows(&self) -> usize {
                2
            }
            fn candidates(&self, term: &str) -> Option<Vec<usize>> {
                match term {
                    "night" => Some(vec![0]),
                    "mapper" => Some(vec![0, 1]),
                    _ => None,
                }
            }
        }
        let mut maps = [
            map("Night", "Ritsu"),
            map("Another", "Artist"),
            map("Night local", "Artist"),
        ];
        maps[1].catalogue.tags = "midnight".into();
        let mut indexed = crate::Client::default();
        indexed.set_catalogue_index(Some(std::sync::Arc::new(Prefix)));
        let mut reference = crate::Client::default();
        for q in [
            "night",
            "title=night",
            "night mapper",
            "artist=night",
            "tags=night",
            "night | another",
            "night length>1",
            "artist!=night",
            "ni",
            "",
        ] {
            indexed.search_index.update(&maps, 2, q);
            reference.search_index.update(&maps, 2, q);
            assert_eq!(
                indexed.search_index.matches, reference.search_index.matches,
                "{q}"
            );
        }
    }

    #[test]
    fn hiding_keeps_original_row_numbers_and_invalidates_positions() {
        let mut client = crate::Client::default();
        let maps = [map("A", "X"), map("B", "X"), map("C", "X")];
        client.search_index.update(&maps, 2, "");
        client.hidden_difficulties([1].into());
        client.search_index.update(&maps, 2, "");
        assert_eq!(client.search_index.matches, [0, 2]);
        assert_eq!(client.search_index.position(1), None);
        client.hidden_difficulties(Default::default());
        client.search_index.update(&maps, 2, "");
        assert_eq!(client.search_index.matches, [0, 1, 2]);
    }

    #[test]
    fn last_played_compares_elapsed_time_and_distinguishes_unplayed_maps() {
        let mut maps = [map("A", "X"), map("B", "X"), map("C", "X")];
        let now = std::time::SystemTime::now();
        maps[0].catalogue.last_played = Some(now);
        maps[1].catalogue.last_played = Some(now - std::time::Duration::from_secs(8 * 86400));
        let mut index = SearchIndex::default();
        for (query, expected) in [
            ("lastplayed<7d", vec![0]),
            ("lastplayed>168h", vec![1, 2]),
            ("lastplayed>=1 lastplayed<9d", vec![1]),
        ] {
            index.update(&maps, 1, query);
            assert_eq!(index.matches, expected);
        }
    }

    #[test]
    fn reverse_sort_preserves_search_and_positions() {
        let mut index = SearchIndex::default();
        let maps = [map("C", "test"), map("B", "no"), map("A", "test")];
        index.update(&maps, 1, "test");
        assert_eq!(index.matches, [2, 0]);
        index.filters.reverse = true;
        assert!(index.update(&maps, 1, "test"));
        assert_eq!(index.matches, [0, 2]);
        assert_eq!(index.position(2), Some(1));
        assert_eq!(index.position(1), None);
    }

    #[test]
    fn named_collections_refresh_with_the_same_library_revision() {
        use ritsu_contracts::collections::Row;
        let maps = [map("A", "B"), map("X", "Y")];
        let mut index = SearchIndex::default();
        let rows = |i| {
            vec![Row {
                id: 17,
                maps: std::collections::BTreeSet::from([i]),
                ..Row::default()
            }]
        };
        index.set_named(rows(1), true);
        index.filter(Some(17));
        index.update(&maps, 1, "");
        assert_eq!(index.matches, [1]);
        index.set_named(rows(0), false);
        index.update(&maps, 1, "");
        assert_eq!(index.matches, [0]);
        index.update(&maps, 1, "X");
        assert!(index.matches.is_empty());
        index.set_named(rows(1), true);
        assert_eq!(index.current(), None);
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

    #[test]
    fn potential_performance_sort_and_search_skip_unknown_values() {
        let mut maps = [map("A", "X"), map("B", "X"), map("C", "X")];
        for (i, pp, rate) in [(1, 200., 1.), (2, 180., 1.5)] {
            maps[i].duration_ms = 100000.;
            maps[i].difficulty = Some(ritsu_contracts::Difficulty {
                stars: 5.,
                max_pp: Some(pp),
                clock_rate: rate,
                ..Default::default()
            });
        }
        let mut index = SearchIndex::default();
        index.filters.sort = search::Sort::MaxPp;
        index.update(&maps, 1, "");
        assert_eq!(index.matches, [1, 2, 0]);
        index.filters.sort = search::Sort::Farmability;
        index.update(&maps, 1, "");
        assert_eq!(index.matches, [2, 1, 0]);
        index.update(&maps, 1, "pp>=180 farm>90");
        assert_eq!(index.matches, [2]);
        index.update(&maps, 1, "pp<250");
        assert_eq!(index.matches, [2, 1]);
    }
    #[test]
    fn star_limits_are_inclusive_and_missing_metadata_is_not_zero() {
        let mut maps = [map("A", "X"), map("B", "X"), map("C", "X")];
        let rated = |stars| {
            Some(ritsu_contracts::Difficulty {
                stars,
                ..Default::default()
            })
        };
        maps[1].difficulty = rated(4.5);
        maps[2].difficulty = rated(12.);
        let mut index = SearchIndex::default();
        assert!(index.update(&maps, 1, ""));
        assert_eq!(index.matches, [0, 1, 2]);
        index.filters.stars = [0, 45];
        assert!(index.update(&maps, 1, ""));
        assert_eq!(index.matches, [1]);
        maps[0].difficulty = rated(2.);
        index.filters.stars = [20, 45];
        index.update(&maps, 2, "");
        assert_eq!(index.matches, [0, 1]);
        index.filters.stars = [45, 45];
        index.update(&maps, 2, "");
        assert_eq!(index.matches, [1]);
        index.filters.stars = [45, 100];
        index.update(&maps, 2, "");
        assert_eq!(index.matches, [1, 2]);
        index.update(&maps, 2, "stars>4.5");
        assert_eq!(index.matches, [2]);
    }

    #[test]
    fn status_queries_follow_the_difficulty_badge() {
        let mut maps = [map("A", "X"), map("B", "X")];
        maps[0].catalogue.status = Some(4);
        maps[0].catalogue.set_status = Some(1);
        maps[1].catalogue.status = Some(-3);
        let mut index = SearchIndex::default();
        for query in ["status=loved", "status!=approved"] {
            index.update(&maps, 1, query);
            assert_eq!(index.matches, [0]);
        }
        index.update(&maps, 1, "status:approved");
        assert_eq!(index.matches, [1]);
    }

    #[test]
    fn structured_search_combines_filters_across_fields() {
        let mut maps = [map("Jump Pack 3", "VA"), map("Other", "VA")];
        maps[0].duration_ms = 90000.;
        maps[0].best = 100;
        maps[0].favorite = true;
        maps[0].difficulty = Some(ritsu_contracts::Difficulty {
            ar: 9.,
            bpm: 180.,
            ..Default::default()
        });
        let mut index = SearchIndex::default();
        index.update(&maps,1,r#"title="jump pack" VA diff:hard mapper!=other length>=1:30 length<2m ar=9 bpm>160 played=yes favorite=true"#);
        assert_eq!(index.matches, [0]);
        index.update(&maps, 1, "played=no");
        assert_eq!(index.matches, [1]);
        index.filters.collection = search::Collection::Favorites;
        index.update(&maps, 1, "played=no");
        assert!(index.matches.is_empty());
    }

    #[test]
    fn grouping_matches_stable_last_played_and_difficulty_modes() {
        let mut maps = [map("A", "X"), map("B", "X")];
        maps[1].catalogue.last_played = Some(std::time::UNIX_EPOCH);
        let mut index = SearchIndex::default();
        index.filters.sort = search::Sort::LastPlayed;
        index.update(&maps, 1, "");
        assert_eq!(index.matches, [1, 0]);
        assert!(!index.individual());
        index.filters.group = search::Group::Played;
        assert!(index.individual());
        index.filters.sort = search::Sort::Title;
        assert!(!index.individual());
        index.filters.group = search::Group::Difficulty;
        assert!(index.individual());
        index.filters.group = search::Group::None;
        index.filters.sort = search::Sort::Difficulty;
        assert!(index.individual());
    }

    #[test]
    fn grouped_ranges_and_reverse_positions_follow_sorted_results() {
        let mut maps = [map("Z", "B"), map("Y", "A"), map("X", "A")];
        maps[1].best = 10;
        let mut index = SearchIndex::default();
        index.update(&maps, 1, "");
        assert_eq!(index.matches, [2, 1, 0]);
        let generation = index.generation();
        index.filters.sort = search::Sort::Score;
        index.filters.group = search::Group::Artist;
        index.update(&maps, 1, "");
        assert_ne!(index.generation(), generation);
        assert_eq!(index.groups(), &[("A".into(), 0..2), ("B".into(), 2..3)]);
        assert_eq!(index.matches, [1, 2, 0]);
        assert_eq!(index.position(1), Some(0));
        index.update(&maps, 1, "x");
        assert_eq!(index.position(1), None);
        assert_eq!(index.position(2), Some(0));
    }
}
