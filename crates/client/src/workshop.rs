//! Workshop controls stay outside the playfield. Previews never receive live input.
mod art;
mod chrome;
mod history;
mod preview;
use crate::hud_edit::{Canvas, Edits, Item};
use crate::{
    Gameplay, SkinOptions,
    fragments::Editor,
    layout::{HudLayout, PieceSkins},
    skin::Skin,
    theme::*,
};
use chrome::{button, section};
use egui::{Color32, Context, Key, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use history::{History, Snapshot};
use std::path::{Path, PathBuf};

#[derive(Default, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sources {
    pub edits: Edits,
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
        sources.edits.validate()?;
        layout.edits.clone_from(&sources.edits);
        game.piece_skins = PieceSkins::load(&mut layout);
        game.hud_layout = Some(layout);
        Ok(game)
    }

    pub fn set_hud_edits(&mut self, edits: &Edits) -> Result<(), String> {
        edits.validate()?;
        if let Some(layout) = &mut self.hud_layout {
            layout.edits.clone_from(edits);
        }
        Ok(())
    }

    pub fn preview_background(&mut self, path: Option<&Path>) {
        self.background
            .install(crate::PreparedBackground::load(path), None);
    }

    pub fn apply_bar(&mut self, editor: &Editor) -> Result<(), String> {
        self.skin
            .replace_scorebar(editor.preview(false), editor.density())
    }

    pub fn bind_progress(&mut self, editor: &Editor, group: Option<usize>) {
        if let Some(layout) = &mut self.hud_layout {
            let offset = group.and_then(|i| editor.part_offset(i));
            layout.progress_linked = offset.is_some();
            layout.progress_offset = offset.unwrap_or_default();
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
    pub art_mode: bool,
    pub canvas: Canvas,
    history: History,
    picker: bool,
    selected: usize,
    multi: Vec<usize>,
    detail: Option<(usize, egui::TextureHandle)>,
    confirm: bool,
    show_report: bool,
    search: String,
    texture: Option<egui::TextureHandle>,
    drag: Option<[i32; 2]>,
    live_drag: Option<(usize, usize, [i32; 2])>,
}

pub struct Project<'a> {
    pub items: &'a [Item],
    pub item_view: Option<Rect>,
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
        self.multi.clear();
        self.multi.push(index);
    }

    pub fn changed(&mut self) {
        self.texture = None;
        self.detail = None;
        self.live_drag = None;
        self.drag = None;
    }

    pub fn show(&mut self, ctx: &Context, mut p: Project<'_>) -> (Intent, Vec<Rect>) {
        let key = |key| ctx.input(|i| i.key_pressed(key));
        let was_full = self.full;
        if self.full {
            if key(Key::Escape) || key(Key::F4) || key(Key::Tab) {
                self.full = false;
            } else {
                self.advance_time(ctx, p.until);
                return (Intent::None, vec![ctx.screen_rect()]);
            }
        }
        let mut intent = Intent::None;
        let old_mode = self.art_mode;
        let old_original = self.original;
        let old_map = self.map_preview;
        let before = Snapshot::take(&p);
        let shortcuts =
            !was_full && !self.confirm && !self.show_report && !ctx.wants_keyboard_input();
        let ctrl = shortcuts && ctx.input(|i| i.modifiers.command);
        let mut close = shortcuts && key(Key::Escape);
        if close && self.canvas.cancel(&mut p.sources.edits) {
            close = false;
        }
        if close && self.picker {
            self.picker = false;
            close = false;
        }
        if close && (self.live_drag.is_some() || self.drag.is_some()) {
            self.changed();
            close = false;
        }
        if shortcuts && key(Key::Tab) && !self.art_mode {
            self.picker = !self.picker;
        }
        if shortcuts && key(Key::Space) && !self.picker {
            self.playing = !self.playing;
        }
        let width = ctx.screen_rect().width();
        let tight = width < 1060.;
        let surface = if self.alternate {
            Color32::from_rgb(25, 36, 43)
        } else {
            SURFACE
        };
        let frame = egui::Frame::NONE.fill(surface).inner_margin(10);
        egui::TopBottomPanel::top("skin_top")
            .frame(frame)
            .show(ctx, |ui| self.header(ui, &p));
        let actions = egui::TopBottomPanel::bottom("skin_footer")
            .frame(frame)
            .show(ctx, |ui| self.footer(ui, &p))
            .inner;
        close |= actions.close;
        if close {
            if p.dirty {
                self.confirm = true;
            } else {
                intent = Intent::Close;
            }
        }
        if actions.full || (shortcuts && key(Key::F4)) {
            self.full = true;
            self.picker = false;
        }
        if actions.compare || (shortcuts && key(Key::F3)) {
            self.original = !self.original;
            self.changed();
        }
        let mut restored = false;
        if !self.original && !self.confirm {
            let undo = actions.undo || (ctrl && key(Key::Z) && !ctx.input(|i| i.modifiers.shift));
            let redo = actions.redo
                || (ctrl && (key(Key::Y) || key(Key::Z) && ctx.input(|i| i.modifiers.shift)));
            if undo || redo {
                restored = self.restore(&mut p, redo);
            }
            if ctrl && key(Key::G) && !self.art_mode && !self.canvas.dragging() && !self.picker {
                if ctx.input(|i| i.modifiers.shift) {
                    p.sources.edits.ungroup(&self.canvas.selected);
                } else {
                    p.sources.edits.group(p.items, &self.canvas.selected);
                }
            }
            if actions.reset || (shortcuts && key(Key::F2)) {
                if self.art_mode {
                    if let Some(editor) = &mut p.editor {
                        editor.reset();
                    }
                    p.sources.progress_group = None;
                    self.select_group(0);
                    self.changed();
                } else {
                    p.sources.edits = Edits::default();
                    self.canvas.clear();
                }
            }
            if actions.save || (ctrl && key(Key::S)) {
                intent = Intent::Save;
            }
            if actions.export {
                intent = Intent::Export;
            }
        }
        let left = if tight {
            174.
        } else {
            (width * 0.16).clamp(186., 220.)
        };
        let right = if tight {
            238.
        } else {
            (width * 0.226).clamp(260., 320.)
        };
        if !tight {
            egui::SidePanel::left("skin_layers")
                .exact_width(left)
                .resizable(false)
                .frame(frame)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("left_scroll")
                        .show(ui, |ui| {
                            self.categories(ui, &p);
                            ui.add_space(16.);
                            if self.art_mode {
                                self.groups(ui, &mut p);
                            }
                            self.sources(ui, &mut p);
                        });
                });
        }
        egui::SidePanel::right("skin_inspector")
            .exact_width(right)
            .resizable(false)
            .frame(frame)
            .show(ctx, |ui| {
                if tight {
                    self.categories(ui, &p);
                    ui.add_space(8.);
                }
                if self.art_mode {
                    egui::ScrollArea::vertical()
                        .id_salt("inspect_scroll")
                        .show(ui, |ui| {
                            if tight {
                                self.groups(ui, &mut p);
                            }
                            self.art_inspector(ui, &mut p, &mut intent, shortcuts);
                            if tight {
                                self.sources(ui, &mut p);
                            }
                        });
                } else {
                    if tight {
                        ui.collapsing("Layout sources", |ui| self.sources(ui, &mut p));
                    }
                    ui.add_enabled_ui(!self.original, |ui| {
                        self.hud_inspector(ui, p.items, &mut p.sources.edits)
                    });
                }
            });
        if old_mode != self.art_mode {
            self.picker = false;
            self.changed();
        }
        let regions = self.preview(ctx, &mut p, &mut intent);
        let after = Snapshot::take(&p);
        if !restored {
            let held = self.canvas.dragging() || ctx.input(|i| i.pointer.primary_down());
            self.history.record(before.clone(), &after, held);
        }
        if before.sources.layout != after.sources.layout
            || before.sources.prefer_skin != after.sources.prefer_skin
        {
            self.canvas.clear();
        }
        if before.recipe != after.recipe
            || before.sources.layout != after.sources.layout
            || before.sources.retouches != after.sources.retouches
            || before.sources.progress_group != after.sources.progress_group
            || before.sources.prefer_skin != after.sources.prefer_skin
            || old_map != self.map_preview
            || old_original != self.original
        {
            intent = Intent::Refresh;
        }
        if before != after {
            ctx.request_repaint();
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

    fn sources(&mut self, ui: &mut Ui, p: &mut Project<'_>) {
        ui.add_space(12.);
        section(ui, "HUD layout");
        ui.add_enabled_ui(!self.original, |ui| {
            source_picker(ui, "Open layout", &mut p.sources.layout);
            ui.checkbox(&mut p.sources.prefer_skin, "Prefer skin layout");
            ui.add_space(12.);
            section(ui, "Skin");
            source_picker(ui, "Open C# edits", &mut p.sources.retouches);
            if p.local_map {
                ui.checkbox(&mut self.map_preview, "Map graphics");
            }
        });
    }
}
fn source_picker(ui: &mut Ui, label: &str, path: &mut Option<PathBuf>) {
    if button(ui, label, false).clicked()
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
