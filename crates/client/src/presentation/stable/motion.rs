//! Timing of Ritsu's StableCarouselPanel, LegacyLeaderboard and LegacyGroupTabs.
//! Coordinates are logical pixels. The caller scales the moving rect once, for
//! both painting and pointer input.
use egui::{Context, Id};
use ritsu_framework::ui::motion::{animate, out_expo, out_quint};

pub(crate) fn begin(ctx: &Context, enabled: bool) {
    ctx.data_mut(|d| d.insert_temp(Id::new("stable-motion"), enabled));
}

pub(crate) fn enabled(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp(Id::new("stable-motion")).unwrap_or(true))
}

pub(crate) fn tween(ctx: &Context, id: Id, to: f32, duration: f32, ease: fn(f32) -> f32) -> f32 {
    if enabled(ctx) {
        animate(ctx, id, to, 0., duration, ease)
    } else {
        to
    }
}

/// Time since a drawable appeared or was rebound. Re-entering the visible
/// region is a fresh appearance, even when the map itself hasn't changed.
pub(crate) fn age(ctx: &Context, id: Id, binding: Id, duration: f32) -> f32 {
    let now = ctx.input(|i| i.time);
    let pass = ctx.cumulative_pass_nr();
    let elapsed = ctx.data_mut(|d| {
        let v = d.get_temp_mut_or_insert_with(id, || (pass, binding, now));
        if v.0 + 1 < pass || v.1 != binding {
            *v = (pass, binding, now);
        }
        v.0 = pass;
        (now - v.2) as f32
    });
    if !enabled(ctx) || elapsed >= duration {
        return duration;
    }
    ctx.request_repaint();
    elapsed.max(0.)
}

pub(crate) fn out_back(t: f32) -> f32 {
    let u = t - 1.;
    1. + u * u * (2.70158 * u + 1.70158)
}

pub(crate) fn tab(ctx: &Context, id: Id, selected: bool) -> f32 {
    tween(ctx, id, f32::from(selected), 0.04, out_quint)
}

fn target(open: bool, hover: bool) -> f32 {
    17. + if open { 0. } else { 80. } - if hover { 65. } else { 0. }
}

pub(crate) fn slide(ctx: &Context, id: Id, open: bool, hover: bool) -> f32 {
    tween(ctx, id.with("stable-x"), target(open, hover), 1.4, out_expo)
}

pub(crate) fn spread(
    ctx: &Context,
    key: Id,
    y: f32,
    selected: Option<f32>,
    hovered: Option<f32>,
) -> f32 {
    let side = |pos: f32| -> f32 {
        if pos < y {
            16.
        } else if pos > y {
            -16.
        } else {
            0.
        }
    };
    let to = selected.map_or(0., |pos| 16. + side(pos)) + hovered.map_or(0., side);
    let dt = ctx.input(|i| i.stable_dt);
    let enabled = enabled(ctx);
    let value = ctx.data_mut(|d| {
        let v = d.get_temp_mut_or_insert_with(key.with("stable-y"), || to);
        // Interpolation.DampContinuously with a half-life of 50 ms.
        *v = if enabled && (*v - to).abs() > 0.05 {
            to + (*v - to) * 2_f32.powf(-dt / 0.05)
        } else {
            to
        };
        *v
    });
    if value != to {
        ctx.request_repaint();
    }
    value
}

/// LegacyStableDropdown animates the whole list, including its backing.
/// Once dismissed only its paint is retained, so the fade cannot eat clicks.
#[derive(Clone, Default)]
struct Dropdown {
    pass: u64,
    closed: Option<f64>,
    settled: bool,
    shapes: std::sync::Arc<[egui::epaint::ClippedShape]>,
}

