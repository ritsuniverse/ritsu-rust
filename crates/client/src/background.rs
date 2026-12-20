use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Background {
    path: Option<PathBuf>,
    pending: Option<ColorImage>,
    texture: Option<TextureHandle>,
}
impl Background {
    pub fn load(&mut self, path: Option<&Path>) {
        if self.path.as_deref() == path {
            return;
        }
        self.path = path.map(Path::to_owned);
        self.texture = None;
        self.pending = path.and_then(decode);
    }
    pub fn texture(&mut self, ctx: &Context) -> Option<&TextureHandle> {
        if let Some(img) = self.pending.take() {
            self.texture = Some(ctx.load_texture("map-bg", img, TextureOptions::LINEAR))
        }
        self.texture.as_ref()
    }
}

fn decode(path: &Path) -> Option<ColorImage> {
    if path.metadata().ok()?.len() > 32 * 1024 * 1024 {
        return None;
    }
    let mut reader = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let mut img = reader.decode().ok()?;
    if img.width() > 2560 || img.height() > 1440 {
        img = img.thumbnail(2560, 1440)
    }
    Some(ColorImage::from_rgba_unmultiplied(
        [img.width() as usize, img.height() as usize],
        img.to_rgba8().as_raw(),
    ))
}
