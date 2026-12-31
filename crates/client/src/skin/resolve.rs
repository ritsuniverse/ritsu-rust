//! CPU-only resolution. Providers are consulted once per family before GPU upload.
//! Adapted from ppy's LegacySkin and Ritsu's SkinRetouchResolver (MIT).
use super::*;
use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default)]
pub struct SkinOptions<'a> {
    pub components: Option<&'a ComponentEdits>,
    pub beatmap: Option<&'a Path>,
    pub beatmap_graphics: bool,
    pub beatmap_sounds: bool,
    /// Explicit association chosen by the caller, never inferred from skin name.
    pub retouches: Option<&'a Path>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Default)]
pub enum Provider {
    Beatmap,
    Retouch,
    Legacy,
    #[default]
    Builtin,
    Draft,
}

#[derive(Clone, Debug, Serialize)]
pub struct Manifest {
    pub provider: Provider,
    pub origin: PathBuf,
    pub prefix: String,
    pub revision: String,
    pub files: BTreeMap<String, u64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Asset {
    pub provider: Provider,
    pub file: Option<String>,
    pub reason: &'static str,
    pub pixels: Option<[usize; 2]>,
    pub density: u32,
    pub digest: Option<String>,
}

impl Asset {
    fn new(provider: Provider, reason: &'static str) -> Self {
        Self {
            provider,
            file: None,
            reason,
            pixels: None,
            density: 1,
            digest: None,
        }
    }
    fn selected(provider: Provider, file: String, bytes: &[u8]) -> Self {
        let mut asset = Self::new(
            provider,
            match provider {
                Provider::Beatmap => "beatmap override enabled",
                Provider::Retouch => "explicit C# replacement",
                _ => "skin asset",
            },
        );
        asset.file = Some(file);
        asset.digest = Some(blake3::hash(bytes).to_string());
        asset
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct SkinReport {
    pub id: Option<String>,
    pub family: String,
    pub manifests: Vec<Manifest>,
    pub assets: BTreeMap<String, Asset>,
    pub diagnostics: Vec<String>,
    pub palette: Provider,
    pub animations: BTreeMap<String, usize>,
}

#[derive(Default)]
struct Layer {
    copied: BTreeMap<String, components::Picture>,
    kind: Provider,
    files: SkinArchive,
    edits: Value,
    graphics: bool,
    sounds: bool,
}

fn json(data: &[u8]) -> Result<Value, String> {
    serde_json::from_slice(data.strip_prefix(&[239, 187, 191]).unwrap_or(data))
        .map_err(|e| e.to_string())
}

impl Layer {
    fn open(path: &Path, kind: Provider, report: &mut SkinReport) -> Result<Self, String> {
        let mut files = SkinArchive::inventory(path, kind != Provider::Retouch)?;
        report.diagnostics.append(&mut files.warnings);
        let (revision, entries) = files.manifest();
        report.manifests.push(Manifest {
            provider: kind,
            origin: path.to_owned(),
            prefix: files.prefix().into(),
            revision,
            files: entries,
        });
        Ok(Self {
            kind,
            files,
            copied: BTreeMap::new(),
            edits: Value::Null,
            graphics: true,
            sounds: true,
        })
    }

    fn image_files(&self, name: &str) -> Vec<String> {
        if self.kind == Provider::Retouch {
            return self.edits["Images"][name]
                .as_str()
                .map(|p| vec![p.to_owned()])
                .unwrap_or_default();
        }
        let mut files = Vec::new();
        if self.kind != Provider::Beatmap {
            files.push(format!("{name}@2x.png"));
        }
        files.push(format!("{name}.png"));
        files
    }

    fn read(&mut self, file: &str, folder: &str) -> Result<Option<(Asset, Vec<u8>)>, String> {
        let file = safe_name(file).ok_or("Unsafe resource path")?;
        if self.kind == Provider::Retouch && !file.starts_with(folder) {
            return Err("Retouch outside media directory".into());
        }
        let Some(original) = self.files.original(&file).map(str::to_owned) else {
            if self.kind == Provider::Retouch {
                return Err(format!("Missing replacement {file}"));
            }
            return Ok(None);
        };
        let bytes = self.files.read(&original, MAX_ASSET)?;
        Ok(Some((Asset::selected(self.kind, original, &bytes), bytes)))
    }

    fn image(&mut self, skin: &mut Skin, name: &str) -> Result<bool, String> {
        if self.kind == Provider::Draft {
            let Some(picture) = self.copied.get(name) else {
                return Ok(false);
            };
            let mut asset = Asset::selected(Provider::Draft, picture.name.clone(), picture.bytes());
            asset.reason = "copied workshop layer";
            asset.density = picture.density();
            skin.install(name, asset, decode(picture.bytes())?)?;
            return Ok(true);
        }
        let lookup = skin.font_fallback.get(name).map_or(name, String::as_str);
        for file in self.image_files(lookup) {
            let (asset, image) = match self.read(&file, "images/") {
                Ok(Some((mut asset, bytes))) => {
                    asset.density = if file
                        .to_lowercase()
                        .rsplit_once('.')
                        .is_some_and(|(stem, _)| stem.ends_with("@2x"))
                    {
                        2
                    } else {
                        1
                    };
                    match decode(&bytes) {
                        Ok(image) => (asset, image),
                        Err(error) => {
                            skin.report.diagnostics.push(format!("{file}: {error}"));
                            continue;
                        }
                    }
                }
                Ok(None) => continue,
                Err(error) => {
                    skin.report.diagnostics.push(error);
                    continue;
                }
            };

            skin.install(name, asset, image)?;
            return Ok(true);
        }
        Ok(false)
    }

    fn sample(&mut self, skin: &mut Skin, key: &str) -> bool {
        let mut found = false;
        let mut files = Vec::new();
        if self.kind == Provider::Retouch {
            let samples = &self.edits["Samples"];
            if let Some(path) = samples[key]
                .as_str()
                .or_else(|| samples[key.split_once('-')?.1].as_str())
            {
                files.push(path.to_owned());
            }
        } else {
            for ext in ["wav", "ogg", "mp3"] {
                files.push(format!("{key}.{ext}"));
            }
        }
        for file in files {
            let Some((_, ext)) = file.rsplit_once('.') else {
                continue;
            };
            let ext = ext.to_ascii_lowercase();
            if !matches!(ext.as_str(), "wav" | "ogg" | "mp3") {
                continue;
            }
            match self.read(&file, "samples/") {
                Ok(Some((asset, data))) => {
                    let name = format!("{key}.{ext}");
                    skin.report.assets.insert(name.clone(), asset);
                    skin.sounds.insert(name, data);
                    found = true;
                }
                Ok(None) => {}
                Err(error) => skin.report.diagnostics.push(error),
            }
        }
        found
    }
}

pub(super) fn decode(data: &[u8]) -> Result<image::RgbaImage, String> {
    decode_width(data, 4096)
}
pub(super) fn decode_width(data: &[u8], width: u32) -> Result<image::RgbaImage, String> {
    let mut reader = image::ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(width);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    reader
        .decode()
        .map(|image| image.into_rgba8())
        .map_err(|e| e.to_string())
}

fn fixed_colour(value: &Value) -> Option<Color32> {
    let text = value.as_str()?.trim().trim_start_matches('#');
    if !matches!(text.len(), 6 | 8) || !text.is_ascii() {
        return None;
    }
    let channel = |i| u8::from_str_radix(&text[i..i + 2], 16).ok();
    Some(legacy_rgba(
        channel(0)?,
        channel(2)?,
        channel(4)?,
        if text.len() == 8 { channel(6)? } else { 255 },
    ))
}

impl Skin {
    pub fn report(&self) -> &SkinReport {
        &self.report
    }

    pub(crate) fn resident_bytes(&self) -> usize {
        self.decoded_bytes + self.sounds.values().map(Vec::len).sum::<usize>()
    }

    fn install(
        &mut self,
        name: &str,
        mut asset: Asset,
        image: image::RgbaImage,
    ) -> Result<(), String> {
        let size = [image.width() as usize, image.height() as usize];
        if size.contains(&0) || size.iter().any(|&v| v > 4096) || !matches!(asset.density, 1 | 2) {
            return Err("Invalid skin image dimensions or density".into());
        }
        // LegacySkinExtensions.WithMaximumSize crops each axis independently.
        // Scaling down the entire frame makes padded animations change size.
        let image = if name.starts_with("followpoint") {
            let (w, h) = image.dimensions();
            let width = w.min(128 * asset.density);
            let height = h.min(64 * asset.density);
            if (width, height) != (w, h) {
                image::imageops::crop_imm(&image, (w - width) / 2, (h - height) / 2, width, height)
                    .to_image()
            } else {
                image
            }
        } else {
            image
        };
        let size = [image.width() as usize, image.height() as usize];
        let replaced = self
            .report
            .assets
            .get(name)
            .and_then(|a| a.pixels)
            .map_or(0, |[w, h]| w * h * 4);
        if self.resident_bytes() - replaced + image.len() > MAX_RESIDENT {
            return Err(format!(
                "Skin exceeds {MAX_RESIDENT_MIB} MiB resident budget"
            ));
        }
        let logical_size = legacy_sprite_size(
            name,
            vec2(size[0] as f32, size[1] as f32) / (asset.density as f32),
        );
        self.decoded_bytes = self.decoded_bytes - replaced + image.len();
        asset.pixels = Some(size);
        self.report.assets.insert(name.into(), asset);
        self.numbers.get_mut().unwrap().clear();
        if !self.sprites.get(name).is_some_and(|s| s.image.is_some()) {
            self.pending.push_back(name.into());
        }
        self.sprites.insert(
            name.into(),
            Sprite {
                logical_size,
                image: Some(sprite_image(&image)),
                texture: None,
            },
        );
        Ok(())
    }

    pub fn replace_scorebar(
        &mut self,
        image: image::RgbaImage,
        density: u32,
    ) -> Result<(), String> {
        let mut asset = Asset::new(Provider::Draft, "composited scorebar");
        asset.density = density;
        asset.digest = Some(blake3::hash(image.as_raw()).to_string());
        self.install("scorebar-bg", asset, image)
    }

    pub fn combo_colour(
        &self,
        map: Option<[u8; 3]>,
        enabled: bool,
        index: usize,
    ) -> (Option<Color32>, Provider) {
        if enabled && let Some([r, g, b]) = map {
            return (Some(Color32::from_rgb(r, g, b)), Provider::Beatmap);
        }
        if let Some(combos) = self.look.combos.as_ref().filter(|all| !all.is_empty()) {
            return (Some(combos[index % combos.len()].flat()), Provider::Draft);
        }
        if self.combos.is_empty() {
            return (None, Provider::Builtin);
        }
        (
            Some(self.combos[index % self.combos.len()]),
            self.report.palette,
        )
    }

    fn retouch(&mut self, path: &Path) -> Result<Layer, String> {
        let root = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut layer = Layer::open(root, Provider::Retouch, &mut self.report)?;
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or("Missing retouches filename")?;
        let data = layer
            .files
            .read_relative(name, 1024 * 1024)?
            .ok_or("Missing retouches JSON")?;
        let doc = json(&data)?;
        if !doc.is_object() || doc.get("Version").is_some_and(|v| v.as_u64() != Some(1)) {
            return Err("Unsupported retouches version or format".into());
        }
        if let Some(values) = doc["ComboColours"].as_array()
            && !values.is_empty()
        {
            if let Some(colours) = values
                .iter()
                .take(8)
                .map(fixed_colour)
                .collect::<Option<Vec<_>>>()
            {
                self.combos = colours;
                self.report.palette = Provider::Retouch;
            } else {
                self.report
                    .diagnostics
                    .push("Unsupported retouch palette".into());
            }
        }
        for (key, slot) in [
            ("SliderBorder", &mut self.slider_border),
            ("SliderTrack", &mut self.slider_track),
            ("SliderBall", &mut self.slider_ball_colour),
        ] {
            if let Some(colour) = fixed_colour(&doc[key]) {
                *slot = Some(colour);
                self.report
                    .assets
                    .insert(key.into(), Asset::new(Provider::Retouch, "fixed colour"));
            }
        }
        self.hide_numbers = doc["ShowHitCircleNumbers"] == false;
        layer.edits = doc;
        Ok(layer)
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        Self::resolve(Some(path), SkinOptions::default())
    }

    pub fn resolve(path: Option<&Path>, options: SkinOptions<'_>) -> Result<Self, String> {
        let mut skin = Self {
            name: path.map_or_else(|| "Argon".into(), super::skin_name),
            active: path.is_some(),
            cursor_expand: true,
            cursor_centre: true,
            cursor_rotate: true,
            cursor_trail_rotate: true,
            overlay_above_number: true,
            number_prefix: "default".into(),
            number_overlap: -2.,
            score_prefix: "score".into(),
            combo_prefix: "score".into(),
            bpm: 120.,
            ..Default::default()
        };
        skin.report.family = if path.is_some() { "Legacy" } else { "Argon" }.into();
        let mut layers = Vec::new();
        if let Some(path) = path {
            let mut legacy = Layer::open(path, Provider::Legacy, &mut skin.report)?;
            if let Some(data) = legacy.files.read_relative("skin.ini", 256 * 1024)? {
                skin.parse_ini(&String::from_utf8_lossy(&data));
                if !skin.combos.is_empty() {
                    skin.report.palette = Provider::Legacy;
                }
            }
            if let Some(data) = legacy.files.read_relative("skininfo.json", 1024 * 1024)? {
                match json(&data) {
                    Ok(doc) => {
                        skin.report.id = doc["ID"].as_str().map(str::to_owned);
                        if let Some(info) =
                            doc["InstantiationInfo"].as_str().filter(|s| !s.is_empty())
                        {
                            let kind = info
                                .split(',')
                                .next()
                                .unwrap_or("")
                                .rsplit('.')
                                .next()
                                .unwrap_or("");
                            if kind != "LegacySkin" {
                                skin.report.family = kind.into();
                                skin.report
                                    .diagnostics
                                    .push(format!("Using Legacy asset subset for {kind}"));
                            }
                        }
                    }
                    Err(e) => skin.report.diagnostics.push(format!("skininfo.json: {e}")),
                }
            }
            layers.push(legacy);
        }
        if let Some(path) = options.retouches {
            match skin.retouch(path) {
                Ok(layer) => layers.insert(0, layer),
                Err(e) => skin.report.diagnostics.push(format!("retouches: {e}")),
            }
        }
        if let Some(edits) = options.components {
            let copied = edits.prepare(&mut skin)?;
            if !copied.is_empty() {
                layers.insert(
                    0,
                    Layer {
                        kind: Provider::Draft,
                        graphics: true,
                        copied,
                        ..Default::default()
                    },
                );
            }
        }
        if (options.beatmap_graphics || options.beatmap_sounds)
            && let Some(map) = options.beatmap
        {
            match Layer::open(map, Provider::Beatmap, &mut skin.report) {
                Ok(mut layer) => {
                    layer.graphics = options.beatmap_graphics;
                    layer.sounds = options.beatmap_sounds;
                    layers.insert(0, layer);
                }
                Err(e) => skin.report.diagnostics.push(format!("beatmap: {e}")),
            }
        }
        for &base in GRAPHICS {
            skin.resolve_graphic(base, &mut layers)?;
        }
        let prefixes = [
            skin.number_prefix.clone(),
            skin.score_prefix.clone(),
            skin.combo_prefix.clone(),
        ];
        for prefix in prefixes {
            for symbol in components::SYMBOLS {
                let key = format!("{prefix}-{symbol}");
                if !skin.report.assets.contains_key(&key) {
                    skin.resolve_graphic(&key, &mut layers)?;
                }
            }
        }
        // The counts on the keys.
        for digit in 0..10 {
            let key = format!("scoreentry-{digit}");
            if !skin.report.assets.contains_key(&key) {
                skin.resolve_graphic(&key, &mut layers)?;
            }
        }
        let mut samples = vec![
            "combobreak".into(),
            "failsound".into(),
            "spinnerbonus".into(),
            "spinnerspin".into(),
        ];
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
                samples.push(format!("{bank}-{sample}"));
            }
        }
        for sample in samples {
            if !layers
                .iter_mut()
                .any(|layer| layer.sounds && layer.sample(&mut skin, &sample))
            {
                skin.report
                    .assets
                    .insert(sample, Asset::new(Provider::Builtin, "no sample supplied"));
            }
        }
        if skin.resident_bytes() > MAX_RESIDENT {
            return Err(format!(
                "Skin exceeds {MAX_RESIDENT_MIB} MiB resident budget"
            ));
        }
        // Reuse the read-only inventory. Decode selection assets only when a
        // Stable component asks for them, never as part of gameplay warmup.
        if let Some(layer) = layers.iter_mut().find(|l| l.kind == Provider::Legacy)
            && select::Part::available(&layer.files)
        {
            skin.selection = Some(Box::new(select::Cache::new(std::mem::take(
                &mut layer.files,
            ))));
        }
        if path.is_some()
            && skin.selection.is_none()
            && skin.sprites.is_empty()
            && skin.sounds.is_empty()
            && skin.combos.is_empty()
            && layers.iter().all(|l| {
                l.files.original("skin.ini").is_none()
                    && l.files.original("skininfo.json").is_none()
            })
        {
            return Err("No supported images or sounds were found in this skin.".into());
        }
        Ok(skin)
    }

