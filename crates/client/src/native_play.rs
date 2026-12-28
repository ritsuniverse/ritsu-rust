//! Shared gameplay presentation for the scrolling rulesets.
use crate::theme::{BACKGROUND, CONTROL, PINK, SECONDARY, TEXT, text};
use egui::{Align2, Color32, Context, Rect, Ui, pos2, vec2};
use ritsu_contracts::{Settings, profiles::Ruleset};

pub struct Hud<'a> {
    pub title: &'a str,
    pub mode: String,
    pub score: u32,
    pub combo: u32,
    pub accuracy: f64,
    pub health: f64,
    pub time: f64,
    pub end: f64,
    pub counts: String,
    pub replay: bool,
    pub keys: &'a [u16],
    pub pressed: u32,
    /// Times each of them was pressed.
    pub presses: &'a [u32],
}

impl Hud<'_> {
    pub fn draw(&self, ui: &Ui, settings: &Settings) {
        let r = ui.max_rect();
        let s = (r.width() / 960.).min(r.height() / 600.);
        let p = ui.painter();
        if settings.low_health_red && self.health < 0.3 {
            let warning = Color32::from_rgba_unmultiplied(
                255,
                32,
                55,
                (125. * (1. - self.health / 0.3)) as u8,
            );
            p.rect_stroke(r, 0., (10. * s, warning), egui::StrokeKind::Inside);
        }
        let x = r.left() + 24. * s;
        let right = r.right() - 24. * s;
        if settings.show_hud {
            let mid = r.center().x;
            let info = p.with_clip_rect(r.with_max_x(mid - 85. * s));
            let y = r.top() + 28. * s;
            text(
                &info,
                pos2(x, y),
                Align2::LEFT_CENTER,
                self.title,
                21. * s,
                TEXT,
            );
            text(
                &info,
                pos2(x, y + 26. * s),
                Align2::LEFT_CENTER,
                &self.mode,
                16. * s,
                SECONDARY,
            );
            let tint = if self.health < 0.3 {
                Color32::LIGHT_RED
            } else {
                Color32::from_rgb(125, 233, 193)
            };
            text(
                p,
                pos2(mid, y + 10. * s),
                Align2::CENTER_CENTER,
                format!("{}×", self.combo),
                32. * s,
                tint,
            );
            text(
                p,
                pos2(right, y),
                Align2::RIGHT_CENTER,
                format!("{:08}", self.score),
                30. * s,
                TEXT,
            );
            text(
                p,
                pos2(right, y + 27. * s),
                Align2::RIGHT_CENTER,
                format!("{:.2}%", self.accuracy),
                19. * s,
                TEXT,
            );
            let hp = Rect::from_min_max(pos2(x, r.top() + 70. * s), pos2(right, r.top() + 76. * s));
            p.rect_filled(hp, 3. * s, CONTROL);
            p.rect_filled(
                hp.with_max_x(x + hp.width() * self.health.clamp(0., 1.) as f32),
                3. * s,
                tint,
            );
            let progress = (self.time / self.end.max(1.)).clamp(0., 1.) as f32;
            p.rect_filled(
                Rect::from_min_size(
                    r.left_bottom() - vec2(0., 4. * s),
                    vec2(r.width() * progress, 4. * s),
                ),
                0.,
                PINK,
            );
            text(
                p,
                pos2(r.center().x, r.top() + r.height() * 0.85),
                Align2::CENTER_CENTER,
                &self.counts,
                18. * s,
                TEXT,
            );
        }
        if self.replay {
            text(
                p,
                pos2(right, r.bottom() - 24. * s),
                Align2::RIGHT_CENTER,
                "REPLAY",
                15. * s,
                PINK,
            );
        }
        if (settings.show_keys || self.replay) && !self.keys.is_empty() {
            let step = (68. * s).min((r.width() - 180. * s) / self.keys.len() as f32);
            for (i, key) in self.keys.iter().enumerate() {
                let on = self.pressed & (1 << i) != 0;
                let centre = pos2(
                    r.center().x + (i as f32 + 0.5 - self.keys.len() as f32 * 0.5) * step,
                    r.bottom() - 35. * s,
                );
                let cap = Rect::from_center_size(centre, vec2(step - 4. * s, 32. * s));
                p.rect_filled(cap, 4. * s, if on { PINK } else { CONTROL });
                text(
                    &p.with_clip_rect(cap),
                    centre,
                    Align2::CENTER_CENTER,
                    key_text(*key, self.presses.get(i).copied()),
                    15. * s,
                    if on { BACKGROUND } else { TEXT },
                );
            }
        }
    }
}

