//! Offline equivalent of RitsuRankedPlayer, Best, Submission and Beatmap.
//! A score board, independent of the PP estimate and its weighting.
use crate::{mods, profiles::Book};
use std::collections::HashMap;

#[derive(Default)]
pub struct Player {
    pub id: String,
    pub name: String,
    pub country: String,
    pub rank: Option<usize>,
    pub total: u128,
    pub accuracy: f64,
    pub grades: [usize; 3],
    pub scores: Vec<Score>,
}

pub struct Score {
    pub map: String,
    pub title: String,
    pub points: u64,
    pub accuracy: f64,
    pub mods: u32,
    pub mods_label: String,
    pub grade: &'static str,
    pub combo: u32,
    pub time: u64,
    pub new_best: bool,
    /// Only the current personal best has a place on the beatmap.
    pub place: Option<usize>,
    /// Index into the standard score book. Native files have no book entry.
    pub index: Option<usize>,
    pub replay: bool,
    pub native_file: Option<String>,
    pub pp: Option<f64>,
}

impl Player {
    pub fn from_book(id: String, name: String, book: &Book) -> Self {
        let mut scores = Vec::new();
        for (index, p) in book.plays.iter().enumerate() {
            if p.excluded
                || !book.includes_map(p)
                || p.score == 0
                || !mods::valid(p.mods)
                || p.config.as_ref().is_some_and(|c| {
                    c.validate().is_err()
                        || c.mods != p.mods
                        || !c
                            .parameters
                            .keys()
                            .all(|key| matches!(key.as_str(), "HT" | "DT" | "NC" | "DC"))
                })
                || !(0.0..=100.0).contains(&p.accuracy)
                || p.map.len() != 64
                || !p.map.bytes().all(|b| b.is_ascii_hexdigit())
            {
                continue;
            }
            let grade = crate::profiles::grade(p.accuracy, p.misses, false);
            scores.push(Score {
                map: p.map.to_ascii_lowercase(),
                title: p.title.clone(),
                points: p.score,
                accuracy: p.accuracy,
                mods: p.mods,
                mods_label: p.mods_label(),
                grade,
                combo: p.combo,
                time: p.unix_seconds,
                new_best: false,
                place: None,
                index: Some(index),
                replay: p.replay.is_some(),
                native_file: None,
                pp: p.pp,
            });
        }
        Self::from_scores(id, name, book.country.clone(), scores)
    }

    /// The caller supplies eligible plays from a single ruleset.
    pub fn from_scores(id: String, name: String, country: String, mut scores: Vec<Score>) -> Self {
        // Stable order keeps the first performance when totals tie.
        scores.sort_by_key(|s| s.time);
        let mut best = HashMap::new();
        for s in &mut scores {
            let previous = best.entry(s.map.clone()).or_insert(0);
            if s.points > *previous {
                *previous = s.points;
                s.new_best = true;
            }
        }
        let mut player = Self {
            id,
            name,
            country,
            ..Default::default()
        };
        let count = best.len();
        for s in &mut scores {
            if best.get(&s.map) == Some(&s.points) {
                best.remove(&s.map);
                s.place = Some(1);
                player.total += u128::from(s.points);
                player.accuracy += s.accuracy / count as f64;
                if let Some(i) = ["SS", "S", "A"].iter().position(|g| *g == s.grade) {
                    player.grades[i] += 1;
                }
            }
        }
        scores.reverse();
        player.scores = scores;
        player
    }
}

pub struct Beatmap {
    pub hash: String,
    pub title: String,
    pub last_played: u64,
    pub best: Vec<(usize, usize)>,
}

pub struct Board {
    pub players: Vec<Player>,
    pub active: usize,
    pub maps: Vec<Beatmap>,
    pub skipped: usize,
}

