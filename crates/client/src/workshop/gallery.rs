//! Component library and enlarged view after WorkshopLibrary and WorkshopSkinTile
//! (Ritsu contributors, MIT). Only the draft changes when a tile is picked.
mod cache;
use super::{Category, Panel, Project};
use crate::{
    controls,
    skin::{Component, ComponentData, ComponentEdits},
    theme::*,
};
use cache::{Cache, Entry, Key, Picture};
use egui::{
    Align2, Color32, Image, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, vec2,
};
use std::path::Path;

pub(super) fn components(category: Category) -> &'static [Component] {
    use Component::*;
    match category {
        Category::Circles => &[HitCircle, Approach, Numbers],
        Category::Sliders => &[SliderBall, SliderFollow, SliderReverse],
        Category::Spinners => &[Spinner],
        Category::Cursor => &[Cursor, Trail],
        Category::Elements => &[Scorebar, ScoreNumbers, ComboNumbers],
        Category::Gameplay | Category::Sounds => &[],
    }
}

#[derive(Default)]
pub(super) struct Gallery {
    search: String,
    tabs: Vec<Component>,
    cache: Cache,
    pending: Option<Pick>,
    hover_start: Option<f64>,
}

struct Pick {
    key: Key,
    layer: Option<String>,
    fingerprint: u64,
}

impl Gallery {
    pub(super) fn reset(&mut self, category: Category, edits: &mut ComponentEdits) {
        self.pending = None;
        if let Some(component) = self.selected(category) {
            edits.reset(component);
        }
    }

    pub(super) fn invalidate(&mut self) {
        self.cache = Cache::default();
        self.pending = None;
    }

    fn selected(&self, category: Category) -> Option<Component> {
        let options = components(category);
        self.tabs
            .iter()
            .find(|c| options.contains(c))
            .or_else(|| options.first())
            .copied()
    }

    fn select(&mut self, category: Category, c: Component) {
        self.tabs
            .retain(|chosen| !components(category).contains(chosen));
        self.tabs.push(c);
        self.pending = None;
        self.hover_start = None;
    }

    fn current(&mut self, ui: &Ui, p: &Project<'_>, c: Component, original: bool) -> Option<Entry> {
        let edits = &p.sources.components;
        let draft = if original { None } else { edits.fingerprint(c) };
        self.cache.get(
            ui.ctx(),
            Key::new(p.active_skin, c, draft),
            edits,
            c.layers().is_empty(),
        )
    }

    fn apply_pick(&mut self, ui: &Ui, edits: &mut ComponentEdits, message: &mut String) {
        let Some(pick) = &self.pending else { return };
        let Some(entry) = self.cache.get(ui.ctx(), pick.key.clone(), edits, true) else {
            return;
        };
        let result = entry.and_then(|picture| {
            if picture.fingerprint != pick.fingerprint {
                return Err("The source changed. Check the new picture and pick again.".to_string());
            }
            let data = picture.data.ok_or("Component files unavailable")?;
            if let Some(layer) = &pick.layer {
                edits.apply(&data.select(std::slice::from_ref(layer))?)
            } else {
                edits.apply(&data)
            }
        });
        *message = result.err().unwrap_or_default();
        self.pending = None;
    }
}

fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn fingerprint(entry: &Option<Entry>) -> Option<u64> {
    entry.as_ref()?.as_ref().ok().map(|pic| pic.fingerprint)
}

