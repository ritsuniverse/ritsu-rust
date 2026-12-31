//! A single preparation job, a single reusable difficulty and no live device
//! on the worker. A click promotes the selection without waiting for debounce.
use super::*;
use ritsu_client::PreparedBackground;
use ritsu_framework::PreparedAudio;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

type RecentMusic = (MediaStamp, ritsu_framework::DecodedMusic);

type Sounds = Arc<[(String, Vec<u8>)]>;

struct Assets {
    chart: Arc<Chart>,
    audio: PreparedAudio,
    bank: bank::Bank,
    background: PreparedBackground,
    stamp: MediaStamp,
}

// Scoped to one job. Invalidating the selection drops both early publications.
#[derive(Default)]
struct Cue {
    path: std::sync::OnceLock<PathBuf>,
    music: std::sync::OnceLock<(PreparedAudio, f64)>,
}

#[derive(Clone, Default)]
pub(super) enum Recording {
    #[default]
    Latest,
    External(Arc<Record>, Arc<Vec<u8>>, bool),
    Attempt {
        key: String,
        config: ritsu_contracts::profiles::PlayConfig,
        score: u64,
    },
}

struct Job {
    recording: Recording,
    cue: Arc<Cue>,
    config: ritsu_contracts::profiles::PlayConfig,
    library: Library,
    sounds: Sounds,
    prior: Option<Arc<Assets>>,
    music: Option<RecentMusic>,
    cancel: Arc<AtomicBool>,
    launch: Option<bool>,
}

struct Ready {
    review: ReplayReview,
    assets: Arc<Assets>,
    record: Option<Record>,
    best: u64,
    game: Option<Game>,
    reused: bool,
    elapsed: Duration,
    chart_time: Duration,
    decode_time: Duration,
}

impl Job {
    fn check(&self) -> Result<(), String> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err("Selection superseded".into());
        }
        Ok(())
    }

    fn run(mut self) -> Result<Ready, String> {
        let start = Instant::now();
        self.check()?;
        let lib = &self.library;
        let unindexed = lib.ids[0].is_empty();
        // The recorded rules determine chart geometry, timing and scoring.
        // Check the final duration against the parsed chart, not Realm's length.
        let record = if self.launch == Some(true) {
            let id = if unindexed {
                Chart::content_id(&lib.source(0)?)?
            } else {
                lib.ids[0].clone()
            };
            let r = match self.recording {
                Recording::External(ref r, _, _) => (**r).clone(),
                Recording::Latest => lib.read_id(&id, f64::MAX)?,
                Recording::Attempt {
                    ref key,
                    ref config,
                    score,
                } => {
                    let r = lib.read_replay(&id, f64::MAX, Some(key))?;
                    if r.config()? != *config || r.last != score {
                        return Err("Replay does not match the selected score".into());
                    }
                    r
                }
            };
            self.config = r.config()?;
            Some(r)
        } else {
            None
        };
        let prior = match self.prior.take() {
            Some(old)
                if old.chart.config == self.config
                    && lib.matches_chart(0, &old.chart)?
                    && lib.media_stamp(0, &old.chart)? == old.stamp =>
            {
                Some(old)
            }
            _ => None,
        };
        let reused = prior.is_some();
        let chart_time;
        let assets = if let Some(old) = prior {
            chart_time = start.elapsed();
            old
        } else {
            let chart = Arc::new(lib.load_chart_with_config(0, &self.config)?);
            if !lib.ids[0].is_empty() && chart.id != lib.ids[0] {
                return Err("Map changed. Reopen its folder.".into());
            }
            self.library.ids[0].clone_from(&chart.id);
            let lib = &self.library;
            let stamp = lib.media_stamp(0, &chart)?;
            chart_time = start.elapsed();
            self.check()?;
            if self.launch.is_none() {
                let _ = self.cue.path.set(chart.audio.clone());
            }
            let sounds = || self.sounds.iter().map(|(k, v)| (k.as_str(), v.as_slice()));
            let mut temp = Audio::default();
            temp.set_skin_sounds(sounds());
            lib.prepare_hits(0, &mut temp)?;
            let bank = bank::Bank::new(&chart, lib, 0, sounds(), &mut temp);
            self.check()?;
            if let Some((_, music)) = self
                .music
                .take()
                .filter(|(previous, _)| previous.same_music(&stamp))
            {
                temp.reuse_music(music);
            } else {
                temp.prepare_music_checked(&chart.audio, || self.check())?;
            }
            self.check()?;
            let mut audio = temp.into_prepared()?;
            if self.launch.is_none() && audio.decoded_bytes() <= 320 * 1024 * 1024 {
                let _ = self.cue.music.set((audio.clone(), chart.preview_ms));
            }
            audio.prepare_tempo(&chart.config, || self.check())?;
            let background = PreparedBackground::load(chart.background.as_deref());
            if !lib.matches_chart(0, &chart)? || stamp != lib.media_stamp(0, &chart)? {
                return Err("Map or media changed during loading. Try again.".into());
            }
            Arc::new(Assets {
                chart,
                audio,
                bank,
                background,
                stamp,
            })
        };
        let decode_time = start.elapsed().saturating_sub(chart_time);
        self.check()?;
        if let Some(r) = &record {
            if r.map != assets.chart.id
                || r.frames
                    .last()
                    .is_some_and(|f| f.ms > assets.chart.info.duration_ms + 5000.)
            {
                return Err("Incompatible replay timeline or map".into());
            }
        }
        let best = if record.is_none() && unindexed && self.library.has(0) {
            self.library.read(&assets.chart).map_or(0, |r| r.best)
        } else {
            record
                .as_ref()
                .map_or(self.library.maps[0].best, |r| r.best)
        };
        let game = self.launch.map(|_| Game::prepared(&assets.chart));
        Ok(Ready {
            review: record.as_ref().map_or_else(Default::default, |r| {
                super::playback::analyse(&assets.chart, &r.frames)
            }),
            assets,
            record,
            best,
            game,
            reused,
            elapsed: start.elapsed(),
            chart_time,
            decode_time,
        })
    }
}

