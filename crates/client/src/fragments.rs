//! CPU-only editing of the static legacy scorebar background.
//! The source revision and segmentation version make masks reproducible.
//! A recipe contains no local path, image data or undo history.
mod archive;
mod mask;
#[cfg(test)]
mod tests;

use image::RgbaImage;
use mask::Layer;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// Original logical x, y, width and height, rounded outwards.
    pub bounds: [i32; 4],
    /// Logical translation from the immutable source.
    pub offset: [i32; 2],
    /// Connected components in the highest available density.
    pub parts: usize,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Recipe {
    version: u32,
    source_blake3: String,
    scorebar_bg: Vec<[i32; 2]>,
}

pub struct Editor {
    source: PathBuf,
    revision: String,
    primary: Layer,
    secondary: Option<Layer>,
    groups: Vec<Group>,
    undo: Vec<Vec<Group>>,
    redo: Vec<Vec<Group>>,
}

impl Editor {
    pub fn open(source: &Path) -> Result<Self, String> {
        let files = archive::Files::load(source)?;
        let source = source.canonicalize().map_err(|e| e.to_string())?;
        let sd = files.layer("scorebar-bg.png", 1)?;
        let hd = files.layer("scorebar-bg@2x.png", 2)?;
        let (primary, secondary) = match (sd, hd) {
            (Some(mut sd), Some(hd)) => {
                sd.pair_with(&hd)?;
                (hd, Some(sd))
            }
            (Some(layer), None) | (None, Some(layer)) => (layer, None),
            (None, None) => return Err("No scorebar-bg.png or scorebar-bg@2x.png found.".into()),
        };
        let groups = primary
            .regions
            .iter()
            .map(|r| r.group(primary.density))
            .collect();
        Ok(Self {
            source,
            revision: files.revision(),
            primary,
            secondary,
            groups,
            undo: Vec::new(),
            redo: Vec::new(),
        })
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

    /// Inclusive [min_x, min_y, max_x, max_y], before checking for collisions.
    pub fn limits(&self, index: usize) -> [i32; 4] {
        if index >= self.groups.len() {
            return [0; 4];
        }
        let mut range = self.primary.limits(index);
        if let Some(sd) = &self.secondary {
            let other = sd.limits(index);
            range = [
                range[0].max(other[0]),
                range[1].max(other[1]),
                range[2].min(other[2]),
                range[3].min(other[3]),
            ];
        }
        range
    }

    fn validate(&self, next: &[Group]) -> Result<(), String> {
        for (i, g) in next.iter().enumerate() {
            let [l, t, r, b] = self.limits(i);
            let [x, y] = g.offset;
            if !(l..=r).contains(&x) || !(t..=b).contains(&y) {
                return Err("The move would leave the scorebar canvas.".into());
            }
        }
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
        let mut next = self.groups.clone();
        next.get_mut(index).ok_or("Unknown shape.")?.offset = offset;
        self.validate(&next)?;
        self.commit(next);
        Ok(())
    }
    pub fn reset(&mut self) -> bool {
        let mut next = self.groups.clone();
        for g in &mut next {
            g.offset = [0, 0];
        }
        self.commit(next)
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
        let recipe = Recipe {
            version: 1,
            source_blake3: self.revision.clone(),
            scorebar_bg: self.groups.iter().map(|g| g.offset).collect(),
        };
        serde_json::to_string_pretty(&recipe).expect("recipe uses only integers and strings")
    }

    pub fn restore(&mut self, json: &str) -> Result<(), String> {
        if json.len() > 64 * 1024 {
            return Err("Recipe exceeds 64 KiB.".into());
        }
        let recipe: Recipe = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if recipe.version != 1
            || recipe.source_blake3 != self.revision
            || recipe.scorebar_bg.len() != self.groups.len()
        {
            return Err("Recipe does not match this skin revision or editor version.".into());
        }
        let mut next = self.groups.clone();
        for (g, offset) in next.iter_mut().zip(recipe.scorebar_bg) {
            g.offset = offset;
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