impl Panel {
    /// Let the capture runner wait for visible tiles, even on a slow disk.
    pub fn loading_pictures(&self) -> bool {
        self.gallery.cache.loading()
    }
    pub(super) fn gallery(&mut self, ui: &mut Ui, p: &mut Project<'_>) {
        let s = controls::scale(ui);
        let area = ui.available_rect_before_wrap();
        ui.painter().rect_filled(area, 7., BACKGROUND);
        let mut ui = ui.new_child(UiBuilder::new().max_rect(area.shrink(12. * s)));
        ui.spacing_mut().item_spacing = vec2(10., 12.) * s;
        let gallery = &mut self.gallery;
        gallery.cache.poll(ui.ctx());
        let Some(mut c) = gallery.selected(self.category) else {
            return;
        };
        let compact = ui.available_width() < 495. * s;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6. * s;
            for &item in components(self.category) {
                if controls::tab(ui, item.label(), c == item).clicked() {
                    gallery.select(self.category, item);
                    c = item;
                }
            }
            if !compact {
                let width = ui.available_width().min(213. * s);
                ui.add_space((ui.available_width() - width - 2.).max(0.));
                controls::search(ui, &mut gallery.search, "Search skins", width);
            }
        });
        if compact {
            let width = ui.available_width();
            controls::search(&mut ui, &mut gallery.search, "Search skins", width);
        }
        let needle = gallery.search.trim().to_lowercase();
        let mut sources = Vec::new();
        for path in p.skins.iter().map(|x| x.as_path()) {
            let label = name(path);
            if Some(path) == p.active_skin
                || needle.is_empty()
                || label.to_lowercase().contains(&needle)
            {
                sources.push((path, label));
            }
        }
        if let Some(path) = p.active_skin
            && !p.skins.iter().any(|x| x == path)
        {
            sources.insert(0, (path, name(path)));
        }
        if sources.is_empty() {
            let hint = if p.skins.is_empty() {
                "Add a skin folder or .osk to browse components."
            } else {
                "No skins match your search."
            };
            text(
                ui.painter(),
                ui.available_rect_before_wrap().center(),
                Align2::CENTER_CENTER,
                hint,
                14. * s,
                SECONDARY,
            );
            return;
        }
        let base = fingerprint(&gallery.current(&ui, p, c, true));
        let current = fingerprint(&gallery.current(&ui, p, c, self.original));
        ui.spacing_mut().item_spacing.y = 10. * s;
        let stride = 115. * s;
        let cols = (((ui.available_width() + 10. * s) / stride).floor() as usize).max(1);
        ScrollArea::vertical()
            .id_salt(("component_grid", c.label()))
            .auto_shrink([false, false])
            .show_rows(
                &mut ui,
                124. * s,
                sources.len().div_ceil(cols),
                |ui, range| {
                    let pad =
                        ((ui.available_width() - stride * cols as f32 + 10. * s) * 0.5).max(0.);
                    for row in sources.chunks(cols).skip(range.start).take(range.len()) {
                        ui.horizontal(|ui| {
                            ui.add_space(pad);
                            for (path, label) in row {
                                let key = Key::new(Some(path), c, None);
                                let entry = gallery.cache.get(
                                    ui.ctx(),
                                    key.clone(),
                                    &p.sources.components,
                                    false,
                                );
                                let mark = fingerprint(&entry);
                                let active = mark.is_some() && mark == current;
                                let saved = mark.is_some() && mark == base && !active;
                                let (picture, response) = controls::tile(ui, label, active);
                                if saved {
                                    ui.painter().rect_stroke(
                                        response.rect,
                                        5.,
                                        Stroke::new(1.6 * s, BLUE),
                                        StrokeKind::Inside,
                                    );
                                }
                                match entry {
                                    None => egui::Spinner::new().paint_at(
                                        ui,
                                        Rect::from_center_size(
                                            picture.center(),
                                            Vec2::splat(18. * s),
                                        ),
                                    ),
                                    Some(Err(error)) => {
                                        controls::caption(
                                            ui,
                                            picture,
                                            "Missing",
                                            11. * s,
                                            SECONDARY,
                                        );
                                        response.on_hover_text(format!("{label}\n{error}"));
                                    }
                                    Some(Ok(pic)) => {
                                        Image::new(&pic.texture).paint_at(ui, picture);
                                        let hint = if self.original {
                                            "Comparing original"
                                        } else if active {
                                            "In use"
                                        } else if saved {
                                            "Original skin"
                                        } else {
                                            "Copy to draft"
                                        };
                                        if let Some(layer) =
                                            tile_action(response, &pic, label, hint, !self.original)
                                        {
                                            gallery.pending = Some(Pick {
                                                key,
                                                layer,
                                                fingerprint: pic.fingerprint,
                                            });
                                        }
                                    }
                                }
                            }
                        });
                    }
                },
            );
        if self.original {
            gallery.pending = None;
        } else {
            gallery.apply_pick(&ui, &mut p.sources.components, &mut self.message);
        }
    }
}

fn tile_action(
    response: egui::Response,
    pic: &Picture,
    label: &str,
    hint: &str,
    enabled: bool,
) -> Option<Option<String>> {
    let response = response.on_hover_text(format!("{label}\n{hint}"));
    if !enabled {
        return None;
    }
    let mut action = response.clicked().then_some(None);
    response.context_menu(|ui| {
        if ui.button("Copy component").clicked() {
            action = Some(None);
            ui.close_menu();
        }
        if pic.layers.len() > 1 {
            ui.separator();
            for layer in pic.layers.iter() {
                if ui.button(format!("Copy {layer} only")).clicked() {
                    action = Some(Some(layer.clone()));
                    ui.close_menu();
                }
            }
        }
    });
    action
}

