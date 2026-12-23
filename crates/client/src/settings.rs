use crate::theme::*;
use egui::{Context, RichText, Ui};
use ritsu_contracts::{Action, Performance, Settings};
use ritsu_contracts::{CaptureMode, ProfileAction, ProfileStatus};
use ritsu_framework::keyboard;

include!("settings_catalog.rs");
mod devices;
mod interface;
use std::sync::Arc;
mod overlay;
pub mod shortcuts;
mod tablet;
#[derive(Default)]
pub(super) struct SettingsPanel {
    draft: Option<Arc<Settings>>,
    editor: interface::Editor,
    motion: overlay::Motion,
    pub(super) local: crate::preferences::Local,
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
        self.motion = overlay::Motion::default();
        self.search.clear();
        self.draft = Some(Arc::new(current.clone()));
        self.editor = Default::default();
        self.binding = None;
        self.binding_error = None;
    }

    pub fn select_category(&mut self, label: &str) -> bool {
        if let Some(c) = Category::ALL
            .iter()
            .copied()
            .find(|c| overlay::visible(*c, "") && c.title().eq_ignore_ascii_case(label))
        {
            self.category = c;
            self.search.clear();
            true
        } else {
            false
        }
    }

    pub(super) fn preview(&self) -> Option<Arc<Settings>> {
        self.draft.clone()
    }
    pub fn is_open(&self) -> bool {
        self.draft.is_some()
    }

    pub fn show(&mut self, ctx: &Context, current: &Settings) -> Action {
        let Some(draft) = self.draft.as_mut().map(Arc::make_mut) else {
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
        if self.binding.is_some_and(|i| i >= 2) {
            shortcuts::capture(ctx, draft, &mut self.binding, &mut self.binding_error);
        } else if let Some(index) = self.binding {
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
                match binding_key(key, draft.keys[1 - index])
                    .and_then(|code| shortcuts::check_hit(draft, index, code))
                {
                    Ok(key) => {
                        draft.keys[index] = key;
                        self.binding = None;
                        self.binding_error = None;
                    }
                    Err(error) => self.binding_error = Some(error),
                }
            }
        }
        let shortcut =
            self.binding.is_none() && shortcuts::consume(ctx, shortcuts::Command::Settings);
        let mut command = Action::None;
        let shell = overlay::Shell::new(
            ctx,
            &mut self.motion,
            |ui, shell, rail, header, body, footer| {
                shell.search(ui, header, &mut self.search, self.binding.is_none());
                let input = self.search.trim().to_lowercase();
                let query = match input.as_str() {
                    "son" | "musique" => "audio".to_owned(),
                    "touches" | "clavier" | "raccourcis" => "keyboard".to_owned(),
                    "tablette" | "stylet" => "tablet".to_owned(),
                    "sortie audio" | "haut-parleurs" | "casque" => "output device".to_owned(),
                    "position du terrain" => "playfield position".to_owned(),
                    "souris" => "mouse".to_owned(),
                    "écran" | "ecran" | "graphismes" | "affichage" => "graphics".to_owned(),
                    "plein écran" | "plein ecran" => "fullscreen".to_owned(),
                    "bibliothèque" | "bibliotheque" => "library".to_owned(),
                    "profils" | "profil" => "profiles".to_owned(),
                    "apparence" => "appearance".to_owned(),
                    "flou" => "blur".to_owned(),
                    "curseur" => "cursor".to_owned(),
                    "décalage" | "decalage" => "offset".to_owned(),
                    "limite fps" => "fps".to_owned(),
                    _ => input,
                };
                let first = Category::ALL
                    .iter()
                    .copied()
                    .find(|&c| overlay::visible(c, &query));
                if !overlay::visible(self.category, &query)
                    && let Some(next) = first
                {
                    self.category = next;
                }
                overlay::nav(ui, rail, &mut self.category, &query);
                if self.category != Category::Controls {
                    self.binding = None;
                    self.binding_error = None;
                }
                shell.footer(ui, footer, draft != current);
                if shell.reset {
                    let mut interface = std::mem::take(&mut draft.interface);
                    interface.select("Lazer");
                    *draft = Settings {
                        interface,
                        ..Default::default()
                    };
                    self.editor = Default::default();
                    self.binding = None;
                    self.binding_error = None;
                }
                let pad = if body.width() < 370. { 10. } else { 18. };
                let mut viewport =
                    overlay::child(ui, body.shrink2(egui::vec2(pad, 0.)), "settings-viewport");
                egui::ScrollArea::vertical()
                .auto_shrink([false,false])
                .id_salt(("settings", self.category, &query))
                .show(&mut viewport, |ui| {
                    ui.add_space(13.);
                    if first.is_none() {
                        ui.colored_label(overlay::MUTED, "No matching settings");
                        return;
                    }
                    overlay::begin_sections(ui,self.category);
                    ui.label(RichText::new(self.category.title()).size(24.).strong().color(TEXT));
                    ui.add_space(6.);
                    if query.is_empty() || self.category.title().to_lowercase().contains(&query) || self.category.live_matches(&query) {
                        if let Some(hint) = dependency_hint(self.category, &query, draft) {
                            ui.colored_label(overlay::ACCENT,hint);
                        }
                        match self.category {
                            Category::Controls => {
                                controls(&query,ui, draft, &mut self.binding, &mut self.binding_error)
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
                                                toggle(ui, &mut self.bench_repeat, "Repeat in reverse order (4 runs)");
                                                toggle(ui, &mut self.gpu, "Include NVIDIA samples (GPU 0)");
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
                            Category::Osu => osu(ui, draft),
                            Category::General | Category::Menus | Category::Maintenance | Category::Profiles =>
                                self.local.show(ui, self.category.title(), draft, &mut command),
                            Category::Library => part(ui, "Data folders", |ui| {
                                self.local.library(ui, &mut command);
                                ui.add_enabled_ui(self.can_manage, |ui| {
                                    if ui.button("Manage Ritsu data source").clicked() {
                                        self.manage = true;
                                    }
                                });
                                if !self.can_manage {
                                    ui.label("Available from song select");
                                }
                            }),
                            Category::Appearance => {
                                self.editor.show(ui,&mut draft.interface);
                                part(ui, "Current skin", |ui| {
                                ui.colored_label(
                                    PINK,
                                    if self.skin.is_empty() {
                                        "Built-in Argon"
                                    } else {
                                        &self.skin
                                    },
                                );
                                if self.can_manage && ui.add_enabled_ui(self.status.map_available, workshop_card).inner.clicked() {
                                    command = Action::Workshop;
                                }
                                toggle_default(ui,&mut draft.numbers,Settings::default().numbers, "Show hit circle numbers");
                                if !self.can_manage {
                                    ui.label("Change the active skin from the menu or Song Select.");
                                    return;
                                }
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
                            });}
                            _ => {}
                        }
                    }
                    self.local.feedback(ui);
                        let mut header = false;
                        for &(title, rows) in self.category.info().3 {
                            let all = query.is_empty()
                                || self.category.title().to_lowercase().contains(&query)
                                || title.to_lowercase().contains(&query);
                            let mut rows = rows
                                .iter()
                                .filter(|r| all || words(&r.to_lowercase(), &query))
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
                                    let dependent = row.starts_with('+');
                                    ui.horizontal_wrapped(|ui| {
                                        if dependent {ui.add_space(16.);}
                                        ui.add_enabled(false, egui::Label::new(row.trim_start_matches('+')).wrap());
                                    });
                                    ui.add_space(4.);
                                }
                            });
                        }
                    });
            },
        );
        close = shortcut || shell.close || (!shell.popup && (close || shell.outside));
        keyboard::arm(self.binding.is_some_and(|i| i < 2) && !shell.apply && !close);
        if matches!(command, Action::Workshop) {
            self.draft = None;
            return command;
        }
        if shell.apply || close {
            self.motion.dismiss(ctx, shell.width);
            ctx.memory_mut(|mem| {
                if let Some(id) = mem.focused() {
                    mem.surrender_focus(id);
                }
            });
            if shell.apply {
                return Action::Settings(Arc::unwrap_or_clone(self.draft.take().unwrap()));
            }
            self.draft = None;
        }
        command
    }
}

