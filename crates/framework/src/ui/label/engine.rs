use super::atlas::{Atlas, Slot};
use ahash::{HashMap, HashMapExt};
use cosmic_text::{
    Attrs, Buffer, CacheKey, Ellipsize, EllipsizeHeightLimit, Fallback, Family, FeatureTag,
    FontFeatures, FontSystem, LayoutGlyph, Metrics, Shaping, SwashCache, SwashContent, Weight,
    Wrap, fontdb,
};
use egui::{Color32, ColorImage, Context, Id, Mesh, Pos2, Rect, pos2, vec2};
use std::sync::{Arc, Mutex};
use unicode_script::Script;

const NUNITO: &[u8] = include_bytes!("../../../assets/fonts/Nunito.ttf");
const JAPANESE: &[u8] = include_bytes!("../../../assets/fonts/NotoSansJP.ttf");
/// Unused lines are dropped after this many passes.
const KEEP: u64 = 240;
/// Four megabytes each. Beyond that the atlas starts over.
const MAX_PAGES: usize = 6;

/// Only read when a title needs a script that the built-in fonts do not have.
#[cfg(windows)]
const SYSTEM: [&str; 5] = [
    "segoeui.ttf",
    "seguisym.ttf",
    "seguiemj.ttf",
    "LeelawUI.ttf",
    "Nirmala.ttc",
];

/// The normal and the bold file of the fonts that write a whole language.
#[cfg(windows)]
const WEIGHTED: [[&str; 2]; 2] = [["malgun.ttf", "malgunbd.ttf"], ["msyh.ttc", "msyhbd.ttc"]];

/// A font only steps in for another at the very weight that is asked for. These
/// have two, so each one answers for the weights around it.
#[cfg(windows)]
fn load_weights(db: &mut fontdb::Database, file: &std::path::Path, bold: bool) {
    let faces = db.load_font_source(fontdb::Source::File(file.into()));
    for id in faces {
        let Some(face) = db.face(id).cloned() else {
            continue;
        };
        let near = if bold { 600..=900 } else { 200..=500 };
        for weight in near.step_by(100) {
            if weight != face.weight.0 {
                let weight = Weight(weight);
                db.push_face_info(fontdb::FaceInfo {
                    weight,
                    ..face.clone()
                });
            }
        }
    }
}

/// Chinese and Japanese share characters that they do not draw alike.
struct Order {
    chinese: bool,
}

impl Fallback for Order {
    fn common_fallback(&self) -> &[&'static str] {
        &[
            "Noto Sans JP",
            "Malgun Gothic",
            "Microsoft YaHei",
            "Segoe UI",
            "Segoe UI Symbol",
            "Segoe UI Emoji",
            "Leelawadee UI",
            "Nirmala UI",
        ]
    }
    fn forbidden_fallback(&self) -> &[&'static str] {
        &[]
    }
    fn script_fallback(&self, script: Script, _: &str) -> &[&'static str] {
        match script {
            Script::Han | Script::Hiragana | Script::Katakana | Script::Bopomofo => {
                if self.chinese {
                    &["Microsoft YaHei", "Noto Sans JP"]
                } else {
                    &["Noto Sans JP", "Microsoft YaHei"]
                }
            }
            Script::Hangul => &["Malgun Gothic"],
            _ => &[],
        }
    }
}

/// Everything but the string and its width, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Style {
    eighths: u32,
    weight: u16,
    tabular: bool,
}

impl Style {
    pub fn new(pixels: f32, weight: u16, tabular: bool) -> Self {
        Self {
            // Animated sizes would otherwise fill the atlas with near copies.
            eighths: (pixels.clamp(1., 400.) * 8.).round() as u32,
            weight: weight.clamp(200, 900),
            tabular,
        }
    }
    fn pixels(self) -> f32 {
        self.eighths as f32 / 8.
    }
}

pub(super) struct Line {
    pub width: f32,
    pub glyphs: Vec<LayoutGlyph>,
}

struct Cached {
    line: Arc<Line>,
    used: u64,
}

/// Coverage as it is: `Color32::from_white_alpha` takes it as linear light, and
/// every soft edge would glow.
const fn white(alpha: u8) -> Color32 {
    Color32::from_rgba_premultiplied(alpha, alpha, alpha, alpha)
}

/// What a picture shows, and its size in physical pixels.
pub(in crate::ui) type PictureKey = (crate::ui::drawing::Drawing, u32);

/// A drawing kept beside the letters.
#[derive(Clone, Copy)]
pub(in crate::ui) struct Picture {
    pub texture: egui::TextureId,
    pub uv: Rect,
    /// In physical pixels.
    pub size: [usize; 2],
}

