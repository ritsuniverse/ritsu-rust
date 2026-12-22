//! Immediate layout in logical points. Regions can be split and nested without
//! allocating a widget tree. Layout is independent of the painter, so the same
//! rectangles can position skin sprites, text and interactive controls.
//!
//! ```
//! use egui::{Align2, Rect, Pos2, vec2};
//! use ritsu_framework::ui::{Region, Track::{Fr, Px}, space};
//! let bounds = Rect::from_min_size(Pos2::ZERO, vec2(800., 600.));
//! let [side, main] = Region::new(bounds).pad(space(4)).row(space(2), [Px(200.), Fr(1.)]);
//! let badge = main.anchor(Align2::RIGHT_TOP, vec2(96., 24.));
//! assert_eq!(badge.rect.right(), 784.);
//! ```

use egui::{Align2, Color32, FontId, Painter, Rect, Shape, Stroke, Vec2, vec2};

/// Ritsu queue and collection palette, shared with the menu theme.
pub mod colors {
    use egui::Color32;
    pub const BACKGROUND: Color32 = Color32::from_rgb(25, 24, 34);
    pub const SURFACE: Color32 = Color32::from_rgb(35, 33, 47);
    pub const RAISED: Color32 = Color32::from_rgb(42, 40, 56);
    pub const CONTROL: Color32 = Color32::from_rgb(58, 55, 80);
    pub const SECONDARY: Color32 = Color32::from_rgb(157, 153, 179);
    pub const MUTED: Color32 = SECONDARY;
    pub const PINK: Color32 = Color32::from_rgb(255, 102, 171);
    pub const TEXT: Color32 = Color32::from_rgb(246, 243, 249);
    pub const LIME: Color32 = Color32::from_rgb(172, 234, 117);
    pub const RED: Color32 = Color32::from_rgb(246, 113, 127);
    pub const CYAN: Color32 = Color32::from_rgb(122, 233, 201);
    pub const BLUE: Color32 = Color32::from_rgb(118, 191, 255);
}

/// Quarter-rem spacing scale, based on a 16-point body size.
pub const fn space(steps: u8) -> f32 {
    steps as f32 * 4.0
}

#[derive(Clone, Copy, Debug)]
pub enum Track {
    /// Preferred size in logical points.
    Px(f32),
    /// Share of remaining space after gaps and fixed tracks.
    Fr(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[must_use]
pub struct Region {
    pub rect: Rect,
}

impl Region {
    pub fn new(rect: Rect) -> Self {
        Self { rect }
    }

    pub fn pad(self, amount: f32) -> Self {
        self.pad_xy(amount, amount)
    }

    pub fn pad_xy(self, x: f32, y: f32) -> Self {
        let inset = vec2(x, y).max(Vec2::ZERO).min(self.rect.size() * 0.5);
        Self::new(self.rect.shrink2(inset))
    }

    /// Keep a child within its parent even if the preferred size is too large.
    pub fn anchor(self, align: Align2, size: Vec2) -> Self {
        let size = size.max(Vec2::ZERO).min(self.rect.size());
        Self::new(align.align_size_within_rect(size, self.rect))
    }

    pub fn row<const N: usize>(self, gap: f32, tracks: [Track; N]) -> [Self; N] {
        self.split(0, gap, tracks)
    }

    pub fn column<const N: usize>(self, gap: f32, tracks: [Track; N]) -> [Self; N] {
        self.split(1, gap, tracks)
    }

    // On overflow, shrink gaps and fixed tracks together to preserve proportions.
    fn split<const N: usize>(self, axis: usize, gap: f32, tracks: [Track; N]) -> [Self; N] {
        let gap = gap.max(0.);
        let mut fixed = gap * N.saturating_sub(1) as f32;
        let mut weight = 0.;
        for track in &tracks {
            match *track {
                Track::Px(px) => fixed += px.max(0.),
                Track::Fr(fr) => weight += fr.max(0.),
            }
        }
        let available = self.rect.size()[axis].max(0.);
        let scale = if fixed > available {
            available / fixed
        } else {
            1.
        };
        let unit = if weight > 0. {
            (available - fixed).max(0.) / weight
        } else {
            0.
        };
        let mut cursor = self.rect.min[axis];
        tracks.map(|track| {
            let length = match track {
                Track::Px(px) => px.max(0.) * scale,
                Track::Fr(fr) => fr.max(0.) * unit,
            };
            let mut rect = self.rect;
            rect.min[axis] = cursor;
            rect.max[axis] = (cursor + length).min(self.rect.max[axis]);
            cursor = (rect.max[axis] + gap * scale).min(self.rect.max[axis]);
            Self::new(rect)
        })
    }
}

#[derive(Clone, Copy, Debug)]
enum Corners {
    Rounded(f32),
    Sheared(f32),
}

#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct Panel {
    fill: Color32,
    corners: Corners,
}

impl Panel {
    pub const fn new(fill: Color32) -> Self {
        Self {
            fill,
            corners: Corners::Rounded(0.),
        }
    }

    pub const fn rounded(mut self, radius: f32) -> Self {
        self.corners = Corners::Rounded(radius);
        self
    }

    /// Inset the top left and bottom right corners, leaving the content upright.
    pub const fn sheared(mut self, slant: f32) -> Self {
        self.corners = Corners::Sheared(slant);
        self
    }

