//! The settings that matter right before a play, or during a pause.
//! Based on PlayerSettingsGroup and BeatmapOffsetControl (ppy, MIT).
use crate::song_select::modern::draw::white;
use egui::{Align2, Color32, Id, Rect, Sense, Ui, UiBuilder, pos2, vec2};
use ritsu_contracts::{Settings, run::Clicks};
use ritsu_framework::ui::{
    Label, Panel, Region,
    colors::*,
    drawing,
    kit::{Button, Kind, Scroll, Select, Slider, Switch},
    motion, press_with,
};
use ritsu_lang::{fill, tr};

const PAD: f32 = 1.6;
const GAP: f32 = 1.6;
const HEAD: f32 = 4.4;
const FACE: Color32 = Color32::from_rgba_premultiplied(15, 14, 20, 153);

/// The offset of one beatmap.
pub(crate) struct Offset<'a> {
    pub value: &'a mut i32,
    /// Of the last play, to set it.
    pub clicks: Option<&'a Clicks>,
    pub most: i32,
    /// It cannot change now.
    pub locked: bool,
}

pub(crate) struct Quick<'a> {
    pub settings: &'a mut Settings,
    /// Names, and the one in use.
    pub skins: Option<(&'a [String], usize)>,
    pub offset: Option<Offset<'a>>,
    pub input: bool,
}

#[derive(Default)]
pub(crate) struct Answer {
    pub skin: Option<usize>,
    /// The pointer is on what changes the picture.
    pub visual: bool,
    /// Something is being set.
    pub busy: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Group {
    Visual,
    Audio,
    Input,
}

/// The offset that would have put the last clicks on time.
fn wanted(clicks: &Clicks, most: i32) -> i32 {
    let ms = f64::from(clicks.offset) + clicks.mean_ms;
    (ms.round() as i32).clamp(-most, most)
}

fn note_lines(ui: &Ui, u: f32, width: f32, offset: &Offset) -> Vec<String> {
    let text = if offset.locked {
        tr("quick.locked")
    } else if *offset.value > 0 {
        tr("quick.later")
    } else if *offset.value < 0 {
        tr("quick.earlier")
    } else {
        return vec![];
    };
    Label::new(1.4 * u, SECONDARY).lines(ui.ctx(), text, width)
}

impl Quick<'_> {
    fn height(&self, ui: &Ui, group: Group, u: f32, width: f32) -> f32 {
        let rows = match group {
            Group::Visual => {
                let skin = if self.skins.is_some() { 4.6 } else { 0. };
                skin + 5. * 3. + 3.9
            }
            Group::Audio => {
                let offset = self.offset.as_ref().map_or(0., |offset| {
                    let lines = note_lines(ui, u, width - 2. * PAD * u, offset).len();
                    let last = if offset.clicks.is_some() { 14.6 } else { 0. };
                    5. + 1.8 * lines as f32 + last
                });
                3.9 + 5. + offset
            }
            Group::Input => 3.9,
        };
        (rows + 1.) * u
    }

    /// Every group that fits in the area, the others with the wheel.
    pub fn show(mut self, ui: &mut Ui, id: Id, area: Rect, u: f32) -> Answer {
        let ctx = ui.ctx().clone();
        let mut answer = Answer::default();
        let groups = [
            (Group::Visual, tr("quick.visual"), true),
            (Group::Audio, tr("quick.audio"), true),
            (Group::Input, tr("quick.input"), self.input),
        ];
        let groups = groups.into_iter().filter(|g| g.2);
        let mut rows = vec![];
        let mut total = 0.;
        for (group, name, _) in groups {
            let shut = id.with(("shut", group as u8));
            let open = !ctx.data(|d| d.get_temp::<bool>(shut)).unwrap_or(false);
            let shown = motion::toggle(&ctx, shut.with("open"), open, 0.15);
            let body = self.height(ui, group, u, area.width()) * shown;
            rows.push((group, name, shut, open, total, body));
            total += HEAD * u + body + GAP * u;
        }
        total -= GAP * u;
        let mut scroll = Scroll::load(ui, id);
        scroll.update(ui, id, area, total, u);
        let clip = area.expand(0.3 * u).intersect(ui.clip_rect());
        for (group, name, shut, open, top, body) in rows {
            let top = area.top() + top - scroll.offset();
            let size = vec2(area.width(), HEAD * u + body);
            let face = Rect::from_min_size(pos2(area.left(), top), size);
            if !face.intersects(clip) {
                continue;
            }
            let mut ui = ui.new_child(UiBuilder::new().max_rect(face));
            ui.set_clip_rect(clip);
            let over = ui.rect_contains_pointer(face.intersect(clip));
            answer.visual |= over && group == Group::Visual;
            let light = motion::toggle(&ctx, shut.with("over"), over, 0.2);
            Panel::new(FACE.lerp_to_gamma(BACKGROUND, light))
                .rounded(0.8 * u)
                .paint(ui.painter(), Region::new(face));
            self.head(&ui, face, u, name, shut, open);
            if body <= 0. {
                continue;
            }
            ui.set_clip_rect(clip.intersect(face));
            let rows = face.with_min_y(face.top() + HEAD * u);
            match group {
                Group::Visual => self.visual(&mut ui, id, rows, u, &mut answer),
                Group::Audio => self.audio(&mut ui, id, rows, u),
                Group::Input => {
                    let row = rows.with_max_y(rows.top() + 3.9 * u);
                    let on = &mut self.settings.mouse_buttons;
                    toggle(&ui, id, row, u, tr("set.clicks.name"), on);
                }
            }
        }
        scroll.save(ui, id);
        let held = ctx.input(|i| i.pointer.any_down());
        let focus = ctx.memory(|m| m.focused()).is_some() && ritsu_framework::ui::keyboard(&ctx);
        answer.busy = ui.rect_contains_pointer(area) && held || focus || Select::is_open(&ctx);
        answer
    }

