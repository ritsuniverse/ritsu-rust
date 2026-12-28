//! More folders for the beatmaps, next to the main one. They are only read. A
//! difficulty that is in several folders is shown once, from the first of them.
use super::*;
use ritsu_contracts::Source;
use sha2::{Digest, Sha256};
use std::{collections::HashSet, path::Path, sync::Arc};

const FILE: &str = "sources.json";

pub(crate) fn read(profile: &Path) -> Vec<PathBuf> {
    let text = std::fs::read(profile.join(FILE)).unwrap_or_default();
    let all: Vec<PathBuf> = serde_json::from_slice(&text).unwrap_or_default();
    all.into_iter().filter(|p| p.is_absolute()).collect()
}
fn write(profile: &Path, all: &[PathBuf]) -> Result<(), String> {
    let text = serde_json::to_vec_pretty(all).map_err(|e| e.to_string())?;
    library::atomic(&profile.join(FILE), &text)
}

/// A difficulty that comes from another folder.
#[derive(Clone)]
pub(crate) struct Extra {
    root: Arc<Path>,
    /// Its files, when they are named after their content.
    pub store: Option<lazer::Store>,
}

fn hash_of(path: &Path) -> Option<String> {
    let bytes = native_maps::bytes(path)?;
    Some(
        Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}
fn name_of(path: &Path) -> Option<String> {
    Some(path.file_name()?.to_str()?.to_ascii_lowercase())
}

/// The difficulties that are already there, by content.
pub(crate) struct Known {
    names: HashSet<String>,
    plain: Vec<PathBuf>,
    pages: Option<lazer::Names>,
}
impl Known {
    pub fn new(lib: &Library) -> Self {
        let mut known = Self {
            names: HashSet::new(),
            plain: vec![],
            pages: lib.names(),
        };
        for (i, path) in lib.files.iter().enumerate() {
            // They are read again, and take the same places.
            if lib.others.contains_key(path) {
                continue;
            }
            if lib.linked_for(i).is_some() {
                known.names.extend(name_of(path));
            } else {
                known.plain.push(path.clone());
            }
        }
        known
    }
    fn read(self, more: &[PathBuf]) -> Result<HashSet<String>, String> {
        let mut names = self.names;
        if let Some(pages) = self.pages {
            pages.collect(&mut names)?;
        }
        names.extend(self.plain.iter().chain(more).filter_map(|p| hash_of(p)));
        Ok(names)
    }
}

pub(crate) struct Found {
    rows: Library,
    from: Vec<Extra>,
    pub states: Vec<Source>,
}

/// The difficulties of a folder, and the store of each when it has one.
fn open(profile: &Path, root: &Path) -> Result<Library, &'static str> {
    if !root.is_dir() {
        return Err("source.gone");
    }
    if lazer::valid_root(root) {
        return lazer::whole(profile.to_owned(), root).map_err(|_| "source.unreadable");
    }
    let mut lib = Library::new(profile.to_owned());
    match lib.scan(root) {
        Ok(_) => Ok(lib),
        // The other modes find theirs on their own.
        Err(_) if native_maps::ids(root).is_ok_and(|ids| !ids.is_empty()) => Ok(lib),
        Err(_) => Err("source.no_maps"),
    }
}

