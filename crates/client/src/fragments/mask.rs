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

    pub(super) fn logical(self, d: i32) -> [i32; 4] {
        let x = self.left / d;
        let y = self.top / d;
        [
            x,
            y,
            (self.right + d - 1) / d - x,
            (self.bottom + d - 1) / d - y,
        ]
    }
}

// Cluster order must remain identical to v1. Keep a native label per pixel:
// independent pieces may be nested, and can never be recovered by box alone.
struct Cluster {
    bounds: Region,
    islands: Vec<(usize, Region)>,
}

fn regions(image: &RgbaImage) -> Result<(Vec<Cluster>, Vec<u16>), String> {
    let (w, h) = image.dimensions();
    let mut labels: Vec<u16> = image
        .pixels()
        .map(|p| if p[3] == 0 { u16::MAX } else { 0 })
        .collect();
    let mut stack = Vec::new();
    let mut groups: Vec<Cluster> = Vec::new();
    let mut parts = 0;
    for start in 0..w * h {
        if labels[start as usize] != 0 {
            continue;
        }
        parts += 1;
        if parts > MAX_PARTS {
            return Err("Too many separate shapes in scorebar-bg (limit 512).".into());
        }
        let mut region = Region::pixel((start % w) as i32, (start / w) as i32);
        labels[start as usize] = parts as u16;
        stack.push(start);
        while let Some(p) = stack.pop() {
            let (x, y) = (p % w, p / w);
            region.extend(Region::pixel(x as i32, y as i32));
            for row in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for col in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    let i = row * w + col;
                    if labels[i as usize] == 0 {
                        labels[i as usize] = parts as u16;
                        stack.push(i);
                    }
                }
            }
        }
        let mut islands = vec![(parts, region)];
        while let Some(i) = groups.iter().position(|g| g.bounds.touches(region)) {
            let other = groups.swap_remove(i);
            region.extend(other.bounds);
            region.parts += other.bounds.parts;
            islands.extend(other.islands);
        }
        islands.sort_by_key(|&(label, _)| label);
        groups.push(Cluster {
            bounds: region,
            islands,
        });
    }
    if groups.is_empty() {
        return Err("scorebar-bg has no visible pixels.".into());
    }
    groups.sort_by_key(|g| (g.bounds.left, g.bounds.top));
    Ok((groups, labels))
}

// No left-to-right guessing. An ambiguous pair of whole clusters prevents
// opening, but ambiguous islands merely disable splitting that one cluster.
fn match_sd(sd: &[Region], hd: &[Region]) -> Option<Vec<usize>> {
    if sd.len() != hd.len() {
        return None;
    }
    let mut used = vec![false; sd.len()];
    let mut order = Vec::new();
    for &target in hd {
        let mut candidates = sd.iter().enumerate().filter(|(_, r)| r.matches_hd(target));
        let (index, _) = candidates.next()?;
        if candidates.next().is_some() || used[index] {
            return None;
        }
        used[index] = true;
        order.push(index);
    }
    Some(order)
}

