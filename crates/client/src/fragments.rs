//! CPU-only editing of the static legacy scorebar background.
//! The source revision and segmentation version make masks reproducible.
//! A recipe contains no local path, image data or undo history.
mod archive;
pub use archive::{export_source, quick_revision, source_revision};
mod mask;
#[cfg(test)]
mod tests;

use image::RgbaImage;
use mask::Layer;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// Logical box relative to the anchor. Add offset to obtain the current box.
    pub bounds: [i32; 4],
    /// Logical translation from the immutable source.
    pub offset: [i32; 2],
    /// Connected components in the highest available density.
    pub parts: usize,
    members: Vec<(usize, [i32; 2])>,
    original: [i32; 4],
}

impl Group {
    /// Stable source part for new progression links. Existing links should
    /// retain their own id when this group absorbs another group.
    pub fn id(&self) -> usize {
        self.members[0].0
    }
    pub fn original_bounds(&self) -> [i32; 4] {
        self.original
    }

    fn new(layer: &Layer, members: Vec<(usize, [i32; 2])>) -> Self {
        let offset = members[0].1;
        let mut original = None;
        let mut current = None;
        let mut parts = 0;
        for &(id, [dx, dy]) in &members {
            let [x, y, w, h] = layer.regions[id].logical(layer.density);
            extend(&mut original, [x, y, w, h]);
            extend(&mut current, [x + dx - offset[0], y + dy - offset[1], w, h]);
            parts += layer.count(id);
        }
        Self {
            members,
            offset,
            bounds: current.unwrap(),
            original: original.unwrap(),
            parts,
        }
    }
}

