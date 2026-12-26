//! Settings, over whichever screen is open. Everything is on one page, applies
//! at once and is saved by the desktop shortly after. The layout follows the
//! approved preview, the behaviour ppy's SettingsPanel (MIT).
mod devices;
mod find;
mod interface;
mod keep;
mod keys;
mod misses;
mod overlay;
mod page;
mod precalc;
mod profiler;
mod profiles;
mod row;
mod setup;
mod shell;
pub mod shortcuts;
pub(crate) mod skin;
mod tablet;
#[cfg(test)]
mod tests;
mod tree;
mod twitch;

pub(crate) use find::rows as find_rows;
pub use setup::stable_skins;

use egui::{Context, Id};
use ritsu_contracts::{Action, PrecalcStatus, ProfileStatus, Settings, SkinChoice, volume::Meter};
use ritsu_framework::ui::{escape, keyboard};
use std::{collections::VecDeque, path::PathBuf};

/// A screen that a setting changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Seen {
    Home,
    Select,
    Mods,
    Library,
    Get,
    Profile,
    Play,
}

/// What takes the place of the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Pane {
    #[default]
    None,
    Keys,
    Interface,
}

/// What the settings read and change.
#[derive(Default)]
pub(super) struct Host {
    ctx: Context,
    /// As they are being changed, before they are saved.
    now: Settings,
    usual: Settings,
    pub local: crate::preferences::Local,
    /// The loaded skin, empty for Argon. It may not be in the library yet.
    pub skin: String,
    pub skins: Vec<SkinChoice>,
    /// A folder of skins that are not listed yet.
    pub more_skins: Option<PathBuf>,
    skin_name: String,
    skin_of: Option<(PathBuf, String)>,
    /// Every guide shows again.
    pub forget_guides: bool,
    /// Asks for the window of the data folders.
    pub manage: bool,
    pub can_manage: bool,
    pub gpu: bool,
    bench_repeat: bool,
    bench_selected: bool,
    bench_recorded: bool,
    pub status: ProfileStatus,
    pub precalc: PrecalcStatus,
    pub twitch: ritsu_contracts::twitch::Status,
    devices: devices::Devices,
    /// The screen under the panel.
    pub behind: Option<Seen>,
    /// The one to show there instead.
    pub go: Option<Seen>,
    asked: VecDeque<Action>,
    leaving: bool,
    /// The setting that asks before it acts.
    asking: Option<&'static str>,
    /// A text that is saved once it is left.
    typing: bool,
    pane: Pane,
    keys: keys::State,
}

impl Host {
    fn ask(&mut self, action: Action) {
        self.asked.push_back(action);
    }
    /// Shows the screen that a part changes, never during a game.
    fn visit(&mut self, part: &tree::Part) {
        let playing = self.behind.is_none_or(|seen| seen == Seen::Play);
        self.go = match part.id {
            "menus" => Some(Seen::Home),
            "select" => Some(Seen::Select),
            "mods" => Some(Seen::Mods),
            "lists" => Some(Seen::Library),
            "profile_page" => Some(Seen::Profile),
            _ => None,
        }
        .filter(|to| !playing && self.behind != Some(*to));
    }
    /// The same for what opens another screen.
    fn leave(&mut self, action: Action) {
        self.ask(action);
        self.leaving = true;
    }
}

#[derive(Default)]
pub(super) struct SettingsPanel {
    open: bool,
    pub host: Host,
    page: page::Page,
    keep: keep::Keep,
    motion: shell::Motion,
    editor: interface::Editor,
    /// The interface when its workshop was opened, to compare.
    before: ritsu_contracts::interface::InterfaceSettings,
    wizard: Option<setup::Wizard>,
}

impl crate::Client {
    /// A volume changed outside the settings, which may be open.
    pub fn sync_volumes(&mut self, volumes: crate::Volumes) {
        if self.settings.open {
            for (meter, value) in Meter::ALL.into_iter().zip(volumes) {
                *self.settings.host.now.volume_mut(meter) = value;
            }
        }
    }
    /// The settings being changed: their volumes are heard at once.
    pub fn draft_settings(&self) -> Option<&Settings> {
        self.settings.open.then_some(&self.settings.host.now)
    }
}

impl SettingsPanel {
    pub fn open(&mut self, current: &Settings) {
        self.open = true;
        self.wizard = None;
        self.motion = Default::default();
        self.page.open();
        self.keep = Default::default();
        self.editor = Default::default();
        let host = &mut self.host;
        host.now.clone_from(current);
        host.asked.clear();
        host.leaving = false;
        host.go = None;
        host.asking = None;
        host.pane = Pane::None;
        host.keys = Default::default();
    }

