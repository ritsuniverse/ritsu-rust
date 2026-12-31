//! Stable Song Select, adapted from Ritsu's StableCarouselPanel and Torii's
//! LegacySongSelectTop, LegacyBeatmapInfoPanel, LegacyLeaderboard and
//! LegacyFooter (MIT).
//!
//! Lengths follow the 1366 × 768 space of the C# screen. Carousel panels derive
//! their unit from the height of the row, one pitch. Each component takes the
//! skin's image when there is one, even transparent, or a native shape.
pub(crate) mod motion;
use super::lazer::{self, Cover, Motion, Type, line, over, strip};
use crate::controls::{self, Icon, plate};
use crate::select_skin::{Button, Image, Part, Sources};
use egui::{
    Align2, Color32, Context, FontId, Painter, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui,
    Vec2, pos2, vec2,
};
use ritsu_contracts::{MapInfo, song_select::Score};
use ritsu_framework::ui::motion::{out_elastic, out_quint};

// StableCarouselPanel.
const NOT_PLAYED: Color32 = Color32::from_rgb(235, 73, 153);
const PLAYED: Color32 = Color32::from_rgb(240, 144, 0);
const OF_OPEN_SET: Color32 = Color32::from_rgb(0, 150, 236);
const OPEN_GROUP: Color32 = Color32::from_rgb(163, 235, 44);
/// From one C# panel's top to the next's. Their images overlap.
const PITCH: f32 = 77.;

const CYAN: Color32 = Color32::from_rgb(31, 184, 255);
const PINK: Color32 = Color32::from_rgb(255, 102, 171);
const BACK: Color32 = Color32::from_rgb(238, 51, 153);
const BACK_ACTIVE: Color32 = Color32::from_rgb(187, 17, 119);

const TOP_HEIGHT: f32 = 155.;
/// The part of a composite selection-mode image which belongs to the footer.
const MODE_BAND: f32 = 245.;

fn paint(p: &Painter, image: &Image, r: Rect, tint: Color32) {
    if r.is_positive() {
        p.image(
            image.texture.id(),
            r,
            Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
            tint,
        );
    }
}

