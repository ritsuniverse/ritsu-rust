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

pub mod controls;
pub mod cue;
pub mod drawing;
pub mod kit;
mod label;
mod layout;
pub mod motion;
pub mod paint;
mod panel;
mod press;
pub mod spot;
mod text;

pub use label::{Label, Painted, Reading, painted, prefer_chinese, set_reading, turned};
pub use layout::{Grid, Region, Track, space};
pub use panel::{Gradient, Panel, Picture, SLANT};
pub use press::{Press, escape, keyboard, press, press_with};
pub use text::Text;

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
    pub const LILAC: Color32 = Color32::from_rgb(205, 176, 251);
    pub const GOLD: Color32 = Color32::from_rgb(255, 217, 102);
    /// A control under the pointer.
    pub const HOVER: Color32 = Color32::from_rgb(74, 70, 102);
    /// Text and icons on pink.
    pub const INK: Color32 = Color32::from_rgb(43, 6, 22);
    /// Behind typed text.
    pub const FIELD: Color32 = Color32::from_rgb(15, 14, 22);
}

#[cfg(test)]
mod tests {
    use super::*;
    use Track::{Fr, Px};
    use egui::{Align2, Rect, Shape, Vec2, vec2};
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
