//! The same element in every skin. A click takes the one of a skin: only the
//! changes of the player are written.
mod cache;
use super::{samples, *};
use crate::skin::{Component, ComponentData, ComponentEdits};
use cache::{Cache, Entry, Key as Source, Picture};
use egui::{Image, UiBuilder, Vec2};
use ritsu_framework::ui::{
    kit::{Entry as Line, Field, Scroll},
    press_with,
};
use ritsu_lang::fill;

pub(super) fn components(category: Category) -> &'static [Component] {
    use Component::*;
    match category {
        Category::Circles => &[HitCircle, Approach, Numbers],
        Category::Sliders => &[SliderBall, SliderFollow, SliderReverse],
        Category::Spinners => &[Spinner],
        Category::Cursor => &[Cursor, Trail],
        Category::Elements => &[
            Judgements,
            FollowPoints,
            Scorebar,
            ScoreNumbers,
            ComboNumbers,
        ],
        Category::Sounds | Category::Gameplay => &[],
    }
}
fn name(component: Component) -> &'static str {
    tr(match component {
        Component::HitCircle => "skin.part.circle",
        Component::Approach => "skin.part.approach",
        Component::Numbers => "skin.part.numbers",
        Component::SliderBall => "skin.part.ball",
        Component::SliderFollow => "skin.part.follow",
        Component::SliderReverse => "skin.part.reverse",
        Component::Spinner => "skin.part.spinner",
        Component::Cursor => "skin.part.cursor",
        Component::Trail => "skin.part.trail",
        Component::Scorebar => "skin.part.scorebar",
        Component::ScoreNumbers => "skin.part.score",
        Component::ComboNumbers => "skin.part.combo",
        Component::Judgements => "skin.part.judgements",
        Component::FollowPoints => "skin.part.points",
    })
}

#[derive(Default)]
pub(super) struct Gallery {
    search: String,
    tabs: Vec<Component>,
    cache: Cache,
    pending: Vec<Pick>,
    /// The one under the pointer, shown alone on the right.
    tried: Option<Source>,
    /// The one a right click was made on.
    menu: Option<PathBuf>,
}

struct Pick {
    source: Source,
    component: Component,
    layer: Option<String>,
}

impl Gallery {
    /// Something of it is still being read.
    pub(super) fn loading(&self) -> bool {
        self.cache.loading() || !self.pending.is_empty()
    }
    pub(super) fn selected(&self, category: Category) -> Option<Component> {
        let options = components(category);
        let known = self.tabs.iter().find(|c| options.contains(c));
        known.or_else(|| options.first()).copied()
    }
    fn select(&mut self, category: Category, component: Component) {
        self.tabs.retain(|tab| !components(category).contains(tab));
        self.tabs.push(component);
    }
    fn current(
        &mut self,
        ui: &Ui,
        skin: Option<&Path>,
        component: Component,
        edits: &ComponentEdits,
        original: bool,
    ) -> Option<Entry> {
        let draft = edits.fingerprint(component).filter(|_| !original);
        let source = Source::new(skin, component, draft);
        self.cache
            .get(ui.ctx(), source, edits, component.layers().is_empty())
    }
    /// The digits that are used, once they were read.
    pub(super) fn font(
        &mut self,
        ui: &Ui,
        skin: Option<&Path>,
        component: Component,
        edits: &ComponentEdits,
    ) -> Option<ComponentData> {
        skin?;
        self.cache.poll(ui.ctx());
        if let Some(draft) = edits.draft(component) {
            return Some(draft);
        }
        let entry = self.current(ui, skin, component, edits, true)?.ok()?;
        Some(ComponentData::clone(entry.data.as_deref()?))
    }
    pub(super) fn tried(&mut self, ui: &Ui, p: &Project<'_>) -> Option<egui::TextureHandle> {
        let source = self.tried.take()?;
        let entry = self
            .cache
            .get(ui.ctx(), source, &p.sources.components, false)?;
        Some(entry.ok()?.texture)
    }
    /// Copies what was chosen, once its files were read.
    fn apply(&mut self, ui: &Ui, edits: &mut ComponentEdits, message: &mut String) {
        let mut waits = vec![];
        for pick in std::mem::take(&mut self.pending) {
            let Some(entry) = self.cache.get(ui.ctx(), pick.source.clone(), edits, true) else {
                waits.push(pick);
                continue;
            };
            let result = entry.and_then(|picture| {
                let data = picture.data.ok_or("Component files unavailable")?;
                match &pick.layer {
                    Some(layer) => edits.apply(&data.select(std::slice::from_ref(layer))?),
                    None => {
                        edits.reset(pick.component);
                        edits.apply(&data)
                    }
                }
            });
            if let Err(why) = result {
                *message = why;
            }
        }
        self.pending = waits;
    }
}

