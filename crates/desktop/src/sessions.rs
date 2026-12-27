//! Local session presets, adapted from RitsuCommands (MIT).
mod bpm;
use crate::{library::atomic, settings, workshop, App};
pub(crate) use bpm::Pace;
use egui::{Context, Key, RichText};
use ritsu_client::Client;
use ritsu_contracts::{
    profiles::{PlayConfig, Ruleset},
    Screen,
};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

const FILE: &str = "sessions-v1.json";
const LIMIT: usize = 4 * 1024 * 1024;
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Session {
    name: String,
    config: Setup,
    skin: Option<PathBuf>,
    hud: bool,
    keys: bool,
    search: serde_json::Value,
}
// Preserve the original standard JSON shape. Other modes use legacy bits for
// native maps and conversions alike, independent of the currently selected map.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Setup {
    Standard(PlayConfig),
    Mode {
        mode: Ruleset,
        mods: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rate: Option<f64>,
        converted: Option<bool>,
        keys: Option<u8>,
    },
}
impl Setup {
    fn current(app: &App) -> Self {
        match app.modes.mode {
            None => Self::Standard(app.config.clone()),
            Some(mode) => {
                let (converted, keys) = app.ui.session_mode_filters();
                Self::Mode {
                    mode,
                    mods: app.mode_bits(),
                    rate: (app.mode_rate() != ritsu_contracts::mods::native_rate(app.mode_bits()))
                        .then(|| app.mode_rate()),
                    converted,
                    keys,
                }
            }
        }
    }
    fn validate(&self) -> Result<(), String> {
        use ritsu_contracts::mods::{DT, NC, PF, SD};
        match *self {
            Self::Standard(ref config) => config.validate(),
            Self::Mode {
                mode, mods, rate, ..
            } => {
                if let Some(rate) = rate {
                    ritsu_contracts::mods::validate_native_rate(mods, rate)?;
                }
                // Both extension bits require their base flag in the picker.
                if mods & NC == (NC ^ DT) || mods & PF == (PF ^ SD) {
                    return Err("Incomplete Nightcore or Perfect mod.".into());
                }
                match mode {
                    Ruleset::Osu => Err("Invalid standard session.".into()),
                    Ruleset::Taiko => ritsu_core::taiko::validate_mods(mods),
                    Ruleset::Catch => ritsu_core::catch::validate_mods(mods),
                    Ruleset::Mania => ritsu_core::mania::validate_mods(mods),
                }
            }
        }
    }
    fn rate(&self) -> f64 {
        match self {
            Self::Standard(config) => config.rate(),
            Self::Mode { mods, rate, .. } => {
                rate.unwrap_or_else(|| ritsu_contracts::mods::native_rate(*mods))
            }
        }
    }
    fn label(&self) -> String {
        match self {
            Self::Standard(config) => format!("osu!standard · {}", config.label()),
            Self::Mode {
                mode, mods, rate, ..
            } => {
                let mut label =
                    Client::session_mode_label(*mode, *mods, crate::mode_launch::mods(*mode));
                if let Some(rate) = rate {
                    label.push_str(&format!(" {rate:.2}x"));
                }
                label
            }
        }
    }
    fn apply(&self, app: &mut App) -> Result<(), String> {
        match self {
            Self::Standard(config) => {
                app.switch_mode(Ruleset::Osu)?;
                app.loader.invalidate();
                app.config = config.clone();
                app.filter_revision = app.filter_revision.wrapping_add(1);
            }
            Self::Mode {
                mode, mods, rate, ..
            } => {
                app.switch_mode(*mode)?;
                app.set_mode_config(
                    *mods,
                    rate.unwrap_or_else(|| ritsu_contracts::mods::native_rate(*mods)),
                )?;
            }
        }
        Ok(())
    }
}
fn read(root: &Path) -> Result<Vec<Session>, String> {
    let f = match File::open(root.join(FILE)) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.to_string()),
    };
    let mut bytes = Vec::new();
    f.take(LIMIT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > LIMIT {
        return Err("Session file exceeds 4 MiB.".into());
    }
    let list: Vec<Session> =
        serde_json::from_slice(&bytes).map_err(|e| format!("Cannot read sessions. {e}"))?;
    validate(&list)?;
    Ok(list)
}
fn validate(list: &[Session]) -> Result<(), String> {
    let mut names = std::collections::HashSet::new();
    for s in list {
        if s.name.is_empty()
            || s.name.trim() != s.name
            || s.name.chars().count() > 80
            || s.name.contains(char::is_control)
        {
            return Err("Choose a session name of 1–80 characters.".into());
        }
        if !names.insert(s.name.to_lowercase()) {
            return Err("A session with this name already exists.".into());
        }
    }
    Ok(())
}
fn write(root: &Path, list: &[Session]) -> Result<(), String> {
    validate(list)?;
    let bytes = serde_json::to_vec_pretty(list).map_err(|e| e.to_string())?;
    if bytes.len() > LIMIT {
        return Err("Session file exceeds 4 MiB.".into());
    }
    atomic(&root.join(FILE), &bytes)
}

