//! Settings, over whichever screen is open. Everything is on one page, applies
//! at once and is saved by the desktop shortly after. The layout follows the
//! approved preview, the behaviour ppy's SettingsPanel (MIT).
pub(crate) mod atelier;
mod bar;
mod devices;
mod edit;
mod find;
mod keep;
mod keys;
mod misses;
mod page;
mod parts;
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
pub(crate) use parts::name as part_name;
pub(crate) use setup::{clients, sources};
pub use setup::{source_state, stable_skins};
pub(crate) use tree::folder;

use egui::{Context, Id};
use ritsu_contracts::{Action, PrecalcStatus, ProfileStatus, Settings, SkinChoice, volume::Meter};
use ritsu_framework::ui::{escape, keyboard};
use std::{collections::VecDeque, path::PathBuf};

/// A screen that a setting changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Seen {
    Home,
    Select,
    Mods,
    Library,
    Get,
    Profile,
    /// The page before a play.
    Launch,
    Play,
    /// Pause and fail, only in the workshop.
    Pause,
    Results,
}

/// What takes the place of the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Pane {
    #[default]
    None,
    Keys,
    /// The screen itself, with frames over it.
    Edit,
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
    pub clients: bool,
    pub can_manage: bool,
    /// The Interface Workshop shows any screen, so it opens from the menus.
    pub can_workshop: bool,
    pub gpu: bool,
    bench_repeat: bool,
    bench_selected: bool,
    bench_recorded: bool,
    pub status: ProfileStatus,
    pub precalc: PrecalcStatus,
    pub trial_ready: bool,
    pub restart_trial: bool,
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
        let apart = [Seen::Play, Seen::Launch, Seen::Results];
        let playing = self.behind.is_none_or(|seen| apart.contains(&seen));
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
    edit: edit::Edit,
    atelier: atelier::Atelier,
    /// The page of the settings was there before what took its place.
    paged: bool,
    /// The workshop was on the screen with the last frame.
    inside: bool,
    /// Where the bar leads once the workshop is closed.
    errand: Option<crate::Errand>,
    /// The page of a play was drawn this frame.
    pub launching: bool,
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
        self.edit = Default::default();
        self.atelier = Default::default();
        self.inside = false;
        self.paged = false;
        self.errand = None;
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
        self.page.go(page::To::Category("appearance"));
    }
    /// What the workshop shows now. It is over the screen `behind`.
    pub(super) fn scene(
        &mut self,
        ctx: &Context,
        behind: Option<Seen>,
        current: &Settings,
    ) -> (crate::stand_in::Scene, Settings) {
        let screen = ctx.screen_rect();
        if !std::mem::replace(&mut self.inside, true) {
            self.atelier.begin(behind, screen);
        }
        self.atelier.stops(ctx);
        self.atelier.top = crate::topbar::taken(ctx);
        let scene = self.atelier.scene(screen);
        // The screen that is tried behaves as if nothing was over it.
        self.open = !scene.live;
        let shown = self.atelier.shown(&self.host.now, current);
        (scene, shown.clone())
    }
    pub(super) fn scene_drawn(&mut self, seen: Vec<crate::arrange::Seen>) {
        self.open = true;
        self.atelier.found(seen);
    }
    /// A screen of the workshop is being used for real.
    pub(super) fn trying(&self) -> bool {
        self.inside && self.atelier.testing()
    }
    /// Whether the bar over the workshop reacts, none without a bar.
    pub(super) fn under_bar(&self, ctx: &Context) -> Option<bool> {
        self.atelier
            .barred()
            .then(|| !self.atelier.busy(ctx) && !self.host.typing && !ctx.wants_keyboard_input())
    }
    /// The bar leads somewhere else: what is not saved is asked about first.
    pub(super) fn leave_for(&mut self, errand: crate::Errand) {
        self.errand = Some(errand);
        self.atelier.leave_for_bar();
    }
    /// Once the workshop is closed.
    pub(super) fn take_errand(&mut self) -> Option<crate::Errand> {
        if self.inside {
            None
        } else {
            self.errand.take()
        }
    }
    /// What the bar changed stays when the workshop is saved.
    pub(super) fn hear_bar(&mut self, action: &Action) {
        match action {
            Action::Bar(bar) => self.host.now.bar.clone_from(bar),
            Action::Settings(settings) => self.host.now.offset_ms = settings.offset_ms,
            _ => {}
        }
    }
    /// The screen behind, with this part chosen.
    pub(super) fn open_edit(&mut self, slot: Option<ritsu_contracts::interface::Slot>) {
        self.host.pane = Pane::Edit;
        self.edit.choose(slot);
        self.page.go(page::To::Category("appearance"));
    }

    pub(super) fn interface_open(&self) -> bool {
        self.open && self.host.pane == Pane::Interface
    }
    /// The screen behind is being edited.
    pub(super) fn arranging(&self) -> bool {
        self.open && self.host.pane == Pane::Edit
    }
    /// The guide of the editor that is open.
    pub(super) fn guide_place(&self) -> Option<crate::guide::Place> {
        use crate::guide::Place;
        if self.arranging() {
            let moves = self.host.behind.is_some_and(|seen| seen.page().is_some());
            return Some(if moves {
                Place::Edit
            } else {
                Place::EditOptions
            });
        }
        (self.interface_open() && self.atelier.at_rest()).then_some(Place::Interface)
    }
    /// The arrangement in the hands of the player.
    pub(super) fn edited(&self) -> Option<ritsu_contracts::interface::InterfaceSettings> {
        let on = self.arranging() || self.interface_open();
        on.then(|| self.host.now.interface.clone())
    }
    pub(super) fn edited_part(&self) -> Option<ritsu_contracts::interface::Slot> {
        self.arranging().then(|| self.edit.chosen()).flatten()
    }
    /// Where the parts of that screen are.
    pub(super) fn keys_open(&self) -> bool {
        self.host.pane == Pane::Keys
    }
    pub(super) fn arranged(&mut self, seen: Vec<crate::arrange::Seen>) {
        self.edit.seen = seen;
    }
    pub(super) fn now(&self) -> &Settings {
        &self.host.now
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
        self.open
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
            // What was asked while it closed.
            return self.host.asked.pop_front().unwrap_or(Action::None);
        }
        // Asked first: it reads the keys before anything takes them.
        keyboard(ctx);
        self.host.ctx = ctx.clone();
        self.host.typing = false;
        self.keep.follow(current, &mut self.host.now);
        skin::follow(&mut self.host);
        keys::capture(&mut self.host, ctx);
        if self.host.pane == Pane::Edit {
            let done = self.edit.show(ctx, &mut self.host);
            return self.finish(ctx, current, done, 0.);
        }
        if self.host.pane == Pane::Interface {
            return self.workshop(ctx, current);
        }
        self.paged = true;
        // The popups of egui close by themselves.
        let popup = ctx.memory(|m| m.any_popup_open());
        let mut close = !popup && escape(ctx, Id::new("settings-overlay"));
        if !self.host.keys.waits() {
            close |= shortcuts::consume(ctx, shortcuts::Command::Settings);
        }
        let shown = shell::show(ctx, &mut self.motion, &mut self.host, &mut self.page, error);
        close |= shown.outside;
        self.finish(ctx, current, close, shown.width)
    }

    /// Its changes are only handed over once they are saved.
    fn workshop(&mut self, ctx: &Context, current: &Settings) -> Action {
        let done = self.atelier.show(ctx, &mut self.host, current);
        let time = ctx.input(|i| i.time);
        let saved = done.save.then_some(&self.host.now);
        let saved = saved.and_then(|now| self.keep.save(current, now, time, true, true));
        if self.errand.is_some() && !self.atelier.asks_or_leaves() && !done.leave {
            self.errand = None;
        }
        if done.leave {
            if !done.save {
                self.host.now.clone_from(current);
            }
            self.atelier.end(&mut self.host);
            self.inside = false;
            // It was opened from the settings: they are still there.
            self.open = self.paged && !done.other && self.errand.is_none();
            if done.other {
                self.host.asked.push_back(Action::Workshop);
            }
        }
        match saved {
            Some(next) => Action::Settings(next),
            None => self.host.asked.pop_front().unwrap_or(Action::None),
        }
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
            if width > 0. {
                self.motion.dismiss(ctx, width);
            }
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
