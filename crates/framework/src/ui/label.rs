//! Single-line text in Ritsu's own fonts: any weight, Japanese titles, and an
//! ellipsis when a name is too long. Glyphs are drawn at whole physical pixels
//! from a shared atlas. egui only receives textured triangles.
mod atlas;
pub(super) mod engine;

use super::Region;
use egui::{Align2, Color32, Context, Painter, Pos2, Rect, Shape, Vec2, pos2, vec2};
use engine::{Engine, Style};

/// Nunito's own line box, in ems. Fallback fonts share it, so a Japanese title
/// sits on the same baseline as a Latin one.
const ASCENT: f32 = 1.011;
const DESCENT: f32 = 0.353;

#[derive(Clone, Copy, Debug)]
#[must_use]
pub struct Label {
    size: f32,
    color: Color32,
    weight: u16,
    tabular: bool,
    shadow: Option<(Vec2, Color32)>,
}

impl Label {
    /// SemiBold, Ritsu's normal text weight.
    pub const fn new(size: f32, color: Color32) -> Self {
        Self {
            size,
            color,
            weight: 600,
            tabular: false,
            shadow: None,
        }
    }

    /// The same text in another colour.
    pub const fn ink(mut self, color: Color32) -> Self {
        self.color = color;
        self
    }

    pub const fn bold(self) -> Self {
        self.weight(700)
    }

    /// From 200 to 900.
    pub const fn weight(mut self, weight: u16) -> Self {
        self.weight = weight;
        self
    }

    /// Digits of equal width, for values that change in place.
    pub const fn tabular(mut self) -> Self {
        self.tabular = true;
        self
    }

    /// Hard copy behind the text.
    pub const fn shadow(mut self, offset: Vec2, color: Color32) -> Self {
        self.shadow = Some((offset, color));
        self
    }

    /// The same writing at a part of its size.
    pub const fn sized(mut self, part: f32) -> Self {
        self.size *= part;
        self
    }
    /// From the line of writing to the bottom of the box.
    pub fn descent(&self) -> f32 {
        DESCENT * self.size
    }
    pub fn line_height(&self) -> f32 {
        (ASCENT + DESCENT) * self.size
    }

    /// Size on one line, without an ellipsis.
    pub fn measure(self, ctx: &Context, text: &str) -> Vec2 {
        let dpi = ctx.pixels_per_point();
        let style = self.style(dpi);
        let width = Engine::with(ctx, |e| e.line(text, style, None).width);
        vec2(width / dpi, self.line_height())
    }

    /// Left edge of each letter, then the end of the text.
    pub fn columns(self, ctx: &Context, text: &str) -> Vec<f32> {
        let dpi = ctx.pixels_per_point();
        let style = self.style(dpi);
        let line = Engine::with(ctx, |e| e.line(text, style, None));
        let starts: Vec<_> = text.char_indices().map(|(at, _)| at).collect();
        let mut columns = vec![f32::NAN; starts.len()];
        for glyph in &line.glyphs {
            let letters = starts.partition_point(|&at| at < glyph.start)
                ..starts.partition_point(|&at| at < glyph.end);
            // Letters drawn as one share its width.
            let each = glyph.w / letters.len().max(1) as f32;
            for (n, column) in columns[letters].iter_mut().enumerate() {
                *column = column.min(glyph.x + n as f32 * each);
            }
        }
        columns.push(line.width);
        for at in (0..starts.len()).rev() {
            if columns[at].is_nan() {
                columns[at] = columns[at + 1];
            }
        }
        columns.iter().map(|x| x / dpi).collect()
    }

