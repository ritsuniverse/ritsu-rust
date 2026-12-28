//! The buttons at the bottom of a screen: Back, then what can be done there.
use crate::song_select::{modern::draw::slanted, narrow};
use egui::{Align2, Color32, Id, Rect, Sense, Ui, emath::TSTransform, pos2, vec2};
use ritsu_framework::ui::{
    Gradient, Label, Panel, Region,
    colors::*,
    cue::{self, Voice},
    drawing::{self, Drawing},
    kit, motion, press, press_with,
};
use ritsu_lang::tr;

pub(crate) const BAR: Color32 = Color32::from_rgba_premultiplied(19, 20, 28, 247);

/// Height of the bar behind the buttons, in units.
pub(crate) const HEIGHT: f32 = 6.;

/// Where a button is, from the left. Every screen has the same ones: up to six
/// stop before the logo of Song Select, more of them share the whole width.
pub(crate) fn place(screen: Rect, u: f32, index: usize, count: usize) -> Rect {
    let left = if narrow(screen) { 21.2 } else { 31.2 } * u;
    let room = screen.width() - left;
    let pitch = if count > 6 {
        (room - 2. * u) / count as f32
    } else {
        (room - 24. * u) / 6.
    };
    let pitch = pitch.min(15.4 * u);
    Rect::from_min_size(
        screen.left_bottom() + vec2(left + pitch * index as f32, -8.4 * u),
        vec2(pitch - 0.8 * u, 8.4 * u),
    )
}
pub(crate) fn back_place(screen: Rect, u: f32) -> Rect {
    let width = if narrow(screen) { 16. } else { 26. };
    Rect::from_min_size(
        screen.left_bottom() + vec2(2., -7.6) * u,
        vec2(width, 6.6) * u,
    )
}
pub(crate) fn bar(ui: &Ui, screen: Rect, u: f32) {
    let area = screen.with_min_y(screen.bottom() - HEIGHT * u);
    ui.painter().rect_filled(area, 0., BAR);
}

#[derive(Clone, Copy)]
pub(crate) struct Tile<'a> {
    pub id: Id,
    pub name: &'a str,
    pub icon: Drawing,
    pub color: Color32,
    pub hint: &'a str,
    pub key: &'a str,
    pub badge: usize,
    /// Requests of the stream that wait.
    pub asked: usize,
    pub enabled: bool,
    /// The next thing to do.
    pub strong: bool,
    /// What it opened is on the screen.
    pub open: bool,
}

impl<'a> Tile<'a> {
    pub fn new(id: Id, name: &'a str, icon: Drawing, color: Color32) -> Self {
        Self {
            id,
            name,
            icon,
            color,
            hint: "",
            key: "",
            badge: 0,
            asked: 0,
            enabled: true,
            strong: false,
            open: false,
        }
    }