struct Flight {
    task: JoinHandle<Result<Ready, String>>,
    cancelled: Arc<AtomicBool>,
    launching: bool,
}

#[derive(Default)]
pub(super) struct Loader {
    key: Option<(u64, usize)>,
    stable_since: Option<Instant>,
    cue: Arc<Cue>,
    sounds: Sounds,
    cache: Option<Arc<Assets>>,
    music: Option<RecentMusic>,
    flight: Option<Flight>,
    request: Option<(bool, Instant)>,
    recording: Recording,
    pub(super) result: Option<Recording>,
    ready: Option<Ready>,
    started: Option<Instant>,
    pub intro: intro::Intro,
    pub display: Option<f64>,
    pub armed: bool,
    /// Where the replay starts.
    from: Option<f64>,
    /// Its results come at once.
    results: bool,
    reserve: Option<ritsu_client::SliderReserve>,
    pub upload_complete: bool,
}

impl Loader {
    pub(super) fn upcoming(&self, key: (u64, usize)) -> Option<&std::path::Path> {
        if self.key != Some(key) || self.pending() {
            return None;
        }
        self.cue.path.get().map(PathBuf::as_path)
    }
    /// Offer the decoded song while its background is still being prepared.
    pub(super) fn preview(
        &self,
        revision: u64,
        selected: usize,
    ) -> Option<(&std::path::Path, &PreparedAudio, f64)> {
        if self.pending() || self.key != Some((revision, selected)) {
            return None;
        }
        if let Some(assets) = self.cache.as_ref() {
            return Some((&assets.chart.audio, &assets.audio, assets.chart.preview_ms));
        }
        let (music, offset) = self.cue.music.get()?;
        Some((self.cue.path.get()?, music, *offset))
    }

    /// The map whose song is offered, once it is ready.
    pub(super) fn chart(&self) -> Option<&Arc<Chart>> {
        Some(&self.cache.as_ref()?.chart)
    }

    pub fn pending(&self) -> bool {
        self.request.is_some()
    }

