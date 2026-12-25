//! Lazer Song Select, adapted from ppy's Panel, PanelBeatmapSet, PanelBeatmap,
//! BeatmapTitleWedge and ScreenFooterButton (MIT) as themed by Ritsu.
//!
//! Lengths are in the 1280 × 720 space of `song_select::geometry`, where one
//! osu! unit measures 0.889. `s` converts them to points.
use crate::carousel::star_color;
use crate::controls::{self, Icon, plate};
use egui::epaint::{Mesh, TextureId, Vertex};
use egui::{
    Align2, Color32, Context, FontFamily, FontId, Id, Painter, Pos2, Rect, Response, Sense, Stroke,
    StrokeKind, TextureHandle, Ui, Vec2, pos2, vec2,
};
use ritsu_contracts::MapInfo;
use ritsu_framework::ui::{
    cue::{self, Voice},
    motion::{animate, out_quint, reduced},
};
use std::f32::consts::{FRAC_PI_2, PI};

// OverlayColourProvider, Blue scheme (hue 200).
const BG3: Color32 = Color32::from_rgb(57, 66, 70);
const BG4: Color32 = Color32::from_rgb(46, 53, 56);
const BG5: Color32 = Color32::from_rgb(34, 40, 42);
const BG6: Color32 = Color32::from_rgb(23, 27, 28);
const HIGHLIGHT: Color32 = Color32::from_rgb(102, 204, 255);
const LINK: Color32 = Color32::from_rgb(163, 204, 224);
const CONTENT: Color32 = Color32::WHITE;
const SOFT: Color32 = Color32::from_rgb(219, 228, 232);
const AMBER: Color32 = Color32::from_rgb(255, 217, 102);

/// Weights fall back to egui's proportional face until the client registers
/// these families, so this module works before and after a font is bundled.
pub(crate) const REGULAR: &str = "ritsu-regular";
pub(crate) const BOLD: &str = "ritsu-bold";

#[derive(Clone)]
pub(crate) struct Type {
    regular: FontFamily,
    bold: FontFamily,
}

impl Type {
    /// Resolve once per frame, not once per label.
    pub fn new(ctx: &Context) -> Self {
        let families = ctx.fonts(|f| f.families());
        let pick = |name: &'static str| {
            let family = FontFamily::Name(name.into());
            if families.contains(&family) {
                family
            } else {
                FontFamily::Proportional
            }
        };
        Self {
            regular: pick(REGULAR),
            bold: pick(BOLD),
        }
    }
    pub(super) fn body(&self, size: f32) -> FontId {
        FontId::new(size, self.regular.clone())
    }
    pub(super) fn strong(&self, size: f32) -> FontId {
        FontId::new(size, self.bold.clone())
    }
}

fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0., 1.))
}

/// osu! additive layers, over an opaque colour.
fn add(a: Color32, b: Color32, t: f32) -> Color32 {
    let c = |x: u8, y: u8| (f32::from(x) + f32::from(y) * t).min(255.) as u8;
    Color32::from_rgb(c(a.r(), b.r()), c(a.g(), b.g()), c(a.b(), b.b()))
}

pub(super) fn over(a: Color32, b: Color32, t: f32) -> Color32 {
    let c = |x: u8, y: u8| (f32::from(x) * (1. - t) + f32::from(y) * t).round() as u8;
    Color32::from_rgb(c(a.r(), b.r()), c(a.g(), b.g()), c(a.b(), b.b()))
}

/// OsuColour.ForStarDifficultyText.
pub(crate) fn star_ink(stars: f64) -> Color32 {
    const HOT: [(f64, Color32); 5] = [
        (9., Color32::from_rgb(246, 240, 92)),
        (9.9, Color32::from_rgb(255, 128, 104)),
        (10.6, Color32::from_rgb(255, 78, 111)),
        (11.5, Color32::from_rgb(198, 69, 184)),
        (12.4, Color32::from_rgb(101, 99, 222)),
    ];
    if stars < 6.5 {
        return Color32::from_black_alpha(191);
    }
    if stars < 9. {
        return AMBER;
    }
    for pair in HOT.windows(2) {
        let ((a, from), (b, to)) = (pair[0], pair[1]);
        if stars <= b {
            return over(from, to, ((stars - a) / (b - a)) as f32);
        }
    }
    HOT[4].1
}

/// StarRatingDisplay.ForegroundTextColour, readable over dark panels.
fn accent(stars: Option<f64>) -> Color32 {
    match stars {
        Some(v) if v >= 6.5 => star_ink(v),
        Some(v) => star_color(v),
        None => SOFT,
    }
}

/// A rounded strip coloured per vertex. One mesh covers flat, gradient and
/// textured panels. `color` receives a position relative to the rect, in 0..1.
pub(super) fn strip(
    p: &Painter,
    r: Rect,
    radius: f32,
    texture: Option<(TextureId, Rect)>,
    color: impl Fn(Vec2) -> Color32,
) {
    if !r.is_positive() || !p.clip_rect().intersects(r) {
        return;
    }
    p.add(egui::Shape::mesh(strip_mesh(
        r,
        radius,
        p.pixels_per_point(),
        texture,
        color,
    )));
}

