//! Shared local toolbar, based on the Ritsu / ppy toolbar (MIT).
mod icons;
use ritsu_contracts::interface::{Placement, Slot};
use ritsu_contracts::profiles::Ruleset;

use crate::theme::{BACKGROUND, CONTROL, PINK, SECONDARY, TEXT};
use egui::{Align2, Area, Color32, Context, FontId, Id, Key, Modifiers, Order, Rect, Sense, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Destination {
    Ranked,
    Profiles,
    Queue,
    Collections,
    Catalogue,
    None,
    Home,
    Settings,
    Select,
    Standard,
    Taiko,
    Catch,
    Mania,
    Workshop,
    InterfaceEditor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Button {
    SearchMaps,
    Ranked,
    Settings,
    Home,
    Standard,
    Taiko,
    Catch,
    Mania,
    Music,
    Clock,
    Notifications,
    Profile,
}

impl Button {
    fn hint(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::SearchMaps => ("beatmap search", "browse the beatmap catalogue", ""),
            Self::Ranked => ("ranked", "compare local profiles and scores", ""),
            Self::Home => ("home", "return to the main menu", ""),
            Self::Settings => ("settings", "change the way Ritsu works", "Ctrl+O"),
            Self::Standard => ("osu!standard", "play a local beatmap", ""),
            Self::Catch => ("osu!catch", "open Catch song select", ""),
            Self::Mania => ("osu!mania", "open Mania song select", ""),
            Self::Taiko => ("osu!taiko", "open Taiko song select", ""),
            Self::Music => ("current track", "playback and queue", "F6"),
            Self::Clock => ("clock", "click to cycle display modes", ""),
            Self::Notifications => ("notifications", "view local notifications", ""),
            Self::Profile => ("local profile", "view your offline profile", "Ctrl+P"),
        }
    }
}

#[derive(Clone, Default)]
struct Clock {
    mode: usize,
    seconds: u64,
    time: String,
    runtime: String,
    elapsed: u64,
}

fn hms(t: u64) -> String {
    format!("{:02}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
}

#[cfg(windows)]
fn wall_time() -> u64 {
    let mut time = windows_sys::Win32::Foundation::SYSTEMTIME::default();
    // SAFETY: GetLocalTime writes a single SYSTEMTIME synchronously.
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut time) };
    u64::from(time.wHour) * 3600 + u64::from(time.wMinute) * 60 + u64::from(time.wSecond)
}

#[cfg(not(windows))]
fn wall_time() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        % 86400
}