fn mark(entry: &Option<Entry>) -> Option<u64> {
    entry
        .as_ref()?
        .as_ref()
        .ok()
        .map(|picture| picture.fingerprint)
}

impl Panel {
    /// Lets the captures wait for the pictures, even on a slow disk.
    pub fn loading_pictures(&self) -> bool {
        self.gallery.loading()
    }

    pub(super) fn choices(&mut self, ui: &mut Ui, p: &mut Project<'_>, area: Rect, u: f32) {
        ui.painter().rect_filled(area, 0., bench::DARK);
        let sounds = self.category == Category::Sounds;
        let head = Rect::from_min_size(
            area.min + vec2(2., 1.2) * u,
            vec2(area.width() - 4. * u, 4.8 * u),
        );
        let search = head.with_min_x((head.right() - 24. * u).max(head.center().x));
        let field = search.shrink2(vec2(0., 0.2 * u));
        let hint = tr("skin.search");
        Field::new(hint).show(
            ui,
            Id::new("skin-search"),
            field,
            u,
            &mut self.gallery.search,
        );
        let tabs = head.with_max_x(search.left() - 1.4 * u);
        if sounds {
            let names = [tr("skin.part.sounds")];
            bench::tabs(ui, "skin-tab", tabs, u, &names, 0);
        } else if let Some(now) = self.gallery.selected(self.category) {
            let all = components(self.category);
            let names: Vec<_> = all.iter().map(|c| name(*c)).collect();
            let on = all.iter().position(|c| *c == now).unwrap_or(0);
            if let Some(i) = bench::tabs(ui, "skin-tab", tabs, u, &names, on) {
                self.gallery.select(self.category, all[i]);
            }
        }
        let rest = area.with_min_y(head.bottom() + 1. * u);
        if !p.classic() && !sounds {
            let text = fill("skin.no_library", &[("name", &p.skin)]);
            let label = Label::new(1.7 * u, SECONDARY);
            let mut at = rest.center_top() + vec2(0., 6. * u);
            for line in label.lines(ui.ctx(), &text, rest.width() * 0.7) {
                label.at(ui.painter(), at, Align2::CENTER_TOP, &line);
                at.y += 2.6 * u;
            }
            return;
        }
        let needle = self.gallery.search.trim().to_lowercase();
        let mut sources: Vec<_> = p
            .skins
            .iter()
            .map(|path| (path, crate::skin_name(path)))
            .collect();
        sources.retain(|(_, name)| name.to_lowercase().contains(&needle));
        self.tiles(ui, p, rest, u, &sources);
        self.gallery.cache.poll(ui.ctx());
        let mut message = String::new();
        self.gallery
            .apply(ui, &mut p.sources.components, &mut message);
        if !message.is_empty() {
            self.message = message;
        }
        self.tile_menu(ui, p, u);
    }

