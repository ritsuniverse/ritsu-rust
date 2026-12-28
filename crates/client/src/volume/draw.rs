//! Sizes are those of osu!, for a screen 768 units high.
use super::{VolumePanel, Volumes};
use crate::theme::TEXT;
use egui::{
    Align2, Area, Color32, Context, Id, Order, Painter, Pos2, Rect, Sense, Stroke, Vec2, pos2, vec2,
};
use ritsu_contracts::volume::Meter;
use ritsu_framework::ui::{
    Gradient, Label, Panel, Region,
    cue::{self, Cue},
    drawing, motion,
    paint::arc_from,
    press_with,
};
use ritsu_lang::tr;
use std::f32::consts::{FRAC_PI_2, TAU};

const SIZES: [f32; 4] = [140., 100., 100., 100.];
const GAP: f32 = 10.;
/// Width of the shade, which also keeps the meters while the pointer is on it.
const SHADE: f32 = 300.;
/// Pixels of the pointer from silence to full.
const DRAG: f32 = 200.;
const DISC: Color32 = Color32::from_rgb(17, 17, 17);
const BUTTON: Color32 = Color32::from_rgb(34, 34, 34);
const PINK: Color32 = Color32::from_rgb(187, 17, 119);
const BLUE: Color32 = Color32::from_rgb(34, 153, 187);
const EDGE: Color32 = Color32::from_rgb(255, 153, 204);

pub(super) fn unit(screen: Rect) -> f32 {
    (screen.height() / 768.).min(screen.width() / 1024.)
}
/// Where each disc is.
pub(super) fn discs(screen: Rect) -> [Rect; 4] {
    let u = unit(screen);
    let height = SIZES.iter().sum::<f32>() + 3. * GAP;
    let mut y = screen.center().y - 0.5 * height * u;
    SIZES.map(|size| {
        let min = pos2(screen.left() + GAP * u, y);
        y += (size + GAP) * u;
        Rect::from_min_size(min, Vec2::splat(size * u))
    })
}
/// The round button inside a disc: its centre and diameter.
pub(super) fn button(disc: Rect, u: f32) -> (Pos2, f32) {
    let size = disc.width();
    let at = disc.center() + vec2(0., 0.23 * size);
    (at, 30. * u * (size / u / 140. + 0.1).min(1.))
}
fn name(meter: Meter) -> &'static str {
    match meter {
        Meter::Master => tr("volume.master"),
        Meter::Music => tr("volume.music"),
        Meter::Effects => tr("volume.effects"),
        Meter::Hitsounds => tr("volume.hitsounds"),
    }
}

impl VolumePanel {
    /// Once a frame, after the screen. True when a volume was changed here.
    pub fn show(&mut self, ctx: &Context, volumes: &mut Volumes) -> bool {
        let (now, screen) = (ctx.input(|i| i.time), ctx.screen_rect());
        let u = unit(screen);
        let shade = screen.with_max_x(screen.left() + SHADE * u);
        if let Some(until) = self.until {
            let (over, moved) = ctx.input(|i| {
                let over = i.pointer.hover_pos().is_some_and(|p| shade.contains(p));
                (over, i.pointer.delta() != Vec2::ZERO)
            });
            if over && moved {
                self.reveal(now);
            } else if now >= until
                && !over
                && !(0..4).any(|i| ctx.is_being_dragged(Self::knob_id(i)))
            {
                self.until = None;
            }
        }
        let id = Id::new("ritsu-volumes");
        let opacity = motion::toggle(ctx, id, self.visible(), 0.1);
        // Always asked for, so a volume changed elsewhere does not turn later.
        let shown: [f32; 4] = std::array::from_fn(|i| {
            let id = id.with(("value", i));
            motion::animate(ctx, id, volumes[i], 0., 0.4, motion::out_quint)
        });
        let rested = self.hovered.take();
        for (knob, value) in self.knobs.iter_mut().zip(shown) {
            let percent = (value * 100.).round() as i32;
            if knob
                .shown
                .replace(percent)
                .is_some_and(|old| old != percent)
                && self.until.is_some()
            {
                self.ticks.push(value);
            }
        }
        if opacity <= 0. {
            return false;
        }
        if let Some(until) = self.until {
            let wait = (until - now).clamp(0.02, 1.);
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
        }
        let area = |key: usize| {
            Area::new(id.with(("area", key)))
                .order(Order::Tooltip)
                .constrain(false)
                .fade_in(false)
        };
        // Below the meters, and nothing to click.
        area(4)
            .interactable(false)
            .fixed_pos(shade.min)
            .show(ctx, |ui| {
                ui.set_opacity(opacity);
                ui.set_clip_rect(shade);
                let fill =
                    Gradient::horizontal(Color32::from_black_alpha(191), Color32::TRANSPARENT);
                Panel::new(DISC)
                    .gradient(fill)
                    .paint(ui.painter(), Region::new(shade));
            });
        let before = *volumes;
        let was = self.selected;
        if self.heard.replace(was).is_some_and(|heard| heard != was) {
            cue::play(ctx, Cue::HoverButton);
        }
        for (i, disc) in discs(screen).into_iter().enumerate() {
            let label = Label::new(13.5 * u, TEXT).bold();
            let text = name(Meter::ALL[i]);
            let pill = Rect::from_min_size(
                pos2(disc.right() + 10. * u, disc.center().y - 10. * u),
                vec2(label.measure(ctx, text).x + 64. * u, 20. * u),
            );
            let rect = disc.with_max_x(pill.right());
            area(i)
                .fixed_pos(rect.min)
                .default_size(rect.size())
                .show(ctx, |ui| {
                    ui.set_clip_rect(screen);
                    ui.set_opacity(opacity);
                    let response = ui.interact(rect, Self::knob_id(i), Sense::click_and_drag());
                    if response.hovered() {
                        self.hovered = Some(i);
                        if rested != Some(i) || ctx.input(|i| i.pointer.delta() != Vec2::ZERO) {
                            self.selected = i;
                        }
                    }
                    if response.drag_started() {
                        self.knobs[i].rest = 0.;
                    }
                    if response.dragged() {
                        let down = response.drag_delta().y / u;
                        self.knobs[i].add(&mut volumes[i], -down / DRAG);
                        self.reveal(now);
                    }
                    let (at, size) = button(disc, u);
                    let round = Panel::new(BUTTON).rounded(0.5 * size);
                    let place = Rect::from_center_size(at, Vec2::splat(size));
                    // Not a stop for Tab: nothing here may take the keyboard.
                    let press = press_with(ui, id.with(("mute", i)), &round, place, Sense::CLICK);
                    if press.clicked {
                        self.mute(Meter::ALL[i], now);
                    }
                    let chosen = motion::animate(
                        ctx,
                        id.with(("chosen", i)),
                        f32::from(was == i),
                        0.,
                        0.5,
                        motion::out_expo,
                    );
                    let face = Face {
                        value: shown[i],
                        muted: self.mutes[i],
                        chosen,
                        hover: press.hover,
                        color: if i == 0 { PINK } else { BLUE },
                    };
                    face.paint(ui.painter(), disc, pill, u, label, text);
                });
        }
        if before != *volumes {
            ctx.request_repaint();
        }
        before != *volumes
    }
    fn knob_id(i: usize) -> Id {
        Id::new(("ritsu-volume-knob", i))
    }
}

