use egui::{Color32, Context, Key, RichText};
use ritsu_contracts::{Action, catalogue::*, profiles::Ruleset};

pub(super) fn provider(ui: &mut egui::Ui, source: &mut Source) {
    egui::ComboBox::from_id_salt("provider")
        .selected_text(format!("{source:?}"))
        .show_ui(ui, |ui| {
            for src in [Source::Auto, Source::Torii, Source::Hinai] {
                ui.selectable_value(source, src, format!("{src:?}"));
            }
        });
}

#[derive(Default)]
pub(super) struct Panel {
    next: bool,
    open: bool,
    focus: bool,
    query: Query,
    page: Option<Page>,
    history: Vec<Page>,
    loading: Option<String>,
    arriving: Option<u64>,
    message: String,
    installed: std::collections::HashMap<u64, usize>,
    revision: Option<u64>,
    selected: std::collections::BTreeSet<u64>,
    pending: std::collections::VecDeque<Request>,
}
impl super::Client {
    pub fn open_catalogue_search(&mut self, text: String) {
        self.open_catalogue();
        self.catalogue.query.text = text.chars().take(256).collect();
        self.catalogue.page = None;
        self.catalogue.history.clear();
        self.catalogue.selected.clear();
    }
    pub fn catalogue_notice(&mut self, message: String) {
        self.catalogue.loading = None;
        self.catalogue.arriving = None;
        self.catalogue.message = message;
    }
    pub fn open_catalogue(&mut self) {
        let mode = self.mode.ruleset;
        if self.catalogue.query.ruleset != mode {
            self.catalogue.query.ruleset = mode;
            self.catalogue.page = None;
            self.catalogue.history.clear();
            self.catalogue.message.clear();
            self.catalogue.revision = None;
            self.catalogue.selected.clear();
            self.catalogue.pending.clear();
        }
        self.catalogue.open = true;
        self.catalogue.focus = true;
    }
    pub fn catalogue_open(&self) -> bool {
        self.catalogue.open
    }
    pub fn catalogue_result(&mut self, result: Result<Option<Page>, String>) {
        let panel = &mut self.catalogue;
        panel.loading = None;
        panel.arriving = None;
        match result {
            Ok(Some(page)) if page.query.ruleset != panel.query.ruleset => {}
            Ok(Some(page)) => {
                if panel.next {
                    if let Some(old) = panel.page.take() {
                        panel.history.push(old);
                    }
                } else {
                    panel.history.clear();
                }
                panel.selected.clear();
                panel.page = Some(page);
                panel.message.clear();
            }
            Ok(None) => {
                panel.message = "Saved to this profile · refreshing Song Select".into();
                let note = panel.message.clone();
                self.notify(note);
            }
            Err(e) => {
                panel.pending.clear();
                panel.message = e;
            }
        }
    }
}
impl Panel {
    /// Names of the sets still coming in, the current one first.
    pub(super) fn downloads(&self) -> Vec<String> {
        self.arriving
            .iter()
            .copied()
            .chain(self.pending.iter().filter_map(|r| match r {
                Request::Download(_, id) | Request::DownloadVideo(_, id) => Some(*id),
                _ => None,
            }))
            .map(|id| {
                self.page
                    .iter()
                    .chain(&self.history)
                    .flat_map(|page| &page.sets)
                    .find(|set| set.id == id)
                    .map_or_else(|| format!("Set {id}"), |set| set.title.clone())
            })
            .collect()
    }

    fn close(&mut self) {
        self.open = false;
        self.selected.clear();
        self.pending.clear();
    }

