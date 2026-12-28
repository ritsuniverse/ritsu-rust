//! Edits the screen in place: its parts get a frame, and a box says what the
//! chosen one can change. Everything is saved as it is done.
use super::{Host, Pane, Seen, parts, row};
use crate::{arrange, bench, theme::*};
use egui::{
    Align2, Area, Color32, Context, CursorIcon, Id, Key, Order, Pos2, Rect, Sense, Ui, UiBuilder,
    pos2, vec2,
};
use ritsu_contracts::interface::Slot;
use ritsu_framework::ui::{
    Grid, Label, Panel, Region, drawing,
    kit::{self, Button, Kind as Tone, Menu, Scroll, Select, Slider},
    press,
    spot::{self, Form},
};
use ritsu_lang::{fill, tr};

const FACE: Color32 = Color32::from_rgb(35, 33, 47);
/// Of the box, for one part and for the options of the screen.
const WIDTH: [f32; 2] = [40., 46.];
const TITLE: f32 = 4.8;

enum Hold {
    Move([f32; 2], Pos2),
    Size(f32, Pos2),
    /// The box, from the corner of it.
    Panel(egui::Vec2),
}

pub(super) struct Edit {
    /// The parts of the screen, as they were drawn this frame.
    pub seen: Vec<arrange::Seen>,
    chosen: Option<Slot>,
    /// The options of the screen, when nothing is chosen.
    list: bool,
    hold: Option<(Hold, bool)>,
    tall: f32,
    /// Where the box went when the part was chosen.
    side: Option<bool>,
}
impl Default for Edit {
    fn default() -> Self {
        Self {
            seen: vec![],
            chosen: None,
            list: true,
            hold: None,
            tall: 0.,
            side: None,
        }
    }
}

impl Edit {
    pub fn choose(&mut self, slot: Option<Slot>) {
        self.chosen = slot;
        self.side = None;
        self.hold = None;
    }
    pub fn chosen(&self) -> Option<Slot> {
        self.chosen
    }

    /// The largest first, so that what is inside it can be taken.
    fn parts(&self, host: &Host, on: Seen, screen: Rect) -> Vec<(Slot, Rect)> {
        let mut all: Vec<_> = self
            .seen
            .iter()
            .filter(|seen| seen.shown && parts::here(host, on, seen.slot))
            .map(|seen| (seen.slot, seen.rect.intersect(screen.shrink(2.))))
            .filter(|(_, rect)| rect.width() > 4. && rect.height() > 4.)
            .collect();
        all.sort_by(|a, b| b.1.area().total_cmp(&a.1.area()));
        all
    }

    /// Whether the player is done.
    pub fn show(&mut self, ctx: &Context, host: &mut Host) -> bool {
        let on = host.behind.unwrap_or(Seen::Select);
        let before = host.now.hud_look();
        let screen = ctx.screen_rect();
        let u = Grid::new(screen).unit;
        let mut done = false;
        let layer = Id::new("edit-in-place");
        Area::new(layer)
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .constrain(false)
            .default_size(screen.size())
            .fade_in(false)
            .sense(Sense::hover())
            .show(ctx, |ui| {
                ui.set_min_size(screen.size());
                ui.set_clip_rect(screen);
                let veil = Color32::from_rgba_unmultiplied(11, 10, 18, 48);
                ui.painter().rect_filled(screen, 0., veil);
                let all = self.parts(host, on, screen);
                if self
                    .chosen
                    .is_some_and(|slot| !all.iter().any(|p| p.0 == slot))
                {
                    self.choose(None);
                }
                self.frames(ui, host, &all, u);
                self.panel(ui, host, on, &all, u);
                done = self.bar(ui, host, on, u);
            });
        let free = !Select::is_open(ctx) && !Menu::is_open(ctx) && !ctx.wants_keyboard_input();
        if free && let Some(slot) = self.chosen {
            let by = parts::arrows(ctx, 3., 14.);
            if by != egui::Vec2::ZERO && !slot.pinned() {
                parts::change(&mut host.now.interface, slot, |place| {
                    place.offset = [place.offset[0] + by.x, place.offset[1] + by.y];
                });
            }
        }
        if free && ritsu_framework::ui::escape(ctx, layer) {
            if self.chosen.is_some() {
                self.choose(None);
            } else {
                done = true;
            }
        }
        if on == Seen::Play {
            host.now.own_hud_look(before);
        }
        done || free && super::shortcuts::consume(ctx, super::shortcuts::Command::EditInterface)
    }

