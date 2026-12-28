//! Profile-owned collection tree. Map IDs are keys only, never opened or modified here.
use crate::library::{atomic, Library};
use crate::queue::Saved;
use ritsu_contracts::{
    collections::{Edit, Row, Snapshot},
    picked::Picked,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};

type Paths = BTreeSet<String>;
const MAX_DEPTH: usize = 64;

#[derive(Default)]
pub(crate) struct Store {
    synced: Option<(PathBuf, u64)>,
    saved: Option<Book>,
    undo: VecDeque<Book>,
    dirty: bool,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Book {
    last_id: u64,
    nodes: BTreeMap<u64, Node>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Node {
    name: String,
    parent: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    query: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    imported_from: Option<String>,
    // In a collection, the difficulties without a folder.
    files: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    single: bool,
    // Of a whole collection, never of a folder.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    mods: BTreeMap<String, Saved>,
}

fn read(dir: &Path) -> Result<Book, String> {
    match std::fs::read(dir.join("collections.json")) {
        Ok(data) => {
            let book: Book = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
            for (&id, node) in &book.nodes {
                if id == 0 || id > book.last_id || node.name.trim().is_empty() {
                    return Err("Invalid collection".into());
                }
                book.lineage(id)?;
                if let Some(q) = &node.query {
                    validate_query(q)?;
                    if node.parent.is_some() || !node.files.is_empty() {
                        return Err("Invalid smart collection".into());
                    }
                }
                if let Some(parent) = node.parent {
                    book.manual(parent)?;
                }
            }
            Ok(book)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Book::default()),
        Err(e) => Err(e.to_string()),
    }
}

fn validate_query(query: &str) -> Result<(), String> {
    if query.trim().is_empty()
        || query.chars().count() > 1024
        || query.chars().any(char::is_control)
    {
        return Err("Enter a search of 1–1024 characters".into());
    }
    Ok(())
}

impl Book {
    fn manual(&self, id: u64) -> Result<(), String> {
        if self
            .nodes
            .get(&id)
            .ok_or("Unknown collection")?
            .query
            .is_some()
        {
            return Err("Change the search to update a smart collection".into());
        }
        Ok(())
    }

    fn lineage(&self, id: u64) -> Result<Vec<u64>, String> {
        let mut path = vec![];
        let mut next = Some(id);
        while let Some(i) = next {
            if path.len() >= MAX_DEPTH {
                return Err("Cyclic or too deeply nested folder".into());
            }
            path.push(i);
            next = self.nodes.get(&i).ok_or("Unknown collection")?.parent;
        }
        Ok(path)
    }

    fn named(&self, parent: Option<u64>, skip: Option<u64>, name: &str) -> Option<u64> {
        let lower = name.to_lowercase();
        self.nodes.iter().find_map(|(&id, n)| {
            (Some(id) != skip && n.parent == parent && n.name.to_lowercase() == lower).then_some(id)
        })
    }

    fn destination(
        &mut self,
        parent: Option<u64>,
        input: &str,
        single: bool,
    ) -> Result<u64, String> {
        let clean: String = input.chars().filter(|c| !c.is_control()).collect();
        let short: String = clean.trim().chars().take(80).collect();
        let mut name = short.trim_end().to_owned();
        if name.is_empty() {
            name = "Collection".into();
        }
        let mut imported_from = None;
        if let Some(id) = self.named(parent, None, &name) {
            if self.nodes[&id].query.is_none() {
                return Ok(id);
            }
            // Remember which numbered copy belongs to this smart name.
            let original = name.to_lowercase();
            if let Some((&copy, _)) = self.nodes.iter().find(|(_, n)| {
                n.parent == parent
                    && n.query.is_none()
                    && n.imported_from.as_ref() == Some(&original)
            }) {
                return Ok(copy);
            }
            imported_from = Some(original);
            name = self.free_name(parent, 0, &name);
        }
        let id = self.create(parent, &name, None)?.unwrap();
        let node = self.nodes.get_mut(&id).unwrap();
        node.single = single;
        node.imported_from = imported_from;
        Ok(id)
    }

    fn merge(&mut self, item: Brought) -> Result<(), String> {
        let root = self.destination(None, &item.name, item.single)?;
        let mut ids = vec![None; item.folders.len()];
        for start in 0..ids.len() {
            let mut chain = Vec::new();
            let mut next = Some(start);
            let mut parent = root;
            while let Some(i) = next.filter(|&i| i < ids.len()) {
                if let Some(id) = ids[i] {
                    parent = id;
                    break;
                }
                if let Some(pos) = chain.iter().position(|&j| j == i) {
                    // Every member of a cycle goes directly under the collection.
                    for j in chain.drain(pos..) {
                        let folder: &Folder = &item.folders[j];
                        ids[j] = Some(self.destination(Some(root), &folder.name, folder.single)?);
                    }
                    parent = ids[i].unwrap();
                    break;
                }
                chain.push(i);
                next = item.folders[i].parent;
            }
            for i in chain.into_iter().rev() {
                if self.lineage(parent)?.len() >= MAX_DEPTH {
                    parent = root;
                }
                let folder = &item.folders[i];
                parent = self.destination(Some(parent), &folder.name, folder.single)?;
                ids[i] = Some(parent);
            }
        }
        for (id, folder) in ids.into_iter().zip(item.folders) {
            let id = id.unwrap();
            let mut files = folder.files;
            let exclusive = self.alone(id);
            // Existing placements win inside exclusive folders.
            files.retain(|p| {
                !exclusive
                    .iter()
                    .any(|&i| i != root && self.nodes[&i].files.contains(p))
            });
            self.put(id, &files)?;
        }
        self.put(root, &item.files)?;
        let mods = &mut self.nodes.get_mut(&root).unwrap().mods;
        for (key, picked) in item.mods {
            if !picked.is_empty() {
                mods.entry(key).or_insert_with(|| Saved::new(&picked));
            }
        }
        Ok(())
    }

    fn name(&self, parent: Option<u64>, skip: Option<u64>, input: &str) -> Result<String, String> {
        let name = input.trim();
        if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
            return Err("Enter a name of 1–80 characters".into());
        }
        if self.named(parent, skip, name).is_some() {
            return Err("That name is already in use".into());
        }
        Ok(name.into())
    }

    fn create(
        &mut self,
        parent: Option<u64>,
        input: &str,
        query: Option<String>,
    ) -> Result<Option<u64>, String> {
        if let Some(id) = parent {
            self.manual(id)?;
        }
        let name = self.name(parent, None, input)?;
        self.last_id = self.last_id.checked_add(1).ok_or("Too many collections")?;
        let id = self.last_id;
        self.nodes.insert(
            id,
            Node {
                name,
                parent,
                query,
                imported_from: None,
                files: Default::default(),
                single: false,
                mods: Default::default(),
            },
        );
        self.lineage(id)?;
        Ok(Some(id))
    }

    fn root(&self, id: u64) -> Result<u64, String> {
        Ok(*self.lineage(id)?.last().unwrap())
    }

    /// This one and all that is inside it.
    fn under(&self, id: u64) -> Vec<u64> {
        let inside = |i: &u64| self.lineage(*i).is_ok_and(|path| path.contains(&id));
        self.nodes.keys().copied().filter(inside).collect()
    }

    /// Where a difficulty can only be once, around this folder.
    fn alone(&self, id: u64) -> Vec<u64> {
        let path = self.lineage(id).unwrap_or_default();
        let single = path.into_iter().find(|i| self.nodes[i].single);
        single.map_or(vec![], |i| self.under(i))
    }

    fn holds(&self, ids: &[u64], path: &String) -> bool {
        ids.iter().any(|i| self.nodes[i].files.contains(path))
    }

    fn put(&mut self, id: u64, paths: &Paths) -> Result<(), String> {
        self.manual(id)?;
        let root = self.root(id)?;
        if id == root {
            let inside = self.under(root);
            for path in paths {
                if !self.holds(&inside, path) {
                    self.files(root).insert(path.clone());
                }
            }
            return Ok(());
        }
        for i in self.alone(id).into_iter().chain([root]) {
            self.files(i).retain(|p| !paths.contains(p));
        }
        self.files(id).extend(paths.iter().cloned());
        Ok(())
    }

    /// The ones that leave their last folder stay in the collection.
    fn remove(&mut self, id: u64, paths: &Paths) -> Result<(), String> {
        self.manual(id)?;
        let root = self.root(id)?;
        let mut left = Paths::new();
        for i in self.under(id) {
            let files = self.files(i);
            left.extend(paths.iter().filter(|p| files.contains(*p)).cloned());
            files.retain(|p| !paths.contains(p));
        }
        if id == root {
            self.nodes
                .get_mut(&root)
                .unwrap()
                .mods
                .retain(|p, _| !paths.contains(p));
            return Ok(());
        }
        self.put(root, &left)
    }

    fn files(&mut self, id: u64) -> &mut Paths {
        &mut self.nodes.get_mut(&id).expect("checked before").files
    }

    /// The same name with a number, when it is taken.
    fn free_name(&self, parent: Option<u64>, skip: u64, name: &str) -> String {
        let mut tries = (1..).map(|n| match n {
            1 => name.to_owned(),
            n => {
                let short: String = name
                    .chars()
                    .take(76.min(79 - n.to_string().len()))
                    .collect();
                format!("{short} {n}")
            }
        });
        tries
            .find(|name| self.name(parent, Some(skip), name).is_ok())
            .unwrap()
    }

    fn keep_mods(&mut self, id: u64, paths: &Paths, mods: &Picked) -> Result<(), String> {
        let root = self.root(id)?;
        let saved = &mut self.nodes.get_mut(&root).unwrap().mods;
        for path in paths {
            if mods.is_empty() {
                saved.remove(path);
            } else {
                saved.insert(path.clone(), Saved::new(mods));
            }
        }
        Ok(())
    }

    fn apply(&mut self, edit: Edit, lib: &Library) -> Result<Option<u64>, String> {
        match edit {
            Edit::Create(parent, input) => return self.create(parent, &input, None),
            Edit::CreateSmart { name, query } => {
                validate_query(&query)?;
                return self.create(None, &name, Some(query.trim().to_owned()));
            }
            Edit::SetQuery(id, query) => {
                validate_query(&query)?;
                let saved = self
                    .nodes
                    .get_mut(&id)
                    .and_then(|n| n.query.as_mut())
                    .ok_or("Unknown smart collection")?;
                *saved = query.trim().to_owned();
            }
            Edit::Rename(id, input) => {
                let parent = self.nodes.get(&id).ok_or("Unknown collection")?.parent;
                let name = self.name(parent, Some(id), &input)?;
                let node = self.nodes.get_mut(&id).unwrap();
                node.name = name;
                node.imported_from = None;
            }
            Edit::Delete(id) => {
                let parent = self.nodes.get(&id).ok_or("Unknown collection")?.parent;
                let mut left = Paths::new();
                for i in self.under(id) {
                    left.append(&mut self.nodes.remove(&i).unwrap().files);
                }
                if let Some(parent) = parent {
                    self.put(parent, &left)?;
                }
                return Ok(parent);
            }
            Edit::Dissolve(id) => {
                let parent = self.nodes.get(&id).ok_or("Unknown collection")?.parent;
                let parent = parent.ok_or("Only a folder can be undone")?;
                let left = self.nodes.remove(&id).unwrap().files;
                let inside = self.nodes.iter().filter(|(_, n)| n.parent == Some(id));
                let inside: Vec<_> = inside.map(|(&i, n)| (i, n.name.clone())).collect();
                for (i, name) in inside {
                    let name = self.free_name(Some(parent), i, &name);
                    let node = self.nodes.get_mut(&i).unwrap();
                    (node.parent, node.name) = (Some(parent), name);
                }
                self.put(parent, &left)?;
                return Ok(Some(parent));
            }
            Edit::Single(id, on) => {
                self.manual(id)?;
                self.nodes.get_mut(&id).unwrap().single = on;
                if on {
                    // The newest folder keeps what several of them hold.
                    let mut met = Paths::new();
                    for i in self.under(id).into_iter().rev() {
                        self.files(i).retain(|p| !met.contains(p));
                        met.extend(self.nodes[&i].files.iter().cloned());
                    }
                }
            }
            Edit::Gather(name, maps, mods) => {
                let id = self.create(None, &name, None)?;
                let paths = paths(lib, &maps)?;
                let new = id.unwrap();
                self.put(new, &paths)?;
                if let Some(mods) = mods {
                    self.keep_mods(new, &paths, &mods)?;
                }
                return Ok(id);
            }
            Edit::Forget(id) => {
                let known: BTreeSet<_> = (0..lib.files.len())
                    .filter_map(|i| crate::queue::key(lib, i))
                    .collect();
                let inside = self.under(id).into_iter();
                let lost = inside.flat_map(|i| self.nodes[&i].files.iter());
                let lost = lost.filter(|p| !known.contains(*p)).cloned().collect();
                self.remove(self.root(id)?, &lost)?;
            }
            Edit::MoveFolder(id, target) => {
                let from = self.lineage(id)?;
                let to = self.lineage(target)?;
                if from.len() == 1 || from.last() != to.last() || to.contains(&id) {
                    return Err("Move a folder within its collection".into());
                }
                self.name(Some(target), Some(id), &self.nodes[&id].name)?;
                self.nodes.get_mut(&id).unwrap().parent = Some(target);
                for i in self.nodes.keys() {
                    self.lineage(*i)?;
                }
            }
            Edit::MoveMembers {
                source,
                target,
                maps,
            } => {
                // Both changes share one candidate book, one atomic write and one undo.
                self.manual(source)?;
                self.manual(target)?;
                let paths = paths(lib, &maps)?;
                let (from, to) = (self.root(source)?, self.root(target)?);
                if from != to {
                    let mods: Vec<_> = self.nodes[&from].mods.clone().into_iter().collect();
                    let mods = mods.into_iter().filter(|(path, _)| paths.contains(path));
                    self.nodes.get_mut(&to).unwrap().mods.extend(mods);
                    self.remove(from, &paths)?;
                } else if source != from {
                    self.remove(source, &paths)?;
                }
                self.put(target, &paths)?;
            }
            Edit::Put(id, maps) => self.put(id, &paths(lib, &maps)?)?,
            Edit::PutWith(id, maps, mods) => {
                let paths = paths(lib, &maps)?;
                self.put(id, &paths)?;
                self.keep_mods(id, &paths, &mods)?;
            }
            Edit::Remove(id, maps) => self.remove(id, &paths(lib, &maps)?)?,
            Edit::Undo => unreachable!(),
        }
        Ok(None)
    }

    fn rows(&self, lib: &Library) -> Vec<Row> {
        if self.nodes.is_empty() {
            return vec![];
        }
        let lookup: HashMap<_, _> = (0..lib.files.len())
            .filter_map(|i| crate::queue::key(lib, i).map(|p| (p, i)))
            .collect();
        let mut rows = BTreeMap::<u64, Row>::new();
        // One difficulty may be in several folders.
        let mut held = BTreeMap::<u64, BTreeSet<&String>>::new();
        let mut order = vec![];
        for (&id, node) in &self.nodes {
            let mut chain = self.lineage(id).unwrap();
            let known = |p: &String| lookup.get(p).copied();
            let indices: BTreeSet<_> = node.files.iter().filter_map(known).collect();
            for &i in &chain {
                rows.entry(i).or_default().maps.extend(&indices);
                held.entry(i).or_default().extend(&node.files);
            }
            chain.reverse();
            let row = rows.get_mut(&id).unwrap();
            row.id = id;
            row.parent = node.parent;
            row.query = node.query.clone();
            row.own = indices;
            row.single = node.single;
            let mods = node.mods.iter();
            row.mods = mods
                .filter_map(|(path, mods)| Some((known(path)?, mods.picked()?)))
                .collect();
            row.depth = chain.len() - 1;
            row.name = node.name.clone();
            row.path = chain
                .iter()
                .map(|i| self.nodes[i].name.as_str())
                .collect::<Vec<_>>()
                .join(" / ");
            order.push(chain);
        }
        order.sort();
        order
            .into_iter()
            .map(|chain| {
                let id = chain.last().unwrap();
                let mut row = rows.remove(id).unwrap();
                row.total = held[id].len();
                row
            })
            .collect()
    }
}

fn paths(lib: &Library, maps: &[usize]) -> Result<Paths, String> {
    let path = |&i: &usize| crate::queue::key(lib, i).ok_or("Unknown difficulty".into());
    maps.iter().map(path).collect()
}

/// A collection of another client. Files are the keys of `queue::key`.
#[derive(Clone, Debug, Default)]
pub(crate) struct Brought {
    pub name: String,
    pub files: BTreeSet<String>,
    pub single: bool,
    pub mods: BTreeMap<String, Picked>,
    pub folders: Vec<Folder>,
}

/// `parent` is the place of another folder of the list, none for the collection itself.
#[derive(Clone, Debug, Default)]
pub(crate) struct Folder {
    pub name: String,
    pub files: BTreeSet<String>,
    pub single: bool,
    pub parent: Option<usize>,
}

impl Store {
    /// Returns whether something changed.
    pub fn bring(
        &mut self,
        lib: &Library,
        revision: u64,
        all: Vec<Brought>,
    ) -> Result<bool, String> {
        let before = self.saved.clone();
        self.change(lib, revision, false, |book| {
            for item in all {
                book.merge(item)?;
            }
            Ok(None)
        })
        .map(|_| self.saved != before)
    }
    pub fn sync(&mut self, lib: &Library, revision: u64) -> Option<Snapshot> {
        let reset = self.synced.as_ref().is_none_or(|(dir, _)| dir != &lib.dir);
        if !reset && !self.dirty && self.synced.as_ref()?.1 == revision {
            return None;
        }
        self.synced = Some((lib.dir.clone(), revision));
        self.dirty = false;
        let mut snapshot = Snapshot {
            reset,
            ..Default::default()
        };
        match read(&lib.dir) {
            Ok(book) => {
                if reset || self.saved.as_ref() != Some(&book) {
                    self.undo.clear();
                }
                snapshot.rows = book.rows(lib);
                snapshot.can_undo = !self.undo.is_empty();
                self.saved = Some(book);
            }
            Err(e) => {
                self.saved = None;
                self.undo.clear();
                snapshot.error = Some(format!("Cannot load collections.json: {e}"));
            }
        }
        Some(snapshot)
    }

