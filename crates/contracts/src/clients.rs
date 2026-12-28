//! Taking the settings and the collections of another client of this computer.
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Which clients are there.
    Look,
    /// By their place in the list.
    Settings(usize),
    Collections(usize),
    /// A client that is somewhere else.
    Folder(PathBuf),
    /// What was taken last.
    Undo,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    pub path: PathBuf,
}

/// How the last thing asked went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Told {
    /// Settings that are not the same as before.
    Settings(usize),
    Collections {
        made: usize,
        maps: usize,
        /// Difficulties the library lacks.
        missing: usize,
    },
    NoClient,
    Undone,
    Failed(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct State {
    pub clients: Vec<Found>,
    pub reading: bool,
    pub told: Option<Told>,
    pub can_undo: bool,
}
