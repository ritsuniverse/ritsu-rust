//! Anonymous beatmap catalogue.
use crate::profiles::Ruleset;
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Source {
    #[default]
    Auto,
    Torii,
    Hinai,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    /// None: every mode.
    pub ruleset: Option<Ruleset>,
    pub source: Source,
    pub text: String,
    pub status: &'static str,
    pub sort: &'static str,
    /// From the smallest, or from A to Z.
    pub ascending: bool,
    pub explicit: bool,
    /// Numbers of the catalogues, zero for any.
    pub genre: u8,
    pub language: u8,
    /// Only the sets with one.
    pub video: bool,
    pub storyboard: bool,
    /// With another mode, those made for osu! too.
    pub converts: bool,
    /// Beatmaps that only Torii has.
    pub torii: bool,
    /// Marked by Torii as made by a program.
    pub ai: bool,
}
pub const STATUSES: [&str; 7] = [
    "leaderboard",
    "any",
    "ranked",
    "qualified",
    "loved",
    "pending",
    "graveyard",
];
pub const SORTS: [&str; 9] = [
    "ranked",
    "relevance",
    "updated",
    "plays",
    "favourites",
    "rating",
    "difficulty",
    "title",
    "artist",
];
impl Default for Query {
    fn default() -> Self {
        Self {
            ruleset: Some(Ruleset::Osu),
            source: Source::Auto,
            text: String::new(),
            status: "leaderboard",
            sort: "ranked",
            ascending: false,
            explicit: false,
            genre: 0,
            language: 0,
            video: false,
            storyboard: false,
            converts: false,
            torii: true,
            ai: true,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cursor(pub Source, pub String);
#[derive(Debug)]
pub enum Request {
    Search(Query, Option<Cursor>),
    Download(Source, u64),
    DownloadVideo(Source, u64),
    Similar,
    /// The page of the selected difficulty on osu!, in the browser.
    Page,
}
/// Answer of a download when no server could be reached.
pub const UNREACHABLE: &str = "unreachable";
/// A beatmap set to fetch, or one that did not come.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Download {
    pub source: Source,
    pub id: u64,
    pub video: bool,
    pub title: String,
    /// The collection or folder it goes to.
    pub into: Option<u64>,
}
impl Download {
    pub fn request(&self) -> Request {
        if self.video {
            Request::DownloadVideo(self.source, self.id)
        } else {
            Request::Download(self.source, self.id)
        }
    }
    /// How its beatmaps are marked once in the library.
    pub fn set_id(&self) -> String {
        format!("download-{}", self.id)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Chart {
    pub name: String,
    pub stars: f64,
    pub mode: Ruleset,
}
/// Where the cover and the extract of a set are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Media {
    pub source: Source,
    pub id: u64,
    /// Only Torii has it, at another address.
    pub local: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Set {
    pub id: u64,
    pub title: String,
    pub artist: String,
    pub creator: String,
    pub status: Option<i32>,
    /// From the easiest.
    pub charts: Vec<Chart>,
    pub seconds: u32,
    pub bpm: f64,
    pub media: Media,
}
/// Whether each server answered the last time. None: not asked yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Health {
    pub torii: Option<bool>,
    pub hinai: Option<bool>,
}
/// The answer to a search.
#[derive(Debug)]
pub struct Found {
    pub query: Query,
    /// Whether it follows what was already found.
    pub more: bool,
    pub page: Result<Page, String>,
    pub health: Health,
}
#[derive(Clone, Debug)]
pub struct Page {
    pub source: Source,
    pub sets: Vec<Set>,
    pub next: Option<Cursor>,
    pub total: Option<u64>,
}