/// `more`: files that will be there too.
pub(crate) fn gather(
    profile: &Path,
    roots: &[PathBuf],
    known: Known,
    more: &[PathBuf],
) -> Result<Found, String> {
    let mut names = known.read(more)?;
    let mut found = Found {
        rows: Library::new(profile.to_owned()),
        from: vec![],
        states: vec![],
    };
    for path in roots {
        let mut state = Source {
            path: path.clone(),
            ..Default::default()
        };
        match open(profile, path) {
            Err(error) => state.error = Some(error),
            Ok(lib) => {
                let root: Arc<Path> = path.as_path().into();
                for i in 0..lib.files.len() {
                    let store = lib.linked_for(i).map(|s| s.alone(i)).transpose()?;
                    let file = &lib.files[i];
                    let name = if store.is_some() {
                        name_of(file)
                    } else {
                        hash_of(file)
                    };
                    if !name.is_some_and(|name| names.insert(name)) {
                        state.twins += 1;
                        continue;
                    }
                    state.maps += 1;
                    found.rows.files.push(file.clone());
                    found.rows.maps.push(lib.maps[i].clone());
                    found.rows.ids.push(lib.ids[i].clone());
                    found.rows.covers.push(lib.covers[i].clone());
                    found.from.push(Extra {
                        root: root.clone(),
                        store,
                    });
                }
            }
        }
        found.states.push(state);
    }
    Ok(found)
}

impl Library {
    /// Adds what was found. Returns whether there was something new.
    pub(crate) fn merge(&mut self, found: Found) -> bool {
        self.merged = true;
        let seen: HashSet<_> = self.files.iter().cloned().collect();
        let before = self.files.len();
        let others = Arc::make_mut(&mut self.others);
        let Library {
            files,
            maps,
            ids,
            covers,
            ..
        } = found.rows;
        let rows = files.into_iter().zip(maps).zip(ids).zip(covers);
        for ((((file, map), id), cover), extra) in rows.zip(found.from) {
            if seen.contains(&file) {
                continue;
            }
            others.insert(file.clone(), extra);
            self.files.push(file);
            self.maps.push(map);
            self.ids.push(id);
            self.covers.push(cover);
        }
        self.files.len() != before
    }

    /// Drops the difficulties of the folders that are not used any more. A
    /// library that is read by pages is opened again instead.
    pub(crate) fn keep_sources(&mut self, roots: &[PathBuf], selected: &mut usize) {
        self.merged = false;
        if self.others.is_empty() || self.pager.is_some() {
            return;
        }
        let stays = |extra: &Extra| roots.iter().any(|root| **root == *extra.root);
        let kept: Vec<bool> = self
            .files
            .iter()
            .map(|file| self.others.get(file).is_none_or(stays))
            .collect();
        let gone = kept.iter().take(*selected).filter(|kept| !**kept).count();
        *selected = if kept.get(*selected) == Some(&false) {
            0
        } else {
            *selected - gone
        };
        fn only<T>(all: &mut Vec<T>, kept: &[bool]) {
            let mut row = kept.iter();
            all.retain(|_| *row.next().unwrap_or(&true));
        }
        only(&mut self.files, &kept);
        only(&mut self.maps, &kept);
        only(&mut self.ids, &kept);
        only(&mut self.covers, &kept);
        Arc::make_mut(&mut self.others).retain(|_, extra| stays(extra));
    }
}

/// As they are before they are read.
pub(crate) fn waiting(roots: &[PathBuf]) -> Vec<Source> {
    let state = |path: &PathBuf| Source {
        path: path.clone(),
        reading: true,
        ..Default::default()
    };
    roots.iter().map(state).collect()
}

fn same(a: &Path, b: &Path) -> bool {
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_owned());
    a == b || real(a) == real(b)
}

impl App {
    pub(crate) fn source_paths(&self) -> Vec<PathBuf> {
        self.sources.iter().map(|s| s.path.clone()).collect()
    }

    fn save_sources(&mut self, roots: &[PathBuf]) -> Result<(), String> {
        write(&self.lib.dir, roots)?;
        let old = std::mem::take(&mut self.sources);
        self.sources = waiting(roots);
        for state in &mut self.sources {
            if let Some(old) = old.iter().find(|old| old.path == state.path) {
                state.clone_from(old);
            }
        }
        Ok(())
    }

