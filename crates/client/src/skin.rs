use egui::{Color32, ColorImage, Context, Pos2, Rect, TextureHandle, TextureOptions, Vec2, vec2};
use ritsu_framework::render::Painter;
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

const MAX_FILES: usize = 4096;
const MAX_ARCHIVE: u64 = 512 * 1024 * 1024;
const MAX_ASSET: u64 = 16 * 1024 * 1024;
const MAX_TOTAL: usize = 96 * 1024 * 1024;
const MAX_DECODED: usize = 96 * 1024 * 1024;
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
    pub cursor_expand: bool,
    pub cursor_centre: bool,
    pub cursor_rotate: bool,
    pub cursor_trail_rotate: bool,
    pub overlay_above_number: bool,
    pub number_prefix: String,
    pub number_overlap: f32,
    pub score_prefix: String,
    pub score_overlap: f32,
    pub combo_prefix: String,
    pub combo_overlap: f32,
    animation_fps: f64,
    sprites: HashMap<String, Sprite>,
    variants: HashMap<String, Vec<String>>,
    animation_counts: HashMap<String, usize>,
    sounds: BTreeMap<String, Vec<u8>>,
    pub active: bool,
}

struct Sprite {
    logical_size: Vec2,
    image: Option<ColorImage>,
    texture: Option<TextureHandle>,
}

impl Skin {
    pub fn load(path: &Path) -> Result<Self, String> {
        let mut source = Source::open(path)?;
        let mut skin = Self {
            name: path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Local skin")
                .to_owned(),
            cursor_expand: true,
            cursor_centre: true,
            cursor_rotate: true,
            cursor_trail_rotate: true,
            overlay_above_number: true,
            number_prefix: "default".into(),
            number_overlap: -2.0,
            score_prefix: "score".into(),
            combo_prefix: "score".into(),
            animation_fps: 60.0,
            active: true,
            ..Default::default()
        };
        if let Some(ini) = source.read("skin.ini", 256 * 1024)? {
            skin.parse_ini(&String::from_utf8_lossy(&ini));
        }

        let mut names: Vec<String> = GRAPHICS.iter().map(|name| (*name).into()).collect();
        for base in [
            "hitcircle",
            "hitcircleoverlay",
            "approachcircle",
            "sliderstartcircle",
            "sliderstartcircleoverlay",
            "sliderendcircle",
            "sliderendcircleoverlay",
        ] {
            for i in 1..=8 {
                names.push(format!("{base}{i}"));
            }
        }
        // Common animated legacy assets use a numeric frame suffix.
        for i in 0..=63 {
            names.push(format!("sliderb{i}"));
            for base in [
                "hit0",
                "hit50",
                "hit100",
                "hit300",
                "sliderscorepoint",
                "followpoint",
                "scorebar-colour",
                "sliderfollowcircle",
            ] {
                names.push(format!("{base}-{i}"));
            }
        }
        for prefix in [&skin.number_prefix, &skin.score_prefix, &skin.combo_prefix] {
            for digit in 0..=9 {
                names.push(format!("{prefix}-{digit}"));
            }
            for symbol in ["dot", "percent", "x", "comma"] {
                names.push(format!("{prefix}-{symbol}"));
            }
        }
        names.sort();
        names.dedup();

        let mut decoded = 0usize;
        for name in names {
            for (file, density) in [
                (format!("{name}@2x.png"), 2.0),
                (format!("{name}.png"), 1.0),
            ] {
                if let Some(data) = source.read(&file, MAX_ASSET)? {
                    let mut reader = image::ImageReader::new(Cursor::new(&data))
                        .with_guessed_format()
                        .map_err(|e| format!("Skin image {file}: {e}"))?;
                    let mut limits = image::Limits::default();
                    limits.max_image_width = Some(4096);
                    limits.max_image_height = Some(4096);
                    limits.max_alloc = Some(64 * 1024 * 1024);
                    reader.limits(limits);
                    let image = reader
                        .decode()
                        .map_err(|e| format!("Skin image {file}: {e}"))?
                        .into_rgba8();
                    let size = [image.width() as usize, image.height() as usize];
                    decoded += image.len();
                    if decoded > MAX_DECODED {
                        return Err("The skin exceeds the decoded texture budget (96 MiB).".into());
                    }
                    skin.sprites.insert(
                        name.clone(),
                        Sprite {
                            logical_size: legacy_sprite_size(
                                &name,
                                vec2(size[0] as f32, size[1] as f32) / density,
                            ),
                            image: Some(ColorImage::from_rgba_unmultiplied(size, image.as_raw())),
                            texture: None,
                        },
                    );
                    break;
                }
            }
        }
        // Resolve fallback slots once per loaded skin, not once per visible object per frame.
        for &base in GRAPHICS {
            let available: Vec<_> = (1..=8)
                .map(|i| format!("{base}{i}"))
                .filter(|key| skin.has(key))
                .collect();
            if !available.is_empty() {
                let count = if skin.combos.is_empty() {
                    8
                } else {
                    skin.combos.len()
                };
                let slots = (0..count)
                    .map(|i| {
                        let name = format!("{base}{}", i + 1);
                        if skin.has(&name) {
                            name
                        } else {
                            available[i % available.len()].clone()
                        }
                    })
                    .collect();
                skin.variants.insert(base.into(), slots);
            }
        }
        for (base, separator) in [
            ("sliderb", ""),
            ("sliderfollowcircle", "-"),
            ("sliderscorepoint", "-"),
            ("scorebar-colour", "-"),
            ("followpoint", "-"),
            ("hit0", "-"),
            ("hit50", "-"),
            ("hit100", "-"),
            ("hit300", "-"),
        ] {
            let count = (0..64)
                .take_while(|i| skin.has(&format!("{base}{separator}{i}")))
                .count();
            if count > 0 {
                skin.animation_counts.insert(base.to_owned(), count);
            }
        }
        for bank in ["normal", "soft", "drum"] {
            for sample in [
                "hitnormal",
                "hitclap",
                "hitwhistle",
                "hitfinish",
                "slidertick",
                "sliderslide",
                "sliderwhistle",
            ] {
                for ext in ["wav", "ogg", "mp3"] {
                    let name = format!("{bank}-{sample}.{ext}");
                    if let Some(data) = source.read(&name, MAX_ASSET)? {
                        skin.sounds.insert(name, data);
                    }
                }
            }
        }
        for base in ["combobreak", "failsound", "spinnerbonus", "spinnerspin"] {
            for ext in ["wav", "ogg", "mp3"] {
                let name = format!("{base}.{ext}");
                if let Some(data) = source.read(&name, MAX_ASSET)? {
                    skin.sounds.insert(name, data);
                }
            }
        }
        if skin.sprites.is_empty() && skin.sounds.is_empty() {
            return Err("No supported gameplay images or sounds were found in this skin.".into());
        }
        Ok(skin)
    }

