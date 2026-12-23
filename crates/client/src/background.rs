use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::{Arc, Mutex, Weak};

#[derive(Clone, Default)]
pub struct PreparedBackground {
    pub(super) image: Option<Arc<ColorImage>>,
    digest: Option<blake3::Hash>,
    opaque: bool,
}

impl PreparedBackground {
    /// Worker-side. Fingerprint the same bounded input used by the decoder,
    /// even if a replacement kept its path, length and modification time.
    pub fn load(path: Option<&Path>) -> Self {
        path.and_then(Self::read).unwrap_or_default()
    }

    fn read(path: &Path) -> Option<Self> {
        const LIMIT: u64 = 32 * 1024 * 1024;
        let file = std::fs::File::open(path).ok()?;
        let meta = file.metadata().ok()?;
        if !meta.is_file() || meta.len() > LIMIT {
            return None;
        }
        let mut bytes = Vec::with_capacity(meta.len() as usize);
        file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() as u64 > LIMIT {
            return None;
        }
        let digest = blake3::hash(&bytes);
        // Keep only a weak reference to the latest cover. Never hold the
        // lock during file access, decoding or texture submission.
        static LAST: Mutex<Option<(blake3::Hash, Weak<ColorImage>, bool)>> = Mutex::new(None);
        if let Some((hash, weak, opaque)) = &*LAST.lock().unwrap()
            && *hash == digest
            && let Some(image) = weak.upgrade()
        {
            return Some(Self {
                image: Some(image),
                digest: Some(digest),
                opaque: *opaque,
            });
        }
        let image = Arc::new(decode(&bytes)?);
        let opaque = image.pixels.iter().all(|pixel| pixel.a() == 255);
        *LAST.lock().unwrap() = Some((digest, Arc::downgrade(&image), opaque));
        Some(Self {
            image: Some(image),
            digest: Some(digest),
            opaque,
        })
    }

    pub(super) fn same_image(&self, other: &Self) -> bool {
        self.digest.is_some() && self.digest == other.digest
    }
}

#[derive(Default)]
pub(super) struct Background {
    digest: Option<blake3::Hash>,
    pending: Option<Arc<ColorImage>>,
    pub opaque: bool,
    texture: Option<TextureHandle>,
}
impl Background {
    pub fn install(&mut self, bg: PreparedBackground, cover: Option<TextureHandle>) {
        if self.digest == bg.digest {
            return;
        }
        self.digest = bg.digest;
        self.texture = cover;
        self.pending = if self.texture.is_none() {
            bg.image
        } else {
            None
        };
        self.opaque = bg.opaque;
    }
    pub fn warm(&mut self, ctx: &Context, budget: &mut crate::skin::UploadBudget) -> bool {
        if let Some(image) = &self.pending
            && !budget.reserve(image.pixels.len())
        {
            return false;
        }
        self.prepare(ctx);
        true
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

fn decode(bytes: &[u8]) -> Option<ColorImage> {
    let mut reader = image::ImageReader::new(Cursor::new(bytes))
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
        let decoded = PreparedBackground::load(Some(&path));
        assert_eq!(decoded.image.as_ref().unwrap().size, [4, 3]);
        assert!(decoded.opaque);
        let mut background = Background::default();
        let ctx = Context::default();
        let before = crate::texture_loads();
        background.install(decoded.clone(), None);
        background.prepare(&ctx);
        background.install(PreparedBackground::load(Some(&path)), None);
        background.prepare(&ctx);
        assert_eq!(crate::texture_loads(), before + 1);

        image::RgbaImage::new(4, 3)
            .save_with_format(&path, image::ImageFormat::Png)
            .unwrap();
        let changed = PreparedBackground::load(Some(&path));
        assert!(!changed.same_image(&decoded));
        background.install(changed, None);
        background.prepare(&ctx);
        assert!(!background.opaque);
        assert_eq!(crate::texture_loads(), before + 2);
        std::fs::remove_file(&path).unwrap();
        background.install(PreparedBackground::load(Some(&path)), None);
        assert!(background.texture().is_none());
    }
}
