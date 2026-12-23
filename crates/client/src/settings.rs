use crate::theme::*;
use egui::{Context, RichText, Ui};
use ritsu_contracts::{Action, Performance, Settings};
use ritsu_contracts::{CaptureMode, ProfileAction, ProfileStatus};
use ritsu_framework::keyboard;

include!("settings_catalog.rs");
#[derive(Default)]
pub(super) struct SettingsPanel {
    draft: Option<Settings>,
    search: String,
    pub skin: String,
    pub manage: bool,
    pub can_manage: bool,
    pub status: ProfileStatus,
    pub gpu: bool,
    bench_repeat: bool,
    bench_selected: bool,
    bench_recorded: bool,
    category: Category,
    binding: Option<usize>,
    binding_error: Option<&'static str>,
}

impl SettingsPanel {
    pub fn open(&mut self, current: &Settings) {
        self.search.clear();
        self.draft = Some(current.clone());
        self.binding = None;
        self.binding_error = None;
    }

    pub fn is_open(&self) -> bool {
        self.draft.is_some()
    }

    pub fn show(&mut self, ctx: &Context, current: &Settings) -> Action {
        let Some(draft) = self.draft.as_mut() else {
            return Action::None;
        };
        let escape = ctx.input(|input| {
            input.events.iter().any(|e| {
                matches!(
                    e,
                    egui::Event::Key {
                        key: egui::Key::Escape,
                        pressed: true,
                        repeat: false,
                        ..
                    }
                )
            })
        });
        let mut close = escape && self.binding.is_none();
        if let Some(index) = self.binding {
            if !ctx.input(|i| i.focused) {
                self.binding = None;
            } else if let Some(key) = keyboard::take().or_else(|| {
                ctx.input(|i| {
                    i.events.iter().find_map(|e| match e {
                        egui::Event::Key {
                            key,
                            pressed: true,
                            repeat: false,
                            ..
                        } => keyboard::fallback(*key),
                        _ => None,
                    })
                })
            }) {
                ctx.input_mut(|i| {
                    i.events
                        .retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_)))
                });
                match binding_key(key, draft.keys[1 - index]) {
                    Ok(key) => {
                        draft.keys[index] = key;
                        self.binding = None;
                        self.binding_error = None;
                    }
                    Err(error) => self.binding_error = Some(error),
                }
            }
        }
        let mut apply = false;
        egui::TopBottomPanel::top("settings_title")
            .frame(egui::Frame::NONE.fill(RAISED).inner_margin(16))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("ritsu.").size(30.0).strong().color(PINK));
                    ui.separator();
                    ui.label(RichText::new("Settings").size(24.0).strong());
                    ui.add_enabled(
                        self.binding.is_none(),
                        egui::TextEdit::singleline(&mut self.search)
                            .hint_text("Search settings")
                            .desired_width(ui.available_width().min(360.)),
                    );
                });
            });
        egui::TopBottomPanel::bottom("settings_actions")
            .frame(egui::Frame::NONE.fill(RAISED).inner_margin(12))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    close |= action(ui, "Back", false).clicked();
                    if action(ui, "Reset defaults", false).clicked() {
                        *draft = Settings::default();
                        self.binding = None;
                        self.binding_error = None;
                    }
                    apply = action(ui, "Apply", true).clicked();
                    if draft != current {
                        ui.colored_label(PINK, "Unsaved changes");
                    }
                });
            });

        let query = self.search.trim().to_lowercase();
        let matches = |c: &Category| c.matches(&query);
        let first = Category::ALL.iter().copied().find(matches);
        if !matches(&self.category)
            && let Some(next) = first
        {
            self.category = next;
        }
        let selected = self.category.title();
        let mut nav = |ui: &mut Ui| {
            let mut last = "";
            for c in Category::ALL.iter().copied().filter(matches) {
                let group = c.info().0;
                if group != last {
                    ui.add_space(10.);
                    subpart(ui, group);
                    last = group;
                }
                category_button(ui, &mut self.category, c);
            }
        };
        if ctx.screen_rect().width() < 660. {
            egui::TopBottomPanel::top("settings_tabs").show(ctx, |ui| {
                egui::ComboBox::from_id_salt("setting pages")
                    .selected_text(selected)
                    .show_ui(ui, &mut nav);
            });
        } else {
            egui::SidePanel::left("settings_nav")
                .exact_width(206.)
                .resizable(false)
                .frame(egui::Frame::NONE.fill(SURFACE).inner_margin(16))
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("sections")
                        .show(ui, &mut nav);
                });
        }
        if self.category != Category::Controls {
            self.binding = None;
            self.binding_error = None;
        }
        let mut command = Action::None;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(16))
            .show(ctx, |ui| {
                backdrop(ui.painter(), ui.max_rect().expand(16.0));
                egui::ScrollArea::vertical()
                    .id_salt(("settings", self.category, &query))
                    .show(ui, |ui| {
                        if first.is_none() {
                            ui.label("No matching settings");
                            return;
                        }
                        ui.set_max_width(720.0);
                        ui.label(RichText::new(self.category.title()).size(30.0).strong());
                        ui.add_space(12.0);
                        match self.category {
                            Category::Controls => {
                                controls(ui, draft, &mut self.binding, &mut self.binding_error)
                            }
                            Category::Gameplay => gameplay(ui, draft),
                            Category::Audio => audio(ui, draft),
                            Category::Display => display(ui, draft),
                            Category::Debug => {
                                diagnostics(ui, &self.status, &mut self.gpu, &mut command);
                                if cfg!(windows) {
                                    part(ui, "Renderer benchmark", |ui| {
                                        subpart(ui, "VULKAN / DIRECTX 12");
                                        ui.label("The same replay runs in separate fullscreen windows, uncapped and silent. Esc cancels the comparison.");
                                        if self.status.comparing {
                                            if action(ui, "Cancel comparison", false).clicked() {
                                                command = Action::Profile(ProfileAction::CancelComparison);
                                            }
                                        } else {
                                            ui.add_enabled_ui(self.status.active.is_none() && !self.status.exporting, |ui| {
                                                self.bench_selected &= self.status.map_available;
                                                ui.add_enabled(self.status.map_available, egui::Checkbox::new(&mut self.bench_selected, "Use selected difficulty"));
                                                if self.bench_selected {
                                                    ui.add_enabled(self.status.replay_available, egui::Checkbox::new(&mut self.bench_recorded, "Use last local replay"));
                                                    if !self.status.replay_available || !self.bench_recorded {
                                                        ui.colored_label(SECONDARY, "Inputs will be generated from the map.");
                                                    }
                                                } else {
                                                    ui.colored_label(SECONDARY, "First Light / Pulse · about 35 s for two runs");
                                                }
                                                ui.checkbox(&mut self.bench_repeat, "Repeat in reverse order (4 runs)");
                                                ui.checkbox(&mut self.gpu, "Include NVIDIA samples (GPU 0)");
                                                if action(ui, "Compare renderers", true).clicked() {
                                                    command = Action::Profile(ProfileAction::Compare {
                                                        selected: self.bench_selected,
                                                        recorded: self.bench_recorded && self.status.replay_available,
                                                        repeat: self.bench_repeat,
                                                        gpu: self.gpu,
                                                    });
                                                }
                                            });
                                        }
                                        if !self.status.comparison_message.is_empty() {
                                            ui.label(&self.status.comparison_message);
                                        }
                                        if action(ui, "Open benchmark folder", false).clicked() {
                                            command = Action::Profile(ProfileAction::OpenComparison);
                                        }
                                    });
                                }
                            }
                            Category::Osu => part(ui, "Playfield", |ui| {
                                ui.checkbox(&mut draft.snake_in, "Snaking in sliders");
                                ui.checkbox(&mut draft.snake_out, "Snaking out sliders");
                                ui.checkbox(&mut draft.trail, "Cursor trail");
                                ui.checkbox(&mut draft.hit_animations, "Hit animations");
                                ui.checkbox(&mut draft.playfield_border, "Show playfield border");
                            }),
                            Category::Library => part(ui, "Data folders", |ui| {
                                ui.add_enabled_ui(self.can_manage, |ui| {
                                    if ui.button("Manage Ritsu data source").clicked() {
                                        self.manage = true;
                                    }
                                });
                                if !self.can_manage {
                                    ui.label("Available from song select");
                                }
                            }),
                            Category::Appearance => part(ui, "Current skin", |ui| {
                                ui.colored_label(
                                    PINK,
                                    if self.skin.is_empty() {
                                        "Built-in Argon"
                                    } else {
                                        &self.skin
                                    },
                                );
                                if self.can_manage && ui.add_enabled(self.status.map_available, egui::Button::new("Open workshop")).clicked() {
                                    command = Action::Workshop;
                                }
                                ui.checkbox(&mut draft.numbers, "Show hit circle numbers");
                                ui.label("Skin changes take effect immediately.");
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button("Choose .osk archive").clicked()
                                        && let Some(path) = rfd::FileDialog::new()
                                            .add_filter("osu! skin", &["osk", "zip"])
                                            .pick_file()
                                    {
                                        command = Action::Skin(Some(path));
                                    }
                                    if ui.button("Choose skin folder").clicked()
                                        && let Some(path) = rfd::FileDialog::new().pick_folder()
                                    {
                                        command = Action::Skin(Some(path));
                                    }
                                    if !self.skin.is_empty()
                                        && ui.button("Use built-in Argon").clicked()
                                    {
                                        command = Action::Skin(None);
                                    }
                                });
                            }),
                            _ => {}
                        }
                        let mut header = false;
                        for &(title, rows) in self.category.info().3 {
                            let all = query.is_empty()
                                || self.category.title().to_lowercase().contains(&query)
                                || title.to_lowercase().contains(&query);
                            let mut rows = rows
                                .iter()
                                .filter(|r| all || r.to_lowercase().contains(&query))
                                .peekable();
                            if rows.peek().is_none() {
                                continue;
                            }
                            if !header {
                                subpart(ui, "UNAVAILABLE IN RITSU RUST");
                                ui.add_space(8.);
                                header = true;
                            }
                            part(ui, title, |ui| {
                                for &row in rows {
                                    ui.add_enabled(false, egui::Label::new(row).wrap());
                                    ui.add_space(4.);
                                }
                            });
                        }
                    });
            });
        keyboard::arm(self.binding.is_some() && !apply && !close);
        if matches!(command, Action::Workshop) {
            self.draft = None;
            return command;
        }
        if apply {
            return Action::Settings(self.draft.take().unwrap());
        }
        if close {
            self.draft = None;
        }
        command
    }
}

