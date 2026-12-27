//! The right side: the element alone, then what can be changed in it.
use super::*;
use crate::{
    bench::Column,
    skin::{
        Component,
        look::{Hue, Look, MOST_COMBOS, Paint, Piece, Size},
    },
};
use egui::UiBuilder;
use paint::Spot;
use ritsu_framework::ui::{
    kit::{self, Button, Scroll, Slider, Switch},
    press,
};
use ritsu_lang::count as many;

/// Of the element that is shown alone.
const VIEW: f32 = 22.;
const JUDGED: [Hue; 4] = [Hue::Great, Hue::Ok, Hue::Meh, Hue::Miss];

/// The skins that draw everything themselves have no image to tint.
fn hues(category: Category, classic: bool) -> &'static [Hue] {
    match category {
        Category::Circles => &[Hue::Approach],
        Category::Sliders if classic => &[Hue::Track, Hue::Border, Hue::Ball],
        Category::Sliders => &[Hue::Track, Hue::Border],
        Category::Spinners if classic => &[Hue::Spinner],
        Category::Cursor => &[Hue::Cursor, Hue::Pressed, Hue::Trail],
        _ => &[],
    }
}
fn sizes(category: Category) -> &'static [Size] {
    match category {
        Category::Circles => &[Size::Circle, Size::Approach],
        Category::Sliders => &[Size::Slider, Size::Body, Size::Border],
        Category::Spinners => &[Size::Spinner],
        Category::Cursor => &[
            Size::Cursor,
            Size::Pressed,
            Size::TrailLength,
            Size::TrailDensity,
            Size::TrailWidth,
        ],
        _ => &[],
    }
}
fn pieces(category: Category) -> &'static [Piece] {
    match category {
        Category::Cursor => &[Piece::Trail],
        Category::Elements => &[
            Piece::Numbers,
            Piece::Approach,
            Piece::Lighting,
            Piece::Follow,
        ],
        _ => &[],
    }
}
pub(super) fn count(category: Category, look: &Look) -> usize {
    let judged = JUDGED.iter().filter(|_| category == Category::Circles);
    let combos = category == Category::Circles && look.combos.is_some();
    let colours = hues(category, true).iter().chain(judged);
    colours.filter(|hue| look.paints.contains_key(hue)).count()
        + sizes(category)
            .iter()
            .filter(|size| look.sizes.contains_key(size))
            .count()
        + pieces(category)
            .iter()
            .filter(|piece| look.hidden.contains(piece))
            .count()
        + usize::from(combos)
}
pub(super) fn clear(category: Category, look: &mut Look) {
    if category == Category::Circles {
        look.combos = None;
        JUDGED.iter().for_each(|hue| drop(look.paints.remove(hue)));
    }
    hues(category, true)
        .iter()
        .for_each(|hue| drop(look.paints.remove(hue)));
    sizes(category).iter().for_each(|size| {
        look.sizes.remove(size);
    });
    pieces(category).iter().for_each(|piece| {
        look.hidden.remove(piece);
    });
}

fn hue_name(hue: Hue) -> &'static str {
    match hue {
        Hue::Approach => tr("skin.hue.approach"),
        Hue::Great => "300",
        Hue::Ok => "100",
        Hue::Meh => "50",
        Hue::Miss => tr("skin.hue.miss"),
        Hue::Track => tr("skin.hue.track"),
        Hue::Border => tr("skin.hue.border"),
        Hue::Ball => tr("skin.hue.ball"),
        Hue::Spinner => tr("skin.hue.spinner"),
        Hue::Cursor => tr("skin.hue.cursor"),
        Hue::Pressed => tr("skin.hue.pressed"),
        Hue::Trail => tr("skin.hue.trail"),
    }
}
fn size_name(size: Size) -> &'static str {
    tr(match size {
        Size::Circle | Size::Slider | Size::Spinner => "skin.size.whole",
        Size::Approach => "skin.size.approach",
        Size::Body => "skin.size.body",
        Size::Border => "skin.size.border",
        Size::Cursor => "skin.size.cursor",
        Size::Pressed => "skin.size.pressed",
        Size::TrailLength => "skin.size.length",
        Size::TrailDensity => "skin.size.density",
        Size::TrailWidth => "skin.size.width",
    })
}
fn piece_name(piece: Piece) -> &'static str {
    tr(match piece {
        Piece::Trail => "skin.piece.trail",
        Piece::Numbers => "skin.piece.numbers",
        Piece::Approach => "skin.piece.approach",
        Piece::Lighting => "skin.piece.lighting",
        Piece::Follow => "skin.piece.follow",
    })
}
/// In lilac, over the lines that go together.
pub(super) fn part(ui: &Ui, column: &mut Column, name: &str) {
    column.y += 1.2 * column.u;
    let label = Label::new(1.6 * column.u, LILAC).bold();
    let cell = Region::new(column.next(2.4, 0.6));
    label.paint(ui.painter(), cell, Align2::LEFT_CENTER, name);
}

