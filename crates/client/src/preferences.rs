//! The active profile, for the settings and the pages that show it.
use crate::theme::CYAN;
use egui::Ui;
use ritsu_contracts::{
    Settings,
    profiles::{Book, Summary},
};

#[derive(Default)]
pub(super) struct Local {
    pub manage: bool,
    pub setup_requested: bool,
    pub busy: bool,
    pub linked: bool,
    pub(crate) profiles: Vec<(String, String)>,
    pub(super) active: String,
    pub(crate) picture: Option<egui::ColorImage>,
    pub(crate) texture: Option<egui::TextureHandle>,
    pub(super) book: Book,
    pub(crate) summary: Summary,
    hit_accuracy: Option<f64>,
    pub(crate) speedrun: Option<String>,
    pub(crate) rename: String,
    pub(crate) country: String,
    pub(crate) archive: Option<String>,
    pub(crate) name: String,
    message: String,
}
pub fn choose_profile_image() -> Option<std::path::PathBuf> {
    rfd::FileDialog::new()
        .add_filter("Profile picture", &["png", "jpg", "jpeg"])
        .pick_file()
}
impl crate::Client {
    pub fn set_speedrun(&mut self, status: Option<String>) {
        self.settings.host.local.speedrun = status;
    }
    pub fn speedrun_label(&self) -> Option<&str> {
        self.settings.host.local.speedrun.as_deref()
    }
    /// The run of this profile, under the bar of every screen but its page.
    pub fn speedrun_note(&self, ctx: &egui::Context) {
        use ritsu_framework::ui::{Label, Panel, Region, colors::*};
        let Some(text) = self.speedrun_label() else {
            return;
        };
        if self.profile_open() || self.settings_open() {
            return;
        }
        let screen = ctx.screen_rect();
        let u = crate::song_select::unit(screen);
        let bar = crate::topbar::selection_height(ctx, Default::default());
        let label = Label::new(1.5 * u, TEXT).bold().tabular();
        let size = label.measure(ctx, text) + egui::vec2(3.2, 1.3) * u;
        let at = screen.center_top() + egui::vec2(0., bar + 1. * u + size.y * 0.5);
        let rect = egui::Rect::from_center_size(at, size);
        let p = &crate::screen_overlay(ctx);
        Panel::new(RAISED.gamma_multiply(0.94))
            .rounded(size.y * 0.5)
            .paint(p, Region::new(rect));
        label.at(p, at, egui::Align2::CENTER_CENTER, text);
    }
    pub fn player_avatar(&mut self, ctx: &egui::Context) -> Option<egui::TextureId> {
        let local = &mut self.settings.host.local;
        if let Some(pic) = local.picture.take() {
            local.texture =
                Some(ctx.load_texture("profile-picture", pic, egui::TextureOptions::LINEAR));
        }
        local.texture.as_ref().map(egui::TextureHandle::id)
    }
    pub fn player_list(&self) -> (&str, &[(String, String)]) {
        let local = &self.settings.host.local;
        (&local.active, &local.profiles)
    }
    pub fn can_leave_preferences(&mut self, current: &Settings) -> bool {
        self.settings.dismiss_for_replay(current)
    }

    pub fn set_profiles(&mut self, active: String, profiles: Vec<(String, String)>) {
        if self.settings.host.local.active != active {
            self.settings.other_profile();
        }
        let local = &mut self.settings.host.local;
        local.profiles = profiles;
        local.active = active;
        local.name.clear();
        local.rename = local.profile_name().to_owned();
        local.archive = None;
    }
    pub fn set_profile_picture(&mut self, picture: egui::ColorImage) {
        self.settings.host.local.picture = Some(picture);
        self.settings.host.local.texture = None;
    }
    pub fn set_profile_book(&mut self, book: Book) {
        let local = &mut self.settings.host.local;
        let previous_pp = local.summary.pp;
        let appended = book.plays.len() == local.book.plays.len() + 1;
        local.summary = book.summary();
        local.hit_accuracy = hit_accuracy(&book);
        self.scores
            .update(&book, appended, local.summary.pp - previous_pp);
        local.country = book.country.clone();
        local.book = book;
        if self.wants_ranked() {
            self.request_song_scores();
        }
    }
    pub fn total_hit_accuracy(&self) -> Option<f64> {
        self.settings.host.local.hit_accuracy
    }
    pub fn profile_summary(&self) -> (f64, f64, usize) {
        let local = &self.settings.host.local;
        (
            local.summary.pp,
            local.summary.accuracy,
            local.book.plays.len(),
        )
    }
    pub fn settings_message(&mut self, value: String) {
        self.notify(value.clone());
        self.settings.host.local.message = value;
    }
    pub fn select_settings_category(&mut self, name: &str) -> bool {
        self.settings.select_category(name)
    }
}
impl Local {
    /// Name of the profile in use.
    pub(crate) fn player(&self) -> &str {
        let mut all = self.profiles.iter();
        all.find(|(id, _)| *id == self.active)
            .map_or("Ritsu", |(_, name)| name)
    }
    pub fn profile_name(&self) -> &str {
        self.profiles
            .iter()
            .find(|(id, _)| id == &self.active)
            .map_or("Local", |(_, n)| n)
    }
    pub fn feedback(&self, ui: &mut Ui) {
        if !self.message.is_empty() {
            ui.colored_label(CYAN, &self.message);
        }
    }
}

fn hit_accuracy(book: &Book) -> Option<f64> {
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