fn strip_mesh(
    r: Rect,
    radius: f32,
    dpi: f32,
    texture: Option<(TextureId, Rect)>,
    color: impl Fn(Vec2) -> Color32,
) -> Mesh {
    const ARC: usize = 6;
    const BODY: usize = 14;
    let half = 0.5 / dpi;
    let radius = radius.clamp(half, r.size().min_elem() * 0.5);
    let (id, uv) = texture.map_or((TextureId::default(), None), |(id, uv)| (id, Some(uv)));
    let mut mesh = Mesh::with_texture(id);
    mesh.reserve_vertices(4 * (2 * ARC + BODY + 1));
    let mut push = |v: Pos2, solid: bool| {
        let at = ((v - r.min) / r.size()).clamp(Vec2::ZERO, Vec2::splat(1.));
        mesh.vertices.push(Vertex {
            pos: v,
            uv: uv.map_or(egui::epaint::WHITE_UV, |uv| uv.min + at * uv.size()),
            color: if solid {
                color(at)
            } else {
                Color32::TRANSPARENT
            },
        });
    };
    let mut column = |x: f32, dir: Vec2| {
        let top = pos2(x, r.top() + radius);
        let bottom = pos2(x, r.bottom() - radius);
        let flip = vec2(dir.x, -dir.y);
        push(top + dir * (radius + half), false);
        push(top + dir * (radius - half), true);
        push(bottom + flip * (radius - half), true);
        push(bottom + flip * (radius + half), false);
    };
    let (a, b) = (r.left() + radius, r.right() - radius);
    for i in 0..=ARC {
        column(a, Vec2::angled(PI + FRAC_PI_2 * i as f32 / ARC as f32));
    }
    for i in 1..BODY {
        column(egui::lerp(a..=b, i as f32 / BODY as f32), vec2(0., -1.));
    }
    for i in 0..=ARC {
        column(
            b,
            Vec2::angled(-FRAC_PI_2 + FRAC_PI_2 * i as f32 / ARC as f32),
        );
    }
    let count = mesh.vertices.len() as u32 / 4;
    let quad = |mesh: &mut Mesh, [a, b, c, d]: [u32; 4]| {
        mesh.add_triangle(a, b, c);
        mesh.add_triangle(a, c, d);
    };
    for i in 1..count {
        let (l, n) = (4 * (i - 1), 4 * i);
        for row in 0..3 {
            quad(&mut mesh, [l + row, n + row, n + row + 1, l + row + 1]);
        }
    }
    for i in [0, 4 * (count - 1)] {
        quad(&mut mesh, [i, i + 1, i + 2, i + 3]);
    }
    mesh
}

