//! The small parts of the page, used by several of its sections.
use super::*;
use egui::{Align2, ColorImage, Painter, Sense, TextureOptions};
use ritsu_contracts::profiles::mastery;
use ritsu_framework::ui::{Gradient, Press, kit, press_with};
use std::sync::mpsc;

/// Width of the picture of a badge for its height, with the room around the
/// badge itself.
const WIDE: f32 = 200. / 96.;
/// Of the badge itself, in the height of the picture. It is this much lower
/// than the middle: what rises from it has more room.
const PILL: f32 = 44. / 96.;
const LOWER: f32 = 7. / 96.;

macro_rules! pictures {
    ($($key:literal)+) => {
        [$(include_bytes!(concat!("../../assets/profile/mastery/", $key, ".webp"))),+]
    };
}
/// Eight tiers side by side for each of `mastery::KEYS`, without the letters.
/// Drawn with the shader of the Ritsu badges (MIT), all as wide.
#[rustfmt::skip]
const PICTURES: [&[u8]; 30] = pictures![
    "NM" "EZ" "HR" "DT" "HT" "HD" "FL" "DTHD" "DTHR" "HRHD" "DTHDHR" "HDFL" "HTHD" "EZHD" "NF" "SD" "PF" "RX" "AP" "SO" "CG" "DCY" "DFK" "HST" "MC" "NL" "HFR" "RSL" "SA" "SOT"
];

/// A badge, its tier and how high it is in pixels.
type Picked = (usize, usize, u32);

/// Asks the thread for a badge, and what it made.
type Work = (mpsc::Sender<Picked>, mpsc::Receiver<(Picked, ColorImage)>);

/// The pictures of the badges, each made for the size it has on the screen.
/// Read when the page opens and left with it.
#[derive(Default)]
pub(super) struct Badges {
    work: Option<Work>,
    /// None while it is being made.
    made: std::cell::RefCell<HashMap<Picked, Option<TextureHandle>>>,
}

fn picture((key, tier, height): Picked) -> Option<ColorImage> {
    let row = image::load_from_memory(PICTURES[key]).ok()?;
    let (wide, tall) = (row.width() / 8, row.height());
    let mut one = row.crop_imm(tier as u32 * wide, 0, wide, tall).into_rgba8();
    // The edges of what is transparent have no colour of their own.
    for pixel in one.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        let part = |x: u8| (u16::from(x) * u16::from(a) / 255) as u8;
        pixel.0 = [part(r), part(g), part(b), a];
    }
    let width = (height as f32 * WIDE).round() as u32;
    let filter = image::imageops::FilterType::CatmullRom;
    let small = image::imageops::resize(&one, width, height, filter);
    let size = [width as usize, height as usize];
    Some(ColorImage::from_rgba_premultiplied(size, &small))
}

