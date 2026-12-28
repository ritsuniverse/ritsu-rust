//! Transfer a single explicit history entry. Commit the destination first so
//! an interrupted transfer can never remove the last copy of the score.
use super::{atomic, preferences, profiles, App, Library};
use ritsu_contracts::profiles::{Book, Play};
use std::{collections::BTreeSet, fs, path::Path};
fn pin(p: &Play, i: usize) -> String {
    format!("{}-{}-{i}", p.map, p.unix_seconds)
}
fn encode<T: serde::Serialize>(data: &T) -> Result<Vec<u8>, String> {
    serde_json::to_vec(data).map_err(|e| e.to_string())
}
fn backup(dir: &Path, book: &Book) -> Result<(), String> {
    let mut file = tempfile::Builder::new()
        .prefix("before-transfer-")
        .suffix(".json")
        .tempfile_in(dir)
        .map_err(|e| e.to_string())?;
    serde_json::to_writer(&mut file, book).map_err(|e| e.to_string())?;
    file.as_file().sync_all().map_err(|e| e.to_string())?;
    file.keep().map_err(|e| e.to_string())?;
    Ok(())
}
impl App {
    pub(super) fn transfer_play(&mut self, index: usize, id: &str) -> Result<(), String> {
        let src = &self.lib.dir;
        let root = src.parent().ok_or("Missing profiles folder")?;
        if !preferences::profiles(root).iter().any(|(s, _)| s == id) {
            return Err("Unknown destination".into());
        }
        let dst = root.join(id);
        preferences::check_directory(&dst)?;
        if src == &dst || !dst.is_dir() {
            return Err("Choose another existing local profile".into());
        }
        for dir in [src, &dst] {
            if dir
                .join("speedrun-v1.json")
                .try_exists()
                .map_err(|e| e.to_string())?
            {
                return Err("Speedrun scores cannot be transferred".into());
            }
        }
        let mut from = profiles::read(src)?;
        if &from != self.ui.command_book() {
            return Err("History has changed or a replay is missing. Refresh the profile.".into());
        }
        let play = from.plays.get(index).ok_or("Missing play")?;
        let mut to = profiles::read(&dst)?;
        if to.plays.iter().any(|p| {
            p.map == play.map
                && p.unix_seconds == play.unix_seconds
                && p.score == play.score
                && p.mods == play.mods
        }) {
            return Err("This score already exists on the destination profile".into());
        }
        let pin_path = src.join("marked-scores.json");
        let pins = if pin_path.try_exists().map_err(|e| e.to_string())? {
            let old: BTreeSet<String> =
                serde_json::from_slice(&fs::read(&pin_path).map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())?;
            let updated: BTreeSet<_> = from
                .plays
                .iter()
                .enumerate()
                .filter(|(i, p)| *i != index && old.contains(&pin(p, *i)))
                .map(|(i, p)| pin(p, i - usize::from(i > index)))
                .collect();
            Some(encode(&updated)?)
        } else {
            None
        };
        backup(src, &from)?;
        backup(&dst, &to)?;
        if let Some(key) = &play.replay {
            let path = self.lib.attempt(key)?;
            let target = Library::new(dst.clone()).attempt(key)?;
            if !fs::symlink_metadata(&path).is_ok_and(|m| m.is_file()) {
                return Err("Replay missing".into());
            }
            let mut tmp = tempfile::NamedTempFile::new_in(&dst).map_err(|e| e.to_string())?;
            std::io::copy(
                &mut fs::File::open(&path).map_err(|e| e.to_string())?,
                &mut tmp,
            )
            .map_err(|e| e.to_string())?;
            tmp.as_file().sync_all().map_err(|e| e.to_string())?;
            if target.exists() {
                fn hash(file: &Path) -> Result<blake3::Hash, String> {
                    let mut h = blake3::Hasher::new();
                    h.update_reader(fs::File::open(file).map_err(|e| e.to_string())?)
                        .map_err(|e| e.to_string())?;
                    Ok(h.finalize())
                }
                if hash(&target)? != hash(tmp.path())? {
                    return Err("Conflicting replay in destination".into());
                }
            } else {
                tmp.persist_noclobber(target).map_err(|e| e.to_string())?;
            }
        }
        let before = encode(&to)?;
        to.plays.push(from.plays.remove(index));
        let file = dst.join(profiles::HISTORY);
        if encode(&profiles::read(&dst)?)? != before
            || &profiles::read(src)? != self.ui.command_book()
        {
            return Err("Profile changed during transfer".into());
        }
        atomic(&file, &encode(&to)?)?;
        if let Err(e) = self.save_profile_book(from) {
            atomic(&file, &before).map_err(|_| format!("Both profiles contain the score. {e}"))?;
            return Err(e);
        }
        if let Some(data) = pins {
            atomic(&pin_path, &data)
                .map_err(|e| format!("Score moved. Could not update pins. {e}"))?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_transfer_preserves_replay_and_refuses_duplicate() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = App::new(tmp.path().join("local-001"), None).unwrap();
        let dst = preferences::create(tmp.path(), "Player B", None).unwrap();
        let id = dst.file_name().unwrap().to_str().unwrap();
        let key = "a".repeat(64);
        let path = app.lib.attempt(&key).unwrap();
        fs::write(&path, b"fixture").unwrap();
        let mut book = Book::default();
        book.plays.push(Play {
            map: "test".into(),
            score: 42,
            replay: Some(key.clone()),
            ..Default::default()
        });
        app.save_profile_book(book).unwrap();
        assert!(app.transfer_play(0, "../escape").is_err());
        app.transfer_play(0, id).unwrap();
        assert!(app.ui.command_book().plays.is_empty());
        assert!(path.exists());
        assert_eq!(
            fs::read(Library::new(dst.clone()).attempt(&key).unwrap()).unwrap(),
            b"fixture"
        );
        let copy = profiles::read(&dst).unwrap();
        assert_eq!(copy.plays[0].score, 42);
        app.save_profile_book(copy).unwrap();
        assert!(app.transfer_play(0, id).is_err());
        assert_eq!(app.ui.command_book().plays.len(), 1);
    }
}
