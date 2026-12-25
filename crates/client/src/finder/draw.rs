//! The panel of the search: keys, pointer and drawing.
use super::{Event, Finder, Graph, Icon, Row, words::matched};
use crate::{
    carousel::{star_color, thumbnails::Cache},
    map_panel::{grade_pill, pill, pill_width},
    mod_picker,
    presentation::lazer::star_ink,
    theme::*,
    topbar,
};
use egui::{
    Align2, Area, Color32, Context, Id, Key, Modifiers, Order, Pos2, Rect, Sense, Shape, Stroke,
    Ui, pos2, vec2,
};
use ritsu_contracts::MapInfo;
use ritsu_framework::ui::{
    Gradient, Label, Panel, Picture as Cover, Region, drawing,
    kit::{Field, Scroll},
    motion,
};
use ritsu_lang::{fill, tr};

/// In units, like every measure here.
const WIDTH: f32 = 98.;
const INPUT: f32 = 7.;
const ROW: f32 = 4.6;
const TITLE: f32 = 3.4;
const TOP: f32 = 0.4;
const BOTTOM: f32 = 0.9;
const SIDE: f32 = 0.8;
const EMPTY: f32 = 8.84;
/// Over what stands behind.
const VEIL: Color32 = Color32::from_rgba_premultiplied(7, 7, 12, 166);
/// One line of a graph, with its name.
const LINE: f32 = 11.;
/// Rows passed by Page Up and Page Down.
const PAGE: isize = 8;
/// Letters that can be typed.
const LONGEST: usize = 180;
const LINES: [Color32; 4] = [PINK, BLUE, LIME, GOLD];
const ARMED: Color32 = Color32::from_rgb(255, 138, 138);
const ICON: Color32 = Color32::from_rgb(214, 210, 230);
const CHIP: Color32 = Color32::from_rgb(23, 19, 31);

#[derive(Default)]
pub(super) struct Picture {
    covers: Cache,
    /// When it opened, and where it was then.
    since: Option<f64>,
    scroll: Scroll,
    /// The chosen row moved with the keys: bring it into view.
    follow: bool,
    /// Enter came before the answer it waits for.
    enter: bool,
    pointer: Option<Pos2>,
}

#[derive(Default)]
struct Keys {
    step: isize,
    page: isize,
    tab: Option<bool>,
    enter: bool,
    escape: bool,
}
impl Keys {
    fn take(ctx: &Context) -> Self {
        ctx.input_mut(|i| {
            let mut key = |modifiers, key| i.count_and_consume_key(modifiers, key) as isize;
            let none = Modifiers::NONE;
            Self {
                step: key(none, Key::ArrowDown) - key(none, Key::ArrowUp),
                page: key(none, Key::PageDown) - key(none, Key::PageUp),
                // Shift first: the plain key would take it too.
                tab: if key(Modifiers::SHIFT, Key::Tab) > 0 {
                    Some(true)
                } else {
                    (key(none, Key::Tab) > 0).then_some(false)
                },
                enter: key(none, Key::Enter) > 0,
                escape: key(none, Key::Escape) > 0,
            }
        })
    }
}

/// Places of everything in the list, from its top.
struct Plan {
    /// Top of each title and each row, in units.
    titles: Vec<f32>,
    rows: Vec<f32>,
    graph: usize,
    height: f32,
}
impl Plan {
    fn new(finder: &Finder) -> Self {
        let graph = finder.drawn_graph().map_or(0, |graph| graph.lines.len());
        let mut y = TOP + graph as f32 * LINE;
        let (mut titles, mut rows) = (vec![], vec![]);
        for section in &finder.sections {
            titles.push(y);
            y += TITLE;
            for _ in &section.rows {
                rows.push(y);
                y += ROW;
            }
        }
        if rows.is_empty() && graph == 0 {
            y = EMPTY - BOTTOM;
        }
        Self {
            titles,
            rows,
            graph,
            height: y + BOTTOM,
        }
    }
}