fn vertical(p: &Painter, r: Rect, top: Color32, bottom: Color32) {
    let mut mesh = egui::Mesh::default();
    for (at, color) in [
        (r.left_top(), top),
        (r.right_top(), top),
        (r.right_bottom(), bottom),
        (r.left_bottom(), bottom),
    ] {
        mesh.colored_vertex(at, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    p.add(egui::Shape::mesh(mesh));
}

/// Leaderboard rows: black, fading to the right.
fn shade(p: &Painter, r: Rect, s: f32) {
    strip(p, r, 4. * s, None, |at| {
        Color32::from_black_alpha(egui::lerp(128_f32..=31., at.x) as u8)
    });
}

/// StrokedLegacyText. `halo` is the outline's offset in points. The outline
/// opposes the ink, so black text also stays readable on a transparent panel.
fn label(
    p: &Painter,
    at: Pos2,
    width: f32,
    text: &str,
    font: FontId,
    ink: Color32,
    halo: Option<f32>,
) -> f32 {
    if let Some(offset) = halo.filter(|n| *n > 0.) {
        let edge = if ink.r() > 127 {
            Color32::from_black_alpha(150)
        } else {
            Color32::from_white_alpha(120)
        };
        for d in [(-1., -1.), (1., -1.), (-1., 1.), (1., 1.)] {
            let at = at + Vec2::from(d) * offset;
            line(p, at, width, text, font.clone(), edge);
        }
    }
    line(p, at, width, text, font, ink)
}

fn centered(p: &Painter, at: Pos2, text: &str, font: FontId, ink: Color32, halo: f32) {
    let galley = p.layout_no_wrap(text.to_owned(), font.clone(), ink);
    let width = galley.size().x;
    let at = at - vec2(width * 0.5, 0.);
    label(p, at, width + 1., text, font, ink, Some(halo));
}

/// The boxes of LegacyStableDropdown.
fn framed(p: &Painter, r: Rect, fill: Color32, edge: Color32) {
    let s = r.height() / 24.;
    p.rect_filled(r, 5. * s, fill);
    p.rect_stroke(r, 5. * s, Stroke::new(1.5 * s, edge), StrokeKind::Inside);
}

/// Screen artwork, resolved once per frame from the skin's own cache.
pub(crate) struct Chrome {
    pub back: Option<Image>,
    top: Option<Image>,
    bottom: Option<Image>,
    pub mode_button: Button,
    mode_icon: Option<Image>,
    tab: Option<Image>,
    /// Mods, Random, Options.
    pub buttons: [Button; 3],
}

impl Chrome {
    pub fn ruleset_icon(&self, p: &Painter, origin: Pos2, s: f32) {
        // Redraw the cropped ruleset glyph above the hover texture.

        let centre = origin + vec2(46.08, -56.) * s;
        if let Some(icon) = &self.mode_icon {
            let clip = Rect::from_min_size(origin - vec2(0., 90.) * s, vec2(92.16, 90.) * s);
            paint(
                &p.with_clip_rect(clip),
                icon,
                Rect::from_center_size(centre, icon.size * s),
                Color32::from_rgb_additive(255, 255, 255),
            );
        } else {
            p.circle_stroke(centre, 10. * s, Stroke::new(2. * s, Color32::WHITE));
            p.circle_filled(centre, 6. * s, Color32::WHITE);
        }
    }

    pub fn footer_art(&self, screen: Rect, s: f32) -> Option<(&Image, Rect)> {
        let image = self.mode_button.decoration.as_ref()?;
        Some((image, mode_frame(screen, s, image.size).0))
    }

    pub fn printed_more(&self) -> bool {
        self.baked_tabs() && self.mode_icon.as_ref().is_some_and(|i| i.printed_more)
    }

    pub fn baked_tabs(&self) -> bool {
        self.composite()
            && self
                .mode_icon
                .as_ref()
                .is_some_and(|im| im.size.x >= 2000. && im.size.y >= 1400.)
    }
    pub fn composite(&self) -> bool {
        self.mode_button
            .decoration
            .as_ref()
            .is_some_and(|im| im.size.x > 1000. && im.size.y > 760.)
    }
    pub fn load(ctx: &Context, mut art: Sources<'_>) -> Self {
        Self {
            back: art.back(ctx),
            mode_icon: art.image(ctx, Part::ModeIcon),
            tab: art.image(ctx, Part::Tab),
            top: art.image(ctx, Part::Top),
            bottom: art.image(ctx, Part::Bottom),
            mode_button: art.button(ctx, Part::Mode),
            buttons: [Part::Mods, Part::Random, Part::Options].map(|part| art.button(ctx, part)),
        }
    }

    /// LegacySongSelectTop. `y` is the bottom of the toolbar. A skin's image
    /// keeps its own size from the left edge, as in C#.
    pub fn top(&self, p: &Painter, screen: Rect, y: f32, s: f32, active: Option<usize>) {
        if let Some(image) = &self.top {
            let r = Rect::from_min_size(pos2(screen.left(), y), image.size * s);
            paint(p, image, r, Color32::WHITE);
        } else {
            vertical(
                p,
                screen.with_max_y(y + TOP_HEIGHT * s),
                Color32::from_black_alpha(199),
                Color32::TRANSPARENT,
            );
        }
        if self.baked_tabs() {
            // The additive mode icon needs an opaque backing through the header.
            let origin = pos2(screen.left(), y);
            p.rect_filled(
                Rect::from_min_size(origin, vec2(screen.width(), 77. * s)),
                0.,
                Color32::BLACK,
            );
            p.rect_filled(
                Rect::from_min_size(origin + vec2(0., 77.) * s, vec2(355., 68.) * s),
                0.,
                Color32::BLACK,
            );
            p.add(egui::Shape::convex_polygon(
                vec![
                    origin + vec2(350., 76.) * s,
                    origin + vec2(415., 76.) * s,
                    origin + vec2(350., 110.) * s,
                ],
                Color32::BLACK,
                Stroke::NONE,
            ));
            if let Some(img) = &self.tab {
                // LegacyGroupTabs places the selected texture last, behind the skin's cutouts.
                for i in (0..5).filter(|i| Some(*i) != active).chain(active) {
                    let at = origin + vec2(733.8 + i as f32 * 118.4, 54.) * s;
                    paint(
                        p,
                        img,
                        Rect::from_min_size(at, img.size * s),
                        over(
                            Color32::from_rgb(220, 20, 60),
                            Color32::WHITE,
                            motion::tab(
                                p.ctx(),
                                egui::Id::new(("stable-tab", i)),
                                Some(i) == active,
                            ),
                        ),
                    );
                }
            }
        }
        // The upper slice follows the header, never the physical bottom.
        // On 16:10 and 4:3 the extra height belongs between the two slices.
        if self.composite() {
            self.mode(p, header_frame(screen, y, s), s, true);
        } else {
            self.mode(p, screen, s, true);
        }
    }

    // The list starts at 108, underneath the lower lip and shadow of Search.
    pub fn search_edge(&self, p: &Painter, screen: Rect, y: f32, s: f32) {
        if self.baked_tabs() {
            let frame = header_frame(screen, y, s);
            let edge = Rect::from_min_size(frame.min + vec2(995., 108.) * s, vec2(371., 21.) * s);
            self.mode(
                &p.with_clip_rect(edge.intersect(p.clip_rect())),
                frame,
                s,
                true,
            );
        }
    }

    pub fn footer(&self, p: &Painter, screen: Rect, r: Rect, s: f32) {
        if let Some(image) = &self.bottom {
            let height = image.size.y * r.height() / 76.;
            paint(p, image, r.with_min_y(r.bottom() - height), Color32::WHITE);
        } else if self.mode_button.decoration.is_none() {
            vertical(
                p,
                r,
                Color32::from_black_alpha(128),
                Color32::from_black_alpha(217),
            );
        }
        self.mode(p, screen, s, false);
    }

    /// Crop the same source at MODE_BAND for both slices, independently
    /// of the viewport height. Each source pixel is used on only one layer.
    fn mode(&self, p: &Painter, screen: Rect, s: f32, upper: bool) {
        let Some(image) = &self.mode_button.decoration else {
            return;
        };
        let (r, split) = mode_frame(screen, s, image.size);
        let clip = if upper {
            screen.with_max_y(split)
        } else {
            screen.with_min_y(split)
        };
        let p = p.with_clip_rect(clip.intersect(p.clip_rect()));
        paint(&p, image, r, Color32::WHITE);
        // LegacyTopDecoration centres even full-screen mode icons on the ruleset key.
        if let Some(icon) = &self.mode_icon {
            let center = screen.left_bottom()
                + vec2(crate::song_select::mode_x(screen, s) + 46.08, -56.) * s;
            paint(
                &p,
                icon,
                Rect::from_center_size(center, icon.size * s),
                Color32::from_rgb_additive(255, 255, 255),
            );
        }
    }
}

fn header_frame(screen: Rect, y: f32, unit: f32) -> Rect {
    screen.with_min_y(y).with_max_y(y + 768. * unit)
}

fn mode_frame(screen: Rect, s: f32, size: Vec2) -> (Rect, f32) {
    let x = crate::song_select::mode_x(screen, s);
    let size = size * s;
    let corner = screen.left_bottom() + vec2(x * s, -size.y);
    (
        Rect::from_min_size(corner, size),
        screen.bottom() - MODE_BAND * s,
    )
}

/// The skin's image keeps its proportion to the pitch and overlaps the
/// neighbours a little, as on Stable. Oversized art must not hide them.
fn panel_height(image: f32, pitch: f32) -> f32 {
    (image / PITCH).min(1.35) * pitch
}

/// Points per C# unit. A row is one pitch less the list's gap of 2.
fn unit(r: Rect, s: f32) -> f32 {
    (r.height() + 2. * s) / PITCH
}

/// StableCarouselPanel's background: 690 × 93 from the row's corner. The next
/// row is drawn later and covers what goes past the pitch.
fn panel(p: &Painter, r: Rect, s: f32, image: Option<&Image>, tint: Color32) {
    let u = unit(r, s);
    // The right edge stays off screen.
    let width = (690. * u).max(r.width() + 14. * s);
    let r = Rect::from_min_size(r.min, vec2(width, 93. * u));
    if let Some(image) = image {
        let height = panel_height(image.size.y, PITCH * u);
        let r = Rect::from_center_size(r.center(), vec2(width, height));
        paint(p, image, r, tint);
    } else {
        p.rect_filled(r, 6. * u, tint.gamma_multiply(0.8));
        p.rect_stroke(
            r,
            6. * u,
            Stroke::new(2. * u, Color32::from_white_alpha(153)),
            StrokeKind::Inside,
        );
    }
}

/// StableThumbnail: 114 × 85, above the panel's image.
fn thumbnail(p: &Painter, r: Rect, u: f32, cover: Option<Cover>, key: egui::Id) {
    if let Some(cover) = cover {
        let r = Rect::from_min_size(r.min + vec2(8., 4.) * u, vec2(114., 85.) * u);
        let elapsed = motion::age(p.ctx(), key.with("cover"), key.with(cover.texture), 0.2);
        p.image(
            cover.texture,
            r,
            cover.fill(r),
            Color32::WHITE.gamma_multiply(elapsed / 0.2),
        );
    }
}

/// Text of a carousel panel. A skin's selected panel can be dark or light, so
/// its white text gets a dark outline. The plain white panel takes black text.
#[derive(Clone, Copy)]
struct Ink {
    color: Color32,
    outline: bool,
}

impl Ink {
    fn new(active: bool, image: Option<&Image>) -> Self {
        Self {
            color: if active && image.is_none() {
                Color32::BLACK
            } else {
                Color32::WHITE
            },
            outline: !active && image.is_some_and(|im| im.faint_panel),
        }
    }

    /// Fonts are smaller than osu!'s sizes, which measure the line height.
    #[allow(clippy::too_many_arguments)]
    fn text(self, p: &Painter, at: Pos2, right: f32, u: f32, text: &str, font: FontId, alpha: f32) {
        let width = right - at.x;
        if self.outline {
            label(
                p,
                at,
                width,
                text,
                font,
                self.color.gamma_multiply(alpha.max(0.72)),
                Some((0.85 * u).max(0.8)),
            );
            return;
        }
        if self.color == Color32::WHITE {
            let shadow = Color32::from_black_alpha((110. * alpha) as u8);
            let at = at + vec2(0., 0.9 * u);
            line(p, at, width, text, font.clone(), shadow);
        }
        line(p, at, width, text, font, self.color.gamma_multiply(alpha));
    }
}

/// Left edge of the names, after the picture.
const TEXT_X: f32 = 136.;

fn lit(tint: Color32, light: f32) -> Color32 {
    over(tint, Color32::WHITE, light.clamp(0., 1.))
}

fn right_edge(p: &Painter, map: &MapInfo, s: f32) -> f32 {
    p.clip_rect().right() - s * if map.favorite { 60. } else { 16. }
}

/// StablePanelSet. The open set keeps its row as a heading, since the list
/// shared with Lazer reserves it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn set_panel(
    p: &Painter,
    kind: &Type,
    r: Rect,
    s: f32,
    map: &MapInfo,
    played: bool,
    cover: Option<Cover>,
    image: Option<&Image>,
    motion: Motion,
) {
    let resting = if played { PLAYED } else { NOT_PLAYED };
    let tint = over(resting, OF_OPEN_SET, motion.selected);
    let light = motion.hover * 0.15;
    panel(p, r, s, image, lit(tint, light));
    let u = unit(r, s);
    thumbnail(p, r, u, cover, motion.id);
    let ink = Ink::new(false, image);
    let right = right_edge(p, map, s);
    let at = |y: f32| r.min + vec2(TEXT_X, y) * u;
    ink.text(p, at(22.), right, u, &map.title, kind.body(21.8 * u), 1.);
    let names = format!("{} // {}", map.artist, map.creator);
    ink.text(p, at(42.), right, u, &names, kind.body(16.8 * u), 1.);
    if map.favorite {
        lazer::hearted(p, r.with_max_x(p.clip_rect().right()), s);
    }
}

/// StablePanelBeatmap, a difficulty of the open set. The names it shares with
/// the others stay faint until it is selected.
#[allow(clippy::too_many_arguments)]
pub(crate) fn difficulty_panel(
    p: &Painter,
    kind: &Type,
    r: Rect,
    s: f32,
    map: &MapInfo,
    image: Option<&Image>,
    motion: Motion,
    cover: Option<Cover>,
) {
    let look = (OF_OPEN_SET, [0.2, 0.8]);
    difficulty(p, kind, r, s, map, image, motion, cover, look);
}

/// StablePanelStandalone, a difficulty listed without its set.
#[allow(clippy::too_many_arguments)]
pub(crate) fn standalone_panel(
    p: &Painter,
    kind: &Type,
    r: Rect,
    s: f32,
    map: &MapInfo,
    image: Option<&Image>,
    motion: Motion,
    cover: Option<Cover>,
) {
    let resting = if map.best > 0 { PLAYED } else { NOT_PLAYED };
    let look = (resting, [1., 1.]);
    difficulty(p, kind, r, s, map, image, motion, cover, look);
}

/// `look` is the resting tint, then the resting opacity of the shared names and
/// of the difficulty's own name and stars.
#[allow(clippy::too_many_arguments)]
fn difficulty(
    p: &Painter,
    kind: &Type,
    r: Rect,
    s: f32,
    map: &MapInfo,
    image: Option<&Image>,
    motion: Motion,
    cover: Option<Cover>,
    (resting, faded): (Color32, [f32; 2]),
) {
    let light = motion.hover * 0.15;
    let tint = lit(over(resting, Color32::WHITE, motion.selected), light);
    panel(p, r, s, image, tint);
    let u = unit(r, s);
    thumbnail(p, r, u, cover, motion.id);
    let active = motion.selected > 0.5;
    let ink = Ink::new(active, image);
    let [shared, own] = if active { [1., 1.] } else { faded };
    let right = right_edge(p, map, s);
    let at = |y| r.min + vec2(TEXT_X, y) * u;
    let title = kind.body(21.8 * u);
    ink.text(p, at(22.), right, u, &map.title, title, shared);
    let names = format!("{} // {}", map.artist, map.creator);
    let small = kind.body(16.8 * u);
    ink.text(p, at(42.), right, u, &names, small, shared);
    let bold = kind.strong(16. * u);
    ink.text(p, at(59.), right, u, &map.version, bold, own);
    // Ten places, whatever the difficulty. Nothing until it is known.
    if let Some(d) = map.difficulty {
        for i in 0..10 {
            let part = (d.stars - f64::from(i)).clamp(0., 1.) as f32;
            let filled = part > 0.001;
            let size = 20. * if filled { part.max(0.5) } else { 0.5 };
            p.text(
                at(78.) + vec2(9. + 27. * i as f32, 0.) * u,
                Align2::CENTER_CENTER,
                "★",
                FontId::proportional(size * u),
                ink.color
                    .gamma_multiply(own * if filled { 1. } else { 0.2 }),
            );
        }
    }
    if map.favorite {
        lazer::hearted(p, r.with_max_x(p.clip_rect().right()), s);
    }
}

/// StablePanelGroup. Every group of the shared list is open.
pub(crate) fn group_panel(
    p: &Painter,
    kind: &Type,
    r: Rect,
    s: f32,
    name: &str,
    maps: usize,
    image: Option<&Image>,
) {
    panel(p, r, s, image, OPEN_GROUP);
    let u = unit(r, s);
    let noun = if maps == 1 { "map" } else { "maps" };
    let text = format!("{name} ({} {noun})", grouped(maps as u64));
    let at = r.min + vec2(25., 43.5) * u;
    let right = p.clip_rect().right() - 16. * s;
    let font = kind.body(30. * u);
    Ink::new(true, image).text(p, at, right, u, &text, font, 1.);
}

/// C# `N0`.
fn grouped(value: u64) -> String {
    let mut rest = value;
    let mut text = String::new();
    while rest >= 1000 {
        text = format!(",{:03}{text}", rest % 1000);
        rest /= 1000;
    }
    format!("{rest}{text}")
}

/// The ranked status, 28 units wide at most.
fn status(p: &Painter, c: Pos2, s: f32, raw: Option<i32>, image: Option<&Image>) {
    if let Some(image) = image {
        let fit = 28. / image.size.max_elem().max(1.);
        let r = Rect::from_center_size(c, image.size * fit * s);
        paint(p, image, r, Color32::WHITE);
        return;
    }
    let pen = Stroke::new(2. * s, Color32::WHITE);
    let v = |x: f32, y: f32| c + vec2(x, y) * s;
    let glyph = |text: &str, size: f32| {
        p.text(
            c,
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(size * s),
            Color32::WHITE,
        );
    };
    match Part::status(raw) {
        Part::Ranked => {
            p.circle_stroke(c, 10. * s, pen);
            p.add(egui::Shape::line(
                vec![v(-4.5, 0.5), v(-1., 4.), v(5., -3.5)],
                pen,
            ));
        }
        Part::Loved => glyph("♥", 24.),
        Part::Approved => {
            p.add(egui::Shape::closed_line(
                vec![
                    v(-9., -5.),
                    v(-4.5, 0.),
                    v(0., -8.),
                    v(4.5, 0.),
                    v(9., -5.),
                    v(7., 7.),
                    v(-7., 7.),
                ],
                pen,
            ));
        }
        _ => {
            p.circle_stroke(c, 10. * s, pen);
            glyph("?", 15.);
        }
    }
}

/// LegacyBeatmapInfoPanel. The statistics start after the two controls, whose
/// place is shared with Lazer. `area` is as in `Client::metadata`.
pub(crate) fn info(
    p: &Painter,
    kind: &Type,
    map: &MapInfo,
    image: Option<&Image>,
    s: f32,
    area: impl Fn(f32, f32, f32, f32) -> Rect,
) {
    let corner = area(5., 5., 28., 28.);
    status(p, corner.center(), s, map.catalogue.status, image);
    let row = |x: f32, y: f32, text: &str, font: FontId| {
        let r = area(x, y, 636. - x, 0.);
        line(p, r.min, r.width(), text, font, Color32::WHITE);
    };
    row(
        38.,
        12.,
        &format!("{} - {} [{}]", map.artist, map.title, map.version),
        kind.body(23. * s),
    );
    row(
        39.,
        31.,
        &ritsu_lang::fill("classic.mapped_by", &[("name", &map.creator)]),
        kind.body(14.5 * s),
    );
    let seconds = (map.duration_ms.max(0.) / 1000.) as u64;
    let d = map.difficulty;
    let bpm = d.map_or_else(|| "…".into(), |v| format!("{:.0}", v.bpm));
    row(
        4.,
        48.,
        &ritsu_lang::fill(
            "classic.length",
            &[
                ("time", &format!("{:02}:{:02}", seconds / 60, seconds % 60)),
                ("bpm", &bpm),
                ("n", &map.count),
            ],
        ),
        kind.strong(15. * s),
    );
    if let Some(v) = d {
        row(
            4.,
            65.,
            &ritsu_lang::fill(
                "classic.objects",
                &[
                    ("circles", &v.circles),
                    ("sliders", &v.sliders),
                    ("spinners", &v.spinners),
                ],
            ),
            kind.body(15. * s),
        );
        row(
            4.,
            84.,
            &ritsu_lang::fill(
                "classic.values",
                &[
                    ("cs", &lazer::number(v.cs)),
                    ("ar", &lazer::number(v.ar)),
                    ("od", &lazer::number(v.od)),
                    ("hp", &lazer::number(v.hp)),
                    ("stars", &format!("{:.2}", v.stars)),
                ],
            ),
            kind.body(13.5 * s),
        );
    }
}

/// Preview and favourite, in the hit areas owned by the caller.
pub(crate) fn info_button(p: &Painter, kind: &Type, r: Rect, text: &str, on: bool, lit: bool) {
    let s = r.height() / 26.;
    let fill = if lit {
        Color32::from_rgba_unmultiplied(90, 90, 90, 170)
    } else {
        Color32::from_black_alpha(115)
    };
    framed(p, r.shrink(s), fill, Color32::from_white_alpha(110));
    let heart = matches!(text, "♥" | "♡");
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        text,
        if heart {
            FontId::proportional(18. * s)
        } else {
            kind.body(13. * s)
        },
        if on { PINK } else { Color32::WHITE },
    );
}

