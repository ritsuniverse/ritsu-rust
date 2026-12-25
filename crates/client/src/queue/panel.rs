//! Where the parts of the panel go, and all of them but the rows.
use super::*;
use crate::{
    chips::Chips, map_panel::pill, presentation::lazer::star_ink,
    settings::shortcuts::Command as Cmd, song_select::stats::time,
};
use egui::{Align2, Color32, Painter, Pos2, Ui, Vec2, pos2, vec2};
use ritsu_framework::ui::spot::{self, Form};
use ritsu_framework::ui::{
    Gradient, Label, Panel, Picture, Press, Region, SLANT,
    colors::*,
    drawing::{self, Drawing},
    kit::{self, Button, Entry, Field, Kind, Menu, Scroll, Switch},
    press, press_with,
};
use ritsu_lang::{count, fill};

const CARD: Color32 = Color32::from_rgb(47, 44, 64);
const SKY: Color32 = Color32::from_rgb(102, 204, 255);
const LIVE: Color32 = Color32::from_rgb(178, 255, 102);
const NAME_LIMIT: usize = 64;

/// What the player asked for.
pub(super) enum Ask {
    Shut,
    Settings,
    /// The settings, where the channel is missing.
    Channel,
    Copy(String),
    Twitch(twitch::Command),
    Queue(Command),
}

/// What the panel shows. The host owns it.
pub(super) struct Facts<'a> {
    pub maps: &'a [MapInfo],
    pub items: &'a [Option<usize>],
    pub labels: &'a [QueueLabel],
    pub running: bool,
    pub saved: &'a [(String, usize)],
    pub home: bool,
    /// The difficulty Song Select is on.
    pub chosen: Option<(usize, &'a MapInfo)>,
    pub cover: Option<Cover>,
    /// The mods Song Select has now.
    pub now: Picked,
    pub twitch: &'a twitch::Status,
    pub rules: &'a twitch::Settings,
    pub busy: bool,
}

impl<'a> Facts<'a> {
    pub fn map(&self, index: usize) -> Option<&'a MapInfo> {
        self.maps.get((*self.items.get(index)?)?)
    }
    pub fn viewer(&self, index: usize) -> Option<&'a str> {
        self.labels.get(index)?.viewer.as_deref()
    }
    /// The mods it will be played with.
    pub fn mods(&self, index: usize) -> &Picked {
        let own = self.labels.get(index).and_then(|l| l.mods.as_ref());
        own.filter(|mods| mods.mode() == self.now.mode())
            .unwrap_or(&self.now)
    }
    /// With these mods. The library only has those of the current ones.
    pub fn stars(&self, index: usize) -> Option<f64> {
        if *self.mods(index) == self.now {
            return Some(self.map(index)?.difficulty?.stars);
        }
        self.labels.get(index)?.stars
    }
}

/// What stays between two frames.
#[derive(Default)]
pub(super) struct Look {
    pub drag: Option<rows::Drag>,
    /// Counts the drags: the rows only glide during one of them.
    pub drags: u32,
    /// The row whose menu is open.
    pub menu: Option<usize>,
    /// Name of the queue being saved.
    naming: Option<String>,
    fresh: bool,
    /// The saved queue being looked at.
    saved: Option<usize>,
}

impl Look {
    /// Leaves what is being done. False when there was nothing.
    pub fn cancel(&mut self) -> bool {
        self.drag.take().is_some() || self.naming.take().is_some()
    }
}

/// Places, from top to bottom.
pub(super) struct Frame {
    pub u: f32,
    pub panel: Rect,
    head: Rect,
    card: Option<Rect>,
    twitch: (Rect, Option<Rect>),
    next: Rect,
    pub list: Rect,
    start: Rect,
}

