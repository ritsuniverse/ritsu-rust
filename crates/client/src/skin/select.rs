//! Stable Song Select images. Each installed skin owns its cache, so replacing
//! the skin (even with another one of the same name) also replaces all misses.
use super::{
    Context, Skin, SkinArchive, TextureHandle, TextureOptions, Vec2, resolve, sprite_image, vec2,
};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Part {
    Tab,
    ModeIcon,
    OsuMed,
    TaikoMed,
    FruitsMed,
    ManiaMed,
    Back,
    BackFrame(u16),
    Panel,
    Top,
    Bottom,
    Ranked,
    Loved,
    Approved,
    Question,
    Mode,
    Mods,
    Random,
    Options,
    ModeOver,
    ModsOver,
    RandomOver,
    OptionsOver,
    Results(Rank),
}

/// Images of the results.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Rank {
    Panel,
    Graph,
    Title,
    Combo,
    Accuracy,
    Perfect,
    /// X, S, A, B, C or D. The first two have one more with Hidden.
    Grade(&'static str),
    /// Judgement of a circle.
    Hit(&'static str),
}
impl Rank {
    fn name(self) -> &'static str {
        match self {
            Self::Panel => "ranking-panel",
            Self::Graph => "ranking-graph",
            Self::Title => "ranking-title",
            Self::Combo => "ranking-maxcombo",
            Self::Accuracy => "ranking-accuracy",
            Self::Perfect => "ranking-perfect",
            Self::Grade(name) | Self::Hit(name) => name,
        }
    }
}

impl Part {
    pub fn status(raw: Option<i32>) -> Self {
        match crate::status::label(raw) {
            Some("RANKED" | "QUALIFIED") => Self::Ranked,
            Some("LOVED") => Self::Loved,
            Some("APPROVED" | "PENDING" | "WIP") => Self::Approved,
            _ => Self::Question,
        }
    }

    pub(super) fn available(files: &SkinArchive) -> bool {
        use Part::*;
        [
            Panel,
            Top,
            Bottom,
            Ranked,
            Loved,
            Approved,
            Question,
            Mode,
            Mods,
            Random,
            Options,
            ModeOver,
            ModsOver,
            RandomOver,
            OptionsOver,
            Results(Rank::Panel),
            Results(Rank::Graph),
            Results(Rank::Title),
            Results(Rank::Grade("ranking-S")),
            Results(Rank::Grade("ranking-A")),
        ]
        .iter()
        .any(|part| {
            ["@2x.png", ".png"]
                .iter()
                .any(|ext| files.original(&format!("{}{ext}", part.name())).is_some())
        })
    }

    fn name(self) -> &'static str {
        match self {
            Self::Tab => "selection-tab",
            Self::ModeIcon => "mode-osu-small",
            Self::OsuMed => "mode-osu-med",
            Self::TaikoMed => "mode-taiko-med",
            Self::FruitsMed => "mode-fruits-med",
            Self::ManiaMed => "mode-mania-med",
            Self::Back => "menu-back",
            Self::BackFrame(_) => "menu-back-0",
            Self::Panel => "menu-button-background",
            Self::Top => "songselect-top",
            Self::Bottom => "songselect-bottom",
            Self::Ranked => "selection-ranked",
            Self::Loved => "selection-loved",
            Self::Approved => "selection-approved",
            Self::Question => "selection-question",
            Self::Mode => "selection-mode",
            Self::Mods => "selection-mods",
            Self::Random => "selection-random",
            Self::Options => "selection-options",
            Self::ModeOver => "selection-mode-over",
            Self::ModsOver => "selection-mods-over",
            Self::RandomOver => "selection-random-over",
            Self::OptionsOver => "selection-options-over",
            Self::Results(rank) => rank.name(),
        }
    }

    fn hover(self) -> Option<Self> {
        Some(match self {
            Self::Mode => Self::ModeOver,
            Self::Mods => Self::ModsOver,
            Self::Random => Self::RandomOver,
            Self::Options => Self::OptionsOver,
            _ => return None,
        })
    }
}

