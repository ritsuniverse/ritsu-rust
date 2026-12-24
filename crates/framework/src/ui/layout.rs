//! Regions and tracks. No painter, no widget state.
use egui::{Align2, Pos2, Rect, Vec2, vec2};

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

/// The 4.0 screens are designed on a 192 by 108 grid. One unit is ten pixels
/// at 1080p, and the grid keeps its proportions on any window.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    pub origin: Pos2,
    pub unit: f32,
}

impl Grid {
    pub fn new(screen: Rect) -> Self {
        Self {
            origin: screen.min,
            unit: (screen.width() / 192.).min(screen.height() / 108.),
        }
    }

    pub fn at(self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.unit
    }

    pub fn rect(self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.at(x, y), vec2(w, h) * self.unit)
    }
}
