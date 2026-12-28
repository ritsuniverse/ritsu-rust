//! A slider is one translucent surface, even where it doubles back. Rasterise
//! the union of round-ended segments, shading only the closest centreline.
use super::{Skin, WHITE, alpha, shade};
use crate::skin::look::{Gradient, Hue, Size, Way};
use egui::{Color32, ColorImage, Pos2, Rect, TextureHandle, TextureOptions};
use ritsu_framework::render::Painter;
use std::sync::Arc;

mod preload;
pub use preload::SliderReserve;

#[derive(Clone, PartialEq)]
pub(super) struct Style {
    legacy: bool,
    radius: f32,
    border: Color32,
    body: Color32,
    /// Of the border, as a multiple.
    thick: f32,
    /// Instead of the colours of the body and of the border.
    graded: [Option<Gradient>; 2],
}

/// Colours of a gradient that are told apart along a track.
const SHADES: usize = 48;

impl Style {
    pub(super) fn new(skin: &Skin, radius: f32, combo: Color32) -> Self {
        let look = &skin.look;
        let own = |hue, usual| look.flat(hue).unwrap_or(usual);
        let graded = [Hue::Track, Hue::Border]
            .map(|hue| look.paint(hue).and_then(|paint| paint.gradient().cloned()));
        let (border, body) = if skin.active {
            (
                skin.slider_border.unwrap_or(WHITE),
                skin.slider_track.unwrap_or(combo),
            )
        } else {
            (combo, shade(combo, 0.20))
        };
        Self {
            legacy: skin.active,
            radius: radius * look.size(Size::Body),
            border: own(Hue::Border, border),
            body: own(Hue::Track, body),
            thick: look.size(Size::Border),
            graded,
        }
    }

    pub(super) fn outline(radius: f32, border: Color32) -> Self {
        Self {
            legacy: false,
            radius,
            border,
            body: Color32::TRANSPARENT,
            thick: 1.,
            graded: [None, None],
        }
    }

    // LegacySliderBody.ColourAt and ArgonSliderBody (ppy, MIT). Fade-in
    // is applied separately to the entire texture at draw time.
    fn palette(&self) -> Vec<Color32> {
        self.palette_of(self.body, self.border).0
    }
    /// One for each step of the gradients, and where the border begins.
    fn palettes(&self) -> Vec<(Vec<Color32>, f32)> {
        if self.graded == [None, None] {
            return vec![];
        }
        let color = |i: usize, usual: Color32, t| {
            let graded = self.graded[i].as_ref();
            graded.map_or(usual, |gradient| gradient.at(t))
        };
        (0..SHADES)
            .map(|i| {
                let t = i as f32 / (SHADES - 1) as f32;
                self.palette_of(color(0, self.body, t), color(1, self.border, t))
            })
            .collect()
    }
    fn palette_of(&self, colour: Color32, border: Color32) -> (Vec<Color32>, f32) {
        let (body, edge, outer, inner) = if self.legacy {
            let lighten = |v: u8| (v as f32 * 1.125 + 63.75).round() as u8;
            let c = colour;
            (
                0.8125,
                59. / 64.,
                alpha(shade(c, 1. / 1.1), 0.7),
                alpha(
                    Color32::from_rgb(lighten(c.r()), lighten(c.g()), lighten(c.b())),
                    0.7,
                ),
            )
        } else {
            let c = alpha(colour, 0.98);
            (0.690, 0.862, c, c)
        };
        let body = (edge - (edge - body) * self.thick).max(0.01);
        let aa = (0.55 / self.radius)
            .min((edge - body) * 0.45)
            .min(body * 0.5);
        let stops = [
            (0., inner),
            (body - aa, outer),
            (body + aa, border),
            (edge - aa, border),
            (
                edge + aa,
                if self.legacy {
                    alpha(Color32::BLACK, 0.25)
                } else {
                    Color32::TRANSPARENT
                },
            ),
            (1., Color32::TRANSPARENT),
        ];
        let all = (0..=1024)
            .map(|i| {
                let t = i as f32 / 1024.;
                let j = stops.partition_point(|(d, _)| *d < t).max(1);
                let (a, c) = stops[j - 1];
                let (b, next) = stops[j];
                c.lerp_to_gamma(next, ((t - a) / (b - a).max(1e-6)).min(1.))
            })
            .collect();
        (all, body)
    }
}