enum Task {
    Save,
    Choose { list: Vec<Session>, delete: bool },
    Tempo(bpm::Tempo),
}
#[derive(Default)]
pub(super) struct Dialog {
    task: Option<Task>,
    profile: PathBuf,
    text: String,
    focus: bool,
    error: Option<String>,
}
impl Dialog {
    pub(super) fn open(&self) -> bool {
        self.task.is_some()
    }
}
impl App {
    fn ready_for_session(&self) -> Result<(), String> {
        if self.screen != Screen::Select
            || self.loader.pending()
            || self.link.busy()
            || self.launch.is_some()
            || self.ui.settings_open()
            || self.ui.profile_open()
            || self.ui.library_open()
            || self.practice.is_some()
            || self.mania.is_some()
            || self.catch.is_some()
            || self.editor.is_some()
            || self.workshop.is_some()
        {
            return Err("Return to song selection first.".into());
        }
        Ok(())
    }
    pub(super) fn session_choices(&self) -> Result<Vec<(String, String)>, String> {
        Ok(read(&self.lib.dir)?
            .into_iter()
            .map(|s| (s.name, s.config.label()))
            .collect())
    }
    /// What a session saved now would hold.
    pub(super) fn session_label(&self) -> String {
        Setup::current(self).label()
    }
    /// Saves it over the one with this name, once the player saw there is one.
    pub(super) fn replace_session(&mut self, name: &str) -> Result<(), String> {
        self.ready_for_session()?;
        self.write_session(name, true)
    }
    pub(super) fn forget_session(&mut self, name: &str) -> Result<(), String> {
        self.ready_for_session()?;
        let list = read(&self.lib.dir)?;
        let session = list.iter().find(|s| s.name == name);
        self.choose_session(session.ok_or("Unknown session.")?, true)
    }
    fn save_session(&mut self, name: &str) -> Result<(), String> {
        self.write_session(name, false)
    }
    fn write_session(&mut self, name: &str, replace: bool) -> Result<(), String> {
        if !self.ui.in_selection() {
            return Err("Open song selection to save a session.".into());
        }
        let config = Setup::current(self);
        config.validate()?;
        let search = self.ui.session_search()?;
        let _ = self.ui.prepare_session_search(search.clone())?;
        let mut list = read(&self.lib.dir)?;
        if replace {
            let low = name.trim().to_lowercase();
            list.retain(|s| s.name.to_lowercase() != low);
        }
        list.push(Session {
            name: name.trim().into(),
            config,
            skin: self.skin_source.clone(),
            hud: self.settings.show_hud,
            keys: self.settings.show_keys,
            search,
        });
        write(&self.lib.dir, &list)?;
        self.ui.note("Session saved".into());
        Ok(())
    }
    fn load_session(&mut self, s: &Session) -> Result<(), String> {
        s.config.validate()?;
        let filters = match s.config {
            Setup::Standard(_) => None,
            Setup::Mode {
                mode,
                mods,
                converted,
                keys,
                ..
            } => Some(Client::prepare_mode_filters(mode, mods, converted, keys)?),
        };
        let restore = self.ui.prepare_session_search(s.search.clone())?;
        // Never open an arbitrary path supplied by a session document.
        if let Some(path) = &s.skin {
            if !workshop::choices(&self.lib.dir, self.skin_source.as_deref())
                .iter()
                .any(|v| &v.path == path)
            {
                return Err("The session's skin is unavailable.".into());
            }
        }
        let mut settings = self.settings.clone();
        settings.show_hud = s.hud;
        settings.show_keys = s.keys;
        settings::validate(&settings)?;
        let bytes = serde_json::to_vec_pretty(&settings).map_err(|e| e.to_string())?;
        let changed = s.skin != self.skin_source;
        let visuals = if changed {
            let visuals = workshop::saved_visuals(&self.lib.dir, s.skin.as_deref())?;
            workshop::select_skin(&self.lib.dir, s.skin.as_deref())?;
            Some(visuals)
        } else {
            None
        };
        if let Err(e) = atomic(&self.lib.dir.join("settings.json"), &bytes) {
            if changed {
                workshop::select_skin(&self.lib.dir, self.skin_source.as_deref()).map_err(
                    |rollback| format!("{e}. Cannot restore previous skin preference. {rollback}"),
                )?;
            }
            return Err(e);
        }
        if let Some(visuals) = visuals {
            self.skin_source = s.skin.clone();
            self.skins_ready = false;
            self.ui.install_visuals(visuals);
            self.sounds_dirty = true;
        }
        self.settings = settings;
        s.config.apply(self)?;
        restore(&mut self.ui);
        if let Some(apply) = filters {
            apply(&mut self.ui);
        }
        self.ui.note(format!("Loaded {}", s.name));
        Ok(())
    }
    fn choose_session(&mut self, selected: &Session, delete: bool) -> Result<(), String> {
        let mut list = read(&self.lib.dir)?;
        let index = list
            .iter()
            .position(|v| v == selected)
            .ok_or("Session changed. Reopen this dialog.")?;
        if delete {
            list.remove(index);
            write(&self.lib.dir, &list)?;
            self.ui.note("Session deleted".into());
            Ok(())
        } else {
            self.load_session(selected)
        }
    }
    fn open_session_task(&mut self, task: Task, text: String) {
        self.sessions = Dialog {
            task: Some(task),
            profile: self.lib.dir.clone(),
            text,
            focus: true,
            error: None,
        };
    }
    pub(super) fn session_command(&mut self, action: &str, name: &str) -> Result<(), String> {
        self.ready_for_session()?;
        let name = name.trim();
        match action {
            "save" => {
                if !self.ui.in_selection() {
                    return Err("Open song selection to save a session.".into());
                }
                if !name.is_empty() {
                    return self.save_session(name);
                }
                self.open_session_task(Task::Save, String::new());
            }
            "load" | "delete" => {
                let list = read(&self.lib.dir)?;
                let delete = action == "delete";
                let selected = if name.is_empty() {
                    String::new()
                } else {
                    let s = list
                        .iter()
                        .find(|s| s.name.to_lowercase() == name.to_lowercase())
                        .ok_or("Unknown session.")?;
                    if !delete {
                        return self.load_session(s);
                    }
                    s.name.clone()
                };
                self.open_session_task(Task::Choose { list, delete }, selected);
            }
            _ => return Err("Use /session save, load or delete.".into()),
        }
        Ok(())
    }
    pub(super) fn show_session_dialog(&mut self, ctx: &Context) {
        let mut d = std::mem::take(&mut self.sessions);
        let Some(task) = d.task.as_mut() else { return };
        if d.profile != self.lib.dir {
            return;
        }
        let (heading, action) = match task {
            Task::Save => (
                ritsu_lang::tr("session.save"),
                ritsu_lang::tr("session.save_go"),
            ),
            Task::Choose { delete: true, .. } => (
                ritsu_lang::tr("session.delete"),
                ritsu_lang::tr("session.delete_go"),
            ),
            Task::Choose { .. } => (
                ritsu_lang::tr("session.load"),
                ritsu_lang::tr("session.load_go"),
            ),
            Task::Tempo(_) => (
                ritsu_lang::tr("session.tempo"),
                ritsu_lang::tr("other.apply"),
            ),
        };
        let mut confirm = false;
        let mut cancel = false;
        let response = egui::Modal::new(egui::Id::new("session_dialog")).show(ctx, |ui| {
            ui.set_width((ctx.screen_rect().width() - 72.).clamp(180., 420.));
            ui.heading(heading);
            if let Some(m) = self.browser_library().maps.get(self.browser_selected()) {
                ui.add(egui::Label::new(format!("{}  ·  {}", m.title, m.version)).truncate());
            }
            ui.weak(Setup::current(self).label());
            ui.separator();
            let valid = match task {
                Task::Save => {
                    let input = ui.add(
                        egui::TextEdit::singleline(&mut d.text)
                            .hint_text(ritsu_lang::tr("session.name"))
                            .char_limit(80)
                            .desired_width(f32::INFINITY),
                    );
                    if d.focus {
                        input.request_focus();
                    }
                    confirm = input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    ui.weak(ritsu_lang::tr("session.about"));
                    !d.text.trim().is_empty()
                }
                Task::Choose { list, delete } => {
                    if list.is_empty() {
                        ui.weak(ritsu_lang::tr("session.empty"));
                    }
                    egui::ScrollArea::vertical()
                        .max_height((ctx.screen_rect().height() * 0.32).min(220.))
                        .show(ui, |ui| {
                            for s in list.iter() {
                                let row = ui.selectable_label(
                                    d.text == s.name,
                                    format!("{}  ·  {}", s.name, s.config.label()),
                                );
                                if row.clicked() {
                                    d.text = s.name.clone();
                                }
                                if !*delete && row.double_clicked() {
                                    confirm = true;
                                }
                            }
                        });
                    if *delete && !d.text.is_empty() {
                        ui.label(ritsu_lang::fill("session.sure", &[("name", &d.text)]));
                    }
                    !d.text.is_empty()
                }
                Task::Tempo(t) => t.controls(ui, &mut d.text, d.focus, &mut confirm),
            };
            if let Some(error) = &d.error {
                ui.colored_label(ui.visuals().error_fg_color, ritsu_lang::said(error));
            }
            ui.horizontal(|ui| {
                let color = if matches!(task, Task::Choose { delete: true, .. }) {
                    ui.visuals().error_fg_color
                } else {
                    ui.visuals().hyperlink_color
                };
                confirm |= ui
                    .add_enabled(
                        valid,
                        egui::Button::new(RichText::new(action).color(color).strong()),
                    )
                    .clicked();
                cancel = ui.button(ritsu_lang::tr("set.cancel")).clicked();
            });
            confirm &= valid && !d.focus;
            d.focus = false;
        });
        if cancel || response.should_close() {
            return;
        }
        if confirm {
            let result = self.ready_for_session().and_then(|_| match task {
                Task::Save => self.save_session(&d.text),
                Task::Choose { list, delete } => list
                    .iter()
                    .find(|s| s.name == d.text)
                    .ok_or_else(|| "Select a session.".to_string())
                    .and_then(|s| self.choose_session(s, *delete)),
                Task::Tempo(t) => t.apply(self, &d.text),
            });
            match result {
                Ok(()) => return,
                Err(e) => d.error = Some(e),
            }
        }
        self.sessions = d;
    }
}
#[cfg(test)]
mod tests;