impl Frame {
    pub fn new(screen: Rect, bar: f32, u: f32, facts: &Facts<'_>, look: &Look) -> Self {
        let bottom = if facts.home { 5. } else { 10. };
        let width = (0.35 * screen.width()).max(52. * u);
        let width = width.min(screen.width() - 2. * u);
        let panel = Rect::from_min_max(
            pos2(screen.right() - width, screen.top() + bar + u),
            pos2(screen.right(), screen.bottom() - bottom * u),
        );
        let inner = panel.shrink(1.6 * u);
        let mut y = inner.top();
        let mut take = |gap: f32, height: f32| {
            let top = y + gap * u;
            y = top + height * u;
            Rect::from_min_max(pos2(inner.left(), top), pos2(inner.right(), y))
        };
        let head = take(0., 5.);
        // Its title is above it.
        let card = (!facts.home).then(|| {
            let height = if facts.chosen.is_some() { 16.8 } else { 2.2 };
            take(3.6, height)
        });
        let title = take(1.3, 3.);
        let rows = facts.twitch.requests.len().min(2) as f32;
        let height = if rows == 0. { 2.2 } else { rows * 6.7 - 0.7 };
        let shown = facts.rules.enabled || rows > 0.;
        let twitch = (title, shown.then(|| take(0.5, height)));
        let next = take(1.3, if look.naming.is_some() { 3.6 } else { 3. });
        let start = Rect::from_min_max(
            pos2(inner.left() + 0.8 * u, inner.bottom() - 5.4 * u),
            pos2(inner.right() - 0.8 * u, inner.bottom()),
        );
        let list = Rect::from_min_max(
            next.left_bottom() + vec2(0., 0.6 * u),
            pos2(inner.right(), start.top() - 1.1 * u),
        );
        Self {
            u,
            panel,
            head,
            card,
            twitch,
            next,
            list,
            start,
        }
    }
}

pub(super) fn show(
    ui: &mut Ui,
    frame: &Frame,
    look: &mut Look,
    covers: &mut Cache,
    facts: &Facts<'_>,
) -> Option<Ask> {
    let u = frame.u;
    if let Some(card) = frame.card {
        let card = card.with_min_y(card.top() - 3. * u);
        spot::mark(ui.ctx(), "queue.card", card, Form::Upright);
    }
    let rows = frame.next.union(frame.list);
    spot::mark(ui.ctx(), "queue.next", rows, Form::Upright);
    spot::mark(ui.ctx(), "queue.start", leaning(frame.start), Form::Leaning);
    Panel::new(BACKGROUND)
        .corners([1.1 * u, 0., 0., 1.1 * u])
        .shadow(vec2(0., u), 4. * u, Color32::from_black_alpha(170))
        .paint(ui.painter(), Region::new(frame.panel));
    let mut ask = head(ui, frame, facts);
    if let Some(rect) = frame.card {
        ask = card(ui, rect, u, facts).or(ask);
    }
    let (title, list) = frame.twitch;
    ask = twitch_line(ui, title, u, facts).or(ask);
    if let Some(list) = list {
        ask = requests(ui, list, u, facts).or(ask);
    }
    ask = next(ui, frame, look, facts).or(ask);
    ask = if facts.items.is_empty() {
        nothing(ui, frame, facts);
        ask
    } else {
        rows::show(ui, frame, look, covers, facts).or(ask)
    };
    start(ui, frame, facts).or(ask)
}

fn head(ui: &Ui, frame: &Frame, facts: &Facts<'_>) -> Option<Ask> {
    let u = frame.u;
    let p = ui.painter();
    let bar = leaning(frame.head.shrink2(vec2(0.5 * u, 0.)));
    Panel::new(RAISED)
        .rounded(0.8 * u)
        .slanted()
        .paint(p, Region::new(bar));
    let y = bar.center().y;
    let close = pos2(frame.head.right() - 3.2 * u, y);
    let text = tr("queue.close");
    let id = Id::new("queue-shut");
    let tip = format!("{text}  Esc");
    let shut = icon(ui, id, close, u, drawing::CROSS, TEXT, &tip);
    let mut right = close.x - 2.2 * u;
    if !facts.home {
        let width = key_width(ui.ctx(), u, "Tab");
        right -= width;
        key(p, pos2(right, y), u, "Tab");
        right -= u;
    }
    let left = frame.head.left() + 2.2 * u;
    drawing::QUEUE.paint(p, pos2(left + 1.05 * u, y), 2.1 * u, PINK, 0.);
    let title = Label::new(2. * u, TEXT).bold();
    let x = line(p, pos2(left + 3.2 * u, y), right, title, tr("queue.title"));
    let items = facts.items.len();
    let length: f64 = (0..items)
        .filter_map(|i| facts.map(i))
        .map(|map| map.duration_ms.max(0.))
        .filter(|ms| ms.is_finite())
        .sum();
    let sum = if items == 0 {
        tr("queue.nothing").to_owned()
    } else {
        format!("{} · {}", count("queue.beatmaps", items), time(length))
    };
    let playing = tr("queue.playing").to_uppercase();
    let room = if facts.running {
        badge_width(ui.ctx(), u, &playing) + u
    } else {
        0.
    };
    let label = Label::new(1.6 * u, SECONDARY).tabular();
    let x = line(p, pos2(x + 1.1 * u, y), right - room, label, &sum);
    if facts.running {
        badge(p, pos2(x + 1.1 * u, y), u, &playing, SKY);
    }
    shut.clicked.then_some(Ask::Shut)
}

