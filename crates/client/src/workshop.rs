//! Workshop controls stay outside the playfield. Previews never receive live input.
use crate::{
    Gameplay, SkinOptions,
    fragments::Editor,
    layout::{HudLayout, PieceSkins},
    skin::Skin,
    theme::*,
};
use egui::{Color32, Context, Key, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use std::path::{Path, PathBuf};

#[derive(Default, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sources {
    pub layout: Option<PathBuf>,
    pub prefer_skin: bool,
    pub retouches: Option<PathBuf>,
    pub progress_group: Option<usize>,
}

impl Gameplay {
    pub fn from_sources(
        source: Option<&Path>,
        sources: &Sources,
        map: Option<&Path>,
    ) -> Result<Self, String> {
        let mut game = Self::default();
        game.skin = Skin::resolve(
            source,
            SkinOptions {
                beatmap: map,
                beatmap_graphics: map.is_some(),
                retouches: sources.retouches.as_deref(),
                ..Default::default()
            },
        )?;
        let mut layout = HudLayout::load(sources.layout.as_deref(), source, sources.prefer_skin);
        game.piece_skins = PieceSkins::load(&mut layout);
        game.hud_layout = Some(layout);
        Ok(game)
    }

    pub fn preview_background(&mut self, path: Option<&Path>) {
        self.background.load(path);
    }

    pub fn apply_bar(&mut self, editor: &Editor) -> Result<(), String> {
        self.skin
            .replace_scorebar(editor.preview(false), editor.density())
    }

    pub fn bind_progress(&mut self, editor: &Editor, group: Option<usize>) {
        if let Some(layout) = &mut self.hud_layout {
            layout.progress_offset = group
                .and_then(|i| editor.groups().get(i))
                .map_or([0, 0], |g| g.offset);
        }
    }

    pub fn default_bar_visible(&self) -> bool {
        self.skin.active
            && self
                .hud_layout
                .as_ref()
                .is_none_or(|l| l.inherits(crate::layout::HudZone::Shared))
            && self
                .skin
                .report()
                .assets
                .get("scorebar-bg")
                .is_some_and(|asset| {
                    matches!(
                        asset.provider,
                        crate::Provider::Legacy | crate::Provider::Draft
                    )
                })
    }

    pub fn diagnostic(&self) -> String {
        let layout = self
            .hud_layout
            .as_ref()
            .map(HudLayout::report)
            .unwrap_or_default();
        let report = serde_json::to_string_pretty(self.skin.report()).unwrap_or_default();
        format!("{layout}\n\n{report}")
    }
}

#[derive(Default, PartialEq)]
pub enum Intent {
    #[default]
    None,
    Refresh,
    Save,
    SaveAndClose,
    Close,
    Export,
    OutputFolder,
}

#[derive(Default)]
pub struct Panel {
    pub message: String,
    pub report: String,
    pub time: [f64; 2],
    pub pair: bool,
    pub original: bool,
    pub alternate: bool,
    pub map_preview: bool,
    pub aspect: usize,
    pub full: bool,
    pub playing: bool,
    pub recorded: bool,
    pub export_name: String,
    selected: usize,
    confirm: bool,
    show_report: bool,
    search: String,
    texture: Option<egui::TextureHandle>,
    drag: Option<[i32; 2]>,
    live_drag: Option<(usize, usize, [i32; 2])>,
}

pub struct Project<'a> {
    pub title: &'a str,
    pub skin: &'a str,
    pub until: f64,
    pub sources: &'a mut Sources,
    pub editor: Option<&'a mut Editor>,
    pub editor_error: &'a str,
    pub dirty: bool,
    pub has_recording: bool,
    pub local_map: bool,
    pub can_drag: bool,
}

impl Panel {
    fn accent(&self) -> Color32 {
        if self.alternate { CYAN } else { PINK }
    }

    pub fn select_group(&mut self, index: usize) {
        self.selected = index;
    }

    pub fn changed(&mut self) {
        self.texture = None;
        self.live_drag = None;
        self.drag = None;
    }

