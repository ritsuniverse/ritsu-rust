//! The list behind the bell and the cards in the corner.
use super::{About, Card, Follow, Notice, OUT, Running, Toast};
use crate::{
    media::player::{action, panel, wide},
    theme::*,
};
use egui::{
    Align2, Area, Color32, Context, Id, Key, Modifiers, Order, Pos2, Rect, Sense, Ui, pos2, vec2,
};
use ritsu_contracts::{catalogue::UNREACHABLE, profiles::advice::Advice};
use ritsu_framework::ui::{
    Label, Panel, Region, cue,
    drawing::{self, Drawing},
    kit::{self, Scroll},
    motion, press_with,
};
use ritsu_lang::{count, fill, tr};
use std::borrow::Cow;

/// In units, like every measure here.
const WIDTH: f32 = 44.;
const TOAST: f32 = 40.;
const MARGIN: f32 = 1.2;
const HEAD: f32 = 4.8;
const GROUP: f32 = 3.4;
const GAP: f32 = 0.6;
const END: f32 = 1.4;
/// Where the texts of a card start and what they leave on the right.
const TEXTS: f32 = 4.8;
const RIGHT: f32 = 4.4;
const TITLE: f32 = 2.2;
const DETAIL: f32 = 1.9;
const BUTTON: f32 = 3.4;
/// Only transient toasts have a line limit.
const LINES: usize = 4;

/// What a card shows, in the words of the player.
struct Face {
    icon: Drawing,
    ink: Color32,
    title: String,
    detail: String,
    done: Option<f32>,
    /// Text of the button, and whether it is the expected answer.
    button_only: bool,
    button: Option<(Cow<'static, str>, bool)>,
    side: String,
    new: bool,
    /// What the cross does, without a cross for a passing word.
    cross: Option<&'static str>,
}

#[derive(Clone, Copy, PartialEq)]
enum Touch {
    None,
    Follow,
    Remove,
}

fn names<'a>(titles: impl Iterator<Item = &'a str>) -> String {
    titles.collect::<Vec<_>>().join(", ")
}

