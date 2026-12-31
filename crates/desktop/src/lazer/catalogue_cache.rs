//! Persistent catalogue for one linked store. The digest covers the complete
//! helper response including schema, offsets, media hashes and stable row order.
use super::*;
use serde::Serialize;
use std::{collections::VecDeque, io, sync::Mutex};

#[derive(Serialize, Deserialize)]
struct Summary {
    map: String,
    background: Option<String>,
    offset: i16,
    status: Option<i32>,
    set_status: Option<i32>,
    set_id: Option<String>,
    duration_ms: f64,
    count: usize,
    media: rdc::Block,
}
#[derive(Serialize, Deserialize)]
struct AudioFiles {
    audio: String,
    background: Option<String>,
    hits: [Option<String>; 4],
    samples: std::collections::HashMap<String, String>,
}

pub(super) struct Pages {
    pub(super) ordered: bool,
    pub index: Arc<rdc::Index>,
    pub(super) blocks: Vec<rdc::Block>,
    cache: Mutex<VecDeque<(usize, Arc<Assets>)>>,
}

impl Pages {
    #[cfg(test)]
    pub(super) fn cached(&self) -> usize {
        self.cache.lock().unwrap().len()
    }

    pub fn asset(&self, files: &Path, i: usize) -> Result<Arc<Assets>, String> {
        let mut cache = self.cache.lock().map_err(|_| "Catalogue unavailable")?;
        if let Some((_, a)) = cache.iter().find(|(row, _)| *row == i) {
            return Ok(a.clone());
        }
        let b = *self.blocks.get(i).ok_or("Select a difficulty")?;
        let data = self
            .index
            .read(b)
            .map_err(|_| "Damaged RDC media. Refresh the linked library.")?;
        let audio: AudioFiles = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
        let a = Arc::new(Assets {
            audio: hashed(files, &audio.audio).ok_or("Invalid audio hash")?,
            hits: audio.hits.map(|s| s.and_then(|h| hashed(files, &h))),
            background: audio.background.and_then(|h| hashed(files, &h)),
            samples: audio.samples,
        });
        if cache.len() >= 32 {
            cache.pop_front();
        }
        cache.push_back((i, a.clone()));
        Ok(a)
    }
}