    pub(super) fn show(
        &mut self,
        ctx: &Context,
        action: &mut Action,
        view: &ritsu_contracts::View<'_>,
    ) {
        if self.revision != Some(view.library_revision) {
            self.revision = Some(view.library_revision);
            self.installed.clear();
            for (i, map) in view.maps.iter().enumerate() {
                if map.catalogue.converted {
                    continue;
                }
                if let Some(id) = map
                    .catalogue
                    .set_id
                    .as_deref()
                    .and_then(|v| v.strip_prefix("download-"))
                    .and_then(|s| s.parse::<u64>().ok())
                {
                    self.installed.entry(id).or_insert(i);
                    self.selected.remove(&id);
                }
            }
        }
        self.query.source = view.settings.catalogue_source;
        self.query.explicit = view.settings.catalogue_explicit;
        let mut video = view.settings.catalogue_video;
        if ctx.input(|i| i.key_pressed(Key::Escape)) && !ctx.memory(|m| m.any_popup_open()) {
            self.close();
            return;
        }
        let pink = Color32::from_rgb(255, 132, 180);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(25, 24, 34))
                    .inner_margin(16),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Back").clicked() {
                        self.close();
                    }
                    ui.heading(RichText::new("Beatmap Search").color(pink));
                    let mode = match self.query.ruleset {
                        Ruleset::Osu => "osu!standard",
                        Ruleset::Taiko => "osu!taiko",
                        Ruleset::Catch => "osu!catch",
                        Ruleset::Mania => "osu!mania",
                    };
                    ui.label(mode);
                });
                ui.separator();
                let mut request = None;
                let busy = self.loading.is_some() || view.lazer_busy || !self.pending.is_empty();
                if let Some(map) = view.maps.get(view.selected) {
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(!busy, egui::Button::new("Look for similar · BoBERT ↗"))
                            .on_hover_text("Open the browser with the public difficulty ID. No scores are sent.")
                            .clicked() {
                            request = Some(Request::Similar);
                        }
                        ui.weak(format!("{} [{}]", map.title, map.version));
                    });
                }
                if self.page.is_none() && !busy {
                    ui.weak("Search Torii or Hinai. Downloads are stored in this local profile.");
                    ui.add_space(6.);
                }
                ui.add_enabled_ui(!busy, |ui| {
                    ui.horizontal(|ui| {
                        let edit = ui.add(
                            egui::TextEdit::singleline(&mut self.query.text)
                                .hint_text("Artist, title, mapper…")
                                .char_limit(256)
                                .desired_width((ui.available_width() - 90.).max(60.)),
                        );
                        if std::mem::take(&mut self.focus) {
                            edit.request_focus();
                        }
                        if ui.button("Search").clicked()
                            || (edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                        {
                            request = Some(Request::Search(self.query.clone(), None));
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        provider(ui, &mut self.query.source);
                        egui::ComboBox::from_id_salt("status")
                            .selected_text(self.query.status)
                            .show_ui(ui, |ui| {
                                for s in [
                                    "any",
                                    "ranked",
                                    "qualified",
                                    "loved",
                                    "pending",
                                    "graveyard",
                                ] {
                                    ui.selectable_value(&mut self.query.status, s, s);
                                }
                            });
                        let sorts = [
                            ("updated_desc", "Updated"),
                            ("ranked_desc", "Ranked date"),
                            ("plays_desc", "Plays"),
                            ("difficulty_desc", "Hardest"),
                            ("difficulty_asc", "Easiest"),
                        ];
                        egui::ComboBox::from_id_salt("sort")
                            .selected_text(
                                sorts
                                    .iter()
                                    .find(|pair| pair.0 == self.query.sort)
                                    .unwrap()
                                    .1,
                            )
                            .show_ui(ui, |ui| {
                                for (s, label) in sorts {
                                    ui.selectable_value(&mut self.query.sort, s, label);
                                }
                            });
                        ui.checkbox(&mut self.query.explicit, "Explicit");
                        ui.checkbox(&mut video, "Include video").on_hover_text("Store video files if available. Playback is unavailable.");
                        if (self.query.source, self.query.explicit, video) !=
                           (view.settings.catalogue_source, view.settings.catalogue_explicit, view.settings.catalogue_video) {
                            let mut settings = view.settings.clone();
                            settings.catalogue_source = self.query.source;
                            settings.catalogue_explicit = self.query.explicit;
                            settings.catalogue_video = video;
                            *action = Action::Settings(settings);
                        }
                    });
                });
                if let Some(s) = &self.loading {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(s);
                    });
                } else if !self.message.is_empty() {
                    ui.colored_label(pink, &self.message);
                }
                if !self.pending.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{} waiting", self.pending.len()));
                        if ui.button("Cancel remaining").clicked() {
                            self.pending.clear();
                        }
                        ui.weak("Leaving cancels waiting sets.");
                    });
                    if self.loading.is_none() && !view.lazer_busy {
                        request = self.pending.pop_front();
                    }
                }
                let download = |id| if video {
                    Request::DownloadVideo(self.query.source, id)
                } else {
                    Request::Download(self.query.source, id)
                };
                let mut back = false;
                if let Some(page) = &self.page {
                    let current = page.query == self.query;
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!(
                            "{:?} · Page {}{}",
                            page.source,
                            self.history.len() + 1,
                            page.total.map_or(String::new(), |n| format!(" · {n} sets"))
                        ));
                        back = ui
                            .add_enabled(
                                !busy && current && !self.history.is_empty(),
                                egui::Button::new("Previous"),
                            )
                            .clicked();
                        if ui
                            .add_enabled(
                                !busy && current && page.next.is_some(),
                                egui::Button::new("Next"),
                            )
                            .clicked()
                        {
                            request = Some(Request::Search(page.query.clone(), page.next.clone()));
                        }
                    });
                    if current && !self.selected.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            if ui.add_enabled(!busy, egui::Button::new(format!("Download selected ({})", self.selected.len()))).clicked() {
                                self.pending = self.selected.iter().copied().map(download).collect();
                                self.selected.clear();
                                request = self.pending.pop_front();
                            }
                            if ui.button("Clear selection").clicked() {
                                self.selected.clear();
                            }
                        });
                    }
                    if !current {
                        ui.label("Search to apply changes");
                    } else if page.sets.is_empty() {
                        ui.label("No maps for this mode on this page");
                    } else {
                        egui::ScrollArea::vertical()
                            .id_salt(("sets", page.sets[0].id))
                            .show(ui, |ui| {
                                for set in &page.sets {
                                    ui.separator();
                                    ui.horizontal(|ui| {
                                        if let Some(&i) = self.installed.get(&set.id) {
                                            if ui
                                                .add_enabled(
                                                    !busy,
                                                    egui::Button::new("Open in Solo"),
                                                )
                                                .clicked()
                                            {
                                                self.open = false;
                                                *action = Action::Select(i);
                                            }
                                        } else {
                                            let mut checked = self.selected.contains(&set.id);
                                            if ui.add_enabled(!busy, egui::Checkbox::without_text(&mut checked))
                                                .on_hover_text("Select for batch download")
                                                .changed()
                                            {
                                                if checked {
                                                    self.selected.insert(set.id);
                                                } else {
                                                    self.selected.remove(&set.id);
                                                }
                                            }
                                            if ui.add_enabled(
                                                !busy,
                                                egui::Button::new(RichText::new("Download").color(pink)),
                                            ).clicked() {
                                                self.selected.remove(&set.id);
                                                request = Some(download(set.id));
                                            }
                                        }
                                        ui.vertical(|ui| {
                                            ui.strong(format!("{} — {}", set.artist, set.title));
                                            ui.label(format!(
                                                "{} · {} · {}",
                                                set.status,
                                                set.creator,
                                                set.difficulties.join(" / ")
                                            ));
                                        });
                                    });
                                }
                            });
                    }
                }
                if back {
                    self.selected.clear();
                    self.page = self.history.pop();
                    self.message.clear();
                }
                if let Some(req) = request {
                    self.next = matches!(req, Request::Search(_, Some(_)));
                    self.arriving = match &req {
                        Request::Download(_, id) | Request::DownloadVideo(_, id) => Some(*id),
                        _ => None,
                    };
                    self.loading = Some(match &req {
                        Request::Similar => "Reading beatmap ID…".into(),
                        Request::Download(_, id) | Request::DownloadVideo(_, id) => format!("Downloading set {id}…"),
                        _ => "Searching…".into(),
                    });
                    *action = Action::Catalogue(req);
                }
            });
    }
}

