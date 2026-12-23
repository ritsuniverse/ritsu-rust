//! ReplayPlayer and PlaybackSettings, adapted from osu! / Ritsu.
//! Copyright (c) ppy Pty Ltd <contact@ppy.sh>. MIT licence.
use crate::{
    controls::plate,
    duration,
    theme::{BACKGROUND, CONTROL, PINK, RAISED, SURFACE, TEXT, text},
};
use egui::{Align2, Area, Context, CursorIcon, Id, Order, Rect, Sense, Ui, pos2, vec2};
use ritsu_contracts::{Action, Screen, View};

#[derive(Clone, Copy)]
struct Playback {
    paused: bool,
    position: f64,
    end: f64,
    rate: f64,
}

pub(super) fn show(ctx: &Context, view: &View<'_>, action: &mut Action) {
    let hidden = ctx.data_mut(|d| {
        let id = Id::new("replay-hidden");
        let pref = id.with("default");
        if d.get_temp::<bool>(pref) != Some(view.settings.show_replay_settings) {
            d.insert_temp(pref, view.settings.show_replay_settings);
            d.insert_temp(id, !view.settings.show_replay_settings);
        }
        let value = d.get_temp_mut_or_default::<bool>(id);
        *value
    });
    let toggle = crate::shortcuts::consume(ctx, crate::shortcuts::Command::Hud);
    if toggle {
        ctx.data_mut(|d| d.insert_temp(Id::new("replay-hidden"), !hidden));
    }
    if hidden != toggle {
        ctx.set_cursor_icon(CursorIcon::None);
        return;
    }
    Playback {
        paused: view.screen == Screen::Paused,
        position: view.time_ms,
        end: view.replay_duration_ms.max(0.),
        rate: view.replay_speed,
    }
    .draw(ctx, action);
    drawer(ctx, view, action);
}

fn drawer(ctx: &Context, view: &View<'_>, action: &mut Action) {
    use crate::controls::{Icon, icon_scaled};
    let screen = ctx.screen_rect();
    let (bar, _, _) = layout(screen);
    let s = ((bar.top() - screen.top()) / 790.)
        .min(screen.width() / 430.)
        .clamp(0.01, 1.35);
    let id = Id::new("replay-drawer");
    let pointer = ctx.input(|i| i.pointer.hover_pos());
    let held = ctx.input(|i| i.pointer.primary_down());
    let open = ctx.data_mut(|d| {
        let open = d.get_temp_mut_or_default::<bool>(id);
        let threshold = screen.right() - if *open { 420. } else { 60. } * s;
        *open = (*open && held) || pointer.is_some_and(|p| p.x >= threshold && p.y < bar.top());
        *open
    });
    let f = ctx.animate_bool_with_time(id.with("expand"), open, 0.18);
    let origin = screen.right_top() + vec2(-365. * f, 116.) * s;
    let gear = Rect::from_min_size(origin - vec2(53., 0.) * s, vec2(48., 48.) * s);
    Area::new(id.with("area"))
        .order(Order::Foreground)
        .fixed_pos(gear.min)
        .constrain(false)
        .default_size(vec2(418., 656.) * s)
        .fade_in(false)
        .sense(Sense::hover())
        .show(ctx, |ui| {
            ui.set_min_size(vec2(418., 656.) * s);
            ui.painter().rect_filled(
                gear,
                8. * s,
                BACKGROUND.gamma_multiply(if open { 0.96 } else { 0.65 }),
            );
            icon_scaled(ui.painter(), gear.center(), Icon::Settings, TEXT, s);
            if f == 0. {
                return;
            }
            let panel = Rect::from_min_size(origin, vec2(365., 654.) * s);
            ui.painter()
                .rect_filled(panel, 8. * s, BACKGROUND.gamma_multiply(0.96));
            text(
                ui.painter(),
                origin + vec2(13., 21.) * s,
                Align2::LEFT_CENTER,
                "PLAYBACK",
                19. * s,
                TEXT,
            );
            for (i, title) in ["< Frame", "Frame >"].into_iter().enumerate() {
                let rect = Rect::from_min_size(
                    origin + vec2(17. + 167. * i as f32, 43.) * s,
                    vec2(158., 44.) * s,
                );
                if crate::controls::tab_at(ui, rect, title, false).clicked() {
                    *action = Action::ReplayStep(i == 1);
                }
            }
            let mut draft = view.settings.clone();
            crate::launch::replay_options(ui, origin + vec2(0., 103.) * s, s, &mut draft);
            if draft != *view.settings {
                *action = Action::ReplayOptions(draft);
            }
        });
}

