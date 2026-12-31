//! Icons of the mods, see assets/mods/LICENCE.txt. They are scaled once for
//! each size on the screen, so that they stay as sharp as the text around.
use egui::{Color32, ColorImage, Context, Mesh, Painter, Pos2, Rect, TextureHandle, vec2};
use image::{GrayImage, imageops};
use std::{collections::HashMap, sync::OnceLock};

macro_rules! files {
    ($($code:literal)*) => {
        &[$(($code, include_bytes!(concat!("../../assets/mods/", $code, ".png")))),*]
    };
}
const FILES: &[(&str, &[u8])] = files!(
    "EZ" "NF" "HT" "DC" "HR" "SD" "PF" "DT" "NC" "HD" "TC" "FL" "BL" "ST" "AC" "MC" "AT" "CN"
    "RX" "AP" "SO" "TP" "DA" "CL" "RDV2" "RD" "MR" "AL" "SG" "TR" "WG" "SI" "GR" "DF" "BR" "AD"
    "MU" "NS" "MG" "RP" "FR" "BU" "SY" "DP" "BM" "HST" "NL" "HFR" "DFK" "DCY" "RSL" "CG" "SA"
    "SOT" "ME" "HS" "FI" "SW" "DS" "1K" "2K" "3K" "4K" "5K" "6K" "7K" "8K" "9K"
);
/// Size of a picture, once the two square ones are given the margins of the rest.
const SIZE: [u32; 2] = [120, 84];
const COLUMNS: u32 = 10;
/// Sizes kept. A screen uses three or four.
const KEPT: usize = 16;

fn picture(index: usize) -> &'static GrayImage {
    static PICTURES: [OnceLock<GrayImage>; FILES.len()] = [const { OnceLock::new() }; FILES.len()];
    PICTURES[index].get_or_init(|| {
        let read = |bytes| {
            let rgba = image::load_from_memory(bytes).expect("icon").into_rgba8();
            GrayImage::from_fn(rgba.width(), rgba.height(), |x, y| {
                [rgba.get_pixel(x, y).0[3]].into()
            })
        };
        let fit = |picture: GrayImage| {
            if picture.dimensions() == (SIZE[0], SIZE[1]) {
                return picture;
            }
            let side = 69;
            let small = imageops::resize(&picture, side, side, imageops::FilterType::Triangle);
            let mut whole = GrayImage::new(SIZE[0], SIZE[1]);
            let at = |all: u32| i64::from((all - side) / 2);
            imageops::replace(&mut whole, &small, at(SIZE[0]), at(SIZE[1]));
            whole
        };
        fit(read(FILES[index].1))
    })
}

#[derive(Clone, Default)]
struct Sheets(HashMap<(u32, usize), (TextureHandle, [u32; 2])>);

/// Build just one row on demand. A speed shortcut only needs the first row.
fn sheet(ctx: &Context, height: u32, row: usize) -> (TextureHandle, [u32; 2]) {
    let id = egui::Id::new("mod-icons");
    let key = (height, row);
    if let Some(sheet) =
        ctx.data_mut(|d| d.get_temp_mut_or_default::<Sheets>(id).0.get(&key).cloned())
    {
        return sheet;
    }
    let width = (height * SIZE[0]).div_ceil(SIZE[1]);
    let cell = [width + 2, height + 2];
    let start = row * COLUMNS as usize;
    let size = [(cell[0] * COLUMNS) as usize, cell[1] as usize];
    let mut sheet = ColorImage::new(size, Color32::TRANSPARENT);
    for (i, index) in (start..FILES.len()).take(COLUMNS as usize).enumerate() {
        let picture = picture(index);
        let small = imageops::resize(picture, width, height, imageops::FilterType::CatmullRom);
        let (left, top) = (
            (i as u32 % COLUMNS) * cell[0] + 1,
            (i as u32 / COLUMNS) * cell[1] + 1,
        );
        for (x, y, pixel) in small.enumerate_pixels() {
            let a = pixel.0[0];
            sheet[((left + x) as usize, (top + y) as usize)] =
                Color32::from_rgba_premultiplied(a, a, a, a);
        }
    }
    let options = egui::TextureOptions::LINEAR;
    let texture = crate::load_texture(ctx, format!("mod-icons-{height}-{row}"), sheet, options);
    ctx.data_mut(|d| {
        let sheets = d.get_temp_mut_or_default::<Sheets>(id);
        if sheets.0.len() >= KEPT * FILES.len().div_ceil(COLUMNS as usize) {
            sheets.0.clear();
        }
        sheets.0.insert(key, (texture.clone(), cell));
    });
    (texture, cell)
}