impl Panel {
    pub(super) fn column(
        &mut self,
        ui: &mut Ui,
        p: &mut Project<'_>,
        area: Rect,
        u: f32,
        intent: &mut Intent,
    ) {
        spot::mark(ui.ctx(), "skin.settings", area, Form::Upright);
        let mut rest = area;
        if !self.art_mode && !matches!(self.category, Category::Sounds | Category::Elements) {
            let view = Rect::from_min_size(
                area.min + vec2(1.6 * u, 0.),
                vec2(area.width() - 3.2 * u, VIEW * u),
            );
            ui.painter().rect_filled(view, 0., bench::DARK);
            let tried = self.gallery.tried(ui, p);
            if let Some(picture) = tried {
                let side = view.height() * 0.8;
                let place = Rect::from_center_size(view.center(), egui::Vec2::splat(side));
                egui::Image::new(&picture).paint_at(ui, place);
            } else {
                let combo = match self.open {
                    Some((Spot::Combo(i), _)) => i,
                    _ => 0,
                };
                self.element.show(ui, view, p, self.category, combo);
            }
            rest.set_top(view.bottom());
        }
        let id = Id::new(("skin-column", self.category, self.art_mode));
        let view = rest.shrink2(vec2(1.6 * u, 0.));
        let mut scroll = Scroll::load(ui, id);
        let known = id.with("height");
        let content = ui.data(|d| d.get_temp::<f32>(known)).unwrap_or(0.);
        // The bar is beside the cards.
        let around = view.with_max_x(view.right() + 1.2 * u);
        scroll.update(ui, id, around, content * u, u);
        let mut inner = ui.new_child(UiBuilder::new().max_rect(view));
        inner.set_clip_rect(rest);
        let ui = &mut inner;
        let top = view.top() - scroll.offset();
        let mut column = Column {
            left: view.left(),
            width: view.width(),
            y: top + 1.4 * u,
            u,
        };
        if self.art_mode {
            self.pieces(ui, p, &mut column, intent);
        } else {
            self.settings(ui, p, &mut column);
        }
        let height = (column.y - top) / u + 5.;
        ui.data_mut(|d| d.insert_temp(known, height));
        scroll.save(ui, id);
    }

