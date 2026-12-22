use image::{ImageFormat, ImageReader, RgbaImage};
use std::io::Cursor;

use super::Group;

const MAX_PARTS: usize = 512;

#[derive(Clone, Copy)]
pub(super) struct Region {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    parts: usize,
}

impl Region {
    fn pixel(x: i32, y: i32) -> Self {
        Self {
            left: x,
            top: y,
            right: x + 1,
            bottom: y + 1,
            parts: 1,
        }
    }

    fn extend(&mut self, other: Self) {
        self.left = self.left.min(other.left);
        self.top = self.top.min(other.top);
        self.right = self.right.max(other.right);
        self.bottom = self.bottom.max(other.bottom);
    }

    fn touches(self, other: Self) -> bool {
        self.left <= other.right
            && other.left <= self.right
            && self.top <= other.bottom
            && other.top <= self.bottom
    }

    fn matches_hd(self, hd: Self) -> bool {
        (self.left * 2 - hd.left).abs() <= 2
            && (self.top * 2 - hd.top).abs() <= 2
            && (self.right * 2 - hd.right).abs() <= 2
            && (self.bottom * 2 - hd.bottom).abs() <= 2
    }

    pub(super) fn group(self, d: i32) -> Group {
        let x = self.left / d;
        let y = self.top / d;
        Group {
            bounds: [
                x,
                y,
                (self.right + d - 1) / d - x,
                (self.bottom + d - 1) / d - y,
            ],
            parts: self.parts,
            offset: [0, 0],
        }
    }
}

// Merge touching and nested boxes to a fixed point. The resulting boxes are
// disjoint, so the source alpha within each box *is* its exact immutable mask.
fn regions(image: &RgbaImage) -> Result<Vec<Region>, String> {
    let (w, h) = image.dimensions();
    let mut pending: Vec<bool> = image.pixels().map(|p| p[3] != 0).collect();
    let mut stack = Vec::new();
    let mut groups: Vec<Region> = Vec::new();
    let mut parts = 0;
    for start in 0..w * h {
        if !pending[start as usize] {
            continue;
        }
        parts += 1;
        if parts > MAX_PARTS {
            return Err("Too many separate shapes in scorebar-bg (limit 512).".into());
        }
        let mut region = Region::pixel((start % w) as i32, (start / w) as i32);
        pending[start as usize] = false;
        stack.push(start);
        while let Some(p) = stack.pop() {
            let (x, y) = (p % w, p / w);
            region.extend(Region::pixel(x as i32, y as i32));
            for row in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for col in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    let i = row * w + col;
                    if std::mem::take(&mut pending[i as usize]) {
                        stack.push(i);
                    }
                }
            }
        }
        while let Some(i) = groups.iter().position(|g| g.touches(region)) {
            let other = groups.swap_remove(i);
            region.extend(other);
            region.parts += other.parts;
        }
        groups.push(region);
    }
    if groups.is_empty() {
        return Err("scorebar-bg has no visible pixels.".into());
    }
    groups.sort_by_key(|g| (g.left, g.top));
    Ok(groups)
}

pub(super) struct Layer {
    pub name: String,
    pub source: RgbaImage,
    pub density: i32,
    pub regions: Vec<Region>,
}

impl Layer {
    pub fn decode(name: String, data: &[u8], density: i32) -> Result<Self, String> {
        let mut reader = ImageReader::with_format(Cursor::new(data), ImageFormat::Png);
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        limits.max_alloc = Some(32 * 1024 * 1024);
        reader.limits(limits);
        let source = reader
            .decode()
            .map_err(|e| format!("{name}: {e}"))?
            .into_rgba8();
        if source.len() > 16 * 1024 * 1024 {
            return Err(format!("{name} exceeds 4 megapixels."));
        }
        let regions = regions(&source)?;
        Ok(Self {
            name,
            source,
            density,
            regions,
        })
    }

    pub fn pair_with(&mut self, hd: &Self) -> Result<(), String> {
        let mismatch = "Cannot safely match scorebar-bg shapes across SD and HD.";
        if self.source.width() * 2 != hd.source.width()
            || self.source.height() * 2 != hd.source.height()
            || self.regions.len() != hd.regions.len()
        {
            return Err(mismatch.into());
        }
        let mut paired = Vec::new();
        let mut used = vec![false; self.regions.len()];
        for &target in &hd.regions {
            let mut candidates = self
                .regions
                .iter()
                .enumerate()
                .filter(|(_, r)| r.matches_hd(target));
            let (index, region) = candidates.next().ok_or(mismatch)?;
            if candidates.next().is_some() || used[index] {
                return Err(mismatch.into());
            }
            used[index] = true;
            paired.push(*region);
        }
        self.regions = paired;
        Ok(())
    }

    pub fn limits(&self, i: usize) -> [i32; 4] {
        let r = self.regions[i];
        let d = self.density;
        [
            -r.left / d,
            -r.top / d,
            (self.source.width() as i32 - r.right) / d,
            (self.source.height() as i32 - r.bottom) / d,
        ]
    }

    pub fn pick(&self, [x, y]: [u32; 2], groups: &[Group]) -> Option<usize> {
        if x >= self.source.width() || y >= self.source.height() {
            return None;
        }
        self.regions.iter().zip(groups).position(|(r, g)| {
            let sx = x as i32 - g.offset[0] * self.density;
            let sy = y as i32 - g.offset[1] * self.density;
            (r.left..r.right).contains(&sx)
                && (r.top..r.bottom).contains(&sy)
                && self.source.get_pixel(sx as u32, sy as u32)[3] != 0
        })
    }

    // Only called after checking all logical offsets against both densities.
    pub fn bake(&self, groups: &[Group]) -> Result<RgbaImage, String> {
        let mut out = self.source.clone();
        for p in out.pixels_mut() {
            p[3] = 0;
        }
        for (r, g) in self.regions.iter().zip(groups) {
            let [dx, dy] = g.offset.map(|v| v * self.density);
            for y in r.top..r.bottom {
                for x in r.left..r.right {
                    let p = self.source.get_pixel(x as u32, y as u32);
                    if p[3] == 0 {
                        continue;
                    }
                    let dest = out.get_pixel_mut((x + dx) as u32, (y + dy) as u32);
                    if dest[3] != 0 {
                        return Err("The move would overlap another shape.".into());
                    }
                    *dest = *p;
                }
            }
        }
        Ok(out)
    }
}
