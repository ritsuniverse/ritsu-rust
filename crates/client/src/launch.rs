//! PlayerLoader, BeatmapMetadataDisplay and PlayerSettings (ppy, MIT).
use crate::{
    carousel,
    controls::{self, Icon},
    menu::Menu,
    scene::LibraryHeading,
    theme::*,
    topbar::{self, Destination},
};
use egui::{
    Align2, Color32, Context, CursorIcon, FontId, Key, Painter, Pos2, Rect, Sense, Stroke,
    StrokeKind, Ui, vec2,
};
use ritsu_contracts::{MapInfo, Settings};

const GOLD: Color32 = Color32::from_rgb(255, 205, 32);
const WHITE: Color32 = Color32::WHITE;

#[derive(Default)]
pub struct Response {
    pub back: bool,
    pub paused: bool,
    pub settings: bool,
    pub home: bool,
    pub visual_hover: bool,
}

fn adjusting_slider(ctx: &Context) -> bool {
    use crate::shortcuts::Command::*;
    let [a, b] = [Decrease, Increase].map(|cmd| cmd.active(ctx));
    ctx.input(|i| a.held(i) || b.held(i))
}
fn reveal(seconds: f32) -> f32 {
    1. - (1. - (seconds / 0.5).clamp(0., 1.)).powi(5)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn show(
    ctx: &Context,
    map: &MapInfo,
    settings: &mut Settings,
    offset_ms: &mut i32,
    elapsed: f32,
    enabled: bool,
    heading: &LibraryHeading,
    menu: &mut Menu,
    replay: bool,
) -> Response {
    let popup = topbar::is_open(ctx);
    let nav = topbar::show(ctx, Destination::Select, enabled);
    let active = enabled && !popup && !topbar::is_open(ctx) && nav == Destination::None;
    let mut result = Response {
        back: nav == Destination::Select || (active && ctx.input(|i| i.key_pressed(Key::Escape))),
        settings: nav == Destination::Settings,
        home: nav == Destination::Home,
        ..Default::default()
    };
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            let screen = ui.max_rect();
            let s = (screen.height() / 1080.).min(screen.width() / 1050.);
            let sides = reveal(elapsed - 0.75);
            let origin = screen.right_top()
                + vec2(
                    (-392. + (1. - sides) * 64.) * s,
                    topbar::height(ctx) + 33. * s,
                );
            let panel = |y, h| Rect::from_min_size(origin + vec2(0., y * s), vec2(359., h) * s);
            let boxes = [panel(0., 367.), panel(395., 230.), panel(652., 102.)];
            let back = Rect::from_min_size(
                screen.left_bottom() + vec2(21., -80.) * s,
                vec2(329., 65.) * s,
            );
            use crate::shortcuts::Command::*;
            let [a, b] = [Decrease, Increase].map(|cmd| cmd.active(ctx));
            let (pointer, focused, held, moved) = ctx.input(|i| {
                (
                    i.pointer.hover_pos(),
                    i.focused,
                    i.pointer.any_down(),
                    i.pointer.delta() != egui::Vec2::ZERO
                        || i.pointer.any_released()
                        || i.raw_scroll_delta.y != 0.
                        || a.pressed(i)
                        || b.pressed(i),
                )
            });
            let over = |r: Rect| pointer.is_some_and(|p| r.contains(p));
            let hovered = sides > 0. && boxes.into_iter().any(over);
            if active && !hovered && crate::wheel_now(ctx).is_none() {
                crate::let_wheel_set_volume(ctx, crate::Wheel::Volume);
            }
            let idle_id = ui.id().with("launch-activity");
            let idle = ctx.data_mut(|d| {
                let last = d.get_temp_mut_or_insert_with(idle_id, || 0f32);
                if *last > elapsed || moved || held {
                    *last = elapsed;
                }
                elapsed - *last >= 1.5
            });
            result.visual_hover = active && hovered && over(boxes[0]);
            result.paused = !active
                || (!replay && !focused)
                || held
                || adjusting_slider(ctx)
                || (!idle
                    && (hovered
                        || over(back)
                        || pointer.is_some_and(|p| p.y < screen.top() + topbar::height(ctx))));
            if !active {
                ui.disable();
            }
            let preview = ritsu_framework::ui::motion::toggle(
                ctx,
                ui.id().with("launch-preview"),
                result.visual_hover,
                0.2,
            );
            let blur = 0.3 + (settings.blur - 0.3) * preview;
            let dim = 0.28 + (settings.dim - 0.28) * preview;
            backdrop(ui.painter(), screen);
            heading.draw_loading_cover(ui.painter(), screen, blur, 0);
            ui.painter()
                .rect_filled(screen, 0, Color32::from_black_alpha((dim * 255.) as u8));

            let center = egui::pos2(
                screen.center().x.min(origin.x - 330. * s),
                screen.center().y,
            );
            ui.scope(|ui| {
                ui.set_opacity(reveal(elapsed - 0.5));
                metadata(ui, map, heading, menu, center, s, result.paused);
                // Local v2 records are standard, unmodded plays only.
                if replay {
                    shadow(
                        ui.painter(),
                        center + vec2(0., 187.) * s,
                        Align2::CENTER_CENTER,
                        "Local replay  ·  osu!standard  ·  NM",
                        20. * s,
                        GOLD,
                    );
                }
            });
            if sides > 0. {
                ui.scope(|ui| {
                    ui.set_opacity(sides);
                    for (bounds, title) in boxes.into_iter().zip([
                        "VISUAL SETTINGS",
                        "AUDIO SETTINGS",
                        "INPUT SETTINGS",
                    ]) {
                        ui.painter().rect_filled(
                            bounds,
                            6. * s,
                            Color32::from_black_alpha(if over(bounds) { 105 } else { 32 }),
                        );
                        shadow(
                            ui.painter(),
                            bounds.min + vec2(13., 21.) * s,
                            Align2::LEFT_CENTER,
                            title,
                            19. * s,
                            WHITE,
                        );
                    }
                    Panel { ui, origin, s }.draw(settings, offset_ms);
                });
            }
            let footer = Rect::from_min_max(screen.left_bottom() - vec2(0., 65. * s), screen.max);
            ui.painter()
                .rect_filled(footer, 0, Color32::from_black_alpha(78));
            let click = ui
                .interact(back, ui.id().with("launch-back"), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand);
            let pink = if click.hovered() {
                PINK
            } else {
                Color32::from_rgb(221, 49, 166)
            };
            controls::plate(ui.painter(), back, pink, pink);
            controls::icon_scaled(
                ui.painter(),
                back.center() - vec2(47. * s, 0.),
                Icon::Back,
                WHITE,
                1.3 * s,
            );
            shadow(
                ui.painter(),
                back.center() + vec2(11. * s, 0.),
                Align2::CENTER_CENTER,
                "Back",
                18. * s,
                WHITE,
            );
            result.back |= click.clicked();
        });
    result
}