impl Panel {
    pub(super) fn component_inspector(&mut self, ui: &mut Ui, p: &mut Project<'_>) {
        let Some(c) = self.gallery.selected(self.category) else {
            return;
        };
        let s = controls::scale(ui);
        self.gallery.cache.poll(ui.ctx());
        let current = self.gallery.current(ui, p, c, self.original);
        let area = ui.available_rect_before_wrap();
        let view = area.with_max_y(area.top() + (175. * s).min(area.height() * 0.4));
        ui.painter().rect_filled(view, 7., Color32::BLACK);
        match &current {
            Some(Ok(pic)) => {
                if self.category == Category::Sliders {
                    self.gallery.slider(ui, view, p, self.original);
                } else {
                    self.gallery.preview(ui, view, c, pic);
                }
                if c == Component::HitCircle {
                    let progress = self
                        .gallery
                        .hover_start
                        .map_or(0., |start| ((ui.input(|i| i.time) - start) % 1.) as f32);
                    let side = view.height() * (0.9 - 0.26 * progress);
                    if let Some(Ok(ring)) =
                        self.gallery
                            .current(ui, p, Component::Approach, self.original)
                    {
                        Image::new(&ring.texture)
                            .paint_at(ui, Rect::from_center_size(view.center(), Vec2::splat(side)));
                    }
                    if let Some(Ok(num)) =
                        self.gallery
                            .current(ui, p, Component::Numbers, self.original)
                    {
                        Image::new(&num.texture).paint_at(
                            ui,
                            Rect::from_center_size(
                                view.center(),
                                Vec2::splat(view.height() * 0.16),
                            ),
                        );
                    }
                }
            }
            Some(Err(error)) => {
                text(
                    ui.painter(),
                    view.center(),
                    Align2::CENTER_CENTER,
                    "No custom image",
                    13. * s,
                    SECONDARY,
                );
                ui.interact(view, ui.id().with("no_picture"), Sense::hover())
                    .on_hover_text(error);
            }
            None => egui::Spinner::new().paint_at(
                ui,
                Rect::from_center_size(view.center(), Vec2::splat(22. * s)),
            ),
        }
        let settings = area.with_min_y(view.bottom() + 10. * s);
        ui.painter().rect_filled(settings, 7., SURFACE);
        let mut ui = ui.new_child(UiBuilder::new().max_rect(settings.shrink(10. * s)));
        ui.spacing_mut().item_spacing = vec2(6., 6.) * s;
        let edits = &mut p.sources.components;
        let changed = edits.contains(c);
        let summary = if self.original {
            "Comparing original"
        } else if changed {
            "Draft"
        } else {
            "From the skin"
        };
        controls::heading(
            &mut ui,
            self.category.label(),
            summary,
            self.category.icon(),
            PINK,
        );
        ScrollArea::vertical()
            .id_salt(("component_settings", c.label()))
            .auto_shrink([false, false])
            .show(&mut ui, |ui| {
                ui.horizontal(|ui| {
                    if changed {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(10. * s), Sense::hover());
                        ui.painter().circle_filled(r.center(), 3.5 * s, PINK);
                    }
                    ui.label(egui::RichText::new(c.label()).size(13. * s));
                    if changed
                        && !self.original
                        && controls::button(ui, "Reset", false)
                            .on_hover_text(format!(
                                "Reset this component ({})",
                                crate::shortcuts::Command::Reset.active(ui.ctx()).label()
                            ))
                            .clicked()
                    {
                        self.gallery.reset(self.category, edits);
                    }
                });
                // Keep the drag active while its new thumbnail loads asynchronously.
                let draft = edits.draft(c);
                let cached = current.as_ref().and_then(|r| r.as_ref().ok()).and_then(|pic| pic.data.as_deref());
                let font = if self.original { cached } else { draft.as_ref().or(cached) };
                if let Some(data) = font
                    && let Some(mut overlap) = data.overlap()
                {
                    ui.add_enabled_ui(!self.original, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Digit overlap");
                            if ui.add(egui::DragValue::new(&mut overlap).speed(0.25).range(-128.0..=128.0).suffix(" px"))
                                .on_hover_text("Positive values bring digits closer. Check the spacing in gameplay preview.")
                                .changed()
                            {
                                self.gallery.pending=None;
                                self.message=edits.set_overlap(data,overlap).err().unwrap_or_default();
                            }
                        });
                    });
                }
                controls::section(ui, "Files");
                for &layer in c.layers() {
                    let changed = draft.as_ref().is_some_and(|d| d.has_layer(layer));
                    let name = layer.replace('-', " ");
                    let status = if changed && !self.original {
                        "Draft"
                    } else if current
                        .as_ref()
                        .and_then(|v| v.as_ref().ok())
                        .is_some_and(|pic| pic.layers.iter().any(|l| l == layer))
                    {
                        "From the skin"
                    } else {
                        "Default"
                    };
                    let (import, clear) =
                        controls::file_row(ui, &name, status, changed, !self.original);
                    if import
                        && let Some(file) = rfd::FileDialog::new()
                            .add_filter("PNG", &["png"])
                            .pick_file()
                    {
                        self.gallery.pending = None;
                        self.message = ComponentData::from_png(&file, c, layer)
                            .and_then(|data| edits.apply(&data))
                            .err()
                            .unwrap_or_default();
                    } else if clear {
                        self.gallery.pending = None;
                        edits.reset_layer(c, layer);
                    }
                }
                if let Some(Ok(pic)) = &current {
                    ui.collapsing(format!("Source files ({})", pic.files.len()), |ui| {
                        for file in pic.files.iter() {
                            ui.add(egui::Label::new(file.as_str()).truncate())
                                .on_hover_text(file);
                        }
                    });
                } else if let Some(Err(error)) = &current {
                    ui.colored_label(SECONDARY, error);
                }
            });
    }
}