    pub(crate) fn add_source(&mut self, path: PathBuf, audio: &mut Audio) -> Result<(), String> {
        self.error = None;
        let mut roots = self.source_paths();
        let main = self.link.root.as_ref().or(self.native_folder.as_ref());
        if main.into_iter().chain(&roots).any(|root| same(root, &path)) {
            self.ui.notify(ritsu_lang::tr("source.already").into());
            return Ok(());
        }
        // The first one is the main one.
        if self.link.root.is_none() && lazer::valid_root(&path) {
            return self.command(Action::LinkLazer(path), audio);
        }
        roots.push(path);
        self.save_sources(&roots)?;
        self.lib.merged = false;
        self.announce_sources = true;
        Ok(())
    }

    pub(crate) fn remove_source(&mut self, path: &Path) -> Result<(), String> {
        let mut roots = self.source_paths();
        roots.retain(|root| root != path);
        self.save_sources(&roots)?;
        self.forget_sources()
    }

    /// After the list lost a folder.
    pub(crate) fn forget_sources(&mut self) -> Result<(), String> {
        let roots = self.source_paths();
        self.loader.invalidate();
        self.lib.keep_sources(&roots, &mut self.selected);
        self.link.keep_sources(&roots);
        self.link.revision += 1;
        if self.lib.pager.is_some() {
            let root = self.link.root.clone().ok_or("Link a folder first")?;
            self.link.start(self.lib.dir.clone(), root);
        } else if !self.lib.files.is_empty() {
            self.lib.select_linked(self.selected)?;
        }
        Ok(())
    }

    /// The folder that has just become the main one is no longer another one.
    pub(crate) fn main_source_changed(&mut self) {
        let Some(root) = self.link.root.clone() else {
            return;
        };
        let mut roots = self.source_paths();
        let before = roots.len();
        roots.retain(|path| !same(path, &root));
        if roots.len() != before {
            if let Err(e) = self.save_sources(&roots) {
                self.ui.warn(e);
            }
        }
    }

    /// Another lazer folder takes the place of the one that was unlinked.
    pub(crate) fn next_main_source(&mut self) -> Result<(), String> {
        self.forget_sources()?;
        let roots = self.source_paths();
        if let Some(root) = roots.into_iter().find(|root| lazer::valid_root(root)) {
            self.link.start(self.lib.dir.clone(), root);
        }
        Ok(())
    }