    pub fn edit(
        &mut self,
        lib: &Library,
        revision: u64,
        edit: Edit,
    ) -> Result<Option<u64>, String> {
        self.change(lib, revision, matches!(edit, Edit::Undo), |book| {
            book.apply(edit, lib)
        })
    }

    fn change(
        &mut self,
        lib: &Library,
        revision: u64,
        undo: bool,
        apply: impl FnOnce(&mut Book) -> Result<Option<u64>, String>,
    ) -> Result<Option<u64>, String> {
        if self
            .synced
            .as_ref()
            .is_none_or(|(dir, rev)| dir != &lib.dir || *rev != revision)
        {
            return Err("Library changed. Try again.".into());
        }
        let old = read(&lib.dir)?;
        if self.saved.as_ref() != Some(&old) {
            self.dirty = true;
            return Err("Collections changed. Try again.".into());
        }
        let mut next = old.clone();
        let focus = if undo {
            next = self.undo.back().cloned().ok_or("Nothing to undo")?;
            next.last_id = old.last_id;
            None
        } else {
            apply(&mut next)?
        };
        if next != old {
            atomic(
                &lib.dir.join("collections.json"),
                &serde_json::to_vec_pretty(&next).map_err(|e| e.to_string())?,
            )?;
            // Only consume history after a successful write.
            if undo {
                self.undo.pop_back();
            } else {
                if self.undo.len() == 16 {
                    self.undo.pop_front();
                }
                self.undo.push_back(old);
            }
            self.saved = Some(next);
            self.dirty = true;
        }
        Ok(focus)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::demo;

    #[test]
    fn collections_survive_reordering_and_switching_profiles() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let mut lib = Library::new(a.path().into());
        lib.scan(&demo(a.path()).unwrap()).unwrap();
        let mut store = Store::default();
        assert!(store.sync(&lib, 1).unwrap().reset);
        let id = store
            .edit(&lib, 1, Edit::Create(None, "Practice".into()))
            .unwrap()
            .unwrap();
        assert!(store
            .edit(&lib, 1, Edit::Create(None, " practice ".into()))
            .is_err());
        store.edit(&lib, 1, Edit::Put(id, vec![0, 2])).unwrap();
        assert!(store.edit(&lib, 1, Edit::Put(id, vec![1, 99])).is_err());
        lib.files.swap(0, 1);
        lib.maps.swap(0, 1);
        lib.ids.swap(0, 1);
        let mut reopened = Store::default();
        let snapshot = reopened.sync(&lib, 2).unwrap();
        assert_eq!(snapshot.rows[0].maps, BTreeSet::from([1, 2]));
        lib.dir = b.path().into();
        assert!(reopened.edit(&lib, 2, Edit::Delete(id)).is_err());
        assert!(reopened.sync(&lib, 2).unwrap().rows.is_empty());
        lib.dir = a.path().into();
        assert_eq!(reopened.sync(&lib, 2).unwrap().rows[0].id, id);
        std::fs::write(a.path().join("collections.json"), b"[").unwrap();
        assert!(reopened.edit(&lib, 2, Edit::Delete(id)).is_err());
        assert_eq!(
            std::fs::read(a.path().join("collections.json")).unwrap(),
            b"["
        );
    }

