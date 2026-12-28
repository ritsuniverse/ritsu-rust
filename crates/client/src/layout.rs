//! Read-only projection of RitsuInterfaceSet, RitsuInterfaceVersion and SkinLayoutInfo.
//! Keep original bytes, including other screens, unsupported components and future formats.
use crate::SkinArchive;
use ritsu_contracts::run::Element;
use serde_json::Value;
use std::fmt::Write;
use std::io::Read;
use std::path::{Path, PathBuf};

mod drawable;
mod pieces;
pub use pieces::HudPiece;
pub(crate) use pieces::PieceSkins;
#[cfg(test)]
mod tests;

const MAX_DOCUMENT: u64 = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum HudZone {
    Playfield,
    Shared,
    Osu,
}

// HUDOverlay paints the playfield skin above both screen containers.
// This differs from the v1 conversion order in RitsuInterfaceVersion.
const ORDER: [HudZone; 3] = [HudZone::Shared, HudZone::Osu, HudZone::Playfield];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum HudKind {
    Health,
    Score,
    Accuracy,
    Progress,
    Combo,
    Rank,
    Keys,
    Timing,
    Judgments,
    Replay,
    Board,
    Mods,
    Pp,
    PpTable,
    UnstableRate,
    Stars,
    Bpm,
    Clicks,
    Pace,
    Unknown,
}

impl HudKind {
    /// What the player shows or hides. The label of a replay has no choice.
    pub(crate) fn element(self) -> Option<Element> {
        Some(match self {
            Self::Health => Element::Health,
            Self::Score => Element::Score,
            Self::Accuracy => Element::Accuracy,
            Self::Progress => Element::Progress,
            Self::Combo => Element::Combo,
            Self::Rank => Element::Grade,
            Self::Keys => Element::Keys,
            Self::Timing => Element::Timing,
            Self::Judgments => Element::Judgements,
            Self::Board => Element::Board,
            Self::Mods => Element::Mods,
            Self::Pp => Element::Pp,
            Self::PpTable => Element::PpTable,
            Self::UnstableRate => Element::UnstableRate,
            Self::Stars => Element::Stars,
            Self::Bpm => Element::Bpm,
            Self::Clicks => Element::Clicks,
            Self::Pace => Element::Pace,
            Self::Replay | Self::Unknown => return None,
        })
    }
    pub fn id(self) -> &'static str {
        match self {
            Self::Health => "hud.health",
            Self::Score => "hud.score",
            Self::Accuracy => "hud.accuracy",
            Self::Progress => "hud.progress",
            Self::Combo => "hud.combo",
            Self::Rank => "hud.rank",
            Self::Keys => "hud.keys",
            Self::Timing => "hud.timing",
            Self::Judgments => "hud.judgments",
            Self::Replay => "hud.replay",
            Self::Board => "hud.board",
            Self::Mods => "hud.mods",
            Self::Pp => "hud.pp",
            Self::PpTable => "hud.pp_table",
            Self::UnstableRate => "hud.unstable_rate",
            Self::Stars => "hud.stars",
            Self::Bpm => "hud.bpm",
            Self::Clicks => "hud.clicks",
            Self::Pace => "hud.pace",
            Self::Unknown => "hud.unknown",
        }
    }
}

#[derive(Clone, Debug)]
pub struct HudNode {
    pub id: String,
    pub kind: HudKind,
    pub zone: HudZone,
    pub anchor: [f32; 2],
    pub origin: [f32; 2],
    pub position: [f32; 2],
    pub scale: [f32; 2],
    pub rotation: f32,
    pub opacity: f32,
    pub visible: bool,
    pub locked: bool,
    pub piece: Option<usize>,
    pub info: Value,
}

#[derive(Clone, Debug, Default)]
pub struct HudLayout {
    pub edits: crate::hud_edit::Edits,
    /// Native binding, expressed in unscaled Legacy coordinates. Only
    /// applied to inherited progress, never to imported component positions.
    pub(crate) progress_offset: [i32; 2],
    pub(crate) progress_linked: bool,
    pub nodes: Vec<HudNode>,
    pub diagnostics: Vec<String>,
    pub pieces: Vec<HudPiece>,
    pub documents: Vec<(PathBuf, Vec<u8>)>,
    sources: [Option<String>; 3],
}

type Zones = [Option<Vec<HudNode>>; 3];