impl Face {
    fn said(text: &str) -> Self {
        Self {
            icon: drawing::BELL,
            ink: LILAC,
            title: text.into(),
            detail: String::new(),
            done: None,
            button_only: false,
            button: None,
            side: String::new(),
            new: false,
            cross: None,
        }
    }
    fn notice(notice: &Notice, home: bool) -> Self {
        let mut face = Self::said("");
        match &notice.about {
            About::Message(text) => face.title.clone_from(text),
            About::Problem(text) => {
                face.title.clone_from(text);
                face.icon = drawing::WARNING;
                face.ink = RED;
            }
            About::Ready {
                sets,
                downloaded,
                into,
            } => {
                let several = if *downloaded {
                    "notice.downloads"
                } else {
                    "notice.imports"
                };
                face.icon = drawing::DOWNLOAD;
                if let [(_, title)] = sets.as_slice() {
                    let title: &[(&str, &dyn std::fmt::Display)] = &[("title", title)];
                    face.title = if *downloaded {
                        fill("notice.downloaded", title)
                    } else {
                        fill("notice.imported", title)
                    };
                    face.button = Some((tr("notice.play").into(), false));
                } else {
                    face.title = count(several, sets.len());
                    face.detail = names(sets.iter().map(|(_, title)| title.as_str()));
                    face.button = Some((tr("notice.show").into(), false));
                }
                if let Some(name) = into {
                    let into = fill("notice.into", &[("name", name)]);
                    face.detail = [into, std::mem::take(&mut face.detail)].join("\n");
                    face.detail.truncate(face.detail.trim_end().len());
                }
            }
            About::Reload => {
                face.icon = drawing::DOWNLOAD;
                face.title = tr("dev.ready").into();
                face.detail = tr("dev.detail").into();
                face.button_only = true;
                face.button = Some((tr("dev.reload").into(), true));
            }
            About::Update(version) => {
                face.icon = drawing::DOWNLOAD;
                face.title = fill("updates.ready", &[("version", version)]);
                face.button_only = true;
                if home {
                    face.button = Some((tr("updates.restart").into(), true));
                } else {
                    face.detail = tr("updates.home").into();
                }
            }
            About::Crash => {
                face.icon = drawing::WARNING;
                face.ink = RED;
                face.title = tr("notice.crash").into();
                face.detail = fill("notice.crash_file", &[("file", &"crash.txt")]);
                face.button = Some((tr("notice.folder").into(), true));
            }
            About::Silence => {
                face.icon = drawing::MUTE;
                face.ink = RED;
                face.title = tr("notice.silence").into();
                face.button = Some((tr("notice.restore").into(), true));
            }
            About::Offset(advice) => {
                face.icon = drawing::METRONOME;
                face.ink = GOLD;
                let key = if advice.ms < 0 {
                    "notice.early"
                } else {
                    "notice.late"
                };
                face.title = fill(key, &[("n", &advice.ms.abs())]);
                face.detail = fill("notice.plays", &[("n", &Advice::PLAYS)]);
                let to = super::signed(advice.offset);
                face.button = Some((fill("notice.apply", &[("ms", &to)]).into(), true));
            }
            About::Requests(all) => {
                face.icon = drawing::TWITCH;
                if let [(viewer, title)] = all.as_slice() {
                    let title = if title.is_empty() { "…" } else { title };
                    face.title = fill("notice.asks", &[("name", viewer), ("title", &title)]);
                } else {
                    face.title = count("notice.requests", all.len());
                    let each = |(viewer, title): &(String, String)| format!("{viewer} · {title}");
                    let lines: Vec<_> = all.iter().map(each).collect();
                    face.detail = lines.join("\n");
                }
                face.button = Some((tr("notice.queue").into(), true));
            }
            About::Failed { sets, reason } => {
                face.icon = drawing::WARNING;
                face.ink = GOLD;
                let reason = if reason == UNREACHABLE {
                    tr("notice.unreachable")
                } else {
                    reason
                };
                if let [set] = sets.as_slice() {
                    face.title = fill("notice.failed", &[("title", &set.title)]);
                    face.detail = reason.into();
                } else {
                    face.title = count("notice.failures", sets.len());
                    let titles = names(sets.iter().map(|set| set.title.as_str()));
                    face.detail = format!("{reason}\n{titles}");
                }
                face.button = Some((tr("notice.retry").into(), true));
            }
        }
        let minutes = (notice.at.elapsed().as_secs() / 60) as usize;
        face.side = match minutes {
            0 => tr("notice.now").into(),
            1..60 => count("notice.minutes", minutes),
            _ => count("notice.hours", minutes / 60),
        };
        face.new = notice.new;
        face.cross = Some(tr("notice.dismiss"));
        if let Some(done) = notice.progress {
            face.done = Some(done);
            face.side = format!("{}%", (done * 100.).floor() as u32);
            face.cross = None;
        }
        face
    }
    fn running(run: &Running) -> Self {
        let done = run.done.map(|done| format!("{:.0}%", done * 100.));
        Self {
            icon: drawing::DOWNLOAD,
            done: run.done,
            side: done.unwrap_or_else(|| tr("notice.waiting").into()),
            cross: Some(tr("notice.cancel")),
            ..Self::said(&run.title)
        }
    }
}

/// A card with its lines cut to its width.
struct Laid {
    face: Face,
    title: Vec<String>,
    detail: Vec<String>,
    /// Space on the right of the title.
    side: f32,
    height: f32,
}

fn title(u: f32) -> Label {
    Label::new(1.65 * u, TEXT).bold()
}
fn detail(u: f32) -> Label {
    Label::new(1.5 * u, SECONDARY)
}
fn side(u: f32) -> Label {
    Label::new(1.4 * u, SECONDARY).tabular()
}

