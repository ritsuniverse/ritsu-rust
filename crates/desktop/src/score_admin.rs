//! Explicit, profile-local PP operations. Background jobs only read maps.
//! A preview is committed on the UI thread after checking the original book.
use crate::{profiles, App, Library};
use ritsu_contracts::profiles::{Book, Edit, Play, PP_VERSION};
use std::{collections::HashMap, path::PathBuf, thread};

#[derive(Default)]
pub(super) struct State {
    dir: PathBuf,
    pub export: Option<usize>,
    query: String,
    filter: Filter,
    page: usize,
    job: Option<thread::JoinHandle<Preview>>,
    preview: Option<Preview>,
    message: String,
    transfer: Option<(usize, String, String)>,
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Filter {
    #[default]
    All,
    Eligible,
    Excluded,
    Stale,
}

struct Preview {
    original: Book,
    changes: Vec<(usize, f64, Option<i32>)>,
    skipped: usize,
}

impl Preview {
    fn apply(self, mut current: Book) -> Result<Book, String> {
        if current != self.original {
            return Err("Score history changed. Run the calculation again.".into());
        }
        for (i, pp, status) in self.changes {
            let play = &mut current.plays[i];
            play.pp = Some(pp);
            play.pp_version = Some(PP_VERSION);
            if play.map_status.is_none() {
                play.map_status = status;
            }
        }
        Ok(current)
    }
}

fn recalculate(play: &Play, map: &Library) -> Option<f64> {
    if play.pp_version.is_some_and(|version| version > PP_VERSION) {
        return None;
    }
    let config = play.replay_config().ok()?;
    let stats = play.stats.as_ref()?;
    if !config.supports_pp()
        || config.practice_only()
        || stats.score != play.score
        || stats.max_combo != play.combo
        || stats.misses != play.misses
    {
        return None;
    }
    profiles::estimate(map, 0, &play.map, &config, stats)
}

enum Action {
    Rule(Edit),
    Options(bool, bool, bool, bool),
    Plays(Vec<usize>, bool),
    Calculate(Vec<usize>),
    Apply,
}

impl App {
    fn admin_book(&self) -> Result<Book, String> {
        if self.statistics.mode.is_some() {
            return self
                .statistics
                .native()
                .map(|h| h.book.clone())
                .ok_or_else(|| "History unavailable".into());
        }
        let disk = profiles::read(&self.lib.dir)?;
        let visible = self.ui.command_book();
        // Missing replay files are hidden in the UI only. Never persist that
        // display adjustment as an edit to the stored replay reference.
        if disk.plays.len() != visible.plays.len()
            || disk.plays.iter().zip(&visible.plays).any(|(a, b)| {
                a.map != b.map
                    || a.unix_seconds != b.unix_seconds
                    || a.score != b.score
                    || a.mods != b.mods
                    || a.config != b.config
                    || a.set != b.set
                    || a.excluded != b.excluded
            })
        {
            return Err("Score history changed. Reopen this profile.".into());
        }
        Ok(disk)
    }

