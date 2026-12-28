//! Read-only native index. Never insert these paths into the standard carousel.
use crate::{catalogue, lazer};
use ritsu_contracts::{Catalogue, MapInfo};
use rosu_map::section::general::{GameMode, General};
use serde::Deserialize;
use std::{
    collections::HashSet,
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
};
use walkdir::WalkDir;

#[derive(Clone, Debug)]
pub struct Entry {
    pub title: String,
    pub mode: GameMode,
    pub cover: Option<PathBuf>,
    pub info: Box<MapInfo>,
    pub path: PathBuf,
    pub audio: PathBuf,
    pub online_offset_ms: i16,
    id: blake3::Hash,
}

pub(super) fn bytes(path: &Path) -> Option<Vec<u8>> {
    let file = fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > 8_000_000 {
        return None;
    }
    let mut data = Vec::new();
    file.take(8_000_001).read_to_end(&mut data).ok()?;
    (data.len() <= 8_000_000).then_some(data)
}

impl Entry {
    pub fn id(&self) -> String {
        self.id.to_hex().to_string()
    }
    pub fn read(&self) -> Result<Vec<u8>, String> {
        // Both paths were canonical at discovery. Reject redirected parents on retry.
        for path in [&self.path, &self.audio] {
            if path.canonicalize().ok().as_ref() != Some(path) || !path.is_file() {
                return Err(
                    "Missing or redirected beatmap or audio file. Refresh the list.".into(),
                );
            }
        }
        bytes(&self.path)
            .filter(|b| blake3::hash(b) == self.id)
            .ok_or_else(|| "Beatmap changed. Refresh the list.".into())
    }
}

#[derive(Clone, Copy)]
pub(super) struct Mode {
    pub game: GameMode,
    pub short_name: &'static str,
    pub flag: &'static str,
}

pub(super) fn single(path: &Path, mode: Mode) -> Option<Entry> {
    entry(path.canonicalize().ok()?, None, &[mode])
}
fn entry(path: PathBuf, linked: Option<(PathBuf, i16)>, modes: &[Mode]) -> Option<Entry> {
    let data = bytes(&path)?;
    // Skip full object decoding for unrelated modes.
    let general: General = rosu_map::from_bytes(&data).ok()?;
    if !modes.iter().any(|mode| mode.game == general.mode) {
        return None;
    }
    let linked_source = linked.is_some();
    let (audio, online_offset_ms) = match linked {
        Some(media) => media,
        None => {
            let name = general.audio_file.trim_matches('"');
            let rel = Path::new(name);
            if name.contains(':')
                || !rel
                    .components()
                    .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
            {
                return None;
            }
            let base = path.parent()?;
            (lazer::checked(base, &base.join(rel))?, 0)
        }
    };
    let map = rosu_map::Beatmap::from_bytes(&data).ok()?;
    if !(1..=50_000).contains(&map.hit_objects.len()) {
        return None;
    }
    let media_root = path.parent()?.to_path_buf();
    let cover = if linked_source {
        None
    } else {
        let name = Path::new(&map.background_file);
        if name
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
            && !map.background_file.contains(':')
        {
            lazer::checked(&media_root, &media_root.join(name))
        } else {
            None
        }
    };
    Some(Entry {
        mode: map.mode,
        cover: cover.clone(),
        info: Box::new(MapInfo {
            catalogue: Catalogue {
                online_offset_ms,
                media_root: Some(media_root),
                thumbnail: cover,
                ..Default::default()
            },
            artist: map.artist.clone(),
            title: map.title.clone(),
            version: map.version.clone(),
            creator: map.creator,
            source: map.source,
            best: 0,
            favorite: false,
            difficulty: None,
            duration_ms: 0.,
            count: map.hit_objects.len(),
        }),
        title: format!("{} · {} [{}]", map.artist, map.title, map.version),
        path,
        audio,
        online_offset_ms,
        id: blake3::hash(&data),
    })
}

fn local(root: &Path, modes: &[Mode]) -> Result<Vec<Entry>, String> {
    let root = root.canonicalize().map_err(|e| e.to_string())?;
    Ok(WalkDir::new(&root)
        .max_depth(5)
        .sort_by_file_name()
        .into_iter()
        .filter_map(Result::ok)
        .filter(|e| {
            e.file_type().is_file()
                && e.path()
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("osu"))
        })
        .filter_map(|e| entry(lazer::checked(&root, e.path())?, None, modes))
        .collect())
}