fn layout(screen: Rect) -> (Rect, f32, bool) {
    let s = (screen.height() / 760.)
        .clamp(0.9, 1.6)
        .min(screen.width() / 410.)
        .min(screen.height() / 150.)
        .max(0.01);
    let width = (screen.width() - 20. * s).min(740. * s);
    let compact = width < 610. * s;
    let size = vec2(width, if compact { 112. } else { 80. } * s);
    let origin = screen.center_bottom() - vec2(size.x * 0.5, size.y + 64. * s);
    (Rect::from_min_size(origin, size), s, compact)
}

impl Playback {
    fn draw(self, ctx: &Context, action: &mut Action) {
        let id = Id::new("replay-playback");
        let (panel, s, compact) = layout(ctx.screen_rect());
        let pass = ctx.cumulative_pass_nr();
        let (now, active) = ctx.input(|i| {
            let pointer = &i.pointer;
            (
                i.time,
                self.paused
                    || pointer.is_moving()
                    || pointer.primary_down()
                    || pointer.primary_released()
                    || pointer.hover_pos().is_some_and(|p| panel.contains(p))
                    || i.events
                        .iter()
                        .any(|e| matches!(e, egui::Event::Key { pressed: true, .. })),
            )
        });
        // Reset on entry so a new replay never inherits hidden controls.
        let last = ctx.data_mut(|d| {
            let last = d
                .get_temp::<(u64, f64)>(id)
                .filter(|(previous, _)| !active && previous + 1 == pass)
                .map_or(now, |(_, t)| t);
            d.insert_temp(id, (pass, last));
            last
        });
        let opacity = ((last + 2.2 - now) / 0.2).clamp(0., 1.) as f32;
        if opacity == 0. {
            ctx.set_cursor_icon(CursorIcon::None);
            return;
        }
        Area::new(id)
            .order(Order::Foreground)
            .fixed_pos(panel.min)
            .default_size(panel.size())
            .fade_in(false)
            .sense(Sense::hover())
            .show(ctx, |ui| {
                ui.set_min_size(panel.size());
                ui.set_opacity(opacity);
                ui.painter()
                    .rect_filled(panel, 10. * s, BACKGROUND.gamma_multiply(0.96));
                let inner = panel.shrink2(vec2(12., 6.) * s);
                let timeline = inner.with_max_y(inner.top() + 30. * s);
                let track = timeline.shrink2(vec2(55. * s, 0.));
                let seek = slider(ui, "seek", track, s, self.position / self.end.max(1.));
                let position = seek.map_or(self.position, |f| f * self.end);
                if seek.is_some() && self.end > 0. {
                    *action = Action::ReplaySeek(position);
                }
                for (point, align, value) in [
                    (timeline.left_center(), Align2::LEFT_CENTER, position),
                    (timeline.right_center(), Align2::RIGHT_CENTER, self.end),
                ] {
                    text(ui.painter(), point, align, duration(value), 14. * s, TEXT);
                }
                let row = Rect::from_min_size(
                    inner.min + vec2(0., 34.) * s,
                    vec2(inner.width(), 32. * s),
                );
                let controls = if compact {
                    row
                } else {
                    row.with_max_x(row.left() + 376. * s)
                };
                self.buttons(ui, controls, s, action);
                let rate = if compact {
                    row.translate(vec2(0., 34. * s))
                } else {
                    row.with_min_x(controls.right() + 16. * s)
                };
                self.speed(ui, rate, s, action);
            });
    }