fn diagnostics(ui: &mut Ui, status: &ProfileStatus, gpu: &mut bool, command: &mut Action) {
    part(ui, "Frame profiler", |ui| {
        subpart(ui, "LOCAL RECORDING");
        ui.label("Draw calls, triangles and GPU pass timings (where supported) are included.");
        ui.label("Start here, then choose Back to play. Ctrl + Shift + F11 stops a recording or starts a 30 s capture.");
        if status.comparing {
            ui.label("Renderer benchmark running");
        } else if let Some(mode) = status.active {
            let elapsed = status.seconds;
            ui.label(format!(
                "{mode:?}   ·   {:02}:{:02}:{:02}",
                elapsed / 3600,
                elapsed / 60 % 60,
                elapsed % 60
            ));
            let stop = if mode == CaptureMode::Continuous {
                ui.label("The report is saved every minute and on exit. Recording stops after 2 h or 2 GiB.");
                "Stop continuous recording"
            } else {
                "Stop and save"
            };
            if action(ui, stop, true).clicked() {
                *command = Action::Profile(ProfileAction::Stop);
            }
        } else if status.exporting {
            ui.label("Saving report…");
        } else {
            if cfg!(windows) {
                ui.checkbox(
                    gpu,
                    "Sample NVIDIA clocks, power, load, temperature and limits",
                );
            }
            ui.horizontal_wrapped(|ui| {
                for (mode, label) in [
                    (CaptureMode::Continuous, "Start continuous recording"),
                    (CaptureMode::Timed, "Capture 30 s"),
                    (CaptureMode::Spikes, "Spikes only"),
                ] {
                    if action(ui, label, mode == CaptureMode::Continuous).clicked() {
                        *command = Action::Profile(ProfileAction::Start(mode, *gpu));
                    }
                }
            });
        }
        ui.colored_label(SECONDARY,"Spikes only keeps frames of 8 ms or more and 10 ms of context on each side. All modes include per-second statistics.");
        ui.add_space(12.);
        subpart(ui, "REPORTS");
        ui.label("Open report.html in a recording folder. Captures contain map and skin names, never individual keys.");
        if !status.message.is_empty() {
            ui.label(&status.message);
        }
        if cfg!(windows) && action(ui, "Open profiles folder", false).clicked() {
            *command = Action::Profile(ProfileAction::Open);
        }
    });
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

fn binding_key(code: u16, other: u16) -> Result<u16, &'static str> {
    if code == other {
        return Err("This key is already assigned to the other hit.");
    }
    Ok(code)
}

