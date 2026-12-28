//! The title, then the columns: the presets of the profile and the mods by
//! family. Columns lean to the right, their lower side stays in place.
use super::{
    Answer, Facts, Naming, Screen,
    about::{self, COLUMNS, Family, Origin, Part, Title},
    icons, keys, leaned, mix, same, slanted,
};
use crate::chips::{self, Chip, Chips};
use egui::{Align2, Color32, Id, Key, Painter, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};
use ritsu_contracts::{
    picked::Picked,
    presets::{Edit, Preset},
    profiles::PlayConfig,
    song_select::{ModBadges, ModList},
};
use ritsu_framework::ui::spot::{self, Form};
use ritsu_framework::ui::{
    Gradient, Label, Panel, Region, SLANT,
    colors::*,
    cue::{self, Cue, Voice},
    drawing::{self, Drawing},
    kit::{self, Button, Entry, Field, Kind, Menu, Scroll},
    motion, press_with,
};
use ritsu_lang::{fill, tr};

/// Text over a bright colour.
pub(super) const DARK: Color32 = Color32::from_rgb(23, 19, 31);
/// Letters in the name of a preset.
const LONGEST: usize = 40;
/// Behind the settings: the columns can still be brought out from under them.
pub(super) const ASIDE: f32 = 48.;

const TORII: Drawing = Drawing::full("M1 3.5C7 5.4 17 5.4 23 3.5L22.3 8H19.6V11H22V14H19.6V21.5H16.4V14H7.6V21.5H4.4V14H2V11H4.4V8H1.7Z")
    .cut("M9 9.5H9.4M14.6 9.5H15");

pub(super) fn search() -> Id {
    Id::new("mods-search")
}

/// Sizes of a list style, in units.
#[derive(Clone, Copy)]
struct Measures {
    row: f32,
    preset: f32,
    gap: f32,
    /// Around the rows.
    side: f32,
    top: f32,
    /// Of the part with the icon.
    icon: f32,
    least: f32,
    tiles: bool,
    small: bool,
}

