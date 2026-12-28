//! Single-line labels.
use super::{Region, colors};
use egui::{Align2, Color32, FontId, Painter, Vec2};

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