pub(crate) fn dropdown(ctx: &Context, id: Id, drawn: bool) {
    let key = id.with("stable-dropdown");
    let previous = ctx.data_mut(|d| d.remove_temp::<Dropdown>(key));
    if (!drawn && previous.is_none()) || !enabled(ctx) {
        return;
    }
    let pass = ctx.cumulative_pass_nr();
    let now = ctx.input(|i| i.time);
    let previous = previous.filter(|d| d.pass + 1 >= pass);
    if !drawn {
        if let Some(mut state) = previous {
            let since = *state.closed.get_or_insert(now);
            let t = ((now - since) as f32 / 0.3).max(0.);
            if t < 1. {
                let mut p = crate::screen_overlay(ctx);
                p.set_opacity(1. - out_quint(t));
                for item in state.shapes.iter() {
                    p.with_clip_rect(item.clip_rect).add(item.shape.clone());
                }
                state.pass = pass;
                ctx.data_mut(|d| d.insert_temp(key, state));
                ctx.request_repaint();
            }
        }
        return;
    }

    let t = age(ctx, id.with("opening"), id, 0.3);
    let factor = out_quint(t / 0.3);
    if let Some(mut state) = previous
        && state.closed.is_none()
        && state.settled
        && ctx.input(|i| i.events.is_empty() && !i.pointer.any_down())
    {
        state.pass = pass;
        ctx.data_mut(|d| d.insert_temp(key, state));
        return;
    }
    let Some(bounds) = ctx.memory(|m| m.area_rect(id)) else {
        return;
    };
    let layer = egui::LayerId::new(egui::Order::Foreground, id);
    let shapes = ctx.graphics_mut(|g| {
        let list = g.get_mut(layer)?;
        if factor < 1. {
            let bottom = bounds.top() + bounds.height() * factor;
            let count = list.all_entries().len();
            for index in 0..count {
                list.mutate_shape(egui::layers::ShapeIdx(index), |item| {
                    item.clip_rect.max.y = item.clip_rect.max.y.min(bottom);
                    egui::epaint::shape_transform::adjust_colors(&mut item.shape, move |c| {
                        if *c != egui::Color32::PLACEHOLDER {
                            *c = c.gamma_multiply(factor);
                        }
                    });
                });
            }
        }
        Some(list.all_entries().cloned().collect())
    });
    if let Some(shapes) = shapes {
        ctx.data_mut(|d| {
            d.insert_temp(
                key,
                Dropdown {
                    pass,
                    closed: None,
                    settled: t >= 0.3,
                    shapes,
                },
            )
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn closing_menu_fades_without_leaving_a_popup_open() {
        let ctx = Context::default();
        let id = Id::new("popup-test");
        let layer = egui::LayerId::new(egui::Order::Foreground, id);
        let frame = |time, open| {
            let output = ctx.run(
                egui::RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |ctx| {
                    begin(ctx, true);
                    if open {
                        egui::Area::new(id)
                            .order(layer.order)
                            .fade_in(false)
                            .fixed_pos(egui::Pos2::ZERO)
                            .show(ctx, |ui| {
                                let (r, _) = ui.allocate_exact_size(
                                    egui::vec2(80., 120.),
                                    egui::Sense::click(),
                                );
                                ui.painter().rect_filled(r, 0., egui::Color32::RED);
                            });
                    }
                    dropdown(ctx, id, open);
                },
            );
            output
                .shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    egui::Shape::Rect(r) if r.fill.g() == 0 && r.fill.b() == 0 => Some(r.fill.a()),
                    _ => None,
                })
                .max()
                .unwrap_or_default()
        };
        frame(0., true);
        let opening = frame(0.06, true);
        assert!(opening > 0 && opening < 255);
        assert_eq!(frame(0.4, true), 255);
        assert_eq!(frame(0.5, false), 255);
        let closing = frame(0.56, false);
        assert!(closing > 0 && closing < 255);
        assert!(!ctx.memory(|m| m.any_popup_open()));
        assert_eq!(frame(0.81, false), 0);
    }

    #[test]
    fn slide_reverses_from_the_current_value_and_motion_can_be_disabled() {
        let ctx = Context::default();
        let key = Id::new("map");
        let frame = |time, hover, motion| {
            let mut result = 0.;
            let _ = ctx.run(
                egui::RawInput {
                    time: Some(time),
                    ..Default::default()
                },
                |ctx| {
                    begin(ctx, motion);
                    result = slide(ctx, key, true, hover);
                },
            );
            result
        };
        assert_eq!(frame(0., false, true), 17.);
        assert_eq!(frame(0.1, true, true), 17.);
        let mid = frame(0.24, true, true);
        assert!((mid + 15.5).abs() < 0.01);
        assert!((frame(0.25, false, true) - mid).abs() < 0.01);
        assert_eq!(frame(0.3, true, false), -48.);
        assert_eq!(target(false, true), 32.);
    }
    #[test]
    fn neighbours_make_room_for_both_focus_and_hover() {
        let ctx = Context::default();
        begin(&ctx, false);
        let pos = |y| spread(&ctx, Id::new("row"), y, Some(77.), Some(154.));
        assert_eq!(
            [pos(0.), pos(77.), pos(154.), pos(231.)],
            [-16., 0., 32., 48.]
        );
    }
}