#[derive(Deserialize)]
struct LegacyRow {
    map: String,
    audio: String,
    background: Option<String>,
    online_offset_ms: i16,
}

fn linked(files: &Path, data: &[u8], mode: Mode) -> Result<Vec<Entry>, String> {
    let mut lines = data
        .split(|b| *b == b'\n')
        .filter(|line| !line.iter().all(u8::is_ascii_whitespace));
    let header: serde_json::Value =
        serde_json::from_slice(lines.next().ok_or("Missing Realm schema header")?)
            .map_err(|e| e.to_string())?;
    if header["mode"] != mode.short_name {
        return Err("Update the bundled lazer reader for this ruleset.".into());
    }
    let resolve = |hash: &str| lazer::checked(files, &lazer::hashed(files, hash)?);
    let label: std::sync::Arc<str> = lazer::provenance(files.parent().unwrap_or(files)).into();
    let mut entries = Vec::new();
    for line in lines {
        let full = serde_json::from_slice::<lazer::Row>(line).ok();
        let (map, audio, offset, cover) = if let Some(row) = &full {
            (
                resolve(&row.map),
                resolve(&row.audio),
                row.online_offset_ms.unwrap_or_default(),
                row.background.as_deref().and_then(resolve),
            )
        } else {
            let row: LegacyRow = serde_json::from_slice(line).map_err(|e| e.to_string())?;
            (
                resolve(&row.map),
                resolve(&row.audio),
                row.online_offset_ms,
                row.background.as_deref().and_then(resolve),
            )
        };
        if let (Some(map), Some(audio)) = (map, audio) {
            if let Some(mut item) = entry(map, Some((audio, offset)), &[mode]) {
                let info = &mut item.info;
                info.catalogue.media_root = Some(files.to_owned());
                info.catalogue.linked_library = Some(label.clone());
                info.catalogue.thumbnail = cover.clone();
                item.cover = cover;
                if let Some(row) = full {
                    info.catalogue.status = row.status;
                    info.catalogue.set_status = row.set_status;
                    info.catalogue.set_id = row.set_id;
                    info.title = row.title;
                    info.artist = row.artist;
                    info.version = row.version;
                    info.creator = row.creator;
                    item.title = format!("{} · {} [{}]", info.artist, info.title, info.version);
                }
                entries.push(item);
            }
        }
    }
    Ok(entries)
}

pub(super) fn scan(
    mode: Mode,
    profile: &Path,
    link: Option<&Path>,
    folder: Option<&Path>,
) -> Result<Vec<Entry>, String> {
    let downloads = profile.join("downloads");
    let source = if let Some(root) = link {
        (|| {
            let files = root
                .join("files")
                .canonicalize()
                .map_err(|e| e.to_string())?;
            linked(&files, &lazer::read_helper(root, Some(mode.flag))?, mode)
        })()
    } else {
        folder
            .map(|path| local(path, &[mode]))
            .unwrap_or_else(|| Ok(Vec::new()))
    };
    let imported = if downloads.is_dir() {
        catalogue::check_root(profile, &downloads)?;
        let root = downloads.canonicalize().map_err(|e| e.to_string())?;
        let mut rows = local(&root, &[mode])?;
        for entry in &mut rows {
            entry.info.catalogue.set_id = catalogue::download_set(&root, &entry.path);
        }
        rows
    } else {
        Vec::new()
    };
    let others = crate::sources::read(profile);
    let others = others.iter().filter_map(|root| {
        if !lazer::valid_root(root) {
            return local(root, &[mode]).ok();
        }
        let files = root.join("files").canonicalize().ok()?;
        let rows = lazer::read_helper(root, Some(mode.flag)).ok()?;
        linked(&files, &rows, mode).ok()
    });
    let imported: Vec<_> = imported.into_iter().chain(others.flatten()).collect();
    // A disconnected source must not prevent playing a local import.
    let mut entries = match source {
        Err(error) if imported.is_empty() => return Err(error),
        Err(_) => Vec::new(),
        Ok(rows) => rows,
    };
    entries.extend(imported);
    let mut seen = HashSet::new();
    entries.retain(|e| seen.insert(e.id));
    entries.sort_by_cached_key(|e| e.title.to_lowercase());
    Ok(entries)
}