/// One line, vertically centred on `at` and cut with an ellipsis.
pub(super) fn line(
    p: &Painter,
    at: Pos2,
    width: f32,
    text: &str,
    font: FontId,
    color: Color32,
) -> f32 {
    if width <= 1. {
        return 0.;
    }
    let mut job = egui::text::LayoutJob::simple_singleline(
        text.replace('《', "«").replace('》', "»"),
        font,
        color,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    let galley = p.layout_job(job);
    let size = galley.size();
    p.galley(at - vec2(0., size.y * 0.5), galley, color);
    size.x
}

fn star_pill(p: &Painter, r: Rect, stars: Option<f64>, font: FontId) {
    let fill = stars.map_or(BG3, star_color);
    p.rect_filled(r, r.height() * 0.5, fill);
    p.text(
        r.center(),
        Align2::CENTER_CENTER,
        stars.map_or_else(|| "★ …".into(), |v| format!("★ {v:.2}")),
        font,
        stars.map_or(SOFT, star_ink),
    );
}

/// The osu! ruleset glyph.
fn ruleset(p: &Painter, c: Pos2, radius: f32, color: Color32) {
    let w = radius * 0.22;
    p.circle_stroke(c, radius - w * 0.5, Stroke::new(w, color));
    p.circle_filled(c, radius * 0.56, color);
}

/// Panel.Activated: a white flash, only when a row becomes current on screen.
pub(super) fn flash(ctx: &Context, id: Id, current: bool) -> f32 {
    let now = ctx.input(|i| i.time);
    let started = ctx.data_mut(|d| {
        let state = d.get_temp_mut_or_insert_with(id.with("flash"), || (current, f64::MIN));
        if state.0 != current {
            *state = (current, if current { now } else { f64::MIN });
        }
        state.1
    });
    let t = (now - started) as f32;
    if t >= 1. || reduced(ctx) {
        return 0.;
    }
    ctx.request_repaint();
    0.4 * (1. - out_quint(t))
}

/// State supplied by the carousel. `selected` and `hover` are eased 0..1.
#[derive(Clone, Copy)]
pub(crate) struct Motion {
    pub id: Id,
    pub current: bool,
    pub selected: f32,
    pub hover: f32,
}

/// A decoded cover and its size. Never decoded from here.
#[derive(Clone, Copy)]
pub(crate) struct Cover {
    pub texture: TextureId,
    pub size: Vec2,
}

impl Cover {
    pub fn of(texture: &TextureHandle) -> Self {
        Self {
            texture: texture.id(),
            size: texture.size_vec2(),
        }
    }
    pub(super) fn fill(self, r: Rect) -> Rect {
        let scale = (r.width() / self.size.x).max(r.height() / self.size.y);
        Rect::from_center_size(pos2(0.5, 0.5), r.size() / (self.size * scale))
    }
}

/// PanelSetBackground: three sheared black bands, darkest under the text.
fn cover_light(at: Vec2, aspect: f32) -> f32 {
    let x = at.x + 0.8 * (at.y - 0.5) / aspect;
    1. - if x < 0.4 {
        0.5
    } else if x < 0.6 {
        0.5 - (x - 0.4)
    } else {
        (0.3 - (x - 0.6) / 4.5).max(0.2)
    }
}

pub(super) fn hearted(p: &Painter, r: Rect, s: f32) {
    p.text(
        r.right_center() - vec2(44. * s, 0.),
        Align2::CENTER_CENTER,
        "♥",
        FontId::proportional(17. * s),
        crate::theme::PINK,
    );
}

/// `r` is the interactive row. `stars` lists the visible difficulties in order.
#[allow(clippy::too_many_arguments)]
pub(crate) fn set_panel(
    p: &Painter,
    kind: &Type,
    r: Rect,
    s: f32,
    map: &MapInfo,
    stars: impl ExactSizeIterator<Item = Option<f64>>,
    cover: Option<Cover>,
    motion: Motion,
    individual: bool,
) {
    let open = motion.selected;
    let radius = 9. * s;
    // The right corners stay beyond the edge of the screen.
    let r = r.with_max_x(r.right() + radius);
    if open > 0. {
        let glass = Color32::from_rgba_unmultiplied(196, 206, 212, (150. * open) as u8);
        strip(p, r, radius, None, |_| glass);
    }
    let accent = map.difficulty.map_or(HIGHLIGHT, |d| star_color(d.stars));
    if individual {
        strip(p, r, radius, None, |_| accent);
    }
    let body = r.with_min_x(r.left() + 16. * s * if individual { 1. } else { open });
    let light = motion.hover * 0.1 + flash(p.ctx(), motion.id, motion.current);
    let aspect = body.width() / body.height();
    if let Some(cover) = cover {
        strip(
            p,
            body,
            radius,
            Some((cover.texture, cover.fill(body))),
            |at| Color32::from_gray((255. * (cover_light(at, aspect) + light).min(1.)) as u8),
        );
    } else {
        // Without artwork, a trace of the first difficulty separates the sets.
        let tint = map.difficulty.map_or(BG3, |d| star_color(d.stars));
        strip(p, body, radius, None, |at| {
            let base = over(BG3, BG4, at.x);
            let dark = over(Color32::BLACK, base, cover_light(at, aspect));
            add(add(dark, tint, 0.16 * at.x), HIGHLIGHT, light)
        });
    }
    if individual {
        ruleset(
            p,
            pos2(r.left() + 8. * s, r.center().y),
            5. * s,
            map.difficulty.map_or(SOFT, |d| star_ink(d.stars)),
        );
    } else if open > 0. {
        chevron(
            p,
            pos2(r.left() + 8.5 * s, r.center().y),
            s * 0.42,
            Color32::from_black_alpha((190. * open) as u8),
            1.,
        );
        p.rect_stroke(
            r,
            radius,
            Stroke::new(1.4 * s, Color32::from_white_alpha((190. * open) as u8)),
            StrokeKind::Inside,
        );
    }
    let left = body.left() + 13. * s;
    let end = p.clip_rect().right() - s * if map.favorite { 60. } else { 16. };
    let y = |v: f32| r.center().y + (v - 30.) * s;
    let width = end - left;
    line(
        p,
        pos2(left, y(if individual { 10. } else { 14. })),
        width,
        &map.title,
        kind.strong(if individual { 14.5 } else { 17. } * s),
        CONTENT,
    );
    line(
        p,
        pos2(left, y(if individual { 23. } else { 31. })),
        width,
        &map.artist,
        kind.strong(if individual { 11.5 } else { 12.5 } * s),
        CONTENT,
    );
    if individual {
        let start = left + crate::status::badge(p, pos2(left, y(38.)), map.catalogue.set_status, s);
        line(
            p,
            pos2(start, y(38.)),
            end - start,
            &format!("{} mapped by {}", map.version, map.creator),
            kind.strong(11. * s),
            CONTENT,
        );
        star_pill(
            p,
            Rect::from_min_size(pos2(left, y(45.)), vec2(43., 13.) * s),
            map.difficulty.map(|d| d.stars),
            kind.strong(10. * s),
        );
        if map.favorite {
            hearted(p, r.with_max_x(p.clip_rect().right()), s);
        }
        return;
    }
    let mut x = left + crate::status::badge(p, pos2(left, y(47.)), map.catalogue.set_status, s);
    ruleset(p, pos2(x + 6. * s, y(47.)), 6. * s, CONTENT);
    x += 15. * s;
    let count = stars.len();
    if count > 12 {
        let font = kind.strong(11. * s);
        line(
            p,
            pos2(x, y(47.)),
            end - x,
            &count.to_string(),
            font,
            CONTENT,
        );
    } else {
        for value in stars {
            let pip = Rect::from_center_size(pos2(x + 3.1 * s, y(47.)), vec2(6.2, 10.7) * s);
            p.rect_filled(pip, 3.1 * s, value.map_or(Color32::GRAY, star_color));
            x += 7.1 * s;
        }
    }
    if map.favorite {
        hearted(p, r.with_max_x(p.clip_rect().right()), s);
    }
}

pub(crate) fn difficulty_panel(
    p: &Painter,
    kind: &Type,
    r: Rect,
    s: f32,
    map: &MapInfo,
    motion: Motion,
) {
    let stars = map.difficulty.map(|d| d.stars);
    let tint = stars.map_or(Color32::GRAY, star_color);
    let radius = 9. * s;
    let r = r.with_max_x(r.right() + radius);
    let light = motion.hover * 0.1;
    let burst = flash(p.ctx(), motion.id, motion.current);
    strip(p, r, radius, None, |_| tint);
    let body = r.with_min_x(r.left() + 12. * s);
    let selected = motion.selected;
    strip(p, body, radius, None, |at| {
        let base = over(over(BG3, BG4, at.x), tint, 0.25 * (1. - at.x));
        // PulsatingBox covers the right 80%, held at the middle of its beat.
        let glow = ((at.x - 0.2) / 0.8).max(0.) * 0.5 + 0.12;
        let lit = add(base, tint, glow * selected);
        add(add(lit, HIGHLIGHT, light), Color32::WHITE, burst)
    });
    if selected > 0. {
        // Near-black ratings need a visible edge, unlike the C# accent glow.
        let edge = over(tint, Color32::WHITE, 0.35).gamma_multiply(0.8 * selected);
        p.rect_stroke(r, radius, Stroke::new(1.4 * s, edge), StrokeKind::Inside);
    }
    let ink = stars.map_or(SOFT, star_ink);
    ruleset(p, pos2(r.left() + 6.5 * s, r.center().y), 4. * s, ink);

    let left = body.left() + 7. * s;
    let end = p.clip_rect().right() - s * if map.favorite { 60. } else { 16. };
    let y = |v: f32| r.center().y + (v - 20.5) * s;
    let w = line(
        p,
        pos2(left, y(12.)),
        end - left,
        &map.version,
        kind.strong(13. * s),
        CONTENT,
    );
    let next = left + w + 4. * s;
    if end - next > 60. * s {
        let author = format!("mapped by {}", map.creator);
        line(
            p,
            pos2(next, y(12.5)),
            end - next,
            &author,
            kind.body(11.4 * s),
            SOFT,
        );
    }
    let pill = Rect::from_min_size(pos2(left, y(21.)), vec2(43., 13.5) * s);
    star_pill(p, pill, stars, kind.strong(10.4 * s));
    let Some(stars) = stars else { return };
    let font = |size| FontId::proportional(size);
    for i in 0..10 {
        let part = 0.4 + 0.6 * (stars - f64::from(i)).clamp(0., 1.) as f32;
        p.text(
            pos2(pill.right() + (7. + 8.7 * i as f32) * s, pill.center().y),
            Align2::CENTER_CENTER,
            "★",
            font(9.4 * part * s),
            tint.gamma_multiply(part),
        );
    }
    if map.favorite {
        hearted(p, r.with_max_x(p.clip_rect().right()), s);
    }
}

pub(crate) fn group_panel(p: &Painter, kind: &Type, r: Rect, s: f32, name: &str, expanded: bool) {
    let radius = 9. * s;
    let r = r.with_max_x(r.right() + radius);
    let accent = name
        .split_whitespace()
        .next()
        .and_then(|n| n.parse::<f64>().ok())
        .map_or(HIGHLIGHT, star_color);
    strip(p, r, radius, None, |_| accent);
    let body = r.with_min_x(r.left() + if expanded { 18. } else { 5. } * s);
    strip(p, body, radius, None, |at| {
        over(
            over(BG6, BG5, at.x),
            accent,
            if expanded { 0.56 } else { 0.36 },
        )
    });
    if expanded {
        p.line_segment(
            [
                r.left_center() + vec2(5., -2.) * s,
                r.left_center() + vec2(9., 2.) * s,
            ],
            Stroke::new(s * 1.6, BG6),
        );
        p.line_segment(
            [
                r.left_center() + vec2(9., 2.) * s,
                r.left_center() + vec2(13., -2.) * s,
            ],
            Stroke::new(s * 1.6, BG6),
        );
    }
    let left = body.left() + 10. * s;
    let end = p.clip_rect().right() - 16. * s;
    line(
        p,
        pos2(left, r.center().y),
        end - left,
        name,
        kind.strong(15. * s),
        CONTENT,
    );
}

pub(super) fn chevron(p: &Painter, c: Pos2, s: f32, color: Color32, side: f32) {
    let v = |x: f32, y: f32| c + vec2(x * side, y) * s;
    p.add(egui::Shape::line(
        vec![v(-3.5, -7.), v(3.5, 0.), v(-3.5, 7.)],
        Stroke::new(3.2 * s, color),
    ));
}

/// BeatmapTitleWedge without its controls. Returns the status pill width.
/// `area` maps wedge coordinates to the screen, as in `Client::metadata`.
pub(crate) fn title_wedge(
    p: &Painter,
    kind: &Type,
    map: &MapInfo,
    s: f32,
    area: impl Fn(f32, f32, f32, f32) -> Rect,
) -> f32 {
    let glass = |c: Color32, a: f32| c.gamma_multiply(a);
    plate(
        p,
        area(-50., -42., 680., 220.),
        glass(BG5, 0.84),
        glass(BG5, 0.84),
    );
    plate(
        p,
        area(-20., 104., 617., 73.),
        glass(BG4, 0.6),
        glass(BG4, 0.6),
    );
    plate(
        p,
        area(-20., 130., 612., 45.),
        glass(BG5, 0.8),
        glass(BG5, 0.8),
    );

    let width = crate::status::badge(
        p,
        area(14., 14., 0., 0.).min,
        map.catalogue.status,
        s * 1.14,
    );
    let title = area(14., 24., 560., 34.);
    line(
        p,
        title.left_center(),
        title.width(),
        &map.title,
        kind.body(26. * s),
        CONTENT,
    );
    let artist = area(15., 56., 560., 18.);
    line(
        p,
        artist.left_center(),
        artist.width(),
        &map.artist,
        kind.strong(14. * s),
        CONTENT,
    );

    let d = map.difficulty;
    let facts = area(168., 74., 300., 26.);
    clock(p, facts.left_center() + vec2(7. * s, 0.), s, CONTENT);
    let font = || kind.strong(14.5 * s);
    let at = facts.left_center() + vec2(18. * s, 0.);
    let used = line(p, at, 90. * s, &length(map.duration_ms), font(), CONTENT);
    let next = at + vec2(used + 15. * s, 0.);
    metronome(p, next, s, CONTENT);
    let bpm = d.map_or_else(|| "…".into(), |v| format!("{:.0}", v.bpm));
    line(p, next + vec2(10. * s, 0.), 90. * s, &bpm, font(), CONTENT);

    let stars = d.map(|v| v.stars);
    let color = accent(stars);
    star_pill(p, area(15., 109., 50., 17.), stars, kind.strong(12. * s));
    let row = area(71., 104., 500., 26.);
    let by = " mapped by ";
    let measure = |text: &str, font: FontId| p.layout_no_wrap(text.into(), font, color).size().x;
    let tail = measure(by, kind.body(13. * s)) + measure(&map.creator, kind.strong(13. * s));
    let room = (row.width() - tail).max(row.width() * 0.4);
    let mut at = row.left_center();
    at.x += line(p, at, room, &map.version, kind.strong(13. * s), color);
    at.x += line(p, at, row.right() - at.x, by, kind.body(13. * s), color);
    line(
        p,
        at,
        row.right() - at.x,
        &map.creator,
        kind.strong(13. * s),
        LINK,
    );

    if let Some(v) = d {
        // C# counts spinners with sliders, as objects that have a duration.
        let held = v.sliders + v.spinners;
        let total = (v.circles + held).max(1) as f64;
        for (x, w, name, value, max) in [
            (14., 57., "Circles", v.circles as f64, total),
            (80., 57., "Sliders", held as f64, total),
            (272., 70., "Circle Size", v.cs, 10.),
            (350., 70., "Approach Rate", v.ar, 10.),
            (428., 70., "Accuracy", v.od, 10.),
            (506., 70., "HP Drain", v.hp, 10.),
        ] {
            let part = (value / max).clamp(0., 1.) as f32;
            p.rect_filled(area(x, 136.5, w, 1.8), s, Color32::BLACK);
            p.rect_filled(area(x, 136.5, w * part, 1.8), s, color);
            let label = area(x, 140., w + 6., 13.);
            line(
                p,
                label.left_center(),
                label.width(),
                name,
                kind.strong(10.8 * s),
                SOFT,
            );
            let text = number(value);
            let below = area(x, 153., w, 15.);
            line(
                p,
                below.left_center(),
                below.width(),
                &text,
                kind.body(13. * s),
                CONTENT,
            );
        }
    } else {
        let row = area(15., 142., 550., 20.);
        let text = format!("{} objects", map.count);
        line(
            p,
            row.left_center(),
            row.width(),
            &text,
            kind.body(13. * s),
            CONTENT,
        );
    }
    width
}

/// C# `0.##`.
pub(super) fn number(value: f64) -> String {
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn length(ms: f64) -> String {
    let t = (ms / 1000.).round().max(0.) as u64;
    if t >= 3600 {
        format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60)
    } else {
        format!("{:02}:{:02}", t / 60, t % 60)
    }
}

fn clock(p: &Painter, c: Pos2, s: f32, color: Color32) {
    let pen = Stroke::new(1.5 * s, color);
    p.circle_stroke(c, 6. * s, pen);
    p.line_segment([c, c - vec2(0., 3.7) * s], pen);
    p.line_segment([c, c + vec2(2.6, 1.4) * s], pen);
}

fn metronome(p: &Painter, c: Pos2, s: f32, color: Color32) {
    let pen = Stroke::new(1.5 * s, color);
    let v = |x: f32, y: f32| c + vec2(x, y) * s;
    p.add(egui::Shape::closed_line(
        vec![v(-2., -6.), v(1.5, -6.), v(4.5, 6.), v(-5., 6.)],
        pen,
    ));
    p.line_segment([v(-0.5, 3.), v(5., -5.)], pen);
}

/// Preview and favourite, in the hit areas owned by the caller.
pub(crate) fn wedge_button(
    p: &Painter,
    kind: &Type,
    r: Rect,
    s: f32,
    label: &str,
    on: bool,
    hovered: bool,
) {
    let fill = if hovered {
        BG3
    } else {
        BG5.gamma_multiply(0.7)
    };
    plate(p, r, fill, fill);
    let heart = matches!(label, "♥" | "♡");
    let (font, color) = match (heart, on) {
        (true, true) => (FontId::proportional(19. * s), crate::theme::PINK),
        (true, false) => (FontId::proportional(19. * s), CONTENT),
        _ => (kind.body(13. * s), CONTENT),
    };
    p.text(r.center(), Align2::CENTER_CENTER, label, font, color);
}

/// BeatmapDetailsArea tabs: plain text over one sliding strip.
pub(crate) fn tabs(ui: &Ui, kind: &Type, s: f32, tabs: [(&str, &Response, bool); 2]) {
    let p = ui.painter();
    let mut strip = None;
    for (label, response, active) in tabs {
        let color = if active || response.hovered() || response.has_focus() {
            CONTENT
        } else {
            LINK
        };
        let font = if active {
            kind.strong(13.5 * s)
        } else {
            kind.body(13.5 * s)
        };
        let r = p.text(
            response.rect.left_center() + vec2(9. * s, 0.),
            Align2::LEFT_CENTER,
            label,
            font,
            color,
        );
        if active {
            strip = Some(r);
        }
    }
    if let Some(r) = strip {
        let origin = ui.max_rect().left();
        let id = ui.id().with("tab-strip");
        // Eased in unscaled units so a window resize does not restart it.
        let x = animate(
            ui.ctx(),
            id,
            ((r.left() - origin) / s).round(),
            0.,
            0.3,
            out_quint,
        );
        let bar = Rect::from_min_size(
            pos2(origin + x * s, r.bottom() + 2. * s),
            vec2(r.width(), 1.8 * s),
        );
        p.rect_filled(bar, s, HIGHLIGHT);
    }
}

/// "No records yet!" and other centred placeholders.
pub(crate) fn placeholder(p: &Painter, kind: &Type, c: Pos2, s: f32, message: &str) {
    let galley = p.layout_no_wrap(message.to_owned(), kind.body(17. * s), CONTENT);
    let width = galley.size().x + 27. * s;
    let icon = c + vec2(9. * s - width * 0.5, 0.);
    p.circle_filled(icon, 9. * s, CONTENT);
    p.rect_filled(
        Rect::from_center_size(icon - vec2(0., 1.8 * s), vec2(2.4, 7.) * s),
        s,
        BG6,
    );
    p.circle_filled(icon + vec2(0., 4.6 * s), 1.4 * s, BG6);
    let at = pos2(icon.x + 18. * s, c.y - galley.size().y * 0.5);
    p.galley(at, galley, CONTENT);
}

/// FilterControl's shared wedge, behind the three existing rows.
pub(crate) fn filter_wedge(p: &Painter, r: Rect, s: f32) {
    let fill = BG5.gamma_multiply(0.72);
    let r = Rect::from_min_max(r.min - vec2(0., 12. * s), r.max + vec2(40. * s, 0.));
    plate(p, r, fill, fill);
}

/// ScreenBackButton, drawn from the caller's response.
pub(crate) fn back(ui: &Ui, kind: &Type, r: Rect, response: Option<&Response>) {
    let s = r.height() / 44.;
    let over = response.is_some_and(|r| r.hovered() || r.has_focus());
    let id = ui.id().with("back-light");
    let t = animate(ui.ctx(), id, f32::from(over), 0., 0.2, out_quint);
    let p = ui.painter();
    let fill = blend(
        Color32::from_rgb(222, 49, 174),
        Color32::from_rgb(255, 134, 221),
        t,
    );
    plate(p, r, fill, fill);
    chevron(p, r.center() - vec2(31. * s, 0.), s, CONTENT, -1.);
    let at = r.center() + vec2(8. * s, 0.);
    p.text(
        at,
        Align2::CENTER_CENTER,
        "Back",
        kind.body(15. * s),
        CONTENT,
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Glyph {
    Mods,
    Random,
    Options,
}

impl Glyph {
    fn accent(self) -> Color32 {
        match self {
            Self::Mods => Color32::from_rgb(178, 255, 102),
            Self::Random => HIGHLIGHT,
            Self::Options => Color32::from_rgb(140, 102, 255),
        }
    }
    fn paint(self, p: &Painter, c: Pos2, s: f32, color: Color32) {
        let v = |x: f32, y: f32| c + vec2(x, y) * s;
        let pen = Stroke::new(1.9 * s, color);
        let head = |tip: Pos2, d: f32| {
            p.add(egui::Shape::convex_polygon(
                vec![
                    tip,
                    tip + vec2(-4. * d, -3.4) * s,
                    tip + vec2(-4. * d, 3.4) * s,
                ],
                color,
                Stroke::NONE,
            ));
        };
        match self {
            Self::Mods => {
                p.line_segment([v(-7., -3.), v(4., -3.)], pen);
                p.line_segment([v(-4., 3.), v(7., 3.)], pen);
                head(v(7.5, -3.), 1.);
                head(v(-7.5, 3.), -1.);
            }
            Self::Random => {
                for d in [-1., 1.] {
                    p.add(egui::Shape::line(
                        vec![
                            v(-7., 4. * d),
                            v(-4., 4. * d),
                            v(2., -4. * d),
                            v(4., -4. * d),
                        ],
                        pen,
                    ));
                    head(v(7.5, -4. * d), 1.);
                }
            }
            Self::Options => controls::icon_scaled(p, c, Icon::Settings, color, 0.87 * s),
        }
    }
}

/// ScreenFooterButton. Same identifier and return value as `FooterModule`.
#[derive(Clone, Copy)]
pub(crate) struct FooterButton<'a> {
    pub glyph: Glyph,
    pub label: &'a str,
    pub key: &'a str,
    pub active: bool,
    pub enabled: bool,
}

impl FooterButton<'_> {
    pub fn show(self, ui: &Ui, kind: &Type, r: Rect) -> bool {
        let sense = if self.enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui.interact(r, ui.id().with(self.label), sense);
        cue::voice(ui.ctx(), response.id, Voice::BUTTON);
        let s = r.height() / 56.;
        let over = self.enabled && (response.hovered() || response.has_focus());
        let id = ui.id().with(("footer", self.glyph as u8));
        let ease = |name: &str, on: bool| {
            animate(ui.ctx(), id.with(name), f32::from(on), 0., 0.15, out_quint)
        };
        let (hover, active) = (ease("hover", over), ease("active", self.active));
        let accent = self.glyph.accent();
        let mut fill = blend(blend(BG4, BG3, 0.4), accent, active);
        if self.enabled {
            fill = blend(fill, Color32::WHITE, 0.14 * hover);
        } else {
            fill = blend(fill, Color32::BLACK, 0.45);
        }
        let dim = if self.enabled { 1. } else { 0.6 };
        let text = blend(CONTENT, BG6, active).gamma_multiply(dim);
        let mark = blend(accent, BG6, active).gamma_multiply(dim);
        let p = ui.painter();
        plate(p, r, fill, blend(fill, accent, 0.2));
        self.glyph
            .paint(p, r.center() + vec2(1., -13.) * s, s, mark);
        let at = r.center() + vec2(-1., 10.) * s;
        p.text(
            at,
            Align2::CENTER_CENTER,
            self.label,
            kind.body(13.4 * s),
            text,
        );
        let bar = Rect::from_center_size(
            pos2(r.center().x - 5. * s, r.bottom() - 2. * s),
            vec2(88., 3.4) * s,
        );
        p.rect_filled(bar, 1.7 * s, mark);
        let press = if response.clicked() && self.enabled {
            ui.ctx().input(|i| i.time)
        } else {
            f64::MIN
        };
        let glow = pulse(ui.ctx(), id.with("press"), press);
        if glow > 0. {
            let white = Color32::from_white_alpha((230. * glow) as u8);
            plate(p, r, white, white);
        }
        let response = response.on_hover_text(format!("{}  {}", self.label, self.key));
        self.enabled
            && response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
    }
}

/// Flash(): 800 ms, restarted by a newer press.
fn pulse(ctx: &Context, id: Id, press: f64) -> f32 {
    let now = ctx.input(|i| i.time);
    let start = ctx.data_mut(|d| {
        let last = d.get_temp_mut_or_insert_with(id, || f64::MIN);
        *last = last.max(press);
        *last
    });
    let t = (now - start) as f32 / 0.8;
    if t >= 1. || reduced(ctx) {
        return 0.;
    }
    ctx.request_repaint();
    1. - out_quint(t)
}

/// Keeps the previous cover until the next one is decoded, then crossfades
/// (BackgroundScreenBeatmap: 500 ms, OutQuint). Holds texture handles only.
#[derive(Default)]
pub(crate) struct Backdrop {
    current: Option<(Id, TextureHandle)>,
    previous: Option<TextureHandle>,
    since: f64,
}

impl Backdrop {
    /// `source` changes with the image, not with its blur level. `latest` is
    /// absent while it is decoded. Clear when a map really has no cover.
    pub fn draw(&mut self, p: &Painter, r: Rect, latest: Option<(Id, TextureHandle)>) {
        let now = p.ctx().input(|i| i.time);
        if let Some(latest) = latest {
            if self.current.as_ref().is_some_and(|(id, _)| *id != latest.0) {
                self.previous = self.current.take().map(|(_, texture)| texture);
                self.since = now;
            }
            self.current = Some(latest);
        }
        let t = if reduced(p.ctx()) {
            1.
        } else {
            ((now - self.since) as f32 / 0.5).clamp(0., 1.)
        };
        if t >= 1. {
            self.previous = None;
        } else if self.previous.is_some() {
            p.ctx().request_repaint();
        }
        let paint = |texture: &TextureHandle, alpha: f32| {
            let cover = Cover::of(texture);
            p.image(
                cover.texture,
                r,
                cover.fill(r),
                Color32::WHITE.gamma_multiply(alpha),
            );
        };
        if let Some(old) = &self.previous {
            paint(old, 1.);
        }
        if let Some((_, texture)) = &self.current {
            paint(
                texture,
                if self.previous.is_some() {
                    out_quint(t)
                } else {
                    1.
                },
            );
        }
        p.rect_filled(r, 0, Color32::from_rgba_unmultiplied(14, 12, 20, 76));
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_stay_inside_their_feather_and_keep_texture_coordinates() {
        let r = Rect::from_min_size(pos2(10., 20.), vec2(300., 60.));
        let uv = Rect::from_min_max(pos2(0., 0.3), pos2(1., 0.7));
        for (radius, dpi) in [(9., 1.), (40., 1.25), (0., 2.)] {
            let texture = Some((TextureId::User(3), uv));
            let mesh = strip_mesh(r, radius, dpi, texture, |_| Color32::WHITE);
            assert!(mesh.is_valid());
            assert_eq!(mesh.texture_id, TextureId::User(3));
            for v in &mesh.vertices {
                assert!(
                    r.expand(0.5 / dpi + 0.001).contains(v.pos),
                    "{radius} {:?}",
                    v.pos
                );
                assert!(uv.expand(0.001).contains(v.uv));
            }
            // Every solid pixel is covered: compare the area with the ideal one.
            let area: f32 = mesh
                .indices
                .chunks(3)
                .map(|t| {
                    let [a, b, c] = [0, 1, 2].map(|i| mesh.vertices[t[i] as usize].pos);
                    ((b - a).x * (c - a).y - (b - a).y * (c - a).x).abs() * 0.5
                })
                .sum();
            let k = radius.clamp(0.5 / dpi, 30.);
            let ideal = r.area() - (4. - PI) * k * k;
            assert!(
                (area - ideal).abs() < 0.02 * ideal,
                "{radius}: {area} {ideal}"
            );
        }
    }

    #[test]
    fn values_follow_the_reference_formats() {
        assert_eq!(number(4.), "4");
        assert_eq!(number(9.6), "9.6");
        assert_eq!(number(10.), "10");
        assert_eq!(number(0.), "0");
        assert_eq!(length(28_400.), "00:28");
        assert_eq!(length(3_725_000.), "1:02:05");
        assert_eq!(star_ink(7.74), AMBER);
        assert_eq!(star_ink(20.), Color32::from_rgb(101, 99, 222));
    }

    #[test]
    fn cover_is_darkest_under_the_text_and_never_brightened() {
        assert_eq!(cover_light(vec2(0., 0.5), 9.), 0.5);
        let mut last = 0.;
        for i in 0..=20 {
            let v = cover_light(vec2(i as f32 / 20., 0.5), 9.);
            assert!(v >= last && v <= 0.8);
            last = v;
        }
    }

    #[test]
    fn backdrop_waits_for_a_texture_then_releases_the_old_one() {
        let ctx = Context::default();
        let load = |name: &str| {
            let image = egui::ColorImage::new([2, 2], Color32::WHITE);
            (
                Id::new(name),
                ctx.load_texture(name, image, Default::default()),
            )
        };
        let (a, b) = (load("a"), load("b"));
        let mut backdrop = Backdrop::default();
        let mut frame = |time, latest: Option<(Id, TextureHandle)>| {
            let input = egui::RawInput {
                time: Some(time),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                let p = ctx.debug_painter();
                backdrop.draw(&p, ctx.screen_rect(), latest.clone());
            });
            (
                backdrop.current.as_ref().map(|c| c.0),
                backdrop.previous.is_some(),
            )
        };
        assert_eq!(frame(1., Some(a.clone())), (Some(a.0), false));
        assert_eq!(frame(2., None), (Some(a.0), false));
        assert_eq!(frame(3., Some(b.clone())), (Some(b.0), true));
        assert_eq!(frame(3.2, Some(b.clone())), (Some(b.0), true));
        assert_eq!(frame(3.6, Some(b.clone())), (Some(b.0), false));
    }

    #[test]
    fn a_row_flashes_when_it_becomes_current_not_when_it_first_appears() {
        let ctx = Context::default();
        let run = |time, current| {
            let mut value = 0.;
            let input = egui::RawInput {
                time: Some(time),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| value = flash(ctx, Id::new("row"), current));
            value
        };
        assert_eq!(run(1., true), 0.);
        assert_eq!(run(2., false), 0.);
        assert_eq!(run(3., true), 0.4);
        assert!(run(3.1, true) < 0.4);
        assert_eq!(run(4.1, true), 0.);
    }
}