fn card(ui: &Ui, rect: Rect, u: f32, facts: &Facts<'_>) -> Option<Ask> {
    let p = ui.painter();
    let left = rect.left();
    heading(
        p,
        pos2(left, rect.top() - 1.5 * u),
        rect.right(),
        u,
        tr("queue.selected"),
    );
    let Some((row, map)) = facts.chosen else {
        let label = Label::new(1.5 * u, SECONDARY);
        line(
            p,
            rect.left_center(),
            rect.right(),
            label,
            tr("queue.nothing_selected"),
        );
        return None;
    };
    let place = facts.items.iter().position(|item| *item == Some(row));
    let art = rect.with_max_y(rect.top() + 8.2 * u);
    let r = 0.8 * u;
    // Its top edge is behind the picture.
    Panel::new(CARD)
        .corners([0., 0., r, r])
        .paint(p, Region::new(rect.with_min_y(art.bottom() - 0.5 * u)));
    let mut picture = Panel::new(CARD).corners([r, r, 0., 0.]);
    if let Some(cover) = facts.cover {
        picture = picture.picture(Picture {
            texture: cover.texture,
            size: cover.size,
            tint: Gradient::vertical(Color32::from_gray(163), Color32::from_gray(41)),
        });
    }
    picture.paint(p, Region::new(art));
    let (start, end) = (left + 1.4 * u, rect.right() - 1.4 * u);
    let mut y = art.bottom() - 1.7 * u;
    if let Some(name) = place.and_then(|i| facts.viewer(i)) {
        who(p, pos2(start, y), end, u, name);
        y -= 1.9 * u;
    }
    let soft = Label::new(1.6 * u, Color32::from_rgb(200, 196, 218));
    let mods = place.map_or(&facts.now, |i| facts.mods(i));
    let from = start + 0.4 * (end - start);
    let stop = chips(p, pos2(end, y), from, u, mods);
    line(p, pos2(start, y), stop, soft, &map.artist);
    let title = Label::new(2.1 * u, TEXT).bold();
    line(p, pos2(start, y - 2.3 * u), end, title, &map.title);
    let stars = match place {
        Some(i) => facts.stars(i),
        None => map.difficulty.map(|known| known.stars),
    };
    difficulty(p, pos2(start, art.bottom() + 2. * u), end, u, map, stars);

    let (start, end) = (left + 1.8 * u, rect.right() - 1.8 * u);
    let split = end - 0.42 * (end - start);
    let (top, bottom) = (rect.bottom() - 4.6 * u, rect.bottom() - 1.1 * u);
    let place_of = |a, b| Rect::from_min_max(pos2(a, top), pos2(b, bottom));
    let first = place_of(start, split - 0.45 * u);
    let id = Id::new("queue-add");
    let (text, kind, command) = match place {
        Some(i) => (
            fill("queue.queued", &[("n", &(i + 1).to_string())]),
            Kind::Normal,
            Command::Remove(i),
        ),
        None => (tr("queue.add").into(), Kind::Primary, Command::Add),
    };
    if Button::new(&text, kind)
        .slanted()
        .show(ui, id, first, u)
        .clicked
    {
        return Some(Ask::Queue(command));
    }
    let after = Button::new(tr("queue.after"), Kind::Normal)
        .slanted()
        .enabled(place != Some(0))
        .show(
            ui,
            Id::new("queue-next"),
            place_of(split + 0.45 * u, end),
            u,
        );
    after.clicked.then_some(Ask::Queue(Command::Next))
}