    fn head(&self, ui: &Ui, face: Rect, u: f32, name: &str, shut: Id, open: bool) {
        let area = face.with_max_y(face.top() + HEAD * u);
        let shape = Panel::new(FACE).rounded(0.8 * u);
        let hit = press_with(ui, shut, &shape, area, Sense::click());
        if hit.clicked {
            ui.data_mut(|d| d.insert_temp(shut, open));
        }
        let p = ui.painter();
        let inner = Region::new(area).pad_xy(PAD * u, 0.);
        Label::new(1.7 * u, TEXT)
            .weight(800)
            .paint(p, inner, Align2::LEFT_CENTER, name);
        let turn = motion::toggle(ui.ctx(), shut.with("turn"), !open, 0.15);
        let at = pos2(inner.rect.right() - 0.9 * u, area.center().y);
        let ink = SECONDARY.lerp_to_gamma(TEXT, hit.hover);
        // The arrow of Back, turned.
        let angle = -std::f32::consts::FRAC_PI_2 * (1. + turn);
        drawing::BACK.paint(p, at, 1.8 * u, ink, angle);
        hit.ring(p, shape, area, u);
    }

    fn visual(&mut self, ui: &mut Ui, id: Id, rows: Rect, u: f32, answer: &mut Answer) {
        let mut y = rows.top();
        if let Some((names, current)) = self.skins {
            let row = Rect::from_min_size(pos2(rows.left(), y), vec2(rows.width(), 4.2 * u));
            let inner = Region::new(row).pad_xy(PAD * u, 0.);
            let name = Label::new(1.6 * u, TEXT).paint(
                ui.painter(),
                inner,
                Align2::LEFT_CENTER,
                tr("set.part.skin.name"),
            );
            let left = (inner.rect.right() - 20. * u).max(name.right() + u);
            let field = inner.rect.with_min_x(left).shrink2(vec2(0., 0.4 * u));
            let names: Vec<_> = names.iter().map(String::as_str).collect();
            let mut row = current;
            let list = Select::new(&names).search(tr("set.skin.search"), tr("set.skin.none"));
            if list.show(ui, id.with("skin"), field, u, &mut row) && row != current {
                answer.skin = Some(row);
            }
            y += 4.6 * u;
        }
        let usual = Settings::default();
        let s = &mut *self.settings;
        let row = |y: f32, height: f32| {
            Rect::from_min_size(pos2(rows.left(), y), vec2(rows.width(), height * u))
        };
        percent(
            ui,
            id,
            row(y, 5.),
            u,
            tr("set.dim.name"),
            &mut s.dim,
            usual.dim,
        );
        y += 5. * u;
        percent(
            ui,
            id,
            row(y, 5.),
            u,
            tr("set.blur.name"),
            &mut s.blur,
            usual.blur,
        );
        y += 5. * u;
        let colours = tr("set.colours.name");
        toggle(ui, id, row(y, 3.9), u, colours, &mut s.beatmap_colours);
        y += 3.9 * u;
        let mut child = ui.new_child(UiBuilder::new().max_rect(row(y, 5.)));
        if !s.beatmap_colours {
            child.disable();
        }
        let value = &mut s.combo_normalisation;
        let normal = usual.combo_normalisation;
        percent(
            &child,
            id,
            row(y, 5.),
            u,
            tr("set.normalisation.name"),
            value,
            normal,
        );
    }

