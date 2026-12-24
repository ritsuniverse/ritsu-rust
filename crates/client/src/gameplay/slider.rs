//! A slider is one translucent surface, even where it doubles back. Rasterise
//! the union of round-ended segments, shading only the closest centreline.
use super::{Skin, WHITE, alpha, shade};
use egui::{Color32, ColorImage, Pos2, Rect, TextureHandle, TextureOptions};
use ritsu_framework::render::Painter;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Style {
    legacy: bool,
    radius: f32,
    border: Color32,
    body: Color32,
}

impl Style {
    pub(super) fn new(skin: &Skin, radius: f32, combo: Color32) -> Self {
        if skin.active {
            Self {
                legacy: true,
                radius,
                border: skin.slider_border.unwrap_or(WHITE),
                body: skin.slider_track.unwrap_or(combo),
            }
        } else {
            Self {
                legacy: false,
                radius,
                border: combo,
                body: shade(combo, 0.20),
            }
        }
    }

    pub(super) fn outline(radius: f32, border: Color32) -> Self {
        Self {
            legacy: false,
            radius,
            border,
            body: Color32::TRANSPARENT,
        }
    }

    // LegacySliderBody.ColourAt and ArgonSliderBody (ppy, MIT). Fade-in
    // is applied separately to the entire texture at draw time.
    fn palette(self) -> Vec<Color32> {
        let (body, edge, outer, inner) = if self.legacy {
            let lighten = |v: u8| (v as f32 * 1.125 + 63.75).round() as u8;
            let c = self.body;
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
            let c = alpha(self.body, 0.98);
            (0.690, 0.862, c, c)
        };
        let aa = (0.55 / self.radius).min((edge - body) * 0.45);
        let stops = [
            (0., inner),
            (body - aa, outer),
            (body + aa, self.border),
            (edge - aa, self.border),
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
        (0..=1024)
            .map(|i| {
                let t = i as f32 / 1024.;
                let j = stops.partition_point(|(d, _)| *d < t).max(1);
                let (a, c) = stops[j - 1];
                let (b, next) = stops[j];
                c.lerp_to_gamma(next, (t - a) / (b - a))
            })
            .collect()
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
}

struct Track {
    bounds: Rect,
    style: Style,
    size: [usize; 2],
    scale: f32,
    texture: TextureHandle,
    palette: Vec<Color32>,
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
        p.track = p.draw_track(painter, style, changed, opacity, self.metrics);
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
    ) -> Option<Track> {
        let bounds = self.bounds;
        let points = &self.visible;
        if points.len() < 2 || style.radius <= 0. || !bounds.is_finite() {
            return None;
        }
        let bounds = bounds
            .expand(style.radius + 2.)
            .intersect(painter.clip_rect());
        if !bounds.is_positive() {
            return None;
        }
        // Keep the entire path in a fixed texture while snaking. Clip before
        // allocating so extreme control points cannot grow the backing store.
        let ctx = painter.ctx();
        let limit = ctx.input(|i| i.max_texture_side).min(1536) as f32;
        let scale = ctx.pixels_per_point().min(limit / bounds.size().max_elem());
        let size = [
            (bounds.width() * scale).ceil() as usize,
            (bounds.height() * scale).ceil() as usize,
        ];
        let bounds = Rect::from_min_size(
            bounds.min,
            egui::vec2(size[0] as f32, size[1] as f32) / scale,
        );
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
                let texture = ctx.load_texture(
                    "slider",
                    ColorImage::new(size, Color32::TRANSPARENT),
                    TextureOptions::LINEAR,
                );
                (
                    Track {
                        bounds,
                        style,
                        texture,
                        size,
                        scale,
                        palette: style.palette(),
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
            let dirty = Rect::from_min_max(to_pixel(changed.min), to_pixel(changed.max))
                .expand(style.radius + 1.);
            let x = (dirty.left() as usize).min(size[0]);
            let y = (dirty.top() as usize).min(size[1]);
            let w = (dirty.right().ceil() as usize).min(size[0]) - x;
            let h = (dirty.bottom().ceil() as usize).min(size[1]) - y;
            if w > 0 && h > 0 {
                metrics.partial_updates += 1;
                metrics.rasterized_pixels += w * h;
                let offset = egui::vec2(x as f32, y as f32);
                let image = raster(
                    [w, h],
                    points.iter().map(|&p| to_pixel(p) - offset),
                    style.radius,
                    &track.palette,
                );
                track
                    .texture
                    .set_partial([x, y], image, TextureOptions::LINEAR);
            }
        }
        painter.image(
            track.texture.id(),
            bounds,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
            alpha(WHITE, opacity),
        );
        Some(track)
    }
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

fn raster(
    size: [usize; 2],
    mut points: impl Iterator<Item = Pos2>,
    radius: f32,
    palette: &[Color32],
) -> ColorImage {
    let [width, height] = size;
    let mut distance = vec![f32::INFINITY; width * height];
    let mut a = points.next().unwrap();
    // The ruleset samples even straight tracks every three playfield units.
    // Collapse aligned samples during shading only. Keep the original samples
    // for the snake's dirty bounds, including the last point before a reversal.
    let mut points = points.peekable();
    while let Some(mut b) = points.next() {
        let axis = b - a;
        let tolerance = 0.001 * axis.length();
        while let Some(&next) = points.peek() {
            if axis.dot(next - b) <= 0. || axis.rot90().dot(next - a).abs() > tolerance {
                break;
            }
            b = points.next().unwrap();
        }
        let rect = Rect::from_two_pos(a, b).expand(radius);
        let x0 = (rect.left() as usize).min(width);
        let x1 = (rect.right().ceil() as usize).min(width);
        let d = b - a;
        let inv = 1. / d.length_sq().max(f32::EPSILON);
        if x1 > x0 {
            for y in rect.top() as usize..(rect.bottom().ceil() as usize).min(height) {
                let dy = y as f32 + 0.5 - a.y;
                for (i, pixel) in distance[y * width + x0..y * width + x1]
                    .iter_mut()
                    .enumerate()
                {
                    let dx = (x0 + i) as f32 + 0.5 - a.x;
                    let t = ((dx * d.x + dy * d.y) * inv).clamp(0., 1.);
                    let x = dx - t * d.x;
                    let y = dy - t * d.y;
                    *pixel = pixel.min(x * x + y * y);
                }
            }
        }
        a = b;
    }
    let factor = (palette.len() - 1) as f32 / radius;
    let pixels = distance
        .into_iter()
        .map(|d| palette[((d.sqrt() * factor) as usize).min(palette.len() - 1)])
        .collect();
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
        let _ = frame(Cut::Full, 0.2);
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