    fn admin_action(&mut self, action: Action) -> Result<(), String> {
        let mut book = self.admin_book()?;
        let state = &mut self.score_admin;
        let message = match action {
            Action::Rule(edit) => {
                book.edit(edit)?;
                "PP exclusion updated".into()
            }
            Action::Options(ranked, ignore, modified, assist) => {
                book.ranked_only = ranked;
                book.ignore_unranked_mods = ignore;
                book.exclude_modified = modified;
                book.assist = assist;
                "Profile rules updated".into()
            }
            Action::Plays(indices, include) => {
                let count = indices.len();
                for i in indices {
                    book.edit(Edit::Score(i, include))?;
                }
                format!("{count} play flags updated. Difficulty and set rules still apply.")
            }
            Action::Apply => {
                let preview = state.preview.take().ok_or("No pending calculation")?;
                let count = preview.changes.len();
                book = preview.apply(book)?;
                format!("Updated {count} estimates")
            }
            Action::Calculate(indices) => {
                if let Some(history) = self.statistics.native() {
                    let mode = history.mode;
                    let dir = self.lib.dir.clone();
                    let maps = history.maps.clone();
                    let failed = history.failed.clone();
                    state.job = Some(
                        thread::Builder::new()
                            .name("mode-pp".into())
                            .spawn(move || {
                                let changes: Vec<_> = indices
                                    .iter()
                                    .filter_map(|&i| {
                                        let p = book.plays.get(i)?;
                                        if failed[i] {
                                            return None;
                                        }
                                        let pp = profiles::native::recalculate(
                                            mode,
                                            &dir,
                                            maps.get(&p.map)?,
                                            p,
                                        )?;
                                        Some((i, pp, p.map_status))
                                    })
                                    .collect();
                                Preview {
                                    original: book,
                                    skipped: indices.len() - changes.len(),
                                    changes,
                                }
                            })
                            .map_err(|e| e.to_string())?,
                    );
                    state.message.clear();
                    return Ok(());
                }
                // Resolve one immutable selection per difficulty in one library pass.
                let mut ids = HashMap::new();
                let mut names = HashMap::new();
                for (i, id) in self.lib.ids.iter().enumerate() {
                    if !id.is_empty() {
                        ids.entry(id.as_str()).or_insert(i);
                    } else if let Some(name) =
                        self.lib.files[i].file_name().and_then(|s| s.to_str())
                    {
                        names.entry(name).or_insert(i);
                    }
                }
                let mut sources = HashMap::new();
                for &i in &indices {
                    let p = book.plays.get(i).ok_or("Unknown play")?;
                    if !sources.contains_key(&p.map) {
                        if let Some(row) = ids
                            .get(p.map.as_str())
                            .or_else(|| names.get(p.source.as_str()))
                        {
                            if let Ok(selection) = self.lib.selection(*row) {
                                sources.insert(p.map.clone(), selection);
                            }
                        }
                    }
                }
                state.job = Some(
                    thread::Builder::new()
                        .name("profile-pp".into())
                        .spawn(move || {
                            let mut changes = vec![];
                            for &i in &indices {
                                let p = &book.plays[i];
                                if let Some(map) = sources.get(&p.map) {
                                    if let Some(pp) = recalculate(p, map) {
                                        changes.push((i, pp, map.maps[0].catalogue.status));
                                    }
                                }
                            }
                            Preview {
                                original: book,
                                skipped: indices.len() - changes.len(),
                                changes,
                            }
                        })
                        .map_err(|e| e.to_string())?,
                );
                state.message.clear();
                return Ok(());
            }
        };
        if let Some(mode) = self.statistics.mode {
            self.statistics.save_native(book)?;
            self.speedrun.refresh(mode);
        } else {
            self.save_profile_book(book)?;
        }
        self.score_admin.message = message;
        Ok(())
    }