pub(crate) fn note(p: &Painter, kind: &Type, r: Rect, s: f32, text: &str) {
    let font = kind.body(12.5 * s);
    label(
        p,
        r.left_center(),
        r.width(),
        text,
        font,
        Color32::WHITE,
        Some(0.7 * s),
    );
}

/// LegacyScoreRow, without the avatar and the grade, which are not provided.
/// A shallow row holds both texts on one line.
pub(crate) fn score(p: &Painter, kind: &Type, r: Rect, s: f32, name: &str, detail: &str) {
    shade(p, r, s);
    let x = r.left() + 12. * s;
    let halo = Some(0.7 * s);
    if r.height() < 40. * s {
        let text = format!("{name}   {detail}");
        let at = pos2(x, r.center().y);
        let font = kind.body(14. * s);
        label(p, at, r.right() - x, &text, font, Color32::WHITE, halo);
        return;
    }
    let y = |v: f32| r.top() + r.height() * v;
    label(
        p,
        pos2(x, y(0.3)),
        r.right() - x - 8. * s,
        name,
        kind.body(20. * s),
        Color32::WHITE,
        halo,
    );
    label(
        p,
        pos2(x, y(0.73)),
        r.width() * 0.68 - 12. * s,
        detail,
        kind.body(14.5 * s),
        Color32::WHITE,
        halo,
    );
}

