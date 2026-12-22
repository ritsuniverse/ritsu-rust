use ritsu_framework::scene::{
    Anchor, Color, Container, Drawable, Layout, Rect, RenderStats, Renderer, Sprite, SpriteText,
    TextureCache, TextureId,
};
use ritsu_framework::scene_egui::EguiRenderer;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

const COVER: TextureId = TextureId(1);

/// One decoder in flight and one current GPU texture. Changes replace the desired
/// path immediately; completed work for a different path is discarded.
#[derive(Default)]
struct CoverLoader {
    desired: Option<PathBuf>,
    attempted: bool,
    worker: Option<(PathBuf, JoinHandle<Option<egui::ColorImage>>)>,
}

impl CoverLoader {
    fn update(
        &mut self,
        ctx: &egui::Context,
        path: Option<&Path>,
        textures: &mut TextureCache<egui::TextureHandle>,
    ) {
        if path != self.desired.as_deref() {
            self.desired = path.map(Path::to_owned);
            self.attempted = false;
            textures.remove(COVER);
        }

        if self
            .worker
            .as_ref()
            .is_some_and(|(_, worker)| worker.is_finished())
        {
            let (completed, worker) = self.worker.take().expect("finished worker");
            let result = worker.join().ok().flatten();
            if self.desired.as_ref() == Some(&completed) {
                self.attempted = true;
                if let Some(image) = result {
                    textures.get_or_insert_with(COVER, || {
                        crate::load_texture(
                            ctx,
                            "song-select-cover",
                            image,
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
            let input = path.clone();
            let ctx = ctx.clone();
            self.worker = std::thread::Builder::new()
                .name("cover-decode".into())
                .spawn(move || {
                    let result = crate::background::decode(&input);
                    ctx.request_repaint();
                    result
                })
                .ok()
                .map(|worker| (path, worker));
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

    pub fn update_cover(&mut self, ctx: &egui::Context, path: Option<&Path>) {
        self.cover.update(ctx, path, &mut self.textures);
    }

    pub fn draw_cover(&mut self, ui: &mut egui::Ui, bounds: egui::Rect) {
        let Some(texture) = self.textures.get(COVER) else {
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
            texture: Some(COVER),
        });
        container.add(Sprite {
            layout: Layout::FILL,
            color: Color(14, 12, 20, 198),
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

    pub fn text_rows(
        &mut self,
        ui: &mut egui::Ui,
        bounds: egui::Rect,
        rows: &[(String, f32, egui::Color32)],
    ) {
        let painter = ui.painter().with_clip_rect(bounds);
        let mut renderer = EguiRenderer::new(&painter, &self.textures);
        let mut container = Container::default();
        let mut top = 0.0;
        for (value, size, color) in rows {
            let height = *size + 8.0;
            container.add(SpriteText {
                layout: Layout {
                    offset: [0.0, top],
                    relative_size: [1.0, 0.0],
                    ..Layout::fixed(0.0, height)
                },
                value: value.clone(),
                font_size: *size,
                color: Color(color.r(), color.g(), color.b(), color.a()),
                align: Anchor::CENTER_LEFT,
            });
            top += height;
        }
        container.render(
            &mut renderer,
            Rect::new(bounds.min.x, bounds.min.y, bounds.width(), bounds.height()),
            ui.input(|input| input.time),
            1.0,
        );
        let stats = renderer.stats();
        self.stats.draw_calls += stats.draw_calls;
        self.stats.texts += stats.texts;
        self.stats.sprites += stats.sprites;
        self.stats.missing_textures += stats.missing_textures;
        self.stats.animating |= stats.animating;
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
        let worker = std::thread::spawn(move || Some(image()));
        let mut loader = CoverLoader {
            desired: Some(old_path.clone()),
            attempted: true,
            worker: Some((old_path, worker)),
        };
        loader.update(&ctx, None, &mut textures);
        assert!(textures.is_empty());

        for _ in 0..100 {
            loader.update(&ctx, None, &mut textures);
            if loader.worker.is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(loader.worker.is_none());
        assert!(textures.is_empty());
    }
}