/// Whether the chat is read, how that goes, and the way to its settings.
fn twitch_line(ui: &Ui, title: Rect, u: f32, facts: &Facts<'_>) -> Option<Ask> {
    let y = title.center().y;
    let rules = facts.rules;
    let channel = rules.login();
    let mut ask = None;
    let mut on = rules.enabled;
    let size = vec2(4.8, 2.2) * u;
    let switch = Rect::from_center_size(pos2(title.right() - 0.5 * size.x, y), size);
    let id = Id::new("queue-reads");
    let tip = if on {
        tr("queue.reads_tip")
    } else {
        tr("queue.ignores_tip")
    };
    if Switch::bare().tip(tip).show(ui, id, switch, u, &mut on) {
        ask = Some(match channel {
            // It cannot be switched on before: the settings ask for it.
            None if on => Ask::Channel,
            _ => Ask::Twitch(twitch::Command::Enable(on)),
        });
    }
    let gear = pos2(switch.left() - 2.2 * u, y);
    let id = Id::new("queue-twitch");
    let tip = tr("queue.twitch_tip");
    if icon(ui, id, gear, u, drawing::GEAR, SECONDARY, tip).clicked {
        ask = Some(Ask::Settings);
    }
    let mut right = gear.x - 2.4 * u;
    if rules.enabled {
        let (name, tip, ink) = if rules.open {
            (tr("queue.open"), tr("queue.open_tip"), PINK)
        } else {
            (tr("queue.closed"), tr("queue.closed_tip"), SECONDARY)
        };
        let id = Id::new("queue-open");
        let (hit, left) = deed(ui, id, pos2(right, y), u, None, name, ink, true);
        kit::tip(ui, &hit, u, tip);
        if hit.clicked {
            ask = Some(Ask::Twitch(twitch::Command::Open(!rules.open)));
        }
        right = left - 1.2 * u;
    }
    let (state, ink) = match facts.twitch.state {
        _ if channel.is_none() => (tr("queue.no_channel"), SECONDARY),
        _ if !rules.enabled => (tr("queue.off"), SECONDARY),
        twitch::State::Off | twitch::State::Connecting => (tr("queue.connecting"), GOLD),
        twitch::State::Connected => (tr("queue.connected"), LIVE),
        twitch::State::Retrying => (tr("queue.retrying"), GOLD),
    };
    let text = match &channel {
        Some(name) => format!("{state} · #{name}"),
        None => state.to_owned(),
    };
    let p = ui.painter();
    let x = heading(p, title.left_center(), right, u, tr("queue.requests"));
    p.circle_filled(pos2(x + 1.9 * u, y), 0.5 * u, ink);
    let label = Label::new(1.5 * u, ink);
    line(p, pos2(x + 3.1 * u, y), right, label, &text);
    ask
}

fn requests(ui: &mut Ui, list: Rect, u: f32, facts: &Facts<'_>) -> Option<Ask> {
    let status = facts.twitch;
    let p = ui.painter();
    let mut ask = None;
    if status.requests.is_empty() {
        let label = Label::new(1.5 * u, SECONDARY);
        line(
            p,
            list.left_center(),
            list.right(),
            label,
            tr("queue.no_requests"),
        );
        return ask;
    }
    let id = Id::new("queue-requests");
    let mut scroll = Scroll::load(ui, id);
    let content = (status.requests.len() as f32 * 6.7 - 0.7) * u;
    scroll.update(ui, id, list, content, u);
    let bar = if content > list.height() + 0.5 {
        1.2 * u
    } else {
        0.
    };
    let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(list));
    inside.set_clip_rect(list.intersect(ui.clip_rect()));
    for (i, request) in status.requests.iter().enumerate() {
        let top = list.top() + i as f32 * 6.7 * u - scroll.offset();
        let row = Rect::from_min_size(pos2(list.left(), top), vec2(list.width() - bar, 6. * u));
        if row.intersects(list) {
            ask = one_request(&inside, row, u, request, facts).or(ask);
        }
    }
    scroll.save(ui, id);
    ask
}

