//! ReplayPlayer and PlaybackSettings, adapted from osu! / Ritsu.
//! Copyright (c) ppy Pty Ltd <contact@ppy.sh>. MIT licence.
use crate::{
    controls::plate,
    duration,
    theme::{BACKGROUND, CONTROL, PINK, RAISED, SURFACE, TEXT, text},
};
use egui::{Align2, Area, Context, CursorIcon, Id, Order, Rect, Sense, Ui, pos2, vec2};
use ritsu_contracts::{Action, ReviewCommand, Screen, View};
use ritsu_framework::ui::spot::{self, Form};

#[derive(Clone, Copy)]
pub struct Playback {
    pub paused: bool,
    pub position: f64,
    pub end: f64,
    pub rate: f64,
}

pub(super) fn show(ctx: &Context, view: &View<'_>, action: &mut Action) {
    draw_analysis(ctx, view);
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
    let f = ritsu_framework::ui::motion::toggle(ctx, id.with("expand"), open, 0.18);
    let origin = screen.right_top() + vec2(-365. * f, 142.) * s;
    let gear = Rect::from_min_size(origin - vec2(53., 0.) * s, vec2(48., 48.) * s);
    spot::mark(ctx, "replay.closer", gear, Form::Upright);
    Area::new(id.with("area"))
        .order(Order::Middle)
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
                ritsu_lang::tr("replay.playback"),
                19. * s,
                TEXT,
            );
            for (i, title) in [
                ritsu_lang::tr("replay.before"),
                ritsu_lang::tr("replay.after"),
            ]
            .into_iter()
            .enumerate()
            {
                let rect = Rect::from_min_size(
                    origin + vec2(17. + 167. * i as f32, 43.) * s,
                    vec2(158., 44.) * s,
                );
                if crate::controls::tab_at(ui, rect, title, false).clicked() {
                    *action = Action::ReplayStep(i == 1);
                }
            }
            let tab_id = ui.id().with("review-tab");
            let mut review = ui.data_mut(|d| *d.get_temp_mut_or_default::<bool>(tab_id));
            for (i, title) in [
                ritsu_lang::tr("bar.settings"),
                ritsu_lang::tr("replay.review"),
            ]
            .into_iter()
            .enumerate()
            {
                let r = Rect::from_min_size(
                    origin + vec2(132. + i as f32 * 111., 4.) * s,
                    vec2(107., 33.) * s,
                );
                if crate::controls::tab_at(ui, r, title, review == (i == 1)).clicked() {
                    review = i == 1;
                    ui.data_mut(|d| d.insert_temp(tab_id, review));
                }
            }
            if review {
                review_panel(ui, origin, s, view, action);
                return;
            }
            let mut draft = view.settings.clone();
            // The unit of the 4.0 controls, on the scale of this panel.
            let u = 10. * s;
            let area = Rect::from_min_size(origin + vec2(10., 98.) * s, vec2(345., 546.) * s);
            let quick = crate::quick::Quick {
                settings: &mut draft,
                offset: None,
                input: false,
            };
            quick.show(ui, Id::new("replay-quick"), area, u);
            if draft != *view.settings {
                *action = Action::ReplayOptions(draft);
            }
        });
}

#[derive(Default, Clone, Copy)]
struct Analysis {
    clicks: bool,
    path: bool,
    frames: bool,
}

fn draw_analysis(ctx: &Context, view: &View<'_>) {
    let opts = ctx.data_mut(|d| *d.get_temp_mut_or_default::<Analysis>(Id::new("analysis")));
    if !opts.clicks && !opts.path && !opts.frames {
        return;
    }
    let field = crate::game_field(ctx.screen_rect(), view.settings);
    let p = ctx.layer_painter(egui::LayerId::background());
    let samples = &view.review.samples;
    let end = samples.partition_point(|f| f.ms <= view.time_ms);
    let start = samples[..end].partition_point(|f| f.ms < view.time_ms - 800.);
    let mut previous = None;
    for sample in &samples[start..end] {
        let [x, y] = sample.pos;
        let pos = crate::theme::point(field, x, y);
        let fade = (1. - (view.time_ms - sample.ms) / 800.) as f32;
        let colour = TEXT.gamma_multiply(fade);
        if opts.path
            && let Some(from) = previous
        {
            p.line_segment([from, pos], (1.5, colour));
        }
        if opts.frames {
            p.circle_filled(pos, 2.5, colour);
        }
        if opts.clicks && sample.pressed != 0 {
            p.circle_stroke(pos, 9., (2.5, PINK.gamma_multiply(fade)));
        }
        previous = Some(pos);
    }
}

fn jump_target(input: &str, starts: &[f64], end: f64) -> Option<f64> {
    let input = input.trim();
    if let Some(number) = input.strip_prefix('#') {
        return starts
            .get(number.parse::<usize>().ok()?.checked_sub(1)?)
            .copied();
    }
    let seconds = if let Some((minutes, seconds)) = input.split_once(':') {
        let seconds = seconds.parse::<f64>().ok()?;
        if !(0.0..60.).contains(&seconds) {
            return None;
        }
        f64::from(minutes.parse::<u32>().ok()?) * 60. + seconds
    } else {
        input.parse::<f64>().ok()?
    };
    let ms = seconds * 1000.;
    (0.0..=end).contains(&ms).then_some(ms)
}