fn controls(
    ui: &mut Ui,
    settings: &mut Settings,
    binding: &mut Option<usize>,
    error: &mut Option<&'static str>,
) {
    part(ui, "Hit bindings", |ui| {
        subpart(ui, "KEYBOARD");
        ui.label(RichText::new("Click a binding, then press a key.").color(SECONDARY));
        for (index, key) in settings.keys.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("Hit {}", index + 1));
                let selected = *binding == Some(index);
                let label = if selected {
                    "Press a key…".into()
                } else {
                    keyboard::label(*key)
                };
                if ui
                    .add_sized(
                        [128., 32.],
                        egui::Button::new(RichText::new(label).strong().color(if selected {
                            BACKGROUND
                        } else {
                            TEXT
                        }))
                        .fill(if selected { PINK } else { CONTROL }),
                    )
                    .on_hover_text("Click, then press a key")
                    .clicked()
                {
                    *binding = Some(index);
                    *error = None;
                }
            });
        }
        if binding.is_some() {
            if ui.button("Cancel binding").clicked() {
                *binding = None;
                *error = None;
            }
            if let Some(message) = *error {
                ui.colored_label(PINK, message);
            }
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
    part(ui, "Key debounce (anti-chatter)", |ui| {
        ui.checkbox(
            &mut settings.key_debounce,
            "Filter double-taps (rapid trigger / chatter)",
        );
        ui.add_enabled_ui(settings.key_debounce, |ui| {
            ui.label("Threshold");
            ui.add(egui::Slider::new(&mut settings.key_debounce_ms, 1..=50).suffix(" ms"));
        });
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
        ui.label("Background blur");
        ui.add(
            egui::Slider::new(&mut settings.blur, 0.0..=1.0)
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
    part(ui, "Beatmap", |ui| {
        ui.checkbox(&mut settings.beatmap_colours, "Beatmap colours");
        ui.label("Combo colour normalisation");
        ui.add(
            egui::Slider::new(&mut settings.combo_normalisation, 0.0..=1.0)
                .custom_formatter(percent)
                .custom_parser(parse_percent),
        );
        ui.checkbox(&mut settings.beatmap_hitsounds, "Beatmap hitsounds");
        ui.label("Hitsound volume");
        ui.add(
            egui::Slider::new(&mut settings.hitsound_volume, 0.0..=1.0)
                .custom_formatter(percent)
                .custom_parser(parse_percent),
        );
    });
    part(ui, "HUD", |ui| {
        ui.checkbox(&mut settings.show_hud, "Show gameplay HUD");
        ui.add_enabled(
            settings.show_hud,
            egui::Checkbox::new(
                &mut settings.progress_above_skin,
                "Show circular progress above legacy skin artwork",
            ),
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
        use ritsu_contracts::RendererPreference::*;
        ui.label(format!(
            "Renderer   ·   wgpu / {}",
            ritsu_framework::render::active_backend()
        ));
        egui::ComboBox::from_id_salt("render_backend")
            .selected_text(settings.renderer.label())
            .show_ui(ui, |ui| {
                for api in [Automatic, Vulkan, DirectX12] {
                    if (api == DirectX12 && !cfg!(windows))
                        || (api == Vulkan && cfg!(target_os = "macos"))
                    {
                        continue;
                    }
                    ui.selectable_value(&mut settings.renderer, api, api.label());
                }
                if cfg!(windows) {
                    ui.add_enabled(false, egui::Label::new("DirectX 11 (unavailable)"));
                }
            });
        ui.colored_label(
            SECONDARY,
            "Applies after restart. Uses another available API if needed.",
        );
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
                        for fps in [
                            30, 60, 120, 144, 165, 240, 360, 480, 600, 720, 800, 900, 1000, 0,
                        ] {
                            ui.selectable_value(&mut settings.fps, fps, fps_label(fps));
                        }
                    });
            });
            if settings.fps == 1000 {
                ui.checkbox(&mut settings.precise_limiter, "Precise 1000 FPS limiter");
                ui.colored_label(
                    SECONDARY,
                    "Reduces wake-up delays in gameplay. Uses more CPU and may increase heat.",
                );
            }
        }
        ui.checkbox(&mut settings.vsync, "Vertical sync");
        ui.colored_label(SECONDARY, "Vertical sync requires restarting Ritsu.");
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            ui.label("Performance statistics");
            egui::ComboBox::from_id_salt("performance_stats")
                .selected_text(performance_label(settings.performance))
                .show_ui(ui, |ui| {
                    for mode in [
                        Performance::Off,
                        Performance::Fps,
                        Performance::Basic,
                        Performance::Advanced,
                    ] {
                        ui.selectable_value(
                            &mut settings.performance,
                            mode,
                            performance_label(mode),
                        );
                    }
                });
        });
        ui.colored_label(SECONDARY, "Ctrl+F11 changes the statistics display.");
    });
}