    pub(super) fn pending_replay(&self) -> bool {
        matches!(self.request, Some((true, _)))
    }

    pub fn invalidate(&mut self) {
        if let Some(job) = &self.flight {
            job.cancelled.store(true, Ordering::Relaxed);
        }
        self.cue = Arc::default();
        self.key = None;
        self.cache = None;
        self.ready = None;
        self.reserve = None;
        self.upload_complete = false;
        self.request = None;
        self.stable_since = None;
    }

    pub fn reset_clock(&mut self) {
        self.intro = intro::Intro::default();
        self.display = None;
        self.armed = false;
        self.started = None;
    }

    fn finished(&mut self) -> Option<(bool, Result<Ready, String>)> {
        if !self.flight.as_ref()?.task.is_finished() {
            return None;
        }
        let flight = self.flight.take()?;
        let result = flight
            .task
            .join()
            .unwrap_or_else(|_| Err("Map preparation failed.".into()));
        (!flight.cancelled.load(Ordering::Relaxed)).then_some((flight.launching, result))
    }
}

impl App {
    fn selection_changed(&mut self) {
        let key = (self.link.revision, self.selected);
        if self.loader.key != Some(key) || self.sounds_dirty {
            self.loader.invalidate();
            self.loader.key = Some(key);
            self.loader.stable_since = Some(Instant::now());
            if self.sounds_dirty {
                self.loader.sounds = self
                    .ui
                    .skin_sounds()
                    .map(|(name, bytes)| (name.to_owned(), bytes.to_owned()))
                    .collect();
                self.sounds_dirty = false;
            }
        }
    }

    fn job(&self, launch: Option<bool>) -> Result<Job, String> {
        let cache = std::env::var_os("RITSU_DISABLE_MEDIA_CACHE").is_none();
        Ok(Job {
            recording: self.loader.recording.clone(),
            cue: self.loader.cue.clone(),
            config: self.config.clone(),
            library: self.lib.selection(self.selected)?,
            sounds: self.loader.sounds.clone(),
            prior: cache.then(|| self.loader.cache.clone()).flatten(),
            music: cache.then(|| self.loader.music.clone()).flatten(),
            cancel: Arc::default(),
            launch,
        })
    }

    fn accept(&mut self, ready: Ready) {
        let i = self.selected;
        let chart = &ready.assets.chart;
        self.lib.ids[i].clone_from(&chart.id);
        self.lib.maps[i].source.clone_from(&chart.info.source);
        self.lib.maps[i].duration_ms = chart.info.duration_ms;
        self.lib.maps[i].count = chart.objects.len();
        if ready.best > self.lib.maps[i].best {
            self.filter_revision = self.filter_revision.wrapping_add(1);
        }
        self.lib.maps[i].best = self.lib.maps[i].best.max(ready.best);
        self.lib.covers[i].clone_from(&chart.background);
        self.profiler.event(
            if ready.reused {
                "warm_validate"
            } else {
                "chart"
            },
            ready.chart_time,
        );
        if !ready.reused {
            self.profiler.event("media_decode", ready.decode_time);
        }
        self.profiler.event("load_worker", ready.elapsed);
        // Media decoding is already individually bounded. Keep one selected
        // asset set and only retain it for retries under the audio budget.
        self.loader.cue = Arc::default();
        self.loader.cache =
            (ready.assets.audio.decoded_bytes() <= 320 * 1024 * 1024).then(|| ready.assets.clone());
        // Keep only one shared PCM cursor across selection changes. The next
        // difficulty still prepares its own timing, samples, mods and artwork.
        self.loader.music = self
            .loader
            .cache
            .as_ref()
            .map(|assets| (assets.stamp.clone(), assets.audio.decoded_music()));
        if ready.game.is_some() {
            self.ui.install_background(ready.assets.background.clone());
            self.loader.ready = Some(ready);
        }
    }

    pub(super) fn recording(&self) -> Option<&Recording> {
        match self.screen {
            Screen::Results if !self.game.health.failed => self.loader.result.as_ref(),
            Screen::Select if self.lib.has(self.selected) => Some(&Recording::Latest),
            _ => None,
        }
    }

