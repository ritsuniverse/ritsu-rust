use crate::notices::{About, Running};
use egui::{Color32, Context, Key, RichText};
use ritsu_contracts::{Action, catalogue::*, profiles::Ruleset};
use ritsu_lang::tr;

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
    arriving: Option<Download>,
    /// Part received, once the size is known.
    done: f32,
    /// Desktop is doing something else with the network or the library.
    busy: bool,
    /// The player gave up on the one arriving.
    cancelled: bool,
    stop: bool,
    /// Failures in a row.
    failures: u8,
    /// Arrived, but not in the library yet.
    landed: Vec<Download>,
    message: String,
    installed: std::collections::HashMap<u64, usize>,
    revision: Option<u64>,
    selected: std::collections::BTreeSet<u64>,
    pending: std::collections::VecDeque<Download>,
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
        let arriving = panel.arriving.take();
        let cancelled = std::mem::take(&mut panel.cancelled);
        panel.stop = false;
        panel.done = 0.;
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
                panel.failures = 0;
                panel.landed.extend(arriving);
            }
            Err(_) if cancelled => {}
            Err(e) => {
                panel.message = if e == UNREACHABLE {
                    tr("notice.unreachable").into()
                } else {
                    e.clone()
                };
                let Some(arriving) = arriving else { return };
                panel.failures += 1;
                let mut sets = vec![];
                // The others would only fail the same way.
                if panel.failures > 1 {
                    panel.failures = 0;
                    sets.extend(panel.pending.drain(..));
                }
                sets.push(arriving);
                self.notices.add(About::Failed { sets, reason: e }, false);
            }
        }
    }
}
impl super::Client {
    /// Every frame: whether desktop could start a download, and how far the
    /// current one is.
    pub fn set_download(&mut self, busy: bool, done: f32) {
        self.catalogue.busy = busy;
        self.catalogue.done = done;
    }
    /// Once, when the player gives up on the current download.
    pub fn take_download_stop(&mut self) -> bool {
        std::mem::take(&mut self.catalogue.stop)
    }
    /// The library was read again. `new` holds the mark and title of each set.
    pub fn library_ready(&mut self, mut new: Vec<(String, String)>) {
        let landed = std::mem::take(&mut self.catalogue.landed);
        let landed: Vec<_> = landed
            .iter()
            .map(|d| (d.set_id(), d.title.clone()))
            .collect();
        new.retain(|(id, _)| landed.iter().all(|(other, _)| id != other));
        for (sets, downloaded) in [(landed, true), (new, false)] {
            if !sets.is_empty() {
                self.notices.add(About::Ready { sets, downloaded }, false);
            }
        }
    }
    pub fn download(&mut self, sets: Vec<Download>) {
        self.catalogue.enqueue(sets);
    }
    pub(super) fn cancel_download(&mut self, id: u64) {
        let panel = &mut self.catalogue;
        if panel.arriving.as_ref().is_some_and(|d| d.id == id) {
            panel.cancelled = true;
            panel.stop = true;
        }
        panel.pending.retain(|d| d.id != id);
    }
    /// Downloads go on whatever the screen, one at a time.
    pub fn next_download(&mut self, library_busy: bool) -> Option<Request> {
        let panel = &mut self.catalogue;
        if library_busy || panel.busy || panel.loading.is_some() || panel.arriving.is_some() {
            return None;
        }
        let next = panel.pending.pop_front()?;
        panel.loading = Some(format!("Downloading {}…", next.title));
        panel.next = false;
        panel.done = 0.;
        // Desktop starts it after this frame.
        panel.busy = true;
        Some(panel.arriving.insert(next).request())
    }
}
impl Panel {
    fn enqueue(&mut self, sets: Vec<Download>) {
        for set in sets {
            let known = self.pending.iter().chain(&self.arriving);
            if known.into_iter().all(|other| other.id != set.id) {
                self.pending.push_back(set);
            }
        }
    }

    /// On their way, the current one first.
    pub(super) fn running(&self) -> Vec<Running> {
        let running = |set: &Download, done| Running {
            id: set.id,
            title: set.title.clone(),
            done,
        };
        let first = self.arriving.iter().filter(|_| !self.cancelled);
        first
            .map(|set| running(set, Some(self.done.clamp(0., 1.))))
            .chain(self.pending.iter().map(|set| running(set, None)))
            .collect()
    }

    /// Names of the sets still coming in, the current one first.
    pub(super) fn downloads(&self) -> Vec<String> {
        self.running().into_iter().map(|run| run.title).collect()
    }

    pub(super) fn close(&mut self) {
        self.open = false;
        self.selected.clear();
    }