/// CPU-side slider work for the last completed draw of one view.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SliderMetrics {
    pub live_projections: usize,
    pub projected_points: usize,
    pub projection_hits: usize,
    pub live_textures: usize,
    pub created: usize,
    pub partial_updates: usize,
    pub rasterized_pixels: usize,
    pub cache_hits: usize,
}

#[derive(Default)]
pub(super) struct Cache {
    projections: Vec<Projection>,
    preload: preload::Queue,
    scratch: Vec<Pos2>,
    pending: SliderMetrics,
    pub(super) last: SliderMetrics,
}

struct Projection {
    start: f64,
    field: Rect,
    // Retain the Arc so the allocator cannot recycle its address for a new curve.
    path: Arc<[[f32; 2]]>,
    points: Vec<Pos2>,
    bounds: Rect,
    visible: Vec<Pos2>,
    cut: Option<Cut>,
    track: Option<Track>,
    used: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Cut {
    Full,
    Through(usize, Pos2),
    From(usize, Pos2),
}

pub(super) struct Slider<'a> {
    projection: &'a mut Projection,
    scratch: &'a mut Vec<Pos2>,
    metrics: &'a mut SliderMetrics,
    preload: &'a mut preload::Queue,
}

struct Track {
    bounds: Rect,
    style: Style,
    size: [usize; 2],
    scale: f32,
    texture: Option<TextureHandle>,
    palette: Vec<Color32>,
    palettes: Vec<(Vec<Color32>, f32)>,
}

impl Cache {
    pub(super) fn finish_frame(&mut self) {
        self.projections.retain_mut(|p| std::mem::take(&mut p.used));
        self.last = std::mem::take(&mut self.pending);
        self.last.live_projections = self.projections.len();
        self.last.live_textures = self
            .projections
            .iter()
            .filter(|p| p.track.is_some())
            .count();
    }

    pub(super) fn project(
        &mut self,
        field: Rect,
        start: f64,
        path: &Arc<[[f32; 2]]>,
    ) -> Slider<'_> {
        let projection = match self.projections.iter().position(|p| {
            !p.used && p.start == start && p.field == field && Arc::ptr_eq(&p.path, path)
        }) {
            Some(i) => {
                let projection = &mut self.projections[i];
                if *crate::disabled_cache() == crate::DisabledCache::Slider {
                    // Isolate point projection, preserving the raster texture,
                    // visible cut, and partial uploads across frames.
                    self.pending.projected_points += path.len();
                    projection.points.clear();
                    projection
                        .points
                        .extend(path.iter().map(|&[x, y]| super::point(field, x, y)));
                    projection.bounds = Rect::from_points(&projection.points);
                } else {
                    self.pending.projection_hits += 1;
                }
                projection
            }
            None => {
                self.pending.projected_points += path.len();
                let points: Vec<_> = path
                    .iter()
                    .map(|&[x, y]| super::point(field, x, y))
                    .collect();
                self.projections.push(Projection {
                    start,
                    field,
                    path: path.clone(),
                    bounds: Rect::from_points(&points),
                    points,
                    visible: Vec::new(),
                    cut: None,
                    track: None,
                    used: false,
                });
                self.projections.last_mut().unwrap()
            }
        };
        projection.used = true;
        Slider {
            projection,
            scratch: &mut self.scratch,
            metrics: &mut self.pending,
            preload: &mut self.preload,
        }
    }
}

impl<'a> Slider<'a> {
    pub(super) fn points(&self) -> &[Pos2] {
        &self.projection.points
    }

    pub(super) fn draw(
        self,
        painter: &Painter,
        style: Style,
        cut: Cut,
        opacity: f32,
    ) -> &'a [Pos2] {
        let p = self.projection;
        // Keep all original samples for ball timing. Only the visible path is
        // deduplicated, after clipping, just like the unprojected animation.
        let changed = if p.cut == Some(cut) {
            None
        } else {
            let next = self.scratch;
            next.clear();
            match cut {
                Cut::Full => next.extend_from_slice(&p.points),
                Cut::Through(i, tip) => {
                    next.extend_from_slice(&p.points[..=i]);
                    next.push(tip);
                }
                Cut::From(i, tip) => {
                    next.extend_from_slice(&p.points[i..]);
                    next[0] = tip;
                }
            }
            next.dedup();
            p.cut = Some(cut);
            std::mem::swap(&mut p.visible, next);
            if p.track.is_some() {
                changed_bounds(next, &p.visible)
            } else {
                None
            }
        };
        p.track = p.draw_track(painter, style, changed, opacity, self.metrics, self.preload);
        &p.visible
    }
}