impl Gallery {
    // Slider controls share one short track. Playfield playback remains in preview.rs.
    fn slider(&mut self, ui: &mut Ui, area: Rect, p: &Project<'_>, original: bool) {
        let s = area.height() / 175.;
        let r = 26. * s;
        let span = (area.width() * 0.5 - r - 39. * s).max(0.);
        let at = area.center();
        let delta = vec2(span, 0.);
        let left = at - delta;
        let right = at + delta;
        let hover = ui
            .interact(area, ui.id().with("slider-preview"), Sense::hover())
            .hovered();
        let motion = if hover {
            let now = ui.input(|i| i.time);
            let elapsed = (now - *self.hover_start.get_or_insert(now)) as f32;
            ui.ctx().request_repaint();
            (elapsed * 3.1).sin()
        } else {
            self.hover_start = None;
            0.
        };
        let paint = ui.painter().with_clip_rect(area);
        for (inset, shade) in [(0., 82), (2., 56), (3., 25), (6., 21), (12., 17), (16., 13)] {
            let h = r - s * inset;
            paint.rect_filled(
                Rect::from_min_max(left - Vec2::splat(h), right + Vec2::splat(h)),
                h,
                Color32::from_gray(shade),
            );
        }
        let ball = at + delta * motion;
        for (component, pos, side) in [
            (Component::SliderReverse, right, r * 0.9),
            (Component::SliderBall, ball, r * 1.72),
            (Component::SliderFollow, ball, r * 4.2),
        ] {
            if let Some(Ok(image)) = self.current(ui, p, component, original) {
                Image::new(&image.texture)
                    .paint_at(ui, Rect::from_center_size(pos, Vec2::splat(side)));
            }
        }
    }

    fn preview(&mut self, ui: &mut Ui, area: Rect, c: Component, pic: &Picture) {
        let hover = ui
            .interact(area, ui.id().with("component_preview"), Sense::hover())
            .hover_pos();
        let mut center = area.center();
        let mut side = area.height()
            * if c == Component::HitCircle {
                0.65
            } else {
                0.88
            };
        let mut angle = 0.;
        if let Some(pointer) = hover {
            let now = ui.input(|i| i.time);
            let elapsed = (now - *self.hover_start.get_or_insert(now)) as f32;
            match c {
                Component::HitCircle => {}
                Component::Cursor | Component::Trail => center = pointer,
                Component::Spinner => angle = elapsed * 3.5,
                Component::Approach => side *= 1.05 - 0.65 * (elapsed % 1.),
                _ => side *= 0.92 + 0.08 * (elapsed * 6.).cos(),
            }
            ui.ctx().request_repaint();
        } else {
            self.hover_start = None;
        }
        let clipped = ui.new_child(UiBuilder::new().max_rect(area));
        let mut clipped = clipped;
        clipped.set_clip_rect(area.intersect(ui.clip_rect()));
        Image::new(&pic.texture)
            .rotate(angle, Vec2::splat(0.5))
            .paint_at(&clipped, Rect::from_center_size(center, Vec2::splat(side)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tabs_remember_selection_per_category() {
        let mut gallery = Gallery::default();
        gallery.select(Category::Circles, Component::Numbers);
        gallery.select(Category::Cursor, Component::Trail);
        assert_eq!(
            gallery.selected(Category::Circles),
            Some(Component::Numbers)
        );
        assert_eq!(
            gallery.selected(Category::Sliders),
            Some(Component::SliderBall)
        );
        gallery.select(Category::Circles, Component::Approach);
        assert_eq!(gallery.selected(Category::Cursor), Some(Component::Trail));
        assert_eq!(
            gallery.selected(Category::Circles),
            Some(Component::Approach)
        );
    }
}