pub(super) fn ids(root: &Path) -> Result<Vec<String>, String> {
    Ok(local(
        root,
        &[
            crate::taiko_maps::MODE,
            crate::catch_maps::MODE,
            crate::mania_maps::MODE,
        ],
    )?
    .into_iter()
    .map(|e| e.id.to_hex().to_string())
    .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catch_maps, taiko_maps};
    const STANDARD: &str = include_str!("../../../fixtures/pulse.osu");

    #[test]
    fn native_only_safe_paths_and_changed_chart() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("set");
        fs::create_dir(&folder).unwrap();
        let native = STANDARD.replace("Mode: 0", "Mode: 1");
        fs::write(folder.join("map.osu"), &native).unwrap();
        fs::write(folder.join("standard.osu"), STANDARD).unwrap();
        fs::write(folder.join("pulse.wav"), []).unwrap();
        fs::write(tmp.path().join("outside.wav"), []).unwrap();
        fs::write(
            folder.join("escape.osu"),
            native
                .replace("pulse.wav", "../outside.wav")
                .replace("Pulse", "Escape"),
        )
        .unwrap();
        let rows = scan(taiko_maps::MODE, tmp.path(), None, Some(&folder)).unwrap();
        assert_eq!(rows.len(), 1);
        assert!(rows[0].title.contains("First Light"));
        assert_eq!(rows[0].read().unwrap(), native.as_bytes());
        fs::write(folder.join("map.osu"), STANDARD).unwrap();
        assert!(rows[0].read().is_err());
    }

    #[test]
    fn hash_store_uses_linked_audio_and_checks_mode() {
        let tmp = tempfile::tempdir().unwrap();
        let files = tmp.path().canonicalize().unwrap();
        let map = "ab".repeat(32);
        let audio = "cd".repeat(32);
        let native = STANDARD.replace("Mode: 0", "Mode: 1");
        for (hash, data) in [(&map, native.as_str()), (&audio, "sample")] {
            let path = lazer::hashed(&files, hash).unwrap();
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, data).unwrap();
        }
        let row = serde_json::json!({"map":map,"audio":audio,"online_offset_ms":-10});
        let data = format!("{{\"mode\":\"taiko\"}}\n{row}\n");
        let entries = linked(&files, data.as_bytes(), taiko_maps::MODE).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].online_offset_ms, -10);
        assert_eq!(entries[0].audio, lazer::hashed(&files, &audio).unwrap());
        assert!(linked(
            &files,
            data.replace("taiko", "osu").as_bytes(),
            taiko_maps::MODE
        )
        .is_err());
        let full = serde_json::json!({"map":map,"audio":audio,"background":audio,"online_offset_ms":-11,"status":4,"setStatus":1,"setId":"set","title":"Realm title","artist":"Realm artist","creator":"Realm mapper","version":"Oni","count":1,"duration_ms":9000,"hits":[null,null,null,null]});
        let full_data = format!("{{\"mode\":\"taiko\"}}\n{full}\n");
        let linked_rows = linked(&files, full_data.as_bytes(), taiko_maps::MODE).unwrap();
        let info = &linked_rows[0].info;
        assert_eq!(info.title, "Realm title");
        assert_eq!(info.catalogue.status, Some(4));
        assert_eq!(info.catalogue.set_status, Some(1));
        assert_eq!(info.catalogue.set_id.as_deref(), Some("set"));
        assert_eq!(info.catalogue.thumbnail, lazer::hashed(&files, &audio));
        assert_eq!(info.catalogue.online_offset_ms, -11);
        let catch_data = data.replace("taiko", "fruits");
        assert!(linked(&files, catch_data.as_bytes(), catch_maps::MODE)
            .unwrap()
            .is_empty());
        fs::write(&entries[0].path, STANDARD.replace("Mode: 0", "Mode: 2")).unwrap();
        let catches = linked(&files, catch_data.as_bytes(), catch_maps::MODE).unwrap();
        assert_eq!(catches.len(), 1);
        assert_eq!(catches[0].online_offset_ms, -10);
        assert!(linked(&files, data.as_bytes(), catch_maps::MODE).is_err());
        assert!(linked(&files, data.as_bytes(), taiko_maps::MODE)
            .unwrap()
            .is_empty());
    }
}
