//! Resolve a filename only through the active profile's validated history.
//! Never round-trip native input timestamps through OSR for local playback.
use super::{save, App, Audio, Library, Opened, Path, PathBuf, Ruleset};
use crate::{mode_index::Source, mode_launch::Request, native_maps, preferences};
use ritsu_contracts::ReplayUse;

struct Attempt {
    path: PathBuf,
    mods: u32,
    rate: f64,
    encode: Box<dyn FnOnce() -> Result<Vec<u8>, String>>,
}

fn attempt(dir: &Path, mode: Ruleset, id: &str, filename: &str) -> Result<Attempt, String> {
    if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid difficulty ID".into());
    }
    preferences::check_directory(dir)?;
    macro_rules! resolve {
        ($scores:ident, $folder:literal) => {{
            preferences::check_directory(&dir.join($folder))?;
            let (score, path) = crate::$scores::list(dir, id)?
                .into_iter()
                .find(|(_, path)| path.file_name().and_then(|f| f.to_str()) == Some(filename))
                .ok_or("Replay no longer available on this profile")?;
            let source = path.clone();
            Ok(Attempt {
                path,
                mods: score.mods,
                rate: score.clock_rate(),
                encode: Box::new(move || {
                    let replay = crate::$scores::read(&source, &score.id)?;
                    if replay.mods != score.mods || replay.rate != score.clock_rate() {
                        return Err("Replay changed. Reopen the score.".into());
                    }
                    score.export(&replay.events)
                }),
            })
        }};
    }
    match mode {
        Ruleset::Taiko => resolve!(taiko_scores, "taiko-v1"),
        Ruleset::Catch => resolve!(catch_scores, "catch-v1"),
        Ruleset::Mania => resolve!(mania_scores, "mania-v1"),
        Ruleset::Osu => Err("Standard scores use the profile book".into()),
    }
}

fn lookup(
    lib: Library,
    mode: Ruleset,
    id: &str,
    link: Option<PathBuf>,
    folder: Option<PathBuf>,
) -> Result<Source, String> {
    let descriptor = match mode {
        Ruleset::Taiko => crate::taiko_maps::MODE,
        Ruleset::Catch => crate::catch_maps::MODE,
        Ruleset::Mania => crate::mania_maps::MODE,
        Ruleset::Osu => return Err("Standard scores use the profile book".into()),
    };
    let entries = native_maps::scan(descriptor, &lib.dir, link.as_deref(), folder.as_deref());
    if let Ok(rows) = entries.as_ref() {
        if let Some(entry) = rows.iter().find(|e| e.id() == id) {
            return Ok(Source::Native(entry.clone()));
        }
    }
    // Linked standard rows may have no content ID until first played.
    for i in 0..lib.files.len() {
        if lib
            .source(i)
            .ok()
            .and_then(|p| native_maps::bytes(&p))
            .is_some_and(|bytes| blake3::hash(&bytes).to_hex().as_str() == id)
        {
            return Ok(Source::Convert(i));
        }
    }
    entries?;
    Err("Replay difficulty not installed".into())
}

impl App {
    pub(crate) fn native_replay(
        &mut self,
        mode: Ruleset,
        id: &str,
        filename: &str,
        what: ReplayUse,
        _audio: &mut Audio,
    ) -> Result<(), String> {
        let dir = self.lib.dir.clone();
        let filename = filename.to_owned();
        let id = id.to_owned();
        if what == ReplayUse::Export {
            if self.files.export.is_some() {
                return Err("Replay export in progress".into());
            }
            if let Some(dest) = ritsu_client::replay_destination() {
                self.files.export = Some(std::thread::spawn(move || {
                    let score = attempt(&dir, mode, &id, &filename)?;
                    save(dest, &(score.encode)()?)
                }));
            }
            return Ok(());
        }
        if self.files.job.is_some() || self.link.busy() || self.launch.is_some() {
            return Err("Library busy. Try again after loading.".into());
        }
        let source = self.modes.replay_source(mode, &id).or_else(|| {
            self.lib
                .ids
                .iter()
                .position(|v| v == &id)
                .map(Source::Convert)
        });
        let fallback = source.is_none().then(|| {
            let mut lib = Library::new(dir.clone());
            lib.files = self.lib.files.clone();
            lib.linked = self.lib.linked.clone();
            lib.others = self.lib.others.clone();
            (lib, self.link.root.clone(), self.native_folder.clone())
        });
        self.files.dir = dir.clone();
        self.ui.say("Opening local replay…".into());
        self.files.job = Some(std::thread::spawn(move || {
            let score = attempt(&dir, mode, &id, &filename)?;
            let source = if let Some((lib, link, folder)) = fallback {
                lookup(lib, mode, &id, link, folder)?
            } else {
                source.ok_or("Replay difficulty unavailable")?
            };
            Ok(Opened::LocalReplay(
                mode,
                Request {
                    source,
                    mods: score.mods,
                    rate: score.rate,
                    advanced: false,
                    local: Some(score.path),
                    results: what == ReplayUse::Results,
                },
            ))
        }));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catch_scores, taiko_scores};
    use std::fs;

