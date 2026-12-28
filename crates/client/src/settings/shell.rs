//! The panel over the screen: it slides in from the left, and what is under it
//! stays in sight.
use super::{Host, Pane, keys, page, profiles, tree};
use crate::theme::*;
use egui::{
    Align2, Area, Color32, Context, Id, LayerId, Order, Rect, Sense, Ui, UiBuilder, pos2, vec2,
};
use ritsu_framework::ui::{Grid, Label, Region, drawing, motion};
use ritsu_lang::tr;

/// In units, like every measure here.
const NAV: f32 = 23.;
const PANE: f32 = 55.;
/// What is left of the categories next to the keys.
const RAIL: f32 = 6.;
const VEIL: f32 = 0.5;
/// Over a screen that shows what a setting changes.
const LIGHT: f32 = 0.2;
pub(super) const SIDE: Color32 = Color32::from_rgb(21, 20, 29);
/// SettingsPanel.TRANSITION_LENGTH of osu!lazer.
const DURATION: f32 = 0.6;

#[derive(Default)]
pub(super) struct Motion {
    start: Option<f64>,
    exit: Option<(f64, f32, Vec<egui::epaint::ClippedShape>)>,
}

fn layer() -> LayerId {
    LayerId::new(Order::Foreground, Id::new("settings-overlay"))
}

impl Motion {
    pub fn dismiss(&mut self, ctx: &Context, width: f32) {
        self.start = None;
        if motion::reduced(ctx) {
            return;
        }
        let at = ctx.input(|i| i.time);
        // No texture handles from the underlying scene are held here.
        self.exit = ctx.graphics(|g| {
            g.get(layer())
                .map(|l| (at, width, l.all_entries().cloned().collect()))
        });
    }
}

impl super::SettingsPanel {
    /// Paint only the inert shapes captured at dismissal. Do not retain any hit targets.
    pub fn closing(&mut self, ctx: &Context) {
        let Some((at, width, shapes)) = &self.motion.exit else {
            return;
        };
        let t = (ctx.input(|i| i.time) - at) / 0.26;
        if t >= 1. {
            self.motion.exit = None;
            return;
        }
        let offset = vec2(-width * motion::out_quint(t as f32), 0.);
        let mut p = ctx.layer_painter(layer());
        p.set_opacity(1. - t as f32);
        for (index, item) in shapes.iter().enumerate() {
            let mut shape = item.shape.clone();
            let shift = if index == 0 { egui::Vec2::ZERO } else { offset };
            shape.translate(shift);
            p.with_clip_rect(item.clip_rect.translate(shift)).add(shape);
        }
        ctx.request_repaint();
    }
}

pub(super) struct Shown {
    /// A click beside the panel.
    pub outside: bool,
    pub width: f32,
}

fn child(ui: &mut Ui, name: &str, rect: Rect, clip: Rect, opacity: f32) -> Ui {
    let place = UiBuilder::new().id_salt(name).max_rect(rect);
    let mut child = ui.new_child(place);
    child.set_clip_rect(clip.intersect(ui.clip_rect()));
    child.set_opacity(opacity);
    child
}

