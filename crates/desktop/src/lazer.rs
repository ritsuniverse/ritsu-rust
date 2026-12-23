//! Direct, read-only access to lazer's content-addressed file store.
//! Only the metadata crosses the helper's stdout. No exported Songs directory.
use super::*;
use serde::Deserialize;
use std::{path::Path, process::Command, sync::Arc, thread::JoinHandle};

#[derive(Deserialize)]
struct Row {
    status: Option<i32>,
    #[serde(rename = "setStatus")]
    set_status: Option<i32>,
    #[serde(rename = "setId")]
    set_id: Option<String>,
    title: String,
    artist: String,
    creator: String,
    version: String,
    duration_ms: f64,
    count: usize,
    map: String,
    audio: String,
    background: Option<String>,
    hits: [Option<String>; 4],
    #[serde(default)]
    samples: std::collections::HashMap<String, String>,
}

struct Assets {
    audio: PathBuf,
    background: Option<PathBuf>,
    hits: [Option<PathBuf>; 4],
    samples: std::collections::HashMap<String, String>,
}

pub struct Store {
    files: PathBuf,
    assets: Vec<Arc<Assets>>,
}

fn valid_root(path: &Path) -> bool {
    path.join("client.realm").is_file() && path.join("files").is_dir()
}

pub fn detect() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(base) = std::env::var_os("APPDATA") {
        let root = PathBuf::from(base).join("osu");
        if let Ok(ini) = std::fs::read_to_string(root.join("storage.ini")) {
            for line in ini.trim_start_matches('\u{feff}').lines() {
                if let Some((name, value)) = line.split_once('=') {
                    let override_path = PathBuf::from(value.trim());
                    if name.trim() == "FullPath"
                        && override_path.is_absolute()
                        && valid_root(&override_path)
                    {
                        roots.push(override_path);
                        break;
                    }
                }
            }
        }
        if valid_root(&root) && !roots.contains(&root) {
            roots.push(root)
        }
    }
    roots
}

fn hashed(base: &Path, hash: &str) -> Option<PathBuf> {
    if hash.len() != 64 || !hash.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let h = hash.to_ascii_lowercase();
    Some(base.join(&h[..1]).join(&h[..2]).join(h))
}

fn checked(base: &Path, path: &Path) -> Option<PathBuf> {
    path.canonicalize()
        .ok()
        .filter(|p| p.starts_with(base) && p.is_file())
}

impl Store {
    pub fn sample(&self, index: usize, name: &str) -> Option<PathBuf> {
        let hash = self.assets[index].samples.get(&name.to_lowercase())?;
        checked(&self.files, &hashed(&self.files, hash)?)
    }
    pub(super) fn resolve(&self, path: &Path) -> Result<PathBuf, String> {
        checked(&self.files, path).ok_or_else(|| {
            "Missing lazer file. Refresh the linked library or check the storage folder.".into()
        })
    }
    pub(super) fn selection(&self, index: usize) -> Result<Self, String> {
        Ok(Self {
            files: self.files.clone(),
            assets: vec![self.assets.get(index).ok_or("Select a difficulty")?.clone()],
        })
    }

    pub(super) fn media(&self, index: usize) -> Result<(PathBuf, Option<PathBuf>), String> {
        let a = self.assets.get(index).ok_or("Select a difficulty")?;
        Ok((
            self.resolve(&a.audio)?,
            a.background
                .as_deref()
                .and_then(|p| checked(&self.files, p)),
        ))
    }

    pub(super) fn hits(&self, index: usize) -> Result<[Option<PathBuf>; 4], String> {
        Ok(self
            .assets
            .get(index)
            .ok_or("Select a difficulty")?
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
    pub fn select_cover(&mut self, i: usize) -> Result<(), String> {
        let cover = self.covers.get_mut(i).ok_or("Select a difficulty")?;
        if let Some(store) = &self.linked {
            *cover = store.assets[i]
                .background
                .as_deref()
                .and_then(|p| checked(&store.files, p));
        }
        Ok(())
    }

    // Compute the same content id as an extracted map, only on selection.
    pub fn select_linked(&mut self, i: usize) -> Result<(), String> {
        self.select_cover(i)?;
        if let Some(store) = &self.linked {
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
                    let assets = &store.assets[i];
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

fn from_rows(dir: PathBuf, files: PathBuf, bytes: &[u8]) -> Result<Library, String> {
    let mut library = Library::new(dir);
    let mut assets = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut rows = Vec::new();
    for line in bytes.split(|&b| b == b'\n') {
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let row: Row =
            serde_json::from_slice(line).map_err(|e| format!("Invalid lazer metadata: {e}"))?;
        rows.push(row);
    }
    // Keep difficulties of a set together in their original order.
    rows.sort_by_cached_key(|r| {
        (
            r.title.to_lowercase(),
            r.artist.to_lowercase(),
            r.creator.to_lowercase(),
        )
    });
    for row in rows {
        let Some(map) = hashed(&files, &row.map) else {
            continue;
        };
        let Some(audio) = hashed(&files, &row.audio) else {
            continue;
        };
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
                status: row.status,
                set_status: row.set_status,
                set_id: row.set_id,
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
    library.linked = Some(Store { files, assets });
    Ok(library)
}

pub fn load(dir: PathBuf, root: &Path) -> Result<Library, String> {
    if !root.is_absolute() || !valid_root(root) {
        return Err("Choose a lazer storage folder containing client.realm and files.".into());
    }
    let files = root
        .join("files")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let helper = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name("lazer")
        .join("Ritsu.Lazer.exe");
    let mut cmd = Command::new(helper);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let out = cmd.arg(root).output().map_err(|e| {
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
    from_rows(dir, files, &out.stdout)
}

#[derive(Default)]
pub struct Link {
    pub detected: Vec<PathBuf>,
    pub root: Option<PathBuf>,
    pub revision: u64,
    task: Option<JoinHandle<Result<Library, String>>>,
    pending: PathBuf,
    local: Option<(Library, usize)>,
}

impl Link {
    pub fn busy(&self) -> bool {
        self.task.is_some()
    }
    pub fn start(&mut self, dir: PathBuf, root: PathBuf) {
        if self.busy() {
            return;
        }
        self.pending = root.clone();
        self.task = Some(std::thread::spawn(move || load(dir, &root)));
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
                    let previous = lib.files.get(*selected);
                    let index = next
                        .files
                        .iter()
                        .position(|p| Some(p) == previous)
                        .unwrap_or(0);
                    let first = next.select_linked(index).map(|_| index).or_else(|_| {
                        (0..next.maps.len())
                            .find(|&i| next.select_linked(i).is_ok())
                            .ok_or("No readable lazer beatmaps. Check the files folder.")
                    })?;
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