/// LegacyScoreRow. Returns where the grade goes.
pub(crate) fn score_line(
    p: &Painter,
    kind: &Type,
    r: Rect,
    s: f32,
    place: usize,
    score: &Score,
) -> (Rect, Rect) {
    shade(p, r, s);
    let halo = Some(0.7 * s);
    let white = Color32::WHITE;
    let high = r.height();
    // One line only in a shallow row.
    let low = high < 40. * s;
    let side = high - 4. * s;
    let square = Rect::from_min_size(r.min + vec2(2., 2.) * s, Vec2::splat(side));
    p.rect_filled(square, 2. * s, crate::gameplay::extras::hue(&score.player));
    let first = score.player.chars().next().unwrap_or('?');
    let first = if place > 0 {
        place.to_string()
    } else {
        first.to_uppercase().to_string()
    };
    centered(
        p,
        square.center(),
        &first,
        kind.strong(0.45 * side),
        white,
        0.8 * s,
    );
    let badge = Rect::from_min_size(
        pos2(square.right() + 5. * s, square.top()),
        vec2(0.95 * side, side),
    );
    let x = badge.right() + 7. * s;
    let y = |v: f32| r.top() + high * v;
    let end = r.right() - 8. * s;
    let right = |at: f32, text: &str, size: f32| {
        let font = kind.body(size * s);
        let width = p
            .layout_no_wrap(text.to_owned(), font.clone(), white)
            .size()
            .x;
        label(
            p,
            pos2(end - width, at),
            width + 1.,
            text,
            font,
            white,
            halo,
        );
        end - width
    };
    let accuracy = format!("{:.2}%", score.accuracy);
    let points = format!(
        "{}: {} ({}x)",
        ritsu_lang::tr("select.score"),
        grouped(score.points),
        grouped(score.combo.into())
    );
    if low {
        let limit = right(y(0.5), &accuracy, 14.);
        let text = format!("{}   {points}", score.player);
        let font = kind.body(14. * s);
        label(
            p,
            pos2(x, y(0.5)),
            limit - x - 8. * s,
            &text,
            font,
            white,
            halo,
        );
        // Compact rows have no space for mod labels. Hover anywhere on the row.
        return (badge, r);
    }
    let limit = right(y(0.28), &score.mods.join(","), 13.5);
    let mods = Rect::from_min_max(pos2(limit, r.top()), pos2(end, y(0.5)));
    let font = kind.body(18. * s);
    let name = pos2(x, y(0.3));
    label(
        p,
        name,
        limit - x - 8. * s,
        &score.player,
        font,
        white,
        halo,
    );
    let limit = right(y(0.73), &accuracy, 14.);
    let font = kind.body(14. * s);
    label(
        p,
        pos2(x, y(0.73)),
        limit - x - 8. * s,
        &points,
        font,
        white,
        halo,
    );
    (badge, mods)
}