    /// Left and right click, for this frame.
    pub fn show(self, ui: &Ui, area: Rect, u: f32) -> (bool, bool) {
        let Self {
            id,
            name,
            icon,
            color,
            hint,
            key,
            badge,
            asked,
            enabled,
            strong,
            open,
        } = self;
        let shape = Panel::new(RAISED).corners([u, u, 0., 0.]).slanted();
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let hit = press_with(ui, id, &shape, slanted(area), sense);
        if enabled {
            cue::voice(ui.ctx(), id, Voice::BUTTON);
        }
        let light = if enabled { hit.hover } else { 0. };
        let area = area.with_min_y(area.top() - 0.8 * u * light);
        let shown = slanted(area);
        // One after the other from below, as ScreenFooterButton of osu!lazer.
        let turn = (area.left() - ui.ctx().screen_rect().left()) / area.width().max(1.);
        let come = motion::come(ui.ctx(), id.with("come"), 0, 0.03 * turn, 0.24, 0.24);
        let start = motion::mark(ui.ctx(), ui.layer_id());
        let mut p = ui.painter().clone();
        p.multiply_opacity(come.shown);
        if !enabled {
            p.multiply_opacity(0.45);
        }
        let (rest, over) = if strong {
            (PINK, PINK.lerp_to_gamma(Color32::WHITE, 0.2))
        } else if open {
            (
                CONTROL.lerp_to_gamma(LILAC, 0.14),
                CONTROL.lerp_to_gamma(LILAC, 0.25),
            )
        } else {
            (RAISED, CONTROL)
        };
        let (ink, tint) = if strong { (INK, INK) } else { (TEXT, color) };
        let fill = rest.lerp_to_gamma(over, light);
        let line = (0.6 * u).max(2.);
        shape
            .shadow(vec2(0., 0.), u, Color32::from_black_alpha(80))
            .gradient(Gradient::foot(fill, color, shown, line))
            .paint(&p, Region::new(shown));

        let label = Label::new(1.6 * u, ink);
        let middle = area.center().y - 0.4 * u;
        let wide = area.width() > 7. * u;
        let at = if wide {
            pos2(area.center().x + 0.3 * u, middle - 1.75 * u)
        } else {
            pos2(area.center().x, middle)
        };
        icon.paint(&p, at, 2.6 * u, tint, 0.);
        if wide {
            let cell = Rect::from_center_size(
                pos2(area.center().x, middle + 1.25 * u),
                vec2(area.width() - 0.6 * u, 2.6 * u),
            );
            label.paint(&p, Region::new(cell), Align2::CENTER_CENTER, name);
        }
        let mut right = area.right() - 0.6 * u;
        let mut count = |n: usize, icon: Option<Drawing>, fill: Color32, ink: Color32| {
            let label = Label::new(1.4 * u, ink).weight(800).tabular();
            let text = n.to_string();
            let before = if icon.is_some() { 1.7 * u } else { 0. };
            let width = (label.measure(ui.ctx(), &text).x + before + 1.2 * u).max(2.4 * u);
            let cell = Rect::from_min_size(
                pos2(right - width, area.top() - 0.8 * u),
                vec2(width, 2.4 * u),
            );
            Panel::new(fill)
                .rounded(1.2 * u)
                .paint(&p, Region::new(cell));
            if let Some(icon) = icon {
                let at = pos2(cell.left() + 1.4 * u, cell.center().y);
                icon.paint(&p, at, 1.4 * u, ink, 0.);
            }
            let at = pos2(cell.center().x + before * 0.5, cell.center().y);
            label.at(&p, at, Align2::CENTER_CENTER, &text);
            right = cell.left() - 0.4 * u;
        };
        if badge > 0 {
            count(badge, None, color, Color32::from_rgb(29, 24, 4));
        }
        if asked > 0 {
            let purple = Color32::from_rgb(145, 70, 255);
            count(asked, Some(drawing::TWITCH), purple, Color32::WHITE);
        }
        hit.ring(&p, shape, shown, u);
        let by = come.slide(vec2(0., 14. * u));
        motion::place(ui.ctx(), ui.layer_id(), start, by);
        let text = match (hint.is_empty(), key.is_empty()) {
            (true, _) => format!("{name}  {key}"),
            (_, true) => hint.to_owned(),
            _ => format!("{key}  {hint}"),
        };
        kit::tip(ui, &hit, u, &text);
        (enabled && hit.clicked, enabled && hit.secondary)
    }
}

pub(crate) fn back(ui: &Ui, id: Id, area: Rect, u: f32) -> bool {
    let p = ui.painter();
    let shape = Panel::new(PINK).rounded(u).slanted();
    let shown = slanted(area);
    let hit = press(ui, id, &shape, shown);
    let come = motion::come(ui.ctx(), id.with("come"), 0, 0., 0.24, 0.4);
    let first = motion::mark(ui.ctx(), ui.layer_id());
    let mut p = p.clone();
    p.multiply_opacity(come.shown);
    let p = &p;
    cue::voice(ui.ctx(), hit.response.id, Voice::BUTTON);
    let lit = |r: u8, g: u8, b: u8| {
        let gain = 1. + 0.15 * hit.hover;
        let up = |c: u8| (f32::from(c) * gain).min(255.) as u8;
        Color32::from_rgb(up(r), up(g), up(b))
    };
    shape
        .gradient(Gradient::horizontal(lit(222, 49, 174), lit(255, 102, 196)))
        .paint(p, Region::new(shown));
    let label = Label::new(2. * u, TEXT).bold();
    let name = tr("select.back");
    let width = label.measure(ui.ctx(), name).x;
    let start = area.center().x - (width + 3.7 * u) * 0.5;
    let y = area.center().y;
    drawing::BACK.paint(p, pos2(start + 1.15 * u, y), 2.3 * u, TEXT, 0.);
    label.at(p, pos2(start + 3.7 * u, y), Align2::LEFT_CENTER, name);
    hit.ring(p, shape, shown, u);
    let down = hit.response.is_pointer_button_down_on();
    let size = motion::squash(ui.ctx(), id, down, hit.hover);
    let middle = shown.center().to_vec2();
    let by = come.slide(vec2(-30. * u, 0.)) * TSTransform::new(middle * (1. - size), size);
    motion::place(ui.ctx(), ui.layer_id(), first, by);
    kit::tip(ui, &hit, u, &format!("{name}  Esc"));
    hit.clicked
}