    pub(crate) fn sources_found(&mut self, found: Found) -> bool {
        self.sources.clone_from(&found.states);
        // The other modes look again too, for maps that only they have.
        let announced = std::mem::take(&mut self.announce_sources);
        let added = self.lib.merge(found) || announced;
        if announced {
            if let Some(last) = self.sources.last() {
                match last.error {
                    Some(error) => self.ui.warn(ritsu_lang::tr(error).into()),
                    None => self.ui.notify(ritsu_client::source_state(last)),
                }
            }
        }
        added
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAP: &str = include_str!("../../../fixtures/pulse.osu");

    fn songs(root: &Path, folder: &str, name: &str, version: &str) -> PathBuf {
        let folder = root.join(folder);
        std::fs::create_dir_all(&folder).unwrap();
        let text = MAP.replace("Version:", &format!("Version:{version} "));
        std::fs::write(folder.join(name), text).unwrap();
        for line in MAP.lines() {
            if let Some(audio) = line.strip_prefix("AudioFilename:") {
                std::fs::write(folder.join(audio.trim()), b"sound").unwrap();
            }
        }
        folder.join(name)
    }
    fn app(tmp: &tempfile::TempDir) -> App {
        let mut app = App::new(tmp.path().join("local-001"), None).unwrap();
        app.synthetic = true;
        app
    }
    fn settle(app: &mut App) {
        for _ in 0..2000 {
            app.poll_catalogue();
            if app.sources.iter().all(|s| !s.reading) && app.lib.merged {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
        panic!("the folders were not read");
    }

    #[test]
    fn a_difficulty_in_two_folders_is_shown_once() {
        let tmp = tempfile::tempdir().unwrap();
        let (one, two) = (tmp.path().join("one"), tmp.path().join("two"));
        songs(&one, "a", "x.osu", "First");
        songs(&two, "renamed", "y.osu", "First");
        let own = songs(&two, "b", "z.osu", "Second");
        let mut app = app(&tmp);
        let mut audio = Audio::default();
        let before = app.lib.files.len();
        app.command(Action::AddSource(one.clone()), &mut audio)
            .unwrap();
        app.command(Action::AddSource(two.clone()), &mut audio)
            .unwrap();
        app.command(Action::AddSource(two.clone()), &mut audio)
            .unwrap();
        settle(&mut app);
        assert_eq!(app.sources.len(), 2);
        assert_eq!((app.sources[0].maps, app.sources[0].twins), (1, 0));
        assert_eq!((app.sources[1].maps, app.sources[1].twins), (1, 1));
        assert_eq!(app.lib.files.len(), before + 2);
        let real = own.canonicalize().unwrap();
        let row = app.lib.files.iter().position(|f| *f == real).unwrap();
        app.lib.select_linked(row).unwrap();
        app.lib.load_chart(row).unwrap();
        assert_eq!(read(&app.lib.dir), [one.clone(), two.clone()]);

        // The copy takes the place of the one that is gone.
        app.selected = row;
        app.command(Action::RemoveSource(one), &mut audio).unwrap();
        assert_eq!(app.lib.files[app.selected], real);
        settle(&mut app);
        assert_eq!((app.sources[0].maps, app.sources[0].twins), (2, 0));
        assert_eq!(app.lib.files.len(), before + 2);
        app.command(Action::RemoveSource(two), &mut audio).unwrap();
        assert_eq!(app.lib.files.len(), before);
        assert!(own.is_file());
    }

    #[test]
    fn a_folder_that_is_gone_or_empty_says_so() {
        let tmp = tempfile::tempdir().unwrap();
        let empty = tmp.path().join("empty");
        std::fs::create_dir(&empty).unwrap();
        let mut app = app(&tmp);
        let mut audio = Audio::default();
        for path in [tmp.path().join("gone"), empty] {
            app.command(Action::AddSource(path), &mut audio).unwrap();
        }
        settle(&mut app);
        let errors: Vec<_> = app.sources.iter().map(|s| s.error).collect();
        assert_eq!(errors, [Some("source.gone"), Some("source.no_maps")]);
        assert!(!app.lib.files.is_empty());
    }

    #[test]
    fn the_files_of_a_store_are_found_from_any_row() {
        let tmp = tempfile::tempdir().unwrap();
        let files = tmp.path().join("files");
        let keep = |bytes: &[u8]| {
            let name: String = Sha256::digest(bytes)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            let path = files.join(&name[..1]).join(&name[..2]);
            std::fs::create_dir_all(&path).unwrap();
            std::fs::write(path.join(&name), bytes).unwrap();
            name
        };
        let (map, audio) = (keep(MAP.as_bytes()), keep(b"sound"));
        let row = serde_json::json!({"map": map, "audio": audio, "hits": [null, null, null, null],
            "title": "T", "artist": "A", "creator": "C", "version": "V",
            "duration_ms": 0., "count": 0});
        let rows = format!("{row}\n");
        let real = files.canonicalize().unwrap();
        let store = lazer::from_rows(tmp.path().into(), real.clone(), rows.as_bytes()).unwrap();
        let mut app = app(&tmp);
        let extra = Extra {
            root: tmp.path().into(),
            store: Some(store.linked_for(0).unwrap().alone(0).unwrap()),
        };
        let at = app.lib.files.len();
        app.lib.merge(Found {
            rows: store,
            from: vec![extra],
            states: vec![],
        });
        assert!(at > 0);
        app.lib.select_linked(at).unwrap();
        let chart = app.lib.load_chart(at).unwrap();
        assert!(chart.audio.starts_with(&real));
        let single = app.lib.selection(at).unwrap();
        assert_eq!(single.load_chart(0).unwrap().id, chart.id);
        assert_eq!(name_of(&app.lib.files[at]), Some(map));
    }
}