fn workshop_card(ui: &mut Ui) -> egui::Response {
    use egui::{Align2, Color32, Sense, StrokeKind, vec2};
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 78.), Sense::click());
    let highlighted = response.hovered() || response.has_focus();
    let border = if highlighted { TEXT } else { overlay::ACCENT };
    let p = ui.painter();
    p.rect(
        r,
        9,
        Color32::from_rgb(65, 58, 99),
        (1., border),
        StrokeKind::Inside,
    );
    crate::controls::icon_scaled(
        p,
        r.center() - vec2(0., 15.),
        crate::controls::Icon::Brush,
        border,
        1.,
    );
    text(
        p,
        r.center() + vec2(0., 14.),
        Align2::CENTER_CENTER,
        "Skin Workshop",
        17.,
        TEXT,
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), "Skin Workshop")
    });
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn dependency_hint(category: Category, query: &str, settings: &Settings) -> Option<&'static str> {
    if query.is_empty() {
        return None;
    }
    let finds = |label: &str| words(label, query);
    match category {
        Category::Controls
            if !settings.tablet.enabled
                && finds(
                    "tablet rotation pressure aspect ratio lock tip width height area pen offset",
                ) =>
        {
            Some("Enable Windows Ink during gameplay for tablet mapping and tip pressure.")
        }
        Category::Display
            if settings.playfield_scale == 100
                && finds("horizontal vertical playfield position") =>
        {
            Some("Reduce playfield scale to move the playfield.")
        }
        Category::Display if !settings.fullscreen && finds("minimise on focus loss") => {
            Some("Turn on Fullscreen to minimise the game on focus loss.")
        }
        Category::Display if settings.fullscreen && finds("resolution") => {
            Some("Turn off Fullscreen to change the window resolution.")
        }
        Category::Display
            if (settings.vsync || settings.fps != 1000)
                && finds("precise 1000 fps limiter")
                && !finds("frame rate limit") =>
        {
            Some("Turn off Vertical sync and select 1000 FPS to enable the precise limiter.")
        }
        Category::Display if settings.vsync && (finds("frame rate limit") || finds("fps")) => {
            Some("Turn off Vertical sync to choose a frame rate.")
        }
        Category::Gameplay
            if !settings.show_hud
                && (finds("show circular progress above legacy skin artwork")
                    || finds("always show key overlay")) =>
        {
            Some(
                "Turn on Show gameplay HUD to display the key overlay and circular progress options.",
            )
        }
        Category::Controls if !settings.key_debounce && finds("threshold") => {
            Some("Turn on Filter double-taps to adjust the threshold.")
        }
        _ => None,
    }
}