pub(crate) fn no_records(p: &Painter, kind: &Type, panel: Rect, s: f32, zoom: f32, message: &str) {
    let y = panel.top() + (183. * s).min(panel.height() * 0.5);
    let s = s * zoom;
    let row = Rect::from_center_size(pos2(panel.center().x, y), vec2(332., 39.) * s);
    p.rect_filled(row, 0., Color32::from_black_alpha(220));
    p.rect_stroke(
        row,
        0.,
        Stroke::new(s * 2., Color32::WHITE),
        StrokeKind::Inside,
    );
    centered(
        p,
        pos2(panel.center().x, y),
        message,
        kind.body(22. * s),
        CYAN,
        0.,
    );
}

/// What the best score takes under the list. Nothing when there is no room.
pub(crate) fn personal_foot(panel: Rect, s: f32) -> f32 {
    if panel.height() < 270. * s {
        0.
    } else {
        80. * s
    }
}

/// Kept under the list, also when there is no record. Returns its row.
pub(crate) fn personal_best(p: &Painter, kind: &Type, panel: Rect, s: f32, known: bool) -> Rect {
    let r = Rect::from_min_max(
        pos2(panel.left(), panel.bottom() - 54. * s),
        panel.right_bottom() - vec2(0., 4. * s),
    );
    centered(
        p,
        pos2(r.center().x, r.top() - 13. * s),
        ritsu_lang::tr("select.your_best"),
        kind.strong(17. * s),
        Color32::WHITE,
        0.8 * s,
    );
    if !known {
        shade(p, r, s);
        centered(
            p,
            r.center(),
            ritsu_lang::tr("select.no_best"),
            kind.body(17. * s),
            Color32::WHITE,
            0.8 * s,
        );
    }
    r
}