fn performance_label(mode: Performance) -> &'static str {
    match mode {
        Performance::Off => "Off",
        Performance::Fps => "FPS",
        Performance::Basic => "Basic",
        Performance::Advanced => "Advanced",
    }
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
    fn debug_buttons_control_continuous_capture_without_applying_settings() {
        let ctx = Context::default();
        let settings = Settings::default();
        let mut panel = SettingsPanel {
            category: Category::Debug,
            gpu: true,
            ..Default::default()
        };
        panel.open(&settings);
        let click = |panel: &mut SettingsPanel, text: &str| {
            let mut action = Action::None;
            let mut render = |events| {
                ctx.run(
                    egui::RawInput {
                        screen_rect: Some(egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(1280., 800.),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ctx| action = panel.show(ctx, &settings),
                )
            };
            let out = render(vec![]);
            let pos = out
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.text() == text => {
                        Some(t.pos + t.galley.size() / 2.)
                    }
                    _ => None,
                })
                .expect("debug action");
            for pressed in [true, false] {
                render(vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ]);
            }
            action
        };
        assert!(matches!(
            click(&mut panel, "Start continuous recording"),
            Action::Profile(ProfileAction::Start(CaptureMode::Continuous, true))
        ));
        panel.status.active = Some(CaptureMode::Continuous);
        assert!(matches!(
            click(&mut panel, "Stop continuous recording"),
            Action::Profile(ProfileAction::Stop)
        ));
        panel.status.active = None;
        #[cfg(windows)]
        assert!(matches!(
            click(&mut panel, "Open profiles folder"),
            Action::Profile(ProfileAction::Open)
        ));
        assert!(panel.is_open());
    }
    #[test]
    fn bindings_allow_non_letters_and_reject_duplicates() {
        assert_eq!(binding_key(82, 88), Ok(82));
        assert!(binding_key(88, 88).is_err());
        assert_eq!(binding_key(32, 88), Ok(32));
    }
    #[test]
    fn gameplay_shortcuts_remain_reachable() {
        for keys in [[27, 82], [27, 121], [82, 120], [27, 119], [82, 119]] {
            let s = Settings {
                keys,
                ..Default::default()
            };
            assert_ne!(crate::pause_key(&s), crate::retry_key(&s));
            for key in [crate::pause_key(&s), crate::retry_key(&s)] {
                assert!(!keys.contains(&keyboard::fallback(key).unwrap()));
            }
        }
    }
    #[test]
    fn click_then_key_rebinds_without_opening_a_list() {
        let ctx = Context::default();
        let settings = Settings::default();
        let mut panel = SettingsPanel::default();
        panel.open(&settings);
        let frame = |panel: &mut SettingsPanel, events| {
            ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280., 800.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    panel.show(ctx, &settings);
                },
            )
        };
        let output = frame(&mut panel, vec![]);
        let pos = output
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "Z" => {
                    Some(t.pos + t.galley.size() / 2.)
                }
                _ => None,
            })
            .expect("Hit 1 keycap");
        for pressed in [true, false] {
            frame(
                &mut panel,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }
        assert_eq!(panel.binding, Some(0));
        for key in [egui::Key::X, egui::Key::Space] {
            frame(
                &mut panel,
                vec![egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
            if key == egui::Key::X {
                assert!(panel.binding_error.is_some());
            }
        }
        assert_eq!(panel.binding, None);
        assert_eq!(panel.draft.unwrap().keys, [32, 88]);
    }

    #[test]
    fn percentages_round_trip_in_editable_sliders() {
        assert_eq!(parse_percent("50%"), Some(0.5));
        assert_eq!(parse_percent("22"), Some(0.22));
        assert_eq!(percent(0.78, 0..=2), "78%");
        assert_eq!(parse_percent("no"), None);
    }

    #[test]
    fn search_finds_live_and_unavailable_settings() {
        assert!(Category::Display.matches("precise"));
        assert!(Category::Debug.matches("continuous"));
        assert!(Category::Osu.matches("snaking"));
        assert!(Category::Profiles.matches("local maps"));
        assert!(Category::Appearance.matches("workshop"));
        assert!(!Category::Audio.matches("snaking"));
    }
    #[test]
    fn settings_render_at_supported_sizes_and_escape_discards_draft() {
        for size in [egui::vec2(1280.0, 720.0), egui::vec2(420.0, 720.0)] {
            let context = Context::default();
            let current = Settings::default();
            let mut panel = SettingsPanel::default();
            panel.open(&current);
            for &category in Category::ALL {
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
