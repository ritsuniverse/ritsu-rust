//! How the bar looks, and which part of it was used.
use super::{Destination, Popup, State, layout::*};
use crate::shortcuts::Command as Cmd;
use egui::{Align2, Color32, Context, Painter, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use ritsu_contracts::{Clock, interface::BarPart, profiles::Ruleset};
use ritsu_framework::ui::spot::{self, Form};
use ritsu_framework::ui::{
    Gradient, Label, Panel, Picture, Press, Region,
    colors::*,
    cue::{self, Voice},
    drawing::{self, Drawing},
    kit, motion, press_with,
};
use ritsu_lang::tr;

const FILL: Color32 = Color32::from_rgba_premultiplied(18, 17, 25, 217);
/// White over what is behind, like the page: egui's own takes light as linear.
const fn white(alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(alpha, alpha, alpha, alpha)
}
/// Buttons that cannot be used from here.
const OFF: f32 = 0.35;
const MODES: [Ruleset; 4] = [Ruleset::Osu, Ruleset::Taiko, Ruleset::Catch, Ruleset::Mania];

/// What the player did with the bar this frame.
pub(super) struct Hit {
    pub go: Option<Destination>,
    pub popup: Option<Popup>,
    pub clock: bool,
    /// Right click on the profile.
    pub switch: bool,
    pub over_music: bool,
    pub music: Rect,
    pub profile: Rect,
}

impl Hit {
    pub fn new() -> Self {
        Self {
            go: None,
            popup: None,
            clock: false,
            switch: false,
            over_music: false,
            music: Rect::NOTHING,
            profile: Rect::NOTHING,
        }
    }
}

struct Bar<'a> {
    ui: &'a Ui,
    u: f32,
    enabled: bool,
}

impl Bar<'_> {
    /// `on` is false for what this screen does not offer.
    fn button(&self, name: &str, rect: Rect, on: bool, lit: bool, tip: &str) -> Press {
        let sense = if self.enabled && on {
            Sense::click()
        } else {
            Sense::hover()
        };
        let shape = Panel::new(Color32::WHITE);
        let hit = press_with(self.ui, self.ui.id().with(name), &shape, rect, sense);
        cue::voice(self.ui.ctx(), hit.response.id, Voice::BUTTON);
        let light = if self.enabled && on { hit.hover } else { 0. };
        let light = (light * 31.).max(if lit { 36. } else { 0. });
        let p = self.ui.painter();
        if light > 0. {
            p.rect_filled(rect, 0., white(light as u8));
        }
        let inside = rect.shrink(0.25 * self.u);
        hit.ring(p, shape.rounded(0.4 * self.u), inside, self.u);
        if on {
            kit::tip(self.ui, &hit, self.u, tip);
        }
        hit
    }
    fn icon(&self, drawing: Drawing, at: Pos2, on: bool) {
        let ink = if on { TEXT } else { TEXT.gamma_multiply(OFF) };
        drawing.paint(self.ui.painter(), at, 2.1 * self.u, ink, 0.);
    }
}

fn with_key(ctx: &Context, name: &str, key: Cmd) -> String {
    format!("{name}  {}", key.active(ctx).label())
}