    fn frames(&mut self, ui: &Ui, host: &mut Host, all: &[(Slot, Rect)], u: f32) {
        let ctx = ui.ctx();
        let p = ui.painter();
        let held = self.hold.is_some();
        let pointer = ctx.pointer_latest_pos();
        // Everything of the screen behind waits.
        let empty = ui.interact(
            ui.max_rect(),
            Id::new("edit-behind"),
            Sense::click_and_drag(),
        );
        if empty.clicked() {
            self.choose(None);
        }
        for (i, &(slot, rect)) in all.iter().enumerate() {
            let hit = ui.interact(rect, Id::new(("edit-part", slot)), Sense::click_and_drag());
            let on = self.chosen == Some(slot);
            let over = !on && !held && (hit.hovered() || hit.has_focus());
            if hit.hovered() && !slot.pinned() {
                ctx.set_cursor_icon(CursorIcon::Move);
            }
            if (hit.is_pointer_button_down_on() && !held || hit.clicked()) && !on {
                self.choose(Some(slot));
            }
            if hit.drag_started()
                && !slot.pinned()
                && let Some(at) = ctx.input(|i| i.pointer.press_origin())
            {
                let place = host.now.interface.placement(slot);
                self.hold = Some((Hold::Move(place.offset, at), false));
            }
            bench::frame(p, rect, u, on, over);
            bench::tag(p, rect, parts::name(slot), u, on, over);
            if i == 0 || rect.width() > 20. * u {
                spot::mark(ctx, "edit.part", rect, Form::Upright);
            }
        }
        let Some(slot) = self.chosen else { return };
        let Some(&(_, rect)) = all.iter().find(|part| part.0 == slot) else {
            return;
        };
        let place = host.now.interface.placement(slot);
        let hit = bench::knob(ui, Id::new("edit-size"), rect.max, ui.max_rect(), u);
        if hit.drag_started()
            && let Some(at) = ctx.input(|i| i.pointer.press_origin())
        {
            self.hold = Some((Hold::Size(place.scale, at), true));
        }
        let free = ctx.input(|i| i.modifiers.alt);
        let down = ctx.input(|i| i.pointer.primary_down());
        match (&mut self.hold, pointer) {
            (Some((Hold::Move(start, from), gone)), Some(at)) if down => {
                // A click that shakes moves nothing.
                *gone |= at.distance(*from) >= 0.6 * u;
                if *gone {
                    let unit = parts::unit(ui.max_rect());
                    let to = parts::dragged(*start, at - *from, unit, free);
                    parts::change(&mut host.now.interface, slot, |place| place.offset = to);
                }
            }
            (Some((Hold::Size(start, from), _)), Some(at)) if down => {
                let scale = parts::resized(*start, rect.center(), *from, at, free);
                parts::change(&mut host.now.interface, slot, |place| place.scale = scale);
            }
            (Some((Hold::Panel(_), _)), _) if down => {}
            _ => self.hold = None,
        }
    }

