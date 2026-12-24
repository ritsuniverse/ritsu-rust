//! How the buttons, the cards and the tip look.
use super::{
    Home,
    cards::{ago, codes, outcome},
    layout::{Frame, slanted},
    state::{Item, View},
};
use crate::{
    carousel::{star_color, thumbnails::Cache},
    map_panel::pill,
    mod_picker,
    presentation::lazer::star_ink,
    shortcuts::Command as Cmd,
    theme::{BACKGROUND, PINK, RAISED, SECONDARY, TEXT},
};
use egui::{Align2, Color32, Context, Painter, Rect, TextureHandle, Vec2, pos2, vec2};
use ritsu_framework::ui::{
    Gradient, Label, Panel, Picture, Region,
    drawing::{self, Drawing},
};

use ritsu_lang::{fill, tr};

const LINE: Color32 = Color32::from_rgb(217, 212, 238);

pub(super) fn name(item: Item) -> &'static str {
    match item {
        Item::Settings => tr("menu.settings"),
        Item::Play => tr("menu.play"),
        Item::Library => tr("menu.library"),
        Item::Create => tr("menu.create"),
        Item::Exit => tr("menu.exit"),
        Item::Back => tr("menu.back"),
        Item::Editor => tr("menu.editor"),
        Item::SkinWorkshop => tr("menu.skin_workshop"),
        Item::InterfaceWorkshop => tr("menu.interface_workshop"),
        Item::Mapperatorinator => tr("menu.mapperatorinator"),
        _ => "",
    }
}

fn color(item: Item) -> Color32 {
    let hex: u32 = match item {
        Item::Settings => 0x555555,
        Item::Play => 0x6644cc,
        Item::Library => 0x3d6fc4,
        Item::Create | Item::InterfaceWorkshop => 0x8cb400,
        Item::Exit => 0xee3399,
        Item::Back => 0x333a5e,
        Item::Editor => 0xeeaa00,
        Item::SkinWorkshop => 0xa5cc00,
        _ => 0xc88c00,
    };
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn icon(item: Item) -> Option<Drawing> {
    Some(match item {
        Item::Settings => drawing::GEAR,
        Item::Library => drawing::FOLDER,
        Item::Create => drawing::BRUSH,
        Item::Exit => drawing::CROSS,
        Item::Back => drawing::BACK,
        Item::Editor => drawing::PENCIL,
        Item::SkinWorkshop => drawing::RINGS,
        Item::InterfaceWorkshop => drawing::WINDOW,
        Item::Mapperatorinator => drawing::WAND,
        _ => return None,
    })
}

/// Name and key, for the pointer resting on a button.
pub(super) fn hint(ctx: &Context, item: Item) -> String {
    let command = |c: Cmd| c.active(ctx).label();
    let key = match item {
        Item::Settings => command(Cmd::Options),
        Item::Play => command(Cmd::Play),
        Item::Library => command(Cmd::OpenLibrary),
        Item::Create => command(Cmd::Create),
        Item::Exit => command(Cmd::Exit),
        Item::Editor => command(Cmd::EditBeatmap),
        Item::Resume => command(Cmd::Continue),
        Item::Back => "Esc".into(),
        Item::SkinWorkshop => "S".into(),
        Item::InterfaceWorkshop => "I".into(),
        Item::Mapperatorinator => "M".into(),
        Item::Queue => return tr("queue.play_next").into(),
        _ => return String::new(),
    };
    let text = match item {
        Item::Resume => tr("continue.again"),
        _ => name(item),
    };
    let mut letters = text.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    format!("{}{}  {key}", first.collect::<String>(), letters.as_str())
}

/// The shape of a button, for drawing and for the pointer.
pub(super) fn button_shape(frame: &Frame) -> Panel {
    let radius = if frame.stacked { 0.8 * frame.u } else { 0. };
    Panel::new(Color32::WHITE).rounded(radius).slanted()
}

pub(super) struct Button<'a> {
    pub view: View,
    pub item: Item,
    pub rect: Rect,
    /// Brighter under the pointer, from 0 to 1.
    pub light: f32,
    /// Angle and height of the icon, which dances on the beat.
    pub dance: (f32, f32),
    pub logo: &'a TextureHandle,
}