/// A present, fully transparent image still suppresses the fallback.
#[derive(Clone)]
pub struct Image {
    pub texture: TextureHandle,
    pub size: Vec2,
    // Visible part of a footer glyph, in logical units relative to its bottom left.
    pub painted: Option<egui::Rect>,
    pub two_rows: bool,
    pub faint_panel: bool,
    pub printed_more: bool,
}

// Composite footers don't carry hit boxes. Look for two bright rows of shortcut
// legends separated by an empty gutter in the legacy shortcut area. Sample once,
// in logical pixels, so renamed and HD variants behave alike.
fn two_shortcut_rows(image: &image::RgbaImage, density: u32) -> bool {
    if image.width() < 1000 * density || image.height() < 760 * density {
        return false;
    }
    let lit_lines = |range: std::ops::Range<u32>| {
        range
            .filter(|&y| {
                (720..930)
                    .step_by(2)
                    .filter(|x| {
                        let rgba = image.get_pixel(x * density, image.height() - y * density);
                        rgba[3] > 100 && rgba[1] > 143
                    })
                    .take(5)
                    .count()
                    == 5
            })
            .count()
    };
    lit_lines(22..36) >= 5 && lit_lines(52..66) >= 5 && lit_lines(38..49) <= 1
}

// Large additive mode icons can carry a complete header. Look for glyph
// strokes between Group and Sort, not just a solid plate in the gap.
fn printed_more(image: &image::RgbaImage, density: f32) -> bool {
    let (w, h) = image.dimensions();
    if w as f32 / density < 2000. || h as f32 / density < 1400. {
        return false;
    }
    let sample = |x: i32, y: i32| {
        let px = w / 2 + ((x as f32 - 270.08) * density).round() as u32;
        let py = (h as f32 / 2. + (y as f32 - 712.) * density).round() as u32;
        let p = image.get_pixel(px, py);
        (i32::from(p[1]) * i32::from(p[3])) / 255
    };
    (35..45)
        .filter(|&y| {
            (1090..1146)
                .filter(|&x| (sample(x, y) - sample(x + 1, y)).abs() > 40)
                .count()
                >= 6
        })
        .count()
        >= 3
}

fn faint_panel(image: &image::RgbaImage) -> bool {
    // Sample the area behind the artist and title, excluding decorative edges.
    (0..5)
        .flat_map(|x| (0..3).map(move |y| (x, y)))
        .filter(|&(x, y)| {
            image.get_pixel(image.width() * (3 + x) / 10, image.height() * (2 + y) / 6)[3] < 128
        })
        .count()
        >= 8
}

fn painted_area(image: &image::RgbaImage, density: f32) -> Option<egui::Rect> {
    let (mut left, mut top) = image.dimensions();
    let (mut right, mut bottom) = (0, 0);
    for (x, y, pixel) in image.enumerate_pixels() {
        if pixel[3] > 16 {
            left = left.min(x);
            top = top.min(y);
            right = right.max(x + 1);
            bottom = bottom.max(y + 1);
        }
    }
    let at = |x: u32, y: u32| {
        egui::pos2(
            x as f32 / density,
            (y as f32 - image.height() as f32) / density,
        )
    };
    (right > left && bottom > top)
        .then(|| egui::Rect::from_min_max(at(left, top), at(right, bottom)))
}

#[derive(Default)]
pub struct Cache {
    files: SkinArchive,
    images: HashMap<Part, Option<Image>>,
    bytes: usize,
    frames: u16,
    // Evicted animation textures can be decoded again without consuming the
    // archive's cumulative read budget on every lap. Bounded by MAX_TOTAL.
    frame_pngs: HashMap<String, Vec<u8>>,
}

