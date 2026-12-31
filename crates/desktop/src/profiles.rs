//! Only completed local plays enter the profile. Imports are replay files only.
pub(crate) mod native;
use super::*;
use ritsu_contracts::profiles::{Book, Edit, Play, PlayConfig};
use std::{
    fs,
    io::Read,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};
pub(super) const HISTORY: &str = "profile-scores-v1.json";
pub(super) fn read(dir: &Path) -> Result<Book, String> {
    match fs::File::open(dir.join(HISTORY)) {
        Ok(f) => serde_json::from_reader(std::io::BufReader::new(f)).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Book::default()),
        Err(e) => Err(e.to_string()),
    }
}
pub(super) fn estimate(
    lib: &Library,
    index: usize,
    hash: &str,
    config: &PlayConfig,
    s: &ritsu_contracts::Stats,
) -> Option<f64> {
    let mut bytes = Vec::new();
    fs::File::open(lib.source(index).ok()?)
        .ok()?
        .take(8_000_001)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > 8_000_000 || blake3::hash(&bytes).to_hex().as_str() != hash {
        return None;
    }
    if !config.supports_pp() {
        return None;
    }
    let mut map = rosu_pp::Beatmap::from_bytes(&bytes).ok()?;
    let judged = [s.n300, s.n100, s.n50, s.misses]
        .into_iter()
        .map(u64::from)
        .sum::<u64>();
    if judged == 0 || judged != map.hit_objects.len() as u64 {
        return None;
    }
    crate::difficulty::apply_stats(&mut map, config);
    let pp = rosu_pp::osu::OsuPerformance::new(&map)
        .mods(config.mods)
        .clock_rate(config.rate())
        .lazer(true)
        .combo(s.max_combo)
        .n300(s.n300)
        .n100(s.n100)
        .n50(s.n50)
        .misses(s.misses)
        .large_tick_hits(s.tick_hits)
        .slider_end_hits(s.tail_hits)
        .checked_calculate()
        .ok()?
        .pp;
    pp.is_finite().then_some(pp)
}
impl App {
    pub(super) fn profile_picture(&mut self, path: &Path, save: bool) -> Result<(), String> {
        let mut bytes = Vec::new();
        fs::File::open(path)
            .map_err(|e| e.to_string())?
            .take(10 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        if bytes.len() > 10 * 1024 * 1024 {
            return Err("Choose a picture of 10 MB or less".into());
        }
        let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
            .with_guessed_format()
            .map_err(|e| e.to_string())?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        reader.limits(limits);
        let image = reader
            .decode()
            .map_err(|_| "Choose a valid PNG or JPEG up to 4096 × 4096")?
            .resize_to_fill(128, 128, image::imageops::FilterType::Lanczos3)
            .into_rgba8();
        if save {
            let mut png = std::io::Cursor::new(Vec::new());
            image
                .write_to(&mut png, image::ImageFormat::Png)
                .map_err(|e| e.to_string())?;
            atomic(&self.lib.dir.join("profile-picture.png"), png.get_ref())?;
        }
        self.ui
            .set_profile_picture(egui::ColorImage::from_rgba_unmultiplied([128, 128], &image));
        Ok(())
    }
    pub(super) fn load_profile_book(&mut self) -> Result<(), String> {
        let mut book = read(&self.lib.dir)?;
        for p in &mut book.plays {
            if p.replay
                .as_ref()
                .is_some_and(|k| !self.lib.attempt(k).is_ok_and(|f| f.is_file()))
            {
                p.replay = None;
            }
        }
        self.ui.set_profile_book(book);
        Ok(())
    }
    pub(super) fn save_profile_book(&mut self, book: Book) -> Result<(), String> {
        let data = serde_json::to_vec(&book).map_err(|e| e.to_string())?;
        atomic(&self.lib.dir.join(HISTORY), &data)?;
        self.ui.set_profile_book(book);
        Ok(())
    }
    pub(super) fn edit_profile_book(&mut self, edit: Edit) -> Result<(), String> {
        let mut book = read(&self.lib.dir)?;
        book.edit(edit)?;
        self.save_profile_book(book)
    }
    pub(super) fn finish_play(&mut self) -> Result<(), String> {
        if self.playback.is_some() {
            // Its own replay adds nothing to what is known.
            if !self.track.again() {
                self.tell_run();
                self.review_run(self.frames.clone());
            }
            return Ok(());
        }
        if self.game.health.failed {
            return Ok(());
        }
        let score = self.game.stats.score;
        let config = self
            .chart
            .as_ref()
            .map_or(&self.config, |chart| &chart.config)
            .clone();
        if config.practice_only() {
            let frames = std::mem::take(&mut self.frames);
            self.tell_run();
            self.review_run(frames);
            self.loader.result = None;
            return Ok(());
        }
        self.tell_run();
        self.review_run(self.frames.clone());
        let archived = !self.synthetic && score > 0;
        let key = self.lib.save_play(
            self.selected,
            score,
            std::mem::take(&mut self.frames),
            config.clone(),
            archived,
        )?;
        self.filter_revision = self.filter_revision.wrapping_add(1);
        self.loader.result = Some(match key.as_ref() {
            Some(key) => loading::Recording::Attempt {
                key: key.clone(),
                config: config.clone(),
                score,
            },
            None => loading::Recording::Latest,
        });
        let recorded = self.record_profile_play(config, key);
        let pp = self.ui.result_pp();
        self.note_past(1., pp);
        recorded.map_err(|e| format!("Replay saved. Profile statistics unavailable. {e}"))
    }

    pub(super) fn score_map(&self, p: &Play) -> Result<usize, String> {
        self.map_row(&p.map, &p.source)
            .ok_or_else(|| "Open the library containing this difficulty".into())
    }
    /// By content, or by file name for a difficulty that is not indexed yet.
    pub(super) fn map_row(&self, id: &str, source: &str) -> Option<usize> {
        self.lib
            .ids
            .iter()
            .position(|known| known == id && !known.is_empty())
            .or_else(|| {
                self.lib.files.iter().enumerate().position(|(i, f)| {
                    self.lib.ids[i].is_empty()
                        && f.file_name().and_then(|s| s.to_str()) == Some(source)
                })
            })
    }
    pub(super) fn replay_score(&mut self, index: usize, audio: &mut Audio) -> Result<(), String> {
        let recording = self.pick_score(index)?;
        self.watch(audio, recording)
    }
    /// Its results, as when the play ended.
    pub(super) fn show_score(&mut self, index: usize, audio: &mut Audio) -> Result<(), String> {
        let recording = self.pick_score(index)?;
        self.show_results(audio, recording)
    }
    /// The same, or its numbers when it has no replay.
    pub(super) fn open_score(&mut self, index: usize, audio: &mut Audio) -> Result<(), String> {
        let plays = &self.ui.command_book().plays;
        if plays.get(index).is_some_and(|p| p.replay.is_some()) {
            return self.show_score(index, audio);
        }
        self.ui.score_details(index);
        Ok(())
    }
    /// Selects the beatmap of a play and gives its replay.
    fn pick_score(&mut self, index: usize) -> Result<loading::Recording, String> {
        if self.screen != Screen::Select || self.loader.pending() || self.link.busy() {
            return Err("Return to song selection to watch this play".into());
        }
        let book = read(&self.lib.dir)?;
        let p = book.plays.get(index).ok_or("Unknown play")?;
        let config = p.replay_config()?;
        let key = p.replay.as_ref().ok_or("No replay for this play")?;
        if !self.lib.attempt(key)?.is_file() {
            return Err("Replay file missing".into());
        }
        let row = self.score_map(p)?;
        self.lib.select_linked(row)?;
        if self.lib.ids[row] != p.map {
            return Err("Map changed. Reopen its folder.".into());
        }
        self.selected = row;
        Ok(loading::Recording::Attempt {
            key: key.clone(),
            config,
            score: p.score,
        })
    }

    fn record_profile_play(
        &mut self,
        config: PlayConfig,
        replay: Option<String>,
    ) -> Result<(), String> {
        config.validate()?;
        let mods = config.mods;
        let s = &self.game.stats;
        if self.synthetic || self.playback.is_some() || s.score == 0 || self.game.health.failed {
            return Ok(());
        }
        let map = &self.lib.maps[self.selected];
        let id = &self.lib.ids[self.selected];
        if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("Missing difficulty ID".into());
        }
        let mut book = read(&self.lib.dir)?;
        let pp = estimate(&self.lib, self.selected, id, &config, s);
        book.plays.push(Play {
            map: id.clone(),
            set: map.catalogue.set_id.clone(),
            title: format!("{} - {} [{}]", map.artist, map.title, map.version),
            score: s.score,
            mods,
            config: Some(config.clone()),
            native_rate: None,
            score_multiplier: Some(
                config.multiplier() * self.chart.as_ref().map_or(1., |ch| ch.da_multiplier),
            ),
            replay,
            stats: Some(s.clone()),
            timing: ritsu_contracts::profiles::Timing::from_hits(
                &self.game.result_timing,
                config.rate(),
            ),
            // Relax hits by itself: it says nothing of the player.
            offset_ms: None,
            universal_offset_ms: (!config.active("RX")).then_some(self.settings.offset_ms),
            source: if self.lib.linked_for(self.selected).is_some() {
                self.lib.files[self.selected]
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default()
                    .into()
            } else {
                String::new()
            },
            accuracy: s.accuracy().into(),
            combo: s.max_combo,
            misses: s.misses,
            pp,
            map_status: map.catalogue.status,
            pp_version: pp.map(|_| ritsu_contracts::profiles::PP_VERSION),
            excluded: false,
            unix_seconds: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        });
        self.advise_offset(&book.plays);
        self.save_profile_book(book)
    }
    /// Said once, then again after as many plays if nothing changed.
    fn advise_offset(&mut self, plays: &[Play]) {
        use ritsu_contracts::profiles::advice::Advice;
        self.unadvised += 1;
        if self.unadvised < 0 {
            return;
        }
        if let Some(advice) = Advice::new(plays, self.settings.offset_ms) {
            self.unadvised = -(Advice::PLAYS as i32);
            self.ui.advise_offset(advice);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn assisted_plays_keep_previous_record_and_history() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("local-001");
        let mut app = App::new(dir.clone(), None).unwrap();
        app.lib.save(0, 7, vec![Frame::default()]).unwrap();
        let path = app.lib.path(&app.lib.ids[0]);
        let before = fs::read(&path).unwrap();
        for code in ["AT", "AP", "RX", "CN"] {
            let mut config = PlayConfig::standard(0);
            config.toggle(code);
            app.chart = Some(app.lib.load_chart_with_config(0, &config).unwrap().into());
            app.game.stats.score = 10000;
            app.frames.push(Frame::default());
            app.finish_play().unwrap();
            assert!(app.loader.result.is_none());
            assert!(app.frames.is_empty());
            assert_eq!(fs::read(&path).unwrap(), before);
            assert!(read(&dir).unwrap().plays.is_empty());
        }
    }
    #[test]
    fn ten_early_plays_suggest_an_offset_once() {
        let temp = tempfile::tempdir().unwrap();
        let mut app = App::new(temp.path().join("local-001"), None).unwrap();
        app.game.stats.score = 123;
        app.game.result_timing = vec![(0., -7.), (1., -5.)];
        let unread = app.ui.unread();
        for _ in 0..9 {
            app.record_profile_play(PlayConfig::standard(0), None)
                .unwrap();
        }
        assert_eq!(app.ui.unread(), unread);
        // Relax hits by itself.
        let mut relax = PlayConfig::standard(0);
        relax.toggle("RX");
        app.record_profile_play(relax, None).unwrap();
        assert_eq!(app.ui.unread(), unread);
        app.record_profile_play(PlayConfig::standard(0), None)
            .unwrap();
        assert_eq!(app.ui.unread(), unread + 1);
        app.record_profile_play(PlayConfig::standard(0), None)
            .unwrap();
        assert!(app.unadvised < 0);
        let plays = read(&app.lib.dir).unwrap().plays;
        assert_eq!(plays[0].universal_offset_ms, Some(0));
        assert_eq!(plays[9].universal_offset_ms, None);
    }
    #[test]
    fn seeded_attempt_restores_settings_without_changing_live_selection() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("local-001");
        let mut app = App::new(dir.clone(), None).unwrap();
        let mut cfg = PlayConfig::standard(0);
        cfg.toggle("RDV2");
        cfg.seed = Some(4829);
        cfg.toggle("DT");
        cfg.set_value("DT", "speed_change", 1.25);
        let chart = app.lib.load_chart_with_config(0, &cfg).unwrap();
        let case = "clean";
        app.game = Game::prepared(&chart);
        app.frames = trace::generate(&chart, case);
        for &f in &app.frames {
            app.game.step(&chart, f);
        }
        app.game.step(
            &chart,
            Frame {
                ms: chart.info.duration_ms + 650.,
                ..app.game.input
            },
        );
        assert!(!app.game.health.failed);
        app.chart = Some(chart.into());
        app.finish_play().unwrap();

        let book = read(&dir).unwrap();
        let p = &book.plays[0];
        assert_eq!(p.config.as_ref(), Some(&cfg));
        assert!(p.pp.is_none());
        let mut app = App::new(dir, None).unwrap();
        app.synthetic = true;
        let live = app.config.clone();
        app.replay_score(0, &mut Audio::default()).unwrap();
        assert_eq!(app.chart.as_ref().unwrap().config, cfg);
        assert_eq!(app.playback, Some((0, p.score)));
        assert_eq!(app.config, live);
    }
    #[test]
    fn archived_attempts_replay_their_own_chart_after_restart() {
        use ritsu_contracts::mods::{DT, HD, HR, HT};
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("local-001");
        let mut app = App::new(dir.clone(), None).unwrap();
        let mut audio = Audio::default();
        for (mods, case) in [(HR | HD | DT, "clean"), (0, "miss")] {
            let chart = app.lib.load_chart_with_mods(0, mods).unwrap();
            app.game = Game::prepared(&chart);
            app.frames = trace::generate(&chart, case);
            for &f in &app.frames {
                app.game.step(&chart, f);
            }
            app.game.step(
                &chart,
                Frame {
                    ms: chart.info.duration_ms + 650.,
                    ..app.game.input
                },
            );
            assert!(!app.game.health.failed);
            app.chart = Some(chart.into());
            app.finish_play().unwrap();
        }
        let book = read(&dir).unwrap();
        let [first, second] = &book.plays[..] else {
            panic!("expected both plays")
        };
        assert_eq!(first.mods, HR | HD | DT);
        assert_eq!(first.config, Some(PlayConfig::standard(first.mods)));
        let record = app
            .lib
            .read_replay(&first.map, f64::MAX, first.replay.as_deref())
            .unwrap();
        assert_eq!(record.version, 3);
        assert_eq!(record.config, first.config);
        assert!(first.score > second.score);
        assert_ne!(first.replay, second.replay);
        assert!(first.pp.is_some());
        assert_ne!(
            first.pp,
            estimate(
                &app.lib,
                0,
                &first.map,
                &PlayConfig::standard(0),
                first.stats.as_ref().unwrap()
            )
        );

        app.synthetic = true;
        app.screen = Screen::Results;
        app.command(Action::Replay, &mut audio).unwrap();
        assert_eq!(app.playback, Some((0, second.score)));

        let mut app = App::new(dir.clone(), None).unwrap();
        app.synthetic = true;
        app.config.mods = HT;
        assert_eq!(app.lib.maps[0].best, first.score);
        app.replay_score(0, &mut audio).unwrap();
        assert_eq!(app.chart.as_ref().unwrap().mods, first.mods);
        app.advance_replay(app.chart.as_ref().unwrap().info.duration_ms + 650.);
        assert_eq!(Some(&app.game.stats), first.stats.as_ref());
        let history = fs::read(dir.join(HISTORY)).unwrap();
        let latest = fs::read(app.lib.path(&first.map)).unwrap();
        app.synthetic = false;
        app.advance(&Context::default(), &mut audio);
        assert!(app.screen == Screen::Results);
        assert_eq!(fs::read(dir.join(HISTORY)).unwrap(), history);
        assert_eq!(fs::read(app.lib.path(&first.map)).unwrap(), latest);
        app.synthetic = true;
        app.command(Action::Replay, &mut audio).unwrap();
        assert_eq!(app.playback, Some((0, first.score)));
        app.command(Action::Back, &mut audio).unwrap();
        assert_eq!(app.config.mods, HT);
        // The results of a play come without watching it, and save nothing.
        app.command(Action::ShowScore(0), &mut audio).unwrap();
        assert!(app.screen == Screen::Results);
        assert_eq!(Some(&app.game.stats), first.stats.as_ref());
        assert_eq!(app.config.mods, HT);
        assert!(app.error.is_none());
        assert!(matches!(
            app.recording(),
            Some(loading::Recording::Attempt { score, .. }) if *score == first.score
        ));
        assert_eq!(fs::read(dir.join(HISTORY)).unwrap(), history);
        assert_eq!(fs::read(app.lib.path(&first.map)).unwrap(), latest);
        app.command(Action::Replay, &mut audio).unwrap();
        assert!(app.screen == Screen::Playing);
        assert_eq!(app.playback, Some((0, first.score)));
        app.command(Action::Back, &mut audio).unwrap();
        assert!(app.screen == Screen::Select);
        app.replay_score(1, &mut audio).unwrap();
        assert_eq!(app.chart.as_ref().unwrap().mods, 0);
        assert_eq!(app.playback, Some((0, second.score)));
        assert_eq!(read(&dir).unwrap().plays.len(), 2);
    }