fn diagnostics(ui: &mut Ui, status: &ProfileStatus, gpu: &mut bool, command: &mut Action) {
    part(ui, "Frame profiler", |ui| {
        subpart(ui, "LOCAL RECORDING");
        ui.label("Draw calls, triangles and GPU pass timings (where supported) are included.");
        ui.label(format!(
            "Start here, then choose Back to play. {} stops a recording or starts a 30 s capture.",
            shortcuts::Command::Record.active(ui.ctx()).label()
        ));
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

fn reset_button(ui: &mut Ui, label: &str) -> bool {
    ui.small_button("Reset")
        .on_hover_text(format!("Restore default for {label}"))
        .clicked()
}
pub(super) fn setting_label<T: PartialEq>(ui: &mut Ui, label: &str, value: &mut T, default: T) {
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        if *value != default && reset_button(ui, label) {
            *value = default;
        }
    });
}
pub(super) fn toggle_default(ui: &mut Ui, value: &mut bool, default: bool, label: &str) {
    if *value == default {
        toggle(ui, value, label);
    } else {
        ui.horizontal(|ui| {
            if reset_button(ui, label) {
                *value = default;
            }
            toggle(ui, value, label);
        });
    }
}
pub(super) fn toggle(ui: &mut Ui, current: &mut bool, label: &str) -> egui::Response {
    use egui::{Color32, CornerRadius, FontId, Rect, Sense, Stroke, StrokeKind, vec2};
    let width = ui.available_width();
    let ink = if ui.is_enabled() {
        TEXT
    } else {
        overlay::MUTED
    };
    let galley = ui.painter().layout(
        label.to_owned(),
        FontId::proportional(14.),
        ink,
        (width - 63.).max(40.),
    );
    let (row, mut response) = ui.allocate_exact_size(
        vec2(width, (galley.size().y + 10.).max(30.)),
        Sense::click(),
    );
    if response.clicked() {
        *current = !*current;
        response.mark_changed();
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *current, label)
    });
    if response.hovered() || response.has_focus() {
        ui.painter()
            .rect_filled(row.expand2(vec2(5., 0.)), 5., Color32::from_white_alpha(12));
    }
    let top = row.left_center() - vec2(0., galley.size().y / 2.);
    ui.painter().galley(top, galley, ink);
    let t = ui
        .ctx()
        .animate_bool_with_time(response.id.with("enabled"), *current, 0.12);
    let track = Rect::from_center_size(row.right_center() - vec2(20., 0.), vec2(36., 18.));
    let colour = if response.hovered() || response.has_focus() {
        overlay::ACCENT
    } else {
        Color32::from_rgb(140, 125, 255)
    };
    ui.painter().rect(
        track,
        CornerRadius::same(9),
        colour.gamma_multiply(t),
        Stroke::new(1.7_f32, colour),
        StrokeKind::Inside,
    );
    ui.painter().circle_filled(
        track.center() + vec2(-9. + 18. * t, 0.),
        5.,
        if *current { TEXT } else { overlay::MUTED },
    );
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub(super) fn part(ui: &mut Ui, title: &str, content: impl FnOnce(&mut Ui)) {
    overlay::mark(ui, title);
    let danger = title.eq_ignore_ascii_case("danger zone");
    let ink = if danger {
        overlay::DANGER
    } else {
        overlay::ACCENT
    };
    ui.add_space(6.);
    ui.label(
        RichText::new(title.to_uppercase())
            .size(14.)
            .strong()
            .color(ink),
    );
    egui::Frame::NONE
        .fill(if danger {
            egui::Color32::from_rgb(63, 35, 49)
        } else {
            overlay::ROW
        })
        .corner_radius(8)
        .inner_margin(12)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            content(ui);
        });
    ui.add_space(10.);
}

