//! The bar above most screens, with its music player and notifications.
//! Based on the Ritsu / ppy toolbar (MIT).
mod draw;
pub(crate) use draw::mode as mode_icon;
mod layout;
#[cfg(test)]
mod tests;
mod time;

use crate::{
    media,
    notices::Follow,
    shortcuts::{Command as Cmd, consume},
};
use egui::{Area, Context, Id, Order, Rect, Sense, TextureId, pos2, vec2};
use ritsu_contracts::{
    Action, Clock, LocalAction, View,
    interface::{Placement, Slot},
    profiles::Ruleset,
};
use ritsu_framework::ui::{
    drawing, escape,
    kit::{Entry, Menu, Select},
    motion,
};
use ritsu_lang::{fill, tr};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Destination {
    Ranked,
    Profiles,
    /// Where a profile is created.
    NewProfile,
    Queue,
    Collections,
    Catalogue,
    /// Search and commands.
    Palette,
    None,
    Home,
    Settings,
    Select,
    Mode(Ruleset),
    Workshop,
    InterfaceEditor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Popup {
    Music,
    Notices,
}

/// What the bar shows of the rest of the client. A screen of its own, like
/// the launch or the workshop, keeps showing the last known values.
#[derive(Clone, Default)]
pub(crate) struct Live {
    mode: Ruleset,
    title: String,
    /// Nothing plays, or it is paused.
    still: bool,
    volume: f32,
    muted: bool,
    unread: usize,
    /// Part done of the downloads on their way.
    running: Option<f32>,
    profile: String,
    picture: Option<TextureId>,
    clock: Clock,
    clock_24h: bool,
    hide: bool,
    placement: Placement,
}

#[derive(Clone, Default)]
struct State {
    popup: Option<Popup>,
    /// A click outside closes it with the next frame, so nothing behind reacts.
    closing: bool,
    /// The actions on the profile are open.
    profiles: bool,
    /// To open them with the next frame.
    asked: bool,
    /// Put away by the player until they ask for it again.
    gone: bool,
    screen: Option<Destination>,
    live: Live,
    time: time::Time,
}

fn state_id() -> Id {
    Id::new("ritsu-topbar-state")
}
fn state<T>(ctx: &Context, read: impl FnOnce(&mut State) -> T) -> T {
    ctx.data_mut(|d| read(d.get_temp_mut_or_default::<State>(state_id())))
}

/// Puts the bar away while the logo is alone, even under the pointer.
pub(crate) fn tuck(ctx: &Context, tucked: bool) {
    ctx.data_mut(|d| d.insert_temp(Id::new("topbar-tucked"), tucked));
}

/// Something of the bar covers the screen, which must not react.
pub(crate) fn is_open(ctx: &Context) -> bool {
    state(ctx, |s| s.popup.is_some() || s.profiles)
}

/// The actions on the profile, without the pointer.
pub fn open_profiles(ctx: &Context) {
    state(ctx, |s| s.asked = true);
}

/// Opens the music player or the notifications.
pub(crate) fn open(ctx: &Context, popup: Popup) {
    state(ctx, |s| s.popup = Some(popup));
}

/// The player put the bar away.
pub(crate) fn is_gone(ctx: &Context) -> bool {
    state(ctx, |s| s.gone)
}

/// Puts the bar away or brings it back. Returns what to say about it.
pub(crate) fn toggle(ctx: &Context) -> String {
    let gone = state(ctx, |s| {
        s.gone = !s.gone;
        s.gone
    });
    said(ctx, gone)
}
fn said(ctx: &Context, gone: bool) -> String {
    if gone {
        let key = Cmd::ToggleBar.active(ctx).label();
        fill("bar.hidden", &[("key", &key)])
    } else {
        tr("bar.shown").into()
    }
}

/// The list behind the bell is open.
pub(crate) fn shows_notices(ctx: &Context) -> bool {
    state(ctx, |s| s.popup == Some(Popup::Notices))
}

/// One unit: ten pixels in 1080p, and never too small to read.
pub(crate) fn unit(screen: Rect) -> f32 {
    (screen.width() / 192.)
        .min(screen.height() / 108.)
        .max(7.4)
        .min(screen.width() / layout::NARROWEST)
}

pub(crate) fn height(ctx: &Context) -> f32 {
    layout::HEIGHT * unit(ctx.screen_rect())
}

pub(super) fn selection_height(ctx: &Context, p: Placement) -> f32 {
    if !p.visible {
        return 0.;
    }
    let widest = ctx.screen_rect().width() * layout::HEIGHT / layout::NARROWEST;
    (height(ctx) * p.scale).min(widest)
}

pub(super) fn bar_rect(screen: Rect, h: f32, p: Placement) -> Rect {
    let unit = (screen.width() / 1366.).min(screen.height() / 768.);
    let offset = vec2(p.offset[0], p.offset[1]) * unit;
    let width = (screen.width() - offset.x.abs())
        .max(layout::NARROWEST * h / layout::HEIGHT)
        .min(screen.width());
    let x = offset.x.clamp(0., (screen.width() - width).max(0.));
    let y = offset.y.clamp(0., (screen.height() - h).max(0.));
    Rect::from_min_size(screen.min + vec2(x, y), vec2(width, h))
}

/// Where the volume is written: under the music button, for this frame.
fn anchor_id() -> Id {
    Id::new("ritsu-topbar-volume")
}

/// Says the new volume for a moment after a change, `age` seconds ago. Called
/// after the screen, whatever it is.
pub fn volume_bubble(ctx: &Context, volume: f32, muted: bool, age: f32) {
    const STAYS: f32 = 1.2;
    if age > STAYS + 0.2 {
        return;
    }
    let pass = ctx.cumulative_pass_nr();
    let anchor = ctx
        .data(|d| d.get_temp::<(u64, Rect)>(anchor_id()))
        .filter(|(seen, _)| *seen == pass)
        .map(|(_, rect)| rect);
    draw::bubble(
        ctx,
        unit(ctx.screen_rect()),
        anchor,
        volume,
        muted,
        1. - ((age - STAYS) / 0.2).clamp(0., 1.),
    );
}

/// For screens of their own: settings, main menu and Song Select only.
pub(crate) fn show(ctx: &Context, current: Destination, enabled: bool) -> Destination {
    let mut state = begin(ctx, current, enabled);
    state.popup = None;
    let enabled = enabled && !ctx.memory(|m| m.any_popup_open());
    let mut hit = draw::Hit::new();
    if enabled && consume(ctx, Cmd::Settings) {
        hit.go = Some(Destination::Settings);
    }
    bar(ctx, &mut state, current, enabled, false, &mut hit);
    ctx.data_mut(|d| d.insert_temp(state_id(), state));
    hit.go.unwrap_or(Destination::None)
}

fn begin(ctx: &Context, current: Destination, enabled: bool) -> State {
    let mut state = state(ctx, |s| s.clone());
    if !enabled || state.screen != Some(current) || std::mem::take(&mut state.closing) {
        state.popup = None;
    }
    state.screen = Some(current);
    let live = &state.live;
    state.time.tick(ctx, live.clock_24h);
    state
}

/// Draws the bar where it belongs. Returns the place of its bottom edge.
fn bar(
    ctx: &Context,
    state: &mut State,
    current: Destination,
    enabled: bool,
    full: bool,
    hit: &mut draw::Hit,
) -> f32 {
    let screen = ctx.screen_rect();
    let placement = if current == Destination::Select {
        state.live.placement
    } else {
        Placement::default()
    };
    let h = selection_height(ctx, placement);
    if h <= 0. {
        return screen.top();
    }
    let resting = bar_rect(screen, h, placement);
    let tucked = current == Destination::Home
        && ctx.data(|d| d.get_temp::<bool>(Id::new("topbar-tucked")) == Some(true));
    let away = enabled
        && current != Destination::Workshop
        && state.live.hide
        && !ctx.input(|i| {
            i.pointer
                .hover_pos()
                .is_some_and(|p| p.y < resting.bottom())
        });
    let hidden = state.gone || (tucked || away) && state.popup.is_none() && !state.profiles;
    let slide = motion::toggle(ctx, Id::new("hide-toolbar"), hidden, 0.2);
    let bounds = resting.translate(vec2(0., -slide * (resting.bottom() - screen.top())));
    if bounds.bottom() <= screen.top() {
        return screen.top();
    }
    Area::new(Id::new("ritsu-topbar"))
        .order(Order::Middle)
        .fixed_pos(bounds.min)
        .constrain(false)
        .default_size(bounds.size())
        .fade_in(false)
        .sense(Sense::hover())
        .show(ctx, |ui| {
            ui.set_min_size(bounds.size());
            draw::bar(ui, bounds, state, current, enabled, full, hit);
        });
    ctx.move_to_top(egui::LayerId::new(Order::Middle, Id::new("ritsu-topbar")));
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        d.insert_temp(anchor_id(), (pass, hit.music));
        if hit.over_music {
            d.insert_temp(crate::wheel_id(), pass);
        }
    });
    bounds.bottom()
}

