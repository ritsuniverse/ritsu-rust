use crate::PreparedBackground;
use crate::background::{BLUR_LEVELS, blur_index};
use ritsu_framework::scene::{
    Anchor, Color, Container, Drawable, Layout, Rect, RenderStats, Renderer, Sprite, SpriteText,
    TextureCache, TextureId,
};
use ritsu_framework::scene_egui::EguiRenderer;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

const COVER: TextureId = TextureId(1);

fn cover_level(index: usize) -> TextureId {
    TextureId(COVER.0 + index as u64)
}

/// One decoder in flight and one current set of cover textures. Changes replace the desired
/// path immediately; completed work for a different path is discarded.
#[derive(Default)]
struct CoverLoader {
    desired: Option<PathBuf>,
    attempted: bool,
    revision: u64,
    image: PreparedBackground,
    worker: Option<JoinHandle<PreparedBackground>>,
    stale: bool,
}

impl CoverLoader {
    fn update(
        &mut self,
        ctx: &egui::Context,
        path: Option<&Path>,
        revision: u64,
        textures: &mut TextureCache<egui::TextureHandle>,
    ) {
        if path != self.desired.as_deref() || revision != self.revision {
            self.revision = revision;
            self.image = PreparedBackground::default();
            self.stale = true;
            self.desired = path.map(Path::to_owned);
            self.attempted = false;
            for index in 0..=BLUR_LEVELS + 1 {
                textures.remove(cover_level(index));
            }
        }

        if self
            .worker
            .as_ref()
            .is_some_and(|worker| worker.is_finished())
        {
            let worker = self.worker.take().expect("finished worker");
            let result = worker.join().unwrap_or_default();
            if !self.stale {
                self.image = result;
                self.attempted = true;
                for (index, image) in self.image.levels.iter().enumerate() {
                    textures.get_or_insert_with(cover_level(index), || {
                        crate::load_texture(
                            ctx,
                            "song-select-cover",
                            image.clone(),
                            egui::TextureOptions::LINEAR,
                        )
                    });
                }
            }
        }

        if !self.attempted
            && self.worker.is_none()
            && let Some(path) = self.desired.clone()
        {
            self.stale = false;
            let ctx = ctx.clone();
            self.worker = std::thread::Builder::new()
                .name("cover-decode".into())
                .spawn(move || {
                    let result = PreparedBackground::load(Some(&path));
                    ctx.request_repaint();
                    result
                })
                .ok();
            self.attempted = true;
        }

        // A worker can request a repaint just before leaving its thread; ensure
        // the next completed result is observed even if the app is otherwise idle.
        if self.worker.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }
}

/// Retained visual heading for Song Select. Interactive controls remain native
/// widgets until the scene graph has input, focus and accessibility support.
pub struct LibraryHeading {
    visual: Container,
    textures: TextureCache<egui::TextureHandle>,
    stats: RenderStats,
    cover: CoverLoader,
    backdrop: crate::presentation::lazer::Backdrop,
}

impl Default for LibraryHeading {
    fn default() -> Self {
        let mut visual = Container::default();
        visual.add(Sprite {
            layout: Layout {
                anchor: Anchor::CENTER_LEFT,
                origin: Anchor::CENTER_LEFT,
                ..Layout::fixed(3.0, 30.0)
            },
            color: Color(255, 102, 171, 255),
            texture: None,
        });
        visual.add(SpriteText {
            layout: Layout {
                offset: [13.0, 0.0],
                ..Layout::fixed(83.0, 38.0)
            },
            value: "ritsu.".into(),
            font_size: 30.0,
            color: Color(255, 102, 171, 255),
            align: Anchor::CENTER_LEFT,
        });
        visual.add(SpriteText {
            layout: Layout {
                offset: [103.0, 0.0],
                ..Layout::fixed(115.0, 38.0)
            },
            value: "Song select".into(),
            font_size: 20.0,
            color: Color(246, 243, 249, 255),
            align: Anchor::CENTER_LEFT,
        });
        Self {
            visual,
            textures: TextureCache::default(),
            stats: RenderStats::default(),
            cover: CoverLoader::default(),
            backdrop: Default::default(),
        }
    }
}

impl LibraryHeading {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        let size = egui::vec2(218.0, 38.0);
        let (bounds, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        let painter = ui.painter().with_clip_rect(bounds);
        let mut renderer = EguiRenderer::new(&painter, &self.textures);
        self.visual.render(
            &mut renderer,
            Rect::new(bounds.min.x, bounds.min.y, bounds.width(), bounds.height()),
            ui.input(|input| input.time),
            1.0,
        );
        self.stats = renderer.stats();
    }