    /// What can be done with the whole screen.
    fn bar(&mut self, ui: &Ui, host: &mut Host, on: Seen, u: f32) -> bool {
        let ctx = ui.ctx();
        let moves = on.page().is_some();
        let title = fill("edit.editing", &[("name", &on.title())]);
        let bold = Label::new(1.6 * u, TEXT).bold();
        let note = Label::new(1.6 * u, SECONDARY);
        let hint = if moves { tr("edit.hint") } else { "" };
        #[derive(Clone, Copy, PartialEq)]
        enum Do {
            List,
            Reset,
            Workshop,
            Done,
        }
        let mut all = vec![];
        if !parts::options(host, on, None).is_empty() {
            all.push((Do::List, tr("edit.settings")));
        }
        all.push((Do::Reset, tr("edit.reset_screen")));
        if moves && host.can_workshop {
            all.push((Do::Workshop, tr("set.workshops.interface")));
        }
        all.push((Do::Done, tr("edit.done")));
        let label = Label::new(1.7 * u, TEXT).bold();
        let widths: Vec<_> = all
            .iter()
            .map(|(_, name)| label.measure(ctx, name).x + 3.2 * u)
            .collect();
        let gap = 1.2 * u;
        let hint_width = if hint.is_empty() {
            0.
        } else {
            note.measure(ctx, hint).x + gap
        };
        let buttons = widths.iter().sum::<f32>() + gap * all.len() as f32 + 3.6 * u;
        let whole = |hint: f32| bold.measure(ctx, &title).x + gap + hint + buttons + 3.2 * u;
        // On a narrow window the hint goes first.
        let shown = whole(hint_width) < ui.max_rect().width() - 2. * u;
        let width = whole(if shown { hint_width } else { 0. });
        let screen = ui.max_rect();
        let area = Rect::from_min_size(
            pos2(screen.center().x - width * 0.5, screen.top() + 0.8 * u),
            vec2(width, 5.2 * u),
        );
        ui.interact(area, Id::new("edit-bar"), Sense::click_and_drag());
        Panel::new(FACE)
            .rounded(u)
            .shadow(vec2(0., 0.6 * u), 2.4 * u, Color32::from_black_alpha(150))
            .paint(ui.painter(), Region::new(area));
        let y = area.center().y;
        let mut x = area.left() + 2. * u;
        let left = Align2::LEFT_CENTER;
        x = bold.at(ui.painter(), pos2(x, y), left, &title).right() + gap;
        if shown && !hint.is_empty() {
            x = note.at(ui.painter(), pos2(x, y), left, hint).right() + gap;
        }
        let mut done = false;
        for ((what, name), width) in all.into_iter().zip(widths) {
            let cell = Rect::from_min_size(pos2(x, y - 1.7 * u), vec2(width, 3.4 * u));
            x += width + gap;
            let tone = if what == Do::Done {
                Tone::Primary
            } else {
                Tone::Normal
            };
            let mut button = Button::new(name, tone);
            if what == Do::List && self.list && self.chosen.is_none() {
                button = button.color(LILAC, Color32::from_rgb(29, 24, 48));
            }
            let hit = button.show(ui, Id::new(("edit-bar", name)), cell, u);
            let mark = match what {
                Do::Reset => Some("edit.reset"),
                Do::Workshop => Some("edit.workshop"),
                Do::Done => Some("edit.done"),
                Do::List => None,
            };
            if let Some(mark) = mark {
                spot::mark(ctx, mark, cell, Form::Upright);
            }
            if !hit.clicked {
                continue;
            }
            match what {
                Do::List => {
                    self.list = self.chosen.is_some() || !self.list;
                    self.choose(None);
                }
                Do::Reset => {
                    parts::reset_all(host, on);
                    self.choose(None);
                }
                Do::Workshop => host.pane = Pane::Interface,
                Do::Done => done = true,
            }
        }
        let help = Rect::from_center_size(pos2(x + 1.6 * u, y), vec2(3.6, 3.6) * u);
        let shape = Panel::new(CONTROL).rounded(0.8 * u);
        let hit = press(ui, Id::new("edit-help"), &shape, help);
        if hit.hover > 0. {
            Panel::new(CONTROL.gamma_multiply(hit.hover))
                .rounded(0.8 * u)
                .paint(ui.painter(), Region::new(help));
        }
        drawing::HELP.paint(ui.painter(), help.center(), 2.1 * u, TEXT, 0.);
        kit::tip(ui, &hit, u, tr("guide.show"));
        if hit.clicked {
            crate::guide::ask(ctx);
        }
        done
    }