/// Parts baked into a single skin image have no separate hover sprite.
/// Light a small patch of the original texture, never the entire hit box.
pub(crate) fn hotspot(ui: &Ui, r: Rect, name: &str, artwork: Option<(&Image, Rect)>) -> bool {
    // Two parts of one drawing can have the same name.
    let id = ui.id().with((name, r.top() as i32));
    let response = ui
        .interact(r, id, Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), name));
    let t = motion::tween(
        ui.ctx(),
        response.id,
        f32::from(response.hovered()),
        if name == ritsu_lang::tr("classic.profile") {
            0.2
        } else {
            0.13
        },
        |t| t,
    );
    if t > 0. && artwork.is_none() {
        ui.painter()
            .rect_filled(r, 6., Color32::from_white_alpha((40. * t) as u8));
    }
    if t > 0.
        && let Some((image, frame)) = artwork
    {
        let centre = r.clamp(ui.ctx().pointer_hover_pos().unwrap_or(r.center()));
        let radius = r.height().min(r.width() * 0.45);
        let light = (if response.is_pointer_button_down_on() {
            128.
        } else {
            78.
        } * t) as u8;
        let mut mesh = egui::Mesh::with_texture(image.texture.id());
        let vertex = |pos: Pos2, color| egui::epaint::Vertex {
            pos,
            color,
            uv: ((pos - frame.min) / frame.size()).to_pos2(),
        };
        mesh.vertices.push(vertex(
            centre,
            Color32::from_rgb_additive(light, light, light),
        ));
        for i in 0..24 {
            let angle = std::f32::consts::TAU * i as f32 / 24.;
            let pos = centre + Vec2::angled(angle) * radius;
            mesh.vertices.push(vertex(pos, Color32::TRANSPARENT));
            mesh.add_triangle(0, i + 1, (i + 1) % 24 + 1);
        }
        ui.painter()
            .with_clip_rect(r.intersect(frame))
            .add(egui::Shape::mesh(mesh));
    }
    response.clicked()
}