    fn resolve_graphic(&mut self, base: &str, layers: &mut [Layer]) -> Result<(), String> {
        let separator = separator(base);
        let variants = has_variants(base);
        for layer in layers.iter_mut().filter(|l| l.graphics) {
            if (base == "approachcircle" && layer.edits["ShowApproachCircles"] == false)
                || (base == "followpoint" && layer.edits["ShowFollowPoints"] == false)
            {
                return self.install(
                    base,
                    Asset::new(Provider::Retouch, "hidden"),
                    image::RgbaImage::new(1, 1),
                );
            }
            if let Some(sep) = separator {
                let mut count = 0;
                while count < MAX_FILES && layer.image(self, &format!("{base}{sep}{count}"))? {
                    count += 1;
                }
                if count > 0 {
                    let mut first = self.report.assets[&format!("{base}{sep}0")].clone();
                    if first.provider != Provider::Draft {
                        self.component_fps.remove(base);
                    }
                    first.reason = "first contiguous sequence";
                    first.pixels = None; // Alias, not a second resident image.
                    self.report.assets.insert(base.into(), first);
                    self.animation_counts.insert(base.into(), count);
                    self.report.animations.insert(base.into(), count);
                    return Ok(());
                }
            }
            let supplied = layer.image(self, base)?;
            if variants {
                let mut available = Vec::new();
                for i in 1..=8 {
                    let key = format!("{base}{i}");
                    if layer.image(self, &key)? {
                        available.push(key);
                    }
                }
                if !available.is_empty() {
                    let count = if self.combos.is_empty() {
                        8
                    } else {
                        self.combos.len()
                    };
                    let slots = (0..count)
                        .map(|i| {
                            let key = format!("{base}{}", i + 1);
                            if self.has(&key) {
                                key
                            } else {
                                available[i % available.len()].clone()
                            }
                        })
                        .collect();
                    self.variants.insert(base.into(), slots);
                    if !supplied {
                        self.report
                            .assets
                            .insert(base.into(), Asset::new(layer.kind, "numbered variants"));
                    }
                    return Ok(());
                }
            }
            if supplied {
                return Ok(());
            }
        }
        self.report.assets.insert(
            base.into(),
            Asset::new(Provider::Builtin, "no asset supplied; renderer fallback"),
        );
        Ok(())
    }
}

pub(super) fn separator(base: &str) -> Option<&'static str> {
    match base {
        "sliderb" => Some(""),
        "sliderfollowcircle" | "sliderscorepoint" | "scorebar-colour" | "followpoint" | "hit0"
        | "hit50" | "hit100" | "hit300" => Some("-"),
        _ => None,
    }
}
pub(super) fn has_variants(base: &str) -> bool {
    matches!(
        base,
        "hitcircle"
            | "hitcircleoverlay"
            | "approachcircle"
            | "sliderstartcircle"
            | "sliderstartcircleoverlay"
            | "sliderendcircle"
            | "sliderendcircleoverlay"
    )
}