fn one_request(
    ui: &Ui,
    row: Rect,
    u: f32,
    request: &twitch::Request,
    facts: &Facts<'_>,
) -> Option<Ask> {
    let p = ui.painter();
    Panel::new(SURFACE)
        .rounded(0.8 * u)
        .paint(p, Region::new(row));
    let id = |part: &'static str| Id::new(("queue-request", request.id, part));
    let y = row.center().y;
    let cross = pos2(row.right() - 2.2 * u, y);
    let link = cross - vec2(3.2 * u, 0.);
    let tip = tr("queue.dismiss");
    let mut ask = icon(ui, id("drop"), cross, u, drawing::CROSS, SECONDARY, tip)
        .clicked
        .then_some(Ask::Twitch(twitch::Command::Dismiss(request.id)));
    let tip = tr("queue.copy");
    if icon(ui, id("link"), link, u, drawing::LINK, SECONDARY, tip).clicked {
        ask = Some(Ask::Copy(request.link.clone()));
    }
    let (name, drawing, tip, command) = if request.row.is_some() {
        let command = twitch::Command::Accept(request.id);
        let tip = tr("queue.accept_tip");
        (tr("queue.accept"), drawing::PLUS, tip, command)
    } else {
        let command = twitch::Command::Search(request.id);
        let tip = tr("queue.find_tip");
        (tr("queue.find"), drawing::DOWNLOAD, tip, command)
    };
    let end = pos2(link.x - 2.2 * u, y);
    let right = if request.resolving {
        let label = Label::new(1.5 * u, SECONDARY);
        let text = tr("queue.looking");
        label.at(p, end, Align2::RIGHT_CENTER, text).left()
    } else {
        let (hit, left) = deed(ui, id("do"), end, u, Some(drawing), name, PINK, true);
        kit::tip(ui, &hit, u, tip);
        if hit.clicked {
            ask = Some(Ask::Twitch(command));
        }
        left
    } - 1. * u;
    let by = fill("queue.by", &[("name", &request.viewer)]);
    let map = request.row.and_then(|row| facts.maps.get(row));
    let (title, under) = match map {
        Some(map) => (&map.title, format!("{} · {by}", map.version)),
        None => (&request.title, by),
    };
    let x = row.left() + 1.4 * u;
    let label = Label::new(1.7 * u, TEXT).bold();
    line(p, pos2(x, y - 1.1 * u), right, label, title);
    let label = Label::new(1.45 * u, SECONDARY);
    line(p, pos2(x, y + 1.25 * u), right, label, &under);
    ask
}

/// The title of the rows, with what acts on all of them.
fn next(ui: &mut Ui, frame: &Frame, look: &mut Look, facts: &Facts<'_>) -> Option<Ask> {
    let (u, rect) = (frame.u, frame.next);
    let y = rect.center().y;
    let owner = Id::new("queue-saved-menu");
    let at = pos2(rect.right() - 26. * u, rect.bottom());
    let ask = saved_menus(ui, owner, at, u, look, facts);
    if look.naming.is_some() {
        return naming(ui, rect, u, look, facts).or(ask);
    }
    let mut ask = ask;
    let mut right = rect.right();
    let any = !facts.items.is_empty();
    if any || !facts.saved.is_empty() {
        let dots = pos2(right - 1.5 * u, y);
        let tip = tr("queue.saved");
        let id = Id::new("queue-saved");
        if icon(ui, id, dots, u, drawing::DOTS, SECONDARY, tip).clicked {
            look.saved = None;
            Menu::open(ui.ctx(), owner, at);
        }
        right -= 4.2 * u;
    }
    if any {
        let id = Id::new("queue-clear");
        let text = tr("queue.empty_it");
        let icon = Some(drawing::TRASH);
        let (hit, left) = deed(ui, id, pos2(right, y), u, icon, text, SECONDARY, true);
        if hit.clicked {
            ask = Some(Ask::Queue(Command::Clear));
        }
        let id = Id::new("queue-shuffle");
        let several = facts.items.len() > 1;
        let text = tr("queue.shuffle");
        let icon = Some(drawing::SHUFFLE);
        let at = pos2(left - 1.4 * u, y);
        let (hit, left) = deed(ui, id, at, u, icon, text, PINK, several);
        if hit.clicked {
            ask = Some(Ask::Queue(Command::Shuffle));
        }
        right = left - 1.4 * u;
    }
    let title = tr("queue.up_next");
    heading(ui.painter(), rect.left_center(), right, u, title);
    ask
}