    fn audio(&mut self, ui: &mut Ui, id: Id, rows: Rect, u: f32) {
        let usual = Settings::default();
        let s = &mut *self.settings;
        let mut y = rows.top();
        let row = |y: f32, height: f32| {
            Rect::from_min_size(pos2(rows.left(), y), vec2(rows.width(), height * u))
        };
        let name = tr("set.map_hitsounds.name");
        toggle(ui, id, row(y, 3.9), u, name, &mut s.beatmap_hitsounds);
        y += 3.9 * u;
        let volume = &mut s.hitsound_volume;
        percent(
            ui,
            id,
            row(y, 5.),
            u,
            tr("set.hitsound.name"),
            volume,
            usual.hitsound_volume,
        );
        y += 5. * u;
        let Some(offset) = &mut self.offset else {
            return;
        };
        let place = row(y, 5.);
        let mut child = ui.new_child(UiBuilder::new().max_rect(place));
        if offset.locked {
            child.disable();
        }
        let name = tr("quick.offset");
        let right = named(&child, place, u, name);
        let most = f64::from(offset.most);
        let mut value = f64::from(*offset.value);
        let slider = Slider::new(name, -most, most, 1.).suffix(" ms").usual(0.);
        if slider
            .within(right)
            .show(&child, id.with("offset"), place, u, &mut value)
        {
            *offset.value = value.round() as i32;
        }
        y += 5. * u;
        let width = rows.width() - 2. * PAD * u;
        for line in note_lines(ui, u, width, offset) {
            let at = pos2(rows.left() + PAD * u, y + 0.7 * u);
            let label = Label::new(1.4 * u, SECONDARY);
            label.at(ui.painter(), at, Align2::LEFT_CENTER, &line);
            y += 1.8 * u;
        }
        if let Some(clicks) = offset.clicks {
            let area = row(y, 14.6).shrink2(vec2(PAD * u, 0.));
            if last(ui, id, area, u, clicks, offset) {
                *offset.value = wanted(clicks, offset.most);
            }
        }
    }
}

/// The clicks of the last play. True when the offset follows them.
fn last(ui: &Ui, id: Id, area: Rect, u: f32, clicks: &Clicks, offset: &Offset) -> bool {
    let p = ui.painter();
    let line = egui::Stroke::new((0.1 * u).max(1.), white(20));
    p.hline(area.x_range(), area.top() + 0.6 * u, line);
    let soft = Label::new(1.3 * u, SECONDARY);
    let at = area.left_top() + vec2(0., 2.3 * u);
    soft.at(p, at, Align2::LEFT_CENTER, tr("quick.previous"));
    let graph = area
        .with_min_y(area.top() + 3.4 * u)
        .with_max_y(area.top() + 8.4 * u);
    let step = graph.width() / clicks.bars.len() as f32;
    for (i, &high) in clicks.bars.iter().enumerate() {
        let top = graph.bottom() - graph.height() * high.max(0.03);
        let left = graph.left() + step * i as f32;
        let bar = Rect::from_min_max(pos2(left + 0.1 * u, top), {
            pos2(left + step - 0.1 * u, graph.bottom())
        });
        Panel::new(BLUE)
            .corners([0.2 * u, 0.2 * u, 0., 0.])
            .paint(p, Region::new(bar));
    }
    let middle = egui::Stroke::new((0.2 * u).max(1.), Color32::WHITE);
    p.vline(graph.center().x, graph.y_range(), middle);
    let ms = format!("{:.1}", clicks.mean_ms.abs());
    let text = if clicks.mean_ms < 0. {
        "quick.early"
    } else {
        "quick.late"
    };
    let at = pos2(area.left(), graph.bottom() + 1.3 * u);
    let label = Label::new(1.5 * u, TEXT);
    label.at(p, at, Align2::LEFT_CENTER, &fill(text, &[("n", &ms)]));
    let done = *offset.value == wanted(clicks, offset.most);
    let name = if done {
        tr("quick.calibrated")
    } else {
        tr("quick.calibrate")
    };
    let button = area
        .with_min_y(graph.bottom() + 2.6 * u)
        .with_max_y(graph.bottom() + 6. * u);
    Button::new(name, Kind::Normal)
        .enabled(!done && !offset.locked)
        .show(ui, id.with("calibrate"), button, u)
        .clicked
}

fn named(ui: &Ui, row: Rect, u: f32, name: &str) -> f32 {
    let line = Rect::from_min_size(row.min + vec2(PAD, 0.5) * u, vec2(0., 2.8 * u))
        .with_max_x(row.right() - 7. * u);
    let label = Label::new(1.6 * u, TEXT);
    let p = ui.painter();
    label
        .paint(p, Region::new(line), Align2::LEFT_CENTER, name)
        .right()
}

fn percent(ui: &Ui, id: Id, row: Rect, u: f32, name: &str, value: &mut f32, usual: f32) {
    let right = named(ui, row, u, name);
    let mut shown = f64::from(*value);
    let slider = Slider::new(name, 0., 1., 0.01).percent();
    let slider = slider.usual(f64::from(usual)).within(right);
    if slider.show(ui, id.with(name), row, u, &mut shown) {
        *value = shown as f32;
    }
}

fn toggle(ui: &Ui, id: Id, row: Rect, u: f32, name: &str, value: &mut bool) {
    let inner = Region::new(row).pad_xy(PAD * u, 0.);
    let text = Region::new(inner.rect.with_max_x(inner.rect.right() - 5.8 * u));
    Label::new(1.6 * u, TEXT).paint(ui.painter(), text, Align2::LEFT_CENTER, name);
    Switch::within().show(ui, id.with(name), row, u, value);
}
