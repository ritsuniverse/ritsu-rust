use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Background {
    path: Option<PathBuf>,
    pending: Option<ColorImage>,
    pub opaque: bool,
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
        self.opaque = self
            .pending
            .as_ref()
            .is_some_and(|image| image.pixels.iter().all(|pixel| pixel.a() == 255));
    }
    pub fn prepare(&mut self, ctx: &Context) {
        if let Some(img) = self.pending.take() {
            self.texture = Some(crate::load_texture(
                ctx,
                "map-bg",
                img,
                TextureOptions::LINEAR,
            ))
        }
    }

    pub fn texture(&self) -> Option<&TextureHandle> {
        self.texture.as_ref()
    }
}

pub(super) fn decode(path: &Path) -> Option<ColorImage> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    #[test]
    fn background_decodes_without_a_filename_extension() {
        let path = std::env::temp_dir().join(format!(
            "ritsu_bg_hash_{}_{:x}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
        ));
        let image = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
            4,
            3,
            image::Rgba([1, 2, 3, 255]),
        ));
        image
            .write_to(&mut File::create(&path).unwrap(), image::ImageFormat::Png)
            .unwrap();
        let decoded = decode(&path).expect("guess image format for an extensionless path");
        assert_eq!(decoded.size, [4, 3]);
        std::fs::remove_file(path).unwrap();
    }
}