impl Badges {
    pub fn load(&mut self, ctx: &Context) {
        let (_, made) = self.work.get_or_insert_with(|| {
            let (ask, asked) = mpsc::channel::<Picked>();
            let (tx, rx) = mpsc::channel();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                for one in asked {
                    let Some(image) = picture(one) else { continue };
                    if tx.send((one, image)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
            (ask, rx)
        });
        for (one, image) in made.try_iter() {
            let name = mastery::KEYS[one.0];
            let texture = crate::load_texture(ctx, name, image, TextureOptions::LINEAR);
            self.made.get_mut().insert(one, Some(texture));
        }
    }

    /// A badge around this point, in a picture of this height.
    pub fn paint(&self, p: &Painter, center: Pos2, height: f32, key: usize, plays: u32) {
        self.larger(p, center, height, 1., key, plays);
    }

    /// The same, a little larger under the pointer.
    pub fn larger(
        &self,
        p: &Painter,
        center: Pos2,
        height: f32,
        zoom: f32,
        key: usize,
        plays: u32,
    ) {
        let Some((ask, _)) = &self.work else { return };
        let scale = p.ctx().pixels_per_point();
        let tier = mastery::tier(plays);
        let one = (key, tier, ((height * scale).round() as u32).max(1));
        let mut made = self.made.borrow_mut();
        // The window or the size of the interface changed many times.
        if made.len() > 200 {
            made.clear();
        }
        let picture = made.entry(one).or_insert_with(|| {
            let _ = ask.send(one);
            None
        });
        let Some(picture) = picture else { return };
        let mut size = picture.size_vec2() / scale * zoom;
        let mut min = center - size * 0.5 - vec2(0., LOWER * height * zoom);
        if zoom == 1. {
            // Each pixel of the picture on one of the screen.
            let snap = |x: f32| (x * scale).round() / scale;
            min = pos2(snap(min.x), snap(min.y));
            size = picture.size_vec2() / scale;
        }
        let whole = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));
        p.image(
            picture.id(),
            Rect::from_min_size(min, size),
            whole,
            Color32::WHITE,
        );
        let pill = PILL * height * zoom;
        let text = mastery::codes(mastery::KEYS[key]).join(" ");
        let ink = Color32::WHITE.gamma_multiply(if tier == 0 { 0.75 } else { 1. });
        let shade = Color32::from_black_alpha(190);
        let size = pill * if tier >= 5 { 0.42 } else { 0.4 };
        for (down, ink) in [(pill * 0.035, shade), (0., ink)] {
            let label = Label::new(size, ink).weight(900);
            label.at(p, center + vec2(0., down), Align2::CENTER_CENTER, &text);
        }
    }
}

/// A text cut at the right. Returns where it ends.
pub(super) use crate::queue::line;

/// Several texts one after the other, the last ones cut.
pub(super) fn words(p: &Painter, at: Pos2, right: f32, gap: f32, all: &[(Label, &str)]) -> f32 {
    let mut x = at.x;
    for (label, text) in all {
        if text.is_empty() || x >= right {
            continue;
        }
        x = line(p, pos2(x, at.y), right, *label, text) + gap;
    }
    (x - gap).max(at.x)
}

/// The name of a part, and a number after it. `y` is its middle.
pub(super) fn heading(p: &Painter, at: Pos2, u: f32, name: &str, note: &str) -> f32 {
    let end = Label::new(1.9 * u, TEXT).bold();
    let end = end.at(p, at, Align2::LEFT_CENTER, name).right();
    if note.is_empty() {
        return end;
    }
    let note_label = Label::new(1.5 * u, SECONDARY).weight(600);
    let at = pos2(end + u, at.y + 0.1 * u);
    note_label.at(p, at, Align2::LEFT_CENTER, note).right()
}

/// Said when a part has nothing to show. Returns its bottom.
pub(super) fn nothing(ui: &Ui, area: Rect, y: f32, u: f32, text: &str) -> f32 {
    let label = Label::new(1.65 * u, SECONDARY);
    let mut y = y + 2.4 * u;
    for text in label.lines(ui.ctx(), text, area.width()) {
        label.at(
            ui.painter(),
            pos2(area.left(), y),
            Align2::LEFT_CENTER,
            &text,
        );
        y += 2.4 * u;
    }
    y + 0.4 * u
}