fn shadow(p: &Painter, pos: Pos2, align: Align2, label: &str, size: f32, color: Color32) {
    text(
        p,
        pos + vec2(0., size * 0.075),
        align,
        label,
        size,
        Color32::from_black_alpha(68),
    );
    text(p, pos, align, label, size, color);
}

fn metadata(
    ui: &mut Ui,
    map: &MapInfo,
    heading: &LibraryHeading,
    menu: &mut Menu,
    center: Pos2,
    s: f32,
    paused: bool,
) {
    let pt = |x, y| center + vec2(x, y) * s;
    menu.select_logo(
        ui,
        Rect::from_center_size(pt(0., -171.), vec2(102., 102.) * s),
        false,
    );
    let p = ui.painter();
    let line = |label: &str, x, y, size: f32, max: f32, align: Align2| {
        let width = p
            .layout_no_wrap(label.to_owned(), FontId::proportional(size * s), WHITE)
            .size()
            .x;
        let font = size * s * (max * s / width.max(1.)).clamp(0.62, 1.);
        let pos = pt(x, y);
        let bounds = align.anchor_size(pos, vec2(max * s, 2. * size * s));
        shadow(&p.with_clip_rect(bounds), pos, align, label, font, WHITE);
    };
    line(&map.title, 0., -73., 40., 640., Align2::CENTER_CENTER);
    line(&map.artist, 0., -32., 29., 640., Align2::CENTER_CENTER);
    let banner = Rect::from_center_size(pt(0., 36.), vec2(400., 79.) * s);
    let radius = (15. * s) as u8;
    p.rect_filled(banner, radius, RAISED);
    heading.draw_loading_cover(p, banner, 0., radius);
    let pause =
        ritsu_framework::ui::motion::toggle(ui.ctx(), ui.id().with("launch-paused"), paused, 0.12);
    if pause > 0. {
        let mut overlay = p.clone();
        overlay.multiply_opacity(pause);
        overlay.rect_filled(
            banner,
            radius,
            Color32::from_rgba_unmultiplied(205, 32, 132, 134),
        );
        shadow(
            &overlay,
            banner.center(),
            Align2::CENTER_CENTER,
            "Loading paused...",
            20. * s,
            WHITE,
        );
    }
    line(&map.version, 0., 109., 28., 640., Align2::CENTER_CENTER);
    if let Some(d) = &map.difficulty {
        let pill = Rect::from_center_size(pt(0., 144.), vec2(78., 25.) * s);
        p.rect_filled(pill, 13. * s, carousel::star_color(d.stars));
        text(
            p,
            pill.center(),
            Align2::CENTER_CENTER,
            format!("★ {:.2}", d.stars),
            16. * s,
            if d.stars >= 5.8 { WHITE } else { BACKGROUND },
        );
    }
    for (label, val, y) in [
        ("Source", &map.source, 223.),
        ("Mapper", &map.creator, 244.),
    ] {
        shadow(
            p,
            pt(-24., y),
            Align2::RIGHT_CENTER,
            label,
            17. * s,
            Color32::from_white_alpha(155),
        );
        line(
            if val.is_empty() { "-" } else { val },
            -10.,
            y,
            17.,
            315.,
            Align2::LEFT_CENTER,
        );
    }
}

