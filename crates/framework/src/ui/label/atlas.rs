//! Glyph pictures packed in rows, one texture per page.
use egui::{Color32, ColorImage, Context, Rect, TextureHandle, TextureOptions, pos2, vec2};

pub(super) const PAGE: usize = 1024;
/// Empty texels between glyphs, for scaled layers.
const GAP: usize = 1;

struct Row {
    top: usize,
    height: usize,
    used: usize,
}

struct Page {
    texture: TextureHandle,
    rows: Vec<Row>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Slot {
    pub page: usize,
    pub uv: Rect,
}

#[derive(Default)]
pub(super) struct Atlas {
    pages: Vec<Page>,
}

fn reserve(rows: &mut Vec<Row>, [w, h]: [usize; 2]) -> Option<[usize; 2]> {
    let (w, h) = (w + GAP, h + GAP);
    // A row much taller than the glyph would waste the page.
    let fits = |r: &&mut Row| r.height >= h && r.height <= h + h / 2 + 2 && r.used + w <= PAGE;
    if let Some(row) = rows.iter_mut().filter(fits).min_by_key(|r| r.height) {
        row.used += w;
        return Some([row.used - w, row.top]);
    }
    let top = rows.last().map_or(0, |r| r.top + r.height);
    if top + h > PAGE || w > PAGE {
        return None;
    }
    rows.push(Row {
        top,
        height: h,
        used: w,
    });
    Some([0, top])
}

impl Atlas {
    pub fn pages(&self) -> usize {
        self.pages.len()
    }

    pub fn texture(&self, page: usize) -> egui::TextureId {
        self.pages[page].texture.id()
    }

    pub fn insert(&mut self, ctx: &Context, image: ColorImage) -> Option<Slot> {
        let size = image.size;
        if size[0] + GAP > PAGE || size[1] + GAP > PAGE {
            return None;
        }
        let place = |page: &mut Page| reserve(&mut page.rows, size);
        let found = self.pages.last_mut().and_then(place);
        let at = found.or_else(|| {
            let blank = ColorImage::new([PAGE, PAGE], Color32::TRANSPARENT);
            let name = format!("ritsu-text-{}", self.pages.len());
            self.pages.push(Page {
                texture: ctx.load_texture(name, blank, TextureOptions::LINEAR),
                rows: Vec::new(),
            });
            self.pages.last_mut().and_then(place)
        })?;
        let page = self.pages.len() - 1;
        self.pages[page]
            .texture
            .set_partial(at, image, TextureOptions::LINEAR);
        let unit = 1. / PAGE as f32;
        Some(Slot {
            page,
            uv: Rect::from_min_size(
                pos2(at[0] as f32, at[1] as f32) * unit,
                vec2(size[0] as f32, size[1] as f32) * unit,
            ),
        })
    }
}

#[test]
fn rows_never_overlap_and_a_full_page_refuses() {
    let mut rows = Vec::new();
    let mut taken: Vec<[usize; 4]> = Vec::new();
    let mut i = 0;
    loop {
        let size = [7 + (i * 13) % 60, 9 + (i * 7) % 50];
        let Some([x, y]) = reserve(&mut rows, size) else {
            break;
        };
        let new = [x, y, x + size[0], y + size[1]];
        assert!(new[2] <= PAGE && new[3] <= PAGE);
        for old in &taken {
            let apart =
                new[0] >= old[2] || old[0] >= new[2] || new[1] >= old[3] || old[1] >= new[3];
            assert!(apart, "{new:?} {old:?}");
        }
        taken.push(new);
        i += 1;
    }
    assert!(taken.len() > 300, "{}", taken.len());
}
