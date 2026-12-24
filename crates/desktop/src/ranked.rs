//! Snapshot other Ritsu profiles on demand, without opening their libraries.
use super::{preferences, profiles, App};
use ritsu_contracts::{
    profiles::Ruleset,
    ranked::{Board, Player, Score},
};
use std::{fs, path::Path, thread};

#[derive(Default)]
pub(super) struct Worker(Option<thread::JoinHandle<Board>>);

// Native histories are independent of the standard score book, including for conversions.
// Only read bounded score headers through the same validators as the replay browser.
fn native_scores(dir: &Path, mode: Ruleset) -> Result<Vec<Score>, String> {
    let history = profiles::native::History::load(dir, mode, Default::default())?;
    let mut scores = Vec::new();
    for (i, (p, failed)) in history.book.plays.iter().zip(history.failed).enumerate() {
        if failed
            || p.excluded
            || !history.book.includes_map(p)
            || p.score == 0
            || !(0.0..=100.0).contains(&p.accuracy)
        {
            continue;
        }
        scores.push(Score {
            map: p.map.clone(),
            title: p.title.clone(),
            points: p.score,
            accuracy: p.accuracy,
            mods: p.mods,
            mods_label: crate::native_hub::speed_label(
                crate::native_hub::names(crate::mode_launch::mods(mode), p.mods),
                p.native_rate,
            ),
            grade: history.grades[i],
            combo: p.combo,
            time: p.unix_seconds,
            new_best: false,
            place: None,
            index: None,
            replay: p.replay.is_some(),
            native_file: p.replay.clone(),
            pp: p.pp,
        });
    }
    Ok(scores)
}

fn read_player(dir: &Path, id: String, name: String, mode: Ruleset) -> Result<Player, String> {
    preferences::check_directory(dir)?;
    match fs::symlink_metadata(dir.join(profiles::HISTORY)) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Ok(meta) if meta.is_file() => {
            #[cfg(windows)]
            {
                use std::os::windows::fs::MetadataExt;
                if meta.file_attributes() & 0x400 != 0 {
                    return Err("Redirected score book".into());
                }
            }
        }
        _ => return Err("Invalid score book".into()),
    }
    let book = profiles::read(dir)?;
    if mode == Ruleset::Osu {
        return Ok(Player::from_book(id, name, &book));
    }
    Ok(Player::from_scores(
        id,
        name,
        book.country,
        native_scores(dir, mode)?,
    ))
}

fn read_board(root: &Path, mut active: Player, mode: Ruleset) -> Board {
    let mut others = vec![];
    let mut skipped = 0;
    if mode != Ruleset::Osu {
        match native_scores(&root.join(&active.id), mode) {
            Ok(scores) => {
                active = Player::from_scores(active.id, active.name, active.country, scores)
            }
            Err(_) => skipped += 1,
        }
    }
    for (id, name) in preferences::profiles(root) {
        if id == active.id {
            continue;
        }
        match read_player(&root.join(&id), id, name, mode) {
            Ok(player) => others.push(player),
            Err(_) => skipped += 1,
        }
    }
    Board::new(active, others, skipped)
}

impl App {
    pub(super) fn refresh_ranked(&mut self) {
        if !self.ui.ranked_open() && !self.ui.all_profiles_selected() {
            self.ranked.0 = None;
            return;
        }
        if let Some(player) = self.ui.take_ranked_player() {
            let mode = self.modes.mode.unwrap_or(Ruleset::Osu);
            if let Some(root) = self.lib.dir.parent().map(Path::to_owned) {
                self.ranked.0 = Some(thread::spawn(move || read_board(&root, player, mode)));
            } else {
                self.ui.ranked_result(Some(Board::new(player, vec![], 0)));
            }
        }
        if self.ranked.0.as_ref().is_some_and(|job| job.is_finished()) {
            self.ui
                .ranked_result(self.ranked.0.take().unwrap().join().ok());
        }
        let revision = self.browser_revision();
        let library = self.modes.projection.as_ref().unwrap_or(&self.lib);
        self.ui
            .index_ranked_maps(revision, &library.ids, &library.maps);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ranked_reads_only_other_local_histories_without_writes() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let active = Player {
            id: "local-001".into(),
            ..Default::default()
        };
        let mut book = ritsu_contracts::profiles::Book::default();
        book.plays.push(ritsu_contracts::profiles::Play {
            map: "a".repeat(64),
            score: 124,
            ..Default::default()
        });
        let data = serde_json::to_vec(&book).unwrap();
        let valid = format!("local-{}", "1".repeat(32));
        for id in [
            "local-001",
            &valid,
            &format!("archived-local-{}", "2".repeat(32)),
            "Modosu",
        ] {
            let path = root.join(id);
            fs::create_dir(&path).unwrap();
            fs::write(path.join("name.txt"), id).unwrap();
            fs::write(path.join(profiles::HISTORY), &data).unwrap();
        }
        let bad = root.join(format!("local-{}", "3".repeat(32)));
        fs::create_dir(&bad).unwrap();
        fs::write(bad.join("name.txt"), "unreadable").unwrap();
        fs::write(bad.join(profiles::HISTORY), "invalid").unwrap();
        let board = read_board(root, active, Ruleset::Osu);
        assert_eq!(board.skipped, 1);
        assert_eq!(board.players.len(), 2);
        assert_eq!(board.players[0].id, valid);
        assert_eq!(board.players[board.active].total, 0);
        assert_eq!(
            fs::read(root.join(valid).join(profiles::HISTORY)).unwrap(),
            data
        );
        assert_eq!(fs::read(bad.join(profiles::HISTORY)).unwrap(), b"invalid");
    }