fn extend(bounds: &mut Option<[i32; 4]>, rect: [i32; 4]) {
    let [x, y, w, h] = rect;
    *bounds = Some(if let Some([l, t, a, b]) = *bounds {
        [
            l.min(x),
            t.min(y),
            (l + a).max(x + w) - l.min(x),
            (t + b).max(y + h) - t.min(y),
        ]
    } else {
        rect
    });
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Recipe {
    version: u32,
    source_blake3: String,
    scorebar_bg: Vec<[i32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    groups: Option<Vec<Vec<usize>>>,
}

pub struct Editor {
    source: PathBuf,
    revision: String,
    primary: Layer,
    secondary: Option<Layer>,
    groups: Vec<Group>,
    automatic: Vec<Group>,
    undo: Vec<Vec<Group>>,
    redo: Vec<Vec<Group>>,
}

impl Editor {
    pub fn open(source: &Path) -> Result<Self, String> {
        let files = archive::Files::load(source)?;
        let revision = files.revision();
        Self::cut(source, &files, revision)
    }
    /// The same when the revision of the skin is known: two images are read.
    pub fn open_known(source: &Path, revision: String) -> Result<Self, String> {
        Self::cut(source, &archive::Files::scorebar(source)?, revision)
    }
    fn cut(source: &Path, files: &archive::Files, revision: String) -> Result<Self, String> {
        let source = source.canonicalize().map_err(|e| e.to_string())?;
        let sd = files.layer("scorebar-bg.png", 1)?;
        let hd = files.layer("scorebar-bg@2x.png", 2)?;
        let (mut primary, mut secondary) = match (sd, hd) {
            (Some(sd), Some(hd)) => (hd, Some(sd)),
            (Some(layer), None) | (None, Some(layer)) => (layer, None),
            (None, None) => return Err("No scorebar-bg.png or scorebar-bg@2x.png found.".into()),
        };
        let ids = primary.prepare(secondary.as_mut())?;
        let automatic: Vec<_> = ids
            .into_iter()
            .map(|ids| Group::new(&primary, ids.into_iter().map(|id| (id, [0, 0])).collect()))
            .collect();
        Ok(Self {
            source,
            revision,
            primary,
            secondary,
            groups: automatic.clone(),
            automatic,
            undo: Vec::new(),
            redo: Vec::new(),
        })
    }

    pub fn group_for_part(&self, id: usize) -> Option<usize> {
        self.groups
            .iter()
            .position(|g| g.members.iter().any(|&(i, _)| i == id))
    }

    pub fn part_offset(&self, id: usize) -> Option<[i32; 2]> {
        self.groups
            .iter()
            .flat_map(|g| &g.members)
            .find_map(|&(i, offset)| (i == id).then_some(offset))
    }

    pub fn is_modified(&self) -> bool {
        self.groups != self.automatic
    }

    pub fn has_moves(&self) -> bool {
        self.groups
            .iter()
            .flat_map(|g| &g.members)
            .any(|&(_, offset)| offset != [0, 0])
    }

    pub fn group(&mut self, indices: &[usize]) -> Result<usize, String> {
        let mut selected = vec![false; self.groups.len()];
        for &i in indices {
            *selected.get_mut(i).ok_or("Unknown shape.")? = true;
        }
        if selected.iter().filter(|&&s| s).count() < 2 {
            return Err("Select at least two different groups.".into());
        }
        let first = selected.iter().position(|&s| s).unwrap();
        let mut next = Vec::new();
        let mut members = Vec::new();
        for (g, include) in self.groups.iter().zip(selected) {
            if include {
                members.extend_from_slice(&g.members);
            } else {
                next.push(g.clone());
            }
        }
        next.insert(first, Group::new(&self.primary, members));
        self.commit(next);
        Ok(first)
    }

    pub fn ungroup_reason(&self, index: usize) -> Option<&'static str> {
        let Some(g) = self.groups.get(index) else {
            return Some("Unknown shape.");
        };
        if g.members.len() > 1 {
            return None;
        }
        if g.parts > 1
            || self
                .secondary
                .as_ref()
                .is_some_and(|sd| sd.count(g.id()) > 1)
        {
            Some(
                "SD and HD components do not match one-to-one. Move them together to preserve both images.",
            )
        } else {
            Some("This shape is one connected component.")
        }
    }

    pub fn can_ungroup(&self, index: usize) -> bool {
        self.ungroup_reason(index).is_none()
    }

    pub fn ungroup(&mut self, index: usize) -> Result<usize, String> {
        if let Some(reason) = self.ungroup_reason(index) {
            return Err(reason.into());
        }
        let selected = &self.groups[index];
        // First recover the original automatic families in a manual merge.
        // A second click splits a family into its matched components.
        let mut buckets = vec![Vec::new(); self.automatic.len()];
        let mut family = vec![0; self.primary.regions.len()];
        for (i, g) in self.automatic.iter().enumerate() {
            for &(id, _) in &g.members {
                family[id] = i;
            }
        }
        for &member in &selected.members {
            buckets[family[member.0]].push(member);
        }
        buckets.retain(|b| !b.is_empty());
        if buckets.len() == 1 {
            buckets = selected.members.iter().map(|&m| vec![m]).collect();
        }
        let mut next = self.groups.clone();
        let restored = buckets.into_iter().map(|b| Group::new(&self.primary, b));
        next.splice(index..=index, restored);
        self.commit(next);
        Ok(index)
    }

    /// Isolate the exact mask, even when another piece lies in its hole.
    pub fn preview_group(&self, index: usize, original: bool) -> RgbaImage {
        let Some(mut group) = self.groups.get(index).cloned() else {
            return RgbaImage::new(1, 1);
        };
        let [mut x, mut y, w, h] = if original {
            for (_, offset) in &mut group.members {
                *offset = [0, 0];
            }
            group.original
        } else {
            group.bounds
        };
        if !original {
            x += group.offset[0];
            y += group.offset[1];
        }
        let image = self.primary.bake(&[group]).expect("committed group");
        let d = self.density();
        image::imageops::crop_imm(
            &image,
            x as u32 * d,
            y as u32 * d,
            w as u32 * d,
            h as u32 * d,
        )
        .to_image()
    }

    pub fn groups(&self) -> &[Group] {
        &self.groups
    }
    pub fn group_at(&self, pixel: [u32; 2]) -> Option<usize> {
        self.primary.pick(pixel, &self.groups)
    }
    pub fn density(&self) -> u32 {
        self.primary.density as u32
    }
    pub fn preview(&self, original: bool) -> RgbaImage {
        if original {
            self.primary.source.clone()
        } else {
            self.primary
                .bake(&self.groups)
                .expect("only valid translations are committed")
        }
    }

    fn part_limits(&self, id: usize) -> [i32; 4] {
        let mut range = self.primary.limits(id);
        if let Some(sd) = &self.secondary {
            let [l, t, r, b] = sd.limits(id);
            range = [
                range[0].max(l),
                range[1].max(t),
                range[2].min(r),
                range[3].min(b),
            ];
        }
        range
    }

    /// Inclusive absolute offsets of the anchor. Every member must fit.
    pub fn limits(&self, index: usize) -> [i32; 4] {
        let Some(g) = self.groups.get(index) else {
            return [0; 4];
        };
        let mut range = self.part_limits(g.id());
        for &(id, [x, y]) in &g.members {
            let [l, t, r, b] = self.part_limits(id);
            let dx = g.offset[0] - x;
            let dy = g.offset[1] - y;
            range = [
                range[0].max(l + dx),
                range[1].max(t + dy),
                range[2].min(r + dx),
                range[3].min(b + dy),
            ];
        }
        range
    }

    fn validate(&self, next: &[Group]) -> Result<(), String> {
        self.primary.bake(next)?;
        if let Some(sd) = &self.secondary {
            sd.bake(next)?;
        }
        Ok(())
    }

    fn commit(&mut self, next: Vec<Group>) -> bool {
        if next == self.groups {
            return false;
        }
        if self.undo.len() >= 50 {
            self.undo.remove(0);
        }
        self.undo.push(std::mem::replace(&mut self.groups, next));
        self.redo.clear();
        true
    }

    pub fn set_offset(&mut self, index: usize, offset: [i32; 2]) -> Result<(), String> {
        let [l, t, r, b] = self.limits(index);
        let [x, y] = offset;
        if !(l..=r).contains(&x) || !(t..=b).contains(&y) {
            return Err("The move would leave the scorebar canvas.".into());
        }
        let mut next = self.groups.clone();
        let g = next.get_mut(index).ok_or("Unknown shape.")?;
        for (_, position) in &mut g.members {
            position[0] += x - g.offset[0];
            position[1] += y - g.offset[1];
        }
        g.offset = offset;
        self.validate(&next)?;
        self.commit(next);
        Ok(())
    }
    pub fn reset(&mut self) -> bool {
        self.commit(self.automatic.clone())
    }

    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        self.redo
            .push(std::mem::replace(&mut self.groups, previous));
        true
    }
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(std::mem::replace(&mut self.groups, next));
        true
    }

    pub fn verify_source(&self) -> Result<(), String> {
        if archive::Files::load(&self.source)?.revision() != self.revision {
            return Err("The source changed. Reopen it before saving.".into());
        }
        Ok(())
    }

    pub fn recipe(&self) -> String {
        // Preserve the v1 JSON byte-for-byte for ungrouped legacy saves.
        let simple = self.groups.len() == self.automatic.len()
            && self.groups.iter().zip(&self.automatic).all(|(g, a)| {
                g.members
                    .iter()
                    .map(|m| m.0)
                    .eq(a.members.iter().map(|m| m.0))
                    && g.members.iter().all(|m| m.1 == g.offset)
            });
        let mut recipe = Recipe {
            version: 1,
            source_blake3: self.revision.clone(),
            scorebar_bg: Vec::new(),
            groups: None,
        };
        if simple {
            recipe.scorebar_bg = self.groups.iter().map(|g| g.offset).collect();
            serde_json::to_string_pretty(&recipe).expect("integer recipe")
        } else {
            recipe.version = 2;
            recipe.scorebar_bg = vec![[0, 0]; self.primary.regions.len()];
            recipe.groups = Some(
                self.groups
                    .iter()
                    .map(|g| {
                        g.members
                            .iter()
                            .map(|&(id, offset)| {
                                recipe.scorebar_bg[id] = offset;
                                id
                            })
                            .collect()
                    })
                    .collect(),
            );
            serde_json::to_string(&recipe).expect("integer recipe")
        }
    }

    pub fn restore(&mut self, json: &str) -> Result<(), String> {
        if json.len() > 64 * 1024 {
            return Err("Recipe exceeds 64 KiB.".into());
        }
        let recipe: Recipe = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let mismatch = "Recipe does not match this skin revision or editor version.";
        if recipe.source_blake3 != self.revision {
            return Err(mismatch.into());
        }
        let count = self.primary.regions.len();
        let offsets = recipe.scorebar_bg;
        let ids = match (recipe.version, recipe.groups) {
            (1, None) if offsets.len() == self.automatic.len() => self
                .automatic
                .iter()
                .map(|g| g.members.iter().map(|m| m.0).collect())
                .collect(),
            (2, Some(groups)) if offsets.len() == count => groups,
            _ => return Err(mismatch.into()),
        };
        let mut used = vec![false; count];
        let mut next = Vec::new();
        for (index, group) in ids.into_iter().enumerate() {
            if group.is_empty() {
                return Err(mismatch.into());
            }
            let mut members = Vec::new();
            for id in group {
                if id >= count || used[id] {
                    return Err(mismatch.into());
                }
                used[id] = true;
                let [x, y] = offsets[if recipe.version == 1 { index } else { id }];
                let [l, t, r, b] = self.part_limits(id);
                if !(l..=r).contains(&x) || !(t..=b).contains(&y) {
                    return Err("Saved shape leaves the canvas.".into());
                }
                members.push((id, [x, y]));
            }
            next.push(Group::new(&self.primary, members));
        }
        if !used.into_iter().all(|u| u) {
            return Err(mismatch.into());
        }
        self.validate(&next)?;
        self.commit(next);
        Ok(())
    }

    /// Publish a new, flattened Legacy archive, never replacing an existing file.
    pub fn export(&self, destination: &Path, name: &str) -> Result<(), String> {
        archive::export(self, destination, name)
    }
}
