use egui::{Color32, ColorImage, Context, Pos2, Rect, TextureHandle, TextureOptions, Vec2, vec2};
use ritsu_framework::render::Painter;
mod archive;
mod components;
pub(crate) use components::write_settings;
pub use components::{Component, ComponentData, ComponentEdits};
pub mod look;
mod resolve;
pub mod select;
pub(crate) use archive::safe_name;
pub use archive::{LinkedSkin, SkinArchive, skin_name};
pub use resolve::{Provider, SkinOptions, SkinReport};
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const MAX_FILES: usize = 4096;
const MAX_ARCHIVE: u64 = 512 * 1024 * 1024;
/// The list of files of one linked skin.
const MAX_LINK: u64 = 4 * 1024 * 1024;
const MAX_ASSET: u64 = 16 * 1024 * 1024;
const MAX_TOTAL: usize = 96 * 1024 * 1024;
const MAX_DECODED: usize = 96 * 1024 * 1024;
// Only the assembled skin. Keep per-file, archive, component and menu limits independent.
const MAX_RESIDENT_MIB: usize = 512;
const MAX_RESIDENT: usize = MAX_RESIDENT_MIB * 1024 * 1024;
const GRAPHICS: &[&str] = &[
    "hitcircle",
    "hitcircleoverlay",
    "approachcircle",
    "sliderstartcircle",
    "sliderstartcircleoverlay",
    "sliderendcircle",
    "sliderendcircleoverlay",
    "sliderb",
    "sliderb-nd",
    "sliderb-spec",
    "ranking-x-small",
    "ranking-s-small",
    "ranking-a-small",
    "ranking-b-small",
    "ranking-c-small",
    "ranking-d-small",
    "ranking-f-small",
    "inputoverlay-key",
    "inputoverlay-background",
    "scorebar-bg",
    "scorebar-colour",
    "scorebar-marker",
    "scorebar-ki",
    "scorebar-kidanger",
    "scorebar-kidanger2",
    "sliderfollowcircle",
    "sliderscorepoint",
    "reversearrow",
    "cursor",
    "cursormiddle",
    "cursortrail",
    "followpoint",
    "lighting",
    "hit0",
    "hit50",
    "hit100",
    "hit100k",
    "hit300",
    "hit300k",
    "hit300g",
    "spinner-glow",
    "spinner-metre",
    "spinner-rpm",
    "spinner-background",
    "spinner-circle",
    "spinner-top",
    "spinner-bottom",
    "spinner-middle",
    "spinner-middle2",
    "spinner-approachcircle",
    "spinner-spin",
    "spinner-clear",
];

#[derive(Default)]
pub(super) struct Skin {
    pub name: String,
    pub combos: Vec<Color32>,
    pub slider_border: Option<Color32>,
    pub slider_track: Option<Color32>,
    pub slider_ball_tint: bool,
    pub slider_ball_colour: Option<Color32>,
    /// Of the names and the counts on the keys.
    pub key_text: Option<Color32>,
    pub cursor_expand: bool,
    pub cursor_centre: bool,
    pub cursor_rotate: bool,
    pub cursor_trail_rotate: bool,
    pub overlay_above_number: bool,
    /// Before version 2, the number of a circle that was hit grows with it.
    pub number_grows: bool,
    pub number_prefix: String,
    pub number_overlap: f32,
    pub score_prefix: String,
    pub score_overlap: f32,
    pub combo_prefix: String,
    pub combo_overlap: f32,
    animation_fps: Option<f64>,
    component_fps: HashMap<String, f64>,
    font_fallback: HashMap<String, String>,
    sprites: HashMap<String, Sprite>,
    numbers: Mutex<Vec<Option<CachedNumber>>>,
    variants: HashMap<String, Vec<String>>,
    animation_counts: HashMap<String, usize>,
    pub(crate) sounds: BTreeMap<String, Vec<u8>>,
    pub active: bool,
    report: SkinReport,
    selection: Option<Box<select::Cache>>,
    hide_numbers: bool,
    pub(crate) look: look::Look,
    /// Of the song, for the colours that turn with it.
    pub(crate) bpm: f64,
    pending: std::collections::VecDeque<String>,
    decoded_bytes: usize,
}

// Our native and egui paths blend premultiplied colours on a gamma-space
// target. Match Legacy SrcAlpha by premultiplying in that same space.
// Color32::from_rgba_unmultiplied instead premultiplies in linear light,
// making nearly transparent highlights contribute more RGB than their alpha.
fn legacy_rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    let premul = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
    Color32::from_rgba_premultiplied(premul(r), premul(g), premul(b), a)
}

pub(crate) fn sprite_image(image: &image::RgbaImage) -> ColorImage {
    let pixels = image
        .pixels()
        .map(|pixel| {
            let [r, g, b, a] = pixel.0;
            legacy_rgba(r, g, b, a)
        })
        .collect();
    ColorImage {
        size: [image.width() as usize, image.height() as usize],
        pixels,
    }
}

#[derive(Clone)]
struct Sprite {
    logical_size: Vec2,
    image: Option<ColorImage>,
    texture: Option<TextureHandle>,
}

/// Shared across the base skin and all custom HUD pieces for one frame.
/// Allow a single oversized texture so large HD sprites cannot block progress.
#[derive(Default)]
pub(crate) struct UploadBudget {
    count: usize,
    pixels: usize,
}

impl UploadBudget {
    pub(crate) fn reserve(&mut self, pixels: usize) -> bool {
        if self.count >= 32 || (self.count != 0 && self.pixels + pixels > 2_097_152) {
            return false;
        }
        self.count += 1;
        self.pixels += pixels;
        true
    }
}

