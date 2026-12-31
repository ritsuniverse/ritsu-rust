//! Direct, read-only access to lazer's content-addressed file store.
//! Only the metadata crosses the helper's stdout. No exported Songs directory.
use super::*;
use serde::Deserialize;
use std::{path::Path, process::Command, sync::Arc, thread::JoinHandle};

pub(crate) mod catalogue_cache;
#[cfg(test)]
mod latency;
mod rdc;
pub(crate) mod skins;
impl ritsu_client::CatalogueSearch for rdc::Index {
    fn rows(&self) -> usize {
        self.len()
    }
    fn candidates(&self, text: &str) -> Option<Vec<usize>> {
        self.for_filter(text)
    }
}

#[derive(Deserialize)]
pub(super) struct Row {
    #[serde(default)]
    pub(super) online_offset_ms: Option<i16>,
    pub(super) status: Option<i32>,
    #[serde(rename = "setStatus")]
    pub(super) set_status: Option<i32>,
    #[serde(rename = "setId")]
    pub(super) set_id: Option<String>,
    pub(super) title: String,
    pub(super) artist: String,
    pub(super) creator: String,
    pub(super) version: String,
    pub(super) duration_ms: f64,
    pub(super) count: usize,
    pub(super) map: String,
    pub(super) audio: String,
    pub(super) background: Option<String>,
    pub(super) hits: [Option<String>; 4],
    #[serde(default)]
    pub(super) samples: std::collections::HashMap<String, String>,
}

struct Assets {
    audio: PathBuf,
    background: Option<PathBuf>,
    hits: [Option<PathBuf>; 4],
    samples: std::collections::HashMap<String, String>,
}

#[derive(Clone)]
pub struct Store {
    files: PathBuf,
    assets: Vec<Arc<Assets>>,
    pages: Option<Arc<catalogue_cache::Pages>>,
    single: Option<usize>,
    /// It holds one difficulty, whatever its row is.
    alone: bool,
}

pub(crate) fn valid_root(path: &Path) -> bool {
    path.join("client.realm").is_file() && path.join("files").is_dir()
}

pub fn detect() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    #[cfg(windows)]
    let base = std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let base = super::local_data_root();
    if let Some(base) = base {
        for name in ["osu", "torii", "ritsu"] {
            let root = PathBuf::from(&base).join(name);
            if let Ok(ini) = std::fs::read_to_string(root.join("storage.ini")) {
                for line in ini.trim_start_matches('\u{feff}').lines() {
                    if let Some((name, value)) = line.split_once('=') {
                        let override_path = PathBuf::from(value.trim());
                        if name.trim() == "FullPath"
                            && override_path.is_absolute()
                            && valid_root(&override_path)
                        {
                            if !roots.contains(&override_path) {
                                roots.push(override_path);
                            }
                            break;
                        }
                    }
                }
            }
            if valid_root(&root) && !roots.contains(&root) {
                roots.push(root)
            }
        }
    }
    roots
}

fn valid_hash(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit())
}

pub(super) fn hashed(base: &Path, hash: &str) -> Option<PathBuf> {
    if !valid_hash(hash) {
        return None;
    }
    let h = hash.to_ascii_lowercase();
    // Canonical Windows paths use the verbatim prefix. Path::join would
    // normalise the entire prefix three times for every asset. The three
    // appended components are strictly hex, so none can change the root.
    #[cfg(windows)]
    if base.as_os_str().as_encoded_bytes().starts_with(br"\\?\") && base.file_name().is_some() {
        let mut path = std::ffi::OsString::with_capacity(base.as_os_str().len() + 70);
        path.push(base);
        if !base.as_os_str().as_encoded_bytes().ends_with(b"\\") {
            path.push("\\");
        }
        path.push(&h[..1]);
        path.push("\\");
        path.push(&h[..2]);
        path.push("\\");
        path.push(h);
        return Some(path.into());
    }
    Some(base.join(&h[..1]).join(&h[..2]).join(h))
}

pub(super) fn checked(base: &Path, path: &Path) -> Option<PathBuf> {
    path.canonicalize()
        .ok()
        .filter(|p| p.starts_with(base) && p.is_file())
}

impl Store {
    fn len(&self) -> usize {
        if self.single.is_some() {
            1
        } else {
            self.pages
                .as_ref()
                .map_or(self.assets.len(), |p| p.blocks.len())
        }
    }
    pub(super) fn search_index(&self) -> Option<Arc<dyn ritsu_client::CatalogueSearch>> {
        if self.single.is_some() {
            return None;
        }
        let p = self.pages.as_ref()?;
        (p.ordered && p.index.len() == p.blocks.len())
            .then(|| p.index.clone() as Arc<dyn ritsu_client::CatalogueSearch>)
    }
    fn asset(&self, index: usize) -> Result<Arc<Assets>, String> {
        let index = if self.alone { 0 } else { index };
        if index >= self.len() {
            return Err("Select a difficulty".into());
        }
        match &self.pages {
            Some(p) => p.asset(&self.files, self.single.unwrap_or(index)),
            None => Ok(self.assets[index].clone()),
        }
    }
    pub fn sample(&self, index: usize, name: &str) -> Option<PathBuf> {
        let asset = self.asset(index).ok()?;
        let hash = asset.samples.get(&name.to_lowercase())?;
        checked(&self.files, &hashed(&self.files, hash)?)
    }
    pub(super) fn resolve(&self, path: &Path) -> Result<PathBuf, String> {
        checked(&self.files, path).ok_or_else(|| {
            "Missing lazer file. Refresh the linked library or check the storage folder.".into()
        })
    }
    /// For a row of another library.
    pub(super) fn alone(&self, index: usize) -> Result<Self, String> {
        Ok(Self {
            alone: true,
            ..self.selection(index)?
        })
    }
    pub(super) fn selection(&self, index: usize) -> Result<Self, String> {
        if self.alone {
            return Ok(self.clone());
        }
        if index >= self.len() {
            return Err("Select a difficulty".into());
        }
        if self.pages.is_some() {
            return Ok(Self {
                single: Some(self.single.unwrap_or(index)),
                ..self.clone()
            });
        }
        Ok(Self {
            files: self.files.clone(),
            pages: None,
            single: None,
            alone: false,
            assets: vec![self.assets[index].clone()],
        })
    }

