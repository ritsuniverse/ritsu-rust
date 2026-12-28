use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::io::{Cursor, Read};
use std::path::Path;
use std::sync::{Arc, Mutex, Weak};

pub(super) const BLUR_LEVELS: usize = 10;

pub(super) fn blur_index(amount: f32) -> usize {
    (amount.clamp(0., 1.) * BLUR_LEVELS as f32).round() as usize
}

type Levels = [Arc<ColorImage>];

#[derive(Clone, Default)]
pub struct PreparedBackground {
    pub(super) levels: Arc<Levels>,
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
        static LAST: Mutex<Option<(blake3::Hash, Weak<Levels>, bool)>> = Mutex::new(None);
        if let Some((hash, weak, opaque)) = &*LAST.lock().unwrap()
            && *hash == digest
            && let Some(levels) = weak.upgrade()
        {
            return Some(Self {
                levels,
                digest: Some(digest),
                opaque: *opaque,
            });
        }
        let levels = decode(&bytes)?;
        let opaque = levels[0].pixels.iter().all(|pixel| pixel.a() == 255);
        *LAST.lock().unwrap() = Some((digest, Arc::downgrade(&levels), opaque));
        Some(Self {
            levels,
            digest: Some(digest),
            opaque,
        })
    }

    pub(super) fn same_image(&self, other: &Self) -> bool {
        self.digest.is_some() && self.digest == other.digest
    }
}

#[derive(Clone, Default)]
pub(super) struct Background {
    digest: Option<blake3::Hash>,
    pending: std::collections::VecDeque<Arc<ColorImage>>,
    pub opaque: bool,
    textures: Vec<TextureHandle>,
}
impl Background {
    pub fn install(&mut self, bg: PreparedBackground, cover: Option<Vec<TextureHandle>>) {
        if self.digest == bg.digest {
            return;
        }
        self.digest = bg.digest;
        self.textures = cover.unwrap_or_default();
        self.pending = bg
            .levels
            .iter()
            .take(BLUR_LEVELS + 1)
            .skip(self.textures.len())
            .cloned()
            .collect();
        self.opaque = bg.opaque;
    }

    pub fn warm(&mut self, ctx: &Context, budget: &mut crate::skin::UploadBudget) -> bool {
        while let Some(image) = self.pending.front() {
            if !budget.reserve(image.pixels.len()) {
                return false;
            }
            self.textures.push(crate::load_texture(
                ctx,
                "map-bg",
                self.pending.pop_front().unwrap(),
                TextureOptions::LINEAR,
            ));
        }
        true
    }

    pub fn prepare(&mut self, ctx: &Context) {
        while !self.warm(ctx, &mut crate::skin::UploadBudget::default()) {}
    }

    pub fn texture(&self) -> Option<&TextureHandle> {
        self.textures.first()
    }

    pub fn blurred_texture(&self, amount: f32) -> Option<&TextureHandle> {
        self.textures
            .get(blur_index(amount))
            .or_else(|| self.texture())
    }
}

fn decode(bytes: &[u8]) -> Option<Arc<Levels>> {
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
    let mut rgba = img.into_rgba8();
    let mut levels = Vec::with_capacity(BLUR_LEVELS + 2);
    let sharp = ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    );
    // Filter premultiplied colours so transparent edges don't acquire a halo.
    for (pixel, source) in rgba.pixels_mut().zip(&sharp.pixels) {
        pixel.0 = source.to_array();
    }
    levels.push(Arc::new(sharp));
    // Generate smaller inputs as sigma grows. At 16:9 all ten levels
    // together use under 0.6 MiB, with no filtering or uploads on slider moves.
    // The loader banner is much smaller than the original. Prefilter the centre crop once
    // on the cover worker so thin lines do not alias when sampling the full-size texture.
    let w = rgba.width().min(rgba.height().saturating_mul(5)).max(1);
    let h = (w / 5).max(1);
    let crop =
        image::imageops::crop_imm(&rgba, (rgba.width() - w) / 2, (rgba.height() - h) / 2, w, h)
            .to_image();
    let banner = image::imageops::thumbnail(&crop, w.min(400), h.min(80));
    let mut source = image::DynamicImage::ImageRgba8(rgba);
    for level in 1..=BLUR_LEVELS {
        let width = match level {
            1 => 320,
            2..=4 => 160,
            _ => 80,
        };
        let height = width * 9 / 16;
        if source.width() > width || source.height() > height {
            source = source.thumbnail(width, height);
        }
        let pixels = source.as_rgba8()?;
        let sigma = pixels.width().max(pixels.height()) as f32 * level as f32 / 200.;
        // A true Gaussian keeps adjacent strengths distinct even on tiny
        // thumbnails where integer box-filter radii would repeat.
        let blurred = image::imageops::blur(pixels, sigma.max(0.5));
        levels.push(Arc::new(ColorImage::from_rgba_premultiplied(
            [pixels.width() as usize, pixels.height() as usize],
            blurred.as_raw(),
        )));
    }
    levels.push(Arc::new(ColorImage::from_rgba_premultiplied(
        [banner.width() as usize, banner.height() as usize],
        banner.as_raw(),
    )));
    Some(levels.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    #[test]
    fn blur_softens_edges_and_clamps_strength() {
        let mut bytes = Cursor::new(Vec::new());
        image::RgbaImage::from_fn(320, 180, |x, _| {
            let v = if x < 160 { 0 } else { 255 };
            image::Rgba([v, v, v, 255])
        })
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
        let levels = decode(bytes.get_ref()).unwrap();
        assert_eq!(levels[0][(159, 90)].r(), 0);
        assert!(levels[1][(159, 90)].r() > 0);
        assert!(levels[10][(38, 22)].r() > 0);
        for adjacent in levels.windows(2) {
            assert_ne!(adjacent[0].pixels, adjacent[1].pixels);
        }
        assert_eq!(blur_index(-1.), 0);
        assert_eq!(blur_index(0.5), 5);
        assert_eq!(blur_index(2.), BLUR_LEVELS);
    }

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
        assert_eq!(decoded.levels[0].size, [4, 3]);
        assert!(decoded.opaque);
        let mut background = Background::default();
        let ctx = Context::default();
        let before = crate::texture_loads();
        background.install(decoded.clone(), None);
        background.prepare(&ctx);
        background.install(PreparedBackground::load(Some(&path)), None);
        background.prepare(&ctx);
        assert_eq!(crate::texture_loads(), before + (BLUR_LEVELS + 1) as u64);

        image::RgbaImage::new(4, 3)
            .save_with_format(&path, image::ImageFormat::Png)
            .unwrap();
        let changed = PreparedBackground::load(Some(&path));
        assert!(!changed.same_image(&decoded));
        background.install(changed, None);
        background.prepare(&ctx);
        assert!(!background.opaque);
        assert_eq!(
            crate::texture_loads(),
            before + 2 * (BLUR_LEVELS + 1) as u64
        );
        std::fs::remove_file(&path).unwrap();
        background.install(PreparedBackground::load(Some(&path)), None);
        assert!(background.texture().is_none());
    }
}