impl HudLayout {
    pub fn inherits(&self, zone: HudZone) -> bool {
        self.sources[zone as usize].is_none()
    }
    pub fn report(&self) -> String {
        let mut out = String::new();
        if self.progress_offset != [0, 0] {
            let _ = writeln!(
                out,
                "Native progress translation {:?} (not in .osk)",
                self.progress_offset
            );
        }
        for (file, bytes) in &self.documents {
            let _ = writeln!(out, "{} · {} bytes", file.display(), bytes.len());
        }
        for p in &self.pieces {
            let _ = writeln!(
                out,
                "{} · {} · {} · {} · {}",
                p.id,
                p.name,
                p.source_id,
                p.image_set,
                p.directory.display()
            );
        }
        for zone in ORDER {
            let _ = writeln!(
                out,
                "{zone:?} · {}",
                self.sources[zone as usize]
                    .as_deref()
                    .unwrap_or("family default")
            );
            for n in self.nodes.iter().filter(|n| n.zone == zone) {
                let piece = n
                    .piece
                    .and_then(|i| self.pieces.get(i))
                    .map(|p| p.id.as_str())
                    .unwrap_or("active skin");
                let _ = writeln!(
                    out,
                    "  {} · {} · {}{}",
                    n.id,
                    n.kind.id(),
                    piece,
                    if n.visible { "" } else { " (hidden)" }
                );
            }
        }
        for d in &self.diagnostics {
            let _ = writeln!(out, "{d}");
        }
        out
    }

    /// Parse once on selection. A present, empty list owns the zone.
    pub fn load(path: Option<&Path>, skin_path: Option<&Path>, prefer_skin: bool) -> Self {
        let mut layout = Self::default();
        let mut skin = Zones::default();
        if let Some(dir) = skin_path {
            match SkinArchive::open(dir) {
                Ok(mut archive) => {
                    for name in ["MainHUDComponents.json", "Playfield.json"] {
                        let result = archive.read_relative(name, MAX_DOCUMENT).and_then(|bytes| {
                            if let Some(bytes) = bytes {
                                let doc = layout.keep(dir.join(name), bytes)?;
                                layout.skin(&doc, name == "Playfield.json", &mut skin)?;
                            }
                            Ok(())
                        });
                        if let Err(e) = result {
                            layout.diagnostics.push(format!("{name}: {e}"))
                        }
                    }
                }
                Err(e) => layout.diagnostics.push(e),
            }
        }
        let mut interface = Zones::default();
        if let Some(path) = path {
            match layout.interface(path) {
                Ok(zones) => interface = zones,
                Err(e) => layout.diagnostics.push(format!("{}: {e}", path.display())),
            }
        }
        let custom_screen = skin[1].is_some() || skin[2].is_some();
        for zone in ORDER {
            let i = zone as usize;
            // RitsuInterfaceLayouts.skinLaysOut treats both HUD containers as one.
            let priority = prefer_skin
                && if zone == HudZone::Playfield {
                    skin[i].is_some()
                } else {
                    custom_screen
                };
            let (source, nodes) = if !priority && interface[i].is_some() {
                ("interface", interface[i].take())
            } else {
                ("skin", skin[i].take())
            };
            if let Some(nodes) = nodes {
                layout.sources[i] = Some(source.into());
                layout.nodes.extend(nodes);
            }
        }
        layout.resolve_pieces();
        layout
    }