fn build(
    dir: &Path,
    path: &Path,
    rows: &[u8],
    offset: bool,
    source: [u8; 32],
) -> Result<(), String> {
    let rows = ordered_rows(rows, offset)?;
    let mut seen = std::collections::HashSet::new();
    let mut writer = rdc::Writer::new(dir).map_err(|e| e.to_string())?;
    for r in rows {
        if !valid_hash(&r.map) || !valid_hash(&r.audio) {
            return Err("Invalid media hash".into());
        }
        if !seen.insert(r.map.clone()) {
            continue;
        }
        let audio = AudioFiles {
            audio: r.audio,
            background: r.background.clone(),
            hits: r.hits,
            samples: r.samples,
        };
        let media = writer
            .block(&serde_json::to_vec(&audio).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        let summary = Summary {
            map: r.map,
            background: r.background,
            offset: r.online_offset_ms.unwrap_or_default(),
            status: r.status,
            set_status: r.set_status,
            set_id: r.set_id,
            duration_ms: r.duration_ms,
            count: r.count,
            media,
        };
        let fields = [r.title, r.artist, r.creator, r.version];
        writer
            .push(
                &fields,
                &serde_json::to_vec(&summary).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
    }
    if seen.is_empty() {
        return Err("Empty catalogue".into());
    }
    writer.finish(path, source).map_err(|e| e.to_string())
}

pub(super) fn project(
    dir: &Path,
    files: &Path,
    label: Arc<str>,
    index: rdc::Index,
) -> io::Result<Library> {
    let mut lib = Library::new(dir.to_owned());
    let mut blocks = Vec::with_capacity(index.len());
    for page in 0..index.len().div_ceil(rdc::PAGE) {
        index.page(page, |fields, bytes| {
            append(&mut lib, &mut blocks, files, &label, fields, bytes)
        })?;
    }
    attach(&mut lib, files, Arc::new(index), blocks);
    Ok(lib)
}
fn append(
    lib: &mut Library,
    blocks: &mut Vec<rdc::Block>,
    files: &Path,
    label: &Arc<str>,
    fields: &rdc::Text,
    bytes: &[u8],
) -> io::Result<()> {
    let row: Summary = serde_json::from_slice(bytes)?;
    let map = hashed(files, &row.map).ok_or(io::ErrorKind::InvalidData)?;
    let [title, artist, creator, version] = fields.clone();
    lib.maps.push(MapInfo {
        catalogue: ritsu_contracts::Catalogue {
            online_offset_ms: row.offset,
            linked_library: Some(label.clone()),
            thumbnail: row.background.and_then(|h| hashed(files, &h)),
            media_root: Some(files.to_owned()),
            status: row.status,
            set_status: row.set_status,
            set_id: row.set_id,
            ..Default::default()
        },
        title,
        artist,
        creator,
        version,
        source: String::new(),
        difficulty: None,
        favorite: false,
        count: row.count,
        duration_ms: row.duration_ms,
        best: 0,
    });
    lib.files.push(map);
    lib.covers.push(None);
    lib.ids.push(String::new());
    blocks.push(row.media);
    Ok(())
}
fn attach(lib: &mut Library, files: &Path, index: Arc<rdc::Index>, blocks: Vec<rdc::Block>) {
    let pages = Pages {
        ordered: blocks.len() == index.len() && lib.linked.is_none(),
        index,
        blocks,
        cache: Mutex::default(),
    };
    lib.linked = Some(Store {
        files: files.to_owned(),
        assets: vec![],
        pages: Some(Arc::new(pages)),
        single: None,
        alone: false,
    });
}

pub(crate) mod order;
pub(super) fn interactive(
    dir: &Path,
    files: &Path,
    label: Arc<str>,
    path: &Path,
    digest: [u8; 32],
) -> io::Result<Library> {
    let index = rdc::Index::open(path, digest)?;
    if index.len() >= 4096 {
        if let Ok(lib) = order::Pager::open_library(
            dir,
            files,
            label.clone(),
            index,
            &path.with_extension("ranks"),
            digest,
        ) {
            return Ok(lib);
        }
        return project(dir, files, label, rdc::Index::open(path, digest)?);
    }
    project(dir, files, label, index)
}
#[cfg(windows)]
pub(crate) fn partial(root: &Path, dir: &Path, n: usize) -> io::Result<(usize, Library)> {
    let index = rdc::Index::open(&root.join(format!("{n}.rdc")), [1; 32])?;
    let mut lib = Library::new(dir.to_owned());
    let mut blocks = Vec::with_capacity(index.len());
    let label = Arc::from("RDC");
    for page in 0..1_000_000usize.div_ceil(rdc::PAGE) {
        index.page(page, |f, b| {
            append(&mut lib, &mut blocks, dir, &label, f, b)
        })?;
    }
    attach(&mut lib, dir, Arc::new(index), blocks);
    Ok((lib.maps.len(), lib))
}
#[cfg(windows)]
pub(crate) fn eager(root: &Path, dir: &Path, n: usize) -> io::Result<Library> {
    project(
        dir,
        dir,
        Arc::from("RDC"),
        rdc::Index::open(&root.join(format!("{n}.rdc")), [1; 32])?,
    )
}
pub(super) fn load(
    dir: &Path,
    files: &Path,
    bytes: &[u8],
    start: usize,
    label: Arc<str>,
    offset: bool,
) -> Result<Library, String> {
    let path = snapshot_path(dir, files).with_extension("rdc");
    let source = *blake3::hash(bytes).as_bytes();
    let open = || interactive(dir, files, label.clone(), &path, source);
    if let Ok(lib) = open() {
        return Ok(lib);
    }
    build(dir, &path, &bytes[start..], offset, source)?;
    open().map_err(|e| e.to_string())
}

#[cfg(windows)]
pub(crate) fn fixture(root: &Path, n: usize) -> io::Result<()> {
    fixture_with_progress(root, n, &|_| {})
}
#[cfg(windows)]
pub(crate) fn fixture_with_progress(
    root: &Path,
    n: usize,
    report: &dyn Fn(usize),
) -> io::Result<()> {
    let bytes = std::fs::read(root.join("base"))?;
    let rows = ordered_rows(
        &bytes[bytes
            .iter()
            .position(|&b| b == 10)
            .ok_or(io::ErrorKind::InvalidData)?
            + 1..],
        true,
    )
    .map_err(io::Error::other)?;
    if rows.is_empty() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut writer = rdc::Writer::new(root)?;
    let mut base = Vec::new();
    for r in rows {
        let media = writer.block(&serde_json::to_vec(&AudioFiles {
            audio: r.audio,
            background: r.background.clone(),
            hits: r.hits,
            samples: r.samples,
        })?)?;
        let row = Summary {
            map: r.map,
            background: r.background,
            offset: r.online_offset_ms.unwrap_or_default(),
            status: r.status,
            set_status: r.set_status,
            set_id: r.set_id,
            duration_ms: r.duration_ms,
            count: r.count,
            media,
        };
        base.push(([r.title, r.artist, r.creator, r.version], row));
    }
    let mut i = 0;
    let mut start = 0;
    while start < base.len() {
        let mut end = start + 1;
        while end < base.len() && base[end].0[..3] == base[start].0[..3] {
            end += 1;
        }
        for copy in 0..n.div_ceil(base.len()) {
            for (fields, r) in &mut base[start..end] {
                if i >= n {
                    break;
                }
                r.map = format!("{i:064x}");
                r.set_id = Some(format!("{start}-{copy}"));
                writer.push(fields, &serde_json::to_vec(&r)?)?;
                i += 1;
                if i % 4096 == 0 {
                    report(i)
                }
            }
        }
        start = end;
    }
    assert_eq!(i, n);
    writer.finish(&root.join(format!("{n}.rdc")), [1; 32])
}