pub(crate) fn image_back(ui: &Ui, r: Rect, image: &Image, response: Option<&Response>) {
    let on = f32::from(response.is_some_and(Response::hovered));
    let t = motion::tween(ui.ctx(), ui.id().with("back-grow"), on, 0.25, out_quint);
    let size = r.size() * (1. + 0.09 * t);
    let frame = Rect::from_min_size(r.left_bottom() - vec2(0., size.y), size);
    paint(ui.painter(), image, frame, Color32::WHITE);
    let glow = motion::tween(ui.ctx(), ui.id().with("back-glow"), on, 0.25, |t| t);
    if glow > 0. {
        let light = (102. * glow) as u8;
        paint(
            ui.painter(),
            image,
            frame,
            Color32::from_rgb_additive(light, light, light),
        );
    }
}
pub(crate) fn back(ui: &Ui, kind: &Type, r: Rect, response: Option<&Response>) {
    let s = r.height() / 44.;
    let on = response.is_some_and(|r| r.hovered() || r.has_focus());
    let id = ui.id().with("stable-back");
    let t = motion::tween(ui.ctx(), id, f32::from(on), 0.6, out_elastic);
    let p = ui.painter();
    plate(p, r, BACK, BACK);
    let left = r.with_max_x(r.left() + (44. + 16. * t) * s);
    let fill = over(BACK, BACK_ACTIVE, 0.4 + 0.6 * t);
    plate(p, left, fill, fill);
    let icon = left.center();
    p.circle_filled(icon, 9.5 * s, Color32::WHITE);
    lazer::chevron(p, icon - vec2(s, 0.), 0.62 * s, fill, -1.);
    p.text(
        pos2((left.right() + r.right()) * 0.5 - 4. * s, r.center().y),
        Align2::CENTER_CENTER,
        "back",
        kind.body(19. * s),
        Color32::WHITE,
    );
}

/// LegacyFooterButton. The hit area and identifier match Lazer's.
pub(crate) struct FooterButton<'a> {
    pub art: &'a Button,
    pub icon: Icon,
    pub label: &'a str,
    pub key: &'a str,
    pub color: Color32,
    pub active: bool,
    pub enabled: bool,
}

/// A skin may paint just the hover, at a different size from the base.
/// Both images have the same origin at the bottom left of the slot.
fn glyph_frame(slot: Rect, size: Vec2) -> Rect {
    Rect::from_min_size(slot.left_bottom() - vec2(0., size.y), size)
}

fn glyph_hit(art: &Button, slot: Rect, s: f32) -> Rect {
    let bounds = [art.base.as_ref(), art.hover.as_ref()]
        .into_iter()
        .flatten()
        .filter_map(|img| img.painted)
        .reduce(Rect::union);
    let Some(bounds) = bounds else {
        return slot;
    };
    let origin = slot.left_bottom();
    let hit = Rect::from_min_max(
        origin + bounds.min.to_vec2() * s,
        origin + bounds.max.to_vec2() * s,
    );
    // Allow some reach around small glyphs, without stealing the adjacent shortcut.
    let hit = hit.expand(12. * s).intersect(Rect::from_min_max(
        pos2(slot.left(), slot.bottom() - 250. * s),
        slot.right_bottom(),
    ));
    if hit.is_positive() { hit } else { slot }
}