    fn settings(&mut self, ui: &mut Ui, p: &mut Project<'_>, column: &mut Column) {
        let u = column.u;
        let changes = self.category.count(p);
        let head = column.next(3.6, 0.);
        let title = Label::new(2.2 * u, TEXT).bold();
        title.paint(
            ui.painter(),
            Region::new(head),
            Align2::LEFT_CENTER,
            self.category.name(),
        );
        let note = match changes {
            0 => tr("skin.from_skin").to_owned(),
            n => many("skin.changes", n),
        };
        let small = Label::new(1.5 * u, SECONDARY);
        small.paint(ui.painter(), Region::new(head), Align2::RIGHT_CENTER, &note);
        if self.category == Category::Sounds {
            return self.sounds(ui, p, column);
        }
        let look = &mut p.sources.look;
        let skin = p.game.skin();
        let combos: Vec<_> = match &look.combos {
            Some(own) => own.clone(),
            None if skin.combos.is_empty() => crate::gameplay::PALETTE
                .iter()
                .map(|c| Paint::fixed(*c))
                .collect(),
            None => skin.combos.iter().map(|c| Paint::fixed(*c)).collect(),
        };
        let mut near: Vec<_> = combos.iter().map(Paint::flat).collect();
        near.dedup();
        let classic = p.active_skin.is_some();
        let hues = hues(self.category, classic);
        if !hues.is_empty() {
            part(ui, column, tr("skin.colours"));
            if self.category == Category::Circles {
                self.combos(ui, column, look, combos.clone(), &near);
            }
            for hue in hues {
                self.hue(ui, column, look, skin, *hue, &near);
            }
        }
        let sizes = sizes(self.category);
        let pieces = pieces(self.category);
        if !sizes.is_empty() || !pieces.is_empty() {
            part(ui, column, tr("skin.settings"));
        }
        for piece in pieces {
            let mut shown = look.shows(*piece);
            let switch = Switch::new(piece_name(*piece)).usual(true);
            if switch.show(
                ui,
                Id::new(("skin-piece", piece)),
                column.next(4.8, 0.6),
                u,
                &mut shown,
            ) {
                if shown {
                    look.hidden.remove(piece);
                } else {
                    look.hidden.insert(*piece);
                }
            }
        }
        for size in sizes {
            if matches!(
                size,
                Size::TrailLength | Size::TrailDensity | Size::TrailWidth
            ) && !look.shows(Piece::Trail)
            {
                continue;
            }
            let [least, most] = size.range().map(f64::from);
            let slider = Slider::new(size_name(*size), least, most, 0.05)
                .decimals(2)
                .suffix("×");
            let slider = if most / least.max(0.01) > 20. && least > 0. {
                slider.log()
            } else {
                slider
            };
            // Bigger already, when the skin says so.
            let usual = if *size == Size::Pressed && classic && skin.cursor_expand {
                1.3
            } else if *size == Size::Pressed && !classic {
                1.15
            } else {
                1.
            };
            let mut now = look.sizes.get(size).map_or(usual, |now| f64::from(*now));
            let id = Id::new(("skin-size", size));
            if slider
                .usual(usual)
                .show(ui, id, column.next(5.4, 0.6), u, &mut now)
            {
                if (now - usual).abs() < 1e-6 {
                    look.sizes.remove(size);
                } else {
                    look.sizes
                        .insert(*size, (now as f32).clamp(least as f32, most as f32));
                }
            }
        }
        if self.category == Category::Circles {
            part(ui, column, tr("skin.judged"));
            column.note(ui, tr("skin.judged_note"));
            for hue in JUDGED {
                self.hue(ui, column, look, skin, hue, &near);
            }
        }
        self.overlaps(ui, p, column);
        self.files(ui, p, column);
        if self.category == Category::Elements {
            self.scorebar(ui, p, column);
        }
    }

    fn combos(
        &mut self,
        ui: &mut Ui,
        column: &mut Column,
        look: &mut Look,
        mut all: Vec<Paint>,
        near: &[Color32],
    ) {
        let u = column.u;
        let id = Id::new("skin-combos");
        let shown = all.len() + usize::from(all.len() < MOST_COMBOS);
        let per = ((column.width - 3.2 * u + 0.9 * u) / (6.5 * u))
            .floor()
            .max(1.) as usize;
        let lines = shown.div_ceil(per) as f32;
        let area = column.next(4.8 + lines * 4.5, 0.6);
        let head = area.with_max_y(area.top() + 4.8 * u);
        let _ = kit::row(ui, id, area, u, "");
        let inner = Region::new(head).pad_xy(1.6 * u, 0.);
        let label = Label::new(1.7 * u, TEXT);
        label.paint(ui.painter(), inner, Align2::LEFT_CENTER, tr("skin.combos"));
        let right = inner.rect.right_center();
        let own = look.combos.is_some();
        if own && kit::reset(ui, id, right, u) {
            look.combos = None;
            self.open = None;
            return;
        }
        let place = |i: usize| {
            let at = vec2((i % per) as f32 * 6.5, 4.8 + (i / per) as f32 * 4.5) * u;
            Rect::from_min_size(area.min + vec2(1.6 * u, 0.) + at, vec2(5.6, 3.6) * u)
        };
        let mut changed = false;
        for (i, paint) in all.iter().enumerate() {
            let spot = Spot::Combo(i);
            let open = self.open.is_some_and(|open| open.0 == spot);
            if paint::swatch(ui, id.with(i), place(i), u, paint, open) {
                self.open = (!open).then_some((spot, 0));
            }
        }
        if all.len() < MOST_COMBOS {
            let cell = place(all.len());
            let shape = Plate::new(CONTROL).rounded(0.7 * u);
            let hit = press(ui, id.with("add"), &shape, cell);
            let p = ui.painter();
            Plate::new(CONTROL.lerp_to_gamma(HOVER, hit.hover))
                .rounded(0.7 * u)
                .paint(p, Region::new(cell));
            drawing::PLUS.paint(p, cell.center(), 1.8 * u, TEXT, 0.);
            hit.ring(p, shape, cell, u);
            kit::tip(ui, &hit, u, tr("skin.combo_add"));
            if hit.clicked {
                all.push(all.last().cloned().unwrap_or(Paint::Fixed([255; 3])));
                self.open = Some((Spot::Combo(all.len() - 1), 0));
                changed = true;
            }
        }
        if let Some((Spot::Combo(i), stop)) = &mut self.open
            && let Some(paint) = all.get_mut(*i)
        {
            let i = *i;
            let before = paint.clone();
            paint::editor(ui, column, Spot::Combo(i), stop, paint, near);
            changed |= *paint != before;
            if all.len() > 1 {
                let cell = column.next(3.8, 1.2);
                let button = Button::new(tr("skin.combo_away"), Tone::Normal);
                if button.show(ui, id.with("away"), cell, u).clicked {
                    all.remove(i);
                    self.open = None;
                    changed = true;
                }
            }
        }
        if changed {
            look.combos = Some(all);
        }
    }