#[test]
fn catalogue_ignores_results_from_a_previous_mode() {
    let mut client = crate::Client::default();
    client.open_catalogue();
    let result = Page {
        query: client.catalogue.query.clone(),
        source: Source::Torii,
        sets: vec![],
        next: None,
        total: None,
    };
    client.catalogue.loading = Some("Searching".into());
    client.select_ruleset(Ruleset::Mania, 0, &[]);
    client.open_catalogue();
    client.catalogue_result(Ok(Some(result)));
    assert_eq!(client.catalogue.query.ruleset, Ruleset::Mania);
    assert!(client.catalogue.page.is_none());
    assert!(client.catalogue.loading.is_none());
}

#[test]
fn prefilled_search_and_batch_leave_network_idle_until_requested() {
    let mut client = crate::Client::default();
    client.open_catalogue_search("42".into());
    assert_eq!(client.catalogue.query.text, "42");
    assert!(client.catalogue.loading.is_none());
    client
        .catalogue
        .pending
        .push_back(Request::Download(Source::Auto, 42));
    client.catalogue_result(Err("offline".into()));
    assert!(client.catalogue.pending.is_empty());
    client
        .catalogue
        .pending
        .push_back(Request::Download(Source::Auto, 42));
    client.catalogue.close();
    assert!(client.catalogue.pending.is_empty());
}

#[test]
fn downloads_are_named_until_they_end() {
    let mut client = crate::Client::default();
    let panel = &mut client.catalogue;
    assert!(panel.downloads().is_empty());
    panel.page = Some(Page {
        query: Default::default(),
        source: Source::Torii,
        sets: vec![ritsu_contracts::catalogue::Set {
            id: 7,
            title: "Glass Harbor".into(),
            artist: String::new(),
            creator: String::new(),
            status: String::new(),
            difficulties: vec![],
        }],
        next: None,
        total: None,
    });
    panel.arriving = Some(7);
    panel.pending = [Request::Similar, Request::Download(Source::Auto, 42)].into();
    assert_eq!(panel.downloads(), ["Glass Harbor", "Set 42"]);
    client.catalogue_result(Err("offline".into()));
    assert!(client.catalogue.downloads().is_empty());
}
