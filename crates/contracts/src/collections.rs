use crate::picked::Picked;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug)]
pub enum Edit {
    Create(Option<u64>, String),
    /// A new collection that already holds these difficulties.
    Gather(String, Vec<usize>, Option<Picked>),
    CreateSmart {
        name: String,
        query: String,
    },
    SetQuery(u64, String),
    Rename(u64, String),
    /// A folder goes with those inside it. Its difficulties stay in the
    /// collection.
    Delete(u64),
    /// Only this folder: what it holds moves one level up.
    Dissolve(u64),
    /// Whether a difficulty stays in a single folder, the last one chosen.
    Single(u64, bool),
    MoveFolder(u64, u64),
    Put(u64, Vec<usize>),
    /// The same, with the mods to play them with.
    PutWith(u64, Vec<usize>, Picked),
    MoveMembers {
        source: u64,
        target: u64,
        maps: Vec<usize>,
    },
    /// From a folder, or from the whole collection.
    Remove(u64, Vec<usize>),
    /// The difficulties that are not in the library any more.
    Forget(u64),
    Undo,
}

/// Immutable projection of one profile onto the active library.
#[derive(Debug, Default, Clone)]
pub struct Row {
    pub id: u64,
    pub parent: Option<u64>,
    pub depth: usize,
    pub name: String,
    pub path: String,
    /// With those of its folders.
    pub maps: BTreeSet<usize>,
    /// Directly here.
    pub own: BTreeSet<usize>,
    /// Even those the library lacks.
    pub total: usize,
    pub single: bool,
    /// Mods saved with a difficulty, for a whole collection.
    pub mods: BTreeMap<usize, Picked>,
    /// Smart collections derive their membership from the local search index.
    pub query: Option<String>,
}

#[derive(Default)]
pub struct Snapshot {
    pub rows: Vec<Row>,
    pub reset: bool,
    pub can_undo: bool,
    pub error: Option<String>,
}