fn saved_menus(
    ui: &Ui,
    owner: Id,
    at: Pos2,
    u: f32,
    look: &mut Look,
    facts: &Facts<'_>,
) -> Option<Ask> {
    let keep = usize::from(!facts.items.is_empty());
    let names: Vec<_> = facts
        .saved
        .iter()
        .map(|(name, maps)| format!("{name} · {}", count("queue.beatmaps", *maps)))
        .collect();
    let save = Entry::new(tr("queue.save"), drawing::PLUS);
    let entries: Vec<_> = std::iter::repeat_n(save, keep)
        .chain(names.iter().enumerate().map(|(i, name)| {
            let entry = Entry::new(name, drawing::QUEUE);
            if i == 0 && keep > 0 {
                entry.apart()
            } else {
                entry
            }
        }))
        .collect();
    let one = owner.with("one");
    match Menu::show(ui, owner, u, &entries) {
        Some(0) if keep > 0 => {
            look.naming = Some(String::new());
            look.fresh = true;
        }
        Some(chosen) => {
            look.saved = Some(chosen - keep);
            Menu::open(ui.ctx(), one, at);
        }
        None => {}
    }
    let entries = [
        Entry::new(tr("queue.load_after"), drawing::PLUS),
        Entry::new(tr("queue.load_over"), drawing::QUEUE),
        Entry::new(tr("queue.delete"), drawing::TRASH).danger(),
    ];
    let chosen = Menu::show(ui, one, u, &entries)?;
    let row = look.saved.take().filter(|&row| row < facts.saved.len())?;
    let commands = [
        Command::Append(row),
        Command::Load(row),
        Command::Delete(row),
    ];
    commands.into_iter().nth(chosen).map(Ask::Queue)
}

fn naming(ui: &mut Ui, rect: Rect, u: f32, look: &mut Look, facts: &Facts<'_>) -> Option<Ask> {
    let mut name = look.naming.take()?;
    let cross = pos2(rect.right() - 1.5 * u, rect.center().y);
    let id = Id::new("queue-unsave");
    let left = icon(ui, id, cross, u, drawing::CROSS, SECONDARY, "").clicked;
    // Two names that only differ by their capitals would be confusing.
    let lower = name.trim().to_lowercase();
    let taken = facts.saved.iter().find(|s| s.0.to_lowercase() == lower);
    let text = if taken.is_some() {
        tr("queue.save_over")
    } else {
        tr("queue.save_it")
    };
    let button = Rect::from_min_max(
        pos2(cross.x - 14.5 * u, rect.top()),
        pos2(cross.x - 2. * u, rect.bottom()),
    );
    let field = rect.with_max_x(button.left() - 0.8 * u);
    let id = Id::new("queue-name");
    let hint = tr("queue.save_name");
    let edit = Field::new(hint)
        .most(NAME_LIMIT)
        .show(ui, id, field, u, &mut name);
    if std::mem::take(&mut look.fresh) {
        ui.memory_mut(|m| m.request_focus(id));
    }
    let entered = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    let ready = !lower.is_empty() && !facts.items.is_empty();
    let id = Id::new("queue-save");
    let save = Button::new(text, Kind::Primary).enabled(ready);
    let clicked = save.show(ui, id, button, u).clicked;
    if ready && (clicked || entered) {
        let name = taken.map_or_else(|| name.trim().to_owned(), |s| s.0.clone());
        return Some(Ask::Queue(Command::Save(name)));
    }
    if !left {
        look.naming = Some(name);
    }
    None
}

fn nothing(ui: &Ui, frame: &Frame, facts: &Facts<'_>) {
    let (u, rect) = (frame.u, frame.list);
    let p = &ui.painter_at(rect.expand(1.));
    Panel::new(BACKGROUND)
        .rounded(1.1 * u)
        .border(0.2 * u, CONTROL)
        .paint(p, Region::new(rect));
    let help = if facts.home {
        tr("queue.build_home")
    } else {
        tr("queue.build_select")
    };
    let label = Label::new(1.5 * u, SECONDARY);
    let lines = label.lines(ui.ctx(), help, (46. * u).min(rect.width() - 4.8 * u));
    let keys = if facts.home { 0. } else { 2. };
    let height = 7.6 + 2.05 * lines.len() as f32 + 3.1 * keys;
    let x = rect.center().x;
    let mut y = rect.center().y - 0.5 * height * u;
    drawing::QUEUE.paint(p, pos2(x, y + 1.6 * u), 3.2 * u, PINK, 0.);
    let title = Label::new(2. * u, TEXT).bold();
    let center = Align2::CENTER_CENTER;
    title.at(p, pos2(x, y + 5.3 * u), center, tr("queue.build"));
    y += 8.4 * u;
    for text in &lines {
        label.at(p, pos2(x, y), center, text);
        y += 2.05 * u;
    }
    if facts.home {
        return;
    }
    y += 0.9 * u;
    for (command, text) in [
        (Cmd::QueueAdd, tr("queue.key_add")),
        (Cmd::QueueNext, tr("queue.key_after")),
    ] {
        let chord = command.active(ui.ctx()).label();
        let keys: Vec<_> = chord.split('+').collect();
        let widths = keys.iter().map(|k| key_width(ui.ctx(), u, k) + 0.5 * u);
        let width = widths.sum::<f32>() + 0.3 * u + label.measure(ui.ctx(), text).x;
        let mut at = pos2(x - width * 0.5, y);
        for name in keys {
            at.x = key(p, at, u, name) + 0.5 * u;
        }
        at.x += 0.3 * u;
        label.at(p, at, Align2::LEFT_CENTER, text);
        y += 3.1 * u;
    }
}