#[derive(Clone, Copy, PartialEq)]
enum Surface {
    History,
    Toast,
}

impl Laid {
    fn new(ctx: &Context, face: Face, width: f32, u: f32, surface: Surface) -> Self {
        let cut = |label: Label, text: &str, width: f32| {
            let mut lines = label.lines(ctx, text, width);
            if surface == Surface::Toast && lines.len() > LINES {
                lines.truncate(LINES);
                // Too long for its line, so it ends with an ellipsis.
                lines[LINES - 1] += " …";
            }
            lines
        };
        let space = if face.cross.is_some() { RIGHT * u } else { u };
        let mut side_width = side(u).measure(ctx, &face.side).x;
        if side_width > 0. {
            side_width += u;
        }
        let width = width - TEXTS * u - space;
        let title = cut(title(u), &face.title, width - side_width);
        let detail = cut(detail(u), &face.detail, width);
        let mut height = 1.1 + title.len() as f32 * TITLE + detail.len() as f32 * DETAIL;
        if face.done.is_some() {
            height += 0.8 + 0.45;
        }
        if face.button.is_some() {
            height += 0.9 + BUTTON;
        }
        Self {
            face,
            title,
            detail,
            side: side_width,
            height: (height + 1.05) * u,
        }
    }

    fn show(&self, ui: &Ui, id: Id, rect: Rect, u: f32, raised: bool) -> Touch {
        let face = &self.face;
        let p = ui.painter();
        let round = |fill| Panel::new(fill).rounded(0.8 * u);
        // Not a stop for Tab: its button does the same.
        let hit = press_with(ui, id, &round(SURFACE), rect, Sense::CLICK);
        let light = if face.button.is_some() { hit.hover } else { 0. };
        let (fill, over) = if raised {
            (RAISED, CONTROL)
        } else {
            (SURFACE, RAISED)
        };
        let shape = round(fill.lerp_to_gamma(over, light));
        if raised {
            shape.shadow(vec2(0., u), 3. * u, Color32::from_black_alpha(170))
        } else {
            shape
        }
        .paint(p, Region::new(rect));
        if face.new && !raised {
            let bar = Rect::from_min_max(
                rect.left_top() + vec2(0., 1.1 * u),
                rect.left_bottom() + vec2(0.4 * u, -1.1 * u),
            );
            p.rect_filled(bar, 0.2 * u, PINK);
        }
        let icon = rect.min + vec2(2.5, 2.3) * u;
        face.icon.paint(p, icon, 2.2 * u, face.ink, 0.);
        let left = rect.left() + TEXTS * u;
        let cross = face.cross.is_some();
        let right = rect.right() - if cross { RIGHT * u } else { u };
        let mut y = rect.top() + 1.1 * u;
        let first = Rect::from_min_max(pos2(left, y), pos2(right, y + TITLE * u));
        side(u).paint(p, Region::new(first), Align2::RIGHT_CENTER, &face.side);
        let lines = |label: Label, lines: &[String], right: f32, step: f32, y: &mut f32| {
            for line in lines {
                let cell = Rect::from_min_max(pos2(left, *y), pos2(right, *y + step * u));
                label.paint(p, Region::new(cell), Align2::LEFT_CENTER, line);
                *y += step * u;
            }
        };
        lines(title(u), &self.title, right - self.side, TITLE, &mut y);
        lines(detail(u), &self.detail, right, DETAIL, &mut y);
        if let Some(done) = face.done {
            y += 0.8 * u;
            let line = Rect::from_min_max(pos2(left, y), pos2(right - self.side, y + 0.45 * u));
            Panel::new(CONTROL)
                .rounded(0.2 * u)
                .progress(p, Region::new(line), done, GOLD);
        }
        let mut touch = Touch::None;
        let mut focused = false;
        if let Some((text, first)) = &face.button {
            y += 0.9 * u;
            let width = wide(text, ui.ctx(), u).min(rect.right() - left - u);
            let place = Rect::from_min_size(pos2(left, y), vec2(width, BUTTON * u));
            let button = action(text, *first).show(ui, id.with("button"), place, u);
            focused = button.focused;
            if button.clicked || (!face.button_only && hit.clicked) {
                touch = Touch::Follow;
            }
        }
        if let Some(name) = face.cross {
            let place = Rect::from_center_size(
                pos2(rect.right() - 2.1 * u, rect.top() + 2.25 * u),
                vec2(2.3, 2.3) * u,
            );
            let shape = Panel::new(CONTROL).rounded(0.5 * u);
            let press = press_with(ui, id.with("cross"), &shape, place, Sense::click());
            let ink = TEXT.gamma_multiply(0.6 + 0.4 * press.hover);
            drawing::CROSS.paint(p, place.center(), 1.5 * u, ink, 0.);
            press.ring(p, shape, place, u);
            kit::tip(ui, &press, u, name);
            focused |= press.focused;
            let delete = || {
                let ctx = ui.ctx();
                ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Delete))
            };
            // A right click on a download would be a cruel way to lose it.
            let away = hit.secondary && face.done.is_none();
            if press.clicked || away || focused && delete() {
                touch = Touch::Remove;
            }
        } else if hit.clicked || hit.secondary {
            touch = Touch::Remove;
        }
        touch
    }
}

