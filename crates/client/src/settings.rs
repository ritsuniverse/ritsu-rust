use crate::theme::*;
use egui::{Context, RichText, Ui};
use ritsu_contracts::{Action, Settings};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
enum Category {
    #[default]
    Controls,
    Gameplay,
    Audio,
    Display,
}

impl Category {
    fn title(self) -> &'static str {
        match self {
            Self::Controls => "Controls",
            Self::Gameplay => "Gameplay",
            Self::Audio => "Audio",
            Self::Display => "Display",
        }
    }
}

#[derive(Default)]
pub(super) struct SettingsPanel {
    draft: Option<Settings>,
    category: Category,
}

impl SettingsPanel {
    pub fn open(&mut self, current: &Settings) {
        self.draft = Some(current.clone());
    }

    pub fn is_open(&self) -> bool {
        self.draft.is_some()
    }

    pub fn show(&mut self, ctx: &Context, current: &Settings) -> Action {
        let Some(draft) = self.draft.as_mut() else {
            return Action::None;
        };
        let mut close = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        let mut apply = false;
        egui::TopBottomPanel::top("settings_title")
            .frame(egui::Frame::NONE.fill(RAISED).inner_margin(16))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("ritsu.").size(30.0).strong().color(PINK));
                    ui.separator();
                    ui.label(RichText::new("Settings").size(24.0).strong());
                });
            });
        egui::TopBottomPanel::bottom("settings_actions")
            .frame(egui::Frame::NONE.fill(RAISED).inner_margin(12))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    close |= action(ui, "Back", false).clicked();
                    if action(ui, "Reset defaults", false).clicked() {
                        *draft = Settings::default();
                    }
                    apply = action(ui, "Apply", true).clicked();
                    if draft != current {
                        ui.colored_label(PINK, "Unsaved changes");
                    }
                });
            });

        let narrow = ctx.screen_rect().width() < 660.0;
        if narrow {
            egui::TopBottomPanel::top("settings_tabs")
                .frame(egui::Frame::NONE.fill(SURFACE).inner_margin(12))
                .show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for category in [
                            Category::Controls,
                            Category::Gameplay,
                            Category::Audio,
                            Category::Display,
                        ] {
                            category_button(ui, &mut self.category, category);
                        }
                    });
                });
        } else {
            egui::SidePanel::left("settings_nav")
                .exact_width(206.0)
                .resizable(false)
                .frame(egui::Frame::NONE.fill(SURFACE).inner_margin(18))
                .show(ctx, |ui| {
                    subpart(ui, "GAME");
                    category_button(ui, &mut self.category, Category::Controls);
                    category_button(ui, &mut self.category, Category::Gameplay);
                    ui.add_space(16.0);
                    subpart(ui, "LOOK & SOUND");
                    category_button(ui, &mut self.category, Category::Audio);
                    ui.add_space(16.0);
                    subpart(ui, "SYSTEM");
                    category_button(ui, &mut self.category, Category::Display);
                });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(16))
            .show(ctx, |ui| {
                backdrop(ui.painter(), ui.max_rect().expand(16.0));
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.set_max_width(720.0);
                    ui.label(RichText::new(self.category.title()).size(30.0).strong());
                    ui.add_space(12.0);
                    match self.category {
                        Category::Controls => controls(ui, draft),
                        Category::Gameplay => gameplay(ui, draft),
                        Category::Audio => audio(ui, draft),
                        Category::Display => display(ui, draft),
                    }
                });
            });
        if apply {
            return Action::Settings(self.draft.take().unwrap());
        }
        if close {
            self.draft = None;
        }
        Action::None
    }
}

fn category_button(ui: &mut Ui, current: &mut Category, category: Category) {
    if ui
        .selectable_label(
            *current == category,
            RichText::new(category.title()).size(16.0),
        )
        .clicked()
    {
        *current = category;
    }
}

fn part(ui: &mut Ui, title: &str, content: impl FnOnce(&mut Ui)) {
    ui.label(RichText::new(title).size(21.0).strong());
    egui::Frame::NONE
        .fill(SURFACE)
        .corner_radius(6)
        .inner_margin(16)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui);
        });
    ui.add_space(18.0);
}

fn subpart(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).size(12.0).strong().color(SECONDARY));
}

fn key_choices(other: char) -> impl Iterator<Item = char> {
    ('A'..='Z').filter(move |key| *key != 'R' && *key != other)
}

fn controls(ui: &mut Ui, settings: &mut Settings) {
    part(ui, "Hit bindings", |ui| {
        subpart(ui, "KEYBOARD");
        for index in 0..2 {
            ui.horizontal(|ui| {
                ui.label(format!("Hit {}", index + 1));
                let other = settings.keys[1 - index];
                egui::ComboBox::from_id_salt(("hit_key", index))
                    .selected_text(settings.keys[index].to_string())
                    .show_ui(ui, |ui| {
                        for key in key_choices(other) {
                            ui.selectable_value(&mut settings.keys[index], key, key.to_string());
                        }
                    });
            });
        }
        ui.add_space(10.0);
        subpart(ui, "MOUSE");
        ui.checkbox(&mut settings.mouse_buttons, "Use mouse buttons to hit");
        ui.label("Sensitivity");
        ui.add(
            egui::Slider::new(&mut settings.sensitivity, 0.25..=3.0)
                .step_by(0.05)
                .suffix("×"),
        );
    });
}