    pub(super) fn media(&self, index: usize) -> Result<(PathBuf, Option<PathBuf>), String> {
        let a = self.asset(index)?;
        Ok((
            self.resolve(&a.audio)?,
            a.background
                .as_deref()
                .and_then(|p| checked(&self.files, p)),
        ))
    }

    pub(super) fn hits(&self, index: usize) -> Result<[Option<PathBuf>; 4], String> {
        Ok(self
            .asset(index)?
            .hits
            .each_ref()
            .map(|p| p.as_ref().and_then(|f| checked(&self.files, f))))
    }
}

impl Library {
    pub fn chart(&self, index: usize, audio: &mut Audio) -> Result<Chart, String> {
        let chart = self.load_chart(index)?;
        self.prepare_hits(index, audio)?;
        Ok(chart)
    }
    // A paged store can also append linked slots after a profile download.
    pub(crate) fn linked_for(&self, index: usize) -> Option<&Store> {
        if let Some(extra) = self.files.get(index).and_then(|file| self.others.get(file)) {
            return extra.store.as_ref();
        }
        self.linked.as_ref().filter(|s| {
            index < s.len()
                && self
                    .maps
                    .get(index)
                    .is_some_and(|m| m.catalogue.linked_library.is_some() || s.pages.is_none())
        })
    }
    pub fn select_cover(&mut self, i: usize) -> Result<(), String> {
        if i >= self.covers.len() {
            return Err("Select a difficulty".into());
        }
        if let Some(store) = self.linked_for(i) {
            self.covers[i] = self.maps[i]
                .catalogue
                .thumbnail
                .as_deref()
                .and_then(|p| checked(&store.files, p));
        }
        Ok(())
    }

