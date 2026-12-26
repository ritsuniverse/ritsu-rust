//! The scores of all the profiles of this computer, which desktop reads: for
//! Song Select and the ranking of the profile page.
use super::Client;
use egui::Ui;
use ritsu_contracts::{
    MapInfo,
    profiles::Ruleset,
    ranked::{Board, Player},
};
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Ranked {
    mode: Option<Ruleset>,
    request: Option<Player>,
    board: Option<Board>,
    failed: bool,
    installed: HashMap<String, usize>,
    standings: HashMap<usize, usize>,
    revision: Option<(u64, usize)>,
}
impl Ranked {
    pub(super) fn board(&self) -> Option<&Board> {
        self.board.as_ref()
    }
}

impl Client {
    /// The ranking of the profile page.
    pub fn open_ranked(&mut self) {
        self.open_profile(Some(ritsu_contracts::profiles::page::Section::Ranking));
    }
    pub fn all_profiles_selected(&self) -> bool {
        self.song.all_profiles
    }
    /// Reads them again, with the profile in use as it is now.
    pub(super) fn request_song_scores(&mut self) {
        let local = &self.settings.host.local;
        let mode = self.mode.ruleset;
        let (id, name) = (local.active.clone(), local.profile_name().into());
        let player = if mode == Ruleset::Osu {
            Player::from_book(id, name, &local.book)
        } else {
            Player {
                id,
                name,
                country: local.book.country.clone(),
                ..Default::default()
            }
        };
        // What was read before stays until then, in the same mode.
        let board = self.ranked.board.take();
        self.ranked = Ranked {
            board: board.filter(|_| self.ranked.mode == Some(mode)),
            mode: Some(mode),
            request: Some(player),
            ..Default::default()
        };
    }
    /// Something on the screen shows them.
    pub fn wants_ranked(&self) -> bool {
        self.profile_open() || self.song.all_profiles
    }
    pub(super) fn show_song_scores(&self, ui: &mut Ui, selected: usize) {
        let Some(board) = &self.ranked.board else {
            ui.label(if self.ranked.failed {
                "Could not load scores"
            } else {
                "Loading scores…"
            });
            return;
        };
        let Some(map) = self
            .ranked
            .standings
            .get(&selected)
            .and_then(|&i| board.maps.get(i))
        else {
            ui.label("No local scores yet");
            return;
        };
        egui::ScrollArea::vertical()
            .id_salt(selected)
            .show(ui, |ui| {
                for (rank, &(p, i)) in map.best.iter().enumerate() {
                    let player = &board.players[p];
                    let score = &player.scores[i];
                    ui.strong(format!(
                        "#{}   {}    ·    {}",
                        rank + 1,
                        player.name,
                        score.points
                    ));
                    ui.label(format!(
                        "{}    {:.2}%    {}×    {}",
                        score.grade, score.accuracy, score.combo, score.mods_label
                    ));
                    ui.separator();
                }
            });
    }
    pub fn take_ranked_player(&mut self) -> Option<Player> {
        // A new mode invalidates all player, score and map indices.
        if self.wants_ranked() && self.ranked.mode != Some(self.mode.ruleset) {
            self.request_song_scores();
        }
        self.ranked.request.take()
    }
    pub fn ranked_result(&mut self, result: Option<Board>) {
        self.ranked.failed = result.is_none();
        self.ranked.board = result;
        self.ranked.revision = None;
    }
    pub fn index_ranked_maps(&mut self, revision: u64, ids: &[String], maps: &[MapInfo]) {
        let panel = &mut self.ranked;
        let Some(board) = &mut panel.board else {
            return;
        };
        let key = (revision, ids.len());
        if panel.revision == Some(key) {
            return;
        }
        panel.revision = Some(key);
        panel.installed.clear();
        let wanted: std::collections::HashSet<_> =
            board.maps.iter().map(|m| m.hash.as_str()).collect();
        for (i, id) in ids.iter().enumerate() {
            if !id.is_empty() && wanted.contains(id.as_str()) {
                panel.installed.entry(id.clone()).or_insert(i);
            }
        }
        panel.standings = board
            .maps
            .iter()
            .enumerate()
            .filter_map(|(i, m)| Some((*panel.installed.get(&m.hash)?, i)))
            .collect();
        if panel.mode != Some(Ruleset::Osu) {
            let title = |hash: &str| {
                panel
                    .installed
                    .get(hash)
                    .and_then(|&i| maps.get(i))
                    .map_or_else(
                        || format!("Difficulty {}", &hash[..12]),
                        |m| format!("{} - {} [{}]", m.artist, m.title, m.version),
                    )
            };
            for map in &mut board.maps {
                map.title = title(&map.hash);
            }
            for score in board.players.iter_mut().flat_map(|p| &mut p.scores) {
                score.title = title(&score.map);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritsu_contracts::profiles::{Book, Play};

    #[test]
    fn a_mode_change_discards_the_old_scores_and_names_the_converted_ones() {
        let mut client = Client::default();
        client.set_profiles("me".into(), vec![("me".into(), "Active".into())]);
        let play = Play {
            title: "Test song [Normal]".into(),
            map: "a".repeat(64),
            accuracy: 96.,
            score: 420,
            replay: Some("local".into()),
            ..Default::default()
        };
        client.set_profile_book(Book {
            plays: vec![play],
            ..Default::default()
        });
        client.open_ranked();
        assert!(client.profile_open());
        let player = client.take_ranked_player().unwrap();
        assert_eq!(player.total, 420);
        client.ranked_result(Some(Board::new(player, vec![], 0)));
        client.select_ruleset(Ruleset::Mania, 0, &[(1 << 30, "MR")]);
        let me = client.take_ranked_player().unwrap();
        assert!(me.scores.is_empty() && client.ranked.board.is_none());
        let id = "b".repeat(64);
        let score = ritsu_contracts::ranked::Score {
            map: id.clone(),
            title: String::new(),
            points: 500,
            accuracy: 99.,
            mods: 1 << 30,
            mods_label: "MR".into(),
            grade: "S",
            combo: 42,
            time: 1,
            new_best: false,
            place: None,
            index: None,
            replay: true,
            native_file: Some("example.rmn".into()),
            pp: Some(12.5),
        };
        let me = Player::from_scores(me.id, me.name, me.country, vec![score]);
        client.ranked_result(Some(Board::new(me, vec![], 0)));
        let map = MapInfo {
            catalogue: Default::default(),
            source: String::new(),
            difficulty: None,
            favorite: false,
            title: "Song".into(),
            artist: "Artist".into(),
            version: "Converted".into(),
            creator: String::new(),
            duration_ms: 5000.,
            count: 3,
            best: 0,
        };
        client.index_ranked_maps(5, std::slice::from_ref(&id), &[map]);
        let board = client.ranked.board().unwrap();
        assert_eq!(board.maps[0].title, "Artist - Song [Converted]");
        assert_eq!(client.ranked.installed[&id], 0);
        client.index_ranked_maps(6, &[], &[]);
        assert!(client.ranked.installed.is_empty());
    }
}
