//! Stable Song Select images. Each installed skin owns its cache, so replacing
//! the skin (even with another one of the same name) also replaces all misses.
use super::{
    Context, Skin, SkinArchive, TextureHandle, TextureOptions, Vec2, resolve, sprite_image, vec2,
};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Part {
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
}

#[derive(Default)]
pub struct Cache {
    files: SkinArchive,
    images: HashMap<Part, Option<Image>>,
    bytes: usize,
}

impl Cache {
    pub fn new(files: SkinArchive) -> Self {
        Self {
            files,
            ..Self::default()
        }
    }

    fn image(&mut self, ctx: &Context, part: Part) -> Option<Image> {
        if let Some(image) = self.images.get(&part) {
            return image.clone();
        }
        let name = part.name();
        let image = [("@2x", 2.), ("", 1.)]
            .into_iter()
            .find_map(|(suffix, density)| {
                let file = format!("{name}{suffix}.png");
                let data = self.files.read_relative(&file, super::MAX_ASSET).ok()??;
                let rgba = resolve::decode(&data).ok()?;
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
                Some(Image { texture, size })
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
        if part == Part::Mode && base.as_ref().is_some_and(|img| img.size.max_elem() > 90.) {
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
    fn composite_has_one_owner_and_independent_hover_and_classic_fallbacks() {
        let dir = tempfile::tempdir().unwrap();
        let classic = tempfile::tempdir().unwrap();
        png(dir.path(), "selection-mode@2x", 182, 255);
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
        assert_eq!(mode.decoration.unwrap().size.x, 91.);
        assert_eq!(mode.hover.unwrap().size.x, 70.);
        let mods = src.button(&ctx, Part::Mods);
        assert_eq!(mods.base.unwrap().size.x, 65.);
        assert_eq!(mods.hover.unwrap().size.x, 65.);
        assert!(src.image(&ctx, Part::status(Some(4))).is_some());
        assert!(src.image(&ctx, Part::Bottom).is_none());
    }
}
