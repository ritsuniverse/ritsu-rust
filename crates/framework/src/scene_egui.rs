use crate::scene::{Color, Rect, RenderStats, Renderer, Sprite, SpriteText, TextureCache};
use egui::{Color32, Painter, TextureHandle, pos2};

/// Temporary bridge for composing scene nodes inside the existing egui UI.
pub struct EguiRenderer<'a> {
    painter: &'a Painter,
    textures: &'a TextureCache<TextureHandle>,
    stats: RenderStats,
}

impl<'a> EguiRenderer<'a> {
    pub fn new(painter: &'a Painter, textures: &'a TextureCache<TextureHandle>) -> Self {
        Self {
            painter,
            textures,
            stats: RenderStats::default(),
        }
    }
}

fn color(value: Color, opacity: f32) -> Color32 {
    let Color(r, g, b, a) = value.with_opacity(opacity);
    Color32::from_rgba_unmultiplied(r, g, b, a)
}

fn rect(value: Rect) -> egui::Rect {
    egui::Rect::from_min_size(
        pos2(value.x, value.y),
        egui::vec2(value.width, value.height),
    )
}

impl Renderer for EguiRenderer<'_> {
    fn sprite(&mut self, bounds: Rect, sprite: &Sprite, opacity: f32) {
        let bounds = rect(bounds);
        let tint = color(sprite.color, opacity);
        if let Some(id) = sprite.texture {
            let Some(handle) = self.textures.get(id) else {
                self.stats.missing_textures += 1;
                return;
            };
            self.painter.image(
                handle.id(),
                bounds,
                egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                tint,
            );
        } else {
            self.painter.rect_filled(bounds, 0.0, tint);
        }
        self.stats.sprites += 1;
        self.stats.draw_calls += 1;
    }

    fn text(&mut self, bounds: Rect, text: &SpriteText, opacity: f32) {
        // Use the galley size so all normalised origins (including custom anchors) work.
        let tint = color(text.color, opacity);
        let mut job = egui::text::LayoutJob::simple_singleline(
            text.value.clone(),
            egui::FontId::proportional(text.font_size),
            tint,
        );
        job.wrap.max_width = bounds.width;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        let galley = self.painter.layout_job(job);
        let (x, y) = text.align.point(bounds);
        let size = galley.size();
        self.painter.galley(
            pos2(x - size.x * text.align.0, y - size.y * text.align.1),
            galley,
            tint,
        );
        self.stats.texts += 1;
        self.stats.draw_calls += 1;
    }

    fn animation_active(&mut self) {
        self.stats.animating = true;
        self.painter.ctx().request_repaint();
    }

    fn stats(&self) -> RenderStats {
        self.stats
    }
}