pub(super) fn bar(
    ui: &Ui,
    rect: Rect,
    state: &State,
    current: Destination,
    enabled: bool,
    full: bool,
    hit: &mut Hit,
) {
    let ctx = ui.ctx();
    let live = &state.live;
    let u = rect.height() / HEIGHT;
    let time = Label::new(1.6 * u, TEXT).bold().tabular();
    let running = Label::new(1.2 * u, Color32::from_rgb(255, 159, 201)).tabular();
    let plain = Label::new(1.6 * u, TEXT);
    let up = state.time.running();
    let frame = Frame::new(
        rect,
        live.clock,
        Texts {
            title: plain.measure(ctx, &live.title).x,
            time: time.measure(ctx, &state.time.time).x,
            running: running.measure(ctx, &up).x,
            name: plain.measure(ctx, &live.profile).x,
        },
        live.order.unwrap_or(BarPart::USUAL),
    );
    let bar = Bar { ui, u, enabled };
    let p = ui.painter();
    p.rect_filled(rect, 0., FILL);

    let places = [
        ("settings", drawing::GEAR, Destination::Settings, true),
        ("home", drawing::HOUSE, Destination::Home, true),
        ("library", drawing::FOLDER, Destination::Collections, full),
        ("skin", drawing::BRUSH, Destination::Workshop, full),
        (
            "interface",
            drawing::LAYOUT,
            Destination::InterfaceEditor,
            full,
        ),
    ];
    for ((name, icon, to, on), cell) in places.into_iter().zip(frame.left) {
        let tip = match to {
            Destination::Settings => with_key(ctx, tr("bar.settings"), Cmd::Settings),
            Destination::Home => with_key(ctx, tr("bar.home"), Cmd::MainMenu),
            Destination::Collections => tr("bar.library").into(),
            Destination::Workshop => tr("set.workshops.skin").into(),
            Destination::InterfaceEditor => tr("set.workshops.interface").into(),
            _ => String::new(),
        };
        if bar.button(name, cell, on, current == to, &tip).clicked {
            hit.go = Some(to);
        }
        bar.icon(icon, cell.center(), on);
    }

    for x in frame.lines {
        let line = Rect::from_min_size(pos2(x, rect.top()), vec2(0.1 * u, rect.height()));
        p.rect_filled(line, 0., white(36));
    }
    let keys = [Cmd::Standard, Cmd::Taiko, Cmd::Catch, Cmd::Mania];
    let names = ["osu!", "osu!taiko", "osu!catch", "osu!mania"];
    for (i, cell) in frame.modes.into_iter().enumerate() {
        let active = live.mode == MODES[i];
        // From a screen of its own, the current mode leads back to its beatmaps.
        let on = full || active;
        let tip = with_key(ctx, names[i], keys[i]);
        let press = bar.button(names[i], cell, on, false, &tip);
        if press.clicked {
            hit.go = Some(if full {
                Destination::Mode(MODES[i])
            } else {
                Destination::Select
            });
        }
        let ink = if active {
            PINK
        } else if on {
            SECONDARY.lerp_to_gamma(TEXT, press.hover)
        } else {
            SECONDARY.gamma_multiply(OFF)
        };
        mode(p, cell.center(), 2.1 * u, MODES[i], ink);
    }
    let at = MODES.iter().position(|&m| m == live.mode).unwrap_or(0) as f32;
    let slid = motion::animate(ctx, ui.id().with("mode"), at, 0., 0.45, motion::out_expo);
    let button = frame.modes[1].left() - frame.modes[0].left();
    let middle = frame.modes[0].center().x + slid * button;
    let underline = Rect::from_center_size(
        pos2(middle, rect.bottom() - 0.175 * u),
        vec2(button - 2. * u, 0.35 * u),
    );
    p.rect_filled(underline, 0.175 * u, PINK);

    find(&bar, &frame, full, hit);
    let tip = with_key(ctx, tr("bar.get"), Cmd::GetBeatmaps);
    let lit = current == Destination::Catalogue;
    if bar.button("get", frame.get, full, lit, &tip).clicked {
        hit.go = Some(Destination::Catalogue);
    }
    bar.icon(drawing::DOWNLOAD, frame.get.center(), full);
    music(&bar, &frame, state, full, hit);
    clock(&bar, &frame, state, [time, running], &up, hit);
    bell(&bar, &frame, state, full, hit);
    help(&bar, &frame, full);

    let cell = frame.profile;
    let tip = with_key(ctx, tr("bar.profile"), Cmd::Profile);
    let tip = format!("{tip} · {}", tr("bar.switch"));
    let on = full;
    let press = bar.button("profile", cell, on, current == Destination::Profiles, &tip);
    if press.clicked {
        hit.go = Some(Destination::Profiles);
    }
    hit.switch = press.secondary && on && enabled;
    hit.profile = cell;
    if let Some((left, right)) = frame.name {
        let region = Region::new(cell.with_min_x(left).with_max_x(right + 0.05 * u));
        plain.paint(p, region, Align2::LEFT_CENTER, &live.profile);
    }
    let right = cell.right() - (cell.width() - 3. * u).min(1.3 * u).max(0.8 * u);
    let right = if frame.name.is_some() {
        right
    } else {
        cell.center().x + 1.5 * u
    };
    let picture = Rect::from_center_size(pos2(right - 1.5 * u, cell.center().y), vec2(3., 3.) * u);
    let shape = Panel::new(CONTROL).rounded(0.8 * u);
    match live.picture {
        Some(texture) => shape.picture(Picture {
            texture,
            size: vec2(1., 1.),
            tint: Gradient::vertical(Color32::WHITE, Color32::WHITE),
        }),
        None => shape.gradient(Gradient::vertical(
            Color32::from_rgb(111, 141, 255),
            Color32::from_rgb(255, 143, 199),
        )),
    }
    .paint(p, Region::new(picture));
}