#[derive(Clone)]
struct Preferences {
    clock_24h: bool,
    hide: bool,
    placement: Placement,
    profile: String,
    summary: (f64, f64, usize),
}
fn preferences_id() -> egui::Id {
    egui::Id::new("topbar-preferences")
}
pub(super) fn preferences(
    ctx: &Context,
    s: &ritsu_contracts::Settings,
    name: &str,
    summary: (f64, f64, usize),
) {
    ctx.data_mut(|d| {
        d.insert_temp(
            preferences_id(),
            Preferences {
                clock_24h: s.clock_24h,
                hide: s.hide_toolbar,
                placement: s.interface.placement(Slot::TopBar),
                profile: name.to_owned(),
                summary,
            },
        )
    });
}
/// Puts the bar away while the logo is alone, even under the pointer.
pub(crate) fn tuck(ctx: &Context, tucked: bool) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("topbar-tucked"), tucked));
}
impl Clock {
    fn tick(&mut self, ctx: &Context) {
        let elapsed = ctx.input(|i| i.time) as u64;
        if elapsed != self.elapsed || self.time.is_empty() {
            self.seconds = wall_time();
            self.elapsed = elapsed;
            self.time = if ctx
                .data(|d| d.get_temp::<Preferences>(preferences_id()))
                .is_none_or(|p| p.clock_24h)
            {
                hms(self.seconds)
            } else {
                let hours = self.seconds / 3600;
                format!(
                    "{}:{:02} {}",
                    (hours + 11) % 12 + 1,
                    self.seconds / 60 % 60,
                    if hours < 12 { "AM" } else { "PM" }
                )
            };
            self.runtime = format!("running {}", hms(elapsed));
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
    }
}

#[derive(Clone, Default)]
struct State {
    clock: Clock,
    popup: Option<Button>,
    screen: Option<Destination>,
}

fn state_id() -> Id {
    Id::new("ritsu-topbar-state")
}

/// The embedded Stable profile card shares the toolbar's popup, even when hidden.
pub(crate) fn open_profile(ctx: &Context) {
    ctx.data_mut(|d| {
        let state = d.get_temp_mut_or_default::<State>(state_id());
        state.popup = Some(Button::Profile);
    });
    ctx.request_repaint();
}

pub(crate) fn is_open(ctx: &Context) -> bool {
    ctx.data(|d| {
        d.get_temp::<State>(state_id())
            .is_some_and(|s| s.popup.is_some())
    })
}

pub(crate) fn height(ctx: &Context) -> f32 {
    let rect = ctx.screen_rect();
    38. * (rect.height() / 720.).min(rect.width() / 580.)
}

pub(super) fn selection_height(ctx: &Context, p: Placement) -> f32 {
    if !p.visible {
        return 0.;
    }
    (height(ctx) * p.scale).min(ctx.screen_rect().width() * 38. / 580.)
}

pub(super) fn bar_rect(screen: Rect, h: f32, p: Placement) -> Rect {
    let unit = (screen.width() / 1366.).min(screen.height() / 768.);
    let offset = vec2(p.offset[0], p.offset[1]) * unit;
    let width = (screen.width() - offset.x.abs())
        .max(580. * h / 38.)
        .min(screen.width());
    let x = offset.x.clamp(0., (screen.width() - width).max(0.));
    let y = offset.y.clamp(0., (screen.height() - h).max(0.));
    Rect::from_min_size(screen.min + vec2(x, y), vec2(width, h))
}

fn shortcut(ctx: &Context) -> Option<Button> {
    if ctx.wants_keyboard_input() {
        return None;
    }
    use crate::shortcuts::{Command as Cmd, consume};
    [
        (Cmd::Settings, Button::Settings),
        (Cmd::Profile, Button::Profile),
        (Cmd::Music, Button::Music),
    ]
    .into_iter()
    .find_map(|(cmd, item)| consume(ctx, cmd).then_some(item))
}

pub(crate) fn show(ctx: &Context, current: Destination, title: &str, enabled: bool) -> Destination {
    with_panel(ctx, current, title, enabled, None, Ruleset::Osu)
}
pub(crate) fn with_panel(
    ctx: &Context,
    current: Destination,
    title: &str,
    enabled: bool,
    mut panel: Option<crate::media::Panel<'_, '_>>,
    mode: Ruleset,
) -> Destination {
    use Button::*;
    let mut state = ctx.data_mut(|d| d.get_temp::<State>(state_id()).unwrap_or_default());
    if !enabled || state.screen != Some(current) {
        state.popup = None;
    }
    state.screen = Some(current);
    state.clock.tick(ctx);
    let enabled = enabled && !ctx.memory(|m| m.any_popup_open());
    let mut pressed = if enabled { shortcut(ctx) } else { None };
    if enabled
        && state.popup.is_some()
        && !ctx.wants_keyboard_input()
        && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
    {
        state.popup = None;
    }
    let screen = ctx.screen_rect();
    let prefs = ctx.data(|d| d.get_temp::<Preferences>(preferences_id()));
    let placement = if current == Destination::Select {
        prefs.as_ref().map(|p| p.placement).unwrap_or_default()
    } else {
        Placement::default()
    };
    let h = selection_height(ctx, placement);
    if h == 0. && !matches!(pressed, Some(Music | Profile)) && state.popup.is_none() {
        state.popup = None;
        ctx.data_mut(|d| d.insert_temp(state_id(), state));
        return if pressed == Some(Settings) {
            Destination::Settings
        } else {
            Destination::None
        };
    }
    let s = if h == 0. {
        (screen.height() / 720.).clamp(0.8, 2.)
    } else {
        h / 38.
    };
    let resting = bar_rect(screen, h, placement);
    let tucked = current == Destination::Home
        && ctx.data(|d| d.get_temp::<bool>(Id::new("topbar-tucked")) == Some(true));
    let away = enabled
        && current != Destination::Workshop
        && prefs.as_ref().is_some_and(|p| p.hide)
        && !ctx.input(|i| {
            i.pointer
                .hover_pos()
                .is_some_and(|p| p.y < resting.bottom())
        });
    let hidden = (tucked || away) && state.popup.is_none() && pressed.is_none();
    let slide = ritsu_framework::ui::motion::toggle(ctx, Id::new("hide-toolbar"), hidden, 0.2);
    let bounds = resting.translate(vec2(0., -slide * (resting.bottom() - screen.top())));
    let clock_width = [124., 98., 82., 40.][state.clock.mode];
    let mut anchor = bounds.right();
    if h > 0. {
        Area::new(Id::new("ritsu-topbar"))
            .order(Order::Middle)
            .fixed_pos(bounds.min)
            .constrain(false)
            .default_size(bounds.size())
            .fade_in(false)
            .sense(Sense::hover())
            .show(ctx, |ui| {
                ui.set_min_size(bounds.size());
                let p = ui.painter();
                p.rect_filled(bounds, 0, Color32::from_rgba_unmultiplied(25, 25, 32, 78));
                let mut left = bounds.left();
                let mut right = bounds.right();
                for (button, width, from_right) in [
                    (Settings, 52.5, false),
                    (Home, 52.5, false),
                    (Standard, 37.5, false),
                    (Taiko, 37.5, false),
                    (Catch, 37.5, false),
                    (Mania, 37.5, false),
                    (Profile, 92., true),
                    (Notifications, 38., true),
                    (Clock, clock_width, true),
                    (Music, 59., true),
                    (SearchMaps, 41., true),
                    (Ranked, 41., true),
                ] {
                    if (matches!(button, Ranked | Taiko | Catch | Mania | SearchMaps)
                        && panel.is_none())
                        || (from_right && right - left < width * s)
                    {
                        continue;
                    }
                    let w = width * s;
                    let x = if from_right {
                        right -= w;
                        right
                    } else {
                        left += w;
                        left - w
                    };
                    let rect = Rect::from_min_size(egui::pos2(x, bounds.top()), vec2(w, h));
                    let chip = rect.shrink(5. * s);
                    let id = ui.id().with(button);
                    let response = ui.interact(
                        rect,
                        id,
                        if enabled {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    let hovered = enabled && response.hovered();
                    let selected = panel.is_some()
                        && button
                            == match mode {
                                Ruleset::Osu => Standard,
                                Ruleset::Taiko => Taiko,
                                Ruleset::Catch => Catch,
                                Ruleset::Mania => Mania,
                            };
                    if selected {
                        p.rect_filled(chip.with_min_y(chip.bottom() - 2.5 * s), s, PINK);
                    }
                    let active = selected || state.popup == Some(button);
                    let highlight = ritsu_framework::ui::motion::toggle(
                        ctx,
                        id.with("hover"),
                        hovered || active,
                        0.16,
                    );
                    if button != Clock {
                        for i in 1..=3 {
                            p.rect_filled(
                                chip.expand(i as f32 * s),
                                (9. + i as f32) * s,
                                Color32::from_black_alpha(12),
                            );
                        }
                        p.rect_filled(chip, 9. * s, Color32::from_black_alpha(110));
                    }
                    if highlight > 0. {
                        p.rect_filled(
                            chip,
                            9. * s,
                            Color32::from_white_alpha((56. * highlight) as u8),
                        );
                    }
                    icons::paint(
                        p,
                        chip,
                        s,
                        button,
                        &state.clock,
                        prefs.as_ref().map_or("Local", |p| p.profile.as_str()),
                    );
                    if response.clicked() && enabled {
                        pressed = Some(button);
                    }
                    if pressed.or(state.popup) == Some(button) {
                        anchor = chip.right();
                    }
                    if hovered && state.popup.is_none() {
                        hint(ctx, chip, button, from_right, s);
                    }
                }
            });
    }
    let mut result = Destination::None;
    if let Some(button) = pressed {
        result = match button {
            Home => Destination::Home,
            Settings => Destination::Settings,
            Standard if panel.is_some() => Destination::Standard,
            Standard => Destination::Select,
            Taiko => Destination::Taiko,
            Catch => Destination::Catch,
            Mania => Destination::Mania,
            SearchMaps => Destination::Catalogue,
            Ranked => Destination::Ranked,
            Clock => {
                state.clock.mode = (state.clock.mode + 1) % 4;
                Destination::None
            }
            _ => Destination::None,
        };
        state.popup =
            if matches!(button, Music | Notifications | Profile) && state.popup != Some(button) {
                Some(button)
            } else {
                None
            };
        ctx.request_repaint();
    }
    if let Some(item) = state.popup {
        let drawer = item == Notifications;
        let width = ((if drawer { 350. } else { 310. }) * s).min(screen.width());
        let x = if drawer || h == 0. {
            screen.right() - width
        } else {
            anchor - width
        };
        let popup = Area::new(Id::new("toolbar-panel").with(item))
            .order(Order::Middle)
            .fixed_pos(egui::pos2(x, bounds.bottom() + 4. * s))
            .default_width(width)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(BACKGROUND)
                    .stroke(egui::Stroke::new(s, CONTROL))
                    .inner_margin(14. * s)
                    .corner_radius(8. * s)
                    .show(ui, |ui| {
                        ui.set_width(width - 30. * s);
                        ui.label(
                            egui::RichText::new(item.hint().0)
                                .size(18. * s)
                                .strong()
                                .color(PINK),
                        );
                        if let Some(panel) = &mut panel {
                            if drawer {
                                ui.set_min_height((screen.height() - h - 70. * s).max(0.));
                                panel.notifications(ui);
                                return;
                            }
                            if item == Music {
                                panel.music(ui, s);
                                ui.separator();
                                for (label, to) in [
                                    ("Play queue & playlists   ·   Tab", Destination::Queue),
                                    ("Manage collections", Destination::Collections),
                                ] {
                                    if mode != Ruleset::Osu
                                        && matches!(
                                            to,
                                            Destination::Queue | Destination::Collections
                                        )
                                    {
                                        continue;
                                    }
                                    if ui.button(label).clicked() {
                                        result = to;
                                    }
                                }
                                if current != Destination::Select
                                    && ui.button("Browse beatmaps").clicked()
                                {
                                    result = Destination::Select;
                                }
                                return;
                            }
                        }
                        let profile_label = format!(
                            "{}  ·  Offline\nScores and replays are stored on this device.",
                            prefs.as_ref().map_or("Local", |p| p.profile.as_str())
                        );
                        let message = match item {
                            Music if !title.trim().is_empty() => title,
                            Music => "No beatmap selected",
                            Notifications => "No new notifications",
                            Profile => profile_label.as_str(),
                            _ => unreachable!(),
                        };
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(message).size(14. * s).color(TEXT),
                            )
                            .wrap(),
                        );
                        if item == Profile
                            && let Some(prefs) = &prefs
                        {
                            let (pp, accuracy, plays) = prefs.summary;
                            ui.colored_label(
                                PINK,
                                format!("{pp:.2} pp   ·   {accuracy:.2}%   ·   {plays} plays"),
                            );
                        }
                        if item == Profile
                            && panel.is_some()
                            && ui.button("View and manage local profiles").clicked()
                        {
                            result = Destination::Profiles;
                        }
                        if item == Music && ui.button("Browse beatmaps").clicked() {
                            result = Destination::Select;
                        }
                    });
            });
        if result != Destination::None || (pressed.is_none() && popup.response.clicked_elsewhere())
        {
            state.popup = None;
        }
    }
    ctx.data_mut(|d| d.insert_temp(state_id(), state));
    result
}