impl Button<'_> {
    pub fn paint(&self, p: &Painter, frame: &Frame) {
        let (u, rect) = (frame.u, self.rect);
        let gain = 1. + 0.22 * self.light;
        let base = color(self.item);
        let lit = |c: u8| (f32::from(c) * gain).min(255.) as u8;
        let fill = Color32::from_rgb(lit(base.r()), lit(base.g()), lit(base.b()));
        button_shape(frame)
            .gradient(Gradient::horizontal(fill, fill))
            .shadow(Vec2::ZERO, 1.2 * u, Color32::from_black_alpha(102))
            .paint(p, Region::new(slanted(rect)));
        let p = p.with_clip_rect(rect.intersect(p.clip_rect()));
        let label = Label::new(frame.text(), TEXT).bold();
        let (turn, hop) = self.dance;
        let picture = |at: egui::Pos2, size: f32, logo: f32| {
            let at = at - vec2(0., hop * u);
            match icon(self.item) {
                Some(drawing) => drawing.paint(&p, at, size, 1.7, TEXT, turn),
                None => super::art::sprite(&p, self.logo, at, logo, turn, Color32::WHITE),
            }
        };
        if frame.stacked {
            let h = rect.height();
            let picture_room = icon_room(self.item) * h;
            let right = rect.right() - 5. * u - picture_room;
            let left = rect.left() + frame.logo(true).1 * 0.5 + 4. * u;
            let cell =
                Rect::from_min_max(pos2(left, rect.top()), pos2(right - 1.4 * u, rect.bottom()));
            label.paint(&p, Region::new(cell), Align2::LEFT_CENTER, name(self.item));
            picture(
                pos2(right + picture_room * 0.5, rect.center().y),
                0.48 * h,
                0.62 * h,
            );
            return;
        }
        let inner = visible(frame, self.item, rect);
        let size = if self.item == Item::Play { 5.6 } else { 4.2 } * u;
        let lines = lines(p.ctx(), frame, self.view, self.item);
        let line = 1.15 * frame.text();
        let height = size + u + line * lines.len() as f32;
        let top = rect.center().y - height * 0.5;
        let x = inner.center().x;
        picture(pos2(x, top + size * 0.5), 4.2 * u, 5.6 * u);
        for (i, text) in lines.iter().enumerate() {
            let y = top + size + u + line * (i as f32 + 0.5);
            label.at(&p, pos2(x, y), Align2::CENTER_CENTER, text);
        }
    }
}

/// Height of the icon of a stacked button, compared with the button.
fn icon_room(item: Item) -> f32 {
    if item == Item::Play { 0.62 } else { 0.48 }
}

/// The part of a button in the row that its content is centred on. The logo
/// hides the inner end of its two neighbours.
pub(super) fn visible(frame: &Frame, item: Item, rect: Rect) -> Rect {
    let hidden = hidden(frame);
    match item {
        Item::Settings | Item::Back => rect.with_max_x(rect.right() - hidden),
        Item::Play | Item::Editor => rect.with_min_x(rect.left() + hidden),
        _ => rect,
    }
}
fn hidden(frame: &Frame) -> f32 {
    if frame.small() {
        12. * frame.u
    } else {
        14. * frame.u
    }
}

/// Width for the name of a button that is not under the pointer.
pub(super) fn room(frame: &Frame, view: View, item: Item) -> f32 {
    let u = frame.u;
    if frame.stacked {
        let logo = frame.logo(true).1 * 0.5 + 4. * u;
        let icon = icon_room(item) * frame.height() + 6.4 * u;
        return frame.width(view, item, false) - logo - icon;
    }
    let usual = frame.width(view, Item::Library, false) - if frame.small() { 0.6 } else { 1.6 } * u;
    if !matches!(
        item,
        Item::Settings | Item::Back | Item::Play | Item::Editor
    ) {
        return usual;
    }
    // The logo is wider than the part left out by `visible`.
    let logo = frame.logo(true).1 * 0.5 + 0.3 * u;
    usual.min(frame.width(view, item, false) + hidden(frame) - 2. * logo)
}