/// Around a point. The picture has margins: the drawing itself is lower.
pub(crate) fn paint(p: &Painter, code: &str, at: Pos2, height: f32, color: Color32) {
    let Some(index) = FILES.iter().position(|(name, _)| *name == code) else {
        return;
    };
    let dpi = p.pixels_per_point();
    let pixels = (height * dpi).round() as u32;
    if !(1..=512).contains(&pixels) || !p.is_visible() {
        return;
    }
    let (texture, cell) = sheet(p.ctx(), pixels, index / COLUMNS as usize);
    let size = vec2((cell[0] - 2) as f32, (cell[1] - 2) as f32);
    // On whole pixels, like the text.
    let corner = (at.to_vec2() * dpi - size * 0.5).round();
    let rect = Rect::from_min_size((corner / dpi).to_pos2(), size / dpi);
    if !p.clip_rect().intersects(rect) {
        return;
    }
    let index = index as u32 % COLUMNS;
    let first = vec2(
        ((index % COLUMNS) * cell[0] + 1) as f32,
        ((index / COLUMNS) * cell[1] + 1) as f32,
    );
    let whole = texture.size_vec2();
    let uv = Rect::from_min_size((first / whole).to_pos2(), size / whole);
    let mut mesh = Mesh::with_texture(texture.id());
    mesh.add_rect_with_uv(rect, uv, color);
    p.add(mesh);
}

/// Ritsu's own logo, in its colours.
pub(super) fn logo(p: &Painter, at: Pos2, size: f32) {
    let dpi = p.pixels_per_point();
    let pixels = (size * dpi).round() as u32;
    if !(1..=256).contains(&pixels) {
        return;
    }
    let id = egui::Id::new("mod-logo");
    let known = p.ctx().data(|d| d.get_temp::<(u32, TextureHandle)>(id));
    let texture = known.filter(|known| known.0 == pixels).map(|known| known.1);
    let texture = texture.unwrap_or_else(|| {
        let bytes = include_bytes!("../../assets/menu/logo.png");
        let logo = image::load_from_memory(bytes).expect("logo").into_rgba8();
        let small = imageops::thumbnail(&logo, pixels, pixels);
        let image = ColorImage::from_rgba_unmultiplied(
            [pixels as usize; 2],
            small.as_flat_samples().samples,
        );
        let options = egui::TextureOptions::LINEAR;
        let texture = crate::load_texture(p.ctx(), "mod-logo", image, options);
        p.ctx()
            .data_mut(|d| d.insert_temp(id, (pixels, texture.clone())));
        texture
    });
    let corner = (at.to_vec2() * dpi - egui::Vec2::splat(pixels as f32 * 0.5)).round();
    let rect = Rect::from_min_size(
        (corner / dpi).to_pos2(),
        egui::Vec2::splat(pixels as f32 / dpi),
    );
    let uv = Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.));
    p.image(texture.id(), rect, uv, Color32::WHITE);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mod_has_its_icon() {
        let config = ritsu_contracts::profiles::PlayConfig::standard(0);
        for code in ritsu_contracts::picked::Picked::Standard(config).all() {
            assert!(FILES.iter().any(|file| file.0 == code), "{code}");
        }
        let drawn = |picture: &GrayImage| picture.pixels().any(|p| p.0[0] > 200);
        assert!((0..FILES.len()).map(picture).all(drawn));
        let size = |picture: &GrayImage| picture.dimensions() == (SIZE[0], SIZE[1]);
        assert!((0..FILES.len()).map(picture).all(size));
    }

    #[test]
    fn a_size_is_prepared_once() {
        let ctx = Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            let (first, _) = sheet(ctx, 20, 0);
            assert_eq!(first.id(), sheet(ctx, 20, 0).0.id());
            assert_ne!(first.id(), sheet(ctx, 21, 0).0.id());
            assert_ne!(first.id(), sheet(ctx, 20, 1).0.id());
        });
    }
}