fn segment(u: f32) -> Label {
    Label::new(1.5 * u, SECONDARY).weight(600)
}
pub(super) fn segments_width(ctx: &Context, u: f32, names: &[&str]) -> f32 {
    let width = |name: &&str| segment(u).bold().measure(ctx, name).x + 2.8 * u;
    names.iter().map(width).sum()
}
/// A few short choices, quieter than `Choice`. `right` is the middle of its
/// right side. Returns the new choice.
pub(super) fn segments(
    ui: &Ui,
    id: Id,
    right: Pos2,
    facts: &Facts<'_>,
    names: &[&str],
    now: usize,
) -> Option<usize> {
    let u = facts.u;
    let width = segments_width(ui.ctx(), u, names);
    let rect = Rect::from_min_size(
        pos2(right.x - width, right.y - 1.65 * u),
        vec2(width, 3.3 * u),
    );
    let p = ui.painter();
    let tone = facts.tone;
    Panel::new(tone.surface)
        .rounded(0.8 * u)
        .paint(p, Region::new(rect));
    let mut x = rect.left();
    let mut chosen = None;
    for (i, name) in names.iter().enumerate() {
        let wide = segments_width(ui.ctx(), u, &[name]);
        let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(wide, rect.height()));
        x = cell.right();
        let shape = Panel::new(tone.control).rounded(0.8 * u);
        let hit = press_with(ui, id.with(i), &shape, cell, Sense::click());
        let on = i == now;
        if on {
            shape.paint(p, Region::new(cell));
        }
        let ink = if on {
            TEXT
        } else {
            SECONDARY.lerp_to_gamma(TEXT, hit.hover)
        };
        let label = if on { segment(u).bold() } else { segment(u) };
        label
            .ink(ink)
            .at(p, cell.center(), Align2::CENTER_CENTER, name);
        hit.ring(p, shape, cell, u);
        if hit.clicked && !on {
            chosen = Some(i);
        }
    }
    chosen
}

/// "Show more 24 left", in the middle under a list. Returns whether it was
/// clicked and the bottom.
pub(super) fn more(
    ui: &Ui,
    id: Id,
    area: Rect,
    y: f32,
    facts: &Facts<'_>,
    name: &str,
    left: usize,
) -> (bool, f32) {
    let u = facts.u;
    let title = Label::new(1.65 * u, TEXT).bold();
    let small = Label::new(1.4 * u, SECONDARY);
    let note = if left > 0 {
        ritsu_lang::fill("prof.left", &[("n", &words::whole(left as f64))])
    } else {
        String::new()
    };
    let first = title.measure(ui.ctx(), name).x;
    let rest = small.measure(ui.ctx(), &note).x;
    let gap = if left > 0 { 0.9 * u } else { 0. };
    let size = vec2(first + gap + rest + 4.8 * u, 3.9 * u);
    let rect = Rect::from_center_size(pos2(area.center().x, y + 2.95 * u), size);
    let shape = Panel::new(facts.tone.control).rounded(size.y * 0.5);
    let hit = press_with(ui, id, &shape, rect, Sense::click());
    let p = ui.painter();
    Panel::new(facts.tone.control.lerp_to_gamma(HOVER, hit.hover))
        .rounded(size.y * 0.5)
        .paint(p, Region::new(rect));
    let x = rect.left() + 2.4 * u;
    title.at(p, pos2(x, rect.center().y), Align2::LEFT_CENTER, name);
    let at = pos2(x + first + gap, rect.center().y);
    small.at(p, at, Align2::LEFT_CENTER, &note);
    hit.ring(p, shape, rect, u);
    (hit.clicked, rect.bottom())
}

/// A small square with a drawing and nothing around it. Returns whether it was
/// clicked.
pub(super) fn icon(ui: &Ui, id: Id, at: Pos2, u: f32, icon: drawing::Drawing, tip: &str) -> bool {
    crate::queue::icon(ui, id, at, u, icon, SECONDARY, tip).clicked
}

/// The picture of a profile, or its first letter on its colours.
pub(super) fn face(
    p: &Painter,
    rect: Rect,
    round: f32,
    card: &Card,
    picture: Option<&TextureHandle>,
) {
    let shape = Panel::new(CONTROL).rounded(round);
    if let Some(texture) = picture {
        let picture = Picture {
            texture: texture.id(),
            size: texture.size_vec2(),
            tint: Gradient::vertical(Color32::WHITE, Color32::WHITE),
        };
        shape.picture(picture).paint(p, Region::new(rect));
        return;
    }
    shape
        .gradient(three(colours(card)))
        .paint(p, Region::new(rect));
    let letter: String = card
        .name
        .chars()
        .take(1)
        .flat_map(char::to_uppercase)
        .collect();
    Label::new(rect.height() * 0.49, Color32::from_rgb(28, 25, 45))
        .weight(800)
        .at(p, rect.center(), Align2::CENTER_CENTER, &letter);
}
pub(super) fn three([a, b, c]: [Color32; 3]) -> Gradient {
    Gradient::horizontal(a, c).stops(&[(0., a), (0.5, b), (1., c)])
}