struct Glyph {
    slot: Slot,
    offset: [i32; 2],
    size: [u32; 2],
    coloured: bool,
}

pub(in crate::ui) struct Engine {
    fonts: FontSystem,
    raster: SwashCache,
    atlas: Atlas,
    glyphs: HashMap<CacheKey, Option<Glyph>>,
    pictures: HashMap<PictureKey, Option<(Slot, [usize; 2])>>,
    lines: HashMap<(Style, Option<u32>), HashMap<Box<str>, Cached>>,
    pass: u64,
    system_fonts: bool,
    chinese: bool,
    /// Texts painted since the last `label::painted`, once it was called.
    pub(super) heard: Option<Vec<super::Painted>>,
}

impl Engine {
    fn new(chinese: bool) -> Self {
        let mut db = fontdb::Database::new();
        for bytes in [NUNITO, JAPANESE] {
            db.load_font_source(fontdb::Source::Binary(Arc::new(bytes)));
        }
        Self {
            fonts: FontSystem::new_with_locale_and_db_and_fallback(
                if chinese { "zh-CN" } else { "ja" }.into(),
                db,
                Order { chinese },
            ),
            raster: SwashCache::new(),
            atlas: Atlas::default(),
            glyphs: HashMap::new(),
            pictures: HashMap::new(),
            lines: HashMap::new(),
            pass: 0,
            system_fonts: false,
            chinese,
            heard: None,
        }
    }

    /// One engine per egui context, shared by every screen.
    pub(in crate::ui) fn with<R>(ctx: &Context, run: impl FnOnce(&mut Self) -> R) -> R {
        let id = Id::new("ritsu-text-engine");
        let shared = ctx.data_mut(|d| {
            d.get_temp_mut_or_insert_with(id, || Arc::new(Mutex::new(Self::new(false))))
                .clone()
        });
        let mut engine = shared.lock().unwrap_or_else(|e| e.into_inner());
        engine.begin(ctx.cumulative_pass_nr());
        run(&mut engine)
    }

    /// The fonts start over, so this is for the start of a pass.
    pub(super) fn prefer_chinese(&mut self, chinese: bool) {
        if self.chinese == chinese {
            return;
        }
        *self = Self {
            pass: self.pass,
            heard: self.heard.take(),
            ..Self::new(chinese)
        };
        if chinese {
            self.load_system_fonts();
        }
    }

    // Meshes already queued point at the atlas, so only clean between passes.
    fn begin(&mut self, pass: u64) {
        if pass == self.pass {
            return;
        }
        self.pass = pass;
        if self.atlas.pages() > MAX_PAGES {
            self.atlas = Atlas::default();
            self.glyphs.clear();
            self.pictures.clear();
        }
        if pass.is_multiple_of(KEEP) {
            self.lines.retain(|_, texts| {
                texts.retain(|_, c| c.used + KEEP > pass);
                !texts.is_empty()
            });
        }
    }

    pub(super) fn line(&mut self, text: &str, style: Style, limit: Option<u32>) -> Arc<Line> {
        let pass = self.pass;
        if let Some(cached) = self
            .lines
            .get_mut(&(style, limit))
            .and_then(|texts| texts.get_mut(text))
        {
            cached.used = pass;
            return cached.line.clone();
        }
        let mut line = self.shape(text, style, limit);
        if !self.system_fonts && line.glyphs.iter().any(|g| g.glyph_id == 0) {
            self.load_system_fonts();
            line = self.shape(text, style, limit);
        }
        let line = Arc::new(line);
        self.lines.entry((style, limit)).or_default().insert(
            text.into(),
            Cached {
                line: line.clone(),
                used: pass,
            },
        );
        line
    }