impl Projection {
    fn draw_track(
        &mut self,
        painter: &Painter,
        style: Style,
        changed: Option<Rect>,
        opacity: f32,
        metrics: &mut SliderMetrics,
        preload: &mut preload::Queue,
    ) -> Option<Track> {
        let bounds = self.bounds;
        let points = &self.visible;
        if points.len() < 2 || style.radius <= 0. || !bounds.is_finite() {
            return None;
        }
        let ctx = painter.ctx();
        let viewport = preload::Viewport::new(ctx, painter.clip_rect());
        let (bounds, scale, size) = viewport.layout(bounds, style.radius)?;
        let prepared = if self.track.is_none() && self.cut == Some(Cut::Full) {
            preload.take(self, viewport, &style)
        } else {
            None
        };
        let style = Style {
            radius: style.radius * scale,
            ..style
        };
        let (mut track, changed) = match self.track.take() {
            Some(t)
                if t.bounds == bounds && t.style == style && t.size == size && t.scale == scale =>
            {
                metrics.cache_hits += 1;
                (t, changed)
            }
            _ => {
                metrics.created += 1;
                (
                    Track {
                        bounds,
                        style: style.clone(),
                        texture: None,
                        size,
                        scale,
                        palette: style.palette(),
                        palettes: style.palettes(),
                    },
                    Some(if self.cut == Some(Cut::Full) {
                        self.bounds
                    } else {
                        Rect::from_points(points)
                    }),
                )
            }
        };
        if let Some(changed) = changed {
            let to_pixel = |p: Pos2| ((p - bounds.min) * scale).to_pos2();
            let ([x, y], [w, h]) = region(changed, bounds, scale, style.radius, size);
            if w > 0 && h > 0 {
                metrics.partial_updates += 1;
                if prepared.is_none() {
                    metrics.rasterized_pixels += w * h;
                }
                let offset = egui::vec2(x as f32, y as f32);
                let path = points.iter().map(|&p| to_pixel(p) - offset);
                if track.texture.is_none()
                    && prepared.is_none()
                    && track.palettes.is_empty()
                    && points.len() <= 256
                    && w <= 512
                    && h <= 512
                {
                    track.texture = preload.1.take(size);
                }
                let accelerated = if let Some(texture) = track
                    .texture
                    .as_ref()
                    .filter(|_| track.palettes.is_empty() && points.len() <= 256)
                {
                    let visible = segments(path.clone()).filter(|&(a, b)| {
                        let r = Rect::from_two_pos(a, b).expand(style.radius);
                        r.right() > 0.
                            && r.left() < w as f32
                            && r.bottom() > 0.
                            && r.top() < h as f32
                    });
                    ritsu_framework::render::stroke_patch(
                        texture.id(),
                        [x, y, w, h],
                        1024. / style.radius,
                        &track.palette,
                        visible,
                    )
                } else {
                    false
                };
                if !accelerated {
                    let image = if let Some(image) = prepared {
                        image
                    } else if track.palettes.is_empty() {
                        raster([w, h], path, style.radius, &track.palette)
                    } else {
                        let whole = Rect::from_min_max(
                            to_pixel(self.bounds.min),
                            to_pixel(self.bounds.max),
                        )
                        .expand(style.radius)
                        .translate(-offset);
                        let graded = Graded {
                            ways: style.graded.each_ref().map(|graded| {
                                let Some(graded) = graded else {
                                    return Course::Along;
                                };
                                match graded.way {
                                    Way::Along => Course::Along,
                                    _ => Course::across(graded.angle, whole),
                                }
                            }),
                            palettes: &track.palettes,
                            path: along(&self.points, self.cut, scale),
                        };
                        graded.raster([w, h], path, style.radius)
                    };
                    if let Some(texture) = track.texture.as_mut() {
                        texture.set_partial([x, y], image, TextureOptions::LINEAR);
                    } else {
                        // Preserve the dirty rectangle's pixel origin and transparent padding.
                        // Initialising the GPU texture here avoids a second upload.
                        let full = pad(size, [x, y], image);
                        track.texture = Some(ritsu_framework::render::stroke_texture(ctx, full));
                    }
                }
            }
        }
        painter.image(
            track
                .texture
                .get_or_insert_with(|| {
                    ritsu_framework::render::stroke_texture(
                        ctx,
                        ColorImage::new(size, Color32::TRANSPARENT),
                    )
                })
                .id(),
            bounds,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
            alpha(WHITE, opacity),
        );
        Some(track)
    }
}