impl Finder {
    /// Draws the search over the screen. The answer of an event may come with
    /// the next frame.
    pub fn show(&mut self, ctx: &Context, maps: &[MapInfo], revision: u64) -> Option<Event> {
        if !self.open {
            return None;
        }
        let now = ctx.input(|i| i.time);
        let since = *self.picture.since.get_or_insert(now);
        self.picture.covers.poll(ctx, revision as u32);
        let screen = ctx.screen_rect();
        let u = topbar::unit(screen);
        let width = (WIDTH * u).min(screen.width() * 0.92);
        let shown = if motion::reduced(ctx) {
            1.
        } else {
            motion::out_expo((((now - since) / 0.32) as f32).clamp(0., 1.))
        };
        if shown < 1. {
            ctx.request_repaint();
        }
        let corner = pos2(
            screen.center().x - width * 0.5,
            screen.top() + 0.13 * screen.height() - 2. * u * (1. - shown),
        );
        let most = 0.74 * screen.height();
        let keys = Keys::take(ctx);
        let mut event = None;
        Area::new(Id::new("ritsu-finder"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .constrain(false)
            .default_size(screen.size())
            .fade_in(false)
            .show(ctx, |ui| {
                ui.set_min_size(screen.size());
                let outside = ui.interact(screen, ui.id().with("outside"), Sense::click());
                let veil = if motion::reduced(ctx) {
                    1.
                } else {
                    ((now - since) / 0.25).min(1.) as f32
                };
                ui.painter()
                    .rect_filled(screen, 0., VEIL.gamma_multiply(veil));
                // Its size is only known once the text is.
                let back = ui.painter().add(Shape::Noop);
                ui.set_opacity(shown.max(0.001));
                self.input(ui, corner, width, u);
                event = self.update(maps);
                if event.is_none() {
                    event = self.keys(&keys);
                }
                if event.is_none() {
                    event = self.update(maps);
                }
                let plan = Plan::new(self);
                let height = ((INPUT + plan.height) * u).min(most);
                let panel = Rect::from_min_size(corner, vec2(width, height));
                let list = panel.with_min_y(panel.top() + INPUT * u);
                let shape = Panel::new(BACKGROUND).rounded(1.2 * u).shadow(
                    vec2(0., 2. * u),
                    6. * u,
                    Color32::from_black_alpha(170),
                );
                let pixels = ui.ctx().pixels_per_point();
                let shape = shape.shape(Region::new(panel), pixels, shown);
                ui.painter().set(back, shape);
                let line =
                    Rect::from_min_size(pos2(panel.left(), list.top() - 1.), vec2(width, 1.));
                ui.painter()
                    .rect_filled(line, 0., Color32::from_white_alpha(31));
                let picked = self.paint_rows(ui, list, u, &plan, maps);
                event = event.take().or(picked);
                let pointer = ui.input(|i| i.pointer.interact_pos());
                if outside.clicked() && pointer.is_some_and(|p| !panel.contains(p)) {
                    self.close();
                }
            });
        if self.waiting || self.stale || event.is_some() {
            ctx.request_repaint();
        }
        event
    }

    #[cfg(test)]
    pub(super) fn offset(&self) -> f32 {
        self.picture.scroll.offset()
    }

    fn input(&mut self, ui: &mut Ui, corner: Pos2, width: f32, u: f32) {
        let bar = Rect::from_min_size(corner, vec2(width, INPUT * u));
        let icon = pos2(bar.left() + 3.6 * u, bar.center().y);
        drawing::SEARCH.paint(ui.painter(), icon, 2.4 * u, SECONDARY, 0.);
        let field = bar
            .with_min_x(bar.left() + 6.4 * u)
            .with_max_x(bar.right() - 2.4 * u);
        let hint = if self.paused {
            tr("find.hint_paused")
        } else {
            tr("find.hint")
        };
        let id = Id::new("ritsu-finder-text");
        if self.moved_end {
            self.moved_end = false;
            let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            let end = egui::text::CCursor::new(self.text.chars().count());
            let range = egui::text::CCursorRange::one(end);
            state.cursor.set_char_range(Some(range));
            state.store(ui.ctx(), id);
        }
        let response =
            Field::new(hint)
                .size(2.4)
                .bare()
                .most(LONGEST)
                .show(ui, id, field, u, &mut self.text);
        response.request_focus();
        if response.changed() {
            self.retyped();
        }
    }

    fn keys(&mut self, keys: &Keys) -> Option<Event> {
        let enter = keys.enter || std::mem::take(&mut self.picture.enter);
        if keys.escape {
            if !self.back() {
                self.close();
            }
            return None;
        }
        if enter && (self.waiting || self.stale) {
            self.picture.enter = true;
            return None;
        }
        let before = self.at;
        if keys.step != 0 {
            self.step(keys.step, true);
        }
        if keys.page != 0 {
            self.step(keys.page * PAGE, false);
        }
        if let Some(back) = keys.tab {
            self.tab(back);
        }
        self.picture.follow |= self.at != before;
        if enter {
            return self.choose(self.at);
        }
        None
    }

    fn paint_rows(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        u: f32,
        plan: &Plan,
        maps: &[MapInfo],
    ) -> Option<Event> {
        let id = Id::new("ritsu-finder-list");
        let rows = plan.rows.len();
        self.at = self.at.min(rows.saturating_sub(1));
        let mut scroll = self.picture.scroll;
        if std::mem::take(&mut self.back_to_top) {
            scroll.set(0.);
        }
        if std::mem::take(&mut self.picture.follow)
            && let Some(&top) = plan.rows.get(self.at)
        {
            // With the title of its group, when it is the first.
            let first = plan
                .titles
                .iter()
                .any(|title| (title + TITLE - top).abs() < 0.01);
            let from = if first { top - TITLE } else { top - 0.8 };
            let from = if self.at == 0 { 0. } else { from };
            scroll.reveal(from * u, (top + ROW + 0.8) * u, rect.height());
        }
        scroll.update(ui, id, rect, plan.height * u, u);
        self.picture.scroll = scroll;
        let top = rect.top() - scroll.offset();
        let clip = rect.intersect(ui.clip_rect());
        let p = ui.painter().with_clip_rect(clip);

        if rows == 0 && plan.graph == 0 {
            let text = if self.waiting {
                String::new()
            } else if self.paused {
                tr("find.nothing_paused").into()
            } else {
                fill("find.no_command", &[("text", &self.text.trim())])
            };
            let at = pos2(rect.left() + 2.4 * u, rect.top() + EMPTY * 0.5 * u);
            Label::new(1.8 * u, SECONDARY).at(&p, at, Align2::LEFT_CENTER, &text);
        }
        if let Some(graph) = self.drawn_graph() {
            let area = Rect::from_min_size(
                pos2(rect.left(), top + TOP * u),
                vec2(rect.width(), plan.graph as f32 * LINE * u),
            );
            draw_graph(&p, area, u, graph);
        }
        for (section, y) in self.sections.iter().zip(&plan.titles) {
            let cell = Rect::from_min_size(
                pos2(rect.left() + 2.4 * u, top + (y + 1.1) * u),
                vec2(rect.width() - 4.8 * u, 1.9 * u),
            );
            if cell.bottom() < rect.top() || cell.top() > rect.bottom() {
                continue;
            }
            let label = Label::new(1.4 * u, SECONDARY).bold();
            label.paint(&p, Region::new(cell), Align2::LEFT_CENTER, &section.title);
        }

        let place = |row: usize| {
            Rect::from_min_size(
                pos2(rect.left() + SIDE * u, top + plan.rows[row] * u),
                vec2(rect.width() - 2. * SIDE * u, ROW * u),
            )
        };
        let hit = ui.interact(rect, id, Sense::click());
        let under = |at: Pos2| (0..rows).find(|&row| place(row).contains(at));
        // Rows passing under a still pointer do not take the selection.
        let pointer = hit.hover_pos();
        if pointer != self.picture.pointer {
            if let Some(row) = pointer.and_then(under)
                && self.picture.pointer.is_some()
                && row != self.at
            {
                self.at = row;
                self.armed = false;
            }
            self.picture.pointer = pointer;
        }
        if let Some(row) = pointer.and_then(under)
            && self
                .shown()
                .nth(row)
                .is_some_and(|row| !row.off() && !row.idle())
        {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let mut lines = View {
            covers: &mut self.picture.covers,
            marked: &self.marked,
            maps,
            u,
        };
        for (at, row) in self
            .sections
            .iter()
            .flat_map(|section| &section.rows)
            .enumerate()
        {
            let cell = place(at);
            if cell.bottom() < rect.top() || cell.top() > rect.bottom() {
                continue;
            }
            let chosen = at == self.at;
            let error = (chosen && !self.error.is_empty()).then_some(&self.error[..]);
            let error = error.or((chosen && self.armed).then(|| tr("find.again")));
            lines.row(&p, cell, row, chosen, error);
        }
        let clicked = hit.interact_pointer_pos().and_then(under)?;
        if hit.secondary_clicked() {
            let row = self.shown().nth(clicked)?;
            return row.marks.then(|| Event::Mark(row.run.clone()));
        }
        if !hit.clicked() {
            return None;
        }
        if clicked != self.at {
            self.armed = false;
        }
        self.choose(clicked)
    }
}

struct View<'a> {
    covers: &'a mut Cache,
    marked: &'a [String],
    maps: &'a [MapInfo],
    u: f32,
}
impl View<'_> {
    fn row(&mut self, p: &egui::Painter, rect: Rect, row: &Row, chosen: bool, error: Option<&str>) {
        let u = self.u;
        if chosen {
            Panel::new(CONTROL)
                .rounded(0.8 * u)
                .paint(p, Region::new(rect));
            let bar = p.with_clip_rect(
                p.clip_rect()
                    .intersect(rect.with_max_x(rect.left() + 0.4 * u)),
            );
            Panel::new(PINK)
                .rounded(0.8 * u)
                .paint(&bar, Region::new(rect));
        }
        let mut faded = p.clone();
        if row.off() {
            faded.multiply_opacity(0.5);
        }
        let middle = rect.center().y;
        let cell = |left: f32, right: f32| {
            Region::new(Rect::from_min_max(
                pos2(left, rect.top()),
                pos2(right, rect.bottom()),
            ))
        };
        let left = rect.left() + 1.6 * u;
        self.icon(&faded, pos2(left + 2.8 * u, middle), row.icon);

        // From the right: the key, the value, the rating, the mods.
        let mut right = rect.right() - 1.6 * u;
        let gap = 1.4 * u;
        let start = left + 7. * u;
        if !row.key.is_empty() {
            let label = Label::new(1.35 * u, SECONDARY);
            let width = label.measure(p.ctx(), &row.key).x;
            let place = cell(right - width - 1., right);
            label.paint(&faded, place, Align2::RIGHT_CENTER, &row.key);
            right -= width + gap;
        }
        if !row.value.is_empty() {
            let label = Label::new(1.5 * u, SECONDARY).tabular();
            let narrow = p.ctx().screen_rect().width() < 1100.;
            let most = if narrow { 22. * u } else { 36. * u };
            let width = label.measure(p.ctx(), &row.value).x.min(most);
            let place = cell(right - width - 1., right);
            label.paint(p, place, Align2::RIGHT_CENTER, &row.value);
            right -= width + gap;
        }
        if let Some([low, high]) = row.stars {
            let mut both = vec![low];
            if format!("{low:.2}") != format!("{high:.2}") {
                both.push(high);
            }
            let text = |stars: f64| format!("★ {stars:.2}");
            for (i, &stars) in both.iter().enumerate().rev() {
                right -= pill_width(p.ctx(), u, &text(stars), 1.5);
                let (fill, ink) = (star_color(stars), star_ink(stars));
                pill(&faded, pos2(right, middle), u, &text(stars), 1.5, fill, ink);
                if i > 0 {
                    let label = Label::new(1.4 * u, SECONDARY);
                    let at = pos2(right - 1. * u, middle);
                    label.at(&faded, at, Align2::CENTER_CENTER, "–");
                    right -= 2. * u;
                }
            }
            right -= gap;
        }
        let small = Label::new(1.35 * u, CHIP).weight(800);
        for code in row.chips.iter().rev() {
            let width = (small.measure(p.ctx(), code).x + 1.4 * u).max(3.8 * u);
            if right - width < start + 12. * u {
                break;
            }
            let chip =
                Rect::from_min_size(pos2(right - width, middle - 1.1 * u), vec2(width, 2.2 * u));
            Panel::new(mod_picker::color(code))
                .rounded(0.6 * u)
                .slanted()
                .paint(&faded, Region::new(chip));
            small.at(&faded, chip.center(), Align2::CENTER_CENTER, code);
            right -= width + 0.5 * u;
        }
        if !row.chips.is_empty() {
            right -= gap - 0.5 * u;
        }

        let name = Label::new(1.75 * u, TEXT).bold();
        let end = self
            .text(&faded, name, cell(start, right), &row.name)
            .right()
            + 1.2 * u;
        let (note, ink) = match error {
            Some(error) => (error, ARMED),
            None => (&row.note[..], SECONDARY),
        };
        if end < right - 2. * u {
            self.text(p, Label::new(1.5 * u, ink), cell(end, right), note);
        }
    }

    /// With the letters that matched in gold.
    fn text(&self, p: &egui::Painter, label: Label, region: Region, text: &str) -> Rect {
        let parts = matched(text, self.marked);
        if parts.is_empty() {
            return label.paint(p, region, Align2::LEFT_CENTER, text);
        }
        let gold = label.ink(GOLD);
        let left = region.rect.left();
        let x = |at: usize| left + label.measure(p.ctx(), &text[..at]).x;
        let part = |from: f32, to: f32, label: Label| {
            let clip = region.rect.with_min_x(from).with_max_x(to);
            let p = p.with_clip_rect(p.clip_rect().intersect(clip));
            label.paint(&p, region, Align2::LEFT_CENTER, text)
        };
        // The same line each time, seen through one window after the other.
        let mut from = region.rect.left() - 1.;
        for found in parts {
            let (start, end) = (x(found.start), x(found.end));
            if start > region.rect.right() {
                break;
            }
            if start > from {
                part(from, start, label);
            }
            let bounds = part(start, end, gold);
            let end = end.min(region.rect.right());
            let y = region.rect.center().y + label.line_height() * 0.42;
            let under = Rect::from_min_max(
                pos2(start, y),
                pos2(end, y + (label.line_height() * 0.07).max(1.)),
            );
            if bounds.is_positive() {
                p.rect_filled(under, 0., GOLD);
            }
            from = end;
        }
        if from < region.rect.right() {
            part(from, region.rect.right() + 1., label);
        }
        let width = label.measure(p.ctx(), text).x.min(region.rect.width());
        region.rect.with_max_x(left + width)
    }

    fn icon(&mut self, p: &egui::Painter, at: Pos2, icon: Icon) {
        let u = self.u;
        match icon {
            Icon::Drawing(drawing) => drawing.paint(p, at, 2.2 * u, ICON, 0.),
            Icon::Grade(grade) => grade_pill(p, at - vec2(1.8 * u, 0.), u, grade),
            Icon::Map(row) => {
                let shape = Panel::new(CONTROL).rounded(0.5 * u);
                let map = self.maps.get(row);
                let cover = map.and_then(|map| self.covers.get(p.ctx(), &map.catalogue));
                let shape = match cover {
                    Some(cover) => shape.picture(Cover {
                        texture: cover.texture,
                        size: cover.size,
                        tint: Gradient::vertical(Color32::WHITE, Color32::WHITE),
                    }),
                    None => shape,
                };
                let rect = Rect::from_center_size(at, vec2(5.6, 3.4) * u);
                shape.paint(p, Region::new(rect));
            }
        }
    }
}

/// Each line over the whole time, with its highest point.
fn draw_graph(p: &egui::Painter, area: Rect, u: f32, graph: &Graph) {
    for (i, ((name, line), color)) in graph.lines.iter().zip(LINES).enumerate() {
        let top = area.top() + i as f32 * LINE * u;
        let rect = Rect::from_min_max(
            pos2(area.left() + 2.4 * u, top + 3. * u),
            pos2(area.right() - 2.4 * u, top + (LINE - 0.6) * u),
        );
        let peak = line.iter().copied().fold(0., f64::max);
        let name = fill(
            "find.peak",
            &[("name", name), ("value", &format!("{peak:.1}"))],
        );
        let at = pos2(rect.left(), top + 1.7 * u);
        Label::new(1.5 * u, color)
            .bold()
            .at(p, at, Align2::LEFT_CENTER, &name);
        let seconds = (line.len() as f64 * graph.step) as u64;
        let time = format!("{}:{:02}", seconds / 60, seconds % 60);
        let at = pos2(rect.right(), top + 1.7 * u);
        Label::new(1.4 * u, SECONDARY)
            .tabular()
            .at(p, at, Align2::RIGHT_CENTER, &time);
        // Never more points than the screen can show.
        let step = (line.len() as f32 / rect.width().max(1.)).ceil().max(1.) as usize;
        let last = line.len().max(2) - 1;
        let points = line
            .chunks(step)
            .enumerate()
            .map(|(at, part)| {
                let value = part.iter().copied().fold(0., f64::max);
                pos2(
                    rect.left() + rect.width() * (at * step) as f32 / last as f32,
                    rect.bottom() - rect.height() * (value / peak.max(0.01)) as f32,
                )
            })
            .collect();
        p.hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(1_f32, Color32::from_white_alpha(31)),
        );
        p.add(Shape::line(points, Stroke::new(0.18 * u, color)));
    }
}