    fn shape(&mut self, text: &str, style: Style, limit: Option<u32>) -> Line {
        let size = style.pixels();
        let mut attrs = Attrs::new()
            .family(Family::Name("Nunito"))
            .weight(Weight(style.weight));
        if style.tabular {
            let mut features = FontFeatures::new();
            features.enable(FeatureTag::new(b"tnum"));
            attrs = attrs.font_features(features);
        }
        // Titles come from files: a stray line break must not add a second line.
        let clean;
        let text = if text.contains(char::is_control) {
            clean = text.replace(char::is_control, " ");
            &clean
        } else {
            text
        };
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(size, size * 1.5));
        buffer.set_wrap(Wrap::None);
        if let Some(limit) = limit {
            buffer.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)));
            buffer.set_size(Some(limit as f32), None);
        } else {
            buffer.set_size(None, None);
        }
        buffer.set_text(text, &attrs, Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.fonts, false);
        let run = buffer.layout_runs().next();
        run.map_or(
            Line {
                width: 0.,
                glyphs: Vec::new(),
            },
            |run| Line {
                width: run.line_w,
                glyphs: run.glyphs.to_vec(),
            },
        )
    }

    fn load_system_fonts(&mut self) {
        self.system_fonts = true;
        let db = self.fonts.db_mut();
        #[cfg(windows)]
        if let Some(root) = std::env::var_os("WINDIR") {
            let folder = std::path::Path::new(&root).join("Fonts");
            for [normal, bold] in WEIGHTED {
                load_weights(db, &folder.join(normal), false);
                load_weights(db, &folder.join(bold), true);
            }
            for name in SYSTEM {
                // A missing file only means that this script keeps its empty boxes.
                let _ = db.load_font_file(folder.join(name));
            }
        }
        #[cfg(not(windows))]
        db.load_system_fonts();
        self.lines.clear();
    }

    fn glyph(&mut self, ctx: &Context, key: CacheKey) -> Option<&Glyph> {
        let Self {
            glyphs,
            raster,
            fonts,
            atlas,
            ..
        } = self;
        glyphs
            .entry(key)
            .or_insert_with(|| {
                let image = raster.get_image_uncached(fonts, key)?;
                let p = image.placement;
                if p.width == 0 || p.height == 0 {
                    return None;
                }
                let coloured = matches!(image.content, SwashContent::Color);
                let pixels = if coloured {
                    let (rgba, _) = image.data.as_chunks::<4>();
                    rgba.iter()
                        .map(|&[r, g, b, a]| Color32::from_rgba_unmultiplied(r, g, b, a))
                        .collect()
                } else {
                    let mask = image.data.iter();
                    mask.map(|&a| white(a)).collect()
                };
                let size = [p.width as usize, p.height as usize];
                Some(Glyph {
                    slot: atlas.insert(ctx, ColorImage { size, pixels })?,
                    offset: [p.left, -p.top],
                    size: [p.width, p.height],
                    coloured,
                })
            })
            .as_ref()
    }

    /// `make` gives the coverage of each pixel, the first time only.
    pub fn picture(
        &mut self,
        ctx: &Context,
        key: PictureKey,
        make: impl FnOnce() -> ([usize; 2], Vec<u8>),
    ) -> Option<Picture> {
        let Self {
            pictures, atlas, ..
        } = self;
        let found = pictures.entry(key).or_insert_with(|| {
            let (size, mask) = make();
            let pixels = mask.into_iter().map(white).collect();
            Some((atlas.insert(ctx, ColorImage { size, pixels })?, size))
        });
        found.map(|(slot, size)| Picture {
            texture: atlas.texture(slot.page),
            uv: slot.uv,
            size,
        })
    }

    /// Origin is the left end of the baseline, in physical pixels.
    pub(super) fn meshes(
        &mut self,
        ctx: &Context,
        line: &Line,
        origin: Pos2,
        color: Color32,
    ) -> Vec<Mesh> {
        let dpi = ctx.pixels_per_point();
        let origin = (origin.x, origin.y.round());
        let mut meshes: Vec<(usize, Mesh)> = Vec::new();
        for glyph in &line.glyphs {
            let place = glyph.physical(origin, 1.);
            let Some(g) = self.glyph(ctx, place.cache_key) else {
                continue;
            };
            let min = pos2(
                (place.x + g.offset[0]) as f32,
                (place.y + g.offset[1]) as f32,
            );
            let rect = Rect::from_min_size(min, vec2(g.size[0] as f32, g.size[1] as f32));
            let tint = if g.coloured { white(color.a()) } else { color };
            let Slot { page, uv } = g.slot;
            if meshes.last().is_none_or(|(p, _)| *p != page) {
                let mut mesh = Mesh::with_texture(self.atlas.texture(page));
                mesh.reserve_vertices(4 * line.glyphs.len());
                mesh.reserve_triangles(2 * line.glyphs.len());
                meshes.push((page, mesh));
            }
            let mesh = &mut meshes.last_mut().expect("just added").1;
            mesh.add_rect_with_uv(rect / dpi, uv, tint);
        }
        meshes.into_iter().map(|(_, m)| m).collect()
    }
}

#[cfg(test)]
impl Engine {
    pub fn system_loaded(&self) -> bool {
        self.system_fonts
    }
    pub fn cached_lines(&self) -> usize {
        self.lines.values().map(HashMap::len).sum()
    }
}
