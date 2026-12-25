//! Adapted from FirstRunSetupOverlay. Shared folders are linked explicitly,
//! skins are indexed by path and scores stay local to each Rust profile.
use super::{Settings, SettingsPanel};
use crate::{
    action_button,
    library::{DataSourceDialog, path_label},
    theme::*,
};
use egui::{Context, RichText, Ui};
use ritsu_contracts::{Action, LocalAction, View};
use std::path::PathBuf;
use std::sync::Arc;

const STEPS: [&str; 5] = ["Library", "Display", "Beatmaps", "Skins", "Behaviour"];

pub(super) struct Wizard {
    first_run: bool,
    page: usize,
    source: DataSourceDialog,
    stable: Option<PathBuf>,
    draft: Settings,
}

/// Where osu!stable keeps its skins, when it is installed in its usual place.
pub fn stable_skins() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|dir| dir.join("osu!").join("Skins"))
        .filter(|dir| dir.is_dir())
}

impl SettingsPanel {
    pub(crate) fn begin_setup(&mut self, first_run: bool) {
        let Some(draft) = self.draft.as_deref() else {
            return;
        };
        let stable = stable_skins();
        self.wizard = Some(Wizard {
            first_run,
            page: 0,
            stable,
            source: DataSourceDialog::default(),
            draft: draft.clone(),
        });
    }

    pub(crate) fn show_setup(&mut self, ctx: &Context, view: &View<'_>) -> Option<Action> {
        let wizard = self.wizard.as_mut()?;
        let mut command = Action::None;
        let mut cancel = false;
        let mut finish = false;
        let response = egui::Modal::new(egui::Id::new("setup-wizard"))
            .frame(
                egui::Frame::popup(&ctx.style())
                    .fill(SURFACE)
                    .inner_margin(22)
                    .corner_radius(12.),
            )
            .show(ctx, |ui| {
                let w = (ctx.screen_rect().width() - 72.).clamp(190., 530.);
                ui.set_width(w);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("RITSU   /   SETUP")
                            .strong()
                            .size(13.)
                            .color(PINK),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{} / {}", wizard.page + 1, STEPS.len()))
                                .color(SECONDARY),
                        );
                    });
                });
                ui.add_space(6.);
                let (bar, _) = ui.allocate_exact_size(egui::vec2(w, 4.), egui::Sense::hover());
                let step = (w + 5.) / STEPS.len() as f32;
                for i in 0..STEPS.len() {
                    let r = egui::Rect::from_min_size(
                        bar.min + egui::vec2(i as f32 * step, 0.),
                        egui::vec2(step - 5., 4.),
                    );
                    ui.painter()
                        .rect_filled(r, 2., if i <= wizard.page { PINK } else { CONTROL });
                }
                ui.add_space(10.);
                ui.label(RichText::new(STEPS[wizard.page]).strong().size(26.));
                ui.add_space(6.);
                egui::ScrollArea::vertical()
                    .id_salt(("setup", wizard.page))
                    .max_height((ctx.screen_rect().height() - 225.).clamp(75., 390.))
                    .show(ui, |ui| {
                        ui.set_min_height((ctx.screen_rect().height() - 225.).clamp(75., 200.));
                        ui.set_max_width(w - 12.);
                        wizard.page_ui(ui, view, &mut command);
                        if wizard.page == 3 {
                            self.local.feedback(ui);
                        }
                        if let Some(message) = view.error {
                            ui.colored_label(RED, message);
                        }
                    });
                ui.add_space(12.);
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .button(if wizard.first_run { "Skip" } else { "Cancel" })
                        .clicked()
                    {
                        cancel = true;
                    }
                    if wizard.page > 0 && ui.button("Back").clicked() {
                        wizard.page -= 1;
                    }
                    let last = wizard.page == STEPS.len() - 1;
                    let label = if last {
                        if wizard.first_run {
                            "Finish"
                        } else {
                            "Return to settings"
                        }
                    } else if wizard.page == 0 {
                        "Keep library and continue"
                    } else {
                        "Continue"
                    };
                    let next = ui
                        .add_enabled_ui(!view.lazer_busy, |ui| action_button(ui, label, true))
                        .inner;
                    let enter = !ctx.wants_keyboard_input()
                        && !view.lazer_busy
                        && ctx
                            .input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
                    if (next || enter) && matches!(command, Action::None) {
                        if last {
                            finish = true;
                        } else {
                            wizard.page += 1;
                        }
                    }
                });
            });
        if cancel || response.should_close() || finish {
            let wizard = self.wizard.take().unwrap();
            if wizard.first_run {
                self.draft = None;
                if finish {
                    command = Action::Settings(wizard.draft);
                }
            } else if finish {
                self.draft = Some(Arc::new(wizard.draft));
                self.select_category("Appearance");
            }
            ctx.request_repaint();
        }
        Some(command)
    }
}