pub(super) fn subpart(ui: &mut Ui, title: &str) {
    ui.label(
        RichText::new(title.to_uppercase())
            .size(12.0)
            .strong()
            .color(overlay::MUTED),
    );
}

fn binding_key(code: u16, other: u16) -> Result<u16, &'static str> {
    if code == other {
        return Err("This key is already assigned to the other hit.");
    }
    Ok(code)
}

fn controls(
    query: &str,
    ui: &mut Ui,
    settings: &mut Settings,
    binding: &mut Option<usize>,
    error: &mut Option<&'static str>,
) {
    if shortcuts::searchable(query) {
        shortcuts::show(query, ui, settings, binding, error);
        return;
    }
    if !query.is_empty()
        && words(
            "tablet windows ink pen pressure click tip width height rotation offset aspect ratio lock area reset stylus taps",
            query,
        )
        && query != "click"
    {
        tablet::show(ui, settings);
        return;
    }
    part(ui, "Hit bindings", |ui| {
        subpart(ui, "KEYBOARD");
        ui.label(RichText::new("Click a binding, then press a key.").color(SECONDARY));
        for (index, key) in settings.keys.into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("Hit {}", index + 1));
                let default = Settings::default().keys[index];
                if key != default && reset_button(ui, "hit key") {
                    *binding = None;
                    match binding_key(default, settings.keys[1 - index])
                        .and_then(|code| shortcuts::check_hit(settings, index, code))
                    {
                        Ok(code) => {
                            settings.keys[index] = code;
                            *error = None;
                        }
                        Err(e) => *error = Some(e),
                    }
                }
                let selected = *binding == Some(index);
                let label = if selected {
                    "Press a key…".into()
                } else {
                    keyboard::label(key)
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
        if binding.is_some_and(|i| i < 2) && ui.button("Cancel binding").clicked() {
            *binding = None;
            *error = None;
        }
        if binding.is_none_or(|i| i < 2)
            && let Some(message) = *error
        {
            ui.colored_label(PINK, message);
        }
        ui.add_space(10.0);
        subpart(ui, "MOUSE");
        toggle_default(
            ui,
            &mut settings.mouse_buttons,
            Settings::default().mouse_buttons,
            "Use mouse buttons to hit",
        );
        use ritsu_contracts::MouseConfinement::*;
        let mode_name = |mode| match mode {
            Never => "Never",
            DuringGameplay => "During gameplay",
            Always => "Always while focused",
        };
        setting_label(
            ui,
            "Confine mouse cursor to window",
            &mut settings.confine_mouse,
            Settings::default().confine_mouse,
        );
        egui::ComboBox::from_id_salt("mouse-confinement")
            .selected_text(mode_name(settings.confine_mouse))
            .show_ui(ui, |ui| {
                for mode in [Never, DuringGameplay, Always] {
                    ui.selectable_value(&mut settings.confine_mouse, mode, mode_name(mode));
                }
            });
        setting_label(
            ui,
            "Sensitivity",
            &mut settings.sensitivity,
            Settings::default().sensitivity,
        );
        ui.add(
            egui::Slider::new(&mut settings.sensitivity, 0.25..=3.0)
                .step_by(0.05)
                .suffix("×"),
        );
    });
    part(ui, "Key debounce (anti-chatter)", |ui| {
        toggle_default(
            ui,
            &mut settings.key_debounce,
            Settings::default().key_debounce,
            "Filter double-taps (rapid trigger / chatter)",
        );
        if settings.key_debounce {
            setting_label(
                ui,
                "Threshold",
                &mut settings.key_debounce_ms,
                Settings::default().key_debounce_ms,
            );
            ui.add(egui::Slider::new(&mut settings.key_debounce_ms, 1..=50).suffix(" ms"));
        }
    });
    shortcuts::show("", ui, settings, binding, error);
    tablet::show(ui, settings);
}

