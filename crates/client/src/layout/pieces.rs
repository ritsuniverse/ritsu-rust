use super::{HudLayout, drawable, read};
use crate::skin::Skin;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Deserialize)]
pub struct HudPiece {
    #[serde(rename = "ID")]
    pub id: String,
    #[serde(rename = "SourceName")]
    pub name: String,
    #[serde(rename = "SourceSkinID")]
    pub source_id: String,
    #[serde(rename = "ComponentType")]
    pub component: String,
    #[serde(rename = "ImageSet")]
    pub image_set: String,
    #[serde(skip)]
    pub directory: PathBuf,
}

impl HudPiece {
    fn open(root: &Path, id: &str) -> Result<Self, String> {
        if id.len() != 16 || !id.bytes().all(|c| matches!(c,b'0'..=b'9'|b'a'..=b'f')) {
            return Err("invalid piece ID".into());
        }
        let directory = root.join(id);
        let manifest = directory.join("piece.json");
        if directory.is_symlink() || root.is_symlink() || manifest.is_symlink() {
            return Err("linked piece path".into());
        }
        let bytes = read(&manifest)?;
        if bytes.len() > 16384 {
            return Err("piece metadata too large".into());
        }
        let mut piece: Self = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if piece.id != id {
            return Err("piece ID mismatch".into());
        }
        piece.directory = directory;
        Ok(piece)
    }
}

impl HudLayout {
    pub(super) fn resolve_pieces(&mut self) {
        let Some((file, _)) = self.documents.last() else {
            return;
        };
        let Some(parent) = file.parent() else { return };
        let root = if parent.ends_with("sets") || parent.ends_with("gameplay") {
            parent.parent().unwrap_or(parent)
        } else {
            parent
        }
        .join("pieces");
        let mut cache = std::collections::HashMap::new();
        for n in self
            .nodes
            .iter_mut()
            .filter(|n| n.visible && drawable::is_piece(&n.info))
        {
            let id = n.info["settings"]["piece_id"].as_str().unwrap_or_default();
            if let Some(index) = cache.get(id) {
                n.piece = *index;
            } else if cache.len() < 32 {
                match HudPiece::open(&root, id) {
                    Ok(piece) => {
                        n.piece = Some(self.pieces.len());
                        self.pieces.push(piece);
                    }
                    Err(e) => self.diagnostics.push(format!(
                        "{}: piece {id} unavailable ({e}), using active skin",
                        n.id
                    )),
                }
                cache.insert(id.to_owned(), n.piece);
            } else {
                self.diagnostics
                    .push(format!("{}: piece count limit, using active skin", n.id));
            }
            if let Some(i) = n.piece
                && drawable::kind(&self.pieces[i].component) != n.kind
            {
                n.piece = None;
                self.diagnostics
                    .push(format!("{}: component mismatch, using active skin", n.id));
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct PieceSkins(Vec<Option<Skin>>);

impl PieceSkins {
    pub(crate) fn twin(&self) -> Self {
        Self(self.0.iter().map(|s| s.as_ref().map(Skin::twin)).collect())
    }
    pub(crate) fn load(layout: &mut HudLayout) -> Self {
        let mut remaining = 96usize * 1024 * 1024;
        let mut skins = Vec::new();
        for p in &layout.pieces {
            let result = if remaining == 0 {
                Err("piece memory limit".into())
            } else {
                Skin::load(&p.directory).and_then(|skin| {
                    for message in &skin.report().diagnostics {
                        layout.diagnostics.push(format!("{}: {message}", p.id));
                    }
                    if !skin.report().assets.values().any(|a| a.pixels.is_some()) {
                        return Err("no usable images".into());
                    }
                    let Some(rest) = remaining.checked_sub(skin.resident_bytes()) else {
                        remaining = 0;
                        return Err("piece memory limit".into());
                    };
                    remaining = rest;
                    Ok(skin)
                })
            };
            match result {
                Ok(skin) => skins.push(Some(skin)),
                Err(e) => {
                    layout
                        .diagnostics
                        .push(format!("{}: {e}, using active skin", p.name));
                    skins.push(None);
                }
            }
        }
        for node in &mut layout.nodes {
            if let Some(i) = node.piece
                && skins[i].is_none()
            {
                node.piece = None
            }
        }
        Self(skins)
    }
    pub(crate) fn warm(
        &mut self,
        ctx: &egui::Context,
        budget: &mut crate::skin::UploadBudget,
    ) -> bool {
        self.0
            .iter_mut()
            .flatten()
            .all(|skin| skin.warm(ctx, budget))
    }

    pub(crate) fn prepare(&mut self, ctx: &egui::Context) {
        for skin in self.0.iter_mut().flatten() {
            skin.prepare(ctx)
        }
    }
    pub(crate) fn for_piece(&self, index: Option<usize>) -> Option<&Skin> {
        self.0.get(index?)?.as_ref()
    }
}