    fn tiles(
        &mut self,
        ui: &mut Ui,
        p: &mut Project<'_>,
        area: Rect,
        u: f32,
        sources: &[(&PathBuf, String)],
    ) {
        let view = area.shrink2(vec2(2. * u, 0.));
        if sources.is_empty() {
            let text = tr(if p.skins.is_empty() {
                "skin.no_skins"
            } else {
                "skin.no_match"
            });
            let label = Label::new(1.7 * u, SECONDARY);
            let at = view.center_top() + vec2(0., 6. * u);
            label.at(ui.painter(), at, Align2::CENTER_TOP, text);
            return;
        }
        let sounds = self.category == Category::Sounds;
        let component = self.gallery.selected(self.category);
        let columns = ((view.width() / u + 1.4) / 21.4).floor().max(1.) as usize;
        let width = (view.width() - (columns - 1) as f32 * 1.4 * u) / columns as f32;
        let picture = (width - 2. * u) * if sounds { 0.4 } else { 0.72 };
        let height = picture + 4.6 * u;
        let step = height + 1.4 * u;
        let id = Id::new(("skin-library", self.category, component));
        let mut scroll = Scroll::load(ui, id);
        let content = sources.len().div_ceil(columns) as f32 * step + 2. * u;
        scroll.update(ui, id, view, content, u);
        let mut inner = ui.new_child(UiBuilder::new().max_rect(view));
        inner.set_clip_rect(area);
        let ui = &inner;
        let (now, base) = component.map_or((None, None), |component| {
            let edits = &p.sources.components;
            let now = self
                .gallery
                .current(ui, p.active_skin, component, edits, false);
            let base = self
                .gallery
                .current(ui, p.active_skin, component, edits, true);
            (mark(&now), mark(&base))
        });
        let label = Label::new(1.6 * u, TEXT).weight(600);
        for (i, (path, title)) in sources.iter().enumerate() {
            let at = vec2(
                (i % columns) as f32 * (width + 1.4 * u),
                (i / columns) as f32 * step - scroll.offset() + 0.4 * u,
            );
            let cell = Rect::from_min_size(view.min + at, vec2(width, height));
            if !cell.intersects(area) {
                continue;
            }
            let shape = Plate::new(SURFACE).rounded(u);
            let hit = press_with(ui, id.with(path), &shape, cell, Sense::click());
            let painter = ui.painter();
            Plate::new(SURFACE.lerp_to_gamma(RAISED, hit.hover))
                .rounded(u)
                .paint(painter, Region::new(cell));
            let inside = cell.shrink(u);
            let image = inside.with_max_y(inside.top() + picture);
            let (on, there) = if let Some(component) = component {
                let source = Source::new(Some(path.as_path()), component, None);
                let edits = &p.sources.components;
                let entry = self
                    .gallery
                    .cache
                    .get(ui.ctx(), source.clone(), edits, false);
                let own = mark(&entry);
                let there = matches!(entry, Some(Ok(_)));
                match entry {
                    Some(Ok(Picture { texture, .. })) => {
                        let side = Vec2::splat(image.height().min(image.width()));
                        let place = Rect::from_center_size(image.center(), side);
                        Image::new(&texture).paint_at(ui, place);
                    }
                    Some(Err(_)) => {
                        let small = Label::new(1.45 * u, SECONDARY);
                        let middle = Align2::CENTER_CENTER;
                        small.paint(painter, Region::new(image), middle, tr("skin.missing"));
                    }
                    None => {
                        let place = Rect::from_center_size(image.center(), Vec2::splat(2.4 * u));
                        egui::Spinner::new().paint_at(ui, place);
                    }
                }
                if there && (hit.response.hovered() || hit.focused) {
                    self.gallery.tried = Some(source);
                }
                (own.is_some() && own == now, there)
            } else {
                samples::bars(painter, image, title, u);
                (p.sources.sounds.all_from(title), true)
            };
            let text = Region::new(inside.with_min_y(image.bottom()));
            label.paint(painter, text, Align2::CENTER_CENTER, title);
            if on {
                shape.ring(0.3 * u, PINK).paint(painter, Region::new(cell));
            }
            hit.ring(painter, shape, cell, u);
            if hit.clicked && there {
                if let Some(component) = component {
                    // The current one again: back to the skin.
                    if on && now != base {
                        p.sources.components.reset(component);
                    } else if !on {
                        self.pick(path, component, None);
                    }
                } else if on {
                    p.sources.sounds = SoundEdits::default();
                } else {
                    self.take_sounds(p, path, title);
                }
            }
            if hit.secondary
                && let Some(at) = ui.ctx().pointer_latest_pos()
            {
                self.gallery.menu = Some(path.to_path_buf());
                Menu::open(ui.ctx(), Id::new("skin-tile-menu"), at);
            }
        }
        scroll.save(ui, id);
    }

