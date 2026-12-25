use super::{form, form::Tone, part, setting_label, subpart};
use crate::theme::SECONDARY;
use egui::Ui;
use ritsu_contracts::{
    Action, MAX_PRECALC_WORKERS, PrecalcAction, PrecalcMode, PrecalcStatus, Settings,
};

pub(super) fn show(
    ui: &mut Ui,
    draft: &mut Settings,
    current: &Settings,
    status: &PrecalcStatus,
    confirm: &mut bool,
    command: &mut Action,
) {
    part(ui, "Max PP", |ui| {
        let label = |mode| match mode {
            PrecalcMode::Active => "Active mods only",
            PrecalcMode::Auto => "Automatic · 8 combinations",
            PrecalcMode::Full => "Full grid · 36 combinations",
        };
        let row = form::dropdown(
            ui,
            "Background precalculation",
            label(draft.precalc_mode),
            |ui| {
                for mode in [PrecalcMode::Active, PrecalcMode::Auto, PrecalcMode::Full] {
                    if form::option(ui, label(mode), "", mode == draft.precalc_mode, false) {
                        draft.precalc_mode = mode;
                    }
                }
            },
        );
        if draft.precalc_mode != PrecalcMode::default()
            && form::revert(ui, row, "Background precalculation")
        {
            draft.precalc_mode = PrecalcMode::default();
        }
        setting_label(ui, "Workers", &mut draft.precalc_workers, 0);
        ui.add(
            egui::Slider::new(&mut draft.precalc_workers, 0..=MAX_PRECALC_WORKERS)
                .custom_formatter(|n, _| {
                    if n == 0. {
                        "Auto".to_owned()
                    } else {
                        format!("{n:.0}")
                    }
                }),
        );
        if (draft.precalc_mode, draft.precalc_workers)
            != (current.precalc_mode, current.precalc_workers)
        {
            ui.colored_label(SECONDARY, "Choose Apply to save the mode and worker count. The buttons below act immediately.");
        }

        subpart(ui, "Precalculation");
        if status.total > 0 {
            ui.add(
                egui::ProgressBar::new(status.done as f32 / status.total as f32)
                    .text(format!("{} / {}", status.done, status.total)),
            );
        }
        if status.workers > 0 {
            ui.label(format!("Workers in use · {}", status.workers));
        }
        if !status.message.is_empty() {
            ui.label(&status.message);
        }
        let (button, action) = if status.paused {
            ("Resume precalculation", PrecalcAction::Resume)
        } else if status.running {
            ("Pause precalculation", PrecalcAction::Pause)
        } else {
            ("Precalculate full Max PP grid", PrecalcAction::Start)
        };
        if form::buttons(ui, &[(button, Tone::Main, None)]).is_some() {
            *confirm = false;
            *command = Action::Precalc(action);
        }
        ui.colored_label(
            SECONDARY,
            "Active mods still update while precalculation is paused.",
        );
        if status.running && !status.paused {
            *confirm = false;
            ui.colored_label(SECONDARY, "Pause precalculation to clear the cache.");
        } else if *confirm {
            ui.label("Clear cached ratings and Max PP? Your beatmaps and scores will stay intact.");
            match form::buttons(
                ui,
                &[
                    ("Cancel", Tone::Plain, None),
                    ("Clear cache", Tone::Danger, None),
                ],
            ) {
                Some(1) => {
                    *confirm = false;
                    *command = Action::Precalc(PrecalcAction::Clear);
                }
                Some(_) => *confirm = false,
                None => {}
            }
        } else if form::buttons(ui, &[("Clear Max PP cache…", Tone::Danger, None)]).is_some() {
            *confirm = true;
        }
    });
}