/// The name of a button, on as many lines as its language needs.
pub(super) fn lines(ctx: &Context, frame: &Frame, view: View, item: Item) -> Vec<String> {
    if frame.stacked {
        return vec![name(item).to_owned()];
    }
    let room = room(frame, view, item);
    let label = Label::new(frame.text(), TEXT).bold();
    wrap(name(item), |line| label.measure(ctx, line).x <= room)
}

fn wrap(text: &str, fits: impl Fn(&str) -> bool) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        if let Some(line) = lines.last_mut() {
            let longer = format!("{line} {word}");
            if fits(&longer) {
                *line = longer;
                continue;
            }
        }
        lines.push(word.to_owned());
    }
    lines
}

/// The shape of a card, lit when it can be pressed.
fn card(p: &Painter, rect: Rect, u: f32, lit: f32) -> Panel {
    let shape = Panel::new(BACKGROUND.lerp_to_gamma(RAISED, lit))
        .rounded(u)
        .slanted();
    shape
        .shadow(vec2(0., 0.6 * u), 1.6 * u, Color32::from_black_alpha(102))
        .paint(p, Region::new(slanted(rect)));
    shape
}

fn ring(p: &Painter, shape: Panel, rect: Rect, u: f32, lit: f32) {
    if lit > 0. {
        shape
            .ring(0.2 * u, PINK.gamma_multiply(lit))
            .paint(p, Region::new(slanted(rect)));
    }
}

/// A line of the card, from a point on the left to the right edge.
fn cell(rect: Rect, u: f32, left: f32, y: f32) -> Region {
    let y = rect.top() + y * u;
    Region::new(Rect::from_min_max(
        pos2(left, y - 1.5 * u),
        pos2(rect.right() - 2.6 * u, y + 1.5 * u),
    ))
}

pub(super) fn resume(
    p: &Painter,
    frame: &Frame,
    rect: Rect,
    lit: f32,
    home: &Home<'_>,
    covers: &mut Cache,
) {
    let Some((last, map)) = home.last.and_then(|l| Some((l, home.maps.get(l.row)?))) else {
        return;
    };
    let u = frame.u;
    let shape = card(p, rect, u, lit);
    if let Some(cover) = covers.get(p.ctx(), &map.catalogue) {
        let full = slanted(rect);
        let art = full.with_min_x(full.left() + 0.45 * full.width());
        Panel::new(Color32::TRANSPARENT)
            .corners([0., u, u, 0.])
            .slanted()
            .picture(Picture {
                texture: cover.texture,
                size: cover.size,
                tint: Gradient::horizontal(
                    Color32::TRANSPARENT,
                    Color32::WHITE.gamma_multiply(0.73),
                ),
            })
            .paint(p, Region::new(art));
    }
    ring(p, shape, rect, u, lit);
    let left = rect.left() + 3.4 * u;
    let start = Align2::LEFT_CENTER;
    Label::new(1.45 * u, SECONDARY).paint(p, cell(rect, u, left, 2.3), start, tr("continue.title"));
    Label::new(2.1 * u, TEXT)
        .bold()
        .paint(p, cell(rect, u, left, 4.5), start, &map.title);

    let y = rect.top() + 6.95 * u;
    let mut x = left;
    if let Some(difficulty) = &map.difficulty {
        let stars = difficulty.stars;
        x = pill(
            p,
            pos2(x, y),
            u,
            &format!("★ {stars:.2}"),
            1.5,
            star_color(stars),
            star_ink(stars),
        ) + 1.2 * u;
    }
    let text = Label::new(1.55 * u, LINE);
    let small = Label::new(1.4 * u, Color32::from_rgb(23, 19, 31)).weight(800);
    let elapsed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .saturating_sub(last.unix_seconds);
    let end = format!("{} · {}", outcome(last.outcome), ago(elapsed));
    let right = rect.right() - 2.6 * u;
    // The name gives way first, then the mods.
    let room = right - x - text.measure(p.ctx(), &end).x - 1.2 * u;
    let mut chips: Vec<_> = codes(&last.config)
        .into_iter()
        .map(|code| (code, small.measure(p.ctx(), code).x + 1.6 * u))
        .collect();
    let mut more = String::new();
    let widths: Vec<_> = chips.iter().map(|(_, width)| *width).collect();
    let count = text.measure(p.ctx(), &format!("+{}", chips.len())).x;
    let shown = fit(&widths, 0.4 * u, count, room);
    if shown < chips.len() {
        more = format!("+{}", chips.len() - shown);
        chips.truncate(shown);
    }
    let mut used: f32 = chips.iter().map(|(_, width)| width + 0.4 * u).sum();
    if !more.is_empty() {
        used += text.measure(p.ctx(), &more).x + 0.4 * u;
    }
    let name = room - used - 1.2 * u;
    if name > 3. * u {
        let cell = Rect::from_min_max(pos2(x, y - 1.5 * u), pos2(x + name, y + 1.5 * u));
        x = text
            .paint(p, Region::new(cell), start, &map.version)
            .right()
            + 1.2 * u;
    }
    for (code, width) in &chips {
        let chip = Rect::from_min_size(pos2(x, y - 1.1 * u), vec2(*width, 2.2 * u));
        Panel::new(mod_picker::color(code))
            .rounded(0.6 * u)
            .slanted()
            .paint(p, Region::new(chip));
        small.at(p, chip.center(), Align2::CENTER_CENTER, code);
        x += width + 0.4 * u;
    }
    if !more.is_empty() {
        x = text.at(p, pos2(x, y), start, &more).right() + 0.4 * u;
    }
    if used > 0. {
        x += 0.8 * u;
    }
    text.paint(p, cell(rect, u, x, 6.95), start, &end);
}