impl Cache {
    pub fn new(files: SkinArchive) -> Self {
        let frames = (0..180)
            .take_while(|i| {
                ["@2x.png", ".png"]
                    .iter()
                    .any(|e| files.original(&format!("menu-back-{i}{e}")).is_some())
            })
            .count() as u16;
        Self {
            frames,
            files,
            ..Self::default()
        }
    }

    fn image(&mut self, ctx: &Context, part: Part) -> Option<Image> {
        if let Some(image) = self.images.get(&part) {
            return image.clone();
        }
        let frame;
        let name = if let Part::BackFrame(i) = part {
            frame = format!("menu-back-{i}");
            frame.as_str()
        } else {
            part.name()
        };
        // Hold only the most recent animation frames. Always prefer HD.
        if let Part::BackFrame(now) = part {
            let frames = self.frames.max(1);
            self.images.retain(|key, value| {
                if let Part::BackFrame(old) = key
                    && *old != 0
                    && (now + frames - *old) % frames > 12
                {
                    if let Some(image) = value {
                        let [w, h] = image.texture.size();
                        self.bytes = self.bytes.saturating_sub(w * h * 4);
                    }
                    return false;
                }
                true
            });
        }
        // An image that moves is still there: its first frame stands for it.
        let still = matches!(part, Part::Results(_));
        let image = [("@2x", 2.), ("", 1.), ("-0@2x", 2.), ("-0", 1.)]
            .into_iter()
            .take(if still { 4 } else { 2 })
            .find_map(|(suffix, density)| {
                let file = format!("{name}{suffix}.png");
                let single;
                let data = if matches!(part, Part::BackFrame(_)) {
                    match self.frame_pngs.entry(file.clone()) {
                        std::collections::hash_map::Entry::Occupied(e) => e.into_mut().as_slice(),
                        std::collections::hash_map::Entry::Vacant(e) => {
                            let png = self.files.read_relative(&file, super::MAX_ASSET).ok()??;
                            e.insert(png).as_slice()
                        }
                    }
                } else {
                    single = self.files.read_relative(&file, super::MAX_ASSET).ok()??;
                    &single
                };
                let rgba = if part == Part::ModeIcon {
                    resolve::decode_width(data, 4608)
                } else {
                    resolve::decode(data)
                }
                .ok()?;
                let size = vec2(rgba.width() as f32, rgba.height() as f32) / density;
                if self.bytes + rgba.len() > super::MAX_DECODED
                    || rgba.width().max(rgba.height()) as usize > ctx.input(|i| i.max_texture_side)
                    || (part != Part::Mode
                        && (part.hover().is_some() || name.ends_with("-over"))
                        && size.max_elem() > 250.)
                {
                    return None;
                }
                self.bytes += rgba.len();
                let texture =
                    crate::load_texture(ctx, file, sprite_image(&rgba), TextureOptions::LINEAR);
                let painted = if (part.hover().is_some() || name.ends_with("-over"))
                    && size.max_elem() <= 250.
                    || name.ends_with("-med")
                {
                    painted_area(&rgba, density)
                } else {
                    None
                };
                Some(Image {
                    texture,
                    size,
                    painted,
                    two_rows: part == Part::Mode && two_shortcut_rows(&rgba, density as u32),
                    faint_panel: part == Part::Panel && faint_panel(&rgba),
                    printed_more: part == Part::ModeIcon && printed_more(&rgba, density),
                })
            });
        self.images.insert(part, image.clone());
        image
    }
}

/// Optional classic artwork is resolved independently for each component.
/// When neither source provides an image, the control draws its native shape.
pub struct Sources<'a> {
    pub skin: Option<&'a mut Cache>,
    pub classic: Option<&'a mut Cache>,
}

#[derive(Default)]
pub struct Button {
    pub base: Option<Image>,
    pub hover: Option<Image>,
    /// Draw once across the footer, never inside the button's hit area.
    pub decoration: Option<Image>,
}