// The offset is part of the raster calculation, including for a full track.
fn region(
    changed: Rect,
    bounds: Rect,
    scale: f32,
    radius: f32,
    size: [usize; 2],
) -> ([usize; 2], [usize; 2]) {
    let to_pixel = |p: Pos2| ((p - bounds.min) * scale).to_pos2();
    let dirty =
        Rect::from_min_max(to_pixel(changed.min), to_pixel(changed.max)).expand(radius + 1.);
    let x = (dirty.left() as usize).min(size[0]);
    let y = (dirty.top() as usize).min(size[1]);
    let w = (dirty.right().ceil() as usize).min(size[0]) - x;
    let h = (dirty.bottom().ceil() as usize).min(size[1]) - y;

    ([x, y], [w, h])
}

// Snaking changes either end. Include the neighbouring common vertices
// to cover both the new segments and any pixels vacated by the old tip.
fn changed_bounds(before: &[Pos2], after: &[Pos2]) -> Option<Rect> {
    if before == after {
        return None;
    }
    let prefix = before.iter().zip(after).take_while(|(a, b)| a == b).count();
    let suffix = before[prefix..]
        .iter()
        .rev()
        .zip(after[prefix..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let changed = |path: &[Pos2]| {
        Rect::from_points(&path[prefix.saturating_sub(1)..path.len() - suffix.saturating_sub(1)])
    };
    Some(changed(before).union(changed(after)))
}

/// Lengths of the whole path and of what comes before the visible part.
fn along(points: &[Pos2], cut: Option<Cut>, scale: f32) -> [f32; 2] {
    let length = |points: &[Pos2]| -> f32 {
        points.windows(2).map(|p| p[0].distance(p[1])).sum::<f32>() * scale
    };
    let before = match cut {
        Some(Cut::From(i, tip)) => length(&points[..=i]) + points[i].distance(tip) * scale,
        _ => 0.,
    };
    [length(points).max(1.), before]
}

/// How a gradient goes over a track.
#[derive(Clone, Copy)]
enum Course {
    /// With the slider, from its start to its end.
    Along,
    /// Across the screen: how much each pixel adds, and the start.
    Across(egui::Vec2, f32),
}
impl Course {
    fn across(angle: f32, whole: Rect) -> Self {
        let way = egui::Vec2::angled(angle.to_radians());
        let reach = 0.5 * (way.x.abs() * whole.width() + way.y.abs() * whole.height());
        let step = way / (2. * reach.max(1.));
        Self::Across(step, 0.5 - step.dot(whole.center().to_vec2()))
    }
}
struct Graded<'a> {
    ways: [Course; 2],
    palettes: &'a [(Vec<Color32>, f32)],
    path: [f32; 2],
}
impl Graded<'_> {
    fn raster(
        &self,
        size: [usize; 2],
        points: impl Iterator<Item = Pos2>,
        radius: f32,
    ) -> ColorImage {
        let [width, height] = size;
        // How far each pixel is from the closest part of the path, and how far
        // that part is from the start.
        let mut near = vec![(f32::INFINITY, 0f32); width * height];
        let [whole, mut gone] = self.path;
        let points: Vec<_> = points.collect();
        for pair in points.windows(2) {
            let (a, d) = (pair[0], pair[1] - pair[0]);
            let long = d.length();
            let rect = Rect::from_two_pos(pair[0], pair[1]).expand(radius);
            let x = (rect.left() as usize).min(width)..(rect.right().ceil() as usize).min(width);
            let y = rect.top() as usize..(rect.bottom().ceil() as usize).min(height);
            for y in y {
                for x in x.clone() {
                    let to = egui::vec2(x as f32 + 0.5 - a.x, y as f32 + 0.5 - a.y);
                    let t = (to.dot(d) / d.length_sq().max(f32::EPSILON)).clamp(0., 1.);
                    let far = (to - d * t).length_sq();
                    let pixel = &mut near[y * width + x];
                    if far < pixel.0 {
                        *pixel = (far, gone + t * long);
                    }
                }
            }
            gone += long;
        }
        let pixel = |(i, (far, at)): (usize, (f32, f32))| {
            let far = far.sqrt() / radius;
            if far >= 1. {
                return Color32::TRANSPARENT;
            }
            let border = usize::from(far >= self.palettes[0].1);
            let t = match self.ways[border] {
                Course::Along => at / whole,
                Course::Across(step, start) => {
                    start + step.dot(egui::vec2((i % width) as f32, (i / width) as f32))
                }
            };
            let last = (self.palettes.len() - 1) as f32;
            let palette = &self.palettes[(t.clamp(0., 1.) * last).round() as usize].0;
            palette[(far * (palette.len() - 1) as f32) as usize]
        };
        ColorImage {
            size,
            pixels: near.into_iter().enumerate().map(pixel).collect(),
        }
    }
}