    fn pick(&mut self, path: &Path, component: Component, layer: Option<String>) {
        self.gallery.pending.push(Pick {
            source: Source::new(Some(path), component, None),
            component,
            layer,
        });
    }

    fn tile_menu(&mut self, ui: &Ui, p: &mut Project<'_>, u: f32) {
        let Some(path) = self.gallery.menu.clone() else {
            return;
        };
        #[derive(Clone)]
        enum Deed {
            Use,
            Layer(String),
            Everything,
            Sound,
            Open,
        }
        let title = crate::skin_name(&path);
        let component = self.gallery.selected(self.category);
        let mut deeds = vec![(Deed::Use, tr("skin.use").to_owned(), drawing::CHECK)];
        if let Some(component) = component {
            let source = Source::new(Some(&path), component, None);
            let edits = &p.sources.components;
            let entry = self.gallery.cache.get(ui.ctx(), source, edits, false);
            if let Some(Ok(picture)) = entry
                && picture.layers.len() > 1
            {
                for layer in picture.layers.iter() {
                    let name = fill("skin.use_only", &[("name", &picker::layer(layer))]);
                    deeds.push((Deed::Layer(layer.clone()), name, drawing::CHECK));
                }
            }
            if components(self.category).len() > 1 {
                let name = fill("skin.use_all", &[("name", &title)]);
                deeds.push((Deed::Everything, name, drawing::CHECK));
            }
        } else {
            let sound = self.samples.name();
            let name = fill("skin.use_only", &[("name", &sound)]);
            deeds.push((Deed::Sound, name, drawing::NOTE));
        }
        let name = fill("skin.retouch", &[("name", &title)]);
        deeds.push((Deed::Open, name, drawing::BRUSH));
        let last = deeds.len() - 1;
        let lines: Vec<_> = deeds
            .iter()
            .enumerate()
            .map(|(i, (_, name, icon))| {
                let line = Line::new(name, *icon);
                if i == last { line.apart() } else { line }
            })
            .collect();
        let Some(i) = Menu::titled(ui, Id::new("skin-tile-menu"), u, &title, &lines) else {
            return;
        };
        match (deeds[i].0.clone(), component) {
            (Deed::Use, Some(component)) => self.pick(&path, component, None),
            (Deed::Use, None) => self.take_sounds(p, &path, &title),
            (Deed::Layer(layer), Some(component)) => self.pick(&path, component, Some(layer)),
            (Deed::Everything, _) => {
                for component in components(self.category) {
                    self.pick(&path, *component, None);
                }
            }
            (Deed::Sound, _) => self.take_sound(p, &path, &title),
            (Deed::Open, _) => self.leave(p, Way::Skin(path)),
            _ => {}
        }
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
        let selected = |gallery: &Gallery, category| gallery.selected(category).unwrap();
        assert_eq!(selected(&gallery, Category::Circles), Component::Numbers);
        assert_eq!(selected(&gallery, Category::Sliders), Component::SliderBall);
        gallery.select(Category::Circles, Component::Approach);
        assert_eq!(selected(&gallery, Category::Cursor), Component::Trail);
        assert_eq!(selected(&gallery, Category::Circles), Component::Approach);
    }
}