fn find(bar: &Bar<'_>, frame: &Frame, on: bool, hit: &mut Hit) {
    let (ui, u, rect) = (bar.ui, bar.u, frame.find);
    let ctx = ui.ctx();
    let text = frame.level.find_text();
    if !text {
        let tip = with_key(ctx, tr("bar.search"), Cmd::Find);
        if bar.button("find", rect, on, false, &tip).clicked {
            hit.go = Some(Destination::Palette);
        }
        bar.icon(drawing::SEARCH, rect.center(), on);
        return;
    }
    let sense = if bar.enabled && on {
        Sense::click()
    } else {
        Sense::hover()
    };
    let shape = Panel::new(Color32::WHITE).rounded(0.7 * u);
    let press = press_with(ui, ui.id().with("find"), &shape, rect, sense);
    if press.clicked {
        hit.go = Some(Destination::Palette);
    }
    let fade = if on { 1. } else { OFF };
    let light = if bar.enabled && on { press.hover } else { 0. };
    let p = ui.painter();
    Panel::new(white((20. + 16. * light) as u8))
        .rounded(0.7 * u)
        .paint(p, Region::new(rect));
    press.ring(p, shape, rect, u);
    let ink = SECONDARY.lerp_to_gamma(TEXT, 0.35).gamma_multiply(fade);
    let icon = rect.left_center() + vec2(2.4 * u, 0.);
    drawing::SEARCH.paint(p, icon, 1.9 * u, ink, 0.);
    let key = Label::new(1.35 * u, SECONDARY.gamma_multiply(fade)).bold();
    let label = Cmd::Find.active(ctx).label().replace('+', " ");
    let end = rect.right() - 1.3 * u;
    let width = key.measure(ctx, &label).x;
    let cell = rect.with_min_x(end - width - 0.1 * u).with_max_x(end);
    key.paint(p, Region::new(cell), Align2::RIGHT_CENTER, &label);
    let cell = rect
        .with_min_x(rect.left() + 4.4 * u)
        .with_max_x(end - width - u);
    let hint = Label::new(1.6 * u, ink);
    hint.paint(p, Region::new(cell), Align2::LEFT_CENTER, tr("bar.search"));
}

fn music(bar: &Bar<'_>, frame: &Frame, state: &State, on: bool, hit: &mut Hit) {
    let (ui, u, rect, live) = (bar.ui, bar.u, frame.music, &state.live);
    let ctx = ui.ctx();
    let tip = with_key(ctx, tr("bar.music"), Cmd::Music);
    let tip = format!("{tip} · {}", tr("bar.volume_hint"));
    let lit = state.popup == Some(Popup::Music);
    let press = bar.button("music", rect, on, lit, &tip);
    if press.clicked {
        hit.popup = Some(Popup::Music);
    }
    hit.music = rect;
    hit.over_music = bar.enabled && press.response.contains_pointer();
    let fade = if live.still { 0.6 } else { 1. } * if on { 1. } else { OFF };
    let p = ui.painter();
    let start = match frame.title {
        Some((left, _)) => left - 1.95 * u,
        None => rect.center().x - 0.625 * u,
    };
    let ink = TEXT.gamma_multiply(fade);
    let icon = pos2(start, rect.center().y);
    drawing::NOTE.paint(p, icon, 2.1 * u, ink, 0.);
    if let Some((left, right)) = frame.title {
        let cell = Region::new(rect.with_min_x(left).with_max_x(right + 0.05 * u));
        let ink = SECONDARY.lerp_to_gamma(TEXT, fade);
        Label::new(1.6 * u, ink).paint(p, cell, Align2::LEFT_CENTER, &live.title);
    }
    let wide = motion::toggle(ctx, ui.id().with("volume"), hit.over_music, 0.15);
    let right = frame.title.map_or(icon.x + 1.05 * u, |(_, right)| right);
    let column = Rect::from_center_size(
        pos2(right + 1.075 * u, rect.center().y),
        vec2(0.35 + 0.25 * wide, 2.) * u,
    );
    let round = 0.5 * column.width();
    p.rect_filled(column, round, white(51));
    let level = column.with_min_y(column.bottom() - column.height() * live.volume.clamp(0., 1.));
    let ink = TEXT.gamma_multiply(if live.muted { 0.35 } else { 1. });
    p.with_clip_rect(level).rect_filled(column, round, ink);
}

