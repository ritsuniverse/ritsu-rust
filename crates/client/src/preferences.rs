use crate::{
    settings::{part, subpart},
    theme::*,
};
use egui::Ui;
mod local_controls;
use ritsu_contracts::profiles::{Book, Edit, Summary};
use ritsu_contracts::song_select::{
    Best, Changes, Look, ModBadges, ModKeys, ModList, Panels, StatsView, Titles,
};
use ritsu_contracts::{Action, LocalAction, Settings};

#[derive(Default)]
pub(super) struct Local {
    pub manage: bool,
    pub setup_requested: bool,
    pub busy: bool,
    pub linked: bool,
    profiles: Vec<(String, String)>,
    pub(super) active: String,
    picture: Option<egui::ColorImage>,
    texture: Option<egui::TextureHandle>,
    pub(super) book: Book,
    pub(super) details: Option<usize>,
    summary: Summary,
    hit_accuracy: Option<f64>,
    speedrun: Option<String>,
    recent: bool,
    page: usize,
    rename: String,
    country: String,
    archive: Option<String>,
    name: String,
    message: String,
    confirm: bool,
}
pub fn choose_profile_image() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Profile picture", &["png", "jpg", "jpeg"])
        .pick_file()
}
impl crate::Client {
    pub fn set_speedrun(&mut self, status: Option<String>) {
        self.settings.local.speedrun = status;
    }
    pub fn speedrun_label(&self) -> Option<&str> {
        self.settings.local.speedrun.as_deref()
    }
    pub fn player_avatar(&mut self, ctx: &egui::Context) -> Option<egui::TextureId> {
        let local = &mut self.settings.local;
        if let Some(pic) = local.picture.take() {
            local.texture =
                Some(ctx.load_texture("profile-picture", pic, egui::TextureOptions::LINEAR));
        }
        local.texture.as_ref().map(egui::TextureHandle::id)
    }
    pub fn player_list(&self) -> (&str, &[(String, String)]) {
        let local = &self.settings.local;
        (&local.active, &local.profiles)
    }
    pub fn can_leave_preferences(&mut self, current: &Settings) -> bool {
        self.settings.dismiss_for_replay(current)
    }