fn gameplay(ui: &mut Ui, settings: &mut Settings) {
    part(ui, "Timing", |ui| {
        subpart(ui, "OFFSET");
        ui.label("Universal offset");
        ui.colored_label(
            SECONDARY,
            "A positive offset delays hit objects relative to the music.",
        );
        ui.add(egui::Slider::new(&mut settings.offset_ms, -300..=300).suffix(" ms"));
    });
    part(ui, "Playfield", |ui| {
        subpart(ui, "APPEARANCE");
        ui.label("Background dim");
        ui.add(
            egui::Slider::new(&mut settings.dim, 0.0..=1.0)
                .step_by(0.05)
                .custom_formatter(percent)
                .custom_parser(parse_percent),
        );
        ui.label("Cursor size");
        ui.add(
            egui::Slider::new(&mut settings.cursor_scale, 0.5..=2.0)
                .step_by(0.1)
                .suffix("×"),
        );
    });
}

fn percent(value: f64, _: std::ops::RangeInclusive<usize>) -> String {
    format!("{:.0}%", value * 100.0)
}

fn parse_percent(value: &str) -> Option<f64> {
    Some(
        value
            .trim()
            .trim_end_matches('%')
            .trim()
            .parse::<f64>()
            .ok()?
            / 100.0,
    )
}

fn audio(ui: &mut Ui, settings: &mut Settings) {
    part(ui, "Volume", |ui| {
        subpart(ui, "MIXER");
        ui.label("Music");
        ui.add(
            egui::Slider::new(&mut settings.music, 0.0..=1.0)
                .step_by(0.01)
                .custom_formatter(percent)
                .custom_parser(parse_percent),
        );
        ui.label("Effects");
        ui.add(
            egui::Slider::new(&mut settings.effects, 0.0..=1.0)
                .step_by(0.01)
                .custom_formatter(percent)
                .custom_parser(parse_percent),
        );
    });
}

fn display(ui: &mut Ui, settings: &mut Settings) {
    part(ui, "Screen", |ui| {
        subpart(ui, "WINDOW");
        ui.checkbox(&mut settings.fullscreen, "Fullscreen");
    });
    part(ui, "Frame rate", |ui| {
        subpart(ui, "PERFORMANCE");
        if !settings.vsync {
            ui.horizontal_wrapped(|ui| {
                ui.label("Frame rate limit");
                egui::ComboBox::from_id_salt("fps_limit")
                    .selected_text(fps_label(settings.fps))
                    .show_ui(ui, |ui| {
                        for fps in [30, 60, 120, 144, 165, 240, 360, 480, 1000, 0] {
                            ui.selectable_value(&mut settings.fps, fps, fps_label(fps));
                        }
                    });
            });
        }
        ui.checkbox(&mut settings.vsync, "Vertical sync");
        ui.colored_label(SECONDARY, "Vertical sync requires restarting Ritsu.");
    });
}

fn fps_label(fps: u32) -> String {
    if fps == 0 {
        "Unlimited".into()
    } else {
        format!("{fps} FPS")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bindings_exclude_retry_and_duplicate_keys() {
        let choices: Vec<_> = key_choices('X').collect();
        assert_eq!(choices.len(), 24);
        assert!(!choices.contains(&'R'));
        assert!(!choices.contains(&'X'));
    }

    #[test]
    fn percentages_round_trip_in_editable_sliders() {
        assert_eq!(parse_percent("50%"), Some(0.5));
        assert_eq!(parse_percent("22"), Some(0.22));
        assert_eq!(percent(0.78, 0..=2), "78%");
        assert_eq!(parse_percent("no"), None);
    }

    #[test]
    fn settings_render_at_supported_sizes_and_escape_discards_draft() {
        for size in [egui::vec2(1280.0, 720.0), egui::vec2(420.0, 720.0)] {
            let context = Context::default();
            let current = Settings::default();
            let mut panel = SettingsPanel::default();
            panel.open(&current);
            for category in [
                Category::Controls,
                Category::Gameplay,
                Category::Audio,
                Category::Display,
            ] {
                panel.category = category;
                let output = context.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                        ..Default::default()
                    },
                    |ctx| assert!(matches!(panel.show(ctx, &current), Action::None)),
                );
                assert!(!output.shapes.is_empty());
            }
            panel.draft.as_mut().unwrap().mouse_buttons = !current.mouse_buttons;
            let _ = context.run(
                egui::RawInput {
                    events: vec![egui::Event::Key {
                        key: egui::Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    }],
                    ..Default::default()
                },
                |ctx| assert!(matches!(panel.show(ctx, &current), Action::None)),
            );
            assert!(!panel.is_open());
        }
    }
}