    pub fn show(&mut self, ctx: &Context, mut p: Project<'_>) -> (Intent, Vec<Rect>) {
        let mut intent = Intent::None;
        let key = |k| ctx.input(|i| i.key_pressed(k));
        let was_full = self.full;
        if self.full {
            if key(Key::Escape) || key(Key::F4) {
                self.full = false;
            } else {
                self.advance_time(ctx, p.until);
                return (intent, vec![ctx.screen_rect()]);
            }
        }
        let mut close = false;
        let mut compare = false;
        let mut reset = false;
        let before = p.sources.clone();
        let recorded = self.recorded;
        let map_preview = self.map_preview;
        let shortcuts =
            !was_full && !self.confirm && !self.show_report && !ctx.wants_keyboard_input();
        if shortcuts {
            close = key(Key::Escape);
            compare = key(Key::F3);
            reset = key(Key::F2);
            if key(Key::F4) {
                self.full = true;
            }
            if key(Key::Space) {
                self.playing = !self.playing;
            }
            if !self.original && ctx.input(|i| i.modifiers.command && i.key_pressed(Key::S)) {
                intent = Intent::Save;
            }
        }
        let accent = self.accent();
        let surface = if self.alternate {
            Color32::from_rgb(25, 36, 43)
        } else {
            SURFACE
        };
        let frame = egui::Frame::NONE.fill(surface).inner_margin(12);
        let narrow = ctx.screen_rect().width() < 1040.;
        let mut regions = vec![];
        egui::TopBottomPanel::top("skin_top")
            .frame(frame)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if self.alternate {
                            "RITSU   /   STUDIO"
                        } else {
                            "Skin Workshop"
                        })
                        .color(accent)
                        .strong()
                        .size(19.),
                    );
                    ui.separator();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(if self.alternate { "Studio" } else { "Classic" })
                            .on_hover_text("Try another workshop style")
                            .clicked()
                        {
                            self.alternate = !self.alternate;
                        }
                        if ui.button("Sources").clicked() {
                            self.show_report = true;
                        }
                        ui.add(egui::Label::new(RichText::new(p.title).size(15.)).truncate());
                    });
                });
            });
        egui::TopBottomPanel::bottom("skin_footer")
            .frame(frame)
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    close |= ui.button("Back").clicked();
                    if let Some(editor) = p.editor.as_deref_mut() {
                        let ctrl = shortcuts && ctx.input(|i| i.modifiers.command);
                        let undo = ui
                            .add_enabled(!self.original, egui::Button::new("Undo"))
                            .clicked()
                            || (ctrl && key(Key::Z));
                        let redo = ui
                            .add_enabled(!self.original, egui::Button::new("Redo"))
                            .clicked()
                            || (ctrl && key(Key::Y));
                        reset |= ui
                            .add_enabled(!self.original, egui::Button::new("Reset  F2"))
                            .clicked();
                        if !self.original
                            && ((reset && editor.reset())
                                || (undo && editor.undo())
                                || (redo && editor.redo()))
                        {
                            intent = Intent::Refresh;
                            self.changed();
                        }
                    }
                    compare |= ui.selectable_label(self.original, "Original  F3").clicked();
                    if ui.button("Full preview  F4").clicked() {
                        self.full = true;
                    }
                    if ui
                        .add_enabled(
                            !self.original,
                            egui::Button::new(
                                RichText::new(if p.dirty { "Save changes" } else { "Save" })
                                    .color(BACKGROUND)
                                    .strong(),
                            )
                            .fill(accent),
                        )
                        .clicked()
                    {
                        intent = Intent::Save;
                    }
                    if p.dirty {
                        ui.colored_label(accent, "Unsaved");
                    }
                });
                if !self.message.is_empty() {
                    ui.add(egui::Label::new(&self.message).truncate())
                        .on_hover_text(&self.message);
                }
            });
        if compare {
            self.original = !self.original;
            self.changed();
            intent = Intent::Refresh;
        }
        if close {
            if p.dirty {
                self.confirm = true;
            } else {
                intent = Intent::Close;
            }
        }
        if !narrow {
            egui::SidePanel::left("skin_layers")
                .exact_width(177.)
                .resizable(false)
                .frame(frame)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("left_scroll")
                        .show(ui, |ui| {
                            self.groups(ui, &p);
                            ui.add_space(16.);
                            self.sources(ui, &mut p);
                        });
                });
        }
        egui::SidePanel::right("skin_inspector")
            .exact_width(if narrow { 230. } else { 258. })
            .resizable(false)
            .frame(frame)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("inspect_scroll")
                    .show(ui, |ui| {
                        if narrow {
                            self.groups(ui, &p);
                        }
                        if let Some(editor) = p.editor.as_deref_mut() {
                            ui.add_enabled_ui(!self.original, |ui| {
                                self.inspect(ui, editor, &mut intent, shortcuts);
                                if p.can_drag || p.sources.progress_group.is_some() {
                                    let mut linked = p.sources.progress_group == Some(self.selected);
                                    let check = ui.checkbox(&mut linked, "Move progress with group");
                                    let help = "Follow this group in the default Legacy HUD in Ritsu.";
                                    if check.on_hover_text(help).changed() {
                                        p.sources.progress_group = linked.then_some(self.selected);
                                    }
                                }
                                ui.add_space(18.);
                                section(ui, "LEGACY COPY");
                                ui.text_edit_singleline(&mut self.export_name);
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button("Export .osk").clicked() {
                                        intent = Intent::Export;
                                    }
                                    if ui.button("Folder").clicked() {
                                        intent = Intent::OutputFolder;
                                    }
                                });
                                let hint = "The copy includes the artwork. Progress links and HUD layouts stay in Ritsu.";
                                ui.colored_label(SECONDARY, hint);
                            });
                        } else {
                            section(ui, "SCOREBAR");
                            ui.label(p.editor_error);
                        }
                        if narrow {
                            ui.add_space(12.);
                            self.sources(ui, &mut p);
                        }
                    });
            });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(if self.alternate {
                        Color32::from_rgb(13, 20, 25)
                    } else {
                        BACKGROUND
                    })
                    .inner_margin(14),
            )
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let label = if self.playing { "Pause" } else { "Play" };
                    ui.toggle_value(&mut self.playing, label);
                    ui.toggle_value(&mut self.pair, "Two views");
                    if self.pair && ui.button("Sync").clicked() {
                        self.time[1] = self.time[0];
                    }
                    if p.has_recording {
                        ui.checkbox(&mut self.recorded, "Local replay");
                    }
                    let formats = ["16:9", "4:3", "21:9"];
                    egui::ComboBox::from_id_salt("preview_ratio")
                        .width(66.)
                        .selected_text(formats[self.aspect])
                        .show_ui(ui, |ui| {
                            for (i, s) in formats.into_iter().enumerate() {
                                ui.selectable_value(&mut self.aspect, i, s);
                            }
                        });
                });
                self.advance_time(ctx, p.until);
                ui.add_space(4.);
                let count = 1 + usize::from(self.pair);
                let block_height = (ui.available_height() / count as f32 - 51.).max(40.);
                let aspect = [16. / 9., 4. / 3., 21. / 9.][self.aspect];
                for index in 0..count {
                    ui.push_id(index, |ui| {
                        ui.horizontal(|ui| {
                            ui.colored_label(accent, if index == 0 { "A" } else { "B" });
                            ui.monospace(format!(
                                "{:02}:{:06.3}",
                                (self.time[index] / 60000.) as u32,
                                self.time[index] % 60000. / 1000.
                            ));
                            ui.spacing_mut().slider_width = (ui.available_width() - 8.).max(40.);
                            if ui
                                .add(
                                    egui::Slider::new(&mut self.time[index], 0.0..=p.until)
                                        .show_value(false)
                                        .smart_aim(false),
                                )
                                .changed()
                            {
                                self.playing = false;
                            }
                        });
                        let (space, _) = ui.allocate_exact_size(
                            vec2(ui.available_width(), block_height),
                            Sense::hover(),
                        );
                        let w = space.width().min(space.height() * aspect);
                        let r = Rect::from_center_size(
                            space.center().round(),
                            vec2(w, w / aspect).floor(),
                        );
                        ui.painter().rect_stroke(
                            r.expand(1.),
                            0,
                            Stroke::new(1_f32, CONTROL),
                            egui::StrokeKind::Outside,
                        );
                        if p.can_drag
                            && !self.original
                            && !self.confirm
                            && !self.show_report
                            && let Some(editor) = p.editor.as_deref_mut()
                        {
                            self.interact_art(ui, index, r, editor, &mut intent);
                        }
                        regions.push(r);
                    });
                }
            });
        if *p.sources != before || recorded != self.recorded || map_preview != self.map_preview {
            intent = Intent::Refresh;
        }
        if self.confirm {
            let response = egui::Modal::new(egui::Id::new("exit_workshop")).show(ctx, |ui| {
                ui.heading("Save changes before leaving?");
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        self.confirm = false;
                    }
                    if ui.button("Discard").clicked() {
                        intent = Intent::Close;
                    }
                    if ui.button("Save and leave").clicked() {
                        intent = Intent::SaveAndClose;
                    }
                });
            });
            if response.should_close() || intent == Intent::SaveAndClose {
                self.confirm = false;
            }
        }
        if self.show_report {
            let response = egui::Modal::new(egui::Id::new("inspect_sources")).show(ctx, |ui| {
                ui.set_width((ctx.screen_rect().width() * 0.72).min(940.));
                ui.horizontal(|ui| {
                    ui.heading("Resolved HUD and skin files");
                    if ui.button("Close").clicked() {
                        self.show_report = false;
                    }
                });
                ui.text_edit_singleline(&mut self.search);
                let needle = self.search.trim().to_lowercase();
                let lines: Vec<_> = self
                    .report
                    .lines()
                    .filter(|l| needle.is_empty() || l.to_lowercase().contains(&needle))
                    .collect();
                egui::ScrollArea::both()
                    .max_height(ctx.screen_rect().height() * 0.6)
                    .show_rows(
                        ui,
                        ui.text_style_height(&egui::TextStyle::Monospace),
                        lines.len(),
                        |ui, rows| {
                            for line in &lines[rows] {
                                ui.monospace(*line);
                            }
                        },
                    );
            });
            if response.should_close() {
                self.show_report = false;
            }
        }
        (intent, regions)
    }

    fn groups(&mut self, ui: &mut Ui, p: &Project<'_>) {
        section(ui, "GAMEPLAY");
        let display = p
            .skin
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .replace('《', "«")
            .replace('》', "»");
        ui.add(
            egui::Label::new(
                RichText::new(display.trim_start_matches(['-', ' ']))
                    .strong()
                    .color(self.accent()),
            )
            .wrap(),
        )
        .on_hover_text(p.skin);
        ui.colored_label(
            SECONDARY,
            if self.recorded {
                "Local replay"
            } else {
                "Generated inputs"
            },
        );
        if let Some(editor) = p.editor.as_ref() {
            ui.add_space(12.);
            section(ui, "SCOREBAR GROUPS");
            if p.can_drag && !self.original {
                ui.colored_label(SECONDARY, "Drag on the preview or use the arrow keys.");
            }
            for (i, g) in editor.groups().iter().enumerate() {
                let name = format!("Group {}   ·   {} px", i + 1, g.bounds[2]);
                let label = RichText::new(name).color(if g.offset == [0, 0] {
                    TEXT
                } else {
                    self.accent()
                });
                ui.selectable_value(&mut self.selected, i, label);
            }
        }
    }

    fn sources(&mut self, ui: &mut Ui, p: &mut Project<'_>) {
        section(ui, "HUD LAYOUT");
        ui.add_enabled_ui(!self.original, |ui| {
            source_picker(ui, "Open layout", &mut p.sources.layout);
            ui.checkbox(&mut p.sources.prefer_skin, "Prefer skin layout");
            ui.add_space(12.);
            section(ui, "SKIN");
            source_picker(ui, "Open C# edits", &mut p.sources.retouches);
            if p.local_map {
                ui.checkbox(&mut self.map_preview, "Preview map graphics");
            }
        });
    }

    // The canvas and the default HUD have the same logical coordinates.
    // Pick through transparent pixels. Commit once on release so undo restores
    // the whole gesture, even if the pointer leaves the viewport.
    fn interact_art(
        &mut self,
        ui: &mut Ui,
        index: usize,
        rect: Rect,
        editor: &mut Editor,
        intent: &mut Intent,
    ) {
        let scale = crate::gameplay::legacy_scale(rect);
        if scale <= 0. {
            return;
        }
        let hit = ui.interact(rect, ui.id().with("bar-drag"), Sense::click_and_drag());
        let pick = |p: egui::Pos2| {
            if !rect.contains(p) {
                return None;
            }
            let point = (p - rect.min) * (editor.density() as f32 / scale);
            editor.group_at([point.x as u32, point.y as u32])
        };
        if let Some(pos) = hit.hover_pos()
            && pick(pos).is_some()
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if (hit.drag_started() || hit.clicked())
            && let Some(i) = ui
                .input(|s| s.pointer.press_origin())
                .or_else(|| hit.interact_pointer_pos())
                .and_then(pick)
        {
            self.selected = i;
            if hit.drag_started() {
                self.playing = false;
                self.live_drag = Some((index, i, editor.groups()[i].offset));
            }
        }
        let Some((view, group, mut offset)) = self.live_drag else {
            return;
        };
        if index != view {
            return;
        }
        let g = &editor.groups()[group];
        if hit.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            if let Some(delta) = ui.input(|s| {
                s.pointer
                    .interact_pos()
                    .zip(s.pointer.press_origin())
                    .map(|(p, a)| (p - a) / scale)
            }) {
                let [l, t, r, b] = editor.limits(group);
                offset = [
                    (g.offset[0] + delta.x.round() as i32).clamp(l, r),
                    (g.offset[1] + delta.y.round() as i32).clamp(t, b),
                ];
                self.live_drag = Some((view, group, offset));
            }
            let [x, y, w, h] = g.bounds;
            let at = rect.min + vec2((x + offset[0]) as f32, (y + offset[1]) as f32) * scale;
            let dest = Rect::from_min_size(at, vec2(w as f32, h as f32) * scale);
            let overlay = ui
                .ctx()
                .layer_painter(egui::LayerId::new(egui::Order::Middle, hit.id))
                .with_clip_rect(rect);
            overlay.rect_stroke(
                dest,
                1,
                Stroke::new(1.5_f32, self.accent()),
                egui::StrokeKind::Outside,
            );
            if let Some(tex) = &self.texture {
                overlay.image(
                    tex.id(),
                    dest,
                    group_uv(g, tex, editor.density(), false),
                    Color32::from_white_alpha(192),
                );
            }
        } else {
            self.live_drag = None;
            if hit.drag_stopped() && offset != g.offset {
                match editor.set_offset(group, offset) {
                    Ok(()) => {
                        self.changed();
                        *intent = Intent::Refresh;
                        self.message.clear();
                    }
                    Err(e) => self.message = e,
                }
            }
        }
    }

    fn advance_time(&mut self, ctx: &Context, until: f64) {
        if self.playing {
            let dt = ctx.input(|i| i.stable_dt.min(0.1) as f64) * 1000.;
            for t in self.time.iter_mut().take(1 + usize::from(self.pair)) {
                *t = (*t + dt).rem_euclid(until);
            }
            ctx.request_repaint();
        }
    }

    fn inspect(&mut self, ui: &mut Ui, editor: &mut Editor, intent: &mut Intent, shortcuts: bool) {
        section(ui, "SCOREBAR BACKGROUND");
        let accent = self.accent();
        let texture = self.texture.get_or_insert_with(|| {
            let rgba = editor.preview(self.original);
            crate::load_texture(
                ui.ctx(),
                "scorebar-editor",
                egui::ColorImage::from_rgba_unmultiplied(
                    [rgba.width() as usize, rgba.height() as usize],
                    rgba.as_raw(),
                ),
                egui::TextureOptions::LINEAR,
            )
        });
        let (canvas, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), 54.), Sense::click_and_drag());
        ui.painter()
            .rect_filled(canvas, 4, Color32::from_rgb(15, 14, 21));
        let size = texture.size_vec2();
        let k = ((canvas.width() - 8.) / size.x).min((canvas.height() - 8.) / size.y);
        let art = Rect::from_center_size(canvas.center(), size * k);
        let ratio = k * editor.density() as f32;
        let paint = ui.painter().with_clip_rect(canvas);
        paint.image(
            texture.id(),
            art,
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
            Color32::WHITE,
        );
        if (response.drag_started() || response.clicked())
            && let Some(p) = ui
                .input(|i| i.pointer.press_origin())
                .or_else(|| response.interact_pointer_pos())
        {
            let at = (p - art.min) / k;
            if at.x >= 0.
                && at.y >= 0.
                && let Some(i) = editor.group_at([at.x as u32, at.y as u32])
            {
                self.selected = i;
            }
        }
        let Some(g) = editor.groups().get(self.selected) else {
            return;
        };
        let [x, y, w, h] = g.bounds;
        let mut offset = if self.original { [0, 0] } else { g.offset };
        let [l, t, r, b] = editor.limits(self.selected);
        if response.drag_started() {
            self.drag = Some(g.offset);
        }
        if let Some(start) = self.drag {
            let d = ui
                .input(|i| {
                    i.pointer
                        .interact_pos()
                        .zip(i.pointer.press_origin())
                        .map(|(p, a)| p - a)
                })
                .unwrap_or_default()
                / ratio;
            if response.dragged() {
                self.drag = Some(start);
                offset = [
                    (start[0] + d.x.round() as i32).clamp(l, r),
                    (start[1] + d.y.round() as i32).clamp(t, b),
                ];
                ui.data_mut(|a| a.insert_temp(response.id, offset));
            }
            if response.drag_stopped() {
                offset = ui
                    .data_mut(|a| a.remove_temp::<[i32; 2]>(response.id))
                    .unwrap_or(offset);
                self.drag = None;
            }
        }
        let pos = art.min + vec2((x + offset[0]) as f32, (y + offset[1]) as f32) * ratio;
        let bounds = Rect::from_min_size(pos, vec2(w as f32, h as f32) * ratio);
        paint.rect_stroke(
            bounds.expand(2.),
            1,
            Stroke::new(1.5_f32, accent),
            egui::StrokeKind::Outside,
        );
        let (detail, _) = ui.allocate_exact_size(vec2(ui.available_width(), 108.), Sense::hover());
        let target = vec2(w as f32, h as f32);
        let factor = ((detail.width() - 16.) / target.x).min((detail.height() - 16.) / target.y);
        ui.painter()
            .rect_filled(detail, 4, Color32::from_rgb(15, 14, 21));
        ui.painter().image(
            texture.id(),
            Rect::from_center_size(detail.center(), target * factor),
            group_uv(g, texture, editor.density(), self.original),
            Color32::WHITE,
        );
        ui.label(
            RichText::new(format!(
                "Group {}   ·   {} parts",
                self.selected + 1,
                g.parts
            ))
            .strong(),
        );
        ui.colored_label(SECONDARY, format!("{w} × {h}   /   @{}x", editor.density()));
        ui.horizontal(|ui| {
            ui.label("X");
            ui.add(egui::DragValue::new(&mut offset[0]).range(l..=r).speed(1));
            ui.label("Y");
            ui.add(egui::DragValue::new(&mut offset[1]).range(t..=b).speed(1));
        });
        if shortcuts && !self.original {
            ui.input(|i| {
                let step = if i.modifiers.shift { 10 } else { 1 };
                offset[0] = (offset[0]
                    + step
                        * (i.key_pressed(Key::ArrowRight) as i32
                            - i.key_pressed(Key::ArrowLeft) as i32))
                    .clamp(l, r);
                offset[1] = (offset[1]
                    + step
                        * (i.key_pressed(Key::ArrowDown) as i32
                            - i.key_pressed(Key::ArrowUp) as i32))
                    .clamp(t, b);
            });
        }
        if !self.original && self.drag.is_none() && offset != g.offset {
            match editor.set_offset(self.selected, offset) {
                Ok(()) => {
                    self.changed();
                    *intent = Intent::Refresh;
                    self.message.clear();
                }
                Err(e) => self.message = e,
            }
        }
    }
}

fn group_uv(
    g: &crate::fragments::Group,
    tex: &egui::TextureHandle,
    density: u32,
    original: bool,
) -> Rect {
    let [x, y, w, h] = g.bounds;
    let [dx, dy] = if original { [0, 0] } else { g.offset };
    let unit = egui::Vec2::splat(density as f32) / tex.size_vec2();
    Rect::from_min_size(
        (vec2((x + dx) as f32, (y + dy) as f32) * unit).to_pos2(),
        vec2(w as f32, h as f32) * unit,
    )
}

fn section(ui: &mut Ui, s: &str) {
    ui.label(RichText::new(s).strong().size(12.).color(SECONDARY));
}

fn source_picker(ui: &mut Ui, label: &str, path: &mut Option<PathBuf>) {
    if ui.button(label).clicked()
        && let Some(p) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .pick_file()
    {
        *path = Some(p);
    }
    if let Some(file) = path {
        ui.add(egui::Label::new(file.file_name().unwrap_or_default().to_string_lossy()).truncate())
            .on_hover_text(file.display().to_string());
        if ui.small_button("Remove").clicked() {
            *path = None;
        }
    }
}