/// One part of the list, from top to bottom.
enum Item {
    Group(&'static str, bool),
    Notice(u64, Laid),
    Running(u64, Laid),
}
impl Item {
    fn height(&self, u: f32) -> f32 {
        match self {
            Self::Group(..) => GROUP * u,
            Self::Notice(_, card) | Self::Running(_, card) => card.height + GAP * u,
        }
    }
}

impl crate::Client {
    /// `corner` is its top right. Returns what was asked for.
    pub(crate) fn notices_panel(&mut self, ctx: &Context, corner: Pos2, u: f32) -> Option<Follow> {
        let width = (WIDTH - 2. * MARGIN) * u;
        let laid = |face| Laid::new(ctx, face, width, u, Surface::History);
        let home = self.is_home() && !self.settings_open();
        let list = self.notices.list();
        let cards = |todo: bool| {
            let some = list
                .iter()
                .filter(move |n| n.progress.is_none() && n.todo() == todo);
            some.map(|n| Item::Notice(n.id, laid(Face::notice(n, home))))
        };
        let running = self.catalogue.running();
        let running = running
            .iter()
            .map(|run| Item::Running(run.id, laid(Face::running(run))))
            .chain(
                list.iter()
                    .filter(|n| n.progress.is_some())
                    .map(|n| Item::Notice(n.id, laid(Face::notice(n, home)))),
            );
        let mut items = vec![];
        for (name, clear, cards) in [
            (tr("notice.todo"), false, cards(true).collect::<Vec<_>>()),
            (tr("notice.running"), false, running.collect()),
            (tr("notice.done"), true, cards(false).collect()),
        ] {
            if !cards.is_empty() {
                items.push(Item::Group(name, clear));
                items.extend(cards);
            }
        }
        let content: f32 = items.iter().map(|item| item.height(u)).sum();
        let body = if items.is_empty() { 6.6 * u } else { content };
        let room = ctx.screen_rect().bottom() - u - corner.y;
        let height = (body + (HEAD + END) * u).min(room.max(16. * u));
        let size = vec2(WIDTH * u, height);
        let rect = Rect::from_min_size(corner - vec2(size.x, 0.), size);
        let id = Id::new("ritsu-notices");
        let (mut touched, mut cancelled, mut clear) = (None, None, false);
        let order = crate::topbar::order(ctx);
        Area::new(id)
            .order(order)
            .fixed_pos(rect.min)
            .constrain(false)
            .default_size(size)
            .fade_in(false)
            .sense(Sense::click())
            .show(ctx, |ui| {
                ui.set_min_size(size);
                panel(ui, rect, u);
                let head = Rect::from_min_max(
                    rect.min + vec2(1.8, 1.4) * u,
                    pos2(rect.right() - 1.8 * u, rect.top() + 4.4 * u),
                );
                let start = Align2::LEFT_CENTER;
                Label::new(2.1 * u, TEXT).weight(800).paint(
                    ui.painter(),
                    Region::new(head),
                    start,
                    tr("notice.title"),
                );
                let view =
                    Rect::from_min_max(rect.min + vec2(0., HEAD) * u, rect.max - vec2(0., END) * u);
                if items.is_empty() {
                    Label::new(1.65 * u, SECONDARY).paint(
                        ui.painter(),
                        Region::new(view),
                        Align2::CENTER_CENTER,
                        tr("notice.none"),
                    );
                    return;
                }
                let mut scroll = Scroll::load(ui, id);
                scroll.update(ui, id, view, content, u);
                let mut inner = ui.new_child(egui::UiBuilder::new().max_rect(view));
                inner.set_clip_rect(view.intersect(ui.clip_rect()));
                let ui = &inner;
                let mut y = view.top() - scroll.offset();
                for item in &items {
                    let place = Rect::from_min_size(
                        pos2(rect.left() + MARGIN * u, y),
                        vec2(width, item.height(u) - GAP * u),
                    );
                    y += item.height(u);
                    match item {
                        Item::Group(name, offered) => {
                            let line = Rect::from_min_size(
                                pos2(place.left() + 0.6 * u, place.top() + 0.8 * u),
                                vec2(width - 1.6 * u, 2. * u),
                            );
                            let label = Label::new(1.45 * u, SECONDARY).bold();
                            label.paint(ui.painter(), Region::new(line), start, name);
                            clear |= *offered && link(ui, line, u, tr("notice.clear"));
                        }
                        Item::Notice(notice, card) => {
                            let id = id.with(notice);
                            let touch = card.show(ui, id, place, u, false);
                            if touch != Touch::None {
                                touched = Some((*notice, touch));
                            }
                        }
                        Item::Running(set, card) => {
                            let id = id.with(("running", set));
                            if card.show(ui, id, place, u, false) == Touch::Remove {
                                cancelled = Some(*set);
                            }
                        }
                    }
                }
                scroll.save(ui, id);
            });
        ctx.move_to_top(egui::LayerId::new(order, id));
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
        if let Some(set) = cancelled {
            self.cancel_download(set);
        }
        if clear {
            self.notices.clear();
        }
        touched.and_then(|(id, touch)| self.touch(id, touch))
    }

