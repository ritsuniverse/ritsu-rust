//! Lazer Song Select, adapted from ppy's Panel, PanelBeatmapSet, PanelBeatmap,
//! BeatmapTitleWedge and ScreenFooterButton (MIT) as themed by Ritsu.
//!
//! Lengths are in the 1280 × 720 space of `song_select::geometry`, where one
//! osu! unit measures 0.889. `s` converts them to points.
use crate::controls::{self, Icon, plate};
use egui::epaint::{Mesh, TextureId, Vertex};
use egui::{
    Align2, Color32, Context, FontFamily, FontId, Id, Painter, Pos2, Rect, Sense, Stroke,
    TextureHandle, Ui, Vec2, pos2, vec2,
};
use ritsu_framework::ui::{
    cue::{self, Voice},
    motion::{animate, out_quint, reduced},
};
use std::f32::consts::{FRAC_PI_2, PI};

// OverlayColourProvider, Blue scheme (hue 200).
const BG3: Color32 = Color32::from_rgb(57, 66, 70);
const BG4: Color32 = Color32::from_rgb(46, 53, 56);
const BG6: Color32 = Color32::from_rgb(23, 27, 28);
const HIGHLIGHT: Color32 = Color32::from_rgb(102, 204, 255);
const CONTENT: Color32 = Color32::WHITE;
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

/// State supplied by the carousel. `selected` and `hover` are eased 0..1.
#[derive(Clone, Copy)]
pub(crate) struct Motion {
    pub id: Id,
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

pub(super) fn hearted(p: &Painter, r: Rect, s: f32) {
    p.text(
        r.right_center() - vec2(44. * s, 0.),
        Align2::CENTER_CENTER,
        "♥",
        FontId::proportional(17. * s),
        crate::theme::PINK,
    );
}

pub(super) fn chevron(p: &Painter, c: Pos2, s: f32, color: Color32, side: f32) {
    let v = |x: f32, y: f32| c + vec2(x * side, y) * s;
    p.add(egui::Shape::line(
        vec![v(-3.5, -7.), v(3.5, 0.), v(-3.5, 7.)],
        Stroke::new(3.2 * s, color),
    ));
}

/// C# `0.##`.
pub(super) fn number(value: f64) -> String {
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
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
    pub fn draw(&mut self, p: &Painter, r: Rect, latest: Option<(Id, TextureHandle)>, veil: bool) {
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
        if veil {
            p.rect_filled(r, 0, Color32::from_rgba_unmultiplied(14, 12, 20, 76));
        }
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
        assert_eq!(star_ink(7.74), AMBER);
        assert_eq!(star_ink(20.), Color32::from_rgb(101, 99, 222));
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
                backdrop.draw(&p, ctx.screen_rect(), latest.clone(), true);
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
}