impl Wizard {
    fn page_ui(&mut self, ui: &mut Ui, view: &View<'_>, command: &mut Action) {
        let draft = &mut self.draft;
        match self.page {
            0 => {
                if let Some(path) = view.lazer_linked {
                    ui.colored_label(LIME, "Linked to osu!lazer");
                    path_label(ui, path);
                } else {
                    ui.strong("Local library");
                }
                ui.label("Use music and beatmaps directly from a shared osu!lazer folder. Ritsu reads it without modifying it. Your scores and replays stay separate.");
                ui.add_space(5.);
                ui.colored_label(SECONDARY,"Linking and disconnecting take effect immediately. Disconnecting restores the local library.");
                if view.lazer_busy {
                    ui.spinner();
                    ui.label("Reading library…");
                } else {
                    self.source.source_actions(ui, view, command);
                }
            }
            1 => {
                ui.label("Choose a comfortable interface size.");
                ui.add_space(10.);
                ui.add(
                    egui::Slider::new(&mut draft.ui_scale, 0.75..=1.5)
                        .step_by(0.05)
                        .suffix("×"),
                );
                ui.add_space(16.);
                ui.label(RichText::new("Sample text").size(18. * draft.ui_scale));
                ritsu_framework::ui::controls::checkbox(ui, &mut draft.fullscreen, "Fullscreen");
            }
            2 => {
                ui.strong(format!("{} beatmaps in your library", view.maps.len()));
                if view.lazer_linked.is_some() {
                    ui.label("Your linked library is ready. Go back to switch to local beatmaps.");
                } else {
                    ui.label("Choose a folder of extracted beatmaps, or keep the current library. Changing this folder takes effect immediately.");
                    if action_button(ui, "Choose beatmap folder…", false)
                        && let Some(path) = rfd::FileDialog::new()
                            .set_title("Choose a beatmap folder")
                            .pick_folder()
                    {
                        *command = Action::Folder(path);
                    }
                }
                ritsu_framework::ui::controls::checkbox(
                    ui,
                    &mut draft.random_sets,
                    "Random selects a beatmap set",
                );
            }
            3 => {
                ui.label("Add skins from osu!stable to Current skin and the Skin Workshop.");
                ui.colored_label(SECONDARY, "Only file paths are saved. No copies, score imports or changes to your active skin.");
                ui.add_space(8.);
                if let Some(path) = &self.stable {
                    path_label(ui, path);
                } else {
                    ui.label("Choose the osu! folder or the Skins folder containing your skins.");
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Choose folder…").clicked()
                        && let Some(path) = rfd::FileDialog::new()
                            .set_title("Choose the osu!stable installation or Skins folder")
                            .pick_folder()
                    {
                        self.stable = Some(path);
                    }
                    if let Some(path) = &self.stable
                        && action_button(ui, "Add skins now", true)
                    {
                        *command = Action::Local(LocalAction::IndexSkins(path.clone()));
                    }
                });
                ui.add_space(5.);
                ui.colored_label(
                    SECONDARY,
                    "This list updates immediately, even if you leave setup.",
                );
            }
            _ => {
                ui.label("Choose the look and behaviour of Song Select.");
                ui.horizontal_wrapped(|ui| {
                    for label in ["Lazer", "Stable"] {
                        if ui
                            .selectable_label(draft.interface.preset().label() == label, label)
                            .clicked()
                        {
                            draft.interface.select(label);
                        }
                    }
                });
                ritsu_framework::ui::controls::checkbox(
                    ui,
                    &mut draft.menu_motion,
                    "Menu animations",
                );
                ritsu_framework::ui::controls::checkbox(
                    ui,
                    &mut draft.reduce_motion,
                    "Reduce animations",
                );
                ritsu_framework::ui::controls::checkbox(
                    ui,
                    &mut draft.menu_parallax,
                    "Menu parallax",
                );
                ritsu_framework::ui::controls::checkbox(
                    ui,
                    &mut draft.numbers,
                    "Show hit circle numbers",
                );
                ui.add_space(10.);
                ui.colored_label(
                    SECONDARY,
                    if self.first_run {
                        "Finish saves these preferences. Choose your skin under Appearance in Settings."
                    } else {
                        "Choose your skin next in Appearance. Use Apply to save these preferences."
                    },
                );
            }
        }
    }
}