    fn buttons(self, ui: &Ui, row: Rect, s: f32, action: &mut Action) {
        let seek =
            |delta: f64| Action::ReplaySeek((self.position + delta * 1000.).clamp(0., self.end));
        let (label, toggle) = if self.paused {
            ("Play", Action::Resume)
        } else {
            ("Pause", Action::Pause)
        };
        let mut left = row.left();
        for (i, (width, title, hint, command)) in [
            (
                72.,
                "Restart",
                &format!(
                    "Restart ({})",
                    crate::shortcuts::Command::Restart.active(ui.ctx()).label()
                ) as &str,
                Action::ReplaySeek(0.),
            ),
            (48., "-10s", "Back 10 seconds", seek(-10.)),
            (44., "-1s", "Back 1 second", seek(-1.)),
            (
                68.,
                label,
                &format!(
                    "Play or pause ({})",
                    crate::shortcuts::Command::Toggle.active(ui.ctx()).label()
                ),
                toggle,
            ),
            (44., "+1s", "Forward 1 second", seek(1.)),
            (48., "+10s", "Forward 10 seconds", seek(10.)),
            (52., "Exit", "Exit replay (Esc)", Action::Back),
        ]
        .into_iter()
        .enumerate()
        {
            let right = left + row.width() * (width / 376.);
            let rect = row.with_min_x(left).with_max_x(right).shrink2(vec2(s, 0.));
            left = right;
            let response = ui
                .interact(rect, ui.id().with(i), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(hint);
            let fill = if i == 3 { PINK } else { CONTROL };
            let top = if response.hovered() {
                fill.lerp_to_gamma(TEXT, 0.23)
            } else {
                fill
            };
            plate(ui.painter(), rect, top, fill);
            text(
                ui.painter(),
                rect.center(),
                Align2::CENTER_CENTER,
                title,
                13. * s,
                if i == 3 { BACKGROUND } else { TEXT },
            );
            if response.clicked() {
                *action = command;
            }
        }
    }

    fn speed(self, ui: &Ui, row: Rect, s: f32, action: &mut Action) {
        text(
            ui.painter(),
            row.left_center(),
            Align2::LEFT_CENTER,
            "Speed",
            13. * s,
            TEXT,
        );
        let reset = row.with_min_x(row.right() - 52. * s);
        let track = row
            .with_min_x(row.left() + 50. * s)
            .with_max_x(reset.left() - 10. * s);
        let mut rate = self.rate;
        if let Some(f) = slider(ui, "speed", track, s, (rate - 0.05) / 1.95) {
            rate = (5. + f * 195.).round() / 100.;
        }
        let response = ui
            .interact(reset, ui.id().with("reset-speed"), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Reset speed to 1.00×");
        if response.clicked() {
            rate = 1.;
        }
        if rate != self.rate {
            *action = Action::ReplaySpeed(rate);
        }
        let fill = if response.hovered() { RAISED } else { SURFACE };
        ui.painter().rect_filled(reset, 5. * s, fill);
        text(
            ui.painter(),
            reset.center(),
            Align2::CENTER_CENTER,
            format!("{rate:.2}×"),
            14. * s,
            PINK,
        );
    }
}

fn slider(ui: &Ui, name: &str, rect: Rect, s: f32, value: f64) -> Option<f64> {
    let response = ui
        .interact(rect, ui.id().with(name), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand);
    let changed = response.clicked()
        || response.drag_stopped()
        || (response.dragged() && response.drag_delta().x != 0.);
    let target = response
        .interact_pointer_pos()
        .filter(|_| changed)
        .map(|p| f64::from(((p.x - rect.left()) / rect.width().max(1.)).clamp(0., 1.)));
    let fraction = target.unwrap_or(value).clamp(0., 1.) as f32;
    let track = Rect::from_center_size(rect.center(), vec2(rect.width(), 4. * s));
    let thumb = pos2(track.left() + track.width() * fraction, track.center().y);
    let p = ui.painter();
    p.rect_filled(track, 2. * s, CONTROL);
    p.rect_filled(track.with_max_x(thumb.x), 2. * s, PINK);
    let radius = if response.hovered() || response.dragged() {
        7.
    } else {
        5.
    };
    p.circle_filled(thumb, radius * s, TEXT);
    target
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, Pos2, RawInput};

    #[test]
    fn drag_timeline_and_change_playback_in_both_layouts() {
        for width in [320., 1280.] {
            let ctx = Context::default();
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(width, 720.));
            let (panel, s, compact) = layout(screen);
            assert!(screen.contains_rect(panel));
            assert_eq!(compact, width == 320.);
            let playback = Playback {
                paused: true,
                position: 1000.,
                end: 10000.,
                rate: 1.,
            };
            let frame = |events| {
                let mut action = Action::None;
                let input = RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| playback.draw(ctx, &mut action));
                action
            };
            let button = |pos, pressed| Event::PointerButton {
                pos,
                pressed,
                button: PointerButton::Primary,
                modifiers: Modifiers::NONE,
            };
            let click = |p| {
                frame(vec![
                    Event::PointerMoved(p),
                    button(p, true),
                    button(p, false),
                ])
            };
            frame(vec![]);
            frame(vec![]);
            let middle = panel.center_top() + vec2(0., 21. * s);
            assert!(matches!(click(middle), Action::ReplaySeek(t) if (t - 5000.).abs() < 0.1));
            frame(vec![button(middle, true)]);
            let before = pos2(panel.left() - s, middle.y);
            assert!(matches!(
                frame(vec![Event::PointerMoved(before)]),
                Action::ReplaySeek(0.)
            ));
            frame(vec![button(before, false)]);
            let toggle = panel.min + vec2(200., 56.) * s;
            assert!(matches!(click(toggle), Action::Resume));
            let speed = panel.right_bottom() - vec2(76., 24.) * s;
            assert!(
                matches!(click(speed), Action::ReplaySpeed(rate) if (1.9..=2.).contains(&rate))
            );
        }
    }
}