    // Compute the same content id as an extracted map, only on selection.
    pub fn select_linked(&mut self, i: usize) -> Result<(), String> {
        self.select_cover(i)?;
        if let Some(store) = self.linked_for(i) {
            let path = self.files.get(i).ok_or("Select a difficulty")?;
            if self.ids[i].is_empty() {
                let file = store.resolve(path)?;
                let id = Chart::content_id(&file)?;
                // Realm Length may exclude lead-in time. Replay validation must use
                // the last object's absolute end, including any initial silence.
                if self.path(&id).is_file()
                    || self.maps[i].duration_ms <= 0.
                    || self.maps[i].count == 0
                {
                    let assets = store.asset(i)?;
                    let chart =
                        Chart::load_with_media(&file, Some((store.resolve(&assets.audio)?, None)))?;
                    self.maps[i].duration_ms = chart.info.duration_ms;
                    self.maps[i].count = chart.info.count;
                    self.maps[i].best = self.read(&chart).map_or(0, |r| r.best);
                }
                self.ids[i] = id;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
pub(super) fn from_rows(dir: PathBuf, files: PathBuf, bytes: &[u8]) -> Result<Library, String> {
    parse_rows(dir, files, bytes, None, false)
}

fn decode_chunk(bytes: &[u8], requires_offset: bool) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    for line in bytes.split(|&b| b == b'\n') {
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let row: Row =
            serde_json::from_slice(line).map_err(|e| format!("Invalid lazer metadata: {e}"))?;
        if requires_offset && row.online_offset_ms.is_none() {
            return Err("Missing OnlineOffset in linked catalogue".into());
        }
        rows.push(row);
    }
    Ok(rows)
}

// Split only at record boundaries. Join in input order so the stable sort
// and first occurrence of duplicate hashes match the serial reader.
fn decode_rows(bytes: &[u8], requires_offset: bool) -> Result<Vec<Row>, String> {
    const MIN_CHUNK: usize = 2 * 1024 * 1024;
    let count = (bytes.len() / MIN_CHUNK)
        .min(4)
        .min(std::thread::available_parallelism().map_or(1, usize::from));
    if count < 2 {
        return decode_chunk(bytes, requires_offset);
    }
    std::thread::scope(|scope| {
        let mut tasks = Vec::new();
        let mut rest = bytes;
        let width = bytes.len().div_ceil(count);
        while let Some(tail) = rest.get(width..) {
            let Some(end) = tail.iter().position(|&b| b == b'\n') else {
                break;
            };
            let (chunk, next) = rest.split_at(width + end + 1);
            tasks.push(scope.spawn(move || decode_chunk(chunk, requires_offset)));
            rest = next;
        }
        let last = decode_chunk(rest, requires_offset);
        let mut parts = Vec::new();
        for task in tasks {
            parts.push(task.join().map_err(|_| "Catalogue reader stopped")??);
        }
        parts.push(last?);
        let mut rows = Vec::with_capacity(parts.iter().map(Vec::len).sum());
        for part in parts {
            rows.extend(part);
        }
        Ok(rows)
    })
}

fn ordered_rows(bytes: &[u8], requires_offset: bool) -> Result<Vec<Row>, String> {
    let mut rows = decode_rows(bytes, requires_offset)?;
    // Keep difficulties of a set together in their original order.
    rows.sort_by_cached_key(|r| {
        (
            r.title.to_lowercase(),
            r.artist.to_lowercase(),
            r.creator.to_lowercase(),
        )
    });
    Ok(rows)
}

fn parse_rows(
    dir: PathBuf,
    files: PathBuf,
    bytes: &[u8],
    label: Option<Arc<str>>,
    requires_offset: bool,
) -> Result<Library, String> {
    let mut library = Library::new(dir);
    let mut assets = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let rows = ordered_rows(bytes, requires_offset)?;
    for row in rows {
        let map = hashed(&files, &row.map).ok_or("Invalid beatmap hash")?;
        let audio = hashed(&files, &row.audio).ok_or("Invalid audio hash")?;
        if !seen.insert(row.map) {
            continue;
        }
        let asset = |s: Option<String>| s.and_then(|h| hashed(&files, &h));
        assets.push(Arc::new(Assets {
            audio,
            background: asset(row.background),
            hits: row.hits.map(asset),
            samples: row.samples,
        }));
        library.maps.push(MapInfo {
            catalogue: ritsu_contracts::Catalogue {
                converted: false,
                keys: None,
                online_offset_ms: row.online_offset_ms.unwrap_or_default(),
                linked_library: label.clone(),
                thumbnail: assets.last().and_then(|a| a.background.clone()),
                media_root: Some(files.clone()),
                last_played: None,
                status: row.status,
                set_status: row.set_status,
                set_id: row.set_id,
                ..Default::default()
            },
            source: String::new(),
            difficulty: None,
            favorite: false,
            title: row.title,
            artist: row.artist,
            creator: row.creator,
            version: row.version,
            count: row.count,
            duration_ms: row.duration_ms,
            best: 0,
        });
        library.covers.push(None);
        library.files.push(map);
        library.ids.push(String::new());
    }
    if assets.is_empty() {
        return Err("No standard maps found in this lazer folder.".into());
    }
    library.linked = Some(Store {
        files,
        assets,
        pages: None,
        single: None,
        alone: false,
    });
    Ok(library)
}

fn helper(root: &Path, mode_flag: Option<&str>) -> Result<Command, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let helper = crate::workspace_reload::resources(&exe)
        .unwrap_or_else(|| exe.parent().unwrap().to_owned())
        .join("lazer")
        .join(if cfg!(windows) {
            "Ritsu.Lazer.exe"
        } else {
            "Ritsu.Lazer"
        });
    let mut cmd = Command::new(helper);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.arg(root);
    if let Some(flag) = mode_flag {
        cmd.arg(flag);
    }
    Ok(cmd)
}
pub(super) fn read_helper(root: &Path, mode_flag: Option<&str>) -> Result<Vec<u8>, String> {
    let out = helper(root, mode_flag)?.output().map_err(|e| {
        format!("Cannot run the bundled lazer reader. Check the lazer subfolder. {e}")
    })?;
    if !out.status.success() {
        return Err(format!(
            "Cannot open lazer library. {}",
            String::from_utf8_lossy(&out.stderr)
                .trim()
                .chars()
                .take(350)
                .collect::<String>()
        ));
    }
    Ok(out.stdout)
}

#[derive(Deserialize)]
struct Header {
    layout: String,
    #[serde(rename = "hasOffset")]
    has_offset: bool,
}

pub(super) fn provenance(root: &Path) -> String {
    let mut clients = Vec::new();
    if root.join("game.ini").is_file() {
        clients.push("osu!lazer");
    }
    if root.join("torii.ini").is_file() || root.join("torii-realm-v53.flag").is_file() {
        clients.push("Torii");
    }
    if root.join("ritsu.ini").is_file() {
        clients.push("Ritsu");
    }
    if clients.is_empty() {
        return "Compatible fork".into();
    }
    clients.join(" / ")
}

fn catalogue(dir: &Path, files: &Path, bytes: &[u8], cached: bool) -> Result<Library, String> {
    let split = bytes
        .iter()
        .position(|&b| b == b'\n')
        .ok_or("Missing Realm schema header")?;
    let header: Header = serde_json::from_slice(&bytes[..split])
        .map_err(|e| format!("Unsupported Realm reader: {e}"))?;
    let root = files.parent().ok_or("Invalid storage path")?;
    let label = format!(
        "{} · Realm {}{}",
        provenance(root),
        header.layout,
        if cached { " · Cached" } else { "" }
    );
    let label: Arc<str> = label.into();
    // A read-only profile or a failed cache write must not prevent linking.
    let lib = catalogue_cache::load(
        dir,
        files,
        bytes,
        split + 1,
        label.clone(),
        header.has_offset,
    )
    .or_else(|_| {
        parse_rows(
            dir.to_owned(),
            files.to_owned(),
            &bytes[split + 1..],
            Some(label),
            header.has_offset,
        )
    })?;
    validate_catalogue(lib)
}

fn validate_catalogue(mut lib: Library) -> Result<Library, String> {
    // Validate before replacing a good snapshot, including after a schema change.
    if !(0..lib.maps.len())
        .any(|i| lib.select_linked(i).is_ok() && lib.linked.as_ref().unwrap().media(i).is_ok())
    {
        return Err("No readable beatmaps in the linked storage.".into());
    }
    Ok(lib)
}

/// Bound to the canonical store: another link never finds these hashes.
pub(crate) fn snapshot_path(dir: &Path, files: &Path) -> PathBuf {
    let key = blake3::hash(files.as_os_str().as_encoded_bytes());
    dir.join(format!("linked-{key}.jsonl"))
}

fn snapshot(
    dir: &Path,
    files: &Path,
    fresh: Result<Vec<u8>, String>,
    restore: bool,
) -> Result<Library, String> {
    let path = snapshot_path(dir, files);
    let result = fresh.and_then(|bytes| {
        // Overlap the large write with parsing. Only publish the temporary
        // file after schema, catalogue and media validation have succeeded.
        let (lib, cache) = if bytes.len() >= 4 * 1024 * 1024 {
            std::thread::scope(|scope| {
                let writer = scope.spawn(|| stage_file(&path, &bytes));
                let lib = catalogue(dir, files, &bytes, false)?;
                let cache = writer
                    .join()
                    .map_err(|_| "Cache writer stopped".to_owned())
                    .and_then(|result| result)
                    .and_then(|temp| temp.persist(&path).map(|_| ()).map_err(|e| e.to_string()));
                Ok::<_, String>((lib, cache))
            })?
        } else {
            (catalogue(dir, files, &bytes, false)?, atomic(&path, &bytes))
        };
        if let Err(e) = cache {
            eprintln!("Cannot cache linked catalogue: {e}");
        }
        Ok(lib)
    });
    match result {
        Err(e) if restore => {
            let bytes = std::fs::read(path).map_err(|_| e.clone())?;
            let lib = catalogue(dir, files, &bytes, true).map_err(|_| e.clone())?;
            eprintln!("Using the last readable catalogue: {e}");
            Ok(lib)
        }
        other => other,
    }
}

/// Every row at once, for a library that joins another one.
pub(crate) fn whole(dir: PathBuf, root: &Path) -> Result<Library, String> {
    let mut lib = open_library(dir, root, true)?;
    lib.read_all().map_err(|e| e.to_string())?;
    Ok(lib)
}
pub(crate) use catalogue_cache::order::Names;

pub fn load(dir: PathBuf, root: &Path) -> Result<Library, String> {
    open_library(dir, root, false)
}

// Compare the helper stream with the last known-good JSONL in bounded memory.
// A changed stream is assembled from the matching prefix and the new suffix.
fn compare_stream(
    mut input: impl std::io::Read,
    mut old: std::fs::File,
) -> std::io::Result<Result<[u8; 32], Vec<u8>>> {
    use std::io::{Read, Seek};
    let mut hash = blake3::Hasher::new();
    let mut buf = vec![0; 64 * 1024];
    let mut prev = vec![0; buf.len()];
    let mut matched = 0u64;
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 {
            if old.read(&mut prev[..1])? == 0 {
                return Ok(Ok(*hash.finalize().as_bytes()));
            }
        } else if old.read_exact(&mut prev[..n]).is_ok() && prev[..n] == buf[..n] {
            hash.update(&buf[..n]);
            matched += n as u64;
            continue;
        }
        let mut bytes = Vec::new();
        old.rewind()?;
        old.take(matched).read_to_end(&mut bytes)?;
        if bytes.len() as u64 != matched {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        bytes.extend_from_slice(&buf[..n]);
        input.read_to_end(&mut bytes)?;
        return Ok(Err(bytes));
    }
}

fn refresh(dir: &Path, files: &Path, root: &Path, old: std::fs::File) -> Result<Library, String> {
    use std::{
        io::{BufRead, Read, Seek},
        process::Stdio,
    };
    let mut source = old.try_clone().map_err(|e| e.to_string())?;
    let mut errors = tempfile::tempfile().map_err(|e| e.to_string())?;
    let mut child = helper(root, None)?
        .stdout(Stdio::piped())
        .stderr(errors.try_clone().map_err(|e| e.to_string())?)
        .spawn()
        .map_err(|e| e.to_string())?;
    let compared = compare_stream(child.stdout.take().unwrap(), old);
    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() {
        let mut message = String::new();
        let _ = errors.rewind();
        let _ = errors.take(1024).read_to_string(&mut message);
        return Err(format!("Cannot open lazer library. {}", message.trim()));
    }
    let digest = match compared.map_err(|e| e.to_string())? {
        Err(bytes) => return snapshot(dir, files, Ok(bytes), false),
        Ok(digest) => digest,
    };
    source.rewind().map_err(|e| e.to_string())?;
    let mut head = Vec::new();
    std::io::BufReader::new(&source)
        .take(4096)
        .read_until(b'\n', &mut head)
        .map_err(|e| e.to_string())?;
    let header: Header = serde_json::from_slice(&head).map_err(|e| e.to_string())?;
    let label = format!("{} · Realm {}", provenance(root), header.layout);
    let path = snapshot_path(dir, files).with_extension("rdc");
    if let Some(lib) = catalogue_cache::interactive(dir, files, label.into(), &path, digest)
        .ok()
        .and_then(|lib| validate_catalogue(lib).ok())
    {
        return Ok(lib);
    }
    source.rewind().map_err(|e| e.to_string())?;
    let mut data = Vec::new();
    source.read_to_end(&mut data).map_err(|e| e.to_string())?;
    catalogue(dir, files, &data, false)
}

fn open_library(dir: PathBuf, root: &Path, restore: bool) -> Result<Library, String> {
    if !root.is_absolute() || !root.join("files").is_dir() {
        return Err("Choose a storage folder containing client.realm and files.".into());
    }
    let files = root
        .join("files")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let saved = snapshot_path(&dir, &files);
    if valid_root(root) && saved.with_extension("rdc").is_file() {
        if let Ok(old) = std::fs::File::open(&saved) {
            return refresh(&dir, &files, root, old)
                .or_else(|e| snapshot(&dir, &files, Err(e), restore));
        }
    }
    let fresh = if valid_root(root) {
        read_helper(root, None)
    } else {
        Err("Missing client.realm".into())
    };
    snapshot(&dir, &files, fresh, restore)
}

/// This file, or the first difficulty that can be played.
fn usable(lib: &mut Library, file: Option<&PathBuf>) -> Result<usize, String> {
    if let Some(hash) = file.and_then(|path| path.file_name()?.to_str()) {
        lib.pin_linked([hash]).map_err(|e| e.to_string())?;
    }
    let index = lib.files.iter().position(|p| Some(p) == file).unwrap_or(0);
    if lib.select_linked(index).is_ok() {
        return Ok(index);
    }
    (0..lib.maps.len())
        .find(|&i| lib.select_linked(i).is_ok())
        .ok_or_else(|| "No readable lazer beatmaps. Check the files folder.".into())
}

/// The rows of a linked folder, as they were last read.
pub struct Shared {
    root: PathBuf,
    files: PathBuf,
    rows: Vec<u8>,
    file: Option<PathBuf>,
}
impl Shared {
    pub fn is_of(&self, root: &Path) -> bool {
        self.root == root
    }
}

#[derive(Default)]
pub struct Link {
    pub detected: Vec<PathBuf>,
    pub root: Option<PathBuf>,
    pub revision: u64,
    task: Option<JoinHandle<Result<Library, String>>>,
    skins: Option<JoinHandle<Result<(), String>>>,
    pending: PathBuf,
    local: Option<(Library, usize)>,
}

impl Link {
    // Restore only the destination profile’s own catalogue, bound to its configured store.
    pub(super) fn restore_cached(
        &mut self,
        lib: &mut Library,
        root: PathBuf,
    ) -> Result<(), String> {
        if !root.is_absolute() {
            return Err("Invalid linked profile path".into());
        }
        let files = root
            .join("files")
            .canonicalize()
            .map_err(|e| e.to_string())?;
        let next = snapshot(
            &lib.dir,
            &files,
            Err("Open the destination profile and refresh its lazer library first.".into()),
            true,
        )?;
        self.local = Some((std::mem::replace(lib, next), 0));
        self.root = Some(root);
        self.revision += 1;
        Ok(())
    }

    /// What another profile linked to the same folder can start from.
    pub fn share(&self, lib: &Library, selected: usize) -> Option<Shared> {
        let root = self.root.clone().filter(|_| !self.busy())?;
        lib.linked.as_ref()?;
        let files = root.join("files").canonicalize().ok()?;
        let rows = std::fs::read(snapshot_path(&lib.dir, &files)).ok()?;
        let file = lib.files.get(selected).cloned();
        Some(Shared {
            root,
            files,
            rows,
            file,
        })
    }
    /// The library that was just in use, without reading osu!lazer again.
    pub fn adopt(
        &mut self,
        lib: &mut Library,
        selected: &mut usize,
        shared: &Shared,
    ) -> Result<(), String> {
        let rows = Ok(shared.rows.clone());
        let mut next = snapshot(&lib.dir, &shared.files, rows, false)?;
        let first = usable(&mut next, shared.file.as_ref())?;
        self.local = Some((std::mem::replace(lib, next), *selected));
        self.root = Some(shared.root.clone());
        self.revision += 1;
        *selected = first;
        self.list_skins(&lib.dir, &shared.root);
        Ok(())
    }
    fn list_skins(&mut self, profile: &Path, root: &Path) {
        let (profile, linked) = (profile.to_owned(), root.to_owned());
        self.skins =
            valid_root(root).then(|| std::thread::spawn(move || skins::refresh(&profile, &linked)));
    }

    /// The library that waits behind the link.
    pub fn keep_sources(&mut self, roots: &[PathBuf]) {
        if let Some((lib, selected)) = &mut self.local {
            lib.keep_sources(roots, selected);
        }
    }

    pub fn busy(&self) -> bool {
        self.task.is_some()
    }
    pub fn start(&mut self, dir: PathBuf, root: PathBuf) {
        self.spawn(dir, root, false);
    }
    pub fn spawn(&mut self, dir: PathBuf, root: PathBuf, restore: bool) {
        if self.busy() {
            return;
        }
        self.pending = root.clone();
        self.list_skins(&dir, &root);
        self.task = Some(std::thread::spawn(move || {
            open_library(dir, &root, restore)
        }));
    }
    /// Once the skins of the linked folder are listed, or could not be.
    pub fn poll_skins(&mut self) -> Option<Result<(), String>> {
        if !self.skins.as_ref()?.is_finished() {
            return None;
        }
        let result = self.skins.take()?.join();
        Some(result.unwrap_or_else(|_| Err("Lazer reader stopped.".into())))
    }
    pub fn poll(&mut self, lib: &mut Library, selected: &mut usize) -> Option<Result<(), String>> {
        if !self.task.as_ref()?.is_finished() {
            return None;
        }
        let task = self.task.take()?;
        Some(
            task.join()
                .unwrap_or_else(|_| Err("Lazer reader stopped.".into()))
                .and_then(|mut next| {
                    let first = usable(&mut next, lib.files.get(*selected))?;
                    let config = lib.dir.join("lazer.txt");
                    if self.root.as_ref() != Some(&self.pending) {
                        atomic(
                            &config,
                            self.pending
                                .to_str()
                                .ok_or("Invalid folder name")?
                                .as_bytes(),
                        )?;
                    }
                    let old = std::mem::replace(lib, next);
                    if old.linked.is_none() {
                        self.local = Some((old, *selected))
                    }
                    self.root = Some(self.pending.clone());
                    self.revision += 1;
                    *selected = first;
                    Ok(())
                }),
        )
    }
    pub fn disconnect(&mut self, lib: &mut Library, selected: &mut usize) -> Result<(), String> {
        atomic(&lib.dir.join("lazer.txt"), b"")?;
        skins::keep(&lib.dir, Path::new(""), b"")?;
        if let Some((mut local, index)) = self.local.take() {
            for (id, map) in local.ids.iter().zip(&mut local.maps) {
                if let Ok(record) = lib.read_id(id, map.duration_ms) {
                    map.best = record.best
                }
            }
            *lib = local;
            *selected = index;
        }
        self.root = None;
        self.revision += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schema_capabilities_offsets_and_last_good_catalogue() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let files = root.join("files");
        let profile = root.join("profile");
        let demo = demo(&profile).unwrap();
        let map = "aa".repeat(32);
        let audio = "bb".repeat(32);
        let source = demo.join("pulse.osu");
        let original = Chart::load(&source).unwrap();
        for (hash, path) in [(&map, source), (&audio, original.audio)] {
            let target = hashed(&files, hash).unwrap();
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::copy(path, target).unwrap();
        }
        let mut row = serde_json::json!({"map":map,"audio":audio,"hits":[null,null,null,null],"artist":"Ritsu","title":"Test","creator":"","version":"Pulse","count":16,"duration_ms":13000});
        let data = |layout: &str, offset: bool, row: &serde_json::Value| {
            let header = serde_json::json!({"layout":layout,"hasOffset":offset});
            Ok(format!("{header}\n{row}\n").into_bytes())
        };
        let open = |fresh, restore| snapshot(&profile, &files, fresh, restore);
        assert_eq!(provenance(&root), "Compatible fork");
        std::fs::write(root.join("torii.ini"), "").unwrap();
        assert_eq!(provenance(&root), "Torii");
        let old = open(data("52-compatible", false, &row), false).unwrap();
        let cache = snapshot_path(&profile, &files);
        let previous = std::fs::read(&cache).unwrap();
        let mut bad = previous.clone();
        bad.resize(4 * 1024 * 1024, b' ');
        bad.extend_from_slice(b"broken");
        assert!(open(Ok(bad), false).is_err());
        assert_eq!(std::fs::read(&cache).unwrap(), previous);
        let mut large = previous;
        large.resize(4 * 1024 * 1024, b' ');
        open(Ok(large.clone()), false).unwrap();
        assert_eq!(std::fs::read(&cache).unwrap(), large);
        assert_eq!(
            old.load_chart(0).unwrap().info.catalogue.online_offset_ms,
            0
        );
        std::fs::write(root.join("game.ini"), "").unwrap();
        assert_eq!(provenance(&root), "osu!lazer / Torii");
        assert!(open(data("53+", true, &row), false).is_err());
        row["online_offset_ms"] = 20.into();
        let current = open(data("53+", true, &row), false).unwrap();
        let chart = current
            .selection(0)
            .unwrap()
            .load_chart_with_mods(0, ritsu_contracts::mods::DT)
            .unwrap();
        assert_eq!(chart.id, original.id);
        assert_eq!(chart.config.rate(), 1.5);
        assert_eq!(
            live::time(&Settings::default(), 1030., &chart, chart.config.rate()),
            1000.
        );
        row["future_field"] = true.into();
        row["online_offset_ms"] = (-40).into();
        let future = open(data("54", true, &row), false).unwrap();
        let slow = future
            .load_chart_with_mods(0, ritsu_contracts::mods::HT)
            .unwrap();
        assert_eq!(
            live::time(&Settings::default(), 970., &slow, slow.config.rate()),
            1000.
        );
        assert!(!future.matches_chart(0, &chart).unwrap());
        for invalid in [
            serde_json::json!(40000),
            serde_json::json!("changed"),
            serde_json::Value::Null,
        ] {
            row["online_offset_ms"] = invalid;
            assert!(open(data("55", true, &row), false).is_err());
        }
        assert!(open(Err("incompatible".into()), false).is_err());
        let restored = open(Err("incompatible".into()), true).unwrap();
        assert!(restored.maps[0]
            .catalogue
            .linked_library
            .as_deref()
            .unwrap()
            .contains("Cached"));
        assert_eq!(
            restored
                .load_chart(0)
                .unwrap()
                .info
                .catalogue
                .online_offset_ms,
            -40
        );
        assert!(snapshot(
            &profile,
            &root.join("other"),
            Err("unavailable".into()),
            true
        )
        .is_err());
    }

    #[test]
    fn changed_and_truncated_streams_keep_the_exact_prefix() {
        use std::io::{Seek, Write};
        let previous = vec![42u8; 160000];
        for mut data in [
            previous.clone(),
            vec![42; 77777],
            vec![42; 210000],
            vec![0; 0],
            vec![44; 170000],
        ] {
            let mut file = tempfile::tempfile().unwrap();
            file.write_all(&previous).unwrap();
            file.rewind().unwrap();
            if data.len() > previous.len() {
                data[140000] = 0;
            }
            let result = compare_stream(&data[..], file).unwrap();
            if data == previous {
                assert_eq!(result.unwrap(), *blake3::hash(&data).as_bytes());
            } else {
                assert_eq!(result.unwrap_err(), data);
            }
        }
    }

    #[test]
    fn paged_rows_keep_order_and_load_media_on_demand() {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path();
        let files = dir.join("files");
        let mut bytes = Vec::new();
        for n in 0..265 {
            let row = serde_json::json!({"map":format!("{n:064x}"),"audio":"a".repeat(64),"background":"b".repeat(64),
              "hits":[null,null,null,null],"samples":{"kick.wav":"c".repeat(64)},"title":"Été","creator":"作者",
              "artist":"Ritsu","version":format!("Hard {n}"),"duration_ms":90000,"count":20});
            bytes.extend(format!("{row}\n").bytes());
        }
        let load = || catalogue_cache::load(dir, &files, &bytes, 0, "Test".into(), false).unwrap();
        let lib = load();
        let linked = lib.linked.as_ref().unwrap();
        let pages = linked.pages.as_ref().unwrap();
        assert_eq!(pages.cached(), 0);
        assert_eq!(pages.index.search("ÉTÉ", 3).unwrap(), vec![0, 1, 2]);
        assert_eq!(pages.index.search("作者", 1).unwrap(), vec![0]);
        assert_eq!(pages.index.search("hard 264", 100).unwrap(), vec![264]);
        assert!(pages.index.search("absent", 100).unwrap().is_empty());
        let selected = lib.selection(264).unwrap();
        assert_eq!(pages.cached(), 0);
        assert_eq!(
            selected.linked.unwrap().asset(0).unwrap().samples["kick.wav"],
            "c".repeat(64)
        );
        assert_eq!(pages.cached(), 1);
        for n in 0..64 {
            linked.asset(n).unwrap();
        }
        assert_eq!(pages.cached(), 32);
        let path = snapshot_path(dir, &files).with_extension("rdc");
        assert!(rdc::Index::open(&path, [0; 32]).is_err());
        drop(lib);
        std::fs::write(&path, b"bad").unwrap();
        assert_eq!(load().maps[264].version, "Hard 264");
    }

    #[test]
    fn large_catalogue_preserves_input_order_and_validates_every_chunk() {
        let row = serde_json::json!({"map":"a".repeat(64),"audio":"b".repeat(64),
            "hits":[null,null,null,null],"artist":"Ritsu","title":"Test","creator":"",
            "version":"first","count":16,"duration_ms":13000,"online_offset_ms":0});
        let mut data = format!("{row}\r\n");
        // Force crossings between records without thousands of allocations.
        for n in 0..8 {
            let mut next = row.clone();
            next["version"] = format!("row{n}").into();
            next["title"] = "界".repeat(190_000).into();
            data.push_str(&format!("{next}\r\n\n"));
        }
        let rows = decode_rows(data.as_bytes(), true).unwrap();
        assert_eq!(rows.len(), 9);
        assert_eq!(rows[0].version, "first");
        for (n, item) in rows[1..].iter().enumerate() {
            assert_eq!(item.version, format!("row{n}"));
        }
        data.push_str("invalid");
        assert!(decode_rows(data.as_bytes(), true).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn canonical_hash_paths_match_component_joins() {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().canonicalize().unwrap().join("média");
        let hash = "AB".repeat(32);
        for root in [base.clone(), PathBuf::from(format!("{}\\", base.display()))] {
            let expected = root.join("a").join("ab").join(hash.to_lowercase());
            assert_eq!(
                hashed(&root, &hash).unwrap().as_os_str(),
                expected.as_os_str()
            );
            assert!(hashed(&root, &format!("../{}", "0".repeat(61))).is_none());
        }
    }

    #[test]
    fn hash_paths_are_restricted_to_the_store() {
        let base = Path::new("files");
        let hash = "AB".repeat(32);
        assert_eq!(
            hashed(base, &hash).unwrap(),
            base.join("a/ab").join(hash.to_lowercase())
        );
        assert!(hashed(base, &format!("../{}", "0".repeat(61))).is_none());
        assert!(hashed(base, &"0".repeat(65)).is_none());
    }
    #[test]
    fn linked_files_use_the_same_score_and_replay_as_extracted_maps() {
        let dir = tempfile::tempdir().unwrap();
        let profile = dir.path().join("profile");
        let demo = demo(&profile).unwrap();
        let original = Chart::load(&demo.join("pulse.osu")).unwrap();
        let files = dir.path().canonicalize().unwrap();
        let map = "aa".repeat(32);
        let audio = "bb".repeat(32);
        for (hash, path) in [
            (&map, demo.join("pulse.osu")),
            (&audio, original.audio.clone()),
        ] {
            let target = hashed(&files, hash).unwrap();
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::copy(path, target).unwrap();
        }
        let row = serde_json::json!({"map":map,"audio":audio,"hits":[null,null,null,null],"background":null,"artist":"Ritsu","title":"Test","status":4,"setStatus":1,"setId":"example","creator":"","version":"Pulse","count":16,"duration_ms":13000});
        let mut lib = from_rows(
            profile.clone(),
            files.clone(),
            format!("{row}\n{row}\n").as_bytes(),
        )
        .unwrap();
        assert_eq!(lib.maps.len(), 1);
        assert_eq!(lib.maps[0].catalogue.status, Some(4));
        assert_eq!(lib.maps[0].catalogue.set_status, Some(1));
        lib.select_linked(0).unwrap();
        let chart = lib.chart(0, &mut Audio::default()).unwrap();
        assert_eq!(chart.id, original.id);
        assert_eq!(chart.audio, hashed(&files, &audio).unwrap());
        lib.save(0, 456, vec![Frame::default()]).unwrap();
        let mut downloads = Library::new(profile.clone());
        downloads.scan(&demo).unwrap();
        assert!(crate::catalogue::append(&mut lib, downloads));
        lib.select_linked(1).unwrap();
        assert!(lib.selection(1).unwrap().linked.is_none());
        assert_eq!(lib.load_chart(1).unwrap().audio, original.audio);
        assert!(lib.selection(0).unwrap().linked.is_some());
        assert_eq!(Library::new(profile).read(&original).unwrap().last, 456);
        std::fs::remove_file(chart.audio).unwrap();
        assert!(lib.chart(0, &mut Audio::default()).is_err());
    }
    #[test]
    fn linked_selection_shares_only_the_requested_assets() {
        let dir = tempfile::tempdir().unwrap();
        let files = dir.path().canonicalize().unwrap();
        let map = "aa".repeat(32);
        let audio = "bb".repeat(32);
        let hit = "cc".repeat(32);
        let sample = "dd".repeat(32);
        let cover = "ee".repeat(32);
        for hash in [&map, &audio, &hit, &sample, &cover] {
            let target = hashed(&files, hash).unwrap();
            std::fs::create_dir_all(target.parent().unwrap()).unwrap();
            std::fs::write(target, include_bytes!("../../../fixtures/pulse.osu")).unwrap();
        }
        let row = serde_json::json!({
            "map":map,"audio":audio,"hits":[hit,null,null,null],"background":cover,
            "samples":{"normal-hitnormal.wav":sample},"artist":"Ritsu","title":"B",
            "creator":"","version":"Pulse","count":16,"duration_ms":13000
        });
        let mut other = row.clone();
        other["map"] = "ff".repeat(32).into();
        other["title"] = "A".into();
        let mut lib = from_rows(
            files.join("profile"),
            files.clone(),
            format!("{row}\n{other}").as_bytes(),
        )
        .unwrap();
        lib.select_cover(1).unwrap();
        assert_eq!(lib.covers[1], hashed(&files, &cover));
        assert!(lib.ids[1].is_empty());
        lib.select_linked(1).unwrap();
        let selected = lib.selection(1).unwrap();
        let linked = selected.linked.as_ref().unwrap();
        assert_eq!(linked.assets.len(), 1);
        assert!(Arc::ptr_eq(
            &linked.assets[0],
            &lib.linked.as_ref().unwrap().assets[1]
        ));
        let chart = selected.load_chart(0).unwrap();
        assert!(selected.matches_chart(0, &chart).unwrap());
        assert_eq!(chart.background, hashed(&files, &cover));
        let stamp = || selected.media_stamp(0, &chart).unwrap();
        let before = stamp();
        std::fs::remove_file(hashed(&files, &sample).unwrap()).unwrap();
        let without_sample = stamp();
        assert_ne!(before, without_sample);
        std::fs::remove_file(hashed(&files, &hit).unwrap()).unwrap();
        assert_ne!(without_sample, stamp());
        std::fs::remove_file(hashed(&files, &cover).unwrap()).unwrap();
        assert!(!selected.matches_chart(0, &chart).unwrap());
        std::fs::remove_file(hashed(&files, &audio).unwrap()).unwrap();
        assert!(selected.matches_chart(0, &chart).is_err());
    }
    #[test]
    fn bad_link_keeps_previous_library_and_config() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let ids = app.lib.ids.clone();
        app.command(Action::LinkLazer(dir.path().into()), &mut Audio::default())
            .unwrap();
        let result = loop {
            if let Some(result) = app.link.poll(&mut app.lib, &mut app.selected) {
                break result;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        };
        assert!(result.is_err());
        assert_eq!(ids, app.lib.ids);
        assert!(!dir.path().join("lazer.txt").exists());
    }
}