    fn hue(
        &mut self,
        ui: &mut Ui,
        column: &mut Column,
        look: &mut Look,
        skin: &Skin,
        hue: Hue,
        near: &[Color32],
    ) {
        let u = column.u;
        let id = Id::new(("skin-hue", hue));
        let cell = column.next(4.8, 0.6);
        let free = kit::row(ui, id, cell, u, hue_name(hue)).rect;
        let own = look.paint(hue).cloned();
        let first = near.first().copied().unwrap_or(Color32::WHITE);
        let mut paint = own.clone().unwrap_or_else(|| {
            Paint::fixed(match hue {
                Hue::Great => Color32::from_rgb(102, 204, 255),
                Hue::Ok => Color32::from_rgb(178, 255, 102),
                Hue::Meh => Color32::from_rgb(255, 217, 102),
                Hue::Miss => Color32::from_rgb(255, 100, 120),
                Hue::Border if skin.active => skin.slider_border.unwrap_or(Color32::WHITE),
                Hue::Track if skin.active => skin.slider_track.unwrap_or(first),
                Hue::Ball => skin.slider_ball_colour.unwrap_or(Color32::WHITE),
                Hue::Cursor | Hue::Pressed | Hue::Trail | Hue::Spinner if skin.active => {
                    Color32::WHITE
                }
                Hue::Cursor | Hue::Pressed | Hue::Trail => crate::gameplay::CURSOR,
                _ => first,
            })
        });
        let mut right = free.right();
        if own.is_some() {
            if kit::reset(ui, id, pos2(right, cell.center().y), u) {
                look.paints.remove(&hue);
                return;
            }
            right -= 3. * u;
        }
        let place = Rect::from_min_size(
            pos2(right - 5.6 * u, cell.center().y - 1.8 * u),
            vec2(5.6, 3.6) * u,
        );
        let spot = Spot::Hue(hue);
        let open = self.open.is_some_and(|open| open.0 == spot);
        if paint::swatch(ui, id.with("swatch"), place, u, &paint, open) {
            self.open = (!open).then_some((spot, 0));
        }
        if own.is_none() && matches!(hue, Hue::Approach | Hue::Track) {
            // Whose colour it takes, as long as it has none.
            if hue == Hue::Approach || skin.slider_track.is_none() {
                let text = Region::new(free.with_max_x(place.left() - u));
                let label = Label::new(1.45 * u, SECONDARY);
                label.paint(
                    ui.painter(),
                    text,
                    Align2::RIGHT_CENTER,
                    tr("skin.as_combo"),
                );
            }
        }
        if let Some((open, stop)) = &mut self.open
            && *open == spot
        {
            let before = paint.clone();
            paint::editor(ui, column, spot, stop, &mut paint, near);
            if paint != before {
                look.paints.insert(hue, paint);
            }
        }
    }

    /// How close the digits of a font are.
    fn overlaps(&mut self, ui: &mut Ui, p: &mut Project<'_>, column: &mut Column) {
        for component in gallery::components(self.category) {
            let name = match component {
                Component::Numbers => "skin.overlap",
                Component::ScoreNumbers => "skin.overlap_score",
                Component::ComboNumbers => "skin.overlap_combo",
                _ => continue,
            };
            let edits = &mut p.sources.components;
            // The hand keeps the slider while its picture is made again.
            let Some(data) = self.gallery.font(ui, p.active_skin, *component, edits) else {
                continue;
            };
            let Some(overlap) = data.overlap() else {
                continue;
            };
            let mut now = f64::from(overlap);
            let slider = Slider::new(tr(name), -40., 40., 1.).suffix(" px");
            let cell = column.next(5.4, 0.6);
            let id = Id::new(("skin-overlap", component));
            if slider.show(ui, id, cell, column.u, &mut now)
                && let Err(why) = edits.set_overlap(&data, now as f32)
            {
                self.message = why;
            }
        }
    }