    #[test]
    fn legacy_record_defaults_to_nm_and_archives_are_verified() {
        let temp = tempfile::tempdir().unwrap();
        let mut app = App::new(temp.path().join("local-001"), None).unwrap();
        let id = app.lib.ids[0].clone();
        let path = app.lib.path(&id);
        let mut data = serde_json::json!({"version":2, "map":id, "best":5, "last":3, "frames":[Frame::default()]});
        fs::write(&path, data.to_string()).unwrap();
        assert_eq!(
            app.lib.read_id(&id, 1000.).unwrap().config().unwrap().mods,
            0
        );
        data["mods"] = serde_json::json!(18);
        fs::write(&path, data.to_string()).unwrap();
        assert!(app.lib.read_id(&id, 1000.).is_err());
        assert!(app.lib.attempt("../outside").is_err());
        let key = app
            .lib
            .save_play(0, 7, vec![Frame::default()], PlayConfig::standard(16), true)
            .unwrap()
            .unwrap();
        fs::write(app.lib.attempt(&key).unwrap(), b"changed").unwrap();
        assert!(app.lib.read_replay(&id, 1000., Some(&key)).is_err());
        assert_eq!(
            app.lib.read_id(&id, 1000.).unwrap().config().unwrap().mods,
            16
        );
    }