pub(super) fn replay_options(ui: &mut Ui, origin: Pos2, s: f32, settings: &mut Settings) {
    for (y, title) in [(21., "VISUAL SETTINGS"), (416., "AUDIO SETTINGS")] {
        shadow(
            ui.painter(),
            origin + vec2(13., y) * s,
            Align2::LEFT_CENTER,
            title,
            19. * s,
            WHITE,
        );
    }
    Panel { ui, origin, s }.visual_audio(settings);
}

struct Panel<'a> {
    ui: &'a mut Ui,
    origin: Pos2,
    s: f32,
}
impl Panel<'_> {
    fn draw(&self, c: &mut Settings, offset: &mut i32) {
        self.visual_audio(c);
        let d = Settings::default();
        self.inputs(c, offset, &d);
    }

    fn visual_audio(&self, c: &mut Settings) {
        let d = Settings::default();
        self.slider(58., "Background dim", &mut c.dim, d.dim, false);
        self.slider(126., "Background blur", &mut c.blur, d.blur, false);
        self.toggle(194., "Storyboard / video", None, false);
        self.toggle(235., "Beatmap skins", None, false);
        self.toggle(
            277.,
            "Beatmap colours",
            Some(&mut c.beatmap_colours),
            d.beatmap_colours,
        );
        self.slider(
            318.,
            "Combo colour normalisation",
            &mut c.combo_normalisation,
            d.combo_normalisation,
            false,
        );
        self.toggle(
            453.,
            "Beatmap hitsounds",
            Some(&mut c.beatmap_hitsounds),
            d.beatmap_hitsounds,
        );
        self.slider(
            494.,
            "Hitsound volume",
            &mut c.hitsound_volume,
            d.hitsound_volume,
            false,
        );
    }

    fn inputs(&self, c: &mut Settings, offset: &mut i32, d: &Settings) {
        let mut local = (*offset + 300) as f32 / 600.;
        self.slider(562., "Audio offset (this beatmap)", &mut local, 0.5, true);
        *offset = (local * 600.).round() as i32 - 300;
        let mut disabled = !c.mouse_buttons;
        self.toggle(
            720.,
            "Disable clicks during\ngameplay",
            Some(&mut disabled),
            !d.mouse_buttons,
        );
        c.mouse_buttons = !disabled;
    }

    fn pos(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.s
    }

    fn reset(&self, label: &str, y: f32) -> bool {
        let center = self.pos(26., y);
        let rect = Rect::from_center_size(center, vec2(23., 26.) * self.s);
        let r = self
            .ui
            .interact(rect, self.ui.id().with(("reset", label)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Restore default");
        self.ui.painter().circle_filled(center, 9. * self.s, RAISED);
        controls::icon_scaled(
            self.ui.painter(),
            center,
            Icon::Undo,
            if r.hovered() {
                WHITE
            } else {
                Color32::from_rgb(183, 153, 252)
            },
            0.58 * self.s,
        );
        r.clicked()
    }

    fn toggle(&self, y: f32, label: &str, value: Option<&mut bool>, default: bool) {
        let rect = Rect::from_min_max(self.pos(39., y - 20.), self.pos(324., y + 20.));
        let p = self.ui.painter();
        let body = Rect::from_center_size(self.pos(286., y), vec2(49., 19.) * self.s);
        let mut ink = GOLD;
        let mut color = WHITE;
        let sense = if value.is_some() {
            Sense::click()
        } else {
            Sense::hover()
        };
        let r = self.ui.interact(rect, self.ui.id().with(label), sense);
        if let Some(v) = value {
            let r = r.on_hover_cursor(CursorIcon::PointingHand);
            if r.clicked() {
                *v = !*v;
            }
            if *v != default && self.reset(label, y) {
                *v = default;
            }
            if r.hovered() || r.has_focus() {
                ink = WHITE;
            }
            let fill = ritsu_framework::ui::motion::toggle(self.ui.ctx(), r.id, *v, 0.12);
            p.rect_filled(body, 10. * self.s, ink.gamma_multiply(fill));
        } else {
            ink = GOLD.gamma_multiply(0.55);
            color = Color32::from_white_alpha(180);
            r.on_hover_text("Unavailable in this build");
        }
        p.rect_stroke(
            body,
            10. * self.s,
            Stroke::new(3. * self.s, ink),
            StrokeKind::Inside,
        );
        shadow(
            p,
            self.pos(40., y),
            Align2::LEFT_CENTER,
            label,
            17. * self.s,
            color,
        );
    }

    fn slider(&self, y: f32, label: &str, value: &mut f32, default: f32, offset: bool) {
        let p = self.ui.painter();
        let rect = Rect::from_min_max(self.pos(40., y + 10.), self.pos(317., y + 42.));
        let r = self
            .ui
            .interact(rect, self.ui.id().with(label), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::ResizeHorizontal);
        let steps = if offset { 600. } else { 100. };
        let track = rect.shrink2(vec2(33. * self.s, 0.));
        if let Some(pos) = r.interact_pointer_pos() {
            let v = ((pos.x - track.left()) / track.width()).clamp(0., 1.);
            *value = (v * steps).round() / steps;
            r.request_focus();
        }
        if r.has_focus() {
            use crate::shortcuts::Command::*;
            let step =
                Increase.pressed(self.ui.ctx()) as i32 - Decrease.pressed(self.ui.ctx()) as i32;
            *value = (*value + step as f32 / steps).clamp(0., 1.);
        }
        if (*value - default).abs() > 0.0001 && self.reset(label, y) {
            *value = default;
        }
        let active = r.hovered() || r.dragged() || r.has_focus();
        let ink = if active { WHITE } else { GOLD };
        shadow(
            p,
            self.pos(40., y),
            Align2::LEFT_CENTER,
            label,
            17. * self.s,
            WHITE,
        );
        if active {
            let tip = if offset {
                format!("{:+} ms", (*value * 600.).round() as i32 - 300)
            } else {
                format!("{:.0}%", *value * 100.)
            };
            let bg = Rect::from_center_size(self.pos(310., y), vec2(78., 23.) * self.s);
            p.rect_filled(bg, 5. * self.s, RAISED);
            text(
                p,
                bg.center(),
                Align2::CENTER_CENTER,
                tip,
                14. * self.s,
                WHITE,
            );
        }
        let knob = track.left_center() + vec2(*value * track.width(), 0.);
        let rail = rect.shrink2(vec2(4. * self.s, 0.));
        p.line_segment(
            [rail.left_center(), rail.right_center()],
            Stroke::new(6. * self.s, BACKGROUND),
        );
        p.line_segment([rail.left_center(), knob], Stroke::new(6. * self.s, GOLD));
        p.rect_filled(
            Rect::from_center_size(knob, vec2(66., 19.) * self.s),
            10. * self.s,
            ink,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Modifiers, PointerButton, RawInput, pos2};

    #[test]
    fn loader_pauses_during_edits_resumes_after_idle_and_resets_values() {
        exercise_loader(false);
        exercise_loader(true);
    }

    fn exercise_loader(replay: bool) {
        let ctx = Context::default();
        let mut menu = Menu::default();
        let heading = LibraryHeading::default();
        let map = MapInfo {
            title: "Test".into(),
            artist: "Artist".into(),
            version: "Normal".into(),
            creator: "Mapper".into(),
            catalogue: Default::default(),
            source: String::new(),
            difficulty: None,
            favorite: false,
            duration_ms: 0.,
            count: 0,
            best: 0,
        };
        let mut settings = Settings::default();
        let mut offset = 0;
        let mut frame = |elapsed: f32, pos: Pos2, button: Option<bool>| {
            let mut events = vec![Event::PointerMoved(pos)];
            if let Some(pressed) = button {
                events.push(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
            let mut result = Response::default();
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1920., 1080.))),
                    time: Some(elapsed as f64),
                    focused: elapsed >= 1.3,
                    events,
                    ..Default::default()
                },
                |ctx| {
                    result = show(
                        ctx,
                        &map,
                        &mut settings,
                        &mut offset,
                        elapsed,
                        true,
                        &heading,
                        &mut menu,
                        replay,
                    );
                },
            );
            (result, settings.beatmap_colours, offset)
        };
        let colours = pos2(1814., 367.);
        let center = pos2(960., 540.);
        assert_eq!(frame(1.2, center, None).0.paused, !replay);
        assert!(!frame(1.3, center, None).0.paused);
        let hover = frame(1.4, colours, None).0;
        assert!(hover.paused && hover.visual_hover);
        frame(1.5, colours, Some(true));
        let (_, changed, _) = frame(1.6, colours, Some(false));
        assert_ne!(changed, Settings::default().beatmap_colours);
        let reset = pos2(1554., 367.);
        frame(1.7, reset, None);
        frame(1.8, reset, Some(true));
        assert_eq!(
            frame(1.9, reset, Some(false)).1,
            Settings::default().beatmap_colours
        );
        assert!(frame(3.2, reset, None).0.paused);
        assert!(!frame(3.5, reset, None).0.paused);

        let slider = pos2(1706., 678.);
        frame(3.6, slider, None);
        frame(3.7, slider, Some(true));
        let left = pos2(1200., 678.);
        let (drag, _, offset) = frame(3.8, left, None);
        assert!(drag.paused);
        assert_eq!(offset, -300);
        assert!(frame(5.5, left, None).0.paused);
        assert!(!frame(5.6, left, Some(false)).0.paused);
        let back = pos2(184., 1030.);
        frame(5.7, back, Some(true));
        assert!(frame(5.8, back, Some(false)).0.back);
    }
}
