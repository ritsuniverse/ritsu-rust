//! A draft stores the selected sprites, never paths back into another skin.
//! Snapshots and undo records share immutable PNG payloads.
use super::resolve::{has_variants, separator};
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::hash::{Hash, Hasher};

const COMPONENT_LIMIT: usize = 16 * 1024 * 1024;
const DRAFT_LIMIT: usize = 32 * 1024 * 1024;
pub(super) const SYMBOLS: &[&str] = &[
    "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "dot", "percent", "x", "comma",
];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash, Serialize, Deserialize)]
pub enum Component {
    HitCircle,
    Approach,
    Numbers,
    SliderBall,
    SliderFollow,
    SliderReverse,
    Spinner,
    Cursor,
    Trail,
    Scorebar,
    ScoreNumbers,
    ComboNumbers,
    Judgements,
    FollowPoints,
}
impl Component {
    pub const ALL: [Self; 14] = [
        Self::HitCircle,
        Self::Approach,
        Self::Numbers,
        Self::SliderBall,
        Self::SliderFollow,
        Self::SliderReverse,
        Self::Spinner,
        Self::Cursor,
        Self::Trail,
        Self::Scorebar,
        Self::ScoreNumbers,
        Self::ComboNumbers,
        Self::Judgements,
        Self::FollowPoints,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::HitCircle => "Hit circle",
            Self::Approach => "Approach circle",
            Self::Numbers => "Numbers",
            Self::SliderBall => "Slider ball",
            Self::SliderFollow => "Follow circle",
            Self::SliderReverse => "Reverse arrow",
            Self::Spinner => "Spinner",
            Self::Cursor => "Cursor",
            Self::Trail => "Trail",
            Self::Scorebar => "Scorebar",
            Self::ScoreNumbers => "Score numbers",
            Self::ComboNumbers => "Combo numbers",
            Self::Judgements => "Judgements",
            Self::FollowPoints => "Follow points",
        }
    }

    /// Layers assignable to individual PNGs. Fonts are selected as one unit.
    pub fn layers(self) -> &'static [&'static str] {
        match self {
            Self::HitCircle => &["hitcircle", "hitcircleoverlay"],
            Self::Approach => &["approachcircle"],
            Self::SliderBall => &["sliderb", "sliderb-nd", "sliderb-spec"],
            Self::SliderFollow => &["sliderfollowcircle"],
            Self::SliderReverse => &["reversearrow"],
            Self::Spinner => &[
                "spinner-background",
                "spinner-bottom",
                "spinner-glow",
                "spinner-circle",
                "spinner-middle2",
                "spinner-middle",
                "spinner-top",
                "spinner-approachcircle",
                "spinner-metre",
                "spinner-rpm",
                "spinner-spin",
                "spinner-clear",
            ],
            Self::Cursor => &["cursor", "cursormiddle"],
            Self::Trail => &["cursortrail"],
            Self::Scorebar => &[
                "scorebar-bg",
                "scorebar-colour",
                "scorebar-marker",
                "scorebar-ki",
                "scorebar-kidanger",
                "scorebar-kidanger2",
            ],
            Self::Judgements => &[
                "hit300", "hit300g", "hit300k", "hit100", "hit100k", "hit50", "hit0",
            ],
            Self::FollowPoints => &["followpoint"],
            Self::Numbers | Self::ScoreNumbers | Self::ComboNumbers => &[],
        }
    }
    fn font(self, skin: &mut Skin) -> Option<(&mut String, &mut f32)> {
        match self {
            Self::Numbers => Some((&mut skin.number_prefix, &mut skin.number_overlap)),
            Self::ComboNumbers => Some((&mut skin.combo_prefix, &mut skin.combo_overlap)),
            Self::ScoreNumbers => Some((&mut skin.score_prefix, &mut skin.score_overlap)),
            _ => None,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
struct Png {
    raw: Arc<[u8]>,
    digest: blake3::Hash,
}
impl Png {
    fn new(raw: Vec<u8>) -> Result<Self, String> {
        if raw.len() > COMPONENT_LIMIT || !raw.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err("Expected a PNG up to 16 MiB".into());
        }
        Ok(Self {
            digest: blake3::hash(&raw),
            raw: raw.into(),
        })
    }
}
impl std::fmt::Debug for Png {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.digest.fmt(f)
    }
}
impl Serialize for Png {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&STANDARD.encode(&self.raw))
    }
}
impl<'de> Deserialize<'de> for Png {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let text = std::borrow::Cow::<'de, str>::deserialize(d)?;
        if text.len() > COMPONENT_LIMIT.div_ceil(3) * 4 {
            return Err(D::Error::custom("PNG too large"));
        }
        Self::new(STANDARD.decode(text.as_bytes()).map_err(D::Error::custom)?)
            .map_err(D::Error::custom)
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Picture {
    pub(super) name: String,
    png: Png,
}
impl Picture {
    pub(super) fn bytes(&self) -> &[u8] {
        &self.png.raw
    }
    pub(super) fn density(&self) -> u32 {
        if self.name.to_ascii_lowercase().ends_with("@2x.png") {
            2
        } else {
            1
        }
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    // Suffix relative to the selected layer, e.g. "0" for sliderb0.
    pictures: BTreeMap<String, Picture>,
    fps: f64,
    overlap: f32,
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentData {
    component: Component,
    parts: BTreeMap<String, Arc<Part>>,
}

#[derive(Default, Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ComponentEdits(BTreeMap<Component, ComponentData>);

impl ComponentEdits {
    pub fn contains(&self, c: Component) -> bool {
        self.0.contains_key(&c)
    }
    pub(crate) fn set_overlap(&mut self, data: &ComponentData, value: f32) -> Result<(), String> {
        let mut next = data.clone();
        let numbers = next.parts.get_mut("numbers").ok_or("Choose a font first")?;
        Arc::make_mut(numbers).overlap = value;
        self.apply(&next)
    }

    pub fn reset_layer(&mut self, c: Component, layer: &str) {
        if let Some(data) = self.0.get_mut(&c) {
            data.parts.remove(layer);
            if data.parts.is_empty() {
                self.0.remove(&c);
            }
        }
    }
    pub fn reset(&mut self, c: Component) {
        self.0.remove(&c);
    }
    pub fn draft(&self, c: Component) -> Option<ComponentData> {
        self.0.get(&c).cloned()
    }
    pub fn matches(&self, data: &ComponentData) -> bool {
        self.0
            .get(&data.component)
            .is_some_and(|d| data.parts.iter().all(|(k, p)| d.parts.get(k) == Some(p)))
    }
    pub fn fingerprint(&self, c: Component) -> Option<u64> {
        self.0.get(&c).map(ComponentData::fingerprint)
    }
    pub fn apply(&mut self, data: &ComponentData) -> Result<(), String> {
        let mut next = self.clone();
        let value = self
            .0
            .get(&data.component)
            .map_or_else(|| data.clone(), |base| base.merged(data));
        next.0.insert(data.component, value);
        next.validate()?;
        *self = next;
        Ok(())
    }

    pub fn validate(&self) -> Result<(), String> {
        let mut total = 0;
        let mut files = 0;
        for (&c, data) in &self.0 {
            if data.component != c || data.parts.is_empty() || data.bytes() > COMPONENT_LIMIT {
                return Err("Invalid or oversized skin component".into());
            }
            total += data.bytes();
            for (layer, part) in &data.parts {
                files += part.pictures.len();
                if files > MAX_FILES || total > DRAFT_LIMIT {
                    return Err("Copied components exceed 4096 files or 32 MiB".into());
                }
                let font = c.layers().is_empty();
                if !(if font {
                    layer == "numbers"
                } else {
                    c.layers().contains(&layer.as_str())
                }) || part.pictures.is_empty()
                    || !(1.0..=120.0).contains(&part.fps)
                    || !(-128.0..=128.0).contains(&part.overlap)
                {
                    return Err("Invalid skin component layer".into());
                }
                for (suffix, picture) in &part.pictures {
                    if !valid_suffix(layer, suffix)
                        || safe_name(&picture.name).is_none()
                        || !picture.name.to_ascii_lowercase().ends_with(".png")
                    {
                        return Err("Invalid component image".into());
                    }
                }
            }
        }
        Ok(())
    }

    /// Legacy files share a single namespace. Replace only the selected layers,
    /// including every obsolete density, animation frame and combo variant.
    pub(crate) fn bake(
        &self,
        prefix: &str,
        files: &mut BTreeMap<String, Vec<u8>>,
        ini: &mut Vec<u8>,
    ) -> Result<(), String> {
        self.validate()?;
        let mut base = Skin {
            number_prefix: "default".into(),
            score_prefix: "score".into(),
            combo_prefix: "score".into(),
            ..Default::default()
        };
        base.parse_ini(std::str::from_utf8(ini).map_err(|_| "Invalid skin.ini")?);
        let mut settings = BTreeMap::new();
        let root = prefix.to_lowercase();
        let mut added = BTreeMap::new();
        for (&component, data) in &self.0 {
            for (layer, part) in &data.parts {
                let key = if let Some((old, _)) = component.font(&mut base) {
                    // Combo and score commonly share a prefix. Give this font its
                    // own namespace and keep fallback glyphs from the original.
                    let field = match component {
                        Component::Numbers => "HitCircle",
                        Component::ScoreNumbers => "Score",
                        Component::ComboNumbers => "Combo",
                        _ => unreachable!(),
                    };
                    let key = (1..=MAX_FILES + 1)
                        .map(|id| format!("ritsu-{}-{id}", field.to_lowercase()))
                        .find(|key| {
                            let start = format!("{root}{key}-");
                            !files
                                .keys()
                                .any(|name| name.to_lowercase().starts_with(&start))
                        })
                        .ok_or("No unused font prefix")?;
                    settings.insert(format!("{field}Prefix"), key.clone());
                    settings.insert(format!("{field}Overlap"), part.overlap.to_string());
                    for symbol in SYMBOLS {
                        if part.pictures.contains_key(&format!("-{symbol}")) {
                            continue;
                        }
                        for scale in ["", "@2x"] {
                            let original = format!("{root}{old}-{symbol}{scale}.png");
                            if let Some((_, bytes)) = files
                                .iter()
                                .find(|(path, _)| path.to_lowercase() == original)
                            {
                                added.insert(
                                    format!("{prefix}{key}-{symbol}{scale}.png"),
                                    bytes.clone(),
                                );
                            }
                        }
                    }
                    key
                } else {
                    let start = format!("{root}{layer}");
                    files.retain(|name, _| {
                        let name = name.to_lowercase();
                        !name
                            .strip_prefix(&start)
                            .and_then(|s| s.strip_suffix(".png"))
                            .is_some_and(|s| {
                                valid_suffix(layer, s.strip_suffix("@2x").unwrap_or(s))
                            })
                    });
                    layer.clone()
                };
                for (suffix, pic) in &part.pictures {
                    resolve::decode(pic.bytes())?;
                    let scale = if pic.density() == 2 { "@2x" } else { "" };
                    added.insert(
                        format!("{prefix}{key}{suffix}{scale}.png"),
                        pic.bytes().to_vec(),
                    );
                }
            }
        }
        files.extend(added);
        if !settings.is_empty() {
            write_settings(ini, "Fonts", settings)?;
        }
        Ok(())
    }

    pub(super) fn prepare(&self, skin: &mut Skin) -> Result<BTreeMap<String, Picture>, String> {
        self.validate()?;
        let mut copied = BTreeMap::new();
        for (&c, data) in &self.0 {
            for (layer, part) in &data.parts {
                let key = if let Some((prefix, overlap)) = c.font(skin) {
                    // Score and combo often share a prefix. A private key keeps
                    // them independent, including fallback for missing glyphs.
                    let key = format!(":{c:?}");
                    let old = std::mem::replace(prefix, key.clone());
                    *overlap = part.overlap;
                    for symbol in SYMBOLS {
                        skin.font_fallback
                            .insert(format!("{key}-{symbol}"), format!("{old}-{symbol}"));
                    }
                    key
                } else {
                    if separator(layer).is_some() {
                        skin.component_fps.insert(layer.clone(), part.fps);
                    }
                    layer.clone()
                };
                for (suffix, picture) in &part.pictures {
                    copied.insert(format!("{key}{suffix}"), picture.clone());
                }
            }
        }
        Ok(copied)
    }
}

/// Replaces these lines of a section. An empty value only removes the line.
pub(crate) fn write_settings(
    ini: &mut Vec<u8>,
    section: &str,
    settings: BTreeMap<String, String>,
) -> Result<(), String> {
    let source = std::str::from_utf8(ini).map_err(|_| "Invalid skin.ini")?;
    let eol = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut output = String::new();
    let mut fonts = false;
    let mut found = false;
    let append = |out: &mut String| {
        if !out.ends_with('\n') {
            out.push_str(eol);
        }
        for (k, v) in settings.iter().filter(|(_, v)| !v.is_empty()) {
            out.push_str(&format!("{k}: {v}{eol}"));
        }
    };
    for line in source.split_inclusive('\n') {
        let body = line.trim_start_matches('\u{feff}').trim();
        if body.starts_with('[') && body.ends_with(']') {
            if fonts {
                append(&mut output);
            }
            fonts = body.eq_ignore_ascii_case(&format!("[{section}]"));
            if fonts && found {
                return Err(format!("Multiple [{section}] sections in skin.ini"));
            }
            found |= fonts;
        }
        if fonts
            && let Some((key, _)) = body.split_once(':')
            && settings.keys().any(|k| key.trim().eq_ignore_ascii_case(k))
        {
            continue;
        }
        output.push_str(line);
    }
    if !found {
        output.push_str(&format!("{eol}[{section}]{eol}"));
    }
    if fonts || !found {
        append(&mut output);
    }
    *ini = output.into_bytes();
    Ok(())
}

fn valid_suffix(layer: &str, suffix: &str) -> bool {
    if layer == "numbers" {
        return suffix
            .strip_prefix('-')
            .is_some_and(|s| SYMBOLS.contains(&s));
    }
    if suffix.is_empty() {
        return true;
    }
    if let Some(sep) = separator(layer) {
        return suffix
            .strip_prefix(sep)
            .and_then(|v| v.parse::<usize>().ok())
            .is_some_and(|n| n < MAX_FILES && format!("{sep}{n}") == suffix);
    }
    has_variants(layer) && matches!(suffix.as_bytes(), [b'1'..=b'8'])
}
impl ComponentData {
    pub(crate) fn overlap(&self) -> Option<f32> {
        self.parts.get("numbers").map(|part| part.overlap)
    }

    pub fn has_layer(&self, layer: &str) -> bool {
        self.parts.contains_key(layer)
    }
    /// Name of the image that was chosen for a layer.
    pub(crate) fn file(&self, layer: &str) -> Option<String> {
        let pictures = &self.parts.get(layer)?.pictures;
        pictures.values().next().map(|picture| picture.name.clone())
    }
    pub fn component(&self) -> Component {
        self.component
    }
    pub fn layers(&self) -> Vec<String> {
        self.parts.keys().cloned().collect()
    }
    pub fn files(&self) -> Vec<String> {
        self.parts
            .values()
            .flat_map(|p| p.pictures.values().map(|pic| pic.name.clone()))
            .collect()
    }
    pub fn bytes(&self) -> usize {
        self.parts
            .values()
            .flat_map(|p| p.pictures.values())
            .map(|p| p.bytes().len())
            .sum()
    }
    pub fn fingerprint(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.component.hash(&mut h);
        for (layer, part) in &self.parts {
            layer.hash(&mut h);
            part.fps.to_bits().hash(&mut h);
            part.overlap.to_bits().hash(&mut h);
            for (suffix, pic) in &part.pictures {
                suffix.hash(&mut h);
                pic.png.digest.as_bytes().hash(&mut h);
                pic.density().hash(&mut h);
            }
        }
        h.finish()
    }
    pub fn merged(&self, draft: &ComponentData) -> Self {
        let mut result = self.clone();
        if self.component == draft.component {
            result.parts.extend(draft.parts.clone());
        }
        result
    }
    pub fn select(&self, layers: &[String]) -> Result<Self, String> {
        let mut result = self.clone();
        result.parts.retain(|name, _| layers.contains(name));
        if result.parts.is_empty() {
            return Err("Select at least one layer".into());
        }
        Ok(result)
    }
    pub fn from_png(path: &Path, component: Component, layer: &str) -> Result<Self, String> {
        if !component.layers().contains(&layer) {
            return Err("Choose an image layer".into());
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("Invalid PNG name")?
            .to_owned();
        if !name.to_ascii_lowercase().ends_with(".png") || safe_name(&name).is_none() {
            return Err("Expected a PNG file".into());
        }
        let meta = path.symlink_metadata().map_err(|e| e.to_string())?;
        if archive::linked(&meta) || !meta.is_file() || meta.len() > MAX_ASSET {
            return Err("Invalid or oversized PNG".into());
        }
        let mut raw = Vec::new();
        File::open(path)
            .map_err(|e| e.to_string())?
            .take(MAX_ASSET + 1)
            .read_to_end(&mut raw)
            .map_err(|e| e.to_string())?;
        let png = Png::new(raw)?;
        resolve::decode(&png.raw)?;
        let part = Part {
            pictures: BTreeMap::from([(String::new(), Picture { name, png })]),
            fps: 60.,
            overlap: 0.,
        };
        Ok(Self {
            component,
            parts: BTreeMap::from([(layer.into(), Arc::new(part))]),
        })
    }

    pub fn read(path: &Path, component: Component) -> Result<Self, String> {
        let mut source = SkinArchive::inventory(path, true)?;
        let mut donor = Skin {
            number_prefix: "default".into(),
            number_overlap: -2.,
            score_prefix: "score".into(),
            combo_prefix: "score".into(),
            animation_fps: 60.,
            ..Default::default()
        };
        if let Some(ini) = source.read_relative("skin.ini", 256 * 1024)? {
            donor.parse_ini(&String::from_utf8_lossy(&ini));
        }
        let mut parts = BTreeMap::new();
        let mut remaining = COMPONENT_LIMIT;
        let mut decoded = MAX_DECODED;
        let mut read = |name: &str| -> Result<Option<Picture>, String> {
            for density in ["@2x", ""] {
                let key = format!("{name}{density}.png");
                let Some(original) = source.original(&key).map(str::to_owned) else {
                    continue;
                };
                let raw = source.read(&original, remaining as u64)?;
                remaining -= raw.len();
                let png = Png::new(raw)?;
                let image = resolve::decode(&png.raw)?;
                decoded = decoded
                    .checked_sub(image.len())
                    .ok_or("Component exceeds 96 MiB decoded")?;
                return Ok(Some(Picture {
                    name: original,
                    png,
                }));
            }
            Ok(None)
        };

        if let Some((prefix, overlap)) = component.font(&mut donor) {
            let mut pictures = BTreeMap::new();
            for symbol in SYMBOLS {
                if let Some(pic) = read(&format!("{prefix}-{symbol}"))? {
                    pictures.insert(format!("-{symbol}"), pic);
                }
            }
            if !pictures.is_empty() {
                parts.insert(
                    "numbers".into(),
                    Arc::new(Part {
                        pictures,
                        overlap: *overlap,
                        fps: 60.,
                    }),
                );
            }
        }
        for &layer in component.layers() {
            let mut pictures = BTreeMap::new();
            if let Some(sep) = separator(layer) {
                for i in 0..MAX_FILES {
                    let Some(pic) = read(&format!("{layer}{sep}{i}"))? else {
                        break;
                    };
                    pictures.insert(format!("{sep}{i}"), pic);
                }
            }
            if pictures.is_empty()
                && let Some(pic) = read(layer)?
            {
                pictures.insert(String::new(), pic);
            }
            if has_variants(layer) {
                for i in 1..=8 {
                    if let Some(pic) = read(&format!("{layer}{i}"))? {
                        pictures.insert(i.to_string(), pic);
                    }
                }
            }
            if !pictures.is_empty() {
                let fps = if separator(layer).is_some() {
                    donor.animation_fps
                } else {
                    60.
                };
                parts.insert(
                    layer.to_owned(),
                    Arc::new(Part {
                        pictures,
                        fps,
                        overlap: 0.,
                    }),
                );
            }
        }
        if parts.is_empty() {
            return Err(format!("No {} images", component.label()));
        }
        Ok(Self { component, parts })
    }

    pub fn thumbnail(&self) -> Option<ColorImage> {
        self.preview(96)
    }

    // Register the layers at their common centre, then fit their visible bounds.
    // Avoid allocating a composite canvas at the original (potentially HD) size.
    pub fn preview(&self, size: u32) -> Option<ColorImage> {
        let size = size.clamp(1, 512);
        let cursor = matches!(self.component, Component::Cursor | Component::Trail);
        let mut min = Vec2::splat(f32::INFINITY);
        let mut max = -min;
        let mut images = Vec::new();
        let layers = if self.component.layers().is_empty() {
            &["numbers"][..]
        } else {
            self.component.layers()
        };
        let mut budget = MAX_DECODED;
        for layer in layers {
            // Fixed playfield overlays (clear, RPM, metre) are not rotating parts.
            if self.component == Component::Spinner
                && matches!(
                    *layer,
                    "spinner-metre" | "spinner-rpm" | "spinner-clear" | "spinner-spin"
                )
            {
                continue;
            }
            // The one that is seen the most stands for all of them.
            if self.component == Component::Judgements
                && *layer != "hit100"
                && (self.parts.contains_key("hit100") || !images.is_empty())
            {
                continue;
            }
            let Some(part) = self.parts.get(*layer) else {
                continue;
            };
            let pic = part
                .pictures
                .get("-1")
                .filter(|_| *layer == "numbers")
                .or_else(|| part.pictures.values().next())?;
            let img = resolve::decode(pic.bytes()).ok()?;
            budget = budget.checked_sub(img.len())?;
            let density = pic.density() as f32;
            let center = vec2(img.width() as f32, img.height() as f32) * 0.5;
            let threshold = if cursor {
                img.pixels().map(|p| p[3]).max()? / 2
            } else {
                0
            };
            for (x, y, p) in img.enumerate_pixels() {
                if p[3] <= threshold {
                    continue;
                }
                let pos = vec2(x as f32, y as f32) - center;
                min = min.min(pos / density);
                max = max.max((pos + Vec2::splat(1.)) / density);
            }
            images.push((img, density, center));
        }
        if !min.is_finite() {
            return None;
        }
        let bounds = max - min;
        let mut scale = size as f32 / bounds.x.max(bounds.y);
        if cursor {
            scale = scale.min(64. / bounds.x.max(bounds.y)).min(1.) * size as f32 / 96.;
        }
        let mut output = image::RgbaImage::new(size, size);
        let origin = Vec2::splat(size as f32 * 0.5) - (min + max) * 0.5 * scale;
        for (img, density, center) in images {
            // Sample only the destination viewport even for sparse images.
            for (x, y, p) in output.enumerate_pixels_mut() {
                let src =
                    (vec2(x as f32 + 0.5, y as f32 + 0.5) - origin) * density / scale + center;
                if src.x >= 0.
                    && src.y >= 0.
                    && let Some(pixel) = img.get_pixel_checked(src.x as u32, src.y as u32)
                {
                    image::Pixel::blend(p, pixel);
                }
            }
        }
        Some(sprite_image(&output))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    fn png(side: u32) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        image::RgbaImage::from_pixel(side, side, image::Rgba([255, 0, 0, 255]))
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        bytes.into_inner()
    }
    #[test]
    fn font_overlap_previews_persists_and_resets() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("score-1.png"), png(9)).unwrap();
        let font = ComponentData::read(dir.path(), Component::ComboNumbers).unwrap();
        let mut edits = ComponentEdits::default();
        edits.set_overlap(&font, 7.).unwrap();
        let mut restored: ComponentEdits =
            serde_json::from_slice(&serde_json::to_vec(&edits).unwrap()).unwrap();
        assert!(restored.set_overlap(&font, f32::NAN).is_err());
        let preview = Skin::resolve(
            Some(dir.path()),
            SkinOptions {
                components: Some(&restored),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(preview.combo_overlap, 7.);
        assert_eq!(preview.score_overlap, 0.);
        restored.reset(Component::ComboNumbers);
        assert_eq!(restored, ComponentEdits::default());
        assert_eq!(font.overlap(), Some(0.));
    }

    #[test]
    fn invalid_layer_does_not_change_draft() {
        let donor = tempfile::tempdir().unwrap();
        fs::write(donor.path().join("cursor.png"), png(9)).unwrap();
        let mut data = ComponentData::read(donor.path(), Component::Cursor).unwrap();
        let mut edits = ComponentEdits::default();
        edits.apply(&data).unwrap();
        let original = edits.clone();
        let part = data.parts.remove("cursor").unwrap();
        data.parts.insert("../hitcircle".into(), part);
        assert!(edits.apply(&data).is_err());
        assert_eq!(edits, original);
        assert!(data.select(&[]).is_err());
    }
    #[test]
    fn copied_layers_survive_donor_removal_and_reset() {
        let base = tempfile::tempdir().unwrap();
        let donor = tempfile::tempdir().unwrap();
        let original = png(7);
        fs::write(base.path().join("hitcircle.png"), &original).unwrap();
        fs::write(donor.path().join("hitcircle.png"), png(9)).unwrap();
        fs::write(donor.path().join("hitcircleoverlay@2x.png"), png(20)).unwrap();
        let data = ComponentData::read(donor.path(), Component::HitCircle).unwrap();
        assert_eq!(data.thumbnail().unwrap().size, [96, 96]);
        let partial = data.select(&["hitcircleoverlay".into()]).unwrap();
        let mut edits = ComponentEdits::default();
        edits.apply(&partial).unwrap();
        assert!(edits.matches(&partial));
        let snapshot = edits.clone();
        let one = ComponentData::from_png(
            &donor.path().join("hitcircle.png"),
            Component::HitCircle,
            "hitcircle",
        )
        .unwrap();
        edits.apply(&one).unwrap();
        assert!(edits.matches(&data));
        assert!(!snapshot.matches(&data));
        donor.close().unwrap();
        let restored: ComponentEdits =
            serde_json::from_slice(&serde_json::to_vec(&snapshot).unwrap()).unwrap();
        let options = SkinOptions {
            components: Some(&restored),
            ..Default::default()
        };
        let skin = Skin::resolve(Some(base.path()), options).unwrap();
        assert_eq!(skin.report.assets["hitcircle"].provider, Provider::Legacy);
        assert_eq!(skin.report.assets["hitcircleoverlay"].density, 2);
        assert_eq!(
            skin.report.assets["hitcircleoverlay"].provider,
            Provider::Draft
        );
        assert!(
            Skin::resolve(None, options)
                .unwrap()
                .has("hitcircleoverlay")
        );
        assert_eq!(
            fs::read(base.path().join("hitcircle.png")).unwrap(),
            original
        );
        edits.reset(Component::HitCircle);
        assert_eq!(edits, ComponentEdits::default());
    }

    #[test]
    fn archive_copies_contiguous_frames_and_independent_score_font() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("donor.osk");
        let mut archive = zip::ZipWriter::new(File::create(&path).unwrap());
        for (name,data) in [
            ("skin.ini",b"[General]\nAnimationFramerate: 5\n[Fonts]\nScorePrefix: Fonts/Big\nScoreOverlap: 6".to_vec()),
            ("sliderb0.png",png(12)),("sliderb1.png",png(14)),("sliderb3.png",png(16)),
            ("fonts/big-1@2x.png",png(36)),
        ]{
            archive.start_file(format!("nested/{name}"),zip::write::SimpleFileOptions::default()).unwrap();
            archive.write_all(&data).unwrap();
        }
        archive.finish().unwrap();
        let mut edits = ComponentEdits::default();
        for c in [Component::ScoreNumbers, Component::SliderBall] {
            edits
                .apply(&ComponentData::read(&path, c).unwrap())
                .unwrap();
        }
        fs::remove_file(path).unwrap();
        for n in 1..=2 {
            fs::write(dir.path().join(format!("score-{n}.png")), png(8)).unwrap();
        }
        let skin = Skin::resolve(
            Some(dir.path()),
            SkinOptions {
                components: Some(&edits),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(skin.frame("sliderb", 100., ""), "sliderb0");
        assert_eq!(skin.frame("sliderb", 210., ""), "sliderb1");
        assert!(!skin.has("sliderb3"));
        assert_eq!(skin.score_overlap, 6.);
        assert_ne!(skin.score_prefix, skin.combo_prefix);
        assert_eq!(
            skin.report.assets[&format!("{}-1", skin.score_prefix)].density,
            2
        );
        assert_eq!(
            skin.report.assets[&format!("{}-2", skin.score_prefix)].provider,
            Provider::Legacy
        );
        assert_eq!(skin.report.assets["score-1"].provider, Provider::Legacy);
    }
}