impl Measures {
    fn new(list: ModList, badges: ModBadges, narrow: bool) -> Self {
        let detailed = Self {
            row: 4.8,
            preset: 6.2,
            gap: 0.6,
            side: 0.8,
            top: 0.8,
            icon: if narrow { 5.2 } else { 5.8 },
            least: 22.,
            tiles: false,
            small: false,
        };
        match list {
            ModList::Detailed => detailed,
            ModList::Compact => Self {
                row: 2.85,
                preset: 2.85,
                gap: 0.28,
                top: 0.6,
                icon: if badges == ModBadges::Both { 7. } else { 5. },
                small: true,
                ..detailed
            },
            ModList::Tiles => Self {
                row: 9.4,
                gap: 0.9,
                icon: 0.,
                least: 37.,
                tiles: true,
                ..detailed
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    Head(Family),
    Title(&'static str),
    Mod(&'static str),
    Preset(usize),
    Add,
}

/// A part of a column, from the corner of its content.
#[derive(Clone, Copy, Debug)]
struct Item {
    what: What,
    rect: Rect,
}

/// Puts the mods under their titles. `width` is what they share.
fn place(
    parts: &[Part],
    shows: &dyn Fn(&str) -> bool,
    titles: bool,
    m: &Measures,
    u: f32,
    width: f32,
) -> (Vec<Item>, f32) {
    let (mut items, mut y) = (vec![], m.top * u);
    let mut add = |what, x: f32, y: f32, w: f32, h: f32| {
        items.push(Item {
            what,
            rect: Rect::from_min_size(pos2(x, y), vec2(w, h)),
        });
    };
    for (family, title, codes) in parts {
        let codes: Vec<_> = codes.iter().copied().filter(|code| shows(code)).collect();
        if codes.is_empty() {
            continue;
        }
        let first = y <= m.top * u;
        let name = match title {
            Title::None => None,
            Title::Family => Some((What::Head(*family), if m.small { 2.6 } else { 3.34 })),
            Title::Fail if titles => Some((What::Title(tr("mods.fail")), 1.89)),
            Title::Training if titles => Some((What::Title(tr("mods.training")), 1.89)),
            Title::Fail | Title::Training => None,
        };
        if let Some((what, height)) = name {
            y += if first { 0. } else { 0.8 * u };
            add(what, 0., y, width, height * u);
            y += (height + m.gap) * u;
        }
        let across = if m.tiles { 3 } else { 1 };
        let one = (width - (across - 1) as f32 * m.gap * u) / across as f32;
        for (i, code) in codes.iter().enumerate() {
            let x = (i % across) as f32 * (one + m.gap * u);
            add(What::Mod(code), x, y, one, m.row * u);
            if i % across + 1 == across || i + 1 == codes.len() {
                y += (m.row + m.gap) * u;
            }
        }
    }
    (items, y - m.gap * u + m.top * u)
}

fn place_presets(
    shown: &[usize],
    naming: bool,
    m: &Measures,
    u: f32,
    width: f32,
) -> (Vec<Item>, f32) {
    let mut y = m.top * u;
    let mut items = vec![];
    let last = if m.small && !naming { m.row } else { 4.8 };
    let rows = shown.iter().map(|&i| (What::Preset(i), m.preset));
    for (what, height) in rows.chain([(What::Add, last)]) {
        let rect = Rect::from_min_size(pos2(0., y), vec2(width, height * u));
        items.push(Item { what, rect });
        y += (height + m.gap) * u;
    }
    (items, y - m.gap * u + m.top * u)
}

fn matches(mode: ritsu_contracts::profiles::Ruleset, code: &str, query: &str) -> bool {
    let has = |text: &str| text.to_lowercase().contains(query);
    has(code) || has(about::name(code)) || has(&about::about(mode, code))
}

/// The exact code or name wins over the first of the others.
fn best(codes: &[&'static str], query: &str) -> Option<&'static str> {
    let is =
        |code: &&&str| code.to_lowercase() == query || about::name(code).to_lowercase() == query;
    let named = |code: &&&str| about::name(code).to_lowercase().starts_with(query);
    let mut all = codes.iter();
    let found = all.clone().find(is).or_else(|| all.clone().find(named));
    found.or_else(|| all.next()).copied()
}

impl Screen {
    /// Returns the mod under the pointer.
    pub(super) fn list(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        u: f32,
        facts: &Facts<'_>,
        now: &mut Picked,
        answer: &mut Answer,
    ) -> Option<&'static str> {
        let enter = self.head(ui, rect, u, now);
        let query = self.search.trim().to_lowercase();
        let all = now.all();
        let mode = now.mode();
        let shows =
            |code: &str| all.contains(&code) && (query.is_empty() || matches(mode, code, &query));
        if self.searched != query || self.best.is_some_and(|code| !shows(code)) {
            let listed = COLUMNS.iter().copied().flatten().flat_map(|p| p.2);
            let shown: Vec<_> = listed.copied().filter(|code| shows(code)).collect();
            self.best = (!query.is_empty()).then(|| best(&shown, &query)).flatten();
            self.show = self.best;
            self.searched = query.clone();
        }
        if enter && let Some(code) = self.best {
            self.toggle(ui, code, now);
            self.quiet = None;
        }

        let body = rect.with_min_y(rect.top() + 5.8 * u);
        let narrow = ui.max_rect().width() < 150. * u;
        let m = Measures::new(facts.look.mod_list, chips::badges(ui.ctx()), narrow);
        let presets = now.mode() == ritsu_contracts::profiles::Ruleset::Osu;
        let columns: Vec<&[Part]> = COLUMNS
            .iter()
            .copied()
            .filter(|parts| parts.iter().flat_map(|p| p.2).any(|c| all.contains(c)))
            .collect();
        // (least width, share of the rest)
        let mut sizes: Vec<_> = columns.iter().map(|_| (m.least * u, 1.)).collect();
        if presets {
            sizes.insert(0, (20. * u, if m.tiles { 0. } else { 0.86 }));
        }
        let gaps = sizes.len().saturating_sub(1) as f32 * u;
        let least: f32 = sizes.iter().map(|s| s.0).sum::<f32>() + gaps;
        let aside = if self.customise { ASIDE * u } else { 0. };
        let lean = SLANT * body.height();
        let free = body.width() - lean - least;
        let share: f32 = sizes.iter().map(|s| s.1).sum();
        // Never so wide that a mod is far from its name.
        let widths: Vec<_> = sizes
            .iter()
            .map(|(least, part)| least + free.max(0.) * part / share.max(1.))
            .map(|width| width.min(if m.tiles { 56. } else { 44. } * u))
            .collect();
        let content = widths.iter().sum::<f32>() + gaps + lean + aside;
        let barred = content > body.width() + 0.5;
        let columns_area = if barred {
            body.with_max_y(body.bottom() - 1.4 * u)
        } else {
            body
        };

        let id = Id::new("mods-columns");
        let mut across = Scroll::load(ui, id);
        // What is under the settings stays out of reach.
        let clip = if self.customise {
            columns_area.with_max_x(columns_area.right() - 47. * u)
        } else {
            columns_area
        };
        let mut inside = child(ui, clip);
        let mut over = None;
        let mut x = body.left() - across.offset();
        let mut any = false;
        let found = std::mem::take(&mut self.show);
        for (i, width) in widths.iter().enumerate() {
            let column = Rect::from_x_y_ranges(x..=x + width, columns_area.y_range());
            x += width + u;
            let name = match (presets, i) {
                (true, 0) => "mods.presets",
                (true, 1) | (false, 0) => "mods.column",
                _ => "",
            };
            if !name.is_empty() {
                let whole = column.with_max_x(column.right() + SLANT * column.height());
                spot::mark(ui.ctx(), name, whole, Form::Leaning);
            }
            let parts = if presets { i.checked_sub(1) } else { Some(i) };
            // One from above, the next from below: ModSelectOverlay.PopIn.
            let ctx = &ui.ctx().clone();
            let come_id = Id::new(("mods-column-come", i));
            let come = motion::come(ctx, come_id, 0, 0.03 * i as f32, 0.4, 0.4);
            let from = if i % 2 == 0 { -40. } else { 40. } * u;
            let start = motion::mark(ctx, inside.layer_id());
            let usual = inside.opacity();
            inside.multiply_opacity(come.shown);
            let mut at = Rect::NOTHING;
            if let Some(parts) = parts.map(|i| columns[i]) {
                let shown = self.mods(
                    &mut inside,
                    column,
                    u,
                    &m,
                    parts,
                    &shows,
                    found,
                    facts,
                    now,
                    answer,
                    &mut at,
                );
                any |= shown.0;
                over = over.or(shown.1);
            } else {
                any |= self.presets(&mut inside, column, u, &m, &query, facts, now, answer);
            }
            inside.set_opacity(usual);
            motion::place(ctx, inside.layer_id(), start, come.slide(vec2(0., from)));
            if at.is_positive() {
                let left = at.left() - body.left() + across.offset();
                across.reveal(left - u, left + at.width() + u, body.width() - aside);
            }
        }
        if !any && !query.is_empty() {
            let label = Label::new(1.8 * u, TEXT);
            let at = columns_area.center();
            label.at(ui.painter(), at, Align2::CENTER_CENTER, tr("mods.no_mod"));
        }
        if self.customise {
            let panel = columns_area.with_min_x(columns_area.right() - 47. * u);
            self.settings(ui, panel, u, facts, now, answer);
        }
        across.across(ui, id, body, content, u);
        across.save(ui, id);
        over
    }

    /// Title, search and the button of the settings. True when Enter chooses.
    fn head(&mut self, ui: &mut Ui, rect: Rect, u: f32, now: &Picked) -> bool {
        let p = ui.painter().clone();
        let y = rect.top() + 2.1 * u;
        let title = Label::new(3. * u, TEXT).weight(800);
        let left = title
            .at(
                &p,
                pos2(rect.left(), y),
                Align2::LEFT_CENTER,
                tr("mods.title"),
            )
            .right();
        let name = tr("mods.customise");
        let label = Label::new(1.65 * u, TEXT).bold();
        let width = label.measure(ui.ctx(), name).x + 6.4 * u;
        let button = Rect::from_min_max(
            pos2(rect.right() - width, y - 2.1 * u),
            pos2(rect.right(), y + 2.1 * u),
        );
        spot::mark(ui.ctx(), "mods.customise", button, Form::Upright);
        let able = now.codes().iter().any(|code| now.customisable(code));
        let shape = Panel::new(RAISED).rounded(0.8 * u);
        let sense = if able { Sense::click() } else { Sense::hover() };
        let id = Id::new("mods-customise");
        let hit = press_with(ui, id, &shape, button, sense);
        let mut faded = p.clone();
        if able {
            cue::voice(ui.ctx(), id, Voice(Some(Cue::HoverButton), None));
        } else {
            faded.multiply_opacity(0.4);
        }
        let light = if able {
            hit.hover.max(f32::from(self.customise))
        } else {
            0.
        };
        Panel::new(RAISED.lerp_to_gamma(CONTROL, light))
            .rounded(0.8 * u)
            .paint(&faded, Region::new(button));
        drawing::GEAR.paint(&faded, pos2(button.left() + 2.7 * u, y), 1.8 * u, LILAC, 0.);
        label.at(
            &faded,
            pos2(button.left() + 4.6 * u, y),
            Align2::LEFT_CENTER,
            name,
        );
        hit.ring(&p, shape, button, u);
        let tip = if able {
            tr("mods.customise_tip")
        } else {
            tr("mods.no_settings_tip")
        };
        kit::tip(ui, &hit, u, tip);
        if able && hit.clicked {
            if self.customise {
                self.customise = false;
                cue::play(ui.ctx(), Cue::PanelOut);
            } else {
                self.open_settings(ui.ctx(), None);
            }
        }

        let right = (button.left() - 3. * u).min(left + 63. * u);
        let field = Rect::from_min_max(pos2(left + 3. * u, y - 2.1 * u), pos2(right, y + 2.1 * u));
        if field.width() < 8. * u {
            return false;
        }
        let focused = ui.memory(|m| m.has_focus(search()));
        let edge = if focused { LILAC } else { Color32::TRANSPARENT };
        Panel::new(FIELD)
            .rounded(0.8 * u)
            .outline(0.2 * u, edge)
            .paint(&p, Region::new(field));
        drawing::SEARCH.paint(&p, pos2(field.left() + 2.1 * u, y), 1.8 * u, SECONDARY, 0.);
        let inner = field
            .with_min_x(field.left() + 3.8 * u)
            .with_max_x(field.right() - 1.2 * u);
        let letters = Field::new(tr("mods.search")).size(1.7).bare().most(60);
        let before = self.search.len();
        let hit = letters.show(ui, search(), inner, u, &mut self.search);
        if self.search.len() != before {
            let more = self.search.len() > before;
            cue::play(ui.ctx(), if more { Cue::Letter } else { Cue::Erase });
        }
        if hit.has_focus() {
            // The field keeps Tab: it goes on to the first mod.
            let tab = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Tab));
            if tab {
                let listed = COLUMNS.iter().copied().flatten().flat_map(|p| p.2);
                let all = now.all();
                let first = listed.copied().find(|code| all.contains(code));
                self.focus = self.best.or(first).map(|code| Id::new(("mod", code)));
            }
        }
        let enter = hit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if enter {
            ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
            ui.memory_mut(|m| m.request_focus(search()));
        }
        enter
    }

    /// Background, header and scroll of a column. Draws its items with `each`.
    #[allow(clippy::too_many_arguments)]
    fn column(
        ui: &mut Ui,
        id: Id,
        column: Rect,
        u: f32,
        family: Family,
        empty: bool,
        (items, height): (&[Item], f32),
        side: f32,
        found: Option<What>,
        each: &mut dyn FnMut(&mut Ui, &Item, Rect),
    ) -> Rect {
        let whole = column.with_max_x(column.right() + SLANT * column.height());
        let mut at = Rect::NOTHING;
        let view = column.with_min_y(column.top() + 3.54 * u);
        let mut scroll = Scroll::load(ui, id);
        if let Some(item) = items.iter().find(|item| Some(item.what) == found) {
            let (top, bottom) = (item.rect.top(), item.rect.bottom());
            scroll.reveal(top - 0.8 * u, bottom + 0.8 * u, view.height());
            at = whole;
        }
        if whole.intersects(ui.clip_rect()) {
            let mut p = ui.painter().clone();
            if empty {
                p.multiply_opacity(0.3);
            }
            Panel::new(BACKGROUND)
                .rounded(u)
                .slanted()
                .paint(&p, Region::new(whole));
            let head = leaned(column.bottom(), column.with_max_y(view.top()));
            Panel::new(family.color())
                .corners([u, u, 0., 0.])
                .slanted()
                .paint(&p, Region::new(slanted(head)));
            let name = head.shrink2(vec2(1.4 * u, 0.));
            Label::new(1.65 * u, DARK).weight(800).paint(
                &p,
                Region::new(name),
                Align2::LEFT_CENTER,
                family.name(),
            );
            let clip = whole.with_min_y(view.top());
            let mut inside = child(ui, clip);
            let corner = vec2(column.left() + side * u, view.top() - scroll.offset());
            for item in items {
                let rect = item.rect.translate(corner);
                if rect.bottom() > view.top() && rect.top() < view.bottom() {
                    each(&mut inside, item, leaned(column.bottom(), rect));
                }
            }
            scroll.leaning(&inside, id, view, height, u, SLANT);
        }
        scroll.save(ui, id);
        at
    }

    #[allow(clippy::too_many_arguments)]
    fn mods(
        &mut self,
        ui: &mut Ui,
        column: Rect,
        u: f32,
        m: &Measures,
        parts: &'static [Part],
        shows: &dyn Fn(&str) -> bool,
        found: Option<&'static str>,
        facts: &Facts<'_>,
        now: &mut Picked,
        answer: &mut Answer,
        at: &mut Rect,
    ) -> (bool, Option<&'static str>) {
        let titles = self.searched.is_empty();
        let width = column.width() - 2. * m.side * u;
        let mut m = *m;
        let view = column.height() - 3.54 * u;
        let mut placed = place(parts, shows, titles, &m, u, width);
        if m.small && placed.1 > view {
            // A little lower rather than scrolling.
            let count = placed.0.len() as f32;
            m.row = (m.row - (placed.1 - view) / count / u).max(2.3);
            placed = place(parts, shows, titles, &m, u, width);
        }
        // Under a title of another family, its own colour.
        let family = parts[0].0;
        let (mut over, mut clicked) = (None, None);
        let id = Id::new(("mods-column", family));
        let empty = placed.0.is_empty();
        let reached = Self::column(
            ui,
            id,
            column,
            u,
            family,
            empty,
            (&placed.0, placed.1),
            m.side,
            found.map(What::Mod),
            &mut |ui, item, rect| match item.what {
                What::Head(family) => {
                    let p = ui.painter();
                    Panel::new(family.color())
                        .rounded(0.6 * u)
                        .slanted()
                        .paint(p, Region::new(slanted(rect)));
                    let cell = Region::new(rect.shrink2(vec2(1. * u, 0.)));
                    let label = Label::new(1.65 * u, DARK).weight(800);
                    label.paint(p, cell, Align2::LEFT_CENTER, family.name());
                }
                What::Title(name) => {
                    let label = Label::new(1.35 * u, family.color()).weight(800);
                    let cell = Region::new(rect.shrink2(vec2(0.6 * u, 0.)));
                    label.paint(ui.painter(), cell, Align2::LEFT_CENTER, name);
                }
                What::Mod(code) => {
                    let hit = self.row(ui, rect, u, &m, code, facts, now);
                    if hit.over {
                        over = Some(code);
                    }
                    if hit.clicked || hit.secondary {
                        clicked = Some((code, hit.secondary));
                    }
                }
                What::Preset(_) | What::Add => {}
            },
        );
        if reached.is_positive() {
            *at = reached;
        }
        if let Some((code, settings)) = clicked {
            if !settings || !now.active(code) {
                self.toggle(ui, code, now);
            }
            if settings && now.customisable(code) {
                self.open_settings(ui.ctx(), Some(code));
            } else if settings {
                answer.say = Some(fill(
                    "mods.has_no_settings",
                    &[("name", &about::name(code))],
                ));
            }
        }
        (!empty, over)
    }

    #[allow(clippy::too_many_arguments)]
    fn row(
        &self,
        ui: &Ui,
        rect: Rect,
        u: f32,
        m: &Measures,
        code: &'static str,
        facts: &Facts<'_>,
        now: &Picked,
    ) -> Hit {
        let id = Id::new(("mod", code));
        let radius = 0.7 * u;
        let shape = Panel::new(RAISED).rounded(radius).slanted();
        let shown = slanted(rect);
        let hit = press_with(ui, id, &shape, shown, Sense::click());
        cue::voice(ui.ctx(), id, Voice(Some(Cue::Hover), None));
        let at = ui.ctx().pointer_latest_pos();
        let over = hit.focused
            || hit.response.hovered()
                && at.is_some_and(|at| shape.contains(Region::new(shown), at));
        let active = now.active(code);
        let replaced = self.replaced.as_ref().and_then(|known| known.1.get(code));
        let replaced = replaced.map_or(&[][..], Vec::as_slice);
        let color = about::family(code).color();
        let on = motion::toggle(ui.ctx(), id.with("on"), active, 0.15);
        let p = ui.painter();
        let ground = RAISED
            .lerp_to_gamma(CONTROL, hit.hover)
            .lerp_to_gamma(color, on);
        let soft = mix(color, 0.28, Color32::from_rgb(35, 33, 47));
        let mark = soft.lerp_to_gamma(if m.tiles { color } else { Color32::WHITE }, on);
        let mut q = p.clone();
        let mark = if replaced.is_empty() {
            mark
        } else {
            let faint = 0.42 + 0.38 * hit.hover;
            q.multiply_opacity(faint);
            ground.lerp_to_gamma(mark, faint)
        };
        let face = if m.tiles {
            shape_of(mark, radius)
        } else {
            shape_of(ground, radius).gradient(Gradient::start(mark, ground, shown, m.icon * u))
        };
        face.paint(p, Region::new(shown));

        let light = mix(color, 0.7, Color32::WHITE).lerp_to_gamma(DARK, on);
        let badges = chips::badges(ui.ctx());
        let key = keys::of(now, code, facts.look.mod_keys).map(|key| key.name());
        let grey = SECONDARY.lerp_to_gamma(Color32::from_rgb(52, 44, 50), on);
        if m.tiles {
            badge(&q, rect.center(), u, code, badges, light, Size::Tile);
            if let Some(key) = key {
                let corner =
                    rect.right_top() + vec2(0.5 * SLANT * rect.height() - 0.7 * u, 0.6 * u);
                letter(&q, corner, Align2::RIGHT_TOP, u, 1.25, key, grey);
            }
        } else {
            let part = rect.with_max_x(rect.left() + m.icon * u);
            let size = if m.small { Size::Small } else { Size::Row };
            badge(&q, part.center(), u, code, badges, light, size);
            let mut right = rect.right() - 0.9 * u;
            if let Some(key) = key {
                let at = pos2(right, rect.center().y);
                let size = if m.small { 1.05 } else { 1.15 };
                right = letter(&q, at, Align2::RIGHT_CENTER, u, size, key, grey).left() - 0.9 * u;
            }
            let left = part.right() + if m.small { 0.9 } else { 1.1 } * u;
            let ink = TEXT.lerp_to_gamma(DARK, on);
            let line = |y: f32, height: f32| {
                let y = rect.top() + y * u;
                Rect::from_x_y_ranges(left..=right.max(left), y - height * u..=y + height * u)
            };
            let (middle, size) = if m.small {
                (0.5 * m.row, 1.45)
            } else {
                (1.66, 1.6)
            };
            named(
                &q,
                line(middle, 1.2),
                u,
                Label::new(size * u, ink).bold(),
                code,
                on,
            );
            if !m.small {
                let label = Label::new(1.3 * u, grey);
                let cell = Region::new(line(3.33, 0.95));
                label.paint(
                    &q,
                    cell,
                    Align2::LEFT_CENTER,
                    &about::about(now.mode(), code),
                );
            }
        }
        if now.changed(code) {
            let at = if m.tiles {
                rect.left_top() + vec2(0.5 * SLANT * rect.height() + 0.9 * u, 0.9 * u)
            } else {
                let lean = 0.5 * SLANT * rect.height();
                rect.left_top() + vec2(m.icon * u + lean - 0.9 * u, 0.7 * u)
            };
            p.circle(at, 0.4 * u, GOLD, Stroke::new(0.2 * u, DARK));
        }
        if self.best == Some(code) {
            let edge = Color32::from_rgb(247, 244, 255);
            Panel::new(Color32::TRANSPARENT)
                .rounded(radius)
                .slanted()
                .border(0.2 * u, edge)
                .paint(p, Region::new(shown));
        }
        hit.ring(p, shape, shown, u);
        if m.tiles || m.small {
            let name = about::name(code);
            kit::tip(
                ui,
                &hit,
                u,
                &format!("{name}: {}", about::about(now.mode(), code)),
            );
        } else if !replaced.is_empty() {
            kit::tip(
                ui,
                &hit,
                u,
                &fill("mods.replaces", &[("mods", &names(replaced))]),
            );
        }
        Hit {
            over,
            clicked: hit.clicked,
            secondary: hit.secondary,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn presets(
        &mut self,
        ui: &mut Ui,
        column: Rect,
        u: f32,
        m: &Measures,
        query: &str,
        facts: &Facts<'_>,
        now: &mut Picked,
        answer: &mut Answer,
    ) -> bool {
        let Picked::Standard(config) = &*now else {
            return false;
        };
        let config = config.clone();
        let named = |preset: &Preset| preset.name.to_lowercase().contains(query);
        let all = facts.presets.iter().enumerate();
        let shown: Vec<_> = all.filter(|p| named(p.1)).map(|p| p.0).collect();
        let naming = matches!(self.naming, Some(Naming::New(_)));
        let width = column.width() - 2. * m.side * u;
        let placed = place_presets(&shown, naming, m, u, width);
        let id = Id::new("mods-presets");
        let empty = !query.is_empty() && shown.is_empty();
        let found = naming.then_some(What::Add);
        Self::column(
            ui,
            id,
            column,
            u,
            Family::Presets,
            empty,
            (&placed.0, placed.1),
            m.side,
            found,
            &mut |ui, item, rect| match item.what {
                What::Preset(i) => {
                    if matches!(self.naming, Some(Naming::Rename(row, _)) if row == i) {
                        self.name(ui, rect, u, facts, answer, &config);
                    } else {
                        self.preset(ui, rect, u, m, i, &facts.presets[i], &config, now);
                    }
                }
                What::Add if naming => self.name(ui, rect, u, facts, answer, &config),
                What::Add => self.add(ui, rect, u, facts, &config),
                _ => {}
            },
        );
        !shown.is_empty()
    }

    #[allow(clippy::too_many_arguments)]
    fn preset(
        &mut self,
        ui: &Ui,
        rect: Rect,
        u: f32,
        m: &Measures,
        index: usize,
        preset: &Preset,
        config: &PlayConfig,
        now: &mut Picked,
    ) {
        let id = Id::new(("mod-preset", index));
        let shape = Panel::new(RAISED).rounded(0.7 * u).slanted();
        let shown = slanted(rect);
        let hit = press_with(ui, id, &shape, shown, Sense::click());
        cue::voice(ui.ctx(), id, Voice(Some(Cue::Hover), None));
        let used = same(&preset.config, config);
        let on = motion::toggle(ui.ctx(), id.with("on"), used, 0.15);
        let p = ui.painter();
        let color = Family::Presets.color();
        let light = RAISED.lerp_to_gamma(CONTROL, hit.hover);
        shape_of(light.lerp_to_gamma(color, on), 0.7 * u).paint(p, Region::new(shown));
        let inner = rect.shrink2(vec2(1.4 * u, 0.));
        let ink = TEXT.lerp_to_gamma(DARK, on);
        let codes = about::labels(&Picked::Standard(preset.config.clone()));
        let name = Label::new(if m.small { 1.45 } else { 1.6 } * u, ink).bold();
        if m.small {
            let chips = Chips::new(ui.ctx(), 0.85 * u, &codes, inner.width() * 0.55, 9);
            let start = inner.right() - chips.width(ui.ctx());
            chips.paint(p, start, inner.center().y);
            let cell = Region::new(inner.with_max_x(start - 0.8 * u));
            name.paint(p, cell, Align2::LEFT_CENTER, &preset.name);
        } else {
            let line = |y: f32| {
                let y = rect.top() + y * u;
                Region::new(Rect::from_x_y_ranges(
                    inner.x_range(),
                    y - 1.2 * u..=y + 1.2 * u,
                ))
            };
            name.paint(p, line(1.76), Align2::LEFT_CENTER, &preset.name);
            Chips::new(ui.ctx(), u, &codes, inner.width(), usize::MAX).paint(
                p,
                inner.left(),
                rect.top() + 4.15 * u,
            );
        }
        hit.ring(p, shape, shown, u);
        if !preset.description.is_empty() {
            kit::tip(ui, &hit, u, &preset.description);
        }
        if hit.clicked {
            *now = Picked::Standard(if used {
                PlayConfig::standard(0)
            } else {
                preset.config.clone()
            });
            cue::play(ui.ctx(), if used { Cue::Off } else { Cue::On });
        }
        if hit.secondary {
            self.menu = Some((index, false));
            let at = hit.response.interact_pointer_pos().unwrap_or(rect.center());
            Menu::open(ui.ctx(), menu(), at);
        }
    }

    fn add(&mut self, ui: &Ui, rect: Rect, u: f32, facts: &Facts<'_>, config: &PlayConfig) {
        let none = config.codes().is_empty();
        let known = facts.presets.iter().any(|p| same(&p.config, config));
        let able = !none && !known;
        let id = Id::new("mod-preset-add");
        let shape = Panel::new(RAISED).rounded(0.7 * u).slanted();
        let shown = slanted(rect);
        let sense = if able { Sense::click() } else { Sense::hover() };
        let hit = press_with(ui, id, &shape, shown, sense);
        let mut p = ui.painter().clone();
        if able {
            cue::voice(ui.ctx(), id, Voice::BUTTON);
            shape_of(CONTROL.gamma_multiply(hit.hover), 0.7 * u).paint(&p, Region::new(shown));
        } else {
            p.multiply_opacity(0.4);
        }
        let lean = 0.5 * SLANT * rect.height();
        let edge = [
            rect.left_top() + vec2(lean, 0.),
            rect.right_top() + vec2(lean, 0.),
            rect.right_bottom() - vec2(lean, 0.),
            rect.left_bottom() - vec2(lean, 0.),
            rect.left_top() + vec2(lean, 0.),
        ];
        let stroke = Stroke::new(0.15 * u, Color32::from_white_alpha(70));
        p.extend(egui::Shape::dashed_line(&edge, stroke, 0.6 * u, 0.45 * u));
        let ink = Color32::from_rgb(217, 212, 238);
        let label = Label::new(1.6 * u, ink);
        let name = tr("mods.add_preset");
        let start = rect.center().x - 0.5 * (label.measure(ui.ctx(), name).x + 2.4 * u);
        let y = rect.center().y;
        drawing::PLUS.paint(&p, pos2(start + 0.8 * u, y), 1.6 * u, ink, 0.);
        label.at(&p, pos2(start + 2.4 * u, y), Align2::LEFT_CENTER, name);
        hit.ring(&p, shape, shown, u);
        let tip = match (none, known) {
            (true, _) => tr("mods.pick_first"),
            (_, true) => tr("mods.already"),
            _ => tr("mods.add_tip"),
        };
        kit::tip(ui, &hit, u, tip);
        if able && hit.clicked {
            self.naming = Some(Naming::New(String::new()));
        }
    }

    /// A name, then Enter or the button.
    fn name(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        u: f32,
        facts: &Facts<'_>,
        answer: &mut Answer,
        config: &PlayConfig,
    ) {
        let id = Id::new("mod-preset-name");
        let row = match &self.naming {
            Some(Naming::Rename(row, _)) => Some(*row),
            _ => None,
        };
        let (Some(Naming::New(text)) | Some(Naming::Rename(_, text))) = &mut self.naming else {
            return;
        };
        let save = tr("mods.save");
        let width = Label::new(1.7 * u, TEXT).bold().measure(ui.ctx(), save).x + 2.4 * u;
        let inner = rect.shrink2(vec2(0.4 * u, 0.));
        let field = Rect::from_center_size(inner.center(), vec2(inner.width(), 4. * u))
            .with_max_x(inner.right() - width - 0.6 * u);
        let edge = Family::Presets.color();
        Panel::new(FIELD)
            .rounded(0.7 * u)
            .border(0.2 * u, edge)
            .paint(ui.painter(), Region::new(field));
        let fresh =
            ui.memory(|m| !m.has_focus(id)) && ui.data(|d| d.get_temp::<bool>(id).is_none());
        if fresh {
            ui.memory_mut(|m| m.request_focus(id));
            ui.data_mut(|d| d.insert_temp(id, true));
        }
        let cell = field.shrink2(vec2(1.2 * u, 0.));
        let hint = tr("mods.preset_name");
        let hit = Field::new(hint)
            .size(1.5)
            .bare()
            .most(LONGEST)
            .show(ui, id, cell, u, text);
        let enter = hit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if enter {
            ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
            ui.memory_mut(|m| m.request_focus(id));
        }
        let button = field
            .with_min_x(field.right() + 0.6 * u)
            .with_max_x(inner.right());
        let name = text.trim().to_owned();
        let able = !name.is_empty();
        let hit =
            Button::new(save, Kind::Primary)
                .enabled(able)
                .show(ui, id.with("save"), button, u);
        let taken = facts.presets.iter().enumerate();
        let mut taken = taken.filter(|(i, preset)| Some(*i) != row && preset.name == name);
        if able && (enter || hit.clicked) && taken.next().is_some() {
            cue::play(ui.ctx(), Cue::Refused);
            answer.say = Some(tr("mods.name_taken").into());
        } else if able && (enter || hit.clicked) {
            let said = [("name", &name as &dyn std::fmt::Display)];
            self.done = Some(match row {
                Some(_) => fill("mods.renamed", &said),
                None => fill("mods.added", &said),
            });
            answer.edit = Some(match row {
                Some(row) => Edit::Rename(row, name),
                None => Edit::Save(name, config.clone()),
            });
            self.naming = None;
            ui.memory_mut(|m| m.surrender_focus(id));
        }
        if self.naming.is_none() {
            ui.data_mut(|d| d.remove::<bool>(id));
        }
    }

    /// Use, rename, replace or delete a preset. Deleting asks first.
    pub(super) fn preset_menu(
        &mut self,
        ui: &Ui,
        u: f32,
        facts: &Facts<'_>,
        now: &mut Picked,
        answer: &mut Answer,
    ) {
        let Some((index, sure)) = self.menu else {
            return;
        };
        let (Some(preset), Picked::Standard(config)) = (facts.presets.get(index), &*now) else {
            self.menu = None;
            return;
        };
        if sure {
            let name = fill("mods.delete_named", &[("name", &preset.name)]);
            let entries = [
                Entry::new(&name, drawing::TRASH).danger(),
                Entry::new(tr("mods.keep"), drawing::BACK),
            ];
            match Menu::show(ui, menu().with("sure"), u, &entries) {
                Some(0) => {
                    let said = [("name", &preset.name as &dyn std::fmt::Display)];
                    self.done = Some(fill("mods.deleted", &said));
                    answer.edit = Some(Edit::Delete(index));
                }
                None if Menu::is_open(ui.ctx()) => return,
                _ => {}
            }
            self.menu = None;
            return;
        }
        let some = !config.codes().is_empty() && !same(config, &preset.config);
        let mut entries = vec![
            Entry::new(tr("mods.use"), drawing::CHECK),
            Entry::new(tr("mods.rename"), drawing::PENCIL),
        ];
        if some {
            entries.push(Entry::new(tr("mods.use_current"), drawing::MODS));
        }
        entries.push(Entry::new(tr("mods.delete"), drawing::TRASH).danger());
        let last = entries.len() - 1;
        match Menu::show(ui, menu(), u, &entries) {
            Some(0) => *now = Picked::Standard(preset.config.clone()),
            Some(1) => self.naming = Some(Naming::Rename(index, preset.name.clone())),
            Some(row) if row == last => {
                self.menu = Some((index, true));
                let at = ui.ctx().pointer_latest_pos().unwrap_or(Pos2::ZERO);
                Menu::open(ui.ctx(), menu().with("sure"), at);
                return;
            }
            // Saving under the same name replaces it.
            Some(_) => {
                let said = [("name", &preset.name as &dyn std::fmt::Display)];
                self.done = Some(fill("mods.replaced", &said));
                answer.edit = Some(Edit::Save(preset.name.clone(), config.clone()));
            }
            None if Menu::is_open(ui.ctx()) => return,
            None => {}
        }
        self.menu = None;
    }
}

struct Hit {
    over: bool,
    clicked: bool,
    secondary: bool,
}

fn menu() -> Id {
    Id::new("mod-preset-menu")
}

fn shape_of(fill: Color32, radius: f32) -> Panel {
    Panel::new(fill).rounded(radius).slanted()
}

/// The same screen, with nothing out of an area.
pub(super) fn child(ui: &mut Ui, clip: Rect) -> Ui {
    let area = egui::UiBuilder::new().max_rect(ui.max_rect());
    let mut child = ui.new_child(area);
    child.set_clip_rect(clip.intersect(ui.clip_rect()));
    child
}

pub(super) fn names(codes: &[&str]) -> String {
    let names: Vec<_> = codes.iter().map(|code| about::name(code)).collect();
    names.join(", ")
}

#[derive(Clone, Copy, PartialEq)]
enum Size {
    Row,
    Small,
    Tile,
}

/// Icon and code of a mod, in its part of the row.
fn badge(p: &Painter, at: Pos2, u: f32, code: &str, badges: ModBadges, ink: Color32, size: Size) {
    let alone = badges == ModBadges::Icon;
    // Height of the icon with its margins, size of the text, between them.
    let (icon, text) = match (size, alone) {
        (Size::Row, false) => (3.05, 1.15),
        (Size::Row, true) => (3.66, 0.),
        (Size::Small, false) => (2.44, 1.25),
        (Size::Small, true) => (2.44, 0.),
        (Size::Tile, false) => (7.56, 1.6),
        (Size::Tile, true) => (9.5, 0.),
    };
    let label = |size: f32| Label::new(size * u, ink).weight(800);
    if badges == ModBadges::Text {
        let size = match size {
            Size::Row => 1.45,
            Size::Small => 1.25,
            Size::Tile => 2.6,
        };
        label(size).at(p, at, Align2::CENTER_CENTER, code);
    } else if alone {
        icons::paint(p, code, at, icon * u, ink);
    } else if size == Size::Small {
        let width = label(text).measure(p.ctx(), code).x;
        let start = at.x - 0.5 * (width + 2.8 * u);
        icons::paint(p, code, pos2(start + 1.15 * u, at.y), icon * u, ink);
        let at = pos2(start + 2.8 * u, at.y);
        label(text).at(p, at, Align2::LEFT_CENTER, code);
    } else {
        // The drawing fills its box, the picture around it does not.
        let height = icon / 1.22;
        let top = at.y - 0.5 * (height + text + 0.1) * u;
        let middle = pos2(at.x + 0.1 * u, top + 0.5 * height * u);
        icons::paint(p, code, middle, icon * u, ink);
        let at = pos2(at.x, top + (height + 0.1 + 0.5 * text) * u);
        label(text).at(p, at, Align2::CENTER_CENTER, code);
    }
}

/// The key of a mod, in its box.
fn letter(
    p: &Painter,
    at: Pos2,
    align: Align2,
    u: f32,
    size: f32,
    key: &str,
    ink: Color32,
) -> Rect {
    let label = Label::new(size * u, ink).bold();
    let width = label.measure(p.ctx(), key).x + 1.2 * u;
    let cell = align.anchor_size(at, vec2(width, (size + 0.65) * u));
    Panel::new(Color32::from_black_alpha(51))
        .rounded(0.4 * u)
        .paint(p, Region::new(cell));
    label.at(p, cell.center(), Align2::CENTER_CENTER, key);
    cell
}

/// The name, then where the mod comes from: in words if there is room.
fn named(p: &Painter, line: Rect, u: f32, label: Label, code: &str, on: f32) {
    let name = about::name(code);
    let y = line.center().y;
    let Some(origin) = about::origin(code) else {
        label.paint(p, Region::new(line), Align2::LEFT_CENTER, name);
        return;
    };
    let room = Region::new(line.with_max_x(line.right() - 2.2 * u));
    let left = label.paint(p, room, Align2::LEFT_CENTER, name).right() + 0.6 * u;
    let words = origin.words();
    let small = Label::new(1.15 * u, origin.color().lerp_to_gamma(DARK, on)).bold();
    let width = small.measure(p.ctx(), &words).x;
    let whole = 2. * u + width;
    if left + whole <= line.right() {
        let start = line.right() - whole;
        origin.icon(p, pos2(start + 0.8 * u, y), u, on);
        small.at(p, pos2(start + 2. * u, y), Align2::LEFT_CENTER, &words);
    } else {
        origin.icon(p, pos2(line.right() - 0.8 * u, y), u, on);
    }
}

impl Origin {
    fn name(self) -> &'static str {
        match self {
            Self::Ritsu => "Ritsu",
            Self::Modosu => "Modosu",
            Self::Torii => "Torii",
            Self::Unfinished => "",
        }
    }
    pub(super) fn words(self) -> String {
        if self == Self::Unfinished {
            tr("mods.wip").into()
        } else {
            fill("mods.from", &[("name", &self.name())])
        }
    }
    pub(super) const fn color(self) -> Color32 {
        match self {
            Self::Ritsu => Color32::from_rgb(158, 203, 248),
            Self::Modosu => Color32::from_rgb(217, 175, 79),
            Self::Torii => Color32::from_rgb(255, 112, 92),
            Self::Unfinished => Color32::from_rgb(255, 205, 60),
        }
    }
    /// 1.6 units wide.
    pub(super) fn icon(self, p: &Painter, at: Pos2, u: f32, on: f32) {
        let ink = self.color().lerp_to_gamma(DARK, on);
        match self {
            Self::Ritsu => icons::logo(p, at, 1.6 * u),
            Self::Modosu => {
                p.circle_filled(at, 0.8 * u, Color32::WHITE);
                let label = Label::new(1.05 * u, DARK).weight(800);
                label.at(p, at, Align2::CENTER_CENTER, "M");
            }
            Self::Torii => TORII.paint(p, at, 1.6 * u, ink, 0.),
            Self::Unfinished => drawing::WARNING.paint(p, at, 1.6 * u, ink, 0.),
        }
    }
}

/// One that reads its mod's settings, in the lists of chosen mods.
pub(super) fn chip(ui: &Ui, now: &Picked, code: &str, u: f32, small: bool) -> (String, f32) {
    let text = about::label(now, code);
    let chip = Chip::new(ui.ctx(), u, &text);
    let width = if small { chip.small() } else { chip }.width(ui.ctx());
    (text, width)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_prefers_the_exact_mod() {
        let all = ["HD", "HR", "DT", "NC", "FL"];
        assert_eq!(best(&all, "dt"), Some("DT"));
        assert_eq!(best(&all, "nightcore"), Some("NC"));
        assert_eq!(best(&all, "flash"), Some("FL"));
        assert_eq!(best(&all, "zzz"), Some("HD"), "among those that match");
        assert_eq!(best(&[], "dt"), None);
        let osu = ritsu_contracts::profiles::Ruleset::Osu;
        assert!(matches(osu, "DT", "double") && !matches(osu, "DT", "hidden"));
    }

    #[test]
    fn titles_only_stand_over_their_mods() {
        let m = Measures::new(ModList::Tiles, ModBadges::Both, false);
        let all = |_: &str| true;
        let (items, height) = place(COLUMNS[2], &all, true, &m, 10., 370.);
        assert!(matches!(items[0].what, What::Title(_)));
        let tiles: Vec<_> = items
            .iter()
            .filter(|i| matches!(i.what, What::Mod(_)))
            .collect();
        assert_eq!(tiles.len(), 10);
        assert_eq!(tiles[0].rect.top(), tiles[2].rect.top());
        assert!(tiles[3].rect.top() > tiles[0].rect.bottom());
        assert!(
            items
                .iter()
                .all(|i| i.rect.right() <= 370.1 && i.rect.bottom() < height)
        );
        // A search only leaves the mods.
        let one = |code: &str| code == "AL";
        let (items, _) = place(COLUMNS[2], &one, false, &m, 10., 370.);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].what, What::Mod("AL"));
    }
}