    #[test]
    fn native_attempt_keeps_selected_input_and_profile_isolation() {
        let temp = tempfile::tempdir().unwrap();
        let mut app = App::new(temp.path().join("local-001"), None).unwrap();
        let bytes = fs::read(app.lib.source(0).unwrap()).unwrap();
        let id = blake3::hash(&bytes).to_hex().to_string();
        let md5 = format!("{:x}", md5::compute(&bytes));
        let dir = app.lib.dir.clone();
        let mut audio = Audio::default();
        let ctx = egui::Context::default();
        let taiko = taiko_scores::Score::from_engine(
            &crate::taiko_engine::Engine::with_mods(&bytes, 64).unwrap(),
            id.clone(),
            md5.clone(),
            64,
        );
        let input = [
            taiko_scores::Strike(400.125, 1, true),
            taiko_scores::Strike(410.375, 1, false),
        ];
        let saved = taiko.save(&dir, &input).unwrap();
        taiko.save(&dir, &[]).unwrap();
        let before = fs::read(&saved).unwrap();
        let filename = saved.file_name().unwrap().to_str().unwrap();
        let mode = Ruleset::Taiko;
        assert!(attempt(temp.path(), mode, &id, filename).is_err());
        assert!(attempt(&dir, mode, &id, &format!("../{filename}")).is_err());
        assert!(attempt(&dir, Ruleset::Catch, &id, filename).is_err());
        let osr = (attempt(&dir, mode, &id, filename).unwrap().encode)().unwrap();
        for name in ["play.orr", "play.osr"] {
            let path = save(temp.path().join(name), &osr).unwrap();
            assert!(save(path.clone(), &osr).is_err());
            assert_eq!(taiko_scores::import(&path, &md5).unwrap().mods, 64);
        }
        app.native_replay(mode, &id, filename, ReplayUse::Watch, &mut audio)
            .unwrap();
        super::super::tests::wait(&mut app, &ctx, &mut audio);
        let mut hub = app.practice.take().unwrap();
        let data = hub.loading.take().unwrap().join().unwrap().unwrap();
        let replay = data.recording.unwrap();
        assert_eq!(replay.mods, 64);
        assert_eq!(replay.events, input);
        assert_eq!(fs::read(&saved).unwrap(), before);
        assert_eq!(taiko_scores::list(&dir, &id).unwrap().len(), 2);

        let catch = catch_scores::Score::from_engine(
            &ritsu_core::catch::Engine::with_mods(&bytes, 1).unwrap(),
            id.clone(),
            md5,
            1,
        );
        let input = [catch_scores::Strike(340.875, 3, false, 144.25)];
        let path = catch.save(&dir, &input).unwrap();
        let filename = path.file_name().unwrap().to_str().unwrap();
        app.native_replay(Ruleset::Catch, &id, filename, ReplayUse::Watch, &mut audio)
            .unwrap();
        super::super::tests::wait(&mut app, &ctx, &mut audio);
        let mut hub = app.catch.take().unwrap();
        let data = hub.loading.take().unwrap().join().unwrap().unwrap();
        assert_eq!(data.recording.unwrap().events, input);
        assert!(!dir.join(crate::profiles::HISTORY).exists());

        // The results come without playing the song, and nothing more is saved.
        let taiko = saved.file_name().unwrap().to_str().unwrap().to_owned();
        app.native_replay(mode, &id, &taiko, ReplayUse::Results, &mut audio)
            .unwrap();
        super::super::tests::wait(&mut app, &ctx, &mut audio);
        let mut hub = app.practice.take().unwrap();
        let ready = || std::time::Instant::now() + std::time::Duration::from_secs(20);
        let until = ready();
        while hub.results().is_none() {
            assert!(std::time::Instant::now() < until);
            let _ = ctx.run(Default::default(), |ctx| {
                hub.frame(ctx, &mut audio, &app.lib, &mut app.settings);
            });
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let shown = hub.results().unwrap().0;
        assert!(shown.replay && shown.id == id);
        app.native_replay(
            Ruleset::Catch,
            &id,
            filename,
            ReplayUse::Results,
            &mut audio,
        )
        .unwrap();
        super::super::tests::wait(&mut app, &ctx, &mut audio);
        let mut hub = app.catch.take().unwrap();
        let until = ready();
        while hub.results().is_none() {
            assert!(std::time::Instant::now() < until);
            let _ = ctx.run(Default::default(), |ctx| {
                hub.frame(ctx, &mut audio, &app.lib, &mut app.settings);
            });
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(hub.results().unwrap().0.replay);
        assert_eq!(taiko_scores::list(&dir, &id).unwrap().len(), 2);
        assert_eq!(catch_scores::list(&dir, &id).unwrap().len(), 1);
    }
}