    fn touch(&mut self, id: u64, touch: Touch) -> Option<Follow> {
        if touch == Touch::Follow {
            return self.notices.follow(id);
        }
        self.notices.remove(id);
        None
    }

    /// The cards of the corner. `free` when a card may lead somewhere else.
    pub(crate) fn toasts(&mut self, ctx: &Context, u: f32, free: bool) -> Option<Follow> {
        if let Some(cue) = self.notices.cue.take() {
            cue::play(ctx, cue);
        }
        let screen = ctx.screen_rect();
        let mut top = screen.top() + 4.8 * u;
        let (mut hovered, mut touched) = (None, None);
        for toast in &self.notices.toasts {
            let mut always = false;
            let mut face = match &toast.card {
                Card::Said(text) => Face::said(text),
                Card::Notice(id) => {
                    let Some(notice) = self.notices.list.iter().find(|n| n.id == *id) else {
                        continue;
                    };
                    always = notice.about == About::Silence;
                    Face::notice(notice, self.is_home())
                }
            };
            if face.done.is_none() {
                face.side.clear();
            } else {
                face.cross = Some(tr("notice.dismiss"));
            }
            if !free && !always {
                face.button = None;
            }
            let width = (TOAST * u).min(screen.width() - 2. * u);
            let card = Laid::new(ctx, face, width, u, Surface::Toast);
            let (shift, opacity) = slide(ctx, toast);
            let corner = pos2(screen.right() - u - width + shift * u, top);
            let rect = Rect::from_min_size(corner, vec2(width, card.height));
            // The ones below move up when one leaves.
            let left = if toast.leaving { opacity } else { 1. };
            top += (card.height + 0.8 * u) * left;
            let id = match &toast.card {
                Card::Said(_) => Id::new("ritsu-said"),
                Card::Notice(id) => Id::new(("ritsu-toast", id)),
            };
            let touch = Area::new(id)
                .order(Order::Tooltip)
                .fixed_pos(rect.min)
                .constrain(false)
                .default_size(rect.size())
                .fade_in(false)
                .show(ctx, |ui| {
                    ui.set_min_size(rect.size());
                    ui.set_opacity(opacity);
                    ui.set_clip_rect(screen);
                    card.show(ui, id.with("card"), rect, u, true)
                })
                .inner;
            let over = ctx.input(|i| i.pointer.hover_pos().is_some_and(|q| rect.contains(q)));
            if over {
                hovered = Some(toast.card.clone());
            }
            if touch != Touch::None && !toast.leaving {
                touched = Some((toast.card.clone(), touch));
            }
        }
        self.notices.hovered = hovered;
        let (card, touch) = touched?;
        match card {
            Card::Notice(id) if touch == Touch::Follow => self.touch(id, touch),
            // It stays in the list, already seen.
            card => {
                self.notices.put_away(&card);
                None
            }
        }
    }
}

/// Distance from its place in units, and opacity.
fn slide(ctx: &Context, toast: &Toast) -> (f32, f32) {
    if motion::reduced(ctx) {
        return (0., 1.);
    }
    if toast.leaving {
        let t = 1. - (toast.left / OUT).clamp(0., 1.);
        ctx.request_repaint();
        return (6. * t * t, 1. - t);
    }
    let t = (toast.age / 0.4).min(1.);
    if t < 1. {
        ctx.request_repaint();
    }
    (8. * (1. - motion::out_expo(t)), (t * 3.).min(1.))
}

/// Words to click at the right end of a line.
fn link(ui: &Ui, line: Rect, u: f32, text: &str) -> bool {
    let label = Label::new(1.45 * u, LILAC).bold();
    let width = label.measure(ui.ctx(), text).x;
    let rect = line.with_min_x(line.right() - width);
    let shape = Panel::new(CONTROL).rounded(0.4 * u);
    let around = rect.expand2(vec2(0.5 * u, 0.3 * u));
    let hit = press_with(ui, ui.id().with("clear"), &shape, around, Sense::click());
    let ink = LILAC.lerp_to_gamma(TEXT, hit.hover);
    let p = ui.painter();
    Label::new(1.45 * u, ink)
        .bold()
        .at(p, rect.right_center(), Align2::RIGHT_CENTER, text);
    let y = rect.center().y + 0.95 * u;
    let under = Rect::from_min_max(pos2(rect.left(), y), pos2(rect.right(), y + 0.12 * u));
    p.rect_filled(under, 0., ink);
    hit.ring(p, shape, around, u);
    hit.clicked
}

#[test]
fn history_keeps_the_last_line_while_the_toast_is_short() {
    let ctx = Context::default();
    let _ = ctx.run(Default::default(), |ctx| {
        let msg = "one\ntwo\nthree\nfour\nfive\nlast";
        let card = |surface| {
            let mut face = Face::said(msg);
            face.detail = msg.into();
            Laid::new(ctx, face, 400., 10., surface)
        };
        let history = card(Surface::History);
        let toast = card(Surface::Toast);
        assert!(history.height > toast.height);
        assert_eq!(history.title.join("\n"), msg);
        assert_eq!(history.detail.join("\n"), msg);
        assert_eq!(toast.title.len(), LINES);
        assert!(toast.detail.last().unwrap().ends_with('…'));
    });
}