struct Face {
    value: f32,
    muted: bool,
    chosen: f32,
    hover: f32,
    color: Color32,
}
impl Face {
    fn paint(&self, p: &Painter, disc: Rect, pill: Rect, u: f32, label: Label, name: &str) {
        // The selected one grows a little, from the edge of the screen.
        let scale = 1. + 0.04 * self.chosen;
        let origin = disc.left_center();
        let grow = |rect: Rect| {
            Rect::from_min_max(
                origin + (rect.min - origin) * scale,
                origin + (rect.max - origin) * scale,
            )
        };
        let (disc, pill, u) = (grow(disc), grow(pill), u * scale);
        let size = disc.width();
        Panel::new(DISC)
            .rounded(0.5 * size)
            .shadow(
                Vec2::ZERO,
                14. * u,
                self.color.gamma_multiply(0.45 * self.chosen),
            )
            .paint(p, Region::new(disc));
        // Three quarters of a turn, from the bottom and clockwise.
        let ring = |width: f32, color: Color32| {
            arc_from(
                p,
                disc.center(),
                0.3825 * size,
                FRAC_PI_2,
                0.75 * self.value,
                Stroke::new(width * u, color),
            );
        };
        for (width, strength) in [(11., 0.10), (8., 0.16), (5.5, 0.26)] {
            ring(width, self.color.gamma_multiply(strength));
        }
        ring(3.6, self.color);
        ring(0.015 * size / u, Color32::WHITE);

        let number = Label::new(0.17 * size, Color32::WHITE)
            .weight(800)
            .tabular();
        if self.value >= 0.995 {
            for (radius, strength) in [(1.5, 0.3), (3., 0.2), (5., 0.1)] {
                let ink = number.ink(self.color.gamma_multiply(strength));
                for turn in 0..8 {
                    let away = Vec2::angled(TAU * turn as f32 / 8.) * radius * u;
                    ink.at(p, disc.center() + away, Align2::CENTER_CENTER, "MAX");
                }
            }
            number.at(p, disc.center(), Align2::CENTER_CENTER, "MAX");
        } else {
            let text = format!("{:.0}", self.value * 100.);
            number.at(p, disc.center(), Align2::CENTER_CENTER, &text);
        }

        let (at, round) = button(disc, u);
        let edge = BUTTON.lerp_to_gamma(EDGE, self.hover);
        Panel::new(BUTTON)
            .rounded(0.5 * round)
            .outline(3. * round / 30., edge)
            .paint(
                p,
                Region::new(Rect::from_center_size(at, Vec2::splat(round))),
            );
        let icon = if self.muted {
            drawing::MUTE
        } else {
            drawing::SOUND
        };
        icon.paint(p, at, 16. * round / 30., TEXT, 0.);

        Panel::new(DISC)
            .rounded(10. * u)
            .paint(p, Region::new(pill));
        let ink = if self.muted {
            TEXT.gamma_multiply(0.5)
        } else {
            TEXT
        };
        label
            .ink(ink)
            .at(p, pill.center(), Align2::CENTER_CENTER, name);
    }
}