    /// By its name in the code, such as `profiles`.
    pub fn select_category(&mut self, id: &str) -> bool {
        let known = tree::ALL.iter().find(|category| category.id == id);
        if let Some(category) = known {
            self.host.pane = Pane::None;
            self.page.go(page::To::Category(category.id));
        }
        known.is_some()
    }

    pub(super) fn open_interface(&mut self) {
        self.host.pane = Pane::Interface;
        self.before.clone_from(&self.host.now.interface);
        self.page.go(page::To::Category("appearance"));
    }

    /// The Interface Workshop starts from the mod screen.
    pub(super) fn show_mods(&mut self) {
        self.editor.show_mods();
    }

    pub(super) fn interface_open(&self) -> bool {
        self.open && self.host.pane == Pane::Interface
    }

    /// Its categories are there, not the setup or what takes their place.
    pub(super) fn on_page(&self) -> bool {
        self.open && self.wizard.is_none() && self.host.pane == Pane::None
    }
    /// What is looked for.
    pub(super) fn looked_for(&self) -> &str {
        &self.page.search
    }
    /// Turned off from the guide itself, maybe over the settings.
    pub(super) fn host_guides_off(&mut self) {
        self.host.now.guides.open = false;
    }

    /// Lends the settings to the screen behind for as long as it is drawn.
    pub(super) fn lend(&mut self) -> Settings {
        std::mem::take(&mut self.host.now)
    }
    pub(super) fn give_back(&mut self, now: Settings) {
        self.host.now = now;
    }
    /// Whether the screen behind follows what is being changed.
    pub(super) fn previews(&self) -> bool {
        self.open && !(self.interface_open() && self.editor.comparing)
    }

    /// Nothing is open once this returns true.
    pub(super) fn dismiss_for_replay(&mut self, current: &Settings) -> bool {
        if self.open && self.keep.pending(current, &self.host.now) {
            return false;
        }
        self.open = false;
        self.motion = Default::default();
        true
    }
    pub fn is_open(&self) -> bool {
        self.open
    }
    /// The profile changed: what it had does not go to the next one.
    pub(super) fn other_profile(&mut self) {
        self.keep.fresh = true;
    }

    pub fn show(&mut self, ctx: &Context, current: &Settings, error: Option<&str>) -> Action {
        if !self.open {
            return Action::None;
        }
        // Asked first: it reads the keys before anything takes them.
        keyboard(ctx);
        self.host.ctx = ctx.clone();
        self.host.typing = false;
        self.keep.follow(current, &mut self.host.now);
        skin::follow(&mut self.host);
        keys::capture(&mut self.host, ctx);
        // The popups of egui close by themselves.
        let popup = ctx.memory(|m| m.any_popup_open());
        let mut close = !popup && escape(ctx, Id::new("settings-overlay"));
        if self.host.pane == Pane::Interface {
            let back = !popup && escape(ctx, Id::new("settings-pane"));
            if self.editor.preview_input(ctx, back) {
                let layout = if self.editor.comparing {
                    &self.before
                } else {
                    &self.host.now.interface
                };
                self.editor.preview_boxes(ctx, layout);
                return Action::None;
            }
            if back {
                self.host.pane = Pane::None;
            }
        }
        if !self.host.keys.waits() {
            close |= shortcuts::consume(ctx, shortcuts::Command::Settings);
        }
        let was = self.host.pane;
        let shown = shell::show(
            ctx,
            &mut self.motion,
            &mut self.host,
            &mut self.page,
            &mut self.editor,
            &self.before,
            error,
        );
        close |= shown.outside;
        if self.host.pane == Pane::Interface && was != Pane::Interface {
            self.before.clone_from(&self.host.now.interface);
        }
        if self.host.pane != Pane::Interface {
            self.editor.comparing = false;
        }
        self.finish(ctx, current, close, shown.width)
    }

    /// Hands over what changed, then what was asked, one thing a frame.
    fn finish(&mut self, ctx: &Context, current: &Settings, close: bool, width: f32) -> Action {
        let host = &mut self.host;
        let held = ctx.input(|i| i.pointer.any_down());
        let time = ctx.input(|i| i.time);
        let at_once = close || !host.asked.is_empty();
        let quiet = !held && !host.typing;
        let saved = self.keep.save(current, &host.now, time, quiet, at_once);
        let action = match saved {
            Some(next) => Action::Settings(next),
            None => host.asked.pop_front().unwrap_or(Action::None),
        };
        if close || host.leaving && host.asked.is_empty() {
            self.motion.dismiss(ctx, width);
            ctx.memory_mut(|mem| {
                if let Some(id) = mem.focused() {
                    mem.surrender_focus(id);
                }
            });
            self.host.keys.stop();
            self.open = false;
        } else if !host.asked.is_empty() || self.keep.pending(current, &host.now) {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
        action
    }
}