fn pad(size: [usize; 2], [x, y]: [usize; 2], image: ColorImage) -> ColorImage {
    if image.size == size {
        return image;
    }
    let mut full = ColorImage::new(size, Color32::TRANSPARENT);
    let w = image.size[0];
    if w != 0 {
        for (row, source) in image.pixels.chunks_exact(w).enumerate() {
            let start = (y + row) * size[0] + x;
            full.pixels[start..start + w].copy_from_slice(source);
        }
    }
    full
}

fn segments(mut points: impl Iterator<Item = Pos2>) -> impl Iterator<Item = (Pos2, Pos2)> {
    let mut a = points.next().unwrap();
    // The ruleset samples even straight tracks every three playfield units.
    // Collapse aligned samples during shading only. Keep the original samples
    // for the snake's dirty bounds, including the last point before a reversal.
    let mut points = points.peekable();
    std::iter::from_fn(move || {
        let mut b = points.next()?;
        let axis = b - a;
        let tolerance = 0.001 * axis.length();
        while let Some(&next) = points.peek() {
            if axis.dot(next - b) <= 0. || axis.rot90().dot(next - a).abs() > tolerance {
                break;
            }
            b = points.next().unwrap();
        }
        let pair = (a, b);
        a = b;
        Some(pair)
    })
}