fn start(ui: &Ui, frame: &Frame, facts: &Facts<'_>) -> Option<Ask> {
    let (text, command) = if facts.running {
        (tr("queue.stop"), Command::Stop)
    } else {
        (tr("queue.start"), Command::Start)
    };
    let playable = (0..facts.items.len()).any(|i| facts.map(i).is_some());
    let button = if facts.running {
        Button::new(text, Kind::Danger)
    } else {
        Button::new(text, Kind::Normal)
            .color(SKY, Color32::from_rgb(6, 32, 44))
            .enabled(playable && !facts.busy)
    };
    let id = Id::new("queue-start");
    let hit = button.slanted().show(ui, id, frame.start, 1.12 * frame.u);
    hit.clicked.then_some(Ask::Queue(command))
}

/// Leans around its middle.
fn leaning(area: Rect) -> Rect {
    area.expand2(vec2(0.5 * SLANT * area.height(), 0.))
}

/// Text from a point to a limit, on its middle line. Returns its right side.
pub(super) fn line(p: &Painter, at: Pos2, right: f32, label: Label, text: &str) -> f32 {
    if right <= at.x || text.is_empty() {
        return at.x;
    }
    let half = label.line_height();
    let cell = Rect::from_min_max(pos2(at.x, at.y - half), pos2(right, at.y + half));
    label
        .paint(p, Region::new(cell), Align2::LEFT_CENTER, text)
        .right()
}

fn heading(p: &Painter, at: Pos2, right: f32, u: f32, text: &str) -> f32 {
    line(p, at, right, Label::new(1.5 * u, SECONDARY).bold(), text)
}

/// Stars, name and length.
pub(super) fn difficulty(
    p: &Painter,
    at: Pos2,
    right: f32,
    u: f32,
    map: &MapInfo,
    stars: Option<f64>,
) {
    let mut x = at.x;
    if let Some(stars) = stars {
        let (fill, ink) = (crate::carousel::star_color(stars), star_ink(stars));
        let text = format!("★ {stars:.2}");
        x = pill(p, pos2(x, at.y), u, &text, 1.4, fill, ink) + 0.9 * u;
    }
    let label = Label::new(1.5 * u, SECONDARY).tabular();
    let length = time(map.duration_ms);
    let drawn = label.at(p, pos2(right, at.y), Align2::RIGHT_CENTER, &length);
    let label = Label::new(1.6 * u, TEXT);
    line(
        p,
        pos2(x, at.y),
        drawn.left() - 0.9 * u,
        label,
        &map.version,
    );
}

/// Mods from their right side, no further left than `from`. Returns where the
/// text before them stops.
pub(super) fn chips(p: &Painter, at: Pos2, from: f32, u: f32, mods: &Picked) -> f32 {
    let labels = crate::mods::labels(mods);
    let chips = Chips::new(p.ctx(), u, &labels, at.x - from, usize::MAX);
    let width = chips.width(p.ctx());
    if width <= 0. {
        return at.x;
    }
    chips.paint(p, at.x - width, at.y);
    at.x - width - u
}

/// Who asked for it on Twitch.
pub(super) fn who(p: &Painter, at: Pos2, right: f32, u: f32, name: &str) {
    drawing::CHAT.paint(p, at + vec2(0.75 * u, 0.), 1.5 * u, PINK, 0.);
    let label = Label::new(1.4 * u, SECONDARY);
    line(p, at + vec2(2.1 * u, 0.), right, label, name);
}

