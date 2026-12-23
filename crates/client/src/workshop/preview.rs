use super::*;
use crate::controls::{button, scale};
use egui::{Align2, FontId};

mod library;
pub(super) use library::HudLibrary;

// Editor chrome and playback controls never participate in the HUD draw order.
impl Panel {
    pub(super) fn preview(
        &mut self,
        ui: &mut Ui,
        p: &mut Project<'_>,
        intent: &mut Intent,
    ) -> Vec<Rect> {
        if self.library && self.category == Category::Gameplay {
            self.pick_layer(ui, p.items, p.item_view);
            return Vec::new();
        }
        let s = scale(ui);
        let frame = ui.available_rect_before_wrap();
        ui.painter()
            .rect_filled(frame, 6, Color32::from_rgb(10, 10, 14));
        ui.spacing_mut().item_spacing = vec2(4., 4.) * s;
        ui.add_space(10. * s);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(8. * s);
            if button(
                ui,
                if self.playing { "Pause" } else { "Play" },
                self.playing,
            )
            .on_hover_text(crate::shortcuts::Command::Preview.active(ui.ctx()).label())
            .clicked()
            {
                self.playing = !self.playing;
            }
            if self.category == Category::Gameplay
                && !self.art_mode
                && button(ui, "Snap", self.canvas.snap)
                    .on_hover_text(
                        "Align to edges, centres and other elements. Hold Alt to move freely.",
                    )
                    .clicked()
            {
                self.canvas.snap = !self.canvas.snap;
            }
            if button(ui, "Two views", self.pair).clicked() {
                self.pair = !self.pair;
            }
            if self.pair && button(ui, "Sync", false).clicked() {
                self.time[1] = self.time[0];
            }
            if p.has_recording
                && button(ui, "Replay", self.recorded)
                    .on_hover_text("Use last local replay")
                    .clicked()
            {
                self.recorded = !self.recorded;
            }
            let ratios = ["16:9", "4:3", "21:9", "Fit"];
            if button(ui, ratios[self.aspect], false)
                .on_hover_text("Cycle between 16:9, 4:3, 21:9 and the window aspect ratio")
                .clicked()
            {
                self.aspect = (self.aspect + 1) % ratios.len();
            }
        });
        self.advance_time(ui.ctx(), p.until);
        let count = 1 + usize::from(self.pair);
        let aspect = [
            16. / 9.,
            4. / 3.,
            21. / 9.,
            ui.ctx().screen_rect().aspect_ratio(),
        ][self.aspect];
        let mut regions = Vec::with_capacity(count);
        let remaining = ui.available_rect_before_wrap();
        let stride = remaining.height() / count as f32;
        let height = (stride - 36. * s).max(1.);
        let w = remaining.width().min(height * aspect);
        for index in 0..count {
            ui.push_id(index, |ui| {
                let top = remaining.top() + index as f32 * stride;
                let center = pos2(remaining.center().x, top + height / 2.);
                let rect = Rect::from_center_size(center.round(), vec2(w, w / aspect).floor());
                ui.painter().rect_stroke(
                    rect.expand(1.),
                    0,
                    Stroke::new(1_f32, CONTROL),
                    egui::StrokeKind::Outside,
                );
                if index == 0
                    && !self.original
                    && !self.confirm
                    && !self.show_report
                    && p.item_view == Some(rect)
                {
                    if self.art_mode {
                        if p.can_drag
                            && let Some(e) = p.editor.as_deref_mut()
                        {
                            let health = p.items.iter().find(|i| i.id == "hud.health");
                            if health.is_none_or(|i| i.edit.visible && !i.edit.locked) {
                                self.interact_art(ui, index, rect, e, intent, health);
                            }
                        }
                    } else if self.category == Category::Gameplay {
                        self.canvas.show(ui, rect, p.items, &mut p.sources.edits);
                        if self.canvas.dragging() {
                            self.playing = false;
                        }
                    }
                }
                regions.push(rect);
                let bar = Rect::from_min_size(
                    pos2(remaining.left() + 12. * s, top + height),
                    vec2(remaining.width() - 24. * s, 28. * s),
                );
                let color = if index == 0 { self.accent() } else { CYAN };
                if scrub(ui, bar, index, &mut self.time[index], p.until, color) {
                    self.playing = false;
                }
            });
        }
        regions
    }
    pub(super) fn advance_time(&mut self, ctx: &Context, until: f64) {
        if self.playing {
            let dt = ctx.input(|i| i.stable_dt.min(0.1) as f64) * 1000.;
            for t in self.time.iter_mut().take(1 + usize::from(self.pair)) {
                *t = (*t + dt).rem_euclid(until);
            }
            ctx.request_repaint();
        }
    }
}

fn scrub(ui: &Ui, bar: Rect, index: usize, ms: &mut f64, until: f64, color: Color32) -> bool {
    let s = scale(ui);
    let response = ui
        .interact(bar, ui.id().with("seek"), Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let track = Rect::from_min_max(
        bar.left_center() + vec2(96., -1.5) * s,
        bar.right_center() + vec2(-6., 1.5) * s,
    );
    let seeking = response.clicked() || response.dragged();
    if seeking && let Some(pos) = response.interact_pointer_pos() {
        *ms = until * ((pos.x - track.left()) / track.width().max(1.)).clamp(0., 1.) as f64;
    }
    let paint = ui.painter();
    text(
        paint,
        bar.left_center(),
        Align2::LEFT_CENTER,
        if index == 0 { "A" } else { "B" },
        13. * s,
        color,
    );
    paint.text(
        bar.left_center() + vec2(17. * s, 0.),
        Align2::LEFT_CENTER,
        format!("{:02}:{:06.3}", (*ms / 60000.) as u32, *ms % 60000. / 1000.),
        FontId::monospace(12. * s),
        TEXT,
    );
    paint.rect_filled(track, 2, CONTROL);
    let pos = track.left() + track.width() * (*ms / until.max(1.)).clamp(0., 1.) as f32;
    paint.rect_filled(
        Rect::from_min_max(track.min, pos2(pos, track.bottom())),
        2,
        color,
    );
    paint.circle_filled(
        pos2(pos, track.center().y),
        if response.hovered() || seeking {
            6.
        } else {
            4.
        } * s,
        TEXT,
    );
    seeking
}
