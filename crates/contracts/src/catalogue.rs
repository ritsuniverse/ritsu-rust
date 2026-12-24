//! Anonymous beatmap catalogue.
use crate::profiles::Ruleset;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Source {
    #[default]
    Auto,
    Torii,
    Hinai,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    pub ruleset: Ruleset,
    pub source: Source,
    pub text: String,
    pub status: &'static str,
    pub sort: &'static str,
    pub explicit: bool,
}
impl Default for Query {
    fn default() -> Self {
        Self {
            ruleset: Ruleset::Osu,
            source: Source::Auto,
            text: String::new(),
            status: "any",
            sort: "updated_desc",
            explicit: false,
        }
    }
}
#[derive(Clone, Debug)]
pub struct Cursor(pub Source, pub String);
#[derive(Debug)]
pub enum Request {
    Search(Query, Option<Cursor>),
    Download(Source, u64),
    DownloadVideo(Source, u64),
    Similar,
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
#[derive(Debug)]
pub struct Set {
    pub id: u64,
    pub title: String,
    pub artist: String,
    pub creator: String,
    pub status: String,
    pub difficulties: Vec<String>,
}
#[derive(Debug)]
pub struct Page {
    pub query: Query,
    pub source: Source,
    pub sets: Vec<Set>,
    pub next: Option<Cursor>,
    pub total: Option<u64>,
}