/// Between the screen and an open panel, so nothing behind reacts, not even to
/// the pointer passing over it. True when it is clicked.
fn shield(ctx: &Context) -> bool {
    let screen = ctx.screen_rect();
    Area::new(Id::new("ritsu-topbar-shield"))
        .order(Order::Middle)
        .fixed_pos(screen.min)
        .constrain(false)
        .default_size(screen.size())
        .fade_in(false)
        .show(ctx, |ui| {
            let hit = ui.allocate_rect(screen, Sense::click());
            hit.clicked() || hit.secondary_clicked()
        })
        .inner
}

impl crate::Client {
    /// The bar with everything it opens. The screen comes after it, and does
    /// not react while `is_open`.
    pub(crate) fn top_bar(
        &mut self,
        ctx: &Context,
        view: &View<'_>,
        current: Destination,
        enabled: bool,
        action: &mut Action,
    ) -> Destination {
        let mut state = begin(ctx, current, enabled);
        let opened = state.popup;
        let enabled = enabled && !ctx.memory(|m| m.any_popup_open());
        let list_open = Select::is_open(ctx);
        let mut hit = draw::Hit::new();
        if enabled {
            self.bar_keys(ctx, current, &mut state, &mut hit, view, action);
        }
        state.live = self.live(ctx, view, state.popup);
        let outside = (state.popup.is_some() || state.profiles) && shield(ctx);
        let bottom = bar(ctx, &mut state, current, enabled, true, &mut hit);
        if hit.clock {
            let mut bar = view.settings.bar.clone();
            bar.clock = bar.clock.next();
            *action = Action::Bar(bar);
        }
        if let Some(popup) = hit.popup {
            state.popup = (state.popup != Some(popup)).then_some(popup);
            ctx.request_repaint();
        }
        self.profile_menu(ctx, &mut state, &mut hit, action);

        let screen = ctx.screen_rect();
        let u = unit(screen);
        let mut go = hit.go.unwrap_or(Destination::None);
        if go != Destination::None {
            state.popup = None;
        }
        let slides = [Popup::Music, Popup::Notices].map(|popup| {
            let id = Id::new(("ritsu-topbar-panel", popup == Popup::Music));
            let target = f32::from(state.popup == Some(popup));
            motion::animate(ctx, id, target, 0., 0.25, motion::out_expo)
        });
        if let Some(popup) = state.popup {
            let slide = slides[usize::from(popup == Popup::Notices)];
            let top = (bottom + 0.8 * u).max(screen.top() + u) - (1. - slide) * 2. * u;
            let corner = pos2(screen.right() - u, top);
            match popup {
                Popup::Music => {
                    let select = current == Destination::Select;
                    if self.music_panel(ctx, view, corner, u, select, action) {
                        go = Destination::Select;
                    }
                }
                Popup::Notices => {
                    if let Some(follow) = self.notices_panel(ctx, corner, u) {
                        state.popup = None;
                        self.follow_notice(view, follow, action, &mut go);
                    }
                }
            }
            state.closing = outside && !list_open;
            if state.closing {
                ctx.request_repaint();
            }
            if go != Destination::None {
                state.popup = None;
            }
        }
        if opened == Some(Popup::Notices) && (state.popup != opened || state.closing) {
            self.notices.read();
        }
        ctx.data_mut(|d| d.insert_temp(state_id(), state));
        go
    }
    fn live(&mut self, ctx: &Context, view: &View<'_>, popup: Option<Popup>) -> Live {
        let running = self.catalogue.running();
        let done: f32 = running.iter().filter_map(|run| run.done).sum();
        Live {
            mode: self.mode.ruleset,
            title: view
                .maps
                .get(view.selected)
                .map_or(String::new(), |map| map.title.clone()),
            still: self.media.still(),
            volume: view.settings.master,
            muted: self.media.muted,
            unread: if popup == Some(Popup::Notices) {
                0
            } else {
                self.notices.unread()
            },
            running: (!running.is_empty()).then(|| done / running.len() as f32),
            profile: self.settings.local.profile_name().into(),
            picture: self.player_avatar(ctx),
            clock: view.settings.bar.clock,
            clock_24h: view.settings.clock_24h,
            hide: view.settings.hide_toolbar,
            placement: view.settings.interface.placement(Slot::TopBar),
        }
    }