fn gameplay(ui: &mut Ui, settings: &mut Settings) {
    part(ui, "Timing", |ui| {
        subpart(ui, "OFFSET");
        setting_label(
            ui,
            "Universal offset",
            &mut settings.offset_ms,
            Settings::default().offset_ms,
        );
        ui.colored_label(
            SECONDARY,
            "A positive offset delays hit objects relative to the music.",
        );
        ui.add(egui::Slider::new(&mut settings.offset_ms, -300..=300).suffix(" ms"));
    });
    part(ui, "Playfield", |ui| {
        subpart(ui, "APPEARANCE");
        setting_label(
            ui,
            "Background dim",
            &mut settings.dim,
            Settings::default().dim,
        );
        ui.add(
            egui::Slider::new(&mut settings.dim, 0.0..=1.0)
                .step_by(0.01)
                .custom_formatter(percent)
                .custom_parser(parse_percent),
        );
        setting_label(
            ui,
            "Background blur",
            &mut settings.blur,
            Settings::default().blur,
        );
        ui.add(
            egui::Slider::new(&mut settings.blur, 0.0..=1.0)
                .custom_formatter(percent)
                .custom_parser(parse_percent),
        );
        toggle_default(
            ui,
            &mut settings.lighten_breaks,
            Settings::default().lighten_breaks,
            "Lighten playfield during breaks",
        );
        toggle_default(
            ui,
            &mut settings.low_health_red,
            Settings::default().low_health_red,
            "Fade playfield to red when health is low",
        );
        toggle_default(
            ui,
            &mut settings.hit_lighting,
            Settings::default().hit_lighting,
            "Hit lighting",
        );
        subpart(ui, "CURSOR");
        toggle_default(
            ui,
            &mut settings.auto_cursor_size,
            Settings::default().auto_cursor_size,
            "Adjust gameplay cursor size based on current beatmap",
        );
        setting_label(
            ui,
            "Cursor size",
            &mut settings.cursor_scale,
            Settings::default().cursor_scale,
        );
        ui.add(
            egui::Slider::new(&mut settings.cursor_scale, 0.5..=2.0)
                .step_by(0.1)
                .suffix("×"),
        );
    });
    part(ui, "Beatmap", |ui| {
        toggle_default(
            ui,
            &mut settings.beatmap_colours,
            Settings::default().beatmap_colours,
            "Beatmap colours",
        );
        setting_label(
            ui,
            "Combo colour normalisation",
            &mut settings.combo_normalisation,
            Settings::default().combo_normalisation,
        );
        ui.add(
            egui::Slider::new(&mut settings.combo_normalisation, 0.0..=1.0)
                .custom_formatter(percent)
                .custom_parser(parse_percent),
        );
        toggle_default(
            ui,
            &mut settings.beatmap_hitsounds,
            Settings::default().beatmap_hitsounds,
            "Beatmap hitsounds",
        );
        toggle_default(
            ui,
            &mut settings.constant_hitsounds,
            Settings::default().constant_hitsounds,
            "Constant hitsound volume",
        );
        setting_label(
            ui,
            "Hitsound volume",
            &mut settings.hitsound_volume,
            Settings::default().hitsound_volume,
        );
        ui.add(
            egui::Slider::new(&mut settings.hitsound_volume, 0.0..=1.0)
                .custom_formatter(percent)
                .custom_parser(parse_percent),
        );
    });
    part(ui, "HUD", |ui| {
        toggle_default(
            ui,
            &mut settings.show_hud,
            Settings::default().show_hud,
            "Show gameplay HUD",
        );
        if settings.show_hud {
            toggle_default(
                ui,
                &mut settings.progress_above_skin,
                Settings::default().progress_above_skin,
                "Show circular progress above legacy skin artwork",
            );
            toggle_default(
                ui,
                &mut settings.show_keys,
                Settings::default().show_keys,
                "Always show key overlay",
            );
        }
        toggle_default(
            ui,
            &mut settings.show_replay_settings,
            Settings::default().show_replay_settings,
            "Show replay settings overlay",
        );
        toggle_default(
            ui,
            &mut settings.hold_to_pause,
            Settings::default().hold_to_pause,
            "Require holding key to pause gameplay",
        );
        if settings.hold_to_pause {
            ui.colored_label(
                SECONDARY,
                "Hold for 300 ms. Losing focus still pauses immediately.",
            );
        }
    });
}