    #[test]
    fn v3_rejects_unsupported_configuration_without_falling_back_to_v2() {
        use serde_json::json;
        let temp = tempfile::tempdir().unwrap();
        let mut app = App::new(temp.path().join("local-001"), None).unwrap();
        let id = app.lib.ids[0].clone();
        let old = app.lib.path(&id);
        let mut data = json!({"version":2, "map":id, "best":5, "last":3, "mods":null, "frames":[Frame::default()]});
        fs::write(&old, data.to_string()).unwrap();
        assert!(app.lib.read_id(&id, 1000.).is_err());
        data["mods"] = json!(8);
        fs::write(&old, data.to_string()).unwrap();
        assert_eq!(
            app.lib.read_id(&id, 1000.).unwrap().config().unwrap(),
            PlayConfig::standard(8)
        );
        app.lib.save(0, 7, vec![Frame::default()]).unwrap();
        let latest = app.lib.path(&id);
        assert_ne!(latest, old);
        let record: serde_json::Value =
            serde_json::from_slice(&fs::read(&latest).unwrap()).unwrap();
        for (field, value) in [
            ("version", json!(99)),
            ("transformation_version", json!(3)),
            ("mods", json!(18)),
            ("source_ruleset", json!("taiko")),
            ("played_ruleset", json!("mania")),
            ("parameters", json!({"DT":{"rate":"1.75"}})),
            ("seed", json!(42)),
            ("future_setting", json!(true)),
        ] {
            let mut invalid = record.clone();
            invalid["config"][field] = value;
            fs::write(&latest, invalid.to_string()).unwrap();
            assert!(app.lib.read_id(&id, 1000.).is_err(), "{field}");
        }
        let mut invalid = record;
        invalid.as_object_mut().unwrap().remove("config");
        fs::write(&latest, invalid.to_string()).unwrap();
        assert!(app.lib.read_id(&id, 1000.).is_err());
        assert_eq!(fs::read_to_string(&old).unwrap(), data.to_string());
    }

