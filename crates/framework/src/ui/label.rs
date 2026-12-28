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

/// How the player wants to read, on every screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Reading {
    /// Small texts are larger, titles stay as they are.
    pub larger: bool,
    /// Grey texts are nearly white.
    pub clearer: bool,
    /// The unit of `Grid`: what is small depends on the window.
    pub unit: f32,
}

thread_local! {
    static READING: std::cell::Cell<Reading> = const {
        std::cell::Cell::new(Reading { larger: false, clearer: false, unit: 0. })
    };
}

/// Which font draws the characters that Chinese and Japanese share. To call
/// before drawing, with the language of the player.
pub fn prefer_chinese(ctx: &Context, chinese: bool) {
    Engine::with(ctx, |engine| engine.prefer_chinese(chinese));
}

/// Call it every frame, before drawing.
pub fn set_reading(reading: Reading) {
    READING.set(reading);
}

impl Reading {
    const GROWTH: f32 = 1.15;
    fn height(self, size: f32) -> f32 {
        // Up to this size a text is small. Over the next one it is not.
        let (small, usual) = (1.7 * self.unit, 2.6 * self.unit);
        if !self.larger || size >= usual {
            size
        } else if size <= small {
            size * Self::GROWTH
        } else {
            // In between, a larger text stays the larger one.
            let part = (size - small) / (usual - small);
            egui::lerp(small * Self::GROWTH..=usual, part)
        }
    }
}

/// Greys go towards white, colours a little. Dark letters stay dark: they are
/// on a bright button.
fn readable(color: Color32) -> Color32 {
    if !READING.with(|r| r.get().clearer) {
        return color;
    }
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    if high < 110 {
        return color;
    }
    let grey = 1. - f32::from(high - low) / f32::from(high);
    let lift = |v: u8| egui::lerp(f32::from(v)..=255., 0.7 * grey * grey).round() as u8;
    Color32::from_rgba_unmultiplied(lift(r), lift(g), lift(b), a)
}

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
    /// As it is written, once the player asked for larger small texts.
    fn height(&self) -> f32 {
        READING.with(|r| r.get().height(self.size))
    }
    /// From the line of writing to the bottom of the box.
    pub fn descent(&self) -> f32 {
        DESCENT * self.height()
    }
    pub fn line_height(&self) -> f32 {
        (ASCENT + DESCENT) * self.height()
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
        Style::new(self.height() * dpi, self.weight, self.tabular)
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
        let mut style = self.style(dpi);
        Engine::with(painter.ctx(), |engine| {
            let limit = region.rect.width() * dpi;
            let mut natural = engine.line(text, style, None);
            let mut height = self.height();
            if height > self.size && natural.width > limit.ceil() {
                // A larger text goes back to its usual size before it is cut.
                for next in [height * limit / natural.width, 0.] {
                    height = next.max(self.size);
                    style = Style::new(height * dpi, self.weight, self.tabular);
                    natural = engine.line(text, style, None);
                    if natural.width <= limit.ceil() {
                        break;
                    }
                }
            }
            let cut = natural.width > limit.ceil();
            let line = if cut {
                engine.line(text, style, Some(limit as u32))
            } else {
                natural
            };
            let size = vec2(line.width / dpi, (ASCENT + DESCENT) * height);
            let bounds = align.align_size_within_rect(size, region.rect);
            let baseline = bounds.top() + ASCENT * height;
            let origin = pos2(bounds.left(), baseline) * dpi;
            if let Some((offset, color)) = self.shadow {
                draw(engine, painter, &line, origin + offset * dpi, color);
            }
            draw(engine, painter, &line, origin, readable(self.color));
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