fn osu(ui: &mut Ui, settings: &mut Settings) {
    part(ui, "Playfield", |ui| {
        subpart(ui, "SLIDERS");
        toggle_default(
            ui,
            &mut settings.snake_in,
            Settings::default().snake_in,
            "Snaking in sliders",
        );
        toggle_default(
            ui,
            &mut settings.snake_out,
            Settings::default().snake_out,
            "Snaking out sliders",
        );
        subpart(ui, "CURSOR");
        toggle_default(
            ui,
            &mut settings.trail,
            Settings::default().trail,
            "Cursor trail",
        );
        toggle_default(
            ui,
            &mut settings.cursor_ripples,
            Settings::default().cursor_ripples,
            "Cursor ripples",
        );
        subpart(ui, "EFFECTS");
        toggle_default(
            ui,
            &mut settings.hit_animations,
            Settings::default().hit_animations,
            "Hit animations",
        );
        toggle_default(
            ui,
            &mut settings.playfield_border,
            Settings::default().playfield_border,
            "Show playfield border",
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
    devices::audio(ui, settings);
    part(ui, "Volume", |ui| {
        subpart(ui, "MIXER");
        for (label, level, default) in [
            ("Master", &mut settings.master, Settings::default().master),
            (
                "Master (window inactive)",
                &mut settings.inactive_master,
                Settings::default().inactive_master,
            ),
            ("Music", &mut settings.music, Settings::default().music),
            (
                "Song preview",
                &mut settings.preview_volume,
                Settings::default().preview_volume,
            ),
            (
                "Effects",
                &mut settings.effects,
                Settings::default().effects,
            ),
            (
                "Hitsound",
                &mut settings.hitsound_volume,
                Settings::default().hitsound_volume,
            ),
        ] {
            setting_label(ui, label, level, default);
            ui.add(
                egui::Slider::new(level, 0.0..=1.0)
                    .step_by(0.01)
                    .custom_formatter(percent)
                    .custom_parser(parse_percent),
            );
        }
    });
}

fn display(ui: &mut Ui, settings: &mut Settings) {
    part(ui, "Screen", |ui| {
        subpart(ui, "WINDOW");
        use ritsu_contracts::RendererPreference::*;
        setting_label(
            ui,
            &format!(
                "Renderer   ·   wgpu / {}",
                ritsu_framework::render::active_backend()
            ),
            &mut settings.renderer,
            Settings::default().renderer,
        );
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
        toggle_default(
            ui,
            &mut settings.fullscreen,
            Settings::default().fullscreen,
            "Fullscreen",
        );
        if !settings.fullscreen {
            setting_label(
                ui,
                "Resolution",
                &mut settings.window_size,
                Settings::default().window_size,
            );
            let size_label = |size: Option<[u32; 2]>| {
                size.map_or_else(
                    || "System default".to_owned(),
                    |[w, h]| format!("{w} × {h}"),
                )
            };
            egui::ComboBox::from_id_salt("window-size")
                .selected_text(size_label(settings.window_size))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut settings.window_size, None, "System default");
                    for size in [
                        [800, 600],
                        [1024, 768],
                        [1280, 720],
                        [1280, 800],
                        [1366, 768],
                        [1600, 900],
                        [1920, 1080],
                        [2560, 1440],
                        [3840, 2160],
                    ] {
                        ui.selectable_value(
                            &mut settings.window_size,
                            Some(size),
                            size_label(Some(size)),
                        );
                    }
                });
        }
        if settings.fullscreen {
            toggle_default(
                ui,
                &mut settings.minimise_unfocused,
                Settings::default().minimise_unfocused,
                "Minimise on focus loss",
            );
        }
        setting_label(
            ui,
            "UI scaling",
            &mut settings.ui_scale,
            Settings::default().ui_scale,
        );
        ui.add(
            egui::Slider::new(&mut settings.ui_scale, 0.75..=1.5)
                .step_by(0.05)
                .custom_formatter(percent)
                .custom_parser(parse_percent),
        );
    });
    part(ui, "Playfield layout", |ui| {
        let movable = settings.playfield_scale < 100;
        for (name, value, default) in [
            ("Playfield scale", &mut settings.playfield_scale, 100),
            ("Horizontal position", &mut settings.playfield_x, 50),
            ("Vertical position", &mut settings.playfield_y, 50),
        ] {
            ui.add_enabled_ui(default == 100 || movable, |ui| {
                setting_label(ui, name, value, default);
                ui.add(
                    egui::Slider::new(value, if default == 100 { 50..=100 } else { 0..=100 })
                        .suffix("%"),
                );
            });
        }
    });
    part(ui, "Frame rate", |ui| {
        subpart(ui, "PERFORMANCE");
        if !settings.vsync {
            ui.horizontal_wrapped(|ui| {
                setting_label(
                    ui,
                    "Frame rate limit",
                    &mut settings.fps,
                    Settings::default().fps,
                );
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
            if settings.fps > 0 {
                ui.add(egui::Slider::new(&mut settings.fps, 30..=1000).suffix(" FPS"));
            }
            if settings.fps == 1000 {
                toggle_default(
                    ui,
                    &mut settings.precise_limiter,
                    Settings::default().precise_limiter,
                    "Precise 1000 FPS limiter",
                );
                ui.colored_label(
                    SECONDARY,
                    "Reduces wake-up delays in gameplay. Uses more CPU and may increase heat.",
                );
            }
        }
        toggle_default(
            ui,
            &mut settings.vsync,
            Settings::default().vsync,
            "Vertical sync",
        );
        ui.colored_label(SECONDARY, "Vertical sync requires restarting Ritsu.");
        ui.add_space(12.0);
        ui.horizontal_wrapped(|ui| {
            setting_label(
                ui,
                "Performance statistics",
                &mut settings.performance,
                Settings::default().performance,
            );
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
        ui.colored_label(
            SECONDARY,
            format!(
                "{} changes the statistics display.",
                shortcuts::Command::Stats.active(ui.ctx()).label()
            ),
        );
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
    #[test]
    fn search_matches_reordered_terms_and_hidden_options() {
        assert!(super::Category::Controls.matches("pressure tablet"));
        assert!(super::Category::Controls.matches("track current"));
        assert!(super::Category::Display.live_matches("position horizontal"));
        assert!(
            super::dependency_hint(
                super::Category::Controls,
                "tablet pressure",
                &Default::default()
            )
            .is_some()
        );
        assert!(!super::Category::Display.matches("device audio"));
    }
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
            for _ in 0..42 {
                render(vec![]);
            }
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
        for _ in 0..42 {
            frame(&mut panel, vec![]);
        }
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
        let s = Settings {
            vsync: true,
            fullscreen: true,
            show_hud: false,
            ..Default::default()
        };
        assert!(dependency_hint(Category::Display, "precise", &s).is_some());
        assert!(dependency_hint(Category::Display, "resolution", &s).is_some());
        assert!(dependency_hint(Category::Gameplay, "key overlay", &s).is_some());
        assert!(dependency_hint(Category::Gameplay, "", &s).is_none());
        assert!(Category::Display.matches("precise"));
        assert!(Category::Debug.matches("continuous"));
        assert!(Category::Osu.matches("snaking"));
        assert!(Category::Profiles.matches("local maps"));
        assert!(Category::Appearance.matches("workshop"));
        assert!(!Category::Audio.matches("snaking"));
    }
    #[test]
    fn interface_apply_and_reset_preserve_named_copies() {
        let ctx = Context::default();
        let current = Settings::default();
        let mut panel = SettingsPanel::default();
        panel.open(&current);
        assert!(panel.select_category("Appearance"));
        let layout = &mut Arc::make_mut(panel.draft.as_mut().unwrap()).interface;
        assert!(layout.select("Stable") && layout.create("Local"));
        assert_eq!(current.interface.name(), "Lazer");
        let mut time = 0.;
        let mut frame = |panel: &mut SettingsPanel, events| {
            time += 0.02;
            let mut action = Action::None;
            let _ = ctx.run(
                egui::RawInput {
                    time: Some(time),
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280., 720.),
                    )),
                    ..Default::default()
                },
                |ctx| action = panel.show(ctx, &current),
            );
            action
        };
        for _ in 0..28 {
            frame(&mut panel, vec![]);
        }
        let mut click = |panel: &mut SettingsPanel, i: usize| {
            let pos = ctx
                .read_response(egui::Id::new(("settings-action", i)))
                .unwrap()
                .rect
                .center();
            let events = |pressed| {
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ]
            };
            frame(panel, events(true));
            frame(panel, events(false))
        };
        assert!(matches!(click(&mut panel, 1), Action::None));
        let layout = &mut Arc::make_mut(panel.draft.as_mut().unwrap()).interface;
        assert_eq!(layout.name(), "Lazer");
        assert!(layout.select("Local"));
        let Action::Settings(saved) = click(&mut panel, 2) else {
            panic!("Apply should commit the draft")
        };
        assert_eq!(saved.interface.name(), "Local");
        assert!(!panel.is_open());
    }

    #[test]
    fn search_receives_typing_and_click_outside_closes_the_drawer() {
        let ctx = Context::default();
        let settings = Settings::default();
        let mut panel = SettingsPanel::default();
        panel.open(&settings);
        let frame = |panel: &mut SettingsPanel, time, events| {
            let _ = ctx.run(
                egui::RawInput {
                    time: Some(time),
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1280., 720.),
                    )),
                    ..Default::default()
                },
                |ctx| {
                    assert!(matches!(panel.show(ctx, &settings), Action::None));
                },
            );
        };
        frame(&mut panel, 0., vec![]);
        frame(&mut panel, 0.65, vec![]);
        frame(
            &mut panel,
            0.66,
            vec![egui::Event::Text("continuous".into())],
        );
        assert_eq!(panel.category, Category::Debug);
        assert!(panel.is_open());
        let pos = egui::pos2(1050., 300.);
        for pressed in [true, false] {
            frame(
                &mut panel,
                if pressed { 0.72 } else { 0.76 },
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
        assert!(!panel.is_open());
        assert!(!panel.select_category("Online"));
        assert!(panel.select_category("Gameplay"));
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
                assert_eq!(panel.draft.as_deref(), Some(&current), "{category:?}");
            }
            Arc::make_mut(panel.draft.as_mut().unwrap()).mouse_buttons = !current.mouse_buttons;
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