fn review_panel(ui: &mut Ui, origin: egui::Pos2, s: f32, view: &View<'_>, action: &mut Action) {
    use crate::controls::tab_at;
    use ReviewCommand::*;
    let r = |x, y, w| Rect::from_min_size(origin + vec2(x, y) * s, vec2(w, 36.) * s);
    let review = view.review;
    let now = view.time_ms.max(0.);
    let input_id = ui.id().with("jump");
    let mut input = ui.data_mut(|d| d.get_temp::<String>(input_id).unwrap_or_default());
    let response = ui.put(
        r(17., 104., 236.),
        egui::TextEdit::singleline(&mut input).hint_text(ritsu_lang::tr("replay.jump")),
    );
    let target = jump_target(&input, &review.starts, view.replay_duration_ms);
    if response.changed() {
        ui.data_mut(|d| d.insert_temp(input_id, input));
    }
    if (tab_at(
        ui,
        r(260., 104., 82.),
        ritsu_lang::tr("replay.go"),
        target.is_some(),
    )
    .clicked()
        || response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
        && let Some(ms) = target
    {
        *action = Action::ReplayReview(Jump(ms));
    }
    for (i, (name, times)) in [
        (ritsu_lang::tr("replay.object"), &review.starts),
        (ritsu_lang::tr("replay.miss"), &review.misses),
        (ritsu_lang::tr("replay.mark"), &review.bookmarks),
    ]
    .into_iter()
    .enumerate()
    {
        let y = 152. + 44. * i as f32;
        let left = times.partition_point(|&ms| ms < now);
        let right = times.partition_point(|&ms| ms <= now);
        for (x, label, index) in [
            (17., format!("< {name}"), left.wrapping_sub(1)),
            (237., format!("{name} >"), right),
        ] {
            if tab_at(ui, r(x, y, 105.), &label, false).clicked()
                && let Some(&ms) = times.get(index)
            {
                *action = Action::ReplayReview(Jump(ms));
            }
        }
        text(
            ui.painter(),
            r(122., y, 115.).center(),
            Align2::CENTER_CENTER,
            format!("{right} / {}", times.len()),
            14. * s,
            TEXT,
        );
    }
    let marked = review.bookmarks.iter().any(|&ms| (ms - now).abs() <= 100.);
    if tab_at(
        ui,
        r(17., 287., 325.),
        if marked {
            ritsu_lang::tr("replay.remove_mark")
        } else {
            ritsu_lang::tr("replay.add_mark")
        },
        marked,
    )
    .clicked()
    {
        *action = Action::ReplayReview(ToggleBookmark);
    }
    for (i, (label, cmd, active)) in [
        (
            ritsu_lang::tr("replay.set_a"),
            SetA,
            review.loop_a.is_some(),
        ),
        (
            ritsu_lang::tr("replay.set_b"),
            SetB,
            review.loop_b.is_some(),
        ),
        (ritsu_lang::tr("replay.clear"), ClearLoop, false),
    ]
    .into_iter()
    .enumerate()
    {
        if tab_at(ui, r(17. + i as f32 * 110., 336., 105.), label, active).clicked() {
            *action = Action::ReplayReview(cmd);
        }
    }
    let status = match (review.loop_a, review.loop_b) {
        (Some(a), Some(b)) => ritsu_lang::fill(
            "replay.loop",
            &[
                ("a", &format!("{:.3}", a / 1000.)),
                ("b", &format!("{:.3}", b / 1000.)),
            ],
        ),
        (Some(a), None) => {
            ritsu_lang::fill("replay.loop_b", &[("a", &format!("{:.3}", a / 1000.))])
        }
        _ => ritsu_lang::tr("replay.loop_none").into(),
    };
    text(
        ui.painter(),
        r(17., 375., 325.).center(),
        Align2::CENTER_CENTER,
        status,
        15. * s,
        TEXT,
    );
    text(
        ui.painter(),
        r(17., 420., 325.).left_center(),
        Align2::LEFT_CENTER,
        ritsu_lang::tr("replay.analysis"),
        16. * s,
        TEXT,
    );
    let id = Id::new("analysis");
    let mut opts = ui.data_mut(|d| *d.get_temp_mut_or_default::<Analysis>(id));
    for (i, (name, enabled)) in [
        (ritsu_lang::tr("replay.clicks"), &mut opts.clicks),
        (ritsu_lang::tr("replay.path"), &mut opts.path),
        (ritsu_lang::tr("replay.points"), &mut opts.frames),
    ]
    .into_iter()
    .enumerate()
    {
        if tab_at(ui, r(17. + i as f32 * 110., 461., 105.), name, *enabled).clicked() {
            *enabled = !*enabled;
        }
    }
    ui.data_mut(|d| d.insert_temp(id, opts));
    text(
        ui.painter(),
        r(17., 511., 325.).center(),
        Align2::CENTER_CENTER,
        ritsu_lang::fill("replay.time", &[("n", &format!("{:.3}", now / 1000.))]),
        16. * s,
        TEXT,
    );
    if tab_at(ui, r(17., 585., 325.), ritsu_lang::tr("prof.export"), false).clicked() {
        *action = Action::ExportReplay(None);
    }
}

#[test]
fn jumps_accept_chart_time_and_one_based_objects() {
    let starts = [1200., 3400.];
    let jump = |value| jump_target(value, &starts, 90000.);
    assert_eq!(jump("#2"), Some(3400.));
    assert_eq!(jump("1:20.25"), Some(80250.));
    assert_eq!(jump("5"), Some(5000.));
    for invalid in ["#0", "#3", "NaN", "-5", "1:60", "91"] {
        assert_eq!(jump(invalid), None);
    }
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
    pub fn shortcut(
        self,
        input: &egui::InputState,
        settings: &ritsu_contracts::Settings,
    ) -> Action {
        use crate::shortcuts::Command::*;
        use egui::{Key, PointerButton};
        let pressed = |cmd: crate::shortcuts::Command| cmd.binding(settings).pressed(input);
        let once = |cmd: crate::shortcuts::Command| cmd.binding(settings).once(input);
        if input.key_pressed(Key::Escape) {
            Action::Back
        } else if pressed(StepBack) || pressed(Step) {
            Action::ReplayStep(pressed(Step))
        } else if once(Toggle) || input.pointer.button_clicked(PointerButton::Middle) {
            if self.paused {
                Action::Resume
            } else {
                Action::Pause
            }
        } else if pressed(Rewind) || pressed(Forward) {
            let step = if pressed(Rewind) { -5000. } else { 5000. };
            Action::ReplaySeek(self.position + step * self.rate)
        } else if pressed(Faster) || pressed(Slower) {
            let step = if pressed(Faster) { 0.1 } else { -0.1 };
            Action::ReplaySpeed(self.rate + step)
        } else if once(Restart) || once(RestartAlt) {
            Action::ReplaySeek(0.)
        } else if once(Finish) {
            Action::ReplaySeek(self.end)
        } else {
            Action::None
        }
    }

    fn draw(self, ctx: &Context, action: &mut Action) {
        self.draw_at(ctx, action, layout(ctx.screen_rect()));
    }

    /// Keep the catch line and mania receptors clear even in short windows.
    pub fn draw_scrolling(self, ctx: &Context, action: &mut Action) {
        let screen = ctx.screen_rect();
        let s = (screen.width() / 770.)
            .min(screen.height() / 500.)
            .clamp(0.01, 1.6);
        let panel = Rect::from_center_size(
            screen.center_bottom() - vec2(0., 46. * s),
            vec2(740., 80.) * s,
        );
        self.draw_at(ctx, action, (panel, s, false));
    }

    fn draw_at(self, ctx: &Context, action: &mut Action, (panel, s, compact): (Rect, f32, bool)) {
        let id = Id::new("replay-playback");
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
                        .any(|e| matches!(e, egui::Event::Key { key, pressed: true, .. } if !ritsu_framework::keyboard::modifier(*key))),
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
            .order(Order::Middle)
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
                spot::mark(ctx, "replay.bar", panel, Form::Upright);
                spot::mark(ctx, "replay.timeline", timeline, Form::Upright);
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
                spot::mark(ctx, "replay.controls", controls, Form::Upright);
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
            (ritsu_lang::tr("music.play"), Action::Resume)
        } else {
            (ritsu_lang::tr("music.pause"), Action::Pause)
        };
        let mut left = row.left();
        for (i, (width, title, hint, command)) in [
            (
                72.,
                ritsu_lang::tr("replay.restart"),
                &ritsu_lang::fill(
                    "replay.restart_key",
                    &[(
                        "key",
                        &crate::shortcuts::Command::Restart.active(ui.ctx()).label(),
                    )],
                ) as &str,
                Action::ReplaySeek(0.),
            ),
            (
                48.,
                "-10s",
                &ritsu_lang::count("replay.back", 10),
                seek(-10.),
            ),
            (44., "-1s", &ritsu_lang::count("replay.back", 1), seek(-1.)),
            (
                68.,
                label,
                &ritsu_lang::fill(
                    "replay.toggle",
                    &[(
                        "key",
                        &crate::shortcuts::Command::Toggle.active(ui.ctx()).label(),
                    )],
                ),
                toggle,
            ),
            (
                44.,
                "+1s",
                &ritsu_lang::count("replay.forward", 1),
                seek(1.),
            ),
            (
                48.,
                "+10s",
                &ritsu_lang::count("replay.forward", 10),
                seek(10.),
            ),
            (
                52.,
                ritsu_lang::tr("leave.exit"),
                ritsu_lang::tr("replay.exit"),
                Action::Back,
            ),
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
            ritsu_lang::tr("select.speed"),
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
            .on_hover_text(ritsu_lang::tr("replay.reset_speed"));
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