    pub(super) fn watch(&mut self, audio: &mut Audio, recording: Recording) -> Result<(), String> {
        self.retries = 0;
        if !self.synthetic {
            self.launch = Some(launch_flow::Launch::new(self)?);
            self.warn_silence();
        }
        self.begin_load(audio, true, recording)
    }

    /// The replay of the results from there, without waiting.
    pub(super) fn watch_from(&mut self, audio: &mut Audio, ms: f64) -> Result<(), String> {
        let recording = self.recording().cloned().ok_or("No replay available")?;
        self.retries = 0;
        self.begin_load(audio, true, recording)?;
        if self.loader.pending() {
            self.loader.from = Some(ms);
            return Ok(());
        }
        self.seek_replay(audio, ms)
    }

    pub(super) fn start(&mut self, audio: &mut Audio, replay: bool) -> Result<(), String> {
        self.begin_load(audio, replay, Recording::Latest)
    }

    fn begin_load(
        &mut self,
        audio: &mut Audio,
        replay: bool,
        recording: Recording,
    ) -> Result<(), String> {
        if self.loader.pending() {
            return Ok(());
        }
        // The play on the results stays known while its replay is watched.
        self.track.keep = match self.screen {
            _ if !replay => None,
            Screen::Results => Some(self.playback.is_none() || self.track.again()),
            Screen::Playing | Screen::Paused if self.track.again() => Some(true),
            _ => None,
        };
        self.loader.from = None;
        self.loader.results = false;
        self.selection_changed();
        // The song goes on behind the loading screen, until the play starts.
        if self.launch.is_none() {
            self.preview.stop();
        }
        self.profiler.loading = true;
        self.error = None;
        self.loader.recording = recording;
        self.loader.request = Some((replay, Instant::now()));
        if self.screen == Screen::Playing {
            self.loader.intro.pause(Instant::now());
            audio.pause();
            self.screen = Screen::Paused;
        }
        // Scripted smoke tests issue commands at fixed frame numbers. Use the
        // identical job and cache synchronously in that isolated harness only.
        if self.synthetic {
            let ready = self.job(Some(replay))?.run()?;
            self.accept(ready);
            self.publish(audio)?;
        }
        Ok(())
    }