    fn parse_ini(&mut self, text: &str) {
        let mut colors = BTreeMap::new();
        let mut section = String::new();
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
                        self.animation_fps = value.clamp(1.0, 120.0);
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
        for (name, sprite) in &mut self.sprites {
            if let Some(image) = sprite.image.take() {
                sprite.texture = Some(crate::load_texture(
                    ctx,
                    format!("skin/{name}"),
                    image,
                    TextureOptions::LINEAR,
                ));
            }
        }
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
    pub fn frame(&self, base: &str, elapsed: f64, separator: &str) -> String {
        let count = self.animation_counts.get(base).copied().unwrap_or(0);
        if count == 0 {
            return base.to_owned();
        }
        let index = (elapsed.max(0.) * self.animation_fps / 1000.0) as usize;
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
        self.draw_number(
            painter,
            &number.to_string(),
            &self.number_prefix,
            self.number_overlap,
            center,
            scale,
            opacity,
            egui::Align2::CENTER_CENTER,
        )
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
        let names: Vec<_> = number
            .chars()
            .map(|digit| {
                format!(
                    "{prefix}-{}",
                    match digit {
                        '.' => "dot".into(),
                        ',' => "comma".into(),
                        '%' => "percent".into(),
                        'x' => "x".into(),
                        other => other.to_string(),
                    }
                )
            })
            .collect();
        let mut sizes = names
            .iter()
            .map(|name| self.sprite_size(name))
            .collect::<Option<Vec<_>>>()?;
        // LegacySpriteText fixes numeric advances to glyph 5, except punctuation.
        if fixed_digits && let Some(reference) = self.sprite_size(&format!("{prefix}-5")) {
            for (ch, size) in number.chars().zip(&mut sizes) {
                if ch.is_ascii_digit() {
                    size.x = reference.x;
                }
            }
        }
        let width = sizes.iter().map(|size| size.x).sum::<f32>()
            - overlap * (names.len().saturating_sub(1)) as f32;
        let height = sizes.iter().map(|size| size.y).fold(0., f32::max);
        if width <= 0. || height <= 0. {
            return None;
        }
        let overlap = overlap * scale;
        let bound = align.anchor_size(anchor, vec2(width, height) * scale);
        let mut x = bound.left();
        for (name, size) in names.iter().zip(sizes) {
            let w = size.x * scale;
            self.draw(
                painter,
                name,
                Pos2::new(x + w * 0.5, bound.center().y),
                scale,
                Color32::WHITE.gamma_multiply(opacity),
            );
            x += w - overlap;
        }
        Some(bound)
    }
}

fn legacy_sprite_size(name: &str, size: Vec2) -> Vec2 {
    let maximum = if name.starts_with("sliderb") || name.starts_with("sliderfollowcircle") {
        vec2(384., 384.)
    } else if name.starts_with("sliderscorepoint") {
        vec2(128., 128.)
    } else if name.starts_with("followpoint") {
        vec2(128., 64.)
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

fn safe_name(value: &str) -> Option<String> {
    let value = value.replace('\\', "/").to_ascii_lowercase();
    if value.starts_with('/')
        || value.contains(':')
        || value
            .split('/')
            .any(|prefix| prefix == ".." || prefix == "." || prefix.is_empty())
    {
        return None;
    }
    Some(value)
}

enum Entry {
    File(PathBuf),
    Zip(usize),
}
struct Source {
    entries: HashMap<String, Entry>,
    archive: Option<zip::ZipArchive<File>>,
    read_bytes: usize,
}

impl Source {
    fn open(path: &Path) -> Result<Self, String> {
        let mut source = Self {
            entries: HashMap::new(),
            archive: None,
            read_bytes: 0,
        };
        if path.is_dir() {
            source.scan_dir(path, path, 0)?;
        } else {
            let file = File::open(path).map_err(|e| format!("Cannot open skin: {e}"))?;
            if file.metadata().map_err(|e| e.to_string())?.len() > MAX_ARCHIVE {
                return Err("Skin archive exceeds 512 MiB.".into());
            }
            let archive =
                zip::ZipArchive::new(file).map_err(|e| format!("Cannot read .osk: {e}"))?;
            if archive.len() > MAX_FILES {
                return Err("Skin archive has too many files.".into());
            }
            for i in 0..archive.len() {
                let file = archive
                    .by_index_data(i)
                    .map_err(|e| format!("Skin archive: {e}"))?;
                if !file.is_file() || file.enclosed_name().is_none() {
                    continue;
                }
                if let Ok(name) = file.name()
                    && let Some(name) = safe_name(&name)
                {
                    source.entries.entry(name).or_insert(Entry::Zip(i));
                }
            }
            source.archive = Some(archive);
        }
        // Support a single enclosing folder, as often found in zipped skins.
        if !source.entries.contains_key("skin.ini") {
            let roots: Vec<_> = source
                .entries
                .keys()
                .filter_map(|key| key.strip_suffix("/skin.ini"))
                .collect();
            if roots.len() == 1 {
                let prefix = format!("{}/", roots[0]);
                source.entries = source
                    .entries
                    .into_iter()
                    .filter_map(|(key, value)| {
                        key.strip_prefix(&prefix)
                            .map(|name| (name.to_owned(), value))
                    })
                    .collect();
            }
        }
        Ok(source)
    }

    fn scan_dir(&mut self, root: &Path, path: &Path, depth: usize) -> Result<(), String> {
        if depth > 3 {
            return Ok(());
        }
        for item in fs::read_dir(path).map_err(|e| format!("Cannot read skin folder: {e}"))? {
            let item = item.map_err(|e| e.to_string())?;
            let ty = item.file_type().map_err(|e| e.to_string())?;
            if ty.is_symlink() {
                continue;
            }
            let path = item.path();
            if ty.is_dir() {
                self.scan_dir(root, &path, depth + 1)?;
            } else if ty.is_file()
                && let Ok(relative) = path.strip_prefix(root)
                && let Some(relative) = relative.to_str().and_then(safe_name)
            {
                self.entries.entry(relative).or_insert(Entry::File(path));
                if self.entries.len() > MAX_FILES {
                    return Err("Skin folder has too many files.".into());
                }
            }
        }
        Ok(())
    }

    fn read(&mut self, name: &str, max: u64) -> Result<Option<Vec<u8>>, String> {
        let Some(entry) = self.entries.get(name) else {
            return Ok(None);
        };
        let mut bytes = Vec::new();
        match entry {
            Entry::File(path) => {
                let file = File::open(path).map_err(|e| format!("{name}: {e}"))?;
                if file.metadata().map_err(|e| e.to_string())?.len() > max {
                    return Err(format!("Skin asset {name} is too large."));
                }
                file.take(max + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|e| format!("{name}: {e}"))?;
            }
            Entry::Zip(index) => {
                let archive = self.archive.as_mut().expect("archive entry has archive");
                let file = archive
                    .by_index(*index)
                    .map_err(|e| format!("{name}: {e}"))?;
                if file.size() > max {
                    return Err(format!("Skin asset {name} is too large."));
                }
                file.take(max + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|e| format!("{name}: {e}"))?;
            }
        }
        self.read_bytes += bytes.len();
        if bytes.len() as u64 > max || self.read_bytes > MAX_TOTAL {
            return Err("Skin asset data exceeds the allowed size.".into());
        }
        Ok(Some(bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);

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
        assert!(skin.has("hitcircle"));
        assert!(skin.has("cursor"));
        assert!(skin.active);
        assert!(!skin.sounds.is_empty());
    }
}