    #[test]
    fn profile_picture_is_local_bounded_and_survives_bad_input() {
        let temp = tempfile::tempdir().unwrap();
        let mut app = App::new(temp.path().join("local-001"), None).unwrap();
        let path = temp.path().join("source.png");
        image::RgbImage::new(10, 20).save(&path).unwrap();
        app.profile_picture(&path, true).unwrap();
        let saved = app.lib.dir.join("profile-picture.png");
        assert_eq!(image::image_dimensions(&saved).unwrap(), (128, 128));
        assert_eq!(image::image_dimensions(&path).unwrap(), (10, 20));
        fs::write(&path, "invalid").unwrap();
        assert!(app.profile_picture(&path, true).is_err());
        assert_eq!(image::image_dimensions(saved).unwrap(), (128, 128));
    }
    #[test]
    fn history_ignores_playback_and_synthetic_runs_and_preserves_invalid_files() {
        let temp = tempfile::tempdir().unwrap();
        let mut app = App::new(temp.path().join("local-001"), None).unwrap();
        app.game.stats.score = 123;
        app.game.stats.n300 = app.lib.maps[0].count as u32;
        app.record_profile_play(PlayConfig::standard(0), None)
            .unwrap();
        assert_eq!(app.ui.profile_summary().2, 1);
        assert!(app.ui.profile_summary().0 > 0.);
        app.playback = Some((0, 123));
        app.record_profile_play(PlayConfig::standard(0), None)
            .unwrap();
        app.playback = None;
        app.synthetic = true;
        app.record_profile_play(PlayConfig::standard(16), None)
            .unwrap();
        assert_eq!(read(&app.lib.dir).unwrap().plays.len(), 1);
        app.edit_profile_book(Edit::Score(0, false)).unwrap();
        app.init_profiles();
        assert_eq!(app.ui.profile_summary(), (0., 0., 1));
        let path = app.lib.dir.join(HISTORY);
        fs::write(&path, "invalid").unwrap();
        assert!(app.edit_profile_book(Edit::Assist(true)).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "invalid");
    }
}