    /// Where the box is: at the right, or at the left when it hides less of
    /// the part there. Moved by hand, it stays where it was put.
    fn place(
        &mut self,
        host: &Host,
        part: Option<Rect>,
        screen: Rect,
        u: f32,
        size: egui::Vec2,
    ) -> Rect {
        let gap = 1.4 * u;
        let top = screen.top() + 7.6 * u;
        let limit = Rect::from_min_max(screen.min + vec2(gap, gap), screen.max - vec2(gap, gap));
        if let Some([x, y]) = host.now.edit_box {
            let most = (limit.max - size).max(limit.min);
            let at = screen.min + vec2(x, y) * screen.size();
            return Rect::from_min_size(at.clamp(limit.min, most), size);
        }
        let at = |left: bool| {
            let x = if left {
                limit.left()
            } else {
                limit.right() - size.x
            };
            Rect::from_min_size(pos2(x, top), size)
        };
        let left = *self.side.get_or_insert_with(|| {
            let hides = |left| part.map_or(0., |part| at(left).intersect(part).area().max(0.));
            let over = |left| part.is_some_and(|part| at(left).intersects(part));
            over(false) && (!over(true) || hides(true) < hides(false))
        });
        at(left)
    }

    fn panel(&mut self, ui: &mut Ui, host: &mut Host, on: Seen, all: &[(Slot, Rect)], u: f32) {
        let ctx = &ui.ctx().clone();
        let slot = self.chosen;
        let options = parts::options(host, on, slot);
        if slot.is_none() && (!self.list || options.is_empty()) {
            return;
        }
        let screen = ui.max_rect();
        let width = WIDTH[usize::from(slot.is_none())];
        let inner = width - 3.2;
        let shapes: Vec<_> = options
            .iter()
            .map(|item| row::shape(host, ctx, item, inner - 2.6, false))
            .collect();
        let sliders = slot.map_or(0, |slot| if slot.pinned() { 1 } else { 2 });
        let hides = matches!(slot, Some(Slot::Hud(..)));
        let buttons = if slot.is_some() {
            1 + usize::from(hides)
        } else {
            0
        };
        let mut content = 1.;
        content += shapes.iter().map(|s| s.height + 0.6).sum::<f32>();
        content += 6. * sliders as f32 + 4.4 * buttons as f32;
        let bar = slot == Some(Slot::TopBar);
        content += if bar { 7. } else { 0. };
        let most = (screen.height() - 9. * u) / u;
        let height = (TITLE + content + 1.).min(most);
        self.tall = height;
        let part = slot.and_then(|slot| all.iter().find(|part| part.0 == slot));
        let area = self.place(host, part.map(|p| p.1), screen, u, vec2(width, height) * u);
        spot::mark(ctx, "edit.box", area, Form::Upright);
        ui.interact(area, Id::new("edit-box"), Sense::click_and_drag());
        // It lets the part be seen while it goes under.
        let under = matches!(&self.hold, Some((Hold::Move(..) | Hold::Size(..), true)))
            && ctx.pointer_latest_pos().is_some_and(|at| area.contains(at));
        let mut ui = ui.new_child(UiBuilder::new().max_rect(area));
        ui.multiply_opacity(if under { 0.25 } else { 1. });
        let ui = &mut ui;
        Panel::new(FACE)
            .rounded(u)
            .shadow(vec2(0., 0.8 * u), 3. * u, Color32::from_black_alpha(180))
            .paint(ui.painter(), Region::new(area));

        let head = area.with_max_y(area.top() + TITLE * u);
        let hit = ui.interact(head, Id::new("edit-box-title"), Sense::click_and_drag());
        if hit.hovered() || hit.dragged() {
            ctx.set_cursor_icon(CursorIcon::Move);
            let light = Color32::from_rgb(44, 42, 59);
            Panel::new(light)
                .rounded(u)
                .paint(ui.painter(), Region::new(head));
        }
        if hit.double_clicked() {
            host.now.edit_box = None;
            self.side = None;
        }
        if hit.drag_started()
            && let Some(at) = ctx.input(|i| i.pointer.press_origin())
        {
            self.hold = Some((Hold::Panel(at - area.min), true));
        }
        if let (Some((Hold::Panel(by), _)), Some(at)) = (&self.hold, ctx.pointer_latest_pos()) {
            let to = (at - *by - screen.min) / screen.size();
            host.now.edit_box = Some([to.x.clamp(0., 1.), to.y.clamp(0., 1.)]);
        }
        let title = match slot {
            Some(slot) => parts::name(slot).to_owned(),
            None => fill("edit.screen_settings", &[("name", &on.title())]),
        };
        let at = head.left_center() + vec2(1.6 * u, 0.);
        let cell = Region::new(Rect::from_min_max(
            pos2(at.x, head.top()),
            pos2(head.right() - 4.6 * u, head.bottom()),
        ));
        let label = Label::new(2.1 * u, TEXT).bold();
        label.paint(ui.painter(), cell, Align2::LEFT_CENTER, &title);
        let cross = Rect::from_center_size(
            pos2(head.right() - 2.6 * u, head.center().y),
            vec2(3.4, 3.4) * u,
        );
        let shape = Panel::new(CONTROL).rounded(0.6 * u);
        let hit = press(ui, Id::new("edit-box-close"), &shape, cross);
        if hit.hover > 0. {
            Panel::new(CONTROL.gamma_multiply(hit.hover))
                .rounded(0.6 * u)
                .paint(ui.painter(), Region::new(cross));
        }
        drawing::CROSS.paint(ui.painter(), cross.center(), 1.8 * u, TEXT, 0.);
        if hit.clicked {
            self.choose(None);
            self.list = false;
            return;
        }

        let body = Rect::from_min_max(
            pos2(area.left() + 1.6 * u, head.bottom()),
            pos2(area.right() - 1.6 * u, area.bottom() - 0.6 * u),
        );
        let id = Id::new(("edit-box-scroll", slot));
        let mut scroll = Scroll::load(ui, id);
        scroll.update(ui, id, body, content * u, u);
        let mut inside = ui.new_child(UiBuilder::new().max_rect(body));
        inside.set_clip_rect(body.expand2(vec2(1.4 * u, 0.)));
        let ui = &mut inside;
        let mut y = body.top() + 0.6 * u - scroll.offset();
        let mut line = |high: f32, short: f32| {
            let rect = Rect::from_min_size(
                pos2(body.left(), y),
                vec2(body.width() - short * u, high * u),
            );
            y += (high + 0.6) * u;
            rect
        };
        for (item, shape) in options.iter().zip(&shapes) {
            let rect = line(shape.height, 2.6);
            let look = row::Look {
                u,
                words: &[],
                lit: 0.,
            };
            row::draw(host, ui, item, rect, shape, &look);
        }
        if let Some(slot) = slot {
            if bar {
                super::bar::order(ui, line(6.4, 0.), u, &mut host.now.interface);
            }
            let place = host.now.interface.placement(slot);
            let mut scale = f64::from(place.scale);
            let slider = Slider::new(tr("edit.scale"), 0.5, 2., 0.01)
                .percent()
                .usual(1.);
            if slider.show(
                ui,
                Id::new(("edit-scale", slot)),
                line(5.4, 0.),
                u,
                &mut scale,
            ) {
                parts::change(&mut host.now.interface, slot, |p| p.scale = scale as f32);
            }
            if !slot.pinned() {
                let mut opacity = f64::from(place.opacity);
                let slider = Slider::new(tr("edit.opacity"), 0., 1., 0.01)
                    .percent()
                    .usual(1.);
                let id = Id::new(("edit-opacity", slot));
                if slider.show(ui, id, line(5.4, 0.), u, &mut opacity) {
                    parts::change(&mut host.now.interface, slot, |p| {
                        p.opacity = opacity as f32
                    });
                }
            }
            if hides {
                let hide = Button::new(tr("edit.hide"), Tone::Normal);
                if hide
                    .show(ui, Id::new("edit-hide"), line(3.8, 0.), u)
                    .clicked
                {
                    parts::hide(host, slot);
                    self.choose(None);
                    self.list = true;
                }
            }
            let reset = Button::new(tr("edit.reset_part"), Tone::Normal);
            if reset
                .show(ui, Id::new("edit-reset"), line(3.8, 0.), u)
                .clicked
            {
                parts::reset(host, on, slot);
            }
        }
        scroll.save(ui, id);
        let delete = ctx.input(|i| i.key_pressed(Key::Delete)) && !ctx.wants_keyboard_input();
        if delete
            && ctx.memory(|m| m.focused()).is_none()
            && let Some(slot) = self.chosen.filter(|slot| matches!(slot, Slot::Hud(..)))
        {
            parts::hide(host, slot);
        }
    }
}