    pub fn paint(self, painter: &Painter, region: Region) {
        let rect = region.rect;
        if !rect.is_positive() || !painter.is_visible() || !painter.clip_rect().intersects(rect) {
            return;
        }
        match self.corners {
            Corners::Rounded(radius) => {
                painter.rect_filled(rect, radius, self.fill);
            }
            Corners::Sheared(slant) => {
                let inset = vec2(slant.clamp(0., rect.width() * 0.5), 0.);
                painter.add(Shape::convex_polygon(
                    vec![
                        rect.left_top() + inset,
                        rect.right_top(),
                        rect.right_bottom() - inset,
                        rect.left_bottom(),
                    ],
                    self.fill,
                    Stroke::NONE,
                ));
            }
        }
    }

    pub fn progress(self, painter: &Painter, region: Region, fraction: f32, fill: Color32) {
        self.paint(painter, region);
        if fraction > 0. {
            let mut rect = region.rect;
            rect.set_width(rect.width() * fraction.min(1.));
            Self { fill, ..self }.paint(painter, Region::new(rect));
        }
    }
}

#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct Text {
    size: f32,
    color: Color32,
    mono: bool,
    shadow: bool,
}

impl Text {
    pub const CAPTION: Self = Self::new(12., colors::SECONDARY);
    pub const BODY: Self = Self::new(16., colors::TEXT);
    pub const TITLE: Self = Self::new(24., colors::TEXT);

    pub const fn new(size: f32, color: Color32) -> Self {
        Self {
            size,
            color,
            mono: false,
            shadow: false,
        }
    }

    pub const fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    pub const fn shadow(mut self) -> Self {
        self.shadow = true;
        self
    }

    pub const fn color(mut self, color: Color32) -> Self {
        self.color = color;
        self
    }

    /// Layout once for both layers. Restrict overlong labels to their own cell.
    pub fn paint(self, painter: &Painter, region: Region, align: Align2, text: impl Into<String>) {
        if !region.rect.intersect(painter.clip_rect()).is_positive() || self.size <= 0. {
            return;
        }
        let font = if self.mono {
            FontId::monospace(self.size)
        } else {
            FontId::proportional(self.size)
        };
        let galley = painter.layout_no_wrap(text.into(), font, Color32::PLACEHOLDER);
        let origin = align.align_size_within_rect(galley.size(), region.rect).min;
        let painter = painter.with_clip_rect(region.rect);
        if self.shadow {
            painter.galley(
                origin + Vec2::splat(1.),
                galley.clone(),
                Color32::from_black_alpha(170),
            );
        }
        painter.galley(origin, galley, self.color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Track::{Fr, Px};
    use egui::{Context, LayerId, pos2};

    fn frame() -> Region {
        Region::new(Rect::from_min_size(pos2(20., 40.), vec2(320., 180.)))
    }

    #[test]
    fn nested_tracks_respect_gaps_and_nonzero_parent_origin() {
        let [header, body] = frame().pad(space(2)).column(space(1), [Px(40.), Fr(1.)]);
        assert_eq!(header.rect.min, pos2(28., 48.));
        assert_eq!(body.rect.height(), 120.);
        let [left, middle, right] = body.row(8., [Px(48.), Fr(1.), Fr(2.)]);
        assert_eq!(left.rect.width(), 48.);
        assert_eq!(middle.rect.width(), 80.);
        assert_eq!(right.rect.width(), 160.);
        assert_eq!(right.rect.max, pos2(332., 212.));
    }

    #[test]
    fn narrow_frames_shrink_gaps_and_clamp_children() {
        let [left, flex, right] = frame().row(20., [Px(400.), Fr(1.), Px(200.)]);
        assert_eq!(left.rect.width(), 200.);
        assert_eq!(flex.rect.width(), 0.);
        assert_eq!(right.rect.width(), 100.);
        assert_eq!(right.rect.right(), frame().rect.right());
        let badge = right.anchor(Align2::RIGHT_BOTTOM, vec2(500., 24.));
        assert_eq!(badge.rect.max, right.rect.max);
        assert_eq!(badge.rect.width(), 100.);
        assert_eq!(badge.pad(80.).rect.size(), Vec2::ZERO);
    }

    #[test]
    fn labels_clip_to_parent_and_cell_even_with_shadow() {
        let cell = frame().anchor(Align2::LEFT_TOP, vec2(50., 24.));
        let clip = frame().pad(4.).rect;
        let output = Context::default().run(Default::default(), |ctx| {
            let painter = ctx
                .layer_painter(LayerId::background())
                .with_clip_rect(clip);
            Text::BODY
                .shadow()
                .paint(&painter, cell, Align2::RIGHT_CENTER, "long difficulty name");
        });
        assert_eq!(output.shapes.len(), 2);
        for shape in output.shapes {
            assert_eq!(shape.clip_rect, cell.rect.intersect(clip));
        }
    }

    #[test]
    fn bars_bound_progress_and_skip_empty_fills() {
        let output = Context::default().run(Default::default(), |ctx| {
            let painter = ctx.layer_painter(LayerId::background());
            for fraction in [-1., f32::NAN, 0.25, 1.5] {
                Panel::new(colors::CONTROL).progress(&painter, frame(), fraction, colors::LIME);
            }
        });
        let widths: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Rect(r) if r.fill == colors::LIME => Some(r.rect.width()),
                _ => None,
            })
            .collect();
        assert_eq!(widths, [80., 320.]);
    }
}