impl Board {
    pub fn new(active: Player, mut others: Vec<Player>, skipped: usize) -> Self {
        let id = active.id.clone();
        others.retain(|p| p.total > 0 && p.id != id);
        others.push(active);
        let mut players = others;
        players.sort_by(|a, b| b.total.cmp(&a.total).then_with(|| a.id.cmp(&b.id)));
        let active = players.iter().position(|p| p.id == id).unwrap();
        let mut maps = HashMap::new();
        let mut rank = 0;
        let mut previous = 0;
        for (i, p) in players.iter_mut().enumerate() {
            if p.total != previous {
                rank = i + 1;
                previous = p.total;
            }
            p.rank = (p.total > 0).then_some(rank);
            for (j, s) in p.scores.iter().enumerate() {
                let map = maps.entry(s.map.as_str()).or_insert_with(|| Beatmap {
                    hash: s.map.clone(),
                    title: s.title.clone(),
                    last_played: s.time,
                    best: vec![],
                });
                map.last_played = map.last_played.max(s.time);
                if s.place.is_some() {
                    map.best.push((i, j));
                }
            }
        }
        let mut maps: Vec<_> = maps.into_values().collect();
        for map in &mut maps {
            map.best
                .sort_by_key(|&(i, j)| std::cmp::Reverse(players[i].scores[j].points));
            let (mut previous, mut place) = (0, 0);
            for (k, &(i, j)) in map.best.iter().enumerate() {
                let score = &mut players[i].scores[j];
                if score.points != previous {
                    place = k + 1;
                    previous = score.points;
                }
                score.place = Some(place);
            }
        }
        maps.sort_by(|a, b| {
            b.last_played
                .cmp(&a.last_played)
                .then_with(|| a.hash.cmp(&b.hash))
        });
        Self {
            players,
            active,
            maps,
            skipped,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::Play;
    fn player(id: &str, plays: &[(char, u64)]) -> Player {
        let mut book = Book::default();
        for &(c, score) in plays {
            book.plays.push(Play {
                map: c.to_string().repeat(64),
                score,
                accuracy: 98.,
                unix_seconds: book.plays.len() as u64,
                ..Default::default()
            });
        }
        Player::from_book(id.into(), "Same name".into(), &book)
    }
    #[test]
    fn ranked_score_is_best_per_hash_and_ties_share_the_place() {
        let b = Board::new(
            player("b", &[('a', 1), ('a', 4), ('a', 4), ('c', 1)]),
            vec![player("a", &[('a', 4), ('b', 1)]), player("c", &[('a', 3)])],
            0,
        );
        assert_eq!(b.active, 1);
        assert_eq!(b.players[2].rank, Some(3));
        assert_eq!(b.players[2].scores[0].place, Some(3));
        let p = &b.players[b.active];
        assert_eq!(
            (p.total, p.rank, p.grades, p.accuracy),
            (5, Some(1), [0, 2, 0], 98.)
        );
        assert!(!p.scores[1].new_best);
        assert_eq!(p.scores[2].place, Some(1));
        assert!(p.scores[3].new_best && p.scores[3].place.is_none());
        assert_eq!(b.maps[1].best.len(), 3);
    }
    #[test]
    fn ranked_excludes_hidden_plays_unsupported_mods_and_invalid_data() {
        let mut book = Book::default();
        for (c, mods, excluded) in [
            ('a', 0, true),
            ('b', 2048, false),
            ('c', 128, false),
            ('d', 0, false),
            ('e', 0, false),
            ('z', 0, false),
        ] {
            book.plays.push(Play {
                map: c.to_string().repeat(64),
                mods,
                excluded,
                set: Some("set".into()),
                score: 123,
                ..Default::default()
            });
        }
        book.excluded_maps.insert("d".repeat(64));
        let make = |b: &Book| Player::from_book("id".into(), "Me".into(), b);
        assert_eq!(make(&book).total, 123);
        book.excluded_sets.insert("set".into());
        let board = Board::new(make(&book), vec![player("x", &[])], 0);
        assert_eq!(board.players.len(), 1);
        assert_eq!(board.players[0].rank, None);
        assert!(board.maps.is_empty());
        book.included_maps.insert("e".repeat(64));
        assert_eq!(make(&book).scores[0].index, Some(4));
    }
}