impl Skin {
    /// Without the images of Song Select, which only the one in use needs.
    pub(crate) fn twin(&self) -> Self {
        Self {
            name: self.name.clone(),
            combos: self.combos.clone(),
            slider_border: self.slider_border,
            slider_track: self.slider_track,
            slider_ball_tint: self.slider_ball_tint,
            slider_ball_colour: self.slider_ball_colour,
            key_text: self.key_text,
            cursor_expand: self.cursor_expand,
            cursor_centre: self.cursor_centre,
            cursor_rotate: self.cursor_rotate,
            cursor_trail_rotate: self.cursor_trail_rotate,
            overlay_above_number: self.overlay_above_number,
            number_grows: self.number_grows,
            number_prefix: self.number_prefix.clone(),
            number_overlap: self.number_overlap,
            score_prefix: self.score_prefix.clone(),
            score_overlap: self.score_overlap,
            combo_prefix: self.combo_prefix.clone(),
            combo_overlap: self.combo_overlap,
            animation_fps: self.animation_fps,
            component_fps: self.component_fps.clone(),
            font_fallback: self.font_fallback.clone(),
            sprites: self.sprites.clone(),
            variants: self.variants.clone(),
            animation_counts: self.animation_counts.clone(),
            sounds: self.sounds.clone(),
            active: self.active,
            report: self.report.clone(),
            hide_numbers: self.hide_numbers,
            look: self.look.clone(),
            bpm: self.bpm,
            pending: self.pending.clone(),
            decoded_bytes: self.decoded_bytes,
            numbers: Default::default(),
            selection: None,
        }
    }
    /// Whether it was read from this skin, whose files are still the same.
    pub(crate) fn is_of(&self, source: Option<&std::path::Path>) -> bool {
        let Some(source) = source else {
            return !self.active;
        };
        let read = self.report.manifests.iter();
        let mut read = read.filter(|m| m.provider == Provider::Legacy && m.origin == source);
        self.active
            && read.next().is_some_and(|known| {
                SkinArchive::inventory(source, true)
                    .is_ok_and(|now| now.manifest().0 == known.revision)
            })
    }

    fn parse_ini(&mut self, text: &str) {
        let mut colors = BTreeMap::new();
        let mut section = String::new();
        // LegacySkinDecoder: one that does not tell its version has the first.
        self.number_grows = true;
        for raw in text.trim_start_matches('\u{feff}').lines() {
            let raw = raw.trim();
            if raw.starts_with('[') && raw.ends_with(']') {
                section = raw[1..raw.len() - 1].to_ascii_lowercase();
                continue;
            }
            let Some((key, value)) = raw.split_once(':') else {
                continue;
            };
            let key = key.trim().to_ascii_lowercase();
            let value = value.split("//").next().unwrap_or("").trim();
            match (section.as_str(), key.as_str()) {
                ("general", "name") if !value.is_empty() => {
                    self.name = value.chars().take(100).collect()
                }
                ("general", "version") => {
                    self.number_grows = value.parse().is_ok_and(|version: f64| version <= 1.)
                }
                ("general", "cursorexpand") => self.cursor_expand = value != "0",
                ("general", "cursorcentre") => self.cursor_centre = value != "0",
                ("general", "cursorrotate") => self.cursor_rotate = value != "0",
                ("general", "cursortrailrotate") => self.cursor_trail_rotate = value != "0",
                ("general", "hitcircleoverlayabovenumber") => {
                    self.overlay_above_number = value != "0"
                }
                ("general", "allowsliderballtint") => self.slider_ball_tint = value == "1",
                ("general", "animationframerate") => {
                    if let Ok(value) = value.parse::<f64>()
                        && value.is_finite()
                    {
                        self.animation_fps = Some(value);
                    }
                }
                ("fonts", "scoreprefix") => {
                    if let Some(prefix) = safe_name(value) {
                        self.score_prefix = prefix;
                    }
                }
                ("fonts", "comboprefix") => {
                    if let Some(prefix) = safe_name(value) {
                        self.combo_prefix = prefix;
                    }
                }
                ("fonts", "scoreoverlap") => {
                    if let Ok(n) = value.parse::<f32>()
                        && n.is_finite()
                    {
                        self.score_overlap = n.clamp(-128., 128.);
                    }
                }
                ("fonts", "combooverlap") => {
                    if let Ok(n) = value.parse::<f32>()
                        && n.is_finite()
                    {
                        self.combo_overlap = n.clamp(-128., 128.);
                    }
                }
                ("fonts", "hitcircleprefix") => {
                    if let Some(prefix) = safe_name(value) {
                        self.number_prefix = prefix;
                    }
                }
                ("fonts", "hitcircleoverlap") => {
                    if let Ok(value) = value.parse::<f32>()
                        && value.is_finite()
                    {
                        self.number_overlap = value.clamp(-128., 128.);
                    }
                }
                ("colours", "sliderborder") => self.slider_border = rgb(value),
                ("colours", "sliderball") => self.slider_ball_colour = rgb(value),
                ("colours", "inputoverlaytext") => self.key_text = rgb(value),
                ("colours", "slidertrackoverride") => self.slider_track = rgb(value),
                ("colours", key) if key.starts_with("combo") => {
                    if let Ok(index) = key[5..].parse::<usize>()
                        && (1..=8).contains(&index)
                        && let Some(color) = rgb(value)
                    {
                        colors.insert(index, color);
                    }
                }
                _ => {}
            }
        }
        self.combos = colors.into_values().collect();
    }

    pub fn prepare(&mut self, ctx: &Context) {
        while !self.warm(ctx, &mut UploadBudget::default()) {}
    }

    pub(crate) fn warm(&mut self, ctx: &Context, budget: &mut UploadBudget) -> bool {
        if self.pending.is_empty() {
            return true;
        }
        self.numbers.get_mut().unwrap().clear();
        while let Some(name) = self.pending.front() {
            let sprite = self.sprites.get_mut(name).expect("queued sprite");
            if let Some(image) = &sprite.image {
                if !budget.reserve(image.pixels.len()) {
                    return false;
                }
                sprite.texture = Some(crate::load_texture(
                    ctx,
                    format!("skin/{name}"),
                    sprite.image.take().unwrap(),
                    TextureOptions::LINEAR,
                ));
            }
            self.pending.pop_front();
        }
        true
    }