/// What stands for a kind of profile in a list, 3 units wide at most.
pub(super) fn kind(p: &Painter, at: Pos2, u: f32, card: &Card) -> bool {
    if let Some(code) = card.sheet.death.code() {
        let chip = crate::chips::Chip::new(p.ctx(), 0.8 * u, code).small();
        let width = chip.width(p.ctx());
        chip.paint(p, at.x - width * 0.5, at.y);
        return true;
    }
    let icon = if card.speedrun {
        drawing::CLOCK
    } else if card.sheet.ruled() {
        drawing::MODS
    } else {
        return false;
    };
    icon.paint(p, at, 2. * u, TEXT, 0.);
    true
}

/// A line of a list: its background, and what the pointer does.
pub(super) fn row(ui: &Ui, id: Id, rect: Rect, facts: &Facts<'_>) -> Press {
    let u = facts.u;
    let shape = Panel::new(facts.tone.surface).rounded(0.8 * u);
    let hit = press_with(ui, id, &shape, rect, Sense::click());
    let fill = facts
        .tone
        .surface
        .lerp_to_gamma(facts.tone.raised, hit.hover);
    Panel::new(fill)
        .rounded(0.8 * u)
        .paint(ui.painter(), Region::new(rect));
    hit
}
/// The last word on a control that has little room.
pub(super) fn tip(ui: &Ui, hit: &Press, u: f32, text: &str) {
    kit::tip(ui, hit, u, text);
}

/// The art of a beatmap, on the left of its line.
pub(super) fn art(p: &Painter, rect: Rect, u: f32, cover: Option<lazer::Cover>) {
    let mut shape = Panel::new(Color32::from_rgb(47, 44, 64)).corners([0.8 * u, 0., 0., 0.8 * u]);
    if let Some(cover) = cover {
        shape = shape.picture(crate::shelf::picture(cover));
    }
    shape.paint(p, Region::new(rect));
}

/// A tick every round number, at most four of them.
pub(super) fn nice(range: f64) -> f64 {
    let ten = 10_f64.powf(range.max(1e-9).log10().floor());
    let steps = [1., 2., 2.5, 5., 10.].map(|step| step * ten);
    steps
        .into_iter()
        .find(|step| range / step <= 3.2)
        .unwrap_or(10. * ten)
}

/// A panel that follows the pointer, over the rest.
pub(super) fn bubble(ctx: &Context, at: Pos2, u: f32, title: &str, text: &str) {
    let first = Label::new(1.5 * u, TEXT).bold();
    let second = Label::new(1.5 * u, SECONDARY);
    let width = first.measure(ctx, title).x.max(second.measure(ctx, text).x) + 2.6 * u;
    let size = vec2(width, 5.6 * u);
    let screen = ctx.screen_rect().shrink(0.8 * u);
    let above = at.y - size.y - 1.2 * u;
    let y = if above < screen.top() {
        at.y + 1.8 * u
    } else {
        above
    };
    let x = (at.x - width * 0.5)
        .min(screen.right() - width)
        .max(screen.left());
    let rect = Rect::from_min_size(pos2(x, y), size);
    let layer = egui::LayerId::new(egui::Order::Tooltip, Id::new("profile-bubble"));
    let p = ctx.layer_painter(layer);
    Panel::new(Color32::from_rgb(15, 14, 22))
        .rounded(0.8 * u)
        .shadow(vec2(0., 0.6 * u), 2. * u, Color32::from_black_alpha(153))
        .paint(&p, Region::new(rect));
    let x = rect.left() + 1.3 * u;
    first.at(
        &p,
        pos2(x, rect.top() + 1.8 * u),
        Align2::LEFT_CENTER,
        title,
    );
    second.at(&p, pos2(x, rect.top() + 3.8 * u), Align2::LEFT_CENTER, text);
}
