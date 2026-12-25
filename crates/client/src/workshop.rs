//! Workshop controls stay outside the playfield. Previews never receive live input.
mod art;
mod gallery;
mod samples;
mod shell;
use crate::topbar::{self, Destination};
pub use samples::SoundEdits;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Category {
    #[default]
    Gameplay,
    Circles,
    Sliders,
    Spinners,
    Cursor,
    Sounds,
    Elements,
}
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
    pub components: crate::ComponentEdits,
    pub sounds: SoundEdits,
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
                components: Some(&sources.components),
                beatmap: map,
                beatmap_graphics: map.is_some(),
                retouches: sources.retouches.as_deref(),
                ..Default::default()
            },
        )?;
        sources.sounds.install(&mut game.skin)?;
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
    pub versions: std::collections::BTreeMap<String, (Sources, Option<String>)>,
    pub save_version: Option<String>,
    version_name: String,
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
    pub(crate) export_revision: Option<String>,
    pub art_mode: bool,
    pub canvas: Canvas,
    history: History,
    pub category: Category,
    pub library: bool,
    pub switch_skin: Option<PathBuf>,
    pub browse_skin: Option<PathBuf>,
    pub refresh_skins: bool,
    pub audition: Option<ritsu_framework::Audition>,
    pub settings_requested: bool,
    pub(crate) navigate: Option<Destination>,
    pending_switch: Option<PathBuf>,
    gallery: gallery::Gallery,
    hud_library: preview::HudLibrary,
    samples: samples::Library,
    configure: bool,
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
    pub skins: &'a [PathBuf],
    pub active_skin: Option<&'a Path>,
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
        use crate::shortcuts::Command as Cmd;
        let key = |key| ctx.input(|i| i.key_pressed(key));
        let was_full = self.full;
        if self.full {
            if key(Key::Escape) || Cmd::Full.once(ctx) || Cmd::Library.once(ctx) {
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
        let modal = self.confirm || self.show_report || self.configure;
        let popup = ctx.memory(|m| m.any_popup_open());
        let next = topbar::show(ctx, Destination::Workshop, !modal);
        let shortcuts =
            !topbar::is_open(ctx) && !was_full && !modal && !popup && !ctx.wants_keyboard_input();
        let plain = shortcuts && ctx.input(|i| i.modifiers.is_none());
        let trigger = |cmd: Cmd| shortcuts && cmd.once(ctx);
        let mut close = plain && key(Key::Escape);
        if close && self.canvas.cancel(&mut p.sources.edits) {
            close = false;
        }
        if close && (self.live_drag.is_some() || self.drag.is_some()) {
            self.changed();
            close = false;
        }
        if !modal && !popup && !was_full && crate::shortcuts::consume(ctx, Cmd::Library) {
            self.library = !self.library;
            ctx.memory_mut(|m| m.stop_text_input());
        }
        if trigger(Cmd::Preview) && !self.library {
            self.playing = !self.playing;
        }
        let mut regions = Vec::new();
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let shell = shell::Shell::new(ui);
                self.header(&mut shell.child(ui, "title", shell.title), &p);
                let actions = self.footer(&mut shell.child(ui, "footer", shell.footer), &p);
                self.categories(&mut shell.child(ui, "categories", shell.left), &p);
                self.art_mode = self.category == Category::Elements;
                if self.art_mode != old_mode {
                    self.changed();
                }
                if self.browse_skin.is_some() || self.refresh_skins {
                    self.gallery.invalidate();
                    self.samples.invalidate();
                }
                if actions.library {
                    self.library = !self.library;
                }
                if next == Destination::Settings {
                    self.settings_requested = true;
                } else if !matches!(next, Destination::None | Destination::Workshop) {
                    self.navigate = Some(next);
                    close = true;
                }
                if self.switch_skin.is_some() && p.dirty {
                    self.pending_switch = self.switch_skin.take();
                    self.confirm = true;
                }
                if close || actions.close {
                    if p.dirty {
                        self.confirm = true;
                    } else {
                        intent = Intent::Close;
                    }
                }
                if actions.full || (trigger(Cmd::Full)) {
                    self.full = true;
                }
                if actions.compare || (trigger(Cmd::Compare)) {
                    self.original = !self.original;
                    self.changed();
                }
                let mut restored = false;
                if !self.original && !self.confirm {
                    let undo = actions.undo || trigger(Cmd::Undo);
                    let redo = actions.redo || trigger(Cmd::Redo) || trigger(Cmd::RedoAlt);
                    if undo || redo {
                        restored = self.restore(&mut p, redo);
                    }
                    if (trigger(Cmd::Group) || trigger(Cmd::Ungroup))
                        && self.category == Category::Gameplay
                        && !self.canvas.dragging()
                        && !self.library
                    {
                        if trigger(Cmd::Ungroup) {
                            p.sources.edits.ungroup(&self.canvas.selected);
                        } else {
                            p.sources.edits.group(p.items, &self.canvas.selected);
                        }
                    }
                    if actions.reset || (trigger(Cmd::Reset)) {
                        if self.category == Category::Sounds {
                            p.sources.sounds = SoundEdits::default();
                        } else if self.category != Category::Gameplay
                            && (self.library || !self.art_mode)
                        {
                            self.gallery.reset(self.category, &mut p.sources.components);
                        } else if self.art_mode {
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
                    if actions.save || (trigger(Cmd::Save)) {
                        intent = Intent::Save;
                    }
                    if actions.export {
                        intent = Intent::Export;
                    }
                }
                let mut center = shell.child(ui, "centre", shell.center);
                let mut side = shell.right;
                if matches!(self.category, Category::Gameplay | Category::Sounds)
                    || (self.art_mode && !self.library)
                {
                    ui.painter().rect_filled(side, 6, SURFACE);
                    side = side.shrink(10. * crate::controls::scale(ui));
                }
                let mut right = shell.child(ui, "inspector", side);
                if self.library && self.category != Category::Gameplay {
                    if self.category == Category::Sounds {
                        self.sound_grid(&mut center, &mut p);
                    } else {
                        self.gallery(&mut center, &mut p);
                    }
                } else {
                    regions = self.preview(&mut center, &mut p, &mut intent);
                }
                match self.category {
                    Category::Gameplay => {
                        right.add_enabled_ui(!self.original, |ui| {
                            self.hud_inspector(ui, p.items, &mut p.sources.edits)
                        });
                    }
                    Category::Elements if !self.library => {
                        egui::ScrollArea::vertical().id_salt("inspect_scroll").show(
                            &mut right,
                            |ui| {
                                self.groups(ui, &mut p);
                                self.art_inspector(ui, &mut p, &mut intent, shortcuts);
                            },
                        );
                    }
                    Category::Sounds => self.sound_inspector(&mut right, &mut p),
                    _ => self.component_inspector(&mut right, &mut p),
                }
                if self.configure {
                    let response =
                        egui::Modal::new(egui::Id::new("source_settings")).show(ctx, |ui| {
                            ui.set_width(350_f32.min((ctx.screen_rect().width()-48.).max(180.)));
                            egui::ScrollArea::vertical().max_height((ctx.screen_rect().height()-110.).max(100.)).show(ui,|ui|{
                                self.sources(ui, &mut p);
                                ui.separator();
                                section(ui,"Saved versions");
                                ui.weak("Save edits for this skin and profile. Source files stay linked. Loading changes the draft only.");
                                ui.add(egui::TextEdit::singleline(&mut self.version_name).hint_text("Version name").char_limit(48));
                                let name=self.version_name.trim();
                                let available=!name.is_empty() && !self.versions.keys().any(|v|v.to_lowercase()==name.to_lowercase());
                                if ui.add_enabled(available && !self.original,egui::Button::new("Save version")).clicked(){
                                    self.save_version=Some(name.to_owned());
                                    self.configure=false;
                                }
                                for (name,(sources,recipe)) in &self.versions{
                                    if ui.button(format!("Load · {name}")).clicked(){
                                        let snapshot=Snapshot{sources:sources.clone(),recipe:recipe.clone()};
                                        if recipe.is_some() && p.editor.is_none(){
                                            self.message="This version requires the original scorebar artwork.".into();
                                        }else if let Err(e)=snapshot.apply(&mut p){
                                            self.message=e;
                                        }else{
                                            self.original=false;
                                            self.gallery.invalidate();
                                            self.samples.invalidate();
                                            self.canvas.clear();
                                            self.message=format!("Loaded {name} · Save to apply");
                                            intent=Intent::Refresh;
                                        }
                                        self.configure=false;
                                    }
                                }
                            });
                            if ui.button("Done").clicked() {
                                self.configure = false;
                            }
                        });
                    if response.should_close() {
                        self.configure = false;
                    }
                }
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
                    || before.sources.components != after.sources.components
                    || before.sources.sounds != after.sources.sounds
                    || old_map != self.map_preview
                    || old_original != self.original
                {
                    intent = Intent::Refresh;
                }
                if before != after {
                    ctx.request_repaint();
                }
            });
        if self.confirm {
            let response = egui::Modal::new(egui::Id::new("exit_workshop")).show(ctx, |ui| {
                ui.heading(if self.pending_switch.is_some() {
                    "Save changes before switching skins?"
                } else {
                    "Save changes before leaving?"
                });
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        self.confirm = false;
                    }
                    if ui.button("Discard").clicked() {
                        self.confirm = false;
                        self.switch_skin = self.pending_switch.take();
                        if self.switch_skin.is_none() {
                            intent = Intent::Close;
                        }
                    }
                    if ui.button("Save and continue").clicked() {
                        self.confirm = false;
                        self.switch_skin = self.pending_switch.take();
                        intent = if self.switch_skin.is_some() {
                            Intent::Save
                        } else {
                            Intent::SaveAndClose
                        };
                    }
                });
            });
            if response.should_close() {
                self.confirm = false;
            }
            if !self.confirm {
                self.pending_switch = None;
                if !matches!(intent, Intent::Close | Intent::SaveAndClose) {
                    self.navigate = None;
                }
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
            ritsu_framework::ui::controls::checkbox(
                ui,
                &mut p.sources.prefer_skin,
                "Prefer skin layout",
            );
            ui.add_space(12.);
            section(ui, "Skin");
            source_picker(ui, "Open C# edits", &mut p.sources.retouches);
            if p.local_map {
                ritsu_framework::ui::controls::checkbox(ui, &mut self.map_preview, "Map graphics");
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
