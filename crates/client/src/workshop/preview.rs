use super::*;
use egui::{Align2, FontId};

// Editor chrome and playback controls never participate in the HUD draw order.
impl Panel {
    pub(super) fn preview(
        &mut self,
        ctx: &Context,
        p: &mut Project<'_>,
        intent: &mut Intent,
    ) -> Vec<Rect> {
        let mut regions = Vec::new();
        let accent = self.accent();
        let frame = egui::Frame::NONE
            .fill(if self.alternate {
                Color32::from_rgb(13, 20, 25)
            } else {
                BACKGROUND
            })
            .inner_margin(12);
        egui::CentralPanel::default().frame(frame).show(ctx, |ui| {
            ui.spacing_mut().item_spacing = vec2(4., 6.);
            ui.horizontal_wrapped(|ui| {
                if button(
                    ui,
                    if self.playing { "Pause" } else { "Play" },
                    self.playing,
                )
                .on_hover_text("Space")
                .clicked()
                {
                    self.playing = !self.playing;
                }
                if button(ui, "Snap", self.canvas.snap)
                    .on_hover_text(
                        "Align to edges, centres and other elements. Hold Alt to move freely.",
                    )
                    .clicked()
                {
                    self.canvas.snap = !self.canvas.snap;
                }
                if !self.art_mode
                    && button(ui, "Elements", self.picker)
                        .on_hover_text("Tab")
                        .clicked()
                {
                    self.picker = !self.picker;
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
            ui.add_space(6.);
            if self.picker && !self.art_mode {
                self.pick_layer(ui, p);
                return;
            }
            self.advance_time(ctx, p.until);
            let count = 1 + usize::from(self.pair);
            let height = (ui.available_height() / count as f32 - 44.).max(40.);
            let aspect = [
                16. / 9.,
                4. / 3.,
                21. / 9.,
                ctx.screen_rect().aspect_ratio(),
            ][self.aspect];
            for index in 0..count {
                ui.push_id(index, |ui| {
                    let (space, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
                    let w = space.width().min(space.height() * aspect);
                    let rect =
                        Rect::from_center_size(space.center().round(), vec2(w, w / aspect).floor());
                    let paint = ui.painter();
                    paint.rect_filled(space, 0, Color32::from_black_alpha(125));
                    paint.rect_stroke(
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
                        } else {
                            self.canvas.show(ui, rect, p.items, &mut p.sources.edits);
                            if self.canvas.dragging() {
                                self.playing = false;
                            }
                        }
                    }
                    regions.push(rect);
                    let (bar, response) = ui.allocate_exact_size(
                        vec2(ui.available_width(), 26.),
                        Sense::click_and_drag(),
                    );
                    let paint = ui.painter();
                    let track = Rect::from_min_max(
                        bar.left_center() + vec2(105., -2.),
                        bar.right_center() + vec2(-9., 2.),
                    );
                    if (response.clicked() || response.dragged())
                        && let Some(pos) = response.interact_pointer_pos()
                    {
                        self.time[index] = p.until
                            * ((pos.x - track.left()) / track.width().max(1.)).clamp(0., 1.) as f64;
                        self.playing = false;
                    }
                    let ms = self.time[index];
                    let color = if index == 0 { accent } else { CYAN };
                    paint.text(
                        bar.left_center(),
                        Align2::LEFT_CENTER,
                        if index == 0 { "A" } else { "B" },
                        FontId::proportional(16.),
                        color,
                    );
                    paint.text(
                        bar.left_center() + vec2(20., 0.),
                        Align2::LEFT_CENTER,
                        format!("{:02}:{:06.3}", (ms / 60000.) as u32, ms % 60000. / 1000.),
                        FontId::monospace(13.),
                        TEXT,
                    );
                    paint.rect_filled(track, 2, CONTROL);
                    let pos = track.left() + track.width() * (ms / p.until).clamp(0., 1.) as f32;
                    paint.rect_filled(
                        Rect::from_min_max(track.min, pos2(pos, track.bottom())),
                        2,
                        color,
                    );
                    paint.circle_filled(
                        pos2(pos, track.center().y),
                        if response.hovered() { 6. } else { 4.5 },
                        Color32::WHITE,
                    );
                });
            }
        });
        regions
    }

    fn pick_layer(&mut self, ui: &mut Ui, p: &Project<'_>) {
        section(ui, "Gameplay elements");
        let Some(viewport) = p.item_view else {
            self.picker = false;
            return;
        };
        let cols = (ui.available_width() / 148.).floor().max(1.) as usize;
        let width =
            (ui.available_width() - ui.spacing().item_spacing.x * (cols - 1) as f32) / cols as f32;
        egui::ScrollArea::vertical().show(ui, |ui| {
            for row in p.items.chunks(cols) {
                ui.horizontal(|ui| {
                    for item in row {
                        let (tile, response) =
                            ui.allocate_exact_size(vec2(width, 106.), Sense::click());
                        let paint = ui.painter();
                        let selected = self.canvas.is_selected(&item.id);
                        let color = if selected { self.accent() } else { TEXT };
                        paint.rect_filled(
                            tile,
                            4,
                            if response.hovered() { CONTROL } else { RAISED },
                        );
                        let screen = tile.shrink2(vec2(12., 20.)).translate(vec2(0., -9.));
                        paint.rect_filled(screen, 2, BACKGROUND);
                        let ratio = screen.size() / viewport.size();
                        let bounds = item.bounds();
                        let thumb = Rect::from_min_size(
                            screen.min + (bounds.min - viewport.min) * ratio,
                            (bounds.size() * ratio).max(vec2(4., 4.)),
                        );
                        let visible = thumb.intersect(screen);
                        if visible.is_positive() {
                            paint.rect_filled(
                                visible,
                                1,
                                if item.edit.visible {
                                    self.accent()
                                } else {
                                    SECONDARY
                                },
                            );
                        }
                        if selected {
                            paint.rect_stroke(
                                tile,
                                4,
                                Stroke::new(1.5_f32, color),
                                egui::StrokeKind::Inside,
                            );
                        }
                        let mut name = item.kind.id().trim_start_matches("hud.").to_owned();
                        name[..1].make_ascii_uppercase();
                        paint.text(
                            tile.center_bottom() - vec2(0., 8.),
                            Align2::CENTER_BOTTOM,
                            name,
                            FontId::proportional(15.),
                            color,
                        );
                        if response.on_hover_text(&item.id).clicked() {
                            self.canvas.select(&item.id, false);
                            self.picker = false;
                        }
                    }
                });
            }
            if p.items.is_empty() {
                ui.label("No elements in this layout.");
            }
        });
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