    pub(super) fn show(
        &mut self,
        ctx: &Context,
        action: &mut Action,
        view: &ritsu_contracts::View<'_>,
        top: f32,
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
                    .inner_margin(egui::Margin {
                        top: (16. + top).min(127.) as i8,
                        ..egui::Margin::same(16)
                    }),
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
                        ritsu_framework::ui::controls::checkbox(ui, &mut self.query.explicit, "Explicit");
                        ritsu_framework::ui::controls::checkbox(ui, &mut video, "Include video").on_hover_text("Store video files if available. Playback is unavailable.");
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
                    });
                }
                let source = self.query.source;
                let download = |set: &Set| Download {
                    source,
                    id: set.id,
                    video,
                    title: set.title.clone(),
                };
                let mut wanted = vec![];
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
                            if ui.add_enabled(!view.lazer_busy, egui::Button::new(format!("Download selected ({})", self.selected.len()))).clicked() {
                                let chosen = |set: &&Set| self.selected.contains(&set.id);
                                wanted.extend(page.sets.iter().filter(chosen).map(download));
                                self.selected.clear();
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
                                            let coming = self.pending.iter().chain(&self.arriving).any(|d| d.id == set.id);
                                            let free = !coming && !view.lazer_busy;
                                            let mut checked = self.selected.contains(&set.id);
                                            if ui.add_enabled(free, egui::Checkbox::without_text(&mut checked))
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
                                                free,
                                                egui::Button::new(RichText::new("Download").color(pink)),
                                            ).clicked() {
                                                self.selected.remove(&set.id);
                                                wanted.push(download(set));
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
                self.enqueue(wanted);
                if let Some(req) = request {
                    self.next = matches!(req, Request::Search(_, Some(_)));
                    self.loading = Some(match &req {
                        Request::Similar => "Reading beatmap ID…".into(),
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

#[cfg(test)]
fn set(id: u64) -> Download {
    Download {
        source: Source::Auto,
        id,
        video: false,
        title: format!("Song {id}"),
    }
}

#[test]
fn a_prefilled_search_leaves_the_network_idle() {
    let mut client = crate::Client::default();
    client.open_catalogue_search("42".into());
    assert_eq!(client.catalogue.query.text, "42");
    assert!(client.catalogue.loading.is_none());
    assert!(client.next_download(false).is_none());
}

#[test]
fn downloads_go_on_after_the_catalogue_closes() {
    let mut client = crate::Client::default();
    client.open_catalogue();
    client.download(vec![set(7), set(42), set(7)]);
    client.catalogue.close();
    assert!(client.next_download(true).is_none());
    assert!(matches!(
        client.next_download(false),
        Some(Request::Download(_, 7))
    ));
    client.set_download(true, 0.25);
    assert!(client.next_download(false).is_none());
    let running = client.catalogue.running();
    assert_eq!(running.len(), 2);
    assert_eq!(
        (running[0].title.as_str(), running[0].done),
        ("Song 7", Some(0.25))
    );
    assert_eq!(
        (running[1].title.as_str(), running[1].done),
        ("Song 42", None)
    );
    assert_eq!(client.catalogue.downloads(), ["Song 7", "Song 42"]);
    client.catalogue_result(Ok(None));
    // Nothing to play before the library knows it.
    assert!(client.notices.list().is_empty());
    client.library_ready(vec![
        ("download-7".into(), "Song 7".into()),
        ("download-osz-1".into(), "Dropped".into()),
    ]);
    let about: Vec<_> = client
        .notices
        .list()
        .iter()
        .map(|n| n.about.clone())
        .collect();
    let ready = |id: &str, title: &str, downloaded| About::Ready {
        sets: vec![(id.into(), title.into())],
        downloaded,
    };
    assert_eq!(
        about,
        [
            ready("download-osz-1", "Dropped", false),
            ready("download-7", "Song 7", true)
        ]
    );
}

#[test]
fn two_failures_in_a_row_stop_the_others_and_all_can_be_tried_again() {
    let mut client = crate::Client::default();
    client.download((1..=4).map(set).collect());
    for id in 1..=2 {
        client.set_download(false, 0.);
        assert!(client.next_download(false).is_some(), "{id}");
        client.catalogue_result(Err(UNREACHABLE.into()));
    }
    assert!(client.catalogue.downloads().is_empty());
    assert_eq!(client.notices.list().len(), 1);
    let id = client.notices.list()[0].id;
    let Some(crate::notices::Follow::Retry(sets)) = client.notices.follow(id) else {
        panic!("nothing to try again");
    };
    assert_eq!(sets.iter().map(|d| d.id).collect::<Vec<_>>(), [1, 3, 4, 2]);
    // One failure alone lets the next one start.
    client.download(vec![set(1), set(3)]);
    client.set_download(false, 0.);
    client.next_download(false);
    client.catalogue_result(Err("HTTP 404".into()));
    assert_eq!(client.catalogue.downloads(), ["Song 3"]);
}

#[test]
fn a_cancelled_download_leaves_without_a_word() {
    let mut client = crate::Client::default();
    client.download(vec![set(1), set(2)]);
    client.next_download(false);
    client.cancel_download(2);
    assert!(!client.take_download_stop());
    client.cancel_download(1);
    assert!(client.catalogue.running().is_empty());
    assert!(client.take_download_stop() && !client.take_download_stop());
    client.catalogue_result(Err("Cancelled".into()));
    assert!(client.notices.list().is_empty());
    assert!(client.catalogue.message.is_empty());
}