#[allow(clippy::too_many_arguments)]
pub(super) fn show(
    ctx: &Context,
    motion: &mut Motion,
    host: &mut Host,
    page: &mut page::Page,
    error: Option<&str>,
) -> Shown {
    let screen = ctx.screen_rect();
    let u = Grid::new(screen).unit;
    let now = ctx.input(|i| i.time);
    let first = motion.start.is_none();
    let whole = f64::from(motion::pace(ctx, DURATION).max(0.01));
    let mut t = ((now - *motion.start.get_or_insert(now)) / whole).clamp(0., 1.) as f32;
    if motion::reduced(ctx) {
        t = 1.;
    }
    if t < 1. {
        ctx.request_repaint();
    }
    // The keys take the place of the page and leave a rail of the categories.
    let aside = |id: &str, on: bool| {
        let id = Id::new(("settings-aside", id));
        let to = f32::from(on);
        motion::animate(ctx, id, to, 0., 0.4, motion::out_quint)
    };
    let to_keys = aside("keys", host.pane == Pane::Keys);
    let width = ((NAV + PANE + RAIL * to_keys) * u).min(screen.width());
    // The light level only fades.
    let slides = motion::level(ctx) != Some(motion::Level::Light);
    let away = if slides {
        1. - motion::out_quint(t)
    } else {
        0.
    };
    let left = screen.left() - width * away;
    let panel = Rect::from_min_size(pos2(left, screen.top()), vec2(width, screen.height()));
    let mut shown = Shown {
        outside: false,
        width,
    };
    let clear = page.sees(host);
    let veil = motion::animate(
        ctx,
        Id::new("settings-veil"),
        if clear { LIGHT } else { VEIL },
        0.,
        0.3,
        motion::out_quint,
    );
    Area::new(layer().id)
        .order(layer().order)
        .fixed_pos(screen.min)
        .constrain(false)
        .default_size(screen.size())
        .fade_in(false)
        .sense(Sense::CLICK)
        .show(ctx, |ui| {
            ui.set_min_size(screen.size());
            ui.set_clip_rect(screen);
            if !slides {
                ui.multiply_opacity(motion::out_quint(t));
            }
            let shade = Color32::from_black_alpha((255. * veil * motion::out_quint(t)) as u8);
            ui.painter().rect_filled(screen, 0, shade);
            let gap = screen.with_min_x(panel.right().max(screen.left()));
            if gap.width() > 0. {
                let hit = ui.interact(gap, Id::new("settings-dismiss"), Sense::CLICK);
                shown.outside = hit.clicked();
            }
            ui.painter().rect_filled(panel, 0, BACKGROUND);
            ui.shrink_clip_rect(panel);
            let side = panel.with_max_x(left + (NAV - (NAV - RAIL) * to_keys) * u);
            ui.painter().rect_filled(side, 0, SIDE);
            // What comes has a ground of its own: two pages never show through
            // each other.
            if to_keys < 1. {
                let mut nav = child(ui, "nav", panel, side, 1.);
                page.nav(host, &mut nav, panel.with_max_x(left + NAV * u), u);
            }
            if to_keys > 0. {
                // One list goes before the icons come.
                let ground = SIDE.gamma_multiply((2. * to_keys).min(1.));
                ui.painter().rect_filled(side, 0, ground);
                let mut rail = child(ui, "rail", side, side, to_keys);
                rail_of(&mut rail, side.with_max_x(left + RAIL * u), u);
            }
            let body = panel
                .with_min_x(left + NAV * u)
                .with_max_x(left + (NAV + PANE) * u);
            // What leaves goes a little to the left, what comes slides over it.
            let clip = panel.with_min_x(side.right());
            if to_keys < 1. {
                let slide = if slides { -6. * u * to_keys } else { 0. };
                let at = body.translate(vec2(slide, 0.));
                let mut pane = child(ui, "page", at, clip, 1.);
                page.show(host, &mut pane, at, u, error, first);
            }
            if to_keys > 0. {
                let at = Rect::from_min_max(pos2(left + RAIL * u, panel.top()), panel.max);
                // The light level only fades.
                let (slide, shown) = if slides {
                    (at.width() * (1. - to_keys), 1.)
                } else {
                    (0., to_keys)
                };
                let at = at.translate(vec2(slide, 0.));
                let ground = BACKGROUND.gamma_multiply(shown);
                ui.painter()
                    .with_clip_rect(clip.intersect(ui.clip_rect()))
                    .rect_filled(at, 0, ground);
                let mut pane = child(ui, "keys", at, clip, shown);
                keys::show(host, &mut pane, at, u);
            }
        });
    shown
}

fn rail_of(ui: &mut Ui, rect: Rect, u: f32) {
    let p = ui.painter();
    let mut y = rect.top() + 3.4 * u;
    for category in tree::ALL {
        let on = category.id == "input";
        let ink = if on { TEXT } else { SECONDARY };
        let at = pos2(rect.center().x, y);
        category.icon.paint(p, at, 2. * u, ink, 0.);
        if on {
            let bar = Rect::from_min_size(pos2(rect.left(), y - 2. * u), vec2(0.4, 4.) * u);
            p.rect_filled(bar, 0, PINK);
        }
        y += 4.2 * u;
    }
}

/// A title with the way back, for what takes the place of the page.
pub(super) fn head(host: &mut Host, ui: &Ui, rect: Rect, u: f32, title: &str) {
    let at = Rect::from_min_size(rect.min + vec2(2.8, 1.8) * u, vec2(3.6, 3.6) * u);
    let id = Id::new("settings-back");
    if profiles::icon_button(ui, id, at, u, drawing::BACK, tr("set.back")) {
        host.pane = Pane::None;
    }
    let cell =
        Rect::from_min_max(pos2(at.right() + 1.2 * u, at.top()), rect.max).with_max_y(at.bottom());
    Label::new(2.6 * u, TEXT).bold().paint(
        ui.painter(),
        Region::new(cell),
        Align2::LEFT_CENTER,
        title,
    );
}