    fn bar_keys(
        &mut self,
        ctx: &Context,
        current: Destination,
        state: &mut State,
        hit: &mut draw::Hit,
        view: &View<'_>,
        action: &mut Action,
    ) {
        if state.popup.is_some() && escape(ctx, state_id()) {
            state.popup = None;
        }
        let modes = [
            (Cmd::Standard, Ruleset::Osu),
            (Cmd::Taiko, Ruleset::Taiko),
            (Cmd::Catch, Ruleset::Catch),
            (Cmd::Mania, Ruleset::Mania),
        ];
        let screens = [
            (Cmd::Settings, Destination::Settings),
            (Cmd::MainMenu, Destination::Home),
            (Cmd::GetBeatmaps, Destination::Catalogue),
            (Cmd::Profile, Destination::Profiles),
            (Cmd::Find, Destination::Palette),
        ];
        let modes = modes.map(|(cmd, mode)| (cmd, Destination::Mode(mode)));
        for (cmd, to) in screens.into_iter().chain(modes) {
            if consume(ctx, cmd) {
                hit.go = Some(to);
            }
        }
        if consume(ctx, Cmd::Music) {
            hit.popup = Some(Popup::Music);
        }
        if consume(ctx, Cmd::Notifications) {
            hit.popup = Some(Popup::Notices);
        }
        if consume(ctx, Cmd::ToggleBar) {
            state.gone = !state.gone;
            self.notices.say(said(ctx, state.gone));
        }
        if current == Destination::Home || state.popup == Some(Popup::Music) {
            if consume(ctx, Cmd::PreviousTrack) {
                self.change_song(view, true, action);
            }
            if consume(ctx, Cmd::PauseTrack) {
                self.media.request(media::Transport::Toggle);
            }
            if consume(ctx, Cmd::NextTrack) {
                self.change_song(view, false, action);
            }
        }
    }