    pub fn set_profiles(&mut self, active: String, profiles: Vec<(String, String)>) {
        let local = &mut self.settings.local;
        local.profiles = profiles;
        local.active = active;
        local.name.clear();
        local.rename = local.profile_name().to_owned();
        local.archive = None;
    }
    pub fn set_profile_picture(&mut self, picture: egui::ColorImage) {
        self.settings.local.picture = Some(picture);
        self.settings.local.texture = None;
    }
    pub fn set_profile_book(&mut self, book: Book) {
        let local = &mut self.settings.local;
        let previous_pp = local.summary.pp;
        let appended = book.plays.len() == local.book.plays.len() + 1;
        local.summary = book.summary();
        local.hit_accuracy = local_controls::hit_accuracy(&book);
        self.scores
            .update(&book, appended, local.summary.pp - previous_pp);
        local.country = book.country.clone();
        local.book = book;
        if self.all_profiles_selected() && !self.ranked_open() {
            self.request_song_scores();
        }
    }
    pub fn total_hit_accuracy(&self) -> Option<f64> {
        self.settings.local.hit_accuracy
    }
    pub fn profile_summary(&self) -> (f64, f64, usize) {
        let local = &self.settings.local;
        (
            local.summary.pp,
            local.summary.accuracy,
            local.book.plays.len(),
        )
    }
    pub fn settings_message(&mut self, value: String) {
        self.notify(value.clone());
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
    fn details(&mut self, ui: &mut Ui, s: &mut Settings, command: &mut Action) {
        let edit = |e| Action::Local(LocalAction::ProfileEdit(e));
        part(ui, "Statistics & PP", |ui| {
            crate::settings::reach(ui, "Local profile playtime method");
            ui.label("Local profile playtime method");
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut s.drain_playtime, false, "Map length");
                ui.selectable_value(&mut s.drain_playtime, true, "Drain length");
            });
            ui.weak("Calculate in Profile ➡ Statistics. Drain length excludes breaks.");
            if let Some(picture) = self.picture.take() {
                self.texture = Some(ui.ctx().load_texture(
                    "profile-picture",
                    picture,
                    egui::TextureOptions::LINEAR,
                ));
            }
            let book = &self.book;
            let summary = &self.summary;
            ui.horizontal_wrapped(|ui| {
                if let Some(texture) = &self.texture {
                    ui.image((texture.id(), egui::Vec2::splat(56.)));
                }
                ui.heading(self.profile_name());
                if !book.country.is_empty() {
                    ui.label(&book.country);
                }
                ui.colored_label(PINK, format!("{:.2} pp", summary.pp));
                ui.label(format!("{:.2}% accuracy", summary.accuracy));
            });
            ui.label(format!(
                "{} plays · {} difficulties counted",
                book.plays.len(),
                summary.best.len()
            ));
            if let Some(rank) = summary.estimated_rank() {
                ui.label(format!(
                    "Estimated global rank #{rank} · November 2026 sample"
                ));
            }
            if summary.history.len() > 1 {
                let (r, resp) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), 58.),
                    egui::Sense::hover(),
                );
                let p = ui.painter();
                p.rect_filled(r, 5., BACKGROUND);
                let r = r.shrink(6.);
                let last = summary.history.len() - 1;
                let top = summary.pp.max(1.);
                let point = |i: usize| {
                    egui::pos2(
                        r.left() + r.width() * i as f32 / last as f32,
                        r.bottom() - r.height() * (summary.history[i] / top) as f32,
                    )
                };
                let segments = last.min(r.width().max(1.) as usize);
                p.add(egui::Shape::line(
                    (0..=segments).map(|k| point(k * last / segments)).collect(),
                    egui::Stroke::new(1.7_f32, PINK),
                ));
                if let Some(pos) = resp.hover_pos() {
                    let i = (((pos.x - r.left()) / r.width().max(1.)).clamp(0., 1.) * last as f32)
                        .round() as usize;
                    p.circle_filled(point(i), 3., TEXT);
                    resp.on_hover_text(format!(
                        "Eligible play {} · {:.2} pp",
                        i + 1,
                        summary.history[i]
                    ));
                }
            }
            ui.label("Local estimate from your best play per difficulty. Each next play weighs 95% of the previous one. PP rules save immediately. Display choices use Apply.");
            subpart(ui, "STANDARD PP RULES");
            let mut all_ranked = !book.ranked_only;
            if ritsu_framework::ui::controls::checkbox(
                ui,
                &mut all_ranked,
                "Count every map and play as ranked",
            )
            .changed()
            {
                *command = edit(Edit::RankedOnly(!all_ranked));
            }
            if book.ranked_only {
                let mut ignore = book.ignore_unranked_mods;
                if ritsu_framework::ui::controls::checkbox(
                    ui,
                    &mut ignore,
                    "Allow unranked mods on ranked maps",
                )
                .changed()
                {
                    *command = edit(Edit::IgnoreUnrankedMods(ignore));
                }
                ui.label("Only ranked and approved maps count. Unknown status and LOCAL maps are excluded.");
            } else {
                let mut local = !book.exclude_modified;
                if ritsu_framework::ui::controls::checkbox(
                    ui,
                    &mut local,
                    "Count LOCAL maps towards PP",
                )
                .changed()
                {
                    *command = edit(Edit::ExcludeModified(!local));
                }
                ui.label("LOCAL means edited maps. Manual exclusions and practice restrictions still apply.");
            }
            {
                let mut assist = book.assist;
                if ritsu_framework::ui::controls::checkbox(
                    ui,
                    &mut assist,
                    "Include Relax and Autopilot",
                )
                .changed()
                {
                    *command = edit(Edit::Assist(assist));
                }
            }
            subpart(ui, "DISPLAY");
            crate::settings::toggle_default(
                ui,
                &mut s.gray_excluded,
                true,
                "Gray out scores that do not go towards PP",
            );
            crate::settings::toggle_default(
                ui,
                &mut s.show_hit_accuracy,
                false,
                "Show total hit accuracy",
            );
            if s.show_hit_accuracy {
                if let Some(value) = self.hit_accuracy {
                    ui.label(format!(
                        "{value:.2}% total hit accuracy · all recorded standard judgements"
                    ));
                } else {
                    ui.label("No standard judgements recorded yet.");
                }
            }
            if book.plays.is_empty() {
                ui.label("Complete a map to start your history. Imported replays do not count.");
                return;
            }
            ui.horizontal_wrapped(|ui| {
                if ui
                    .selectable_value(&mut self.recent, false, "Best plays")
                    .changed()
                    | ui.selectable_value(&mut self.recent, true, "Recent plays")
                        .changed()
                {
                    self.page = 0;
                }
            });
            let len = if self.recent {
                book.plays.len()
            } else {
                summary.best.len()
            };
            if len == 0 {
                ui.label("No eligible plays. Open Recent plays to review PP exclusions.");
                return;
            }
            let last = (len - 1) / 8;
            self.page = self.page.min(last);
            if last > 0 {
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(self.page > 0, egui::Button::new("Previous"))
                        .clicked()
                    {
                        self.page -= 1;
                    }
                    ui.label(format!("{} / {}", self.page + 1, last + 1));
                    if ui
                        .add_enabled(self.page < last, egui::Button::new("Next"))
                        .clicked()
                    {
                        self.page += 1;
                    }
                });
            }
            for position in self.page * 8..len.min((self.page + 1) * 8) {
                let i = if self.recent {
                    len - 1 - position
                } else {
                    *summary
                        .best
                        .get(position)
                        .expect("position bounded by best count")
                };
                let p = &book.plays[i];
                let pp =
                    p.pp.map_or_else(|| "PP unavailable".into(), |v| format!("{v:.2} pp"));
                ui.push_id(i, |ui| {
                    ui.separator();
                    ui.colored_label(
                        if !s.gray_excluded || book.eligible(p) {
                            PINK
                        } else {
                            egui::Color32::GRAY
                        },
                        format!("#{}  {}  ·  {pp}", position + 1, p.title),
                    );
                    ui.label(format!(
                        "{} score · {:.2}% · {}x · {} misses",
                        p.score, p.accuracy, p.combo, p.misses
                    ));
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(CYAN, p.mods_label());
                        if ui
                            .add_enabled(self.manage, egui::Button::new("Score details"))
                            .clicked()
                        {
                            self.details = Some(i);
                        }
                    });
                    if p.pp.is_some() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Include in PP");
                            let mut score = !p.excluded;
                            if ritsu_framework::ui::controls::checkbox(ui, &mut score, "Play")
                                .changed()
                            {
                                *command = edit(Edit::Score(i, score));
                            }
                            let mut map = book.includes_map(p);
                            if ritsu_framework::ui::controls::checkbox(ui, &mut map, "Difficulty")
                                .changed()
                            {
                                *command = edit(Edit::Map(i, map));
                            }
                            if let Some(set) = &p.set {
                                let mut included = !book.excluded_sets.contains(set);
                                if ritsu_framework::ui::controls::checkbox(ui, &mut included, "Set")
                                    .on_hover_text("Also resets difficulty overrides for this set")
                                    .changed()
                                {
                                    *command = edit(Edit::Set(i, included));
                                }
                            }
                        });
                    }
                });
            }
        });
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
                    if ui
                        .add_enabled(self.manage, egui::Button::new("Run setup wizard"))
                        .clicked()
                    {
                        self.message.clear();
                        self.setup_requested = true;
                    }
                    if action(ui, "Export diagnostics", false).clicked() {
                        *command = Action::Local(LocalAction::Diagnostics);
                    }
                    ui.label("Local report with renderer preferences, library size and frame limit. No filenames or account data.");
                });
                part(ui, "Language", |ui| {
                    language(ui, s);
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
                        &mut s.reduce_motion,
                        Settings::default().reduce_motion,
                        "Reduce animations",
                    );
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
                    crate::settings::setting_label(
                        ui,
                        "Main menu buttons",
                        &mut s.menu_stacked,
                        Settings::default().menu_stacked,
                    );
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut s.menu_stacked, false, "Side by side");
                        ui.selectable_value(&mut s.menu_stacked, true, "Stacked");
                    });
                    crate::settings::setting_label(
                        ui,
                        "Hold Escape to exit",
                        &mut s.exit_hold_ms,
                        Settings::default().exit_hold_ms,
                    );
                    ui.add(
                        egui::Slider::new(&mut s.exit_hold_ms, 0..=500)
                            .step_by(50.)
                            .custom_formatter(|ms, _| match ms as u16 {
                                0 => "Always ask".into(),
                                ms => format!("{ms} ms"),
                            }),
                    );
                });
                part(ui, "Song select", |ui| {
                    crate::settings::toggle_default(
                        ui,
                        &mut s.expand_all_groups,
                        false,
                        "Expand all groups in Song Select",
                    );
                    crate::settings::toggle_default(
                        ui,
                        &mut s.show_converted,
                        true,
                        "Show converted beatmaps by default",
                    );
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
                    looks(ui, &mut s.song_select);
                });
            }
            "Local profiles" => {
                ui.add_enabled_ui(self.manage && !self.busy, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("View profile and scores").clicked() {
                            *command = Action::PlayerProfile;
                        }
                        if ui.button("Speedrun").clicked() {
                            *command = Action::Speedrun;
                        }
                    });
                    if let Some(label) = &self.speedrun {
                        ui.colored_label(PINK, label);
                    }
                });
                self.details(ui, s, command);
                part(ui, "Profiles", |ui| {
                    subpart(ui, "CURRENT PROFILE");
                    ui.colored_label(PINK, self.profile_name());
                    ui.label("Each profile has its own scores, replays, settings and library link. Switching discards unapplied changes.");
                    ui.add_enabled_ui(self.manage && !self.busy, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.add(
                                egui::TextEdit::singleline(&mut self.rename)
                                    .desired_width(165.)
                                    .char_limit(32),
                            );
                            if ui
                                .add_enabled(
                                    !self.rename.trim().is_empty()
                                        && self.rename.trim() != self.profile_name(),
                                    egui::Button::new("Rename"),
                                )
                                .clicked()
                            {
                                *command =
                                    Action::Local(LocalAction::RenameProfile(self.rename.clone()));
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Country code");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.country)
                                    .hint_text("FR")
                                    .desired_width(40.)
                                    .char_limit(2),
                            );
                            if ui
                                .add_enabled(
                                    self.country != self.book.country,
                                    egui::Button::new("Save country"),
                                )
                                .clicked()
                            {
                                *command = Action::Local(LocalAction::ProfileEdit(Edit::Country(
                                    self.country.clone(),
                                )));
                            }
                        });
                        if ui.button("Choose profile picture…").clicked()
                            && let Some(path) = rfd::FileDialog::new()
                                .add_filter("Picture", &["png", "jpg", "jpeg"])
                                .pick_file()
                        {
                            *command = Action::Local(LocalAction::ProfilePicture(path));
                        }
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
                                .char_limit(32)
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
                        if ui
                            .add_enabled(
                                !self.name.trim().is_empty(),
                                egui::Button::new("Create without switching"),
                            )
                            .clicked()
                        {
                            *command = Action::Local(LocalAction::CreateTarget(self.name.clone()));
                        }
                        self.switch_rules(ui, s);
                    });
                    if !self.manage || self.busy {
                        ui.label("Available from the menu when no recording, comparison or import is running.");
                    }
                });
                part(ui, "Replays", |ui| {
                    if ui
                        .add_enabled(
                            self.manage,
                            egui::Button::new("Import local v2/v3 replays from a folder"),
                        )
                        .clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .set_title("Choose Ritsu v2/v3 replays")
                            .pick_folder()
                    {
                        *command = Action::Local(LocalAction::ImportReplays(path));
                    }
                    ui.label(
                        "Existing recordings are kept. Only Ritsu v2/v3 JSON files are imported.",
                    );
                    if action(ui, "Export top 50 by last score", false).clicked() {
                        *command = Action::Local(LocalAction::ExportTop);
                    }
                    if action(ui, "Export all replays", false).clicked() {
                        *command = Action::Local(LocalAction::ExportReplays);
                    }
                    ui.label("Creates a new export folder in this profile. Includes the latest saved Ritsu replay per difficulty.");
                });
                if self.manage
                    && !self.busy
                    && self
                        .profiles
                        .iter()
                        .any(|(id, _)| id != "local-001" && id != &self.active)
                {
                    part(ui, "Danger zone", |ui| {
                        ui.label("Archive an inactive profile. Its scores, settings and replays stay in the archived folder.");
                        for (id, name) in &self.profiles {
                            if id == "local-001" || id == &self.active {
                                continue;
                            }
                            if self.archive.as_ref() == Some(id) {
                                ui.colored_label(
                                    RED,
                                    format!("Remove {name} from the profile list?"),
                                );
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button("Cancel").clicked() {
                                        self.archive = None;
                                    }
                                    if ui.button("Confirm archive").clicked() {
                                        *command =
                                            Action::Local(LocalAction::ArchiveProfile(id.clone()));
                                        self.archive = None;
                                    }
                                });
                            } else if ui.button(format!("Archive {name}…")).clicked() {
                                self.archive = Some(id.clone());
                            }
                        }
                    });
                }
            }
            "Maintenance" => {
                part(ui, "Local data", |ui| {
                    ui.add_enabled_ui(self.manage && !self.busy, |ui| {
                        if action(ui, "Rebuild play statistics from saved scores", false).clicked()
                        {
                            *command = Action::Local(LocalAction::RebuildStatistics);
                        }
                        if action(ui, "Restore all hidden difficulties", false).clicked() {
                            *command = Action::Local(LocalAction::RestoreDifficulties);
                        }
                        if action(ui, "Restore hidden skins", false).clicked() {
                            *command = Action::Local(LocalAction::RestoreSkins);
                        }
                    });
                });
                part(ui, "Mod presets", |ui| {
                    ui.add_enabled_ui(self.manage && !self.busy, |ui| {
                        local_controls::presets(ui, command)
                    });
                });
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

/// One choice per file of `ritsu-lang`. Returns their codes and places.
pub(crate) fn language(ui: &mut Ui, s: &mut Settings) -> Vec<(&'static str, egui::Rect)> {
    let usual = Settings::default().language;
    crate::settings::setting_label(ui, "Language", &mut s.language, usual);
    let choices = ui
        .horizontal_wrapped(|ui| {
            let choice = |(code, name): (&'static str, &'static str)| {
                let shown = ui.selectable_label(s.language == code, name);
                if shown.clicked() {
                    s.language = code.into();
                }
                (code, shown.rect)
            };
            ritsu_lang::all().map(choice).collect()
        })
        .inner;
    ui.label("Only the main menu is translated so far. The rest stays in English.");
    choices
}

/// How Song Select shows its parts, outside the Stable preset.
pub(super) fn looks(ui: &mut Ui, look: &mut Look) {
    fn choice<T: PartialEq + Copy>(
        ui: &mut Ui,
        label: &'static str,
        value: &mut T,
        default: T,
        options: &[(T, &str)],
    ) {
        crate::settings::setting_label(ui, label, value, default);
        ui.horizontal_wrapped(|ui| {
            for &(option, name) in options {
                ui.selectable_value(value, option, name);
            }
        });
    }
    let default = Look::default();
    choice(
        ui,
        "Beatmap panels",
        &mut look.panels,
        default.panels,
        &[(Panels::Slanted, "Slanted"), (Panels::Classic, "Classic")],
    );
    choice(
        ui,
        "Beatmap stats",
        &mut look.stats,
        default.stats,
        &[
            (StatsView::Swap, "Swap places"),
            (StatsView::Keep, "Stay on top"),
            (StatsView::Open, "Always open"),
        ],
    );
    choice(
        ui,
        "Mod changes",
        &mut look.changes,
        default.changes,
        &[
            (Changes::Difference, "Difference"),
            (Changes::Both, "Before and after"),
            (Changes::Colour, "Colour only"),
        ],
    );
    choice(
        ui,
        "Your best",
        &mut look.best,
        default.best,
        &[
            (Best::Follow, "Follow score sort"),
            (Best::Accuracy, "Accuracy"),
            (Best::Pp, "PP"),
            (Best::Score, "Score"),
        ],
    );
    choice(
        ui,
        "Sort titles",
        &mut look.titles,
        default.titles,
        &[
            (Titles::Colour, "Colour"),
            (Titles::Panel, "Panel"),
            (Titles::Border, "Border"),
        ],
    );
    choice(
        ui,
        "Mod list",
        &mut look.mod_list,
        default.mod_list,
        &[
            (ModList::Detailed, "Detailed"),
            (ModList::Compact, "Compact"),
            (ModList::Tiles, "Tiles"),
        ],
    );
    choice(
        ui,
        "Mod badges",
        &mut look.mod_badges,
        default.mod_badges,
        &[
            (ModBadges::Both, "Icon and text"),
            (ModBadges::Icon, "Icon"),
            (ModBadges::Text, "Text"),
        ],
    );
    choice(
        ui,
        "Mod select hotkey style",
        &mut look.mod_keys,
        default.mod_keys,
        &[
            (ModKeys::Classic, "Classic"),
            (ModKeys::Sequential, "Sequential"),
        ],
    );
    crate::settings::toggle_default(
        ui,
        &mut look.mod_search,
        default.mod_search,
        "Automatically focus search text box in mod select",
    );
    crate::settings::toggle_default(
        ui,
        &mut look.mod_effects,
        default.mod_effects,
        "Show difficulty statistics in mod selection",
    );
}