    fn files(&mut self, ui: &mut Ui, p: &mut Project<'_>, column: &mut Column) {
        let u = column.u;
        let components = gallery::components(self.category);
        part(ui, column, tr("skin.files"));
        if !p.classic() {
            let text = ritsu_lang::fill("skin.no_files", &[("name", &p.skin)]);
            return column.note(ui, &text);
        }
        for component in components {
            for layer in component.layers() {
                let edits = &mut p.sources.components;
                let draft = edits.draft(*component);
                let own = draft.as_ref().and_then(|draft| draft.file(layer));
                let supplied = p.game.skin().has(layer)
                    || p.game.skin().report().animations.contains_key(*layer);
                let note = match &own {
                    Some(name) => name.as_str(),
                    None if supplied => tr("skin.from_skin"),
                    None => tr("skin.no_file"),
                };
                let id = Id::new(("skin-file", layer));
                let cell = column.next(5.8, 0.6);
                let _ = kit::row(ui, id, cell, u, "");
                let inner = cell.shrink2(vec2(1.6 * u, 0.8 * u));
                let mut right = inner.right();
                if own.is_some() {
                    if kit::reset(ui, id, pos2(right, cell.center().y), u) {
                        edits.reset_layer(*component, layer);
                        continue;
                    }
                    right -= 3. * u;
                }
                let text = tr("skin.choose");
                let label = Label::new(1.7 * u, TEXT).bold();
                let width = label.measure(ui.ctx(), text).x + 3.4 * u;
                let button = Rect::from_min_max(
                    pos2(right - width, cell.center().y - 1.7 * u),
                    pos2(right, cell.center().y + 1.7 * u),
                );
                let (up, down) = inner
                    .with_max_x(button.left() - u)
                    .split_top_bottom_at_fraction(0.54);
                let name = Label::new(1.65 * u, TEXT);
                name.paint(
                    ui.painter(),
                    Region::new(up),
                    Align2::LEFT_CENTER,
                    picker::layer(layer),
                );
                let small = Label::new(1.4 * u, SECONDARY);
                small.paint(ui.painter(), Region::new(down), Align2::LEFT_CENTER, note);
                let choose = Button::new(text, Tone::Normal);
                if choose.show(ui, id.with("choose"), button, u).clicked
                    && let Some(file) = rfd::FileDialog::new()
                        .add_filter("PNG", &["png"])
                        .pick_file()
                {
                    self.take_image(p, &file, *component, layer);
                }
            }
        }
    }
    pub(super) fn take_image(
        &mut self,
        p: &mut Project<'_>,
        file: &Path,
        component: Component,
        layer: &str,
    ) {
        let read = crate::ComponentData::from_png(file, component, layer);
        if let Err(why) = read.and_then(|data| p.sources.components.apply(&data)) {
            self.message = why;
        }
    }

    fn scorebar(&mut self, ui: &mut Ui, p: &mut Project<'_>, column: &mut Column) {
        let u = column.u;
        part(ui, column, tr("skin.scorebar"));
        if p.editor.is_some() {
            column.note(ui, tr("skin.scorebar_note"));
            let button = Button::new(tr("skin.scorebar_go"), Tone::Normal);
            let cell = column.next(3.8, 0.6);
            if button.show(ui, Id::new("skin-scorebar"), cell, u).clicked {
                self.art_mode = true;
                self.library = false;
                self.original = false;
            }
        } else {
            column.note(ui, p.editor_error);
        }
        if !p.sources.edits.is_empty() {
            // Moved before the Interface Workshop could do it.
            column.note(ui, tr("skin.old_hud"));
            let button = Button::new(tr("skin.old_hud_away"), Tone::Normal);
            let cell = column.next(3.8, 0.6);
            if button.show(ui, Id::new("skin-old-hud"), cell, u).clicked {
                p.sources.edits = Edits::default();
            }
        }
    }
}