    /// Called before locking Audio. No library or device is shared with the job.
    pub(super) fn prepare_frame(&mut self, ctx: &Context) -> Result<(), String> {
        if self.modes.active()
            || self.editor.is_some()
            || self.catch.is_some()
            || self.mania.is_some()
            || self.practice.is_some()
            || self.link.busy()
            || self.synthetic
        {
            return Ok(());
        }
        if self.screen != Screen::Select && !self.loader.pending() {
            return Ok(());
        }
        self.selection_changed();
        if self.loader.pending()
            && self.launch.is_none()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape))
        {
            self.loader.invalidate();
            return Ok(());
        }
        if let Some((launch, result)) = self.loader.finished() {
            match result {
                Ok(ready) => self.accept(ready),
                Err(message) if launch => return Err(message),
                Err(_) => {
                    self.loader.cue = Arc::default();
                    self.profiler.event("preload_failed", Duration::ZERO);
                }
            }
        }
        let pending = self.loader.pending();
        if self.loader.ready.is_some() || self.screen == Screen::Select {
            let warm = self.ui.warm_gameplay(ctx);
            if let Some(ready) = &self.loader.ready {
                if warm && self.loader.reserve.is_none() {
                    let chart = &ready.assets.chart;
                    self.loader.reserve = Some(self.ui.reserve_sliders(
                        ctx,
                        &self.settings,
                        chart.radius,
                        &chart.objects,
                    ));
                }
                self.loader.upload_complete = warm;
                ctx.request_repaint();
                return Ok(());
            }
        }
        if pending || self.loader.flight.is_some() {
            ctx.request_repaint();
        }
        if self.loader.flight.is_some() || self.lib.maps.is_empty() || self.ui.settings_open() {
            return Ok(());
        }
        if !pending {
            let Some(since) = self.loader.stable_since else {
                return Ok(());
            };
            let delay = Duration::from_millis(30).saturating_sub(since.elapsed());
            if !delay.is_zero() {
                ctx.request_repaint_after(delay);
                return Ok(());
            }
        }
        self.loader.stable_since = None;
        let job = self.job(self.loader.request.map(|(replay, _)| replay))?;
        let cancelled = job.cancel.clone();
        let repaint = ctx.clone();
        let task = std::thread::Builder::new()
            .name("ritsu-load".into())
            .spawn(move || {
                let result = job.run();
                repaint.request_repaint();
                result
            })
            .map_err(|e| e.to_string())?;
        self.loader.flight = Some(Flight {
            task,
            cancelled,
            launching: pending,
        });
        Ok(())
    }

    pub(super) fn publish(&mut self, audio: &mut Audio) -> Result<(), String> {
        let Some(mut ready) = self.loader.ready.take() else {
            return Ok(());
        };
        let (replay, start) = self.loader.request.take().expect("prepared launch");
        let assets = ready.assets;
        // Never let a mismatched job fall through to live play and overwrite a recording.
        if replay != ready.record.is_some() {
            return Err("Prepared map does not match the requested playback mode".into());
        }
        self.preview.stop();
        let install = Instant::now();
        let rate = assets.chart.config.rate();
        audio.play_prepared(&assets.audio, true)?;
        audio.set_speed(rate as f32);
        if assets.chart.info.catalogue.online_offset_ms < 0 {
            let start = live::delay(&self.settings, &assets.chart, rate);
            if start < 0. {
                audio.seek_with_lead_in(start);
            }
        }
        if self.synthetic {
            audio.resume();
        }
        self.profiler.event("audio_install", install.elapsed());
        self.profiler.event(
            if ready.reused {
                "warm_start"
            } else {
                "cold_start"
            },
            start.elapsed(),
        );
        self.loader.result = replay.then(|| self.loader.recording.clone());
        self.chart = Some(assets.chart.clone());
        self.bank = assets.bank.clone();
        self.game = ready.game.take().expect("prepared simulation");
        self.review = ready.review;
        self.replay_speed = rate;
        self.normal_speed = None;
        self.replay_options = None;
        self.game.allow_failure_playback = replay;
        (self.frames, self.playback) = ready
            .record
            .map_or_else(|| (vec![], None), |r| (r.frames, Some((0, r.last))));
        self.debounce = live::KeyDebounce::default();
        self.screen = Screen::Playing;
        self.record_start();
        self.begin_run();
        if let Some(reserve) = self.loader.reserve.take() {
            self.ui.begin_slider_run(reserve);
        }
        self.loader.upload_complete = false;
        self.loader.reset_clock();
        if !self.synthetic {
            // Begin the countdown only after the first scene has been drawn.
            self.loader.started = Some(start);
            self.loader.intro = intro::Intro::new(&assets.chart, Instant::now());
            self.loader.display = self.loader.intro.tick(Instant::now());
            if let Some(ms) = self.loader.from.take().filter(|_| replay) {
                self.loader.started = None;
                self.loader.armed = true;
                self.seek_replay(audio, ms)?;
            }
        }
        self.error = None;
        if std::mem::take(&mut self.loader.results) && replay {
            self.finish_replay(audio);
        }
        Ok(())
    }

    /// The results of a replay, without watching it.
    pub(super) fn show_results(
        &mut self,
        audio: &mut Audio,
        recording: Recording,
    ) -> Result<(), String> {
        self.retries = 0;
        self.begin_load(audio, true, recording)?;
        if self.loader.pending() {
            self.loader.results = true;
        } else {
            self.finish_replay(audio);
        }
        Ok(())
    }

    fn finish_replay(&mut self, audio: &mut Audio) {
        let end = self.chart.as_ref().unwrap().info.duration_ms + 650.;
        self.advance_replay(end);
        self.game.clear_sounds();
        self.loader.started = None;
        self.loader.armed = false;
        self.loader.reset_clock();
        self.conclude(audio);
    }

    pub(super) fn first_draw(&mut self) {
        if let Some(start) = self.loader.started.take() {
            self.profiler.event("first_draw", start.elapsed());
            let now = Instant::now();
            self.loader.intro = intro::Intro::new(self.chart.as_ref().unwrap(), now);
            self.loader.display = self.loader.intro.tick(now);
            self.loader.armed = true;
        }
    }

    pub(super) fn intro_frame(&mut self, audio: &mut Audio) -> bool {
        if self.loader.started.is_some() {
            return true;
        }
        if !self.loader.armed {
            return false;
        }
        self.loader.display = self.loader.intro.tick(Instant::now());
        if self.loader.intro.active() {
            return true;
        }
        self.loader.armed = false;
        audio.resume();
        audio.set_gameplay_input(self.playback.is_none());
        self.profiler.event("audio_start", Duration::ZERO);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, App) {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        app.selection_changed();
        (dir, app)
    }

    #[test]
    fn mod_change_drops_preload_and_missing_replay_is_rejected() {
        let (_dir, mut app) = setup();
        let mut audio = Audio::default();
        let ready = app.job(None).unwrap().run().unwrap();
        app.accept(ready);
        assert!(app.loader.cache.is_some());
        app.command(crate::Action::Mods(16), &mut audio).unwrap();
        assert!(app.loader.cache.is_none());
        assert!(app.command(crate::Action::Replay, &mut audio).is_err());
        app.command(crate::Action::Mods(0), &mut audio).unwrap();
        assert_eq!(app.config.mods, 0);
    }
    #[test]
    fn fresh_game_on_reuse_and_reject_changed_files() {
        let (_dir, mut app) = setup();
        let ready = app.job(None).unwrap().run().unwrap();
        assert!(!ready.reused);
        let assets = ready.assets.clone();
        assert!(assets.audio.decoded_bytes() > 0);
        app.accept(ready);
        let warm = app.job(Some(false)).unwrap().run().unwrap();
        assert!(warm.reused && Arc::ptr_eq(&assets, &warm.assets));
        assert_eq!(warm.game.unwrap().stats.score, 0);
        // Same media path, different metadata. Never install a stale bank.
        use std::io::Write;
        let mut music = std::fs::OpenOptions::new()
            .append(true)
            .open(&assets.chart.audio)
            .unwrap();
        music.write_all(&[0; 8]).unwrap();
        drop(music);
        let fresh = app.job(Some(false)).unwrap().run().unwrap();
        assert!(!fresh.reused);
        std::fs::write(&app.lib.files[app.selected], b"changed").unwrap();
        assert!(app.job(Some(false)).unwrap().run().is_err());
    }

    #[test]
    fn collection_previews_follow_the_selected_difficulty() {
        let (dir, mut app) = setup();
        let folder = dir.path().join("collection");
        std::fs::create_dir(&folder).unwrap();
        let original = app.lib.load_chart(app.selected).unwrap();
        let parts = [("a.wav", 1000), ("b.wav", 2500), ("b.wav", 5000)];
        for (index, (file, cue)) in parts.into_iter().enumerate() {
            std::fs::copy(&original.audio, folder.join(file)).unwrap();
            let map = include_str!("../../../fixtures/pulse.osu")
                .replace("pulse.wav", &format!("{file}\nPreviewTime: {cue}"))
                .replace("Version:Pulse", &format!("Version:Part {index}"));
            std::fs::write(folder.join(format!("{index}.osu")), map).unwrap();
        }
        let mut audio = Audio::default();
        app.command(Action::Folder(folder.clone()), &mut audio)
            .unwrap();
        for (index, (file, cue)) in parts.into_iter().enumerate() {
            let row = app
                .lib
                .files
                .iter()
                .position(|f| f.ends_with(format!("{index}.osu")))
                .unwrap();
            app.command(Action::Select(row), &mut audio).unwrap();
            app.selection_changed();
            let ready = app.job(None).unwrap().run().unwrap();
            if let Some((stamp, _)) = &app.loader.music {
                assert_eq!(stamp.same_music(&ready.assets.stamp), index == 2);
            }
            let (path, _, start) = app.loader.preview(app.link.revision, row).unwrap();
            assert!(path.ends_with(file));
            assert_eq!(start, f64::from(cue));
            app.accept(ready);
            let (path, _, start) = app.loader.preview(app.link.revision, row).unwrap();
            assert!(path.ends_with(file));
            assert_eq!(start, f64::from(cue));
        }
    }

    #[test]
    fn early_preview_is_scoped_to_its_selection_and_cue() {
        let (_dir, mut app) = setup();
        let key = (app.link.revision, app.selected);
        let ready = app.job(None).unwrap().run().unwrap();
        let (path, _, cue) = app.loader.preview(key.0, key.1).unwrap();
        assert_eq!(path, ready.assets.chart.audio);
        assert_eq!(cue, ready.assets.chart.preview_ms);
        assert!(app.loader.preview(key.0, key.1 + 1).is_none());
        app.loader.invalidate();
        assert!(app.loader.preview(key.0, key.1).is_none());
        assert!(app.loader.upcoming(key).is_none());
    }
    #[test]
    fn late_completion_cannot_replace_the_latest_selection() {
        let (_dir, mut app) = setup();
        let job = app.job(None).unwrap();
        let cancelled = job.cancel.clone();
        let ready = job.run().unwrap();
        app.loader.flight = Some(Flight {
            task: std::thread::spawn(move || Ok(ready)),
            cancelled,
            launching: false,
        });
        app.selected = 1;
        app.selection_changed();
        app.selected = 0;
        app.selection_changed();
        while !app.loader.flight.as_ref().unwrap().task.is_finished() {
            std::thread::yield_now();
        }
        assert!(app.loader.finished().is_none());
        assert!(app.loader.cache.is_none());
        let next = app.job(None).unwrap().run().unwrap();
        app.accept(next);
        app.sounds_dirty = true;
        app.selection_changed();
        assert!(app.loader.cache.is_none());
    }

    #[test]
    fn replay_preparation_and_cancellation_leave_the_recording_untouched() {
        let (_dir, mut app) = setup();
        let mut audio = Audio::default();
        let input = Frame {
            ms: 73.,
            keys: 1,
            ..Frame::default()
        };
        app.lib.save(0, 123, vec![input]).unwrap();
        let file = app.lib.path(&app.lib.ids[0]);
        let original = std::fs::read(&file).unwrap();
        app.command(Action::Replay, &mut audio).unwrap();
        assert!(app.loader.pending_replay());
        assert!(app.launch.is_some());
        let ready = app.job(Some(true)).unwrap().run().unwrap();
        assert_eq!(ready.record.as_ref().unwrap().frames, [input]);
        app.accept(ready);
        assert!(app.playback.is_none() && app.frames.is_empty());
        app.command(Action::Back, &mut audio).unwrap();
        assert!(!app.loader.pending_replay() && app.loader.ready.is_none());
        assert!(app.launch.is_none());
        assert_eq!(std::fs::read(file).unwrap(), original);
    }

    #[test]
    fn replay_cannot_publish_a_live_job() {
        let (_dir, mut app) = setup();
        let mut audio = Audio::default();
        app.start(&mut audio, true).unwrap();
        let live = app.job(Some(false)).unwrap().run().unwrap();
        app.accept(live);
        assert!(app
            .publish(&mut audio)
            .unwrap_err()
            .contains("playback mode"));
        assert!(app.screen == Screen::Select && app.chart.is_none());
    }

    #[test]
    fn direct_play_keeps_a_previous_personal_best() {
        let (_dir, mut app) = setup();
        app.lib.save(0, 222, vec![Frame::default()]).unwrap();
        app.lib.ids[0].clear();
        app.lib.maps[0].best = 0;
        let ready = app.job(Some(false)).unwrap().run().unwrap();
        app.accept(ready);
        assert_eq!(app.lib.maps[0].best, 222);
        let replay = app.job(Some(true)).unwrap().run().unwrap();
        assert_eq!(replay.record.unwrap().last, 222);
    }
}