fn badge_label(u: f32, color: Color32) -> Label {
    Label::new(1.2 * u, color).weight(800)
}
pub(super) fn badge_width(ctx: &Context, u: f32, text: &str) -> f32 {
    badge_label(u, TEXT).measure(ctx, text).x + 1.8 * u
}
/// Capitals in a frame, from its left side.
pub(super) fn badge(p: &Painter, at: Pos2, u: f32, text: &str, color: Color32) {
    let size = vec2(badge_width(p.ctx(), u, text), 2.3 * u);
    let rect = Rect::from_min_size(at - vec2(0., size.y * 0.5), size);
    Panel::new(Color32::TRANSPARENT)
        .rounded(0.6 * u)
        .border(0.2 * u, color)
        .paint(p, Region::new(rect));
    badge_label(u, color).at(p, rect.center(), Align2::CENTER_CENTER, text);
}

const KEY: Color32 = Color32::from_rgb(185, 181, 204);
fn key_width(ctx: &Context, u: f32, name: &str) -> f32 {
    Label::new(1.35 * u, KEY).measure(ctx, name).x + 1.6 * u
}
/// A key of the keyboard. Returns its right side.
fn key(p: &Painter, at: Pos2, u: f32, name: &str) -> f32 {
    let size = vec2(key_width(p.ctx(), u, name), 2.3 * u);
    let rect = Rect::from_min_size(at - vec2(0., size.y * 0.5), size);
    Panel::new(Color32::TRANSPARENT)
        .rounded(0.6 * u)
        .border(0.1 * u, HOVER)
        .paint(p, Region::new(rect));
    Label::new(1.35 * u, KEY).at(p, rect.center(), Align2::CENTER_CENTER, name);
    rect.right()
}

/// A round button around a drawing.
#[allow(clippy::too_many_arguments)]
pub(super) fn icon(
    ui: &Ui,
    id: Id,
    at: Pos2,
    u: f32,
    drawing: Drawing,
    ink: Color32,
    tip: &str,
) -> Press {
    let rect = Rect::from_center_size(at, Vec2::splat(3. * u));
    let shape = Panel::new(HOVER).rounded(0.8 * u);
    let hit = press(ui, id, &shape, rect);
    let p = ui.painter();
    if hit.hover > 0. {
        Panel::new(HOVER.gamma_multiply(hit.hover))
            .rounded(0.8 * u)
            .paint(p, Region::new(rect));
    }
    // Three dots are small in their square.
    let size = if drawing == drawing::DOTS { 2.6 } else { 1.8 };
    drawing.paint(p, at, size * u, ink, 0.);
    hit.ring(p, shape, rect, u);
    kit::tip(ui, &hit, u, tip);
    hit
}

/// A word that acts, without a frame, from its right side. Returns its left.
#[allow(clippy::too_many_arguments)]
fn deed(
    ui: &Ui,
    id: Id,
    at: Pos2,
    u: f32,
    icon: Option<Drawing>,
    text: &str,
    ink: Color32,
    enabled: bool,
) -> (Press, f32) {
    let label = Label::new(1.5 * u, ink).bold();
    let room = if icon.is_some() { 2.2 * u } else { 0. };
    let width = label.measure(ui.ctx(), text).x + room;
    let rect = Rect::from_min_max(
        pos2(at.x - width, at.y - 1.3 * u),
        pos2(at.x, at.y + 1.3 * u),
    );
    let shape = Panel::new(PINK).rounded(0.5 * u);
    let around = rect.expand2(vec2(0.5 * u, 0.));
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let hit = press_with(ui, id, &shape, around, sense);
    let mut p = ui.painter().clone();
    if !enabled {
        p.multiply_opacity(0.45);
    }
    let light = if enabled { 0.4 * hit.hover } else { 0. };
    let ink = ink.lerp_to_gamma(TEXT, light);
    if let Some(icon) = icon {
        icon.paint(&p, pos2(rect.left() + 0.8 * u, at.y), 1.6 * u, ink, 0.);
    }
    let start = pos2(rect.left() + room, at.y);
    label.ink(ink).at(&p, start, Align2::LEFT_CENTER, text);
    hit.ring(&p, shape, around, u);
    (hit, rect.left())
}