    /// Several lines no wider than `width`. A word that is too long is cut.
    pub fn lines(self, ctx: &Context, text: &str, width: f32) -> Vec<String> {
        let fits = |line: &str| self.measure(ctx, line).x <= width;
        let mut lines = vec![];
        for mut line in super::kit::wrap(text, fits) {
            while !fits(&line) {
                let ends = line.char_indices().map(|(i, _)| i).skip(1);
                // At least one letter, even in no room at all.
                let first = line.chars().next().map_or(0, char::len_utf8);
                let end = ends.take_while(|&i| fits(&line[..i])).last();
                let rest = line.split_off(end.unwrap_or(first));
                lines.push(std::mem::replace(&mut line, rest));
                if line.is_empty() {
                    break;
                }
            }
            lines.push(line);
        }
        lines.retain(|line| !line.is_empty());
        lines
    }

    fn style(&self, dpi: f32) -> Style {
        Style::new(self.size * dpi, self.weight, self.tabular)
    }

    /// Returns the painted box. Text wider than the region ends with an ellipsis.
    pub fn paint(self, painter: &Painter, region: Region, align: Align2, text: &str) -> Rect {
        let none = Rect::from_min_size(region.rect.min, Vec2::ZERO);
        if text.is_empty() || self.size <= 0. || region.rect.width() <= 0. {
            return none;
        }
        if !painter.is_visible() || !painter.clip_rect().intersects(region.rect) {
            return none;
        }
        let dpi = painter.pixels_per_point();
        let style = self.style(dpi);
        Engine::with(painter.ctx(), |engine| {
            let limit = region.rect.width() * dpi;
            let natural = engine.line(text, style, None);
            let cut = natural.width > limit.ceil();
            let line = if cut {
                engine.line(text, style, Some(limit as u32))
            } else {
                natural
            };
            let size = vec2(line.width / dpi, self.line_height());
            let bounds = align.align_size_within_rect(size, region.rect);
            let baseline = bounds.top() + ASCENT * self.size;
            let origin = pos2(bounds.left(), baseline) * dpi;
            if let Some((offset, color)) = self.shadow {
                draw(engine, painter, &line, origin + offset * dpi, color);
            }
            draw(engine, painter, &line, origin, self.color);
            if let Some(heard) = &mut engine.heard {
                heard.push(Painted {
                    text: text.into(),
                    rect: bounds,
                    clip: painter.clip_rect(),
                    cut,
                });
            }
            bounds
        })
    }

    /// Without a width limit, around a point.
    pub fn at(self, painter: &Painter, point: Pos2, align: Align2, text: &str) -> Rect {
        let size = self.measure(painter.ctx(), text) + vec2(1., 0.);
        self.paint(
            painter,
            Region::new(align.anchor_size(point, size)),
            align,
            text,
        )
    }
}

/// A text as it was painted.
#[derive(Clone, Debug)]
pub struct Painted {
    pub text: String,
    pub rect: Rect,
    pub clip: Rect,
    /// Too long for its place: it ends with an ellipsis.
    pub cut: bool,
}

/// Turns everything drawn there around a point, by an angle in radians.
pub fn turned(p: &Painter, around: Pos2, angle: f32, draw: impl FnOnce(&Painter)) {
    let first = p.add(Shape::Noop).0;
    draw(p);
    let last = p.add(Shape::Noop).0;
    let turn = egui::emath::Rot2::from_angle(angle);
    p.ctx().graphics_mut(|graphics| {
        let list = graphics.entry(p.layer_id());
        for i in first..last {
            list.mutate_shape(egui::layers::ShapeIdx(i), |shape| {
                if let Shape::Mesh(mesh) = &mut shape.shape {
                    std::sync::Arc::make_mut(mesh).rotate(turn, around);
                }
            });
        }
    });
}

/// For the tests of a screen: letters are only triangles once painted. The first
/// call starts the record, the next ones return what was painted in between.
pub fn painted(ctx: &Context) -> Vec<Painted> {
    Engine::with(ctx, |engine| engine.heard.replace(vec![])).unwrap_or_default()
}

fn draw(engine: &mut Engine, painter: &Painter, line: &engine::Line, origin: Pos2, color: Color32) {
    for mesh in engine.meshes(painter.ctx(), line, origin, color) {
        painter.add(Shape::mesh(mesh));
    }
}

#[cfg(test)]
mod tests;
