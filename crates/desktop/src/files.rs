use super::*;
use ritsu_contracts::profiles::Ruleset;
mod native;
use loading::Recording;
use std::{collections::VecDeque, io::Write, path::Path, sync::Arc, thread::JoinHandle};
#[derive(Default)]
pub(super) struct Transfers {
    paths: VecDeque<PathBuf>,
    job: Option<JoinHandle<Result<Opened, String>>>,
    dir: PathBuf,
    export: Option<JoinHandle<Result<PathBuf, String>>>,
}
enum Opened {
    LocalReplay(Ruleset, mode_launch::Request),
    Native,
    CatchMap(catch_maps::Entry),
    CatchReplay(PathBuf, String),
    ManiaMap(mania_maps::Entry),
    ManiaReplay(PathBuf, String),
    TaikoMap(taiko_maps::Entry),
    TaikoReplay(PathBuf, String),
    Map(Library),
    Replay(PathBuf, Recording),
}
fn ext(p: &Path) -> String {
    p.extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}
impl Transfers {
    pub(super) fn busy(&self) -> bool {
        self.job.is_some() || self.export.is_some() || !self.paths.is_empty()
    }

    pub(super) fn enqueue_batch(&mut self, profile: &Path, mut paths: Vec<PathBuf>) {
        if self.dir != profile {
            self.paths.clear();
            self.job = None;
            self.dir = profile.to_owned();
        }
        paths.sort_by_key(|path| matches!(ext(path).as_str(), "osr" | "orr"));
        self.paths.extend(paths);
    }
    pub(super) fn enqueue(&mut self, path: PathBuf) {
        self.paths.push_back(path);
    }
}
fn open_replay(path: &Path, lib: Library) -> Result<Opened, String> {
    let original = osr::read_raw(path)?;
    let compressed = ext(path) == "orr";
    let result = if compressed {
        osr::decode_orr(&original)
    } else {
        osr::decode(&original)
    };
    let replay = match result {
        Ok(replay) => replay,
        Err(e) if e == osr::OTHER_MODE => {
            let data = if compressed {
                osr::unpack(&original)?
            } else {
                original
            };
            if data.first() == Some(&2) {
                return Ok(Opened::CatchReplay(
                    path.to_owned(),
                    osr::decode_catch(&data)?.md5,
                ));
            }
            if data.first() == Some(&3) {
                return Ok(Opened::ManiaReplay(
                    path.to_owned(),
                    mania_scores::map_md5(&data)?,
                ));
            }
            if data.first() != Some(&1) {
                return Err("Unknown replay ruleset".into());
            }
            return Ok(Opened::TaikoReplay(
                path.to_owned(),
                osr::decode_taiko(&data)?.md5,
            ));
        }
        Err(e) => return Err(e),
    };
    for i in 0..lib.files.len() {
        let Ok(src) = lib.source(i) else { continue };
        if osr::map_md5(&src).as_deref() != Ok(replay.md5.as_str()) {
            continue;
        }
        let id = Chart::content_id(&src)?;
        let record = Record {
            map: id,
            version: 3,
            mods: None,
            config: Some(replay.config),
            best: 0,
            last: replay.stats.score,
            frames: replay.frames,
        };
        record.validate(&record.map, f64::MAX)?;
        return Ok(Opened::Replay(
            lib.files[i].clone(),
            Recording::External(Arc::new(record), Arc::new(original), compressed),
        ));
    }
    Err(format!(
        "Replay by {} · difficulty not installed (MD5 {})",
        replay.player, replay.md5
    ))
}
pub(super) fn single(dir: PathBuf, path: &Path) -> Result<Library, String> {
    let path = path.canonicalize().map_err(|e| e.to_string())?;
    let mut lib = Library::new(dir);
    let mut chart = Chart::load(&path)?;
    chart.info.catalogue.thumbnail = chart.background.clone();
    chart.info.best = lib.read(&chart).map_or(0, |r| r.best);
    lib.ids.push(chart.id);
    lib.maps.push(chart.info);
    lib.covers.push(chart.background);
    lib.files.push(path);
    Ok(lib)
}
fn save(path: PathBuf, raw: &[u8]) -> Result<PathBuf, String> {
    let data = match ext(&path).as_str() {
        "orr" => replay_codec::pack(raw).map_err(|e| format!("ORR export failed: {e:?}"))?,
        "osr" => raw.to_vec(),
        _ => return Err("Use .osr or .orr".into()),
    };
    write_new(path, &data)
}
pub(super) fn export_source(
    path: PathBuf,
    original: &[u8],
    compressed: bool,
) -> Result<PathBuf, String> {
    match (ext(&path).as_str(), compressed) {
        ("orr", true) | ("osr", false) => write_new(path, original),
        ("osr", true) => write_new(path, &osr::unpack(original)?),
        ("orr", false) => save(path, original),
        _ => Err("Use .osr or .orr".into()),
    }
}
fn write_new(path: PathBuf, data: &[u8]) -> Result<PathBuf, String> {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().ok_or("Missing destination")?)
        .map_err(|e| e.to_string())?;
    tmp.write_all(data)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    tmp.persist_noclobber(&path)
        .map_err(|e| format!("Choose a new file · {e}"))?;
    Ok(path)
}
impl App {
    pub(super) fn external_playback(&self) -> bool {
        matches!(self.loader.result, Some(Recording::External(..)))
    }
    pub(super) fn export_osr(&mut self, which: Option<usize>) -> Result<(), String> {
        if self.files.export.is_some() {
            return Err("Replay export in progress".into());
        }
        let Some(path) = ritsu_client::replay_destination() else {
            return Ok(());
        };
        if which.is_none() {
            if let Some(Recording::External(_, raw, compressed)) = &self.loader.result {
                let raw = raw.clone();
                let compressed = *compressed;
                self.files.export = Some(std::thread::spawn(move || {
                    export_source(path, &raw, compressed)
                }));
                return Ok(());
            }
        }
        let player = self.ui.player_name();
        if which.is_none() && self.playback.is_none() && self.game.health.failed {
            return self.export_failed(path, player);
        }
        let (src, record, stats, unix_seconds) = if let Some(index) = which {
            let book = profiles::read(&self.lib.dir)?;
            let p = book.plays.get(index).ok_or("Unknown score")?;
            let row = self
                .lib
                .ids
                .iter()
                .position(|id| id == &p.map)
                .or_else(|| {
                    self.lib.files.iter().enumerate().position(|(i, f)| {
                        self.lib.ids[i].is_empty()
                            && f.file_name().and_then(|s| s.to_str()) == Some(&p.source)
                    })
                })
                .ok_or("Difficulty not installed")?;
            let key = p.replay.as_deref().ok_or("Missing score replay")?;
            let record = self.lib.read_replay(&p.map, f64::MAX, Some(key))?;
            if record.config()? != p.replay_config()? || record.last != p.score {
                return Err("Replay does not match score".into());
            }
            (
                self.lib.source(row)?,
                record,
                Ok(p.stats.clone().ok_or("Missing score statistics")?),
                p.unix_seconds,
            )
        } else {
            let chart = self.chart.as_ref().ok_or("No active replay")?;
            let key = match self.loader.result.as_ref().ok_or("No recording")? {
                Recording::Attempt { key, .. } => Some(key.as_str()),
                _ => None,
            };
            let record = self.lib.read_replay(&chart.id, f64::MAX, key)?;
            let timestamp = profiles::read(&self.lib.dir)?
                .plays
                .iter()
                .rev()
                .find(|p| {
                    p.map == chart.id
                        && p.score == record.last
                        && key.is_none_or(|k| p.replay.as_deref() == Some(k))
                })
                .map_or(0, |p| p.unix_seconds);
            (
                self.lib.source(self.selected)?,
                record,
                Err(chart.clone()),
                timestamp,
            )
        };
        self.files.export = Some(std::thread::spawn(move || {
            if Chart::content_id(&src)? != record.map {
                return Err("Beatmap has changed".into());
            }
            let stats = match stats {
                Ok(saved) => saved,
                Err(chart) => {
                    let chart = chart.as_ref();
                    let mut game = Game::prepared(chart);
                    game.allow_failure_playback = true;
                    for frame in &record.frames {
                        game.step(chart, *frame);
                    }
                    game.step(
                        chart,
                        Frame {
                            ms: chart.info.duration_ms + 650.,
                            ..game.input
                        },
                    );
                    game.stats
                }
            };
            let md5 = osr::map_md5(&src)?;
            let raw = osr::encode(&osr::Replay {
                md5,
                player,
                unix_seconds,
                config: record.config()?,
                stats,
                frames: record.frames,
            })?;
            save(path, &raw)
        }));
        Ok(())
    }
    /// A failed play is not a score: its inputs are still in memory.
    fn export_failed(&mut self, path: PathBuf, player: String) -> Result<(), String> {
        let chart = self.chart.clone().ok_or("No active play")?;
        let source = self.lib.source(self.selected)?;
        let (frames, stats) = (self.track.frames.clone(), self.game.stats.clone());
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let unix_seconds = now.map_or(0, |d| d.as_secs());
        self.files.export = Some(std::thread::spawn(move || {
            if Chart::content_id(&source)? != chart.id {
                return Err("Beatmap has changed".into());
            }
            let raw = osr::encode(&osr::Replay {
                md5: osr::map_md5(&source)?,
                player,
                unix_seconds,
                config: chart.config.clone(),
                stats,
                frames: frames.to_vec(),
            })?;
            save(path, &raw)
        }));
        Ok(())
    }
    fn accept_file(&mut self, opened: Opened, audio: &mut Audio) -> Result<(), String> {
        if self.modes.active() && !matches!(opened, Opened::LocalReplay(..)) {
            self.switch_mode(ritsu_contracts::profiles::Ruleset::Osu)?;
        }
        let (row, replay) = match opened {
            Opened::LocalReplay(mode, request) => return self.launch_request(mode, request, audio),
            Opened::CatchMap(entry) => {
                self.catch = native_hub::Hub::new(self);
                if let Some(hub) = self.catch.as_mut() {
                    hub.open_native(entry, &self.lib);
                }
                return Ok(());
            }
            Opened::ManiaMap(entry) => {
                self.start_mania();
                if let Some(hub) = self.mania.as_mut() {
                    hub.open_native(entry, &self.lib);
                }
                return Ok(());
            }
            Opened::CatchReplay(path, md5) => {
                self.catch = native_hub::Hub::new(self);
                if let Some(hub) = self.catch.as_mut() {
                    hub.find_replay(path, md5, &self.lib);
                }
                return Ok(());
            }
            Opened::ManiaReplay(path, md5) => {
                self.start_mania();
                if let Some(hub) = self.mania.as_mut() {
                    hub.find_replay(path, md5, &self.lib);
                }
                return Ok(());
            }
            Opened::TaikoMap(entry) => {
                self.start_taiko(audio)?;
                if let Some(hub) = self.practice.as_mut() {
                    hub.open_native(entry, &self.lib);
                }
                return Ok(());
            }
            Opened::TaikoReplay(path, md5) => {
                self.start_taiko(audio)?;
                if let Some(hub) = self.practice.as_mut() {
                    hub.find_replay(path, md5, &self.lib);
                }
                return Ok(());
            }
            Opened::Native => {
                self.ui.notify(
                    "Imported into this profile · open Taiko, Catch or Mania to play".into(),
                );
                return Ok(());
            }
            Opened::Map(extra) => {
                let id = extra.ids.first().ok_or("No playable maps")?.clone();
                if (!extra.files.is_empty()
                    && (extra.files.len() > 1 || !self.lib.ids.contains(&id)))
                    && catalogue::append(&mut self.lib, extra)
                {
                    self.link.revision += 1;
                    self.loader.invalidate();
                }
                (
                    self.lib
                        .ids
                        .iter()
                        .position(|x| *x == id)
                        .ok_or("Refresh the library")?,
                    None,
                )
            }
            Opened::Replay(path, record) => (
                self.lib
                    .files
                    .iter()
                    .position(|p| *p == path)
                    .ok_or("Library changed, reopen replay")?,
                Some(record),
            ),
        };
        self.lib.select_linked(row)?;
        self.command(Action::Select(row), audio)?;
        self.ui.reveal_map();
        if let Some(record) = replay {
            self.watch(audio, record)?;
        } else {
            self.ui.note("Beatmap opened".into());
        }
        Ok(())
    }
    pub(super) fn poll_files(&mut self, ctx: &Context, audio: &mut Audio) {
        if self.files.export.as_ref().is_some_and(|j| j.is_finished()) {
            let result = self
                .files
                .export
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Export interrupted".into()));
            match result {
                Ok(path) => self.ui.notify(format!("Replay saved · {}", path.display())),
                Err(e) => self.ui.warn(e),
            }
        }
        if self.files.dir != self.lib.dir {
            self.files.paths.clear();
            self.files.job = None;
            self.files.dir = self.lib.dir.clone();
        }
        let drops = ctx.input_mut(|i| std::mem::take(&mut i.raw.dropped_files));
        if !drops.is_empty() {
            self.files.enqueue_batch(
                &self.lib.dir,
                drops.into_iter().filter_map(|file| file.path).collect(),
            );
        }
        if self.files.paths.is_empty() && self.files.job.is_none() {
            return;
        }
        if self.screen != Screen::Select
            || self.launch.is_some()
            || self.workshop.is_some()
            || self.loader.pending()
            || self.link.busy()
            || self.ui.settings_open()
            || self.catalogue_busy()
        {
            return;
        }
        if let Some(j) = self.files.job.as_ref() {
            if !j.is_finished() {
                ctx.request_repaint_after(std::time::Duration::from_millis(32));
                return;
            }
            let result = self
                .files
                .job
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("File import interrupted".into()))
                .and_then(|v| self.accept_file(v, audio));
            if let Err(e) = result {
                self.ui.warn(e);
            }
            return;
        }
        let Some(path) = self.files.paths.pop_front() else {
            return;
        };
        let dir = self.lib.dir.clone();
        let suffix = if path.is_dir() && path.join("skin.ini").is_file() {
            "osk".to_string()
        } else {
            ext(&path)
        };
        match suffix.as_str() {
            "osk" => {
                if let Err(e) = self.command(Action::Skin(Some(path)), audio) {
                    self.ui.warn(e)
                }
            }
            "osu" => {
                self.files.job = Some(std::thread::spawn(move || {
                    if let Some(entry) = mania_maps::single(&path) {
                        return Ok(Opened::ManiaMap(entry));
                    }
                    if let Some(entry) = taiko_maps::single(&path) {
                        return Ok(Opened::TaikoMap(entry));
                    }
                    if let Some(entry) = catch_maps::single(&path) {
                        return Ok(Opened::CatchMap(entry));
                    }
                    single(dir, &path).map(Opened::Map)
                }))
            }
            "osz" => {
                let ids = self.lib.ids.iter().cloned().collect();
                self.files.job = Some(std::thread::spawn(move || {
                    catalogue::drop_archive(&dir, &path, &ids)
                        .map(|lib| lib.map_or(Opened::Native, Opened::Map))
                }));
            }
            "osr" | "orr" => {
                let mut lib = Library::new(dir);
                lib.files = self.lib.files.clone();
                lib.linked = self.lib.linked.clone();
                lib.others = self.lib.others.clone();
                self.ui.say("Looking up replay difficulty…".into());
                self.files.job = Some(std::thread::spawn(move || open_replay(&path, lib)));
            }
            _ => self
                .ui
                .warn("Drop .osk, .osu, .osz, .osr or .orr files".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn drop_frame(app: &mut App, ctx: &Context, audio: &mut Audio, paths: &[PathBuf]) {
        let input = egui::RawInput {
            dropped_files: paths
                .iter()
                .map(|p| egui::DroppedFile {
                    path: Some(p.clone()),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.poll_files(ctx, audio));
    }
    pub(super) fn wait(app: &mut App, ctx: &Context, audio: &mut Audio) {
        for _ in 0..1000 {
            drop_frame(app, ctx, audio, &[]);
            if app.files.job.is_none() && app.files.paths.is_empty() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("queued drop timed out")
    }
    #[test]
    fn drop_replays_match_difficulty_and_preserve_local_data() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().join("local-001"), None).unwrap();
        app.synthetic = true;
        let mut audio = Audio::default();
        let ctx = Context::default();
        let chart = app.lib.load_chart(0).unwrap();
        let source = app.lib.source(0).unwrap();
        let md5 = osr::map_md5(&source).unwrap();
        let replay = osr::Replay {
            md5,
            player: "Local".into(),
            unix_seconds: 1700000000,
            config: chart.config.clone(),
            stats: Stats::default(),
            frames: trace::generate(&chart, "clean"),
        };
        let raw = osr::encode(&replay).unwrap();
        let before = app.lib.path(&chart.id);
        for extension in ["osr", "ORR"] {
            let path = dir.path().join(format!("test.{extension}"));
            save(path.clone(), &raw).unwrap();
            assert!(save(path.clone(), &raw).is_err());
            app.ui.home();
            drop_frame(&mut app, &ctx, &mut audio, &[path]);
            wait(&mut app, &ctx, &mut audio);
            assert!(app.external_playback());
            assert!(app.playback.is_some());
            assert!(!app.review.starts.is_empty());
            assert_eq!(app.chart.as_ref().unwrap().id, chart.id);
            app.command(Action::Back, &mut audio).unwrap();
            assert!(!before.exists());
        }
    }
    #[test]
    fn single_map_drop_opens_without_copy_or_duplicate() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().join("local-001"), None).unwrap();
        let mut audio = Audio::default();
        let ctx = Context::default();
        let path = dir.path().join("single.osu");
        std::fs::write(
            &path,
            include_str!("../../../fixtures/pulse.osu").replace("Title:", "Title:Dropped "),
        )
        .unwrap();
        std::fs::write(dir.path().join("pulse.wav"), b"audio").unwrap();
        let count = app.lib.files.len();
        for _ in 0..2 {
            app.ui.home();
            app.selected = 0;
            drop_frame(&mut app, &ctx, &mut audio, std::slice::from_ref(&path));
            wait(&mut app, &ctx, &mut audio);
            assert_eq!(app.lib.files.len(), count + 1);
            assert_eq!(app.selected, count);
            assert_eq!(app.lib.source(count).unwrap(), path.canonicalize().unwrap());
        }
    }
    #[test]
    fn unchanged_orr_export_preserves_original_blob() {
        let dir = tempfile::tempdir().unwrap();
        let blob = b"\0unmodified original osr";
        let file = export_source(dir.path().join("native.orr"), blob, true).unwrap();
        assert_eq!(std::fs::read(file).unwrap(), blob);
        let file = export_source(dir.path().join("normal.osr"), blob, true).unwrap();
        assert_eq!(std::fs::read(file).unwrap(), &blob[1..]);
    }
    #[test]
    fn drop_archive_selects_it_and_second_drop_does_not_duplicate() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().join("local-001"), None).unwrap();
        let path = dir.path().join("demo.OSZ");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        zip.start_file("extra.osu", zip::write::SimpleFileOptions::default())
            .unwrap();
        let map = include_str!("../../../fixtures/pulse.osu").replace("Title:", "Title:Dropped ");
        zip.write_all(map.as_bytes()).unwrap();
        zip.start_file("pulse.wav", zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"sample").unwrap();
        zip.finish().unwrap();
        let before = app.lib.ids.len();
        let ctx = Context::default();
        let mut audio = Audio::default();
        for _ in 0..2 {
            app.selected = 0;
            app.ui.home();
            drop_frame(&mut app, &ctx, &mut audio, std::slice::from_ref(&path));
            wait(&mut app, &ctx, &mut audio);
            assert_eq!(app.lib.ids.len(), before + 1);
            assert_eq!(app.selected, before);
            assert!(app.ui.in_selection());
        }
    }
    #[test]
    #[ignore = "uses the local WhiteCat test archive"]
    fn drop_skin_activates_and_persists() {
        let path = PathBuf::from(std::env::var_os("RITSU_TEST_STABLE").unwrap());
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().join("local-001"), None).unwrap();
        let mut audio = Audio::default();
        let ctx = Context::default();
        drop_frame(&mut app, &ctx, &mut audio, std::slice::from_ref(&path));
        assert_eq!(app.skin_source.as_ref(), Some(&path));
        assert_eq!(
            App::new(app.lib.dir.clone(), None).unwrap().skin_source,
            Some(path)
        );
    }
}

#[test]
fn import_batch_orders_replays_last_and_respects_profile_changes() {
    let mut t = Transfers::default();
    t.enqueue_batch(
        Path::new("one"),
        ["score.ORR", "x.osk", "y.osz", "z.osr"]
            .map(PathBuf::from)
            .to_vec(),
    );
    assert_eq!(
        t.paths,
        ["x.osk", "y.osz", "score.ORR", "z.osr"].map(PathBuf::from)
    );
    t.enqueue_batch(Path::new("two"), vec!["new.osu".into()]);
    assert_eq!(t.paths, [PathBuf::from("new.osu")]);
}
