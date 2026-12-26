//! The picture above the name, kept with the part of it that shows.
use super::*;
use ritsu_contracts::profiles::page::Banner as Change;

const FILE: &str = "profile-banner-v1.bin";
const LIMIT: u64 = 16 * 1024 * 1024;

pub(super) struct Banner {
    data: Vec<u8>,
    pub focal: [f32; 2],
    pub zoom: f32,
}

fn bytes(path: &Path, most: u64) -> Result<Vec<u8>, String> {
    let mut all = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(most + 1).read_to_end(&mut all))
        .map_err(|e| e.to_string())?;
    if all.len() as u64 > most {
        return Err("Choose a PNG or JPEG up to 16 MB.".into());
    }
    Ok(all)
}

impl Banner {
    pub fn choose(path: &Path) -> Result<Self, String> {
        Ok(Self {
            data: bytes(path, LIMIT)?,
            focal: [0.5; 2],
            zoom: 1.,
        })
    }
    pub fn picture(&self) -> Result<ColorImage, String> {
        let mut reader = image::ImageReader::new(Cursor::new(&self.data));
        reader = reader.with_guessed_format().map_err(|e| e.to_string())?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(8192);
        limits.max_image_height = Some(8192);
        limits.max_alloc = Some(128 * 1024 * 1024);
        reader.limits(limits);
        let picture = reader.decode();
        let picture = picture.map_err(|_| "This banner is not a picture, or is too large.")?;
        // Only made smaller, never larger.
        let large = picture.width() > 2560 || picture.height() > 1440;
        let picture = if large {
            picture.thumbnail(2560, 1440)
        } else {
            picture
        };
        let picture = picture.into_rgba8();
        let size = [picture.width() as usize, picture.height() as usize];
        Ok(ColorImage::from_rgba_unmultiplied(size, picture.as_raw()))
    }
    pub fn read(dir: &Path) -> Result<Option<Self>, String> {
        let path = dir.join(FILE);
        if !path.try_exists().map_err(|e| e.to_string())? {
            return Ok(None);
        }
        let mut all = bytes(&path, LIMIT + 16)?;
        if all == b"NONE" {
            return Ok(None);
        }
        if all.len() <= 16 || &all[..4] != b"RBN1" {
            return Err("The banner of this profile cannot be read.".into());
        }
        let value = |i: usize| f32::from_le_bytes([all[i], all[i + 1], all[i + 2], all[i + 3]]);
        let (x, y, zoom) = (value(4), value(8), value(12));
        let inside = |v: f32| (0.0..=1.).contains(&v);
        if !inside(x) || !inside(y) || !(1.0..=4.).contains(&zoom) {
            return Err("The banner of this profile cannot be read.".into());
        }
        Ok(Some(Self {
            data: all.split_off(16),
            focal: [x, y],
            zoom,
        }))
    }
    pub fn save(&self, dir: &Path) -> Result<(), String> {
        let mut all = b"RBN1".to_vec();
        for value in [self.focal[0], self.focal[1], self.zoom] {
            all.extend(value.to_le_bytes());
        }
        all.extend_from_slice(&self.data);
        atomic(&dir.join(FILE), &all)
    }
}

impl App {
    /// `fresh` when it was just chosen: it is then placed at once.
    pub(super) fn show_banner(&mut self, ctx: &Context, fresh: bool) {
        let read = Banner::read(&self.lib.dir).and_then(|banner| {
            let shown = |b: Banner| Ok::<_, String>((b.picture()?, b.focal, b.zoom));
            banner.map(shown).transpose()
        });
        match read {
            Ok(banner) => self.ui.set_profile_banner(ctx, banner, fresh),
            Err(e) => self.ui.warn(e),
        }
    }
    pub(super) fn change_banner(&mut self, change: Change) -> Result<(), String> {
        let dir = &self.lib.dir;
        match change {
            Change::Choose(path) => {
                let banner = Banner::choose(&path)?;
                // Nothing is kept of a file that is not a picture.
                banner.picture()?;
                banner.save(dir)?;
                self.page.fresh = true;
            }
            Change::Frame(focal, zoom) => {
                let mut banner = Banner::read(dir)?.ok_or("There is no banner.")?;
                banner.focal = focal.map(|v| v.clamp(0., 1.));
                banner.zoom = zoom.clamp(1., 4.);
                banner.save(dir)?;
            }
            Change::Remove => atomic(&dir.join(FILE), b"NONE")?,
        }
        self.page.banner = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_banner_keeps_its_place_and_a_broken_one_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        assert!(Banner::read(dir).unwrap().is_none());
        let source = dir.join("source.png");
        image::RgbaImage::new(60, 40).save(&source).unwrap();
        let mut banner = Banner::choose(&source).unwrap();
        (banner.focal, banner.zoom) = ([0.7, 0.2], 2.3);
        banner.save(dir).unwrap();
        let copy = Banner::read(dir).unwrap().unwrap();
        assert_eq!((copy.focal, copy.zoom), (banner.focal, banner.zoom));
        assert_eq!(copy.picture().unwrap().size, [60, 40]);
        atomic(&dir.join(FILE), b"bad").unwrap();
        assert!(Banner::read(dir).is_err());
        atomic(&dir.join(FILE), b"NONE").unwrap();
        assert!(Banner::read(dir).unwrap().is_none());
    }
}