    pub fn sounds(&self) -> impl Iterator<Item = (&str, &[u8])> + '_ {
        self.sounds
            .iter()
            .map(|(name, data)| (name.as_str(), data.as_slice()))
    }

    pub fn sprite_size(&self, name: &str) -> Option<Vec2> {
        Some(self.sprites.get(name)?.logical_size)
    }
    pub fn has(&self, name: &str) -> bool {
        self.sprites.contains_key(name)
    }

    pub fn variant<'a>(&'a self, base: &'a str, index: usize) -> &'a str {
        self.variants
            .get(base)
            .map_or(base, |slots| slots[index % slots.len()].as_str())
    }
    /// Whether it is drawn in several pictures, one after the other.
    pub fn animated(&self, base: &str) -> bool {
        self.animation_counts.get(base).is_some_and(|&n| n > 1)
    }
    // LegacySkinExtensions uses one full cycle per second for automatic followpoints.
    fn legacy_fps(&self, base: &str, count: usize) -> f64 {
        match (base, self.animation_fps) {
            ("followpoint", Some(fps)) if fps > 0. => fps,
            ("followpoint", _) => count.max(1) as f64,
            (_, fps) => fps.unwrap_or(60.).clamp(1., 120.),
        }
    }

    pub fn frame(&self, base: &str, elapsed: f64, separator: &str) -> String {
        let count = self.animation_counts.get(base).copied().unwrap_or(0);
        if count == 0 {
            return base.to_owned();
        }
        let fps = self
            .component_fps
            .get(base)
            .copied()
            .unwrap_or_else(|| self.legacy_fps(base, count));
        let index = (elapsed.max(0.) * fps / 1000.0) as usize;
        let index = if base.starts_with("hit") {
            index.min(count - 1)
        } else {
            index % count
        };
        format!("{base}{separator}{index}")
    }

    pub fn draw(
        &self,
        painter: &Painter,
        name: &str,
        center: Pos2,
        scale: f32,
        tint: Color32,
    ) -> bool {
        self.draw_rotated(painter, name, center, scale, tint, 0.0, true)
    }

    /// With a gradient in place of the colour, when there is one.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_painted(
        &self,
        painter: &Painter,
        name: &str,
        center: Pos2,
        scale: f32,
        tint: Color32,
        rotate: f32,
        centered: bool,
        paint: Option<(&look::Gradient, f32)>,
    ) -> bool {
        let Some((gradient, turn)) = paint else {
            return self.draw_rotated(painter, name, center, scale, tint, rotate, centered);
        };
        let Some(sprite) = self.sprites.get(name) else {
            return false;
        };
        let Some(texture) = &sprite.texture else {
            return false;
        };
        let size = sprite.logical_size * scale;
        let rect = if centered {
            Rect::from_center_size(center, size)
        } else {
            Rect::from_min_size(center, size)
        };
        let opacity = f32::from(tint.a()) / 255.;
        painter.graded_sprite(
            texture.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
            rotate,
            center,
            20,
            |at| gradient.color(at, turn).gamma_multiply(opacity),
        );
        true
    }

    /// The gradient of a colour, and how far it turned.
    pub(crate) fn gradient(&self, hue: look::Hue, ms: f64) -> Option<(&look::Gradient, f32)> {
        self.turned(self.look.paint(hue)?, ms)
    }
    pub(crate) fn turned<'a>(
        &self,
        paint: &'a look::Paint,
        ms: f64,
    ) -> Option<(&'a look::Gradient, f32)> {
        let gradient = paint.gradient()?;
        Some((gradient, gradient.turn(ms, self.bpm)))
    }
    /// The one of a combo colour, unless the beatmap has its own.
    pub(crate) fn combo_gradient(
        &self,
        of_the_map: bool,
        index: usize,
        ms: f64,
    ) -> Option<(&look::Gradient, f32)> {
        let combos = self.look.combos.as_ref().filter(|_| !of_the_map)?;
        self.turned(combos.get(index % combos.len().max(1))?, ms)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_rotated(
        &self,
        painter: &Painter,
        name: &str,
        center: Pos2,
        scale: f32,
        tint: Color32,
        rotate: f32,
        centered: bool,
    ) -> bool {
        let scale = Vec2::splat(scale);
        self.draw_stretched(painter, name, center, scale, tint, rotate, centered)
    }

    /// The same with a width and a height of its own, before it turns.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_stretched(
        &self,
        painter: &Painter,
        name: &str,
        center: Pos2,
        scale: Vec2,
        tint: Color32,
        rotate: f32,
        centered: bool,
    ) -> bool {
        let Some(sprite) = self.sprites.get(name) else {
            return false;
        };
        let Some(texture) = &sprite.texture else {
            return false;
        };
        let size = sprite.logical_size * scale;
        let rect = if centered {
            Rect::from_center_size(center, size)
        } else {
            Rect::from_min_size(center, size)
        };
        painter.sprite(
            texture.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
            tint,
            rotate,
            center,
        );
        true
    }

    pub fn digits(
        &self,
        painter: &Painter,
        number: usize,
        center: Pos2,
        scale: f32,
        opacity: f32,
    ) -> bool {
        if self.hide_numbers || !self.look.shows(look::Piece::Numbers) {
            return true;
        }
        let Some(digits) = self.cached_number(
            NumberSlot::Circle(number),
            &number.to_string(),
            &self.number_prefix,
            self.number_overlap,
        ) else {
            return false;
        };
        digits.draw(painter, center, scale, opacity, egui::Align2::CENTER_CENTER);
        true
    }

    pub(crate) fn cached_number(
        &self,
        slot: NumberSlot,
        value: &str,
        prefix: &str,
        overlap: f32,
    ) -> Option<Arc<PreparedNumber>> {
        if !matches!(slot, NumberSlot::Circle(_))
            && *crate::disabled_cache() == crate::DisabledCache::Hud
        {
            let fixed = matches!(
                slot,
                NumberSlot::Score
                    | NumberSlot::Accuracy
                    | NumberSlot::InitialScore
                    | NumberSlot::FullAccuracy
            );
            return self
                .prepare_number(value, prefix, overlap, fixed)
                .map(Arc::new);
        }
        // Direct mapped, with dedicated HUD entries so circles cannot evict
        // counters. Cache missing glyphs too, including partial legacy skins.
        let index = match slot {
            NumberSlot::Score => 0,
            NumberSlot::Accuracy => 1,
            NumberSlot::Combo => 2,
            NumberSlot::InitialScore => 3,
            NumberSlot::FullAccuracy => 4,
            NumberSlot::Circle(n) => 5 + n % 32,
            NumberSlot::Key(n) => 37 + n % 4,
        };
        let mut entries = self.numbers.lock().unwrap();
        if entries.len() <= index {
            entries.resize_with(index + 1, || None);
        }
        let entry = &mut entries[index];
        if let Some(hit) = entry
            && hit.value == value
            && hit.prefix == prefix
            && hit.overlap == overlap
        {
            return hit.prepared.clone();
        }
        let fixed = matches!(
            slot,
            NumberSlot::Score
                | NumberSlot::Accuracy
                | NumberSlot::InitialScore
                | NumberSlot::FullAccuracy
        );
        let prepared = self
            .prepare_number(value, prefix, overlap, fixed)
            .map(Arc::new);
        *entry = Some(CachedNumber {
            value: value.to_owned(),
            prefix: prefix.to_owned(),
            overlap,
            prepared: prepared.clone(),
        });
        prepared
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_number(
        &self,
        painter: &Painter,
        number: &str,
        prefix: &str,
        overlap: f32,
        anchor: Pos2,
        scale: f32,
        opacity: f32,
        align: egui::Align2,
    ) -> bool {
        self.draw_number_bounds(
            painter, number, prefix, overlap, anchor, scale, opacity, align, false,
        )
        .is_some()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_number_bounds(
        &self,
        painter: &Painter,
        number: &str,
        prefix: &str,
        overlap: f32,
        anchor: Pos2,
        scale: f32,
        opacity: f32,
        align: egui::Align2,
        fixed_digits: bool,
    ) -> Option<Rect> {
        Some(
            self.prepare_number(number, prefix, overlap, fixed_digits)?
                .draw(painter, anchor, scale, opacity, align),
        )
    }

    pub(crate) fn prepare_number(
        &self,
        number: &str,
        prefix: &str,
        overlap: f32,
        fixed_digits: bool,
    ) -> Option<PreparedNumber> {
        // LegacySpriteText fixes numeric advances to glyph 5, except punctuation.
        // Store logical dimensions, not scaled bounds or texture handles.
        let mut name = format!("{prefix}-");
        let start = name.len();
        let fixed = if fixed_digits {
            name.push('5');
            self.sprite_size(&name).map(|size| size.x)
        } else {
            None
        };
        let mut glyphs = Vec::with_capacity(number.len());
        let mut width = 0.;
        let mut height = 0_f32;
        for digit in number.chars() {
            name.truncate(start);
            match digit {
                '.' => name.push_str("dot"),
                ',' => name.push_str("comma"),
                '%' => name.push_str("percent"),
                other => name.push(other),
            }
            let sprite = self.sprites.get(&name)?;
            let size = sprite.logical_size;
            let advance = if digit.is_ascii_digit() {
                fixed.unwrap_or(size.x)
            } else {
                size.x
            };
            width += advance;
            height = height.max(size.y);
            glyphs.push((
                sprite.texture.as_ref().map(TextureHandle::id),
                size,
                advance,
            ));
        }
        width -= overlap * glyphs.len().saturating_sub(1) as f32;
        if width <= 0. || height <= 0. {
            return None;
        }
        Some(PreparedNumber {
            glyphs,
            overlap,
            size: vec2(width, height),
        })
    }
}

pub(crate) enum NumberSlot {
    InitialScore,
    FullAccuracy,
    Score,
    Accuracy,
    Combo,
    Key(usize),
    Circle(usize),
}

struct CachedNumber {
    value: String,
    prefix: String,
    overlap: f32,
    prepared: Option<Arc<PreparedNumber>>,
}

pub(crate) struct PreparedNumber {
    glyphs: Vec<(Option<egui::TextureId>, Vec2, f32)>,
    overlap: f32,
    size: Vec2,
}

impl PreparedNumber {
    pub(crate) fn size(&self) -> Vec2 {
        self.size
    }

    pub(crate) fn draw(
        &self,
        painter: &Painter,
        anchor: Pos2,
        scale: f32,
        opacity: f32,
        align: egui::Align2,
    ) -> Rect {
        let tint = Color32::WHITE.gamma_multiply(opacity);
        self.draw_tinted(painter, anchor, scale, tint, align)
    }

    pub(crate) fn draw_tinted(
        &self,
        painter: &Painter,
        anchor: Pos2,
        scale: f32,
        tint: Color32,
        align: egui::Align2,
    ) -> Rect {
        let overlap = self.overlap * scale;
        let bound = align.anchor_size(anchor, self.size() * scale);
        let mut x = bound.left();
        for &(id, size, advance) in &self.glyphs {
            let w = advance * scale;
            if let Some(id) = id {
                let center = Pos2::new(x + w * 0.5, bound.center().y);
                painter.sprite(
                    id,
                    Rect::from_center_size(center, size * scale),
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                    tint,
                    0.,
                    center,
                );
            }
            x += w - overlap;
        }
        bound
    }
}

fn legacy_sprite_size(name: &str, size: Vec2) -> Vec2 {
    let maximum = if name.starts_with("sliderb") || name.starts_with("sliderfollowcircle") {
        vec2(384., 384.)
    } else if name.starts_with("sliderscorepoint") {
        vec2(128., 128.)
    } else if [
        "hitcircle",
        "approachcircle",
        "sliderstartcircle",
        "sliderendcircle",
        "reversearrow",
    ]
    .iter()
    .any(|prefix| name.starts_with(prefix))
    {
        vec2(256., 256.)
    } else {
        return size;
    };
    size * (maximum.x / size.x).min(maximum.y / size.y).min(1.0)
}

fn rgb(value: &str) -> Option<Color32> {
    let v: Vec<_> = value
        .split(',')
        .map(|s| s.trim().parse::<u8>())
        .collect::<Result<_, _>>()
        .ok()?;
    Some(Color32::from_rgb(*v.first()?, *v.get(1)?, *v.get(2)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn legacy_glow_preserves_faint_contributions_and_never_adds_light() {
        let raw = image::RgbaImage::from_fn(256, 1, |x, _| image::Rgba([120, 194, 251, x as u8]));
        let decoded = sprite_image(&raw);
        assert_eq!(decoded.pixels[0], Color32::TRANSPARENT);
        assert_eq!(decoded.pixels[2].to_array(), [1, 2, 2, 2]);
        assert_eq!(decoded.pixels[255].to_array(), [120, 194, 251, 255]);
        for (i, pixel) in decoded.pixels.iter().enumerate() {
            assert_eq!(pixel.a(), i as u8);
            for (colour, src) in pixel.to_array()[..3].iter().zip([120., 194., 251.]) {
                assert!(*colour <= pixel.a());
                for background in [0., 36., 160., 255.] {
                    let alpha = i as f32 / 255.;
                    let result = f32::from(*colour) + background * (1. - alpha);
                    let reference = src * alpha + background * (1. - alpha);
                    assert!((result - reference).abs() <= 0.501);
                }
            }
        }
        assert_eq!(raw.get_pixel(2, 0).0, [120, 194, 251, 2]);
    }

    fn temp_path(suffix: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "ritsu_skin_{}_{}_{suffix}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ))
    }

    fn png(width: u32, height: u32) -> Vec<u8> {
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba([255, 255, 255, 255]));
        let mut bytes = Cursor::new(Vec::new());
        image.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        bytes.into_inner()
    }

    fn fixture_ini() -> &'static [u8] {
        b"[General]\nName: Local fixture\nCursorExpand: 0\nCursorRotate: 0\nAnimationFramerate: 60\n[Colours]\nCombo1: 200, 190, 180 // note\nCombo2: 100,200,30\nSliderBorder: 80,80,80\nSliderBall: 90,100,110\n[Fonts]\nHitCirclePrefix: digits\nHitCircleOverlap: 15\n"
    }

    #[test]
    fn number_cache_tracks_skin_metrics_uploads_and_slot_collisions() {
        let dir = tempfile::tempdir().unwrap();
        for (digit, width) in [(1, 12), (5, 20)] {
            fs::write(
                dir.path().join(format!("score-{digit}.png")),
                png(width, 30),
            )
            .unwrap();
        }
        let mut skin = Skin::load(dir.path()).unwrap();
        let score = |skin: &Skin| {
            skin.cached_number(NumberSlot::Score, "11", "score", 2.)
                .unwrap()
        };
        let first = score(&skin);
        assert_eq!(first.size(), vec2(38., 30.));
        assert_eq!(first.glyphs[0].1.x, 12.);
        assert!(first.glyphs[0].0.is_none());
        let ctx = Context::default();
        skin.prepare(&ctx);
        let uploaded = score(&skin);
        assert!(uploaded.glyphs[0].0.is_some());
        for _ in 0..1000 {
            assert!(Arc::ptr_eq(&uploaded, &score(&skin)));
        }
        for n in 0..100 {
            skin.cached_number(NumberSlot::Circle(n), &n.to_string(), "score", 0.);
        }
        assert_eq!(skin.numbers.lock().unwrap().len(), 37);
        assert!(Arc::ptr_eq(&uploaded, &score(&skin)));
        let combo = skin
            .cached_number(NumberSlot::Combo, "11", "score", 2.)
            .unwrap();
        assert_eq!(combo.size(), vec2(22., 30.));
        assert!(
            skin.cached_number(NumberSlot::Score, "11", "missing", 2.)
                .is_none()
        );
        assert_eq!(
            skin.cached_number(NumberSlot::Score, "11", "score", 1.)
                .unwrap()
                .size()
                .x,
            39.
        );
        skin.replace_scorebar(image::RgbaImage::new(4, 4), 1)
            .unwrap();
        assert!(skin.numbers.lock().unwrap().is_empty());
        assert!(!Arc::ptr_eq(&uploaded, &score(&skin)));
        fs::write(dir.path().join("score-5.png"), png(25, 30)).unwrap();
        assert_eq!(score(&Skin::load(dir.path()).unwrap()).size().x, 48.);
    }

    #[test]
    fn padded_followpoint_frames_are_cropped_at_their_own_density() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("followpoint-0@2x.png"), png(400, 60)).unwrap();
        fs::write(dir.path().join("followpoint-1.png"), png(100, 220)).unwrap();
        fs::write(dir.path().join("followpoint-2.png"), png(1, 1)).unwrap();
        let skin = Skin::load(dir.path()).unwrap();
        for (frame, size) in [
            (0, vec2(128., 30.)),
            (1, vec2(100., 64.)),
            (2, vec2(1., 1.)),
        ] {
            assert_eq!(
                skin.sprite_size(&format!("followpoint-{frame}")),
                Some(size)
            );
        }
    }

    #[test]
    fn followpoint_animation_uses_the_skin_clock() {
        let mut skin = Skin::default();
        skin.animation_counts.insert("followpoint".into(), 8);
        for ini in ["", "-1", "0", "60"] {
            skin.parse_ini(&format!("[General]\nAnimationFramerate: {ini}"));
            let frame = |ms| skin.frame("followpoint", ms, "-");
            assert_eq!(frame(0.), "followpoint-0");
            if ini == "60" {
                assert_eq!(frame(100.), "followpoint-6");
            } else {
                assert_eq!(frame(124.), "followpoint-0");
                assert_eq!(frame(500.), "followpoint-4");
                assert_eq!(frame(1000.), "followpoint-0");
            }
        }
        skin.component_fps.insert("followpoint".into(), 20.);
        assert_eq!(skin.frame("followpoint", 100., "-"), "followpoint-2");
    }

    #[test]
    fn extracted_skin_loads_retina_and_ini_without_modifying_source() {
        let dir = temp_path("directory");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("SKIN.INI"), fixture_ini()).unwrap();
        fs::write(dir.join("HitCircle.png"), png(64, 64)).unwrap();
        let hd = png(256, 256);
        fs::write(dir.join("HitCircle@2x.png"), &hd).unwrap();
        fs::write(dir.join("digits-1.png"), png(30, 40)).unwrap();
        fs::write(dir.join("normal-hitnormal.wav"), b"fixture sound").unwrap();
        let mut skin = Skin::load(&dir).unwrap();
        assert_eq!(skin.name, "Local fixture");
        assert_eq!(skin.sprite_size("hitcircle"), Some(vec2(128.0, 128.0)));
        assert_eq!(skin.number_overlap, 15.);
        assert!(!skin.cursor_expand);
        assert!(!skin.cursor_rotate);
        assert_eq!(skin.combos[0], Color32::from_rgb(200, 190, 180));
        assert_eq!(
            skin.sounds().next(),
            Some(("normal-hitnormal.wav", b"fixture sound".as_slice()))
        );
        assert_eq!(fs::read(dir.join("HitCircle@2x.png")).unwrap(), hd);
        let ctx = Context::default();
        let out = ctx.run(egui::RawInput::default(), |ctx| {
            skin.prepare(ctx);
            let painter = Painter::new(ctx.layer_painter(egui::LayerId::background()));
            assert!(skin.draw(
                &painter,
                "hitcircle",
                Pos2::new(120., 120.),
                0.5,
                Color32::WHITE
            ));
        });
        assert!(!out.textures_delta.set.is_empty());
        assert!(!out.shapes.is_empty());
        for name in [
            "SKIN.INI",
            "HitCircle.png",
            "HitCircle@2x.png",
            "digits-1.png",
            "normal-hitnormal.wav",
        ] {
            fs::remove_file(dir.join(name)).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn archive_loads_nested_assets_without_extraction() {
        let path = temp_path("fixture.osk");
        let mut archive = zip::ZipWriter::new(File::create(&path).unwrap());
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (name, data) in [
            ("skin/skin.ini", fixture_ini().to_vec()),
            ("skin/cursor@2x.png", png(128, 128)),
            ("skin/digits-1.png", png(30, 40)),
            ("skin/sliderb-nd.png", png(128, 128)),
            ("skin/sliderb-spec.png", png(128, 128)),
            ("skin/scorebar-bg.png", png(280, 30)),
            ("skin/scorebar-colour-0.png", png(260, 12)),
            ("skin/scorebar-colour-1.png", png(260, 12)),
            ("skin/scorebar-marker.png", png(20, 20)),
            ("../ignore.png", png(1, 1)),
        ] {
            archive.start_file(name, opts).unwrap();
            archive.write_all(&data).unwrap();
        }
        archive.finish().unwrap();
        let original = fs::read(&path).unwrap();
        let skin = Skin::load(&path).unwrap();
        assert_eq!(skin.name, "Local fixture");
        assert_eq!(skin.sprite_size("cursor"), Some(vec2(64., 64.)));
        assert_eq!(
            skin.slider_ball_colour,
            Some(Color32::from_rgb(90, 100, 110))
        );
        assert!(skin.has("sliderb-nd") && skin.has("sliderb-spec"));
        assert_eq!(skin.sprite_size("scorebar-bg"), Some(vec2(280., 30.)));
        assert_eq!(
            skin.frame("scorebar-colour", 17.0, "-"),
            "scorebar-colour-1"
        );
        assert!(skin.has("scorebar-marker"));
        assert_eq!(fs::read(&path).unwrap(), original);
        fs::remove_file(path).unwrap();
    }

    /// Files under their hash, as osu!lazer keeps them.
    fn stored(dir: &Path, files: &[(&str, char, Vec<u8>)]) -> (PathBuf, LinkedSkin) {
        let store = dir.join("files");
        let mut skin = LinkedSkin {
            name: "- WhiteCat (1.0) 『CK』".into(),
            store: store.clone(),
            files: BTreeMap::new(),
        };
        for (name, c, data) in files {
            let hash = c.to_string().repeat(64);
            let folder = store.join(&hash[..1]).join(&hash[..2]);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join(&hash), data).unwrap();
            skin.files.insert((*name).into(), hash);
        }
        let path = dir.join("0f8fad5b.lazerskin");
        fs::write(&path, skin.to_bytes().unwrap()).unwrap();
        (path, skin)
    }

    #[test]
    fn a_skin_kept_by_lazer_loads_from_its_store() {
        let dir = tempfile::tempdir().unwrap();
        let (path, _) = stored(
            dir.path(),
            &[
                ("skin.ini", 'a', fixture_ini().to_vec()),
                ("cursor@2x.png", 'b', png(128, 128)),
                ("Digits-1.png", 'c', png(30, 40)),
                ("normal-hitnormal.wav", 'd', b"RIFF".to_vec()),
            ],
        );
        assert_eq!(skin_name(&path), "- WhiteCat (1.0) 『CK』");
        let skin = Skin::load(&path).unwrap();
        assert!(skin.active);
        assert_eq!(skin.name, "Local fixture");
        assert_eq!(skin.sprite_size("cursor"), Some(vec2(64., 64.)));
        assert!(skin.has("digits-1"));
        // The original names come back in a copy.
        let copy = dir.path().join("copy.osk");
        crate::fragments::export_source(&path, &copy).unwrap();
        let mut archive = SkinArchive::open(&copy).unwrap();
        assert!(archive.files().any(|name| name == "Digits-1.png"));
        assert_eq!(archive.read("skin.ini", 1024).unwrap(), fixture_ini());
    }

    #[test]
    fn a_skin_that_left_lazer_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let (path, skin) = stored(
            dir.path(),
            &[
                ("skin.ini", 'a', fixture_ini().to_vec()),
                ("cursor.png", 'b', png(8, 8)),
            ],
        );
        // One file less: still playable, but no copy that would miss it.
        fs::remove_file(skin.store.join("b").join("bb").join("b".repeat(64))).unwrap();
        assert!(Skin::load(&path).unwrap().active);
        assert!(SkinArchive::open(&path).is_err());
        fs::remove_dir_all(&skin.store).unwrap();
        let error = Skin::load(&path).err().unwrap();
        assert_eq!(error, "Its files are no longer in osu!lazer.");
    }

    #[test]
    fn a_linked_skin_never_leaves_the_store() {
        let dir = tempfile::tempdir().unwrap();
        let (path, mut skin) = stored(dir.path(), &[("skin.ini", 'a', fixture_ini().to_vec())]);
        fs::write(dir.path().join("secret.png"), png(8, 8)).unwrap();
        skin.files
            .insert("cursor.png".into(), "../../secret.png".into());
        fs::write(&path, skin.to_bytes().unwrap()).unwrap();
        assert!(!Skin::load(&path).unwrap().has("cursor"));
    }

    #[test]
    fn legacy_assets_keep_proportions_with_reference_size_limits() {
        assert_eq!(
            legacy_sprite_size("hitcircle", vec2(512., 256.)),
            vec2(256., 128.)
        );
        assert_eq!(
            legacy_sprite_size("sliderfollowcircle-3", vec2(400., 400.)),
            vec2(384., 384.)
        );
        assert_eq!(
            legacy_sprite_size("cursor", vec2(150., 150.)),
            vec2(150., 150.)
        );
    }

    #[test]
    fn rejects_traversal_prefix_and_missing_source() {
        assert!(safe_name("../outside").is_none());
        assert!(safe_name("C:\\outside").is_none());
        assert!(safe_name("/outside").is_none());
        assert!(Skin::load(&temp_path("nonexistent.osk")).is_err());
    }

    #[test]
    fn optional_user_skin_fixture() {
        let Some(path) = std::env::var_os("RITSU_TEST_SKIN") else {
            return;
        };
        let skin = Skin::load(Path::new(&path)).unwrap();
        println!(
            "Resident {:.2} MiB",
            skin.resident_bytes() as f64 / 1048576.
        );
        assert!(skin.resident_bytes() <= MAX_RESIDENT);
        assert!(skin.has("hitcircle"));
        assert!(skin.has("cursor"));
        assert!(skin.active);
        assert!(!skin.sounds.is_empty());
        if let Some(&frames) = skin.animation_counts.get("followpoint") {
            let fps = skin.legacy_fps("followpoint", frames);
            for i in 0..frames {
                let name = skin.frame("followpoint", (i as f64 + 0.5) * 1000. / fps, "-");
                assert_eq!(name, format!("followpoint-{i}"));
                let size = skin.sprite_size(&name).unwrap();
                assert!(size.x <= 128. && size.y <= 64.);
            }
            println!("followpoints {frames} frames at {fps} fps");
        }
    }

    #[test]
    fn built_in_and_partial_skin_report_the_effective_palette_and_fallback() {
        let builtin = Skin::resolve(None, SkinOptions::default()).unwrap();
        assert_eq!(builtin.report().family, "Argon");
        assert_eq!(
            builtin.report().assets["hitcircle"].provider,
            Provider::Builtin
        );
        assert_eq!(
            builtin.combo_colour(None, true, 0),
            (None, Provider::Builtin)
        );

        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("skin.ini"), fixture_ini()).unwrap();
        fs::write(dir.path().join("Unknown.TXT"), b"keep this").unwrap();
        fs::write(
            dir.path().join("skininfo.json"),
            br#"{"ID":"fixture","InstantiationInfo":"osu.Game.Skinning.LegacySkin, osu.Game"}"#,
        )
        .unwrap();
        let skin = Skin::load(dir.path()).unwrap();
        assert_eq!(skin.report().id.as_deref(), Some("fixture"));
        assert_eq!(skin.report().family, "Legacy");
        assert_eq!(skin.report().manifests[0].files["Unknown.TXT"], 9);
        let mut archive = SkinArchive::open(dir.path()).unwrap();
        assert_eq!(
            archive.read_relative("unknown.txt", 9).unwrap().unwrap(),
            b"keep this"
        );
        assert_eq!(
            skin.combo_colour(Some([1, 2, 3]), true, 0),
            (Some(Color32::from_rgb(1, 2, 3)), Provider::Beatmap)
        );
        assert_eq!(
            skin.combo_colour(Some([1, 2, 3]), false, 0),
            (Some(Color32::from_rgb(200, 190, 180)), Provider::Legacy)
        );
    }

    #[test]
    fn beatmap_graphics_and_samples_are_independent_and_sequences_do_not_mix() {
        let base = tempfile::tempdir().unwrap();
        let map = tempfile::tempdir().unwrap();
        for index in 0..=65 {
            fs::write(base.path().join(format!("sliderb{index}.png")), png(2, 2)).unwrap();
        }
        fs::write(base.path().join("normal-hitnormal.ogg"), b"skin").unwrap();
        fs::write(map.path().join("normal-hitnormal.wav"), b"map").unwrap();
        fs::write(map.path().join("sliderb0.png"), png(3, 3)).unwrap();
        fs::write(map.path().join("sliderb2.png"), png(4, 4)).unwrap();
        let load = |graphics, sounds| {
            Skin::resolve(
                Some(base.path()),
                SkinOptions {
                    beatmap: Some(map.path()),
                    beatmap_graphics: graphics,
                    beatmap_sounds: sounds,
                    ..Default::default()
                },
            )
            .unwrap()
        };
        let skin = load(true, false);
        assert_eq!(skin.report().animations["sliderb"], 1);
        assert_eq!(skin.report().assets["sliderb0"].provider, Provider::Beatmap);
        assert!(!skin.has("sliderb1") && !skin.has("sliderb2"));
        assert_eq!(
            skin.sounds().next(),
            Some(("normal-hitnormal.ogg", b"skin".as_slice()))
        );
        let skin = load(false, true);
        assert_eq!(skin.report().animations["sliderb"], 66);
        assert_eq!(
            skin.sounds().next(),
            Some(("normal-hitnormal.wav", b"map".as_slice()))
        );
        fs::write(map.path().join("sliderb0.png"), b"invalid").unwrap();
        fs::write(map.path().join("sliderb.png"), png(7, 7)).unwrap();
        let skin = load(true, false);
        assert_eq!(skin.sprite_size("sliderb"), Some(vec2(7., 7.)));
        assert_eq!(skin.frame("sliderb", 200., ""), "sliderb");
        assert!(!skin.report().diagnostics.is_empty());
    }

    #[test]
    fn explicit_csharp_retouches_mask_replace_and_preserve_opaque_fields() {
        let dir = tempfile::tempdir().unwrap();
        let edits = tempfile::tempdir().unwrap();
        let path = edits.path().join("retouches.json");
        let raw=br##"{"Version":1,"ComboColours":["#123456"],"ShowApproachCircles":false,"Images":{"scorebar-colour":"images/strip-12ac@2x.png","cursor":"../no.png"},"Extra":{"future":true}}"##;
        fs::write(&path, raw).unwrap();
        fs::create_dir(edits.path().join("images")).unwrap();
        fs::write(edits.path().join("images/strip-12ac@2x.png"), png(30, 8)).unwrap();
        for name in [
            "scorebar-colour-0",
            "scorebar-colour-1",
            "cursor",
            "approachcircle",
        ] {
            fs::write(dir.path().join(format!("{name}.png")), png(4, 4)).unwrap();
        }
        let load = || {
            Skin::resolve(
                Some(dir.path()),
                SkinOptions {
                    retouches: Some(&path),
                    ..Default::default()
                },
            )
            .unwrap()
        };
        let skin = load();
        assert_eq!(skin.sprite_size("scorebar-colour"), Some(vec2(15., 4.)));
        assert!(!skin.has("scorebar-colour-0"));
        assert_eq!(skin.report().assets["approachcircle"].reason, "hidden");
        assert_eq!(skin.report().assets["cursor"].provider, Provider::Legacy);
        assert_eq!(
            skin.combo_colour(None, true, 0),
            (Some(Color32::from_rgb(18, 52, 86)), Provider::Retouch)
        );
        assert_eq!(fs::read(&path).unwrap(), raw);
        fs::write(&path, br#"{"Version":2,"ShowApproachCircles":false}"#).unwrap();
        let skin = load();
        assert_eq!(
            skin.report().assets["approachcircle"].provider,
            Provider::Legacy
        );
        assert_eq!(skin.report().animations["scorebar-colour"], 2);
        assert!(!skin.report().diagnostics.is_empty());
    }

    #[test]
    fn strict_export_inventory_rejects_aliases_and_unsafe_names() {
        for name in [
            "LPT1.png",
            "aux.wav",
            "NUL",
            "folder/../secret",
            "tail. ",
            "C:/path",
            "a|b",
        ] {
            assert!(safe_name(name).is_none());
        }
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("duplicates.osk");
        let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
        for name in ["Name.png", "name.PNG"] {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(b"opaque").unwrap();
        }
        zip.finish().unwrap();
        assert!(SkinArchive::open(&path).is_err());
    }
    #[test]
    fn warmup_limits_uploads_and_drawing_finishes_the_queue() {
        let dir = tempfile::tempdir().unwrap();
        for name in GRAPHICS {
            fs::write(dir.path().join(format!("{name}.png")), png(4, 4)).unwrap();
        }
        let mut client = crate::Client::default();
        client.set_skin(Some(dir.path())).unwrap();
        let count = client.game.skin.pending.len();
        assert!(count > 32);
        let ctx = Context::default();
        let before = crate::texture_loads();
        let bytes = crate::texture_bytes();
        assert!(!client.warm_gameplay(&ctx));
        assert_eq!(crate::texture_loads() - before, 32);
        assert_eq!(crate::texture_bytes() - bytes, 32 * 4 * 4 * 4);
        client.game.prepare(&ctx);
        assert!(client.warm_gameplay(&ctx));
        assert_eq!(crate::texture_loads() - before, count as u64);
        assert!(
            client
                .game
                .skin
                .sprites
                .values()
                .all(|s| s.texture.is_some())
        );
    }

    #[test]
    fn a_skin_gives_the_colour_and_the_digits_of_the_keys() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("skin.ini"),
            "[Colours]\nInputOverlayText: 78,70,67\n",
        )
        .unwrap();
        for digit in 0..10 {
            let name = format!("scoreentry-{digit}.png");
            fs::write(dir.path().join(name), png(8, 12)).unwrap();
        }
        let skin = Skin::load(dir.path()).unwrap();
        assert_eq!(skin.key_text, Some(Color32::from_rgb(78, 70, 67)));
        let count = skin.cached_number(NumberSlot::Key(0), "176", "scoreentry", 1.);
        assert_eq!(count.unwrap().size(), vec2(22., 12.));
        // Their names are letters, that a skin does not have.
        let name = skin.cached_number(NumberSlot::Key(0), "K1", "scoreentry", 1.);
        assert!(name.is_none());
    }

    #[test]
    fn pixel_budget_allows_one_oversized_sprite_and_defers_the_next() {
        let mut budget = UploadBudget::default();
        assert!(budget.reserve(4096 * 4096));
        assert!(!budget.reserve(1));
        let mut budget = UploadBudget::default();
        assert!(budget.reserve(1));
        assert!(!budget.reserve(2_097_152));
    }

    #[test]
    fn scorebar_edits_upload_only_the_replaced_image() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["scorebar-bg", "ranking-s-small", "inputoverlay-key"] {
            fs::write(dir.path().join(format!("{name}.png")), png(4, 4)).unwrap();
        }
        let mut skin = Skin::load(dir.path()).unwrap();
        assert_eq!(skin.resident_bytes(), 3 * 4 * 4 * 4);
        let ctx = Context::default();
        skin.prepare(&ctx);
        let before = crate::texture_loads();
        skin.replace_scorebar(image::RgbaImage::new(12, 6), 2)
            .unwrap();
        skin.prepare(&ctx);
        skin.prepare(&ctx);
        assert_eq!(crate::texture_loads(), before + 1);
        assert_eq!(skin.sprite_size("scorebar-bg"), Some(vec2(6., 3.)));
        assert_eq!(skin.resident_bytes(), 2 * 4 * 4 * 4 + 12 * 6 * 4);
        assert_eq!(
            skin.report().assets["scorebar-bg"].provider,
            Provider::Draft
        );
        assert!(
            skin.replace_scorebar(image::RgbaImage::new(1, 1), 0)
                .is_err()
        );
        assert_eq!(skin.sprite_size("scorebar-bg"), Some(vec2(6., 3.)));
    }
}