fn clock(
    bar: &Bar<'_>,
    frame: &Frame,
    state: &State,
    [time, running]: [Label; 2],
    up: &str,
    hit: &mut Hit,
) {
    let (ui, u, rect, live) = (bar.ui, bar.u, frame.clock, &state.live);
    // It belongs to no screen, so it answers on all of them.
    hit.clock = bar
        .button("clock", rect, true, false, tr("bar.clock"))
        .clicked;
    let p = ui.painter();
    let level = frame.level;
    let dial = level.dial(live.clock);
    let text = live.clock != Clock::Analog;
    let second = level.running() && matches!(live.clock, Clock::Full | Clock::Run);
    let widths = [
        time.measure(ui.ctx(), &state.time.time).x,
        running.measure(ui.ctx(), up).x,
    ];
    let width = if !text {
        0.
    } else if second {
        widths[0].max(widths[1])
    } else {
        widths[0]
    };
    let content = width + if dial { 2.6 * u } else { 0. } + if dial && text { 0.8 * u } else { 0. };
    let mut x = rect.center().x - 0.5 * content;
    if dial {
        let center = pos2(x + 1.3 * u, rect.center().y);
        let part = 2.6 * u / 24.;
        let line = |width: f32, color| Stroke::new(width * part, color);
        p.circle_stroke(center, 10. * part, line(1.6, TEXT));
        let [hour, minute] = state.time.hands();
        for (angle, long, ink) in [(hour, 5., TEXT), (minute, 7.5, PINK)] {
            let end = center + egui::Vec2::angled(angle) * long * part;
            p.line_segment([center, end], line(1.8, ink));
        }
        x += 3.4 * u;
    }
    if !text {
        return;
    }
    let cell = |y: f32| {
        let size = vec2(width + u, 2. * u);
        Region::new(Rect::from_min_size(
            pos2(x, rect.center().y + (y - 1.) * u),
            size,
        ))
    };
    let first = if second { -0.75 } else { 0. };
    time.paint(p, cell(first), Align2::LEFT_CENTER, &state.time.time);
    if second {
        running.paint(p, cell(0.85), Align2::LEFT_CENTER, up);
    }
}

/// The guide of the screen below.
fn help(bar: &Bar<'_>, frame: &Frame, on: bool) {
    let ctx = bar.ui.ctx();
    let lit = crate::guide::is_open(ctx);
    if bar
        .button("guide", frame.help, on, lit, &crate::guide::tip(ctx))
        .clicked
    {
        crate::guide::ask(ctx);
    }
    bar.icon(drawing::HELP, frame.help.center(), on);
    // Not the bar of a screen that a workshop shows.
    if !super::inside() {
        spot::mark(ctx, "bar.guide", frame.help, Form::Upright);
        spot::mark(ctx, "bar.find", frame.find, Form::Upright);
    }
}

fn bell(bar: &Bar<'_>, frame: &Frame, state: &State, on: bool, hit: &mut Hit) {
    let (ui, u, rect, live) = (bar.ui, bar.u, frame.bell, &state.live);
    let tip = with_key(ui.ctx(), tr("bar.notices"), Cmd::Notifications);
    let lit = state.popup == Some(Popup::Notices);
    if bar.button("notices", rect, on, lit, &tip).clicked {
        hit.popup = Some(Popup::Notices);
    }
    bar.icon(drawing::BELL, rect.center(), on);
    let p = ui.painter();
    if let Some(done) = live.running {
        let line = Rect::from_min_max(
            pos2(rect.left() + 0.8 * u, rect.bottom() - 0.55 * u),
            pos2(rect.right() - 0.8 * u, rect.bottom() - 0.2 * u),
        );
        Panel::new(white(51))
            .rounded(0.175 * u)
            .progress(p, Region::new(line), done, GOLD);
    }
    if live.unread == 0 {
        return;
    }
    let count = if live.unread > 99 {
        "99+".to_owned()
    } else {
        live.unread.to_string()
    };
    let label = Label::new(1.15 * u, INK).weight(800);
    let width = (label.measure(ui.ctx(), &count).x + 0.7 * u).max(1.6 * u);
    let badge = Rect::from_min_size(
        pos2(rect.right() - 0.6 * u - width, rect.top() + 0.4 * u),
        vec2(width, 1.6 * u),
    );
    p.rect_filled(badge, 0.8 * u, PINK);
    label.at(p, badge.center(), Align2::CENTER_CENTER, &count);
}

const OSU: Drawing =
    Drawing::full("M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6Z");
const TAIKO: Drawing =
    Drawing::full("M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8Z")
        .cut("M12 8v8");
const CATCH: Drawing = Drawing::full(
    "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M9.5 7.4a0.9 0.9 0 1 0 0 1.8 0.9 0.9 0 0 0 0-1.8ZM15.3 11.1a0.9 0.9 0 1 0 0 1.8 0.9 0.9 0 0 0 0-1.8ZM9.5 14.8a0.9 0.9 0 1 0 0 1.8 0.9 0.9 0 0 0 0-1.8Z",
);
const MANIA: Drawing = Drawing::full("M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M8 10v4M12 7.5v9M16 10v4");

/// The ruleset in one drawing, around a point.
pub(crate) fn mode(p: &Painter, center: Pos2, size: f32, mode: Ruleset, ink: Color32) {
    let drawing = match mode {
        Ruleset::Osu => OSU,
        Ruleset::Taiko => TAIKO,
        Ruleset::Catch => CATCH,
        Ruleset::Mania => MANIA,
    };
    drawing.paint(p, center, size, ink, 0.);
}