/// Its name until it is pressed, then how many times it was.
pub fn key_text(key: u16, presses: Option<u32>) -> String {
    match presses {
        Some(count) if count > 0 => count.to_string(),
        _ => ritsu_framework::keyboard::label(key).to_string(),
    }
}

pub enum Edit {
    Stay,
    Apply,
    Cancel,
}

pub fn options(ctx: &Context, mode: Ruleset, draft: &mut Settings, error: &str) -> Edit {
    let mut result = Edit::Stay;
    let r = ctx.screen_rect();
    ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, "native-dim".into()))
        .rect_filled(r, 0., Color32::from_black_alpha(180));
    egui::Window::new(ritsu_lang::tr("other.gameplay"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, vec2(0., 0.))
        .resizable(false)
        .collapsible(false)
        .show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .max_height((r.height() - 120.).max(60.))
                .show(ui, |ui| {
                    ritsu_framework::ui::controls::checkbox(
                        ui,
                        &mut draft.show_hud,
                        ritsu_lang::tr("other.hud"),
                    );
                    ritsu_framework::ui::controls::checkbox(
                        ui,
                        &mut draft.show_keys,
                        ritsu_lang::tr("other.keys"),
                    );
                    ritsu_framework::ui::controls::checkbox(
                        ui,
                        &mut draft.low_health_red,
                        ritsu_lang::tr("other.red"),
                    );
                    ritsu_framework::ui::controls::checkbox(
                        ui,
                        &mut draft.hold_to_pause,
                        ritsu_lang::tr("other.hold"),
                    );
                    ritsu_framework::ui::controls::checkbox(
                        ui,
                        &mut draft.show_replay_settings,
                        ritsu_lang::tr("other.replay"),
                    );
                    ui.add(
                        egui::Slider::new(&mut draft.hitsound_volume, 0.0..=1.0)
                            .text(ritsu_lang::tr("set.hitsound.name")),
                    );
                    match mode {
                        Ruleset::Mania => {
                            ui.separator();
                            ritsu_framework::ui::controls::checkbox(
                                ui,
                                &mut draft.mania_scroll_up,
                                ritsu_lang::tr("other.scroll_up"),
                            );
                            ritsu_framework::ui::controls::checkbox(
                                ui,
                                &mut draft.mania_timing_colours,
                                ritsu_lang::tr("other.colours"),
                            );
                            ui.add(
                                egui::Slider::new(&mut draft.mania_scroll_speed, 1.0..=40.0)
                                    .text(ritsu_lang::tr("other.speed")),
                            );
                        }
                        Ruleset::Taiko => {
                            ui.separator();
                            ritsu_framework::ui::controls::checkbox(
                                ui,
                                &mut draft.taiko_hit_animations,
                                ritsu_lang::tr("other.animations"),
                            );
                            ui.add_enabled_ui(draft.taiko_hit_animations, |ui| {
                                ritsu_framework::ui::controls::checkbox(
                                    ui,
                                    &mut draft.taiko_rate_adjusted,
                                    ritsu_lang::tr("other.rate"),
                                );
                            });
                        }
                        _ => {}
                    }
                    if !error.is_empty() {
                        ui.colored_label(Color32::LIGHT_RED, error);
                    }
                });
            ui.horizontal(|ui| {
                if ui.button(ritsu_lang::tr("set.cancel")).clicked()
                    || ui.input(|i| i.key_pressed(egui::Key::Escape))
                {
                    result = Edit::Cancel;
                }
                if ui.button(ritsu_lang::tr("other.apply")).clicked() {
                    result = Edit::Apply;
                }
            });
        });
    result
}