fn hint(ctx: &Context, chip: Rect, button: Button, right: bool, s: f32) {
    let p = ctx.layer_painter(egui::LayerId::new(Order::Tooltip, Id::new("toolbar-hint")));
    let pos = if right {
        chip.right_bottom()
    } else {
        chip.left_bottom()
    } + vec2(0., 10.) * s;
    let align = if right {
        Align2::RIGHT_TOP
    } else {
        Align2::LEFT_TOP
    };
    use crate::shortcuts::Command as Cmd;
    let (main, sub, _) = button.hint();
    let label = match button {
        Button::Settings => Cmd::Settings.active(ctx).label(),
        Button::Music => Cmd::Music.active(ctx).label(),
        Button::Profile => Cmd::Profile.active(ctx).label(),
        _ => String::new(),
    };
    let key = label.as_str();
    for (point, text, size) in [(pos, main, 18.), (pos + vec2(0., 20.) * s, sub, 13.)] {
        let mut pt = point;
        if size == 13. && !key.is_empty() {
            let width = p
                .layout_no_wrap(key.to_owned(), FontId::proportional(11. * s), SECONDARY)
                .size()
                .x
                + 8. * s;
            let x = if right {
                pt.x - width
            } else {
                pt.x + p
                    .layout_no_wrap(sub.to_owned(), FontId::proportional(size * s), TEXT)
                    .size()
                    .x
                    + 5. * s
            };
            let badge = Rect::from_min_size(egui::pos2(x, pt.y + s), vec2(width, 13. * s));
            p.rect_filled(badge, 2. * s, Color32::from_black_alpha(180));
            p.text(
                badge.center(),
                Align2::CENTER_CENTER,
                key,
                FontId::proportional(11. * s),
                TEXT,
            );
            if right {
                pt.x -= width + 5. * s;
            }
        }
        p.text(
            pt + vec2(1., 1.) * s,
            align,
            text,
            FontId::proportional(size * s),
            Color32::from_black_alpha(170),
        );
        p.text(pt, align, text, FontId::proportional(size * s), TEXT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, RawInput};

    #[test]
    fn shortcut_context_and_escape_ownership() {
        let ctx = Context::default();
        let press = |key, modifiers, enabled| {
            let raw = RawInput {
                modifiers,
                events: [true, false]
                    .into_iter()
                    .map(|pressed| Event::Key {
                        key,
                        modifiers,
                        physical_key: None,
                        pressed,
                        repeat: false,
                    })
                    .collect(),
                ..Default::default()
            };
            let mut action = Destination::None;
            let mut escaped = false;
            let _ = ctx.run(raw, |ctx| {
                action = show(ctx, Destination::Home, "Pulse", enabled);
                escaped = ctx.input(|i| i.key_pressed(Key::Escape));
            });
            (action, escaped)
        };
        assert_eq!(press(Key::F6, Modifiers::ALT, true).0, Destination::None);
        assert!(!is_open(&ctx));
        assert_eq!(press(Key::O, Modifiers::CTRL, false).0, Destination::None);
        assert_eq!(
            press(Key::O, Modifiers::CTRL, true).0,
            Destination::Settings
        );
        press(Key::F6, Modifiers::NONE, true);
        assert!(is_open(&ctx));
        assert!(!press(Key::Escape, Modifiers::NONE, true).1);
        assert!(!is_open(&ctx));
        assert!(press(Key::Escape, Modifiers::NONE, false).1);
    }

    #[test]
    fn a_tucked_bar_ignores_the_pointer_but_keeps_its_shortcuts() {
        let ctx = Context::default();
        let screen = Rect::from_min_size(egui::Pos2::ZERO, vec2(1280., 720.));
        // The settings button, at the left end.
        let at = egui::pos2(20., 15.);
        let mut time = 0.;
        let mut click = |tucked| {
            let mut result = Destination::None;
            for pressed in [None, None, Some(true), Some(false)] {
                time += 0.5;
                let mut events = vec![Event::PointerMoved(at)];
                events.extend(pressed.map(|pressed| Event::PointerButton {
                    pos: at,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }));
                let raw = RawInput {
                    screen_rect: Some(screen),
                    time: Some(time),
                    events,
                    ..Default::default()
                };
                let _ = ctx.run(raw, |ctx| {
                    tuck(ctx, tucked);
                    result = show(ctx, Destination::Home, "Pulse", true);
                });
            }
            result
        };
        assert_eq!(click(false), Destination::Settings);
        assert_eq!(click(true), Destination::None);
        assert_eq!(click(false), Destination::Settings);
    }

    #[test]
    fn clock_does_not_wrap_the_running_time() {
        assert_eq!(hms(0), "00:00:00");
        assert_eq!(hms(90061), "25:01:01");
    }
}
