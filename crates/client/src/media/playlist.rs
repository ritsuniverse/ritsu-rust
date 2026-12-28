//! What plays next in the music player.
use super::same;
use ritsu_contracts::{MapInfo, collections::Row};
use std::collections::HashSet;

/// Rows are valid only until the library or its filters are replaced.
#[derive(Default)]
pub(crate) struct Playlist {
    /// Library, collection and shuffling the lists below were made for.
    made: Option<(u32, Option<u64>, usize, bool)>,
    /// One row per song, by title.
    songs: Vec<usize>,
    /// The same rows as they play.
    order: Vec<usize>,
    /// A collection, or every beatmap.
    pub source: Option<u64>,
    pub find: String,
}

impl Playlist {
    pub fn update(
        &mut self,
        revision: u32,
        maps: &[MapInfo],
        named: &[Row],
        current: usize,
        shuffle: bool,
    ) {
        let source = self
            .source
            .and_then(|id| sources(named).find(|row| row.id == id));
        self.source = source.map(|row| row.id);
        let size = source.map_or(maps.len(), |row| row.maps.len());
        let made = (revision, self.source, size, shuffle);
        if self.made == Some(made) {
            return;
        }
        self.made = Some(made);
        let mut seen = HashSet::new();
        let mut songs: Vec<_> = (0..maps.len())
            .filter(|i| source.is_none_or(|row| row.maps.contains(i)))
            .filter(|&i| seen.insert(song(&maps[i])))
            .map(|i| (plain(&maps[i].title), plain(&maps[i].artist), i))
            .collect();
        songs.sort();
        self.songs = songs.into_iter().map(|(_, _, i)| i).collect();
        self.order.clone_from(&self.songs);
        if !shuffle {
            return;
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let mut random = now.map_or(1, |t| t.as_nanos() as u64) | 1;
        for i in (1..self.order.len()).rev() {
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            self.order.swap(i, (random % (i as u64 + 1)) as usize);
        }
        if let Some(at) = self.place(maps, current) {
            self.order.swap(0, at);
        }
    }
    /// One step on or back from this song, around the end.
    pub fn step(&self, maps: &[MapInfo], current: usize, back: bool) -> Option<usize> {
        let count = self.order.len();
        let next = match self.place(maps, current) {
            Some(at) if back => (at + count - 1) % count,
            Some(at) => (at + 1) % count,
            // Not in this collection: start with its first song.
            None if back => count.checked_sub(1)?,
            None => 0,
        };
        let next = *self.order.get(next)?;
        (!same(maps.get(next)?, maps.get(current)?)).then_some(next)
    }
    /// Where the song of this row is in the playing order.
    fn place(&self, maps: &[MapInfo], row: usize) -> Option<usize> {
        let current = maps.get(row)?;
        self.order.iter().position(|&i| same(&maps[i], current))
    }
    /// Rows that match what was typed, by title.
    pub fn found(&self, maps: &[MapInfo]) -> Vec<usize> {
        let find = plain(&self.find);
        let words: Vec<_> = find.split_whitespace().collect();
        let fits = |&i: &usize| {
            let Some(map) = maps.get(i) else { return false };
            let text = plain(&format!("{} {}", map.title, map.artist));
            words.iter().all(|word| text.contains(word))
        };
        self.songs.iter().copied().filter(fits).collect()
    }
    pub fn is_empty(&self) -> bool {
        self.songs.is_empty()
    }
}

fn plain(text: &str) -> String {
    text.to_lowercase()
}
/// Difficulties of one song share it, like `same`.
fn song(map: &MapInfo) -> (&str, &str) {
    match map.catalogue.set_id.as_deref() {
        Some(id) if !matches!(id, "" | "0" | "-1") => (id, ""),
        _ => (&map.artist, &map.title),
    }
}

/// Collections that can be played from.
pub(crate) fn sources(named: &[Row]) -> impl Iterator<Item = &Row> {
    named
        .iter()
        .filter(|row| row.query.is_none() && !row.maps.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(title: &str, version: &str) -> MapInfo {
        MapInfo {
            catalogue: Default::default(),
            source: String::new(),
            difficulty: None,
            favorite: false,
            title: title.into(),
            artist: "Ritsu".into(),
            version: version.into(),
            creator: String::new(),
            duration_ms: 1000.,
            count: 1,
            best: 0,
        }
    }
    fn library() -> Vec<MapInfo> {
        ["Violet", "amber", "Coral", "Coral", "Beige", "Dune"]
            .iter()
            .enumerate()
            .map(|(i, title)| map(title, &i.to_string()))
            .collect()
    }
    fn row(id: u64, maps: &[usize], query: Option<&str>) -> Row {
        Row {
            id,
            parent: None,
            depth: 0,
            name: id.to_string(),
            path: id.to_string(),
            maps: maps.iter().copied().collect(),
            total: maps.len(),
            query: query.map(Into::into),
            ..Default::default()
        }
    }

    #[test]
    fn songs_follow_their_title_whatever_the_difficulty_playing() {
        let maps = library();
        let mut list = Playlist::default();
        list.update(1, &maps, &[], 3, false);
        assert_eq!(list.found(&maps), [1, 4, 2, 5, 0]);
        // The second difficulty of Coral is the same song.
        assert_eq!(list.step(&maps, 3, false), Some(5));
        assert_eq!(list.step(&maps, 3, true), Some(4));
        assert_eq!(list.step(&maps, 0, false), Some(1));
        assert_eq!(list.step(&maps, 1, true), Some(0));
    }

    #[test]
    fn shuffling_plays_every_song_once_from_the_current_one() {
        let maps = library();
        let mut list = Playlist::default();
        list.update(1, &maps, &[], 3, true);
        let mut heard = vec![];
        let mut at = 3;
        for _ in 0..4 {
            at = list.step(&maps, at, false).unwrap();
            heard.push(at);
        }
        heard.sort_unstable();
        assert_eq!(heard, [0, 1, 4, 5]);
        // The order stays while nothing changes, whatever plays.
        let order = list.order.clone();
        list.update(1, &maps, &[], 5, true);
        assert_eq!(list.order, order);
        assert_eq!(list.found(&maps), [1, 4, 2, 5, 0]);
    }

    #[test]
    fn a_collection_limits_the_songs_until_it_goes() {
        let maps = library();
        let named = [
            row(7, &[0, 5], None),
            row(8, &[1], Some("a")),
            row(9, &[], None),
        ];
        assert_eq!(sources(&named).map(|r| r.id).collect::<Vec<_>>(), [7]);
        let mut list = Playlist {
            source: Some(7),
            ..Default::default()
        };
        list.update(1, &maps, &named, 3, false);
        assert_eq!(list.found(&maps), [5, 0]);
        // The song playing is not in it.
        assert_eq!(list.step(&maps, 3, false), Some(5));
        list.update(1, &maps, &[], 3, false);
        assert_eq!(list.source, None);
        assert_eq!(list.found(&maps).len(), 5);
    }

    #[test]
    fn typing_keeps_songs_with_every_word() {
        let maps = library();
        let mut list = Playlist::default();
        list.update(1, &maps, &[], 0, false);
        list.find = " RITSU cor".into();
        assert_eq!(list.found(&maps), [2]);
        list.find = "nothing".into();
        assert!(list.found(&maps).is_empty() && !list.is_empty());
    }

    #[test]
    fn one_song_alone_has_no_next() {
        let maps = [map("Violet", "a"), map("Violet", "b")];
        let mut list = Playlist::default();
        list.update(1, &maps, &[], 1, true);
        assert_eq!(list.step(&maps, 1, false), None);
        assert_eq!(Playlist::default().step(&[], 0, false), None);
    }
}