    #[test]
    fn ranked_native_scores_are_separate_per_mode_and_profile() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let first = root.join("local-001");
        let guest = root.join(format!("local-{}", "b".repeat(32)));
        let foreign = root.join("Modosu");
        let id = "a".repeat(64);
        let md5 = "c".repeat(32);
        for dir in [&first, &guest, &foreign] {
            fs::create_dir(dir).unwrap();
            fs::write(dir.join("name.txt"), "Player").unwrap();
        }
        let mut taiko = crate::taiko_scores::Score {
            rate: None,
            id: id.clone(),
            md5: md5.clone(),
            mods: 1 << 31,
            time: 1,
            score: 400,
            great: 1,
            ok: 0,
            miss: 0,
            combo: 1,
            acc: 100.,
            pp: None,
            failed: false,
            strong: 0,
            bonus: 0,
        };
        let saved = taiko.save(&first, &[]).unwrap();
        let before = fs::read(&saved).unwrap();
        taiko.score = 300;
        taiko.time = 2;
        taiko.save(&first, &[]).unwrap();
        taiko.score = 600;
        taiko.save(&guest, &[]).unwrap();
        taiko.save(&foreign, &[]).unwrap();
        taiko.failed = true;
        taiko.save(&first, &[]).unwrap();
        taiko.failed = false;
        taiko.acc = 101.;
        taiko.save(&first, &[]).unwrap();
        crate::catch_scores::Score {
            rate: None,
            id: id.clone(),
            md5: md5.clone(),
            mods: 0,
            time: 3,
            score: 420,
            fruits: 1,
            droplets: 0,
            miss: 0,
            combo: 1,
            acc: 100.,
            pp: None,
            failed: false,
            tiny: 0,
            tiny_miss: 0,
            bananas: 0,
        }
        .save(&first, &[])
        .unwrap();
        crate::mania_scores::Score {
            rate: None,
            id,
            md5,
            mods: 0,
            time: 4,
            score: 430,
            perfect: 1,
            great: 0,
            good: 0,
            ok: 0,
            meh: 0,
            miss: 0,
            combo: 1,
            acc: 100.,
            pp: None,
            failed: false,
            keys: 4,
        }
        .save(&first, &[])
        .unwrap();
        let board = |mode| {
            read_board(
                root,
                Player {
                    id: "local-001".into(),
                    ..Default::default()
                },
                mode,
            )
        };
        let b = board(Ruleset::Taiko);
        assert_eq!(b.players.len(), 2);
        let me = &b.players[b.active];
        assert_eq!((me.total, me.rank, me.scores.len()), (400, Some(2), 2));
        assert_eq!(me.scores[1].place, Some(2));
        assert_eq!(me.scores[1].mods_label, "SW");
        assert!(me
            .scores
            .iter()
            .all(|s| s.index.is_none() && s.replay && s.native_file.is_some()));
        assert_eq!(board(Ruleset::Catch).players[0].total, 420);
        assert_eq!(board(Ruleset::Mania).players[0].total, 430);
        assert!(board(Ruleset::Osu).maps.is_empty());
        assert_eq!(fs::read(saved).unwrap(), before);
        assert!(!first.join(profiles::HISTORY).exists());
    }
}