    #[test]
    fn smart_collections_persist_queries_and_undo_multiple_changes() {
        let dir = tempfile::tempdir().unwrap();
        let lib = Library::new(dir.path().into());
        let mut store = Store::default();
        store.sync(&lib, 0);
        let create = |q: &str| Edit::CreateSmart {
            name: "Smart".into(),
            query: q.into(),
        };
        assert!(store.edit(&lib, 0, create("  ")).is_err());
        let id = store
            .edit(&lib, 0, create("  played=no "))
            .unwrap()
            .unwrap();
        let rows = Store::default().sync(&lib, 0).unwrap().rows;
        assert_eq!(rows[0].query.as_deref(), Some("played=no"));
        assert!(store
            .edit(&lib, 0, Edit::Create(Some(id), "Sub".into()))
            .is_err());
        assert!(store.edit(&lib, 0, Edit::Put(id, vec![])).is_err());
        assert!(store.edit(&lib, 0, Edit::Remove(id, vec![])).is_err());
        store
            .edit(&lib, 0, Edit::SetQuery(id, "favorite=yes".into()))
            .unwrap();
        store.edit(&lib, 0, Edit::Delete(id)).unwrap();
        for expected in ["favorite=yes", "played=no"] {
            store.edit(&lib, 0, Edit::Undo).unwrap();
            assert_eq!(
                store.sync(&lib, 0).unwrap().rows[0].query.as_deref(),
                Some(expected)
            );
        }
        store.edit(&lib, 0, Edit::Undo).unwrap();
        assert!(store.sync(&lib, 0).unwrap().rows.is_empty());
        assert!(store.edit(&lib, 0, Edit::Undo).is_err());
        assert_ne!(store.edit(&lib, 0, create("played=yes")).unwrap(), Some(id));
    }