impl FooterButton<'_> {
    pub fn show(self, ui: &Ui, kind: &Type, r: Rect) -> bool {
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let s = r.height() / 56.;
        let slot = r.expand2(vec2(0., 10. * s));
        let skinned = self.art.base.is_some() || self.art.hover.is_some();
        let hit = if skinned {
            glyph_hit(self.art, slot, s)
        } else {
            r
        };
        let response = ui
            .interact(hit, ui.id().with(self.label), sense)
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let on = self.enabled && (response.hovered() || response.has_focus());
        let id = response.id.with("stable-hover");
        let t = motion::tween(ui.ctx(), id, f32::from(on), 0.1, |t| t);
        let dim = if self.enabled { 1. } else { 0.45 };
        let p = ui.painter();

        if let Some(base) = &self.art.base {
            let tint = Color32::WHITE.gamma_multiply(dim);
            paint(p, base, glyph_frame(slot, base.size * s), tint);
        } else if !skinned {
            self.native(p, kind, r, s, t, dim);
        }
        if let Some(over) = &self.art.hover
            && t > 0.
        {
            let tint = if self
                .art
                .base
                .as_ref()
                .is_some_and(|b| b.texture.id() == over.texture.id())
            {
                let light = (82. * t) as u8;
                Color32::from_rgb_additive(light, light, light)
            } else {
                Color32::WHITE.gamma_multiply(t)
            };
            paint(p, over, glyph_frame(slot, over.size * s), tint);
        }
        // On composite skins the labels are already painted into the footer.
        if self.art.base.is_some() && self.active {
            centered(
                p,
                pos2(r.center().x, r.top() - 12. * s),
                self.label,
                kind.strong(13. * s),
                Color32::WHITE,
                0.8 * s,
            );
        }
        let response = if skinned {
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Button, self.enabled, self.label)
            });
            response
        } else {
            response.on_hover_text(format!("{}  {}", self.label, self.key))
        };
        self.enabled && response.clicked()
    }

    fn native(&self, p: &Painter, kind: &Type, r: Rect, s: f32, t: f32, dim: f32) {
        let r = r.shrink2(vec2(3. * s, 0.));
        let fill = if self.active { 0.5 } else { 0.12 } + 0.3 * t;
        let fill = over(Color32::from_gray(18), self.color, fill);
        p.rect_filled(r, 5. * s, fill.gamma_multiply(0.8 * dim));
        p.rect_stroke(
            r,
            5. * s,
            Stroke::new(1.5 * s, self.color.gamma_multiply((0.6 + 0.4 * t) * dim)),
            StrokeKind::Inside,
        );
        let ink = Color32::WHITE.gamma_multiply(dim);
        controls::icon_scaled(p, r.center() - vec2(0., 11. * s), self.icon, ink, 0.95 * s);
        p.text(
            r.center() + vec2(0., 14. * s),
            Align2::CENTER_CENTER,
            self.label,
            kind.body(14. * s),
            ink,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composite_header_follows_the_controls_and_footer_stays_at_bottom() {
        for height in [768., 854., 1024.] {
            let screen = Rect::from_min_size(pos2(27., 45.), vec2(1366., height));
            let size = vec2(1143., 930.);
            let (top, a) = mode_frame(header_frame(screen, screen.top(), 1.), 1., size);
            let (bottom, b) = mode_frame(screen, 1., size);
            assert_eq!(top.top() + 162., screen.top());
            assert_eq!(bottom.bottom(), screen.bottom());
            assert_eq!(b - a, height - 768.);
            assert_eq!(a - top.top(), b - bottom.top());
        }
    }

    #[test]
    fn composite_halves_meet_once_at_the_same_position() {
        for (size, x) in [(vec2(1366., 768.), 224.), (vec2(1024., 768.), 192.)] {
            let screen = Rect::from_min_size(pos2(10., 20.), size);
            let (r, split) = mode_frame(screen, 1., vec2(900., 768.));
            assert_eq!(r.left_bottom(), screen.left_bottom() + vec2(x, 0.));
            assert_eq!(split, screen.bottom() - MODE_BAND);
            assert!(r.top() < split && split < r.bottom());
        }
    }

    #[test]
    fn button_and_hover_share_the_same_origin_even_with_transparent_placeholders() {
        let slot = Rect::from_min_size(pos2(100., 600.), vec2(76.8, 76.));
        for size in [
            vec2(1., 1.),
            vec2(61., 90.),
            vec2(77., 100.),
            vec2(240., 90.),
        ] {
            let frame = glyph_frame(slot, size);
            assert_eq!(frame.left_bottom(), slot.left_bottom());
            assert_eq!(frame.size(), size);
        }
    }

    #[test]
    fn absent_and_transparent_art_keep_the_same_hit_area() {
        let ctx = Context::default();
        let blank = Image {
            texture: ctx.load_texture(
                "blank",
                egui::ColorImage::new([1, 1], Color32::TRANSPARENT),
                Default::default(),
            ),
            size: Vec2::splat(1.),
            painted: None,
            two_rows: false,
            faint_panel: false,
            printed_more: false,
        };
        let transparent = Button {
            base: Some(blank.clone()),
            hover: Some(blank),
            decoration: None,
        };
        let area = Rect::from_min_size(pos2(200., 500.), vec2(108., 56.));
        let frame = |art: &Button, pos: Pos2, pressed: bool| {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366., 768.))),
                events: vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            };
            let mut clicked = false;
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let button = FooterButton {
                        art,
                        icon: Icon::Reset,
                        label: "Random",
                        key: "F2",
                        color: CYAN,
                        active: false,
                        enabled: true,
                    };
                    clicked = button.show(ui, &Type::new(ctx), area);
                });
            });
            clicked
        };
        for art in [&Button::default(), &transparent] {
            for (pos, expected) in [
                (area.center(), true),
                (area.left_top() - vec2(20., 20.), false),
            ] {
                frame(art, pos, false);
                assert!(!frame(art, pos, true));
                assert_eq!(frame(art, pos, false), expected);
            }
        }
    }

    #[test]
    fn panels_overlap_as_the_reference_and_stay_bounded() {
        assert_eq!(panel_height(77., 62.), 62.);
        assert!(panel_height(93., 62.) > 62.);
        assert_eq!(panel_height(400., 40.), 54.);
    }

    #[test]
    fn numbers_are_grouped() {
        for (value, text) in [
            (0, "0"),
            (999, "999"),
            (1000, "1,000"),
            (617_581, "617,581"),
            (1_234_567, "1,234,567"),
        ] {
            assert_eq!(grouped(value), text);
        }
    }
}