    pub fn cover_texture(&self, bg: &PreparedBackground) -> Option<Vec<egui::TextureHandle>> {
        if !self.cover.image.same_image(bg) {
            return None;
        }
        (0..=BLUR_LEVELS)
            .map(|index| self.textures.get(cover_level(index)).cloned())
            .collect()
    }

    pub fn draw_loading_cover(
        &self,
        painter: &egui::Painter,
        bounds: egui::Rect,
        blur: f32,
        radius: u8,
    ) {
        let Some(texture) = self.textures.get(cover_level(if radius > 0 {
            BLUR_LEVELS + 1
        } else {
            blur_index(blur)
        })) else {
            return;
        };
        if !bounds.is_positive() {
            return;
        }
        let size = texture.size_vec2();
        let scale = (bounds.width() / size.x).max(bounds.height() / size.y);
        let uv = egui::Rect::from_center_size(egui::pos2(0.5, 0.5), bounds.size() / (size * scale));
        painter.add(
            egui::epaint::RectShape::filled(bounds, radius, egui::Color32::WHITE)
                .with_texture(texture.id(), uv),
        );
    }

    pub fn update_cover(&mut self, ctx: &egui::Context, path: Option<&Path>, revision: u64) {
        self.cover.update(ctx, path, revision, &mut self.textures);
    }

    /// Current cover at a blur level, absent while it is decoded.
    pub(crate) fn cover(&self, blur: f32) -> Option<(egui::Id, egui::TextureHandle)> {
        let texture = self
            .textures
            .get(cover_level(blur_index(blur.clamp(0., 1.))))?;
        let source = egui::Id::new((&self.cover.desired, self.cover.revision));
        Some((source, texture.clone()))
    }

    pub(crate) fn draw_selection_cover(
        &mut self,
        ui: &mut egui::Ui,
        bounds: egui::Rect,
        blur: f32,
        animate: bool,
        veil: bool,
    ) {
        if !animate {
            self.backdrop.clear();
            self.draw_cover(ui, bounds, blur);
            return;
        }
        let latest = self.cover(blur);
        if latest.is_none() && self.cover.attempted && self.cover.worker.is_none() {
            self.backdrop.clear();
        }
        let painter = ui.painter().with_clip_rect(bounds);
        self.backdrop.draw(&painter, bounds, latest, veil);
    }

    pub fn draw_cover(&mut self, ui: &mut egui::Ui, bounds: egui::Rect, blur: f32) {
        let level = cover_level(blur_index(blur.clamp(0., 1.)));
        let Some(texture) = self.textures.get(level) else {
            return;
        };
        let size = texture.size_vec2();
        let scale = (bounds.width() / size.x).max(bounds.height() / size.y);
        let painter = ui.painter().with_clip_rect(bounds);
        let mut renderer = EguiRenderer::new(&painter, &self.textures);
        let mut container = Container::default();
        container.add(Sprite {
            layout: Layout {
                anchor: Anchor::CENTER,
                origin: Anchor::CENTER,
                ..Layout::fixed(scale * size.x, scale * size.y)
            },
            color: Color::WHITE,
            texture: Some(level),
        });
        container.add(Sprite {
            layout: Layout::FILL,
            color: Color(14, 12, 20, 76),
            texture: None,
        });
        container.render(
            &mut renderer,
            Rect::new(bounds.min.x, bounds.min.y, bounds.width(), bounds.height()),
            ui.input(|input| input.time),
            1.0,
        );
        let stats = renderer.stats();
        self.stats.draw_calls += stats.draw_calls;
        self.stats.sprites += stats.sprites;
        self.stats.missing_textures += stats.missing_textures;
    }

    pub fn reset_stats(&mut self) {
        self.stats = RenderStats::default();
    }

    pub fn stats(&self) -> RenderStats {
        self.stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loader_evicts_current_cover_and_discards_late_result() {
        let ctx = egui::Context::default();
        let image = || egui::ColorImage::new([2, 2], egui::Color32::WHITE);
        let mut textures = TextureCache::default();
        textures.get_or_insert_with(COVER, || {
            ctx.load_texture("old cover", image(), egui::TextureOptions::LINEAR)
        });
        let old_path = PathBuf::from("old-cover");
        let worker = std::thread::spawn(PreparedBackground::default);
        let mut loader = CoverLoader {
            desired: Some(old_path.clone()),
            attempted: true,
            worker: Some(worker),
            ..Default::default()
        };
        loader.update(&ctx, None, 0, &mut textures);
        assert!(textures.is_empty());

        // A busy computer may take a while to run the worker.
        let start = std::time::Instant::now();
        while start.elapsed() < std::time::Duration::from_secs(10) {
            loader.update(&ctx, None, 0, &mut textures);
            if loader.worker.is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(loader.worker.is_none());
        assert!(textures.is_empty());
    }
}