/// How many chips to show in a width. The others need room for their count.
pub(super) fn fit(widths: &[f32], gap: f32, count: f32, room: f32) -> usize {
    let (mut used, mut shown) = (0., 0);
    for (i, width) in widths.iter().enumerate() {
        used += width;
        if used <= room && i + 1 == widths.len() {
            return widths.len();
        }
        used += gap;
        if used + count > room {
            break;
        }
        shown = i + 1;
    }
    shown
}

pub(super) fn queue(p: &Painter, u: f32, rect: Rect, lit: f32, home: &Home<'_>) {
    let shape = card(p, rect, u, lit);
    ring(p, shape, rect, u, lit);
    let left = rect.left() + 3.4 * u;
    let start = Align2::LEFT_CENTER;
    let count = home.queue.len();
    let title = ritsu_lang::count("queue.beatmaps", count);
    Label::new(1.45 * u, SECONDARY).paint(p, cell(rect, u, left, 2.4), start, tr("queue.title"));
    Label::new(2.1 * u, TEXT)
        .bold()
        .paint(p, cell(rect, u, left, 4.6), start, &title);
    let next = home
        .queue
        .iter()
        .flatten()
        .find_map(|&row| home.maps.get(row));
    if let Some(map) = next {
        let next = fill("queue.next", &[("title", &map.title)]);
        Label::new(1.55 * u, LINE).paint(p, cell(rect, u, left, 6.9), start, &next);
    }
}

pub(super) fn nothing(p: &Painter, u: f32, rect: Rect) -> [Rect; 2] {
    let _ = card(p, rect, u, 0.);
    let left = rect.left() + 3.4 * u;
    Label::new(2.1 * u, TEXT).bold().paint(
        p,
        cell(rect, u, left, 3.2),
        Align2::LEFT_CENTER,
        tr("empty.title"),
    );
    choices(p.ctx(), u, rect)
}

/// The two ways to get beatmaps. The first is as wide as its text needs.
pub(super) fn choices(ctx: &Context, u: f32, rect: Rect) -> [Rect; 2] {
    let left = rect.left() + 3.4 * u;
    let room = rect.width() - 6. * u;
    let label = Label::new(1.7 * u, TEXT).bold();
    let needed = label.measure(ctx, tr("empty.get")).x + 2.4 * u;
    let first = (16.5 * u).min(room * 0.38).max(needed.ceil());
    let second = (27. * u).min(room - first - u);
    let button = |x: f32, width: f32| {
        Rect::from_min_size(pos2(x, rect.top() + 5.7 * u), vec2(width, 4. * u))
    };
    [button(left, first), button(left + first + u, second)]
}