pub(super) struct Layer {
    pub name: String,
    pub source: RgbaImage,
    pub density: i32,
    clusters: Vec<Cluster>,
    labels: Vec<u16>,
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
        let (clusters, labels) = regions(&source)?;
        Ok(Self {
            name,
            source,
            density,
            clusters,
            labels,
            regions: Vec::new(),
        })
    }

    /// Assign one stable id to each independently movable mask. Keep the v1
    /// group index as the first id, including after a later split.
    pub fn prepare(&mut self, mut sd: Option<&mut Self>) -> Result<Vec<Vec<usize>>, String> {
        let hd = std::mem::take(&mut self.clusters);
        let mut groups = Vec::new();
        let mut next = hd.len();
        let mut primary = [0; MAX_PARTS + 1];
        let mut secondary = [0; MAX_PARTS + 1];
        let mut paired = Vec::new();
        if let Some(other) = sd.as_ref() {
            let mismatch = "Cannot safely match scorebar-bg shapes across SD and HD.";
            if other.source.width() * 2 != self.source.width()
                || other.source.height() * 2 != self.source.height()
            {
                return Err(mismatch.into());
            }
            let bounds =
                |clusters: &[Cluster]| clusters.iter().map(|c| c.bounds).collect::<Vec<_>>();
            paired = match_sd(&bounds(&other.clusters), &bounds(&hd)).ok_or(mismatch)?;
        }
        for (i, cluster) in hd.iter().enumerate() {
            let low = sd.as_ref().map(|other| &other.clusters[paired[i]]);
            let islands = |c: &Cluster| c.islands.iter().map(|(_, r)| *r).collect::<Vec<_>>();
            let order = low.and_then(|c| match_sd(&islands(c), &islands(cluster)));
            let split = low.is_none() || order.is_some();
            let mut ids = vec![i];
            if split {
                for _ in 1..cluster.islands.len() {
                    ids.push(next);
                    next += 1;
                }
            }
            for (j, &(label, _)) in cluster.islands.iter().enumerate() {
                primary[label] = if split { ids[j] } else { i };
            }
            if let Some(low) = low {
                if let Some(order) = order {
                    for (j, k) in order.into_iter().enumerate() {
                        secondary[low.islands[k].0] = ids[j];
                    }
                } else {
                    for &(label, _) in &low.islands {
                        secondary[label] = i;
                    }
                }
            }
            groups.push(ids);
        }
        self.remap(hd, &primary);
        if let Some(low) = &mut sd {
            let clusters = std::mem::take(&mut low.clusters);
            low.remap(clusters, &secondary);
        }
        Ok(groups)
    }

    fn remap(&mut self, clusters: Vec<Cluster>, ids: &[usize]) {
        let mut parts: Vec<Option<Region>> = vec![None; ids.iter().max().unwrap() + 1];
        for (label, bounds) in clusters.into_iter().flat_map(|c| c.islands) {
            let slot = &mut parts[ids[label]];
            if let Some(r) = slot {
                r.extend(bounds);
                r.parts += 1;
            } else {
                *slot = Some(bounds);
            }
        }
        self.regions = parts
            .into_iter()
            .map(|r| r.expect("contiguous part IDs"))
            .collect();
        for label in &mut self.labels {
            if *label != u16::MAX {
                *label = ids[*label as usize] as u16;
            }
        }
    }

    pub fn count(&self, id: usize) -> usize {
        self.regions[id].parts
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
        groups.iter().position(|g| {
            g.members.iter().any(|&(id, [dx, dy])| {
                let sx = x as i32 - dx * self.density;
                let sy = y as i32 - dy * self.density;
                let r = self.regions[id];
                (r.left..r.right).contains(&sx)
                    && (r.top..r.bottom).contains(&sy)
                    && self.labels[sy as usize * self.source.width() as usize + sx as usize]
                        == id as u16
            })
        })
    }

    // Only called after checking all logical offsets against both densities.
    pub fn bake(&self, groups: &[Group]) -> Result<RgbaImage, String> {
        let mut offsets = vec![None; self.regions.len()];
        for &(id, offset) in groups.iter().flat_map(|g| &g.members) {
            offsets[id] = Some(offset.map(|v| v * self.density));
        }
        let mut out = self.source.clone();
        for p in out.pixels_mut() {
            p[3] = 0;
        }
        let width = self.source.width() as usize;
        for (i, &id) in self.labels.iter().enumerate() {
            if id == u16::MAX {
                continue;
            }
            let Some([dx, dy]) = offsets[id as usize] else {
                continue;
            };
            let x = (i % width) as i32;
            let y = (i / width) as i32;
            let dest = out.get_pixel_mut((x + dx) as u32, (y + dy) as u32);
            if dest[3] != 0 {
                return Err("The move would overlap another shape.".into());
            }
            *dest = *self.source.get_pixel(x as u32, y as u32);
        }
        Ok(out)
    }
}