impl Sources<'_> {
    pub fn back(&mut self, ctx: &Context) -> Option<Image> {
        for source in [&mut self.skin, &mut self.classic].into_iter().flatten() {
            if source.frames > 0 {
                let i = ctx.input(|i| (i.time * 60.) as u64) % u64::from(source.frames);
                if let Some(img) = source
                    .image(ctx, Part::BackFrame(i as u16))
                    .or_else(|| source.image(ctx, Part::BackFrame(0)))
                {
                    return Some(img);
                }
            }
            if let Some(img) = source.image(ctx, Part::Back) {
                return Some(img);
            }
        }
        None
    }
    pub fn image(&mut self, ctx: &Context, part: Part) -> Option<Image> {
        self.skin
            .as_mut()
            .and_then(|s| s.image(ctx, part))
            .or_else(|| self.classic.as_mut()?.image(ctx, part))
    }

    /// As in LegacyFooter, use display dimensions (after @2x correction).
    pub fn button(&mut self, ctx: &Context, part: Part) -> Button {
        let Some(over) = part.hover() else {
            return Button::default();
        };
        let base = self.image(ctx, part);
        if part == Part::Mode && base.as_ref().is_some_and(|img| img.size.max_elem() > 250.) {
            return Button {
                decoration: base,
                base: None,
                hover: self.skin.as_mut().and_then(|s| s.image(ctx, over)),
            };
        }
        Button {
            hover: self.image(ctx, over).or_else(|| base.clone()),
            base,
            decoration: None,
        }
    }
}

impl Skin {
    pub(crate) fn selection(&mut self, priority: bool) -> Sources<'_> {
        let skin = if priority {
            self.selection.as_deref_mut()
        } else {
            None
        };
        // No classic PNG bundle ships with this client.
        Sources {
            skin,
            classic: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, path::Path};

    fn png(path: &Path, name: &str, width: u32, alpha: u8) {
        image::RgbaImage::from_pixel(width, 10, image::Rgba([255, 255, 255, alpha]))
            .save(path.join(format!("{name}.png")))
            .unwrap();
    }

    #[test]
    fn back_animation_reuses_archive_bytes_when_textures_are_evicted() {
        let dir = tempfile::tempdir().unwrap();
        for i in 0..24 {
            png(dir.path(), &format!("menu-back-{i}"), 23 + i, 255);
        }
        let mut cache = Cache::new(SkinArchive::open(dir.path()).unwrap());
        let ctx = Context::default();
        for lap in 0..4 {
            for i in 0..24 {
                let frame = cache.image(&ctx, Part::BackFrame(i)).unwrap();
                assert_eq!(frame.size.x, 23. + i as f32);
                if lap == 0 {
                    std::fs::remove_file(dir.path().join(format!("menu-back-{i}.png"))).unwrap();
                }
            }
            assert!(cache.images.len() <= 14);
            assert_eq!(cache.frame_pngs.len(), 24);
        }
    }