/// Words of a tip, a non-breaking space being part of one, with the keys apart: "*F6* opens" becomes F6 in bold.
fn words(text: &str) -> Vec<(&str, bool)> {
    text.split('*')
        .enumerate()
        .flat_map(|(i, part)| {
            part.split(' ')
                .filter(|word| !word.is_empty())
                .map(move |word| (word, i % 2 == 1))
        })
        .collect()
}

pub(super) fn tip(p: &Painter, screen: Rect, u: f32, scale: f32, text: &str) {
    let grown = u * scale;
    let label = |key: bool| {
        if key {
            Label::new(1.6 * grown, Color32::WHITE).weight(800)
        } else {
            Label::new(1.6 * grown, Color32::from_rgb(230, 225, 247))
        }
    };
    let space = 0.42 * grown;
    let widest = (60. * u).min(screen.width() - 4. * u) * scale - 4.4 * grown;
    type Word<'a> = (&'a str, bool, f32);
    let mut lines: Vec<(Vec<Word<'_>>, f32)> = vec![(vec![], 0.)];
    for (word, key) in words(text) {
        let width = label(key).measure(p.ctx(), word).x;
        let line = lines.last_mut().unwrap();
        if !line.0.is_empty() && line.1 + space + width > widest {
            lines.push((vec![(word, key, width)], width));
        } else {
            line.1 += width + if line.0.is_empty() { 0. } else { space };
            line.0.push((word, key, width));
        }
    }
    let title = Label::new(1.5 * grown, Color32::from_rgb(255, 159, 201)).bold();
    let head = title.measure(p.ctx(), tr("tip.title")).x + 2.3 * grown;
    let width = lines.iter().map(|l| l.1).fold(head, f32::max) + 4.4 * grown;
    let height = (1. + 2.2 + 2.2 * lines.len() as f32 + 1.1) * grown;
    let bottom = screen.bottom() - 2.4 * u - (1. - scale) * 3. * u;
    let rect = Rect::from_min_size(
        pos2(screen.center().x - width * 0.5, bottom - height),
        vec2(width, height),
    );
    Panel::new(Color32::from_rgba_unmultiplied(23, 26, 28, 191))
        .rounded(grown)
        .paint(p, Region::new(rect));
    let middle = rect.top() + 2.1 * grown;
    let left = rect.center().x - head * 0.5;
    drawing::BULB.paint(
        p,
        pos2(left + 0.85 * grown, middle),
        1.7 * grown,
        2.,
        PINK,
        0.,
    );
    title.at(
        p,
        pos2(left + 2.3 * grown, middle),
        Align2::LEFT_CENTER,
        tr("tip.title"),
    );
    for (i, (words, width)) in lines.iter().enumerate() {
        let y = rect.top() + (4.3 + 2.2 * i as f32) * grown;
        let mut x = rect.center().x - width * 0.5;
        for (word, key, width) in words {
            label(*key).at(p, pos2(x, y), Align2::LEFT_CENTER, word);
            x += width + space;
        }
    }
}

/// Title of a song that starts while the top bar is away.
pub(super) fn song(p: &Painter, screen: Rect, u: f32, (title, artist): (&str, &str)) {
    let shade = vec2(0., 0.12 * u);
    let label =
        |size: f32| Label::new(size * u, TEXT).shadow(shade, Color32::from_black_alpha(150));
    for (size, y, text) in [(2.6, 2.6, title), (1.7, 5., artist)] {
        let row = Rect::from_min_max(
            pos2(screen.center().x, screen.top() + (y - 1.8) * u),
            pos2(screen.right() - 1.6 * u, screen.top() + (y + 1.8) * u),
        );
        label(size).paint(p, Region::new(row), Align2::RIGHT_CENTER, text);
    }
}
