use std::collections::BTreeSet;

#[derive(Debug)]
pub enum Edit {
    Create(Option<u64>, String),
    CreateSmart {
        name: String,
        query: String,
    },
    SetQuery(u64, String),
    Rename(u64, String),
    Delete(u64),
    MoveFolder(u64, u64),
    Put(u64, Vec<usize>),
    MoveMembers {
        source: u64,
        target: u64,
        maps: Vec<usize>,
    },
    Remove(u64, Vec<usize>),
    Undo,
}

/// Immutable projection of one profile onto the active library.
#[derive(Debug, Default)]
pub struct Row {
    pub id: u64,
    pub parent: Option<u64>,
    pub depth: usize,
    pub name: String,
    pub path: String,
    pub maps: BTreeSet<usize>,
    pub total: usize,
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