    #[test]
    fn folder_membership_removal_undo_and_deletion() {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::new(dir.path().into());
        lib.scan(&demo(dir.path()).unwrap()).unwrap();
        let mut store = Store::default();
        store.sync(&lib, 0);
        for (parent, name) in [
            (None, "Root"),
            (Some(1), "Folder"),
            (Some(2), "Nested"),
            (None, "Other"),
        ] {
            store
                .edit(&lib, 0, Edit::Create(parent, name.into()))
                .unwrap();
        }
        assert!(store.edit(&lib, 0, Edit::MoveFolder(2, 3)).is_err());
        assert!(store.edit(&lib, 0, Edit::MoveFolder(2, 4)).is_err());
        store.edit(&lib, 0, Edit::Rename(2, "A".into())).unwrap();
        store.edit(&lib, 0, Edit::Put(3, vec![0, 1])).unwrap();
        let rows = store.sync(&lib, 0).unwrap().rows;
        assert_eq!(rows[2].path, "Root / A / Nested");
        assert_eq!(rows[0].total, 2);
        store
            .edit(
                &lib,
                0,
                Edit::MoveMembers {
                    source: 3,
                    target: 4,
                    maps: vec![0, 1],
                },
            )
            .unwrap();
        let rows = store.sync(&lib, 0).unwrap().rows;
        assert_eq!((rows[0].total, rows[3].total), (0, 2));
        store.edit(&lib, 0, Edit::Undo).unwrap();
        let rows = store.sync(&lib, 0).unwrap().rows;
        assert_eq!((rows[2].total, rows[3].total), (2, 0));
        // It leaves the folders, not the collection.
        store.edit(&lib, 0, Edit::Remove(2, vec![0])).unwrap();
        let rows = store.sync(&lib, 0).unwrap().rows;
        assert_eq!((rows[0].total, rows[1].total), (2, 1));
        assert_eq!(rows[0].own, BTreeSet::from([0]));
        store.edit(&lib, 0, Edit::Remove(1, vec![0])).unwrap();
        assert_eq!(store.sync(&lib, 0).unwrap().rows[0].total, 1);
        store.edit(&lib, 0, Edit::Undo).unwrap();
        store.edit(&lib, 0, Edit::Undo).unwrap();
        store.edit(&lib, 0, Edit::Delete(2)).unwrap();
        let rows = store.sync(&lib, 0).unwrap().rows;
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].total, 2);
        store.edit(&lib, 0, Edit::Delete(1)).unwrap();
        assert_eq!(store.sync(&lib, 0).unwrap().rows.len(), 1);
    }

    /// A store with these folders, numbered from one.
    fn store(nodes: &[(Option<u64>, &str)]) -> (tempfile::TempDir, Library, Store) {
        let dir = tempfile::tempdir().unwrap();
        let mut lib = Library::new(dir.path().into());
        lib.scan(&demo(dir.path()).unwrap()).unwrap();
        let mut store = Store::default();
        store.sync(&lib, 0);
        for &(parent, name) in nodes {
            store
                .edit(&lib, 0, Edit::Create(parent, name.into()))
                .unwrap();
        }
        (dir, lib, store)
    }

    #[test]
    fn bring_merges_once_and_undo_restores_every_collection() {
        use ritsu_contracts::{mods, profiles::PlayConfig};
        let (_dir, lib, mut store) = store(&[(None, "My"), (Some(1), "Old")]);
        let fast = Picked::Standard(PlayConfig::standard(mods::DT));
        let hidden = Picked::Standard(PlayConfig::standard(mods::HD));
        store
            .edit(&lib, 0, Edit::PutWith(2, vec![0], fast.clone()))
            .unwrap();
        store
            .edit(
                &lib,
                0,
                Edit::CreateSmart {
                    name: "Auto".into(),
                    query: "played=yes".into(),
                },
            )
            .unwrap();
        let key = |i| crate::queue::key(&lib, i).unwrap();
        let all = vec![
            Brought {
                name: " m\ny ".into(),
                single: true,
                files: [key(0), key(1), key(2)].into(),
                mods: [(key(0), hidden.clone()), (key(1), hidden.clone())].into(),
                folders: vec![Folder {
                    name: "old".into(),
                    single: true,
                    files: [key(1)].into(),
                    parent: None,
                }],
            },
            Brought {
                name: "Auto".into(),
                ..Default::default()
            },
            Brought::default(),
            Brought {
                name: "é".repeat(90),
                ..Default::default()
            },
        ];
        store.bring(&lib, 0, all.clone()).unwrap();
        let rows = store.sync(&lib, 0).unwrap().rows;
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[0].own, [2].into());
        assert_eq!(rows[1].own, [0, 1].into());
        assert!(!rows[0].single && !rows[1].single);
        assert_eq!(rows[0].mods, [(0, fast), (1, hidden)].into());
        assert_eq!(rows[3].name, "Auto 2");
        assert_eq!(rows[4].name, "Collection");
        assert_eq!(rows[5].name, "é".repeat(80));
        store.bring(&lib, 0, all).unwrap();
        assert!(store.sync(&lib, 0).is_none());
        store.edit(&lib, 0, Edit::Undo).unwrap();
        assert_eq!(
            held(&mut store, &lib),
            [(1, vec![]), (2, vec![0]), (3, vec![])]
        );
    }

    #[test]
    fn bring_handles_bad_parents_and_deep_trees() {
        let (_dir, lib, mut store) = store(&[]);
        let mut folders: Vec<_> = (0..70)
            .map(|i| Folder {
                name: i.to_string(),
                parent: Some(i + 1),
                ..Default::default()
            })
            .collect();
        folders[69].parent = None;
        folders[68].parent = Some(67);
        folders[66].parent = Some(100);
        store
            .bring(
                &lib,
                0,
                vec![Brought {
                    folders,
                    single: true,
                    ..Default::default()
                }],
            )
            .unwrap();
        let rows = Store::default().sync(&lib, 0).unwrap().rows;
        assert_eq!(rows.len(), 71);
        assert!(rows[0].single);
        for name in ["66", "67", "68", "69"] {
            assert_eq!(rows.iter().find(|r| r.name == name).unwrap().depth, 1);
        }
        assert!(rows.iter().all(|r| r.depth < 64));
        assert!(rows.iter().any(|r| r.depth > 1));
    }

    #[test]
    fn failed_batch_keeps_file_and_history() {
        let (dir, lib, mut store) = store(&[]);
        let path = dir.path().join("collections.json");
        let before = format!(r#"{{"last_id":{},"nodes":{{}}}}"#, u64::MAX - 1);
        std::fs::write(&path, &before).unwrap();
        store.sync(&lib, 1);
        let all = vec![
            Brought::default(),
            Brought {
                name: "Next".into(),
                ..Default::default()
            },
        ];
        assert!(store.bring(&lib, 1, all).is_err());
        assert_eq!(std::fs::read_to_string(path).unwrap(), before);
        assert!(store.undo.is_empty());
        assert_eq!(store.saved.unwrap().last_id, u64::MAX - 1);
    }

    #[test]
    fn bring_keeps_existing_exclusive_members_and_taken_suffixes() {
        let (_dir, lib, mut store) = store(&[(None, "Old"), (Some(1), "Here"), (None, "Auto 2")]);
        store.edit(&lib, 0, Edit::Single(1, true)).unwrap();
        store.edit(&lib, 0, Edit::Put(2, vec![0])).unwrap();
        store
            .edit(
                &lib,
                0,
                Edit::CreateSmart {
                    name: "Auto".into(),
                    query: "played=yes".into(),
                },
            )
            .unwrap();
        let key = crate::queue::key(&lib, 0).unwrap();
        let all = vec![
            Brought {
                name: "Old".into(),
                folders: vec![Folder {
                    name: "There".into(),
                    files: [key.clone()].into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
            Brought {
                name: "Auto".into(),
                files: [key].into(),
                ..Default::default()
            },
        ];
        store.bring(&lib, 0, all.clone()).unwrap();
        let rows = Store::default().sync(&lib, 0).unwrap().rows;
        assert_eq!(rows[1].own, [0].into());
        assert!(rows[2].own.is_empty());
        assert!(rows[3].own.is_empty());
        assert_eq!(rows[5].name, "Auto 3");
        let mut reopened = Store::default();
        reopened.sync(&lib, 0);
        reopened.bring(&lib, 0, all).unwrap();
        assert!(reopened.undo.is_empty());
    }

    fn held(store: &mut Store, lib: &Library) -> Vec<(u64, Vec<usize>)> {
        store.dirty = true;
        let rows = store.sync(lib, 0).unwrap().rows;
        let own = |row: Row| (row.id, row.own.into_iter().collect());
        rows.into_iter().map(own).collect()
    }

    #[test]
    fn a_difficulty_can_be_in_several_folders_unless_asked_otherwise() {
        let nodes = [(None, "Root"), (Some(1), "Fast"), (Some(1), "Wide")];
        let (_dir, lib, mut store) = store(&nodes);
        let mut edit = |edit| {
            store.edit(&lib, 0, edit).unwrap();
            held(&mut store, &lib)
        };
        edit(Edit::Put(2, vec![0, 1]));
        let now = edit(Edit::Put(3, vec![1, 2]));
        assert_eq!(now, [(1, vec![]), (2, vec![0, 1]), (3, vec![1, 2])]);
        // Already there: nothing changes.
        assert_eq!(edit(Edit::Put(1, vec![0])), now);
        let now = edit(Edit::Single(1, true));
        assert_eq!(now, [(1, vec![]), (2, vec![0]), (3, vec![1, 2])]);
        let now = edit(Edit::Put(2, vec![2]));
        assert_eq!(now, [(1, vec![]), (2, vec![0, 2]), (3, vec![1])]);
        let rows = {
            store.dirty = true;
            store.sync(&lib, 0).unwrap().rows
        };
        assert!(rows[0].single && !rows[1].single);
        assert_eq!((rows[0].total, rows[0].maps.len()), (3, 3));
    }

    #[test]
    fn a_folder_alone_leaves_its_own_folders_one_level_up() {
        let nodes = [
            (None, "Root"),
            (Some(1), "Jumps"),
            (Some(2), "Fast"),
            (Some(1), "Fast"),
        ];
        let (_dir, lib, mut store) = store(&nodes);
        store.edit(&lib, 0, Edit::Put(2, vec![0])).unwrap();
        store.edit(&lib, 0, Edit::Put(3, vec![1])).unwrap();
        assert!(store.edit(&lib, 0, Edit::Dissolve(1)).is_err());
        let focus = store.edit(&lib, 0, Edit::Dissolve(2)).unwrap();
        assert_eq!(focus, Some(1));
        let rows = store.sync(&lib, 0).unwrap().rows;
        let names: Vec<_> = rows.iter().map(|r| r.path.as_str()).collect();
        assert_eq!(names, ["Root", "Root / Fast 2", "Root / Fast"]);
        assert_eq!(rows[0].own, BTreeSet::from([0]));
        assert_eq!(rows[1].own, BTreeSet::from([1]));
    }

    #[test]
    fn mods_are_saved_with_a_difficulty_and_follow_it() {
        use ritsu_contracts::{mods, profiles::PlayConfig};
        let (dir, lib, mut store) = store(&[(None, "A"), (None, "B")]);
        let fast = Picked::Standard(PlayConfig::standard(mods::DT));
        let with = Edit::PutWith(1, vec![0, 1], fast.clone());
        store.edit(&lib, 0, with).unwrap();
        let moved = Edit::MoveMembers {
            source: 1,
            target: 2,
            maps: vec![0],
        };
        store.edit(&lib, 0, moved).unwrap();
        let rows = Store::default().sync(&lib, 0).unwrap().rows;
        assert_eq!(rows[0].mods, BTreeMap::from([(1, fast.clone())]));
        assert_eq!(rows[1].mods, BTreeMap::from([(0, fast.clone())]));
        let gather = Edit::Gather("C".into(), vec![2], Some(fast));
        assert_eq!(store.edit(&lib, 0, gather).unwrap(), Some(3));
        let rows = store.sync(&lib, 0).unwrap().rows;
        assert_eq!((rows[2].total, rows[2].mods.len()), (1, 1));
        // A book from before these choices reads the same.
        let file = dir.path().join("collections.json");
        let old = r#"{"last_id":1,"nodes":{"1":{"name":"Old","parent":null,"files":["local:x"]}}}"#;
        std::fs::write(&file, old).unwrap();
        let rows = Store::default().sync(&lib, 0).unwrap().rows;
        assert_eq!((rows[0].total, rows[0].maps.len()), (1, 0));
        let mut store = Store::default();
        store.sync(&lib, 0);
        store.edit(&lib, 0, Edit::Forget(1)).unwrap();
        assert_eq!(store.sync(&lib, 0).unwrap().rows[0].total, 0);
    }
}
