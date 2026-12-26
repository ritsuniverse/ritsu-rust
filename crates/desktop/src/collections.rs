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
            if path.len() >= 64 {
                return Err("Cyclic or too deeply nested folder".into());
            }
            path.push(i);
            next = self.nodes.get(&i).ok_or("Unknown collection")?.parent;
        }
        Ok(path)
    }

    fn name(&self, parent: Option<u64>, skip: Option<u64>, input: &str) -> Result<String, String> {
        let name = input.trim();
        if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
            return Err("Enter a name of 1–80 characters".into());
        }
        if self.nodes.iter().any(|(&id, n)| {
            Some(id) != skip && n.parent == parent && n.name.to_lowercase() == name.to_lowercase()
        }) {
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
                let short: String = name.chars().take(76).collect();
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
                self.nodes.get_mut(&id).unwrap().name = name;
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

impl Store {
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
        let undo = matches!(edit, Edit::Undo);
        let mut next = old.clone();
        let focus = if undo {
            next = self.undo.back().cloned().ok_or("Nothing to undo")?;
            next.last_id = old.last_id;
            None
        } else {
            next.apply(edit, lib)?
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