    #[test]
    fn transparent_hd_panel_suppresses_fallback_and_reload_invalidates_hits_and_misses() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path();
        png(path, "menu-button-background@2x", 400, 0);
        png(path, "menu-button-background", 180, 255);
        let mut skin = Skin::load(path).unwrap();
        let ctx = Context::default();
        let before = crate::texture_loads();
        assert!(skin.selection(false).image(&ctx, Part::Panel).is_none());
        let mut src = skin.selection(true);
        assert!(src.image(&ctx, Part::Top).is_none());
        let img = src.image(&ctx, Part::Panel).unwrap();
        assert_eq!(img.size, vec2(200., 5.));
        assert_eq!(
            src.image(&ctx, Part::Panel).unwrap().texture.id(),
            img.texture.id()
        );
        assert_eq!(crate::texture_loads(), before + 1);
        fs::write(path.join("menu-button-background@2x.png"), b"broken").unwrap();
        png(path, "songselect-top", 30, 255);
        let mut reloaded = Skin::load(path).unwrap();
        let mut src = reloaded.selection(true);
        assert_eq!(src.image(&ctx, Part::Panel).unwrap().size, vec2(180., 10.));
        assert!(src.image(&ctx, Part::Top).is_some());
    }

    #[test]
    fn more_needs_painted_lettering_in_the_header() {
        let mut img = image::RgbaImage::from_pixel(2200, 1450, image::Rgba([255; 4]));
        assert!(!printed_more(&img, 1.));
        for x in (1094..1132).step_by(4) {
            for y in 37..44 {
                img.put_pixel(
                    1100 + x - 270,
                    725 + y - 712,
                    image::Rgba([80, 80, 80, 255]),
                );
            }
        }
        assert!(printed_more(&img, 1.));
        assert!(!printed_more(&img, 2.));
    }

    #[test]
    fn detect_two_bands_of_legends_and_ignore_solid_decorations() {
        for density in [1, 2] {
            let mut image = image::RgbaImage::new(1024 * density, 768 * density);
            assert!(!two_shortcut_rows(&image, density));
            assert!(faint_panel(&image));
            for y in (22..35).chain(52..65) {
                for x in 730..790 {
                    image.put_pixel(
                        x * density,
                        image.height() - y * density,
                        image::Rgba([255; 4]),
                    );
                }
            }
            assert!(two_shortcut_rows(&image, density));
            image.fill(255);
            assert!(!two_shortcut_rows(&image, density));
            assert!(!faint_panel(&image));
        }
    }

    #[test]
    fn button_bounds_use_visible_pixels_at_display_scale_and_keep_regular_mode_buttons() {
        let mut image = image::RgbaImage::new(120, 180);
        image.put_pixel(1, 0, image::Rgba([255, 255, 255, 16]));
        assert!(painted_area(&image, 2.).is_none());
        for (x, y) in [(12, 50), (103, 169)] {
            image.put_pixel(x, y, image::Rgba([0, 0, 0, 17]));
        }
        let bounds = painted_area(&image, 2.).unwrap();
        assert_eq!(bounds.min, egui::pos2(6., -65.));
        assert_eq!(bounds.max, egui::pos2(52., -5.));
        let dir = tempfile::tempdir().unwrap();
        png(dir.path(), "selection-mode", 94, 255);
        let mut skin = Skin::load(dir.path()).unwrap();
        let mode = skin.selection(true).button(&Context::default(), Part::Mode);
        assert!(mode.decoration.is_none());
        assert_eq!(mode.base.unwrap().painted.unwrap().width(), 94.);
    }

    #[test]
    fn composite_has_one_owner_and_independent_hover_and_classic_fallbacks() {
        let dir = tempfile::tempdir().unwrap();
        let classic = tempfile::tempdir().unwrap();
        png(dir.path(), "selection-mode@2x", 502, 255);
        png(dir.path(), "selection-mode-over", 70, 255);
        png(dir.path(), "selection-mods", 251, 255);
        png(classic.path(), "selection-mods", 65, 255);
        png(classic.path(), "selection-loved", 24, 255);
        let mut classic = Cache::new(SkinArchive::open(classic.path()).unwrap());
        let mut skin = Skin::load(dir.path()).unwrap();
        let ctx = Context::default();
        let mut src = skin.selection(true);
        src.classic = Some(&mut classic);
        let mode = src.button(&ctx, Part::Mode);
        assert!(mode.base.is_none());
        assert_eq!(mode.decoration.unwrap().size.x, 251.);
        assert_eq!(mode.hover.unwrap().size.x, 70.);
        let mods = src.button(&ctx, Part::Mods);
        assert_eq!(mods.base.unwrap().size.x, 65.);
        assert_eq!(mods.hover.unwrap().size.x, 65.);
        assert!(src.image(&ctx, Part::status(Some(4))).is_some());
        assert!(src.image(&ctx, Part::Bottom).is_none());
    }
}