    /// Right click on the profile: another one, a new one, or the ranking.
    fn profile_menu(
        &mut self,
        ctx: &Context,
        state: &mut State,
        hit: &mut draw::Hit,
        action: &mut Action,
    ) {
        let owner = Id::new("ritsu-topbar-profiles");
        if hit.switch || std::mem::take(&mut state.asked) {
            let u = unit(ctx.screen_rect());
            Menu::open(ctx, owner, hit.profile.right_bottom() + vec2(0., 0.6 * u));
            state.popup = None;
            state.profiles = true;
        }
        if !state.profiles {
            return;
        }
        let (active, profiles) = self.player_list();
        let mut entries: Vec<_> = profiles
            .iter()
            .map(|(id, name)| {
                let icon = if id == active {
                    drawing::CHECK
                } else {
                    drawing::USER
                };
                Entry::new(name, icon)
            })
            .collect();
        entries.push(Entry::new(tr("bar.new_profile"), drawing::PLUS).apart());
        entries.push(Entry::new(tr("bar.ranked"), drawing::GLOBE));
        let ui = egui::Ui::new(ctx.clone(), owner.with("ui"), egui::UiBuilder::new());
        if let Some(row) = Menu::show(&ui, owner, unit(ctx.screen_rect()), &entries) {
            match profiles.get(row) {
                Some((id, _)) if id == active => {}
                Some((id, _)) => *action = Action::Local(LocalAction::Switch(id.clone())),
                None if row == profiles.len() => hit.go = Some(Destination::NewProfile),
                None => hit.go = Some(Destination::Ranked),
            }
        }
        state.profiles = Menu::is_open(ctx);
    }

    pub(crate) fn follow_notice(
        &mut self,
        view: &View<'_>,
        follow: Follow,
        action: &mut Action,
        go: &mut Destination,
    ) {
        let row = |set: &str| {
            let found =
                |map: &ritsu_contracts::MapInfo| map.catalogue.set_id.as_deref() == Some(set);
            view.maps.iter().position(found)
        };
        match follow {
            Follow::Retry(sets) => self.download(sets),
            Follow::Play(set) => match row(&set) {
                Some(row) => {
                    self.reveal_difficulty(row);
                    *action = Action::PlayRow(row);
                    *go = Destination::Select;
                }
                // It belongs to another mode.
                None => *go = Destination::Select,
            },
            Follow::Show(set) => {
                if let Some(row) = row(&set) {
                    self.reveal_difficulty(row);
                    *action = Action::Select(row);
                }
                *go = Destination::Select;
            }
        }
    }
}
