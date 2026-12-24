//! Profile-owned collection tree. Map IDs are keys only, never opened or modified here.
use crate::library::{atomic, Library};
use ritsu_contracts::collections::{Edit, Row, Snapshot};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::path::{Path, PathBuf};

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
    // Each difficulty lives directly in one folder within a collection.
    files: BTreeSet<String>,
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
            },
        );
        self.lineage(id)?;
        Ok(Some(id))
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
                let subtree: Vec<_> = self
                    .nodes
                    .keys()
                    .copied()
                    .filter(|&i| self.lineage(i).unwrap().contains(&id))
                    .collect();
                for i in subtree {
                    let removed = self.nodes.remove(&i).unwrap();
                    if let Some(p) = parent {
                        self.nodes.get_mut(&p).unwrap().files.extend(removed.files);
                    }
                }
                return Ok(parent);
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
                self.manual(target)?;
                self.apply(Edit::Remove(source, maps.clone()), lib)?;
                self.apply(Edit::Put(target, maps), lib)?;
            }
            Edit::Put(id, ref indices) | Edit::Remove(id, ref indices) => {
                self.manual(id)?;
                let root = *self.lineage(id)?.last().unwrap();
                let paths: BTreeSet<_> = indices
                    .iter()
                    .map(|&i| crate::queue::key(lib, i).ok_or("Unknown difficulty"))
                    .collect::<Result<_, _>>()?;
                for i in self.nodes.keys().copied().collect::<Vec<_>>() {
                    if self.lineage(i)?.last() == Some(&root) {
                        self.nodes
                            .get_mut(&i)
                            .unwrap()
                            .files
                            .retain(|p| !paths.contains(p));
                    }
                }
                if matches!(edit, Edit::Put(..)) {
                    self.nodes.get_mut(&id).unwrap().files.extend(paths);
                }
            }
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
        let mut order = vec![];
        for (&id, node) in &self.nodes {
            let mut chain = self.lineage(id).unwrap();
            let indices: Vec<_> = node
                .files
                .iter()
                .filter_map(|p| lookup.get(p).copied())
                .collect();
            for &i in &chain {
                let row = rows.entry(i).or_default();
                row.maps.extend(&indices);
                row.total += node.files.len();
            }
            chain.reverse();
            let row = rows.get_mut(&id).unwrap();
            row.id = id;
            row.parent = node.parent;
            row.query = node.query.clone();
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
            .map(|chain| rows.remove(chain.last().unwrap()).unwrap())
            .collect()
    }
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
        store.edit(&lib, 0, Edit::Remove(2, vec![0])).unwrap();
        assert_eq!(store.sync(&lib, 0).unwrap().rows[0].total, 1);
        store.edit(&lib, 0, Edit::Undo).unwrap();
        store.edit(&lib, 0, Edit::Delete(2)).unwrap();
        let rows = store.sync(&lib, 0).unwrap().rows;
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].total, 2);
        store.edit(&lib, 0, Edit::Delete(1)).unwrap();
        assert_eq!(store.sync(&lib, 0).unwrap().rows.len(), 1);
    }
}