fn raster(
    size: [usize; 2],
    points: impl Iterator<Item = Pos2>,
    radius: f32,
    palette: &[Color32],
) -> ColorImage {
    let [width, height] = size;
    let mut distance = vec![f32::INFINITY; width * height];
    for (a, b) in segments(points) {
        let rect = Rect::from_two_pos(a, b).expand(radius);
        let x0 = (rect.left() as usize).min(width);
        let x1 = (rect.right().ceil() as usize).min(width);
        let d = b - a;
        let inv = 1. / d.length_sq().max(f32::EPSILON);
        if x1 > x0 {
            for y in rect.top() as usize..(rect.bottom().ceil() as usize).min(height) {
                let dy = y as f32 + 0.5 - a.y;
                let update = |center: f32, pixel: &mut f32| {
                    let dx = center - a.x;
                    let t = ((dx * d.x + dy * d.y) * inv).clamp(0., 1.);
                    let x = dx - t * d.x;
                    let y = dy - t * d.y;
                    let candidate = x * x + y * y;
                    // The buffer starts at infinity and never stores NaN.
                    *pixel = if candidate < *pixel {
                        candidate
                    } else {
                        *pixel
                    };
                };
                // Fixed-width groups let LLVM vectorise independent projections.
                // Half-integer centres are exact at the texture size limit.
                let row = &mut distance[y * width + x0..y * width + x1];
                let (groups, tail) = row.as_chunks_mut::<8>();
                let mut center = x0 as f32 + 0.5;
                for group in groups {
                    for (i, pixel) in group.iter_mut().enumerate() {
                        update(center + i as f32, pixel);
                    }
                    center += 8.;
                }
                for (i, pixel) in tail.iter_mut().enumerate() {
                    update(center + i as f32, pixel);
                }
            }
        }
    }
    let factor = (palette.len() - 1) as f32 / radius;
    let last = palette.len() - 1;
    let mut pixels = Vec::with_capacity(distance.len());
    let (groups, tail) = distance.as_chunks::<8>();
    for group in groups {
        let indices = group.map(|d| (d.sqrt() * factor) as i32);
        pixels.extend(indices.map(|i| palette[(i as usize).min(last)]));
    }
    pixels.extend(
        tail.iter()
            .map(|d| palette[((d.sqrt() * factor) as usize).min(last)]),
    );
    ColorImage { size, pixels }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    fn legacy() -> Style {
        Style {
            radius: 10.,
            legacy: true,
            border: WHITE,
            body: Color32::BLACK,
            thick: 1.,
            graded: [None, None],
        }
    }

    #[test]
    fn batched_rows_match_scalar_projection_at_every_palette_index() {
        // Encode the index so even adjacent shades can be distinguished.
        let palette: Vec<_> = (0u16..=1024)
            .map(|i| Color32::from_rgb(i as u8, (i >> 8) as u8, 0))
            .collect();
        let radius = 8.375;
        let path = [
            pos2(-3.75, 4.25),
            pos2(28.125, 19.5),
            pos2(20.375, -4.25),
            pos2(20.375, -4.25),
            pos2(2.75, 20.25),
        ];
        for width in 1..=40 {
            let image = raster([width, 24], path.into_iter(), radius, &palette);
            for y in 0..24 {
                for x in 0..width {
                    let mut distance = f32::INFINITY;
                    for pair in path.windows(2) {
                        let a = pair[0];
                        let d = pair[1] - a;
                        let inv = 1. / d.length_sq().max(f32::EPSILON);
                        let dx = x as f32 + 0.5 - a.x;
                        let dy = y as f32 + 0.5 - a.y;
                        let t = ((dx * d.x + dy * d.y) * inv).clamp(0., 1.);
                        let sx = dx - t * d.x;
                        let sy = dy - t * d.y;
                        distance = distance.min(sx * sx + sy * sy);
                    }
                    let index = (distance.sqrt() * (1024. / radius)) as usize;
                    assert_eq!(image[(x, y)], palette[index.min(1024)]);
                }
            }
        }
    }

    #[test]
    fn backtracking_preserves_one_round_cap_and_one_layer() {
        let a = pos2(15.5, 15.5);
        let b = pos2(45.5, 15.5);
        let draw = |path: &[Pos2]| raster([64, 32], path.iter().copied(), 10., &legacy().palette());
        let line = draw(&[a, b]);
        assert_eq!(line, draw(&[a, b, b, a]));
        assert_eq!(
            line,
            draw(&[a, pos2(24.5, 15.5), pos2(36.5, 15.5), b, pos2(21.5, 15.5)])
        );
        assert!(line[(54, 15)].a() > line[(30, 15)].a());
        assert_eq!(line[(54, 24)], Color32::TRANSPARENT);
        assert_eq!(line[(30, 15)].a(), alpha(WHITE, 0.70).a());
    }

    #[test]
    fn crossing_hides_internal_borders_without_accumulating_alpha() {
        let path = [
            pos2(5.5, 32.5),
            pos2(59.5, 32.5),
            pos2(32.5, 5.5),
            pos2(32.5, 59.5),
        ];
        for style in [
            legacy(),
            Style {
                legacy: false,
                ..legacy()
            },
        ] {
            let image = raster([64, 64], path.into_iter(), 10., &style.palette());
            assert_eq!(
                image[(32, 32)].a(),
                alpha(WHITE, if style.legacy { 0.70 } else { 0.98 }).a()
            );
            assert_eq!(image[(32, 32)], image[(23, 32)]);
            assert_eq!(image[(32, 32)], image[(32, 41)]);
        }
    }

    #[test]
    fn a_gradient_follows_the_slider_or_crosses_it() {
        let gradient = |way| Gradient {
            way,
            stops: vec![(0., [255, 0, 0]), (1., [0, 0, 255])],
            angle: 0.,
            spin: Default::default(),
            turns: 0.,
        };
        // Down on the left, then up on the right: both ends are level.
        let path = [
            pos2(15., 12.),
            pos2(15., 90.),
            pos2(85., 90.),
            pos2(85., 12.),
        ];
        let whole = Rect::from_min_size(Pos2::ZERO, egui::vec2(100., 100.));
        let draw = |way, cut, path: &[Pos2], full: &[Pos2]| {
            let style = Style {
                graded: [None, Some(gradient(way))],
                ..legacy()
            };
            let palettes = style.palettes();
            let course = match way {
                Way::Along => Course::Along,
                _ => Course::across(0., whole),
            };
            let graded = Graded {
                ways: [Course::Along, course],
                palettes: &palettes,
                path: along(full, cut, 1.),
            };
            graded.raster([100, 100], path.iter().copied(), 10.)
        };
        let border = |image: &ColorImage, x| image[(x, 40)];
        let across = draw(Way::Linear, None, &path, &path);
        let (left, right) = (border(&across, 6), border(&across, 93));
        assert!(left.r() > 190 && right.b() > 190, "{left:?} {right:?}");
        let with = draw(Way::Along, None, &path, &path);
        let early = with[(6, 14)];
        let bottom = with[(50, 98)];
        assert!(
            early.r() > 190 && bottom.r().abs_diff(bottom.b()) < 20,
            "{early:?} {bottom:?}"
        );
        // What is left of a slider keeps its colours.
        let rest = [pos2(50., 90.), path[2], path[3]];
        let cut = draw(Way::Along, Some(Cut::From(1, rest[0])), &rest, &path);
        assert_eq!(cut[(93, 40)], with[(93, 40)]);
        assert_eq!(cut[(6, 40)], Color32::TRANSPARENT);
    }

    #[test]
    fn a_thicker_border_leaves_less_of_the_track() {
        let palette = |thick| Style { thick, ..legacy() }.palette();
        let white = |all: Vec<Color32>| all.iter().filter(|c| **c == WHITE).count();
        let usual = white(palette(1.));
        assert!(white(palette(2.)) > usual * 3 / 2 && white(palette(0.)) < usual / 4);
    }

    #[test]
    fn opacity_reuses_texture_and_snaking_only_updates_the_tip() {
        let ctx = egui::Context::default();
        let mut cache = Cache::default();
        let path = [pos2(20., 20.), pos2(180., 20.), pos2(200., 20.)];
        let source = Arc::from(path.map(|p| [p.x, p.y]));
        let field = Rect::from_min_size(Pos2::ZERO, egui::vec2(512., 384.));
        let mut frame = |cut, opacity| {
            ctx.run(Default::default(), |ctx| {
                let painter = Painter::new(ctx.layer_painter(egui::LayerId::background()));
                cache
                    .project(field, 0., &source)
                    .draw(&painter, legacy(), cut, opacity);
                cache.finish_frame();
            })
            .textures_delta
        };
        let first = frame(Cut::Full, 0.2);
        let mut images = first
            .set
            .iter()
            .filter(|(_, delta)| matches!(delta.image, egui::ImageData::Color(_)));
        let (_, initial) = images.next().unwrap();
        assert!(images.next().is_none());
        assert!(initial.pos.is_none());
        let egui::ImageData::Color(image) = &initial.image else {
            unreachable!()
        };
        assert_eq!(image[(0, 0)], Color32::TRANSPARENT);
        assert!(image.pixels.iter().any(|pixel| pixel.a() > 0));
        assert!(frame(Cut::Full, 0.8).set.is_empty());
        let update = frame(Cut::Through(1, path[1]), 1.);
        assert_eq!(update.set.len(), 1);
        assert!(update.set[0].1.pos.unwrap()[0] > 140);
        assert!(update.set[0].1.image.size()[0] < 50);
        let update = frame(Cut::From(1, path[1]), 1.);
        // The outermost pixel is transparent padding outside the antialias fringe.
        assert_eq!(update.set[0].1.pos.unwrap()[0], 1);
    }
}