    pub(super) fn score_admin_ui(&mut self, ui: &mut egui::Ui) -> Option<usize> {
        if self.score_admin.dir != self.lib.dir {
            self.score_admin = State {
                dir: self.lib.dir.clone(),
                ..Default::default()
            };
        }
        let native = self.statistics.native();
        let label = |p: &Play| {
            native.map_or_else(
                || p.mods_label(),
                |h| {
                    crate::native_hub::speed_label(
                        crate::native_hub::names(crate::mode_launch::mods(h.mode), p.mods),
                        p.native_rate,
                    )
                },
            )
        };
        let state = &mut self.score_admin;
        if state.job.as_ref().is_some_and(|job| job.is_finished()) {
            match state.job.take().unwrap().join() {
                Ok(result) => state.preview = Some(result),
                Err(_) => state.message = "Calculation stopped. No scores changed.".into(),
            }
        }
        if let Some((index, id, name)) = state.transfer.clone() {
            ui.heading("Transfer local score");
            if let Some(p) = self.ui.command_book().plays.get(index) {
                ui.label(format!("{} · {} ➡ {name}", p.title, p.score));
                ui.label("Move this entry between profile histories and copy its replay. The original replay and local map record stay on disk. A backup of both histories is kept.");
                if ui.button("Confirm transfer").clicked() {
                    state.transfer = None;
                    let result = self.transfer_play(index, &id);
                    self.score_admin.message = result
                        .err()
                        .unwrap_or_else(|| format!("Score moved to {name}"));
                    return None;
                }
            }
            if ui.button("Cancel").clicked() {
                state.transfer = None;
            }
            return None;
        }
        if state.job.is_some() {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label("Checking maps and calculating PP…");
            });
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
            return None;
        }
        if let Some(preview) = &state.preview {
            ui.heading(format!(
                "{} estimates ready · {} skipped",
                preview.changes.len(),
                preview.skipped
            ));
            ui.label(format!("Local calculator {PP_VERSION}. Missing or changed maps, incomplete results, unsupported mods and newer estimates keep their stored values."));
            for &(i, pp, _) in preview.changes.iter().take(5) {
                let p = &preview.original.plays[i];
                let old = p.pp.map_or_else(|| "—".into(), |x| format!("{x:.2}"));
                ui.label(format!("{} · {} · {old} ➡ {pp:.2} pp", p.title, label(p)));
            }
            let apply = !preview.changes.is_empty()
                && ui.button("Apply all calculated estimates").clicked();
            if apply {
                if let Err(e) = self.admin_action(Action::Apply) {
                    self.score_admin.message = e;
                    self.score_admin.preview = None;
                }
            } else if ui.button("Close without saving").clicked() {
                state.preview = None;
            }
            return None;
        }
        let book = native.map_or_else(|| self.ui.command_book(), |h| &h.book);
        let mut action = None;
        let mut open = None;
        ui.collapsing("PP rules for this profile and mode", |ui| {
            let mut ranked = book.ranked_only;
            let mut ignore = book.ignore_unranked_mods;
            let mut modified = book.exclude_modified;
            let mut assist = book.assist;
            ritsu_client::controls::checkbox(ui, &mut ranked,"Only ranked or approved difficulties");
            if ranked {
                ui.weak("Scores without recorded status are excluded. Recalculate to look up available status.");
                if native.is_none(){ritsu_client::controls::checkbox(ui, &mut ignore,"Allow unranked mods with supported estimates");}
            } else {
                ritsu_client::controls::checkbox(ui, &mut modified,"Exclude locally modified difficulties");
            }
            if native.is_none(){ritsu_client::controls::checkbox(ui, &mut assist,"Include stored Relax / Autopilot estimates");}
            ui.weak("Only the best eligible estimate per difficulty counts. Exclusions leave scores and replays intact.");
            if (ranked,ignore,modified,assist) != (book.ranked_only,book.ignore_unranked_mods,book.exclude_modified,book.assist) {
                action = Some(Action::Options(ranked,ignore,modified,assist));
            }
        });
        if !state.message.is_empty() {
            ui.label(&state.message);
        }
        if book.plays.is_empty() {
            ui.label("Finish a local play to start your history.");
        } else {
            if ui
                .add(
                    egui::TextEdit::singleline(&mut state.query)
                        .hint_text("Search title, difficulty or mods"),
                )
                .changed()
            {
                state.page = 0;
            }
            ui.horizontal_wrapped(|ui| {
                for (filter, label) in [
                    (Filter::All, "All"),
                    (Filter::Eligible, "Eligible"),
                    (Filter::Excluded, "Excluded / unavailable"),
                    (Filter::Stale, "Missing / older PP"),
                ] {
                    if ui
                        .selectable_value(&mut state.filter, filter, label)
                        .changed()
                    {
                        state.page = 0;
                    }
                }
            });
            let q = state.query.trim().to_lowercase();
            let matches: Vec<_> = book
                .plays
                .iter()
                .enumerate()
                .rev()
                .filter(|(_, p)| {
                    let accept = match state.filter {
                        Filter::All => true,
                        Filter::Eligible => book.eligible(p),
                        Filter::Excluded => !book.eligible(p),
                        Filter::Stale => p.needs_pp_update(),
                    };
                    accept
                        && (q.is_empty()
                            || p.title.to_lowercase().contains(&q)
                            || label(p).to_lowercase().contains(&q))
                })
                .map(|(i, _)| i)
                .collect();
            let count = matches.len();
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("{count} matching plays"));
                if count > 0 {
                    if ui.button("Recalculate matching PP").clicked() {
                        action = Some(Action::Calculate(matches.clone()));
                    }
                    if ui.button("Exclude matching plays").clicked() {
                        action = Some(Action::Plays(matches.clone(), false));
                    }
                    if ui.button("Clear matching play exclusions").clicked() {
                        action = Some(Action::Plays(matches.clone(), true));
                    }
                }
            });
            const PAGE: usize = 6;
            let last = count.saturating_sub(1) / PAGE;
            state.page = state.page.min(last);
            if last > 0 {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(state.page > 0, egui::Button::new("Previous"))
                        .clicked()
                    {
                        state.page -= 1;
                    }
                    ui.label(format!("{} / {}", state.page + 1, last + 1));
                    if ui
                        .add_enabled(state.page < last, egui::Button::new("Next"))
                        .clicked()
                    {
                        state.page += 1;
                    }
                });
            }
            for &i in matches.iter().skip(state.page * PAGE).take(PAGE) {
                let p = &book.plays[i];
                ui.push_id(i, |ui| {
                    ui.separator();
                    let title = ui.link(&p.title).on_hover_text(if native.is_some() {
                        "Watch replay"
                    } else {
                        "Open score"
                    });
                    if title.clicked() {
                        open = Some(i);
                    }
                    let mut controls = |ui: &mut egui::Ui| {
                        if ui
                            .small_button(if p.excluded {
                                "Include play"
                            } else {
                                "Exclude play"
                            })
                            .clicked()
                        {
                            action = Some(Action::Rule(Edit::Score(i, p.excluded)));
                        }
                        let include = !book.includes_map(p);
                        if ui
                            .small_button(if include {
                                "Include difficulty"
                            } else {
                                "Exclude difficulty"
                            })
                            .clicked()
                        {
                            action = Some(Action::Rule(Edit::Map(i, include)));
                        }
                        if let Some(set) = &p.set {
                            let include = book.excluded_sets.contains(set);
                            if ui
                                .small_button(if include {
                                    "Include set"
                                } else {
                                    "Exclude set"
                                })
                                .on_hover_text("Resets difficulty overrides in this set")
                                .clicked()
                            {
                                action = Some(Action::Rule(Edit::Set(i, include)));
                            }
                        }
                        if native.is_some() && ui.small_button("Export replay").clicked() {
                            state.export = Some(i);
                        }
                        if native.is_none() && self.ui.player_list().1.len() > 1 {
                            ui.menu_button("Transfer score", |ui| {
                                let (active, list) = self.ui.player_list();
                                for (id, name) in list {
                                    if id != active && ui.button(name).clicked() {
                                        state.transfer = Some((i, id.clone(), name.clone()));
                                        ui.close_menu();
                                    }
                                }
                            });
                        }
                        if ui.small_button("Recalculate").clicked() {
                            action = Some(Action::Calculate(vec![i]));
                        }
                    };
                    title.context_menu(&mut controls);
                    let value = p.pp.map_or_else(|| "—".into(), |x| format!("{x:.2} pp"));
                    let version = p
                        .pp_version
                        .map_or_else(|| "legacy / unknown".into(), |v| v.to_string());
                    ui.label(format!(
                        "{} · {} · {:.2}% · {value} ({version}) · {}",
                        label(p),
                        p.score,
                        p.accuracy,
                        if native.is_some_and(|h| h.failed[i]) {
                            "Failed"
                        } else {
                            book.pp_reason(p).unwrap_or("Eligible")
                        }
                    ));
                    ui.horizontal_wrapped(controls);
                });
            }
        }
        if let Some(action) = action {
            if let Err(e) = self.admin_action(action) {
                self.score_admin.message = e;
            }
        }
        open
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritsu_contracts::{profiles::PlayConfig, Stats};

    #[test]
    fn ranking_rules_never_override_explicit_exclusions() {
        let mut book: Book = serde_json::from_str("{}").unwrap();
        let mut play = Play {
            score: 1,
            pp: Some(31.),
            ..Default::default()
        };
        assert!(book.eligible(&play));
        book.ranked_only = true;
        assert_eq!(book.pp_reason(&play), Some("Unknown map status"));
        play.map_status = Some(2);
        let mut config = PlayConfig::standard(0);
        config.toggle("MR");
        play.config = Some(config);
        assert_eq!(book.pp_reason(&play), Some("Unranked mods"));
        book.ignore_unranked_mods = true;
        assert!(book.eligible(&play));
        play.excluded = true;
        assert_eq!(book.pp_reason(&play), Some("Play excluded"));
        play.excluded = false;
        play.map_status = Some(-4);
        book.ranked_only = false;
        book.exclude_modified = true;
        assert_eq!(book.pp_reason(&play), Some("Locally modified map"));
    }

    #[test]
    fn recalculation_preserves_skipped_scores_and_rejects_stale_preview() {
        let temp = tempfile::tempdir().unwrap();
        let mut app = App::new(temp.path().join("local-001"), None).unwrap();
        let mut book = Book::default();
        for index in 0..4 {
            book.plays.push(Play {
                map: if index == 2 {
                    "wrong".into()
                } else {
                    app.lib.ids[0].clone()
                },
                score: 123,
                pp: Some(42.),
                pp_version: (index == 3).then_some(PP_VERSION + 1),
                stats: (index != 1).then_some(Stats {
                    n300: app.lib.maps[0].count as u32,
                    score: 123,
                    ..Default::default()
                }),
                replay: Some("missing".into()),
                ..Default::default()
            });
        }
        app.save_profile_book(book).unwrap();
        app.load_profile_book().unwrap();
        let ctx = egui::Context::default();
        for width in [340., 950.] {
            let frame = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 720.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        assert!(app.score_admin_ui(ui).is_none());
                    });
                },
            );
            assert!(!frame.shapes.is_empty());
        }
        let start = profiles::read(&app.lib.dir).unwrap();
        app.admin_action(Action::Calculate(vec![0, 1, 2, 3]))
            .unwrap();
        let result = app.score_admin.job.take().unwrap().join().unwrap();
        assert_eq!(result.skipped, 3);
        assert_eq!(profiles::read(&app.lib.dir).unwrap(), start);
        app.score_admin.preview = Some(result);
        app.admin_action(Action::Apply).unwrap();
        let end = profiles::read(&app.lib.dir).unwrap();
        assert_eq!(end.plays[0].pp_version, Some(PP_VERSION));
        assert_eq!(end.plays[0].replay, start.plays[0].replay);
        assert_eq!(&end.plays[1..], &start.plays[1..]);
        app.admin_action(Action::Calculate(vec![0])).unwrap();
        app.score_admin.preview = Some(app.score_admin.job.take().unwrap().join().unwrap());
        app.admin_action(Action::Plays(vec![0, 2], false)).unwrap();
        assert!(app.admin_action(Action::Apply).is_err());
        let final_book = profiles::read(&app.lib.dir).unwrap();
        assert!(final_book.plays[0].excluded && final_book.plays[2].excluded);
        assert_eq!(final_book.plays[1], start.plays[1]);
    }
}