    fn keep(&mut self, path: PathBuf, bytes: Vec<u8>) -> Result<Value, String> {
        let parsed = serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes))
            .map_err(|e| e.to_string());
        self.documents.push((path, bytes));
        parsed
    }

    fn interface(&mut self, path: &Path) -> Result<Zones, String> {
        let mut file = if path.is_dir() {
            if path.join("sets").is_dir() {
                path.join("sets/active.json")
            } else {
                path.join("active.json")
            }
        } else {
            path.to_owned()
        };
        let mut doc = self.keep(file.clone(), read(&file)?)?;
        if file
            .file_name()
            .is_some_and(|s| s.eq_ignore_ascii_case("active.json"))
        {
            let id = doc["ID"].as_str().ok_or("Missing active ID")?;
            if matches!(id, "ritsu.lazer" | "ritsu.stable" | "ritsu.g0v0") {
                return Ok(Zones::default());
            }
            if matches!(
                id.to_ascii_lowercase().as_str(),
                "con" | "nul" | "aux" | "prn"
            ) || (id.len() == 4
                && id.as_bytes()[3].is_ascii_digit()
                && ["com", "lpt"]
                    .iter()
                    .any(|prefix| id.to_ascii_lowercase().starts_with(prefix)))
                || id.is_empty()
                || id.len() > 128
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
            {
                return Err("Invalid active ID".into());
            }
            file.set_file_name(format!("{id}.json"));
            let set = self.keep(file.clone(), read(&file)?)?;
            if set["ID"] != id {
                return Err("Active set ID mismatch".into());
            }
            doc = set;
        }
        let version = if doc.get("Gameplay").is_some() || doc.get("PlayMenuStart").is_some() {
            if doc["FormatVersion"] != 1 {
                return Err("Unsupported set version".into());
            }
            if doc["Gameplay"].is_null() {
                return Ok(Zones::default());
            }
            &doc["Gameplay"]
        } else {
            &doc
        };
        self.version(version)
    }

    fn version(&mut self, v: &Value) -> Result<Zones, String> {
        let mut out = Zones::default();
        let id = v["ID"].as_str().unwrap_or("gameplay");
        if id.len() > 128 {
            return Err("Invalid interface ID".into());
        }
        let (shared, osu, field, layers) = match v["FormatVersion"].as_u64() {
            Some(1) => {
                let zones = v["Zones"].as_object().ok_or("Missing Zones")?;
                let mut layers = Vec::new();
                for name in ["Playfield", "SharedHud", "RulesetHud"] {
                    if let Some(zone) = zones.get(name) {
                        for layer in zone.as_array().ok_or("Invalid zone")? {
                            layers.push((layer, Some(name)));
                        }
                    }
                }
                (
                    zones.contains_key("SharedHud"),
                    zones.contains_key("RulesetHud"),
                    zones.contains_key("Playfield"),
                    layers,
                )
            }
            Some(2) => {
                let layers = v["Layers"].as_array().ok_or("Missing Layers")?;
                if layers.is_empty() {
                    return Ok(out);
                }
                let screen = !flag(v, "ScreenFromSkin")?;
                let (shared, osu) = match &v["LegacyScreenZone"] {
                    Value::Null => (screen, screen),
                    z if z == 0 || z == "SharedHud" => (screen, false),
                    z if z == 1 || z == "RulesetHud" => (false, screen),
                    _ => return Err("Invalid LegacyScreenZone".into()),
                };
                (
                    shared,
                    osu,
                    !flag(v, "PlayfieldFromSkin")?,
                    layers.iter().map(|l| (l, None)).collect(),
                )
            }
            _ => return Err("Unsupported interface version".into()),
        };
        if field {
            out[0] = Some(vec![])
        }
        if shared {
            out[1] = Some(vec![])
        }
        if osu {
            out[2] = Some(vec![])
        }
        let mut count = 0;
        for (index, (layer, legacy)) in layers.into_iter().enumerate() {
            let hidden = flag(layer, "Hidden")?;
            let locked = flag(layer, "Locked")?;
            let key = layer["ID"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| index.to_string());
            if key.len() > 128 {
                return Err("Invalid layer ID".into());
            }
            for (i, e) in layer["Elements"]
                .as_array()
                .ok_or("Missing Elements")?
                .iter()
                .enumerate()
            {
                count += 1;
                if count > 4096 {
                    return Err("Too many HUD components".into());
                }
                let (info, follow) = if let Some(name) = legacy {
                    (e, name == "Playfield")
                } else {
                    (&e["Info"], flag(e, "FollowsPlayfield")?)
                };
                if !info.is_object() {
                    return Err("Invalid drawable Info".into());
                }
                let zone = if follow {
                    HudZone::Playfield
                } else if osu {
                    HudZone::Osu
                } else {
                    HudZone::Shared
                };
                if let Some(nodes) = &mut out[zone as usize] {
                    let mut n = self.node(info, zone, format!("{id}/{key}/{i}"));
                    n.visible &= !hidden;
                    n.locked = locked;
                    nodes.push(n);
                }
            }
        }
        Ok(out)
    }

    fn skin(&mut self, doc: &Value, field: bool, out: &mut Zones) -> Result<(), String> {
        if let Some(version) = doc.get("Version").or(doc.get("version"))
            && version != 0
            && version != 1
        {
            return Err("Unsupported skin layout version".into());
        }
        let entries = doc.get("DrawableInfo").or(doc.get("drawable_info"));
        for zone in ORDER {
            if (zone == HudZone::Playfield) != field {
                continue;
            }
            let key = if zone == HudZone::Shared {
                "global"
            } else {
                "osu"
            };
            let values = if doc.is_array() && zone == HudZone::Shared {
                Some(doc)
            } else {
                entries.and_then(|m| m.get(key))
            };
            if let Some(values) = values {
                let items = values.as_array().ok_or("Invalid skin layout")?;
                if items.iter().any(|i| !i.is_object()) {
                    return Err("Invalid drawable".into());
                }
                if items.len() > 4096 {
                    return Err("Too many skin components".into());
                }
                out[zone as usize] = Some(
                    items
                        .iter()
                        .enumerate()
                        .map(|(i, info)| self.node(info, zone, format!("skin/{zone:?}/{i}")))
                        .collect(),
                );
            }
        }
        Ok(())
    }
}

fn flag(value: &Value, key: &str) -> Result<bool, String> {
    value.get(key).map_or(Ok(false), |v| {
        v.as_bool().ok_or_else(|| format!("Invalid {key}"))
    })
}

fn read(file: &Path) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    std::fs::File::open(file)
        .and_then(|f| f.take(MAX_DOCUMENT + 1).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_DOCUMENT {
        return Err("Layout file too large".into());
    }
    Ok(bytes)
}
