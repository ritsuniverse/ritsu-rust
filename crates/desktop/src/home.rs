//! What the main menu shows and starts: the last play and the music.
use super::*;
use ritsu_contracts::{
    home::{LastPlay, Outcome, Resume},
    profiles::PlayConfig,
};
use serde::{Deserialize, Serialize};

const FILE: &str = "last-attempt.json";

/// A play left or failed. Finished ones are in the profile's history.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Attempt {
    map: String,
    /// File name, until the difficulty is indexed.
    source: String,
    config: PlayConfig,
    failed: bool,
    /// How far it went, from 1 to 99.
    percent: u8,
    unix_seconds: u64,
}

#[derive(Default)]
pub(super) struct Home {
    attempt: Option<Attempt>,
    read: bool,
    /// Library and history the answer below belongs to.
    key: Option<(u64, usize, usize, u64)>,
    last: Option<LastPlay>,
    /// Where the bundled maps are, written as the library writes paths.
    demo: Option<PathBuf>,
    /// Map and time of the song on the previous frame.
    song: Option<(usize, f64)>,
}

pub(super) fn previous_attempt(
    dir: &std::path::Path,
) -> Option<(String, String, std::time::SystemTime)> {
    let a: Attempt = serde_json::from_slice(&std::fs::read(dir.join(FILE)).ok()?).ok()?;
    let time = std::time::UNIX_EPOCH.checked_add(std::time::Duration::from_secs(a.unix_seconds))?;
    Some((a.map, a.source, time))
}

impl Home {
    /// True once, when the preview goes back to its start on its own.
    fn ended(&mut self, row: usize, status: Option<(f64, f64, bool)>) -> bool {
        let old = self.song.take();
        let Some((now, length, paused)) = status else {
            return false;
        };
        let ended = !paused
            && now < 1.
            && old.is_some_and(|(last, before)| last == row && before > length - 1.5);
        self.song = (!ended).then_some((row, now));
        ended
    }
}

fn unix_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

impl App {
    /// Only the maps that come with Ritsu.
    fn only_demo(&mut self) -> bool {
        let demo = self.home.demo.get_or_insert_with(|| {
            let demo = self.lib.dir.join("demo-v1");
            demo.canonicalize().unwrap_or(demo)
        });
        self.link.root.is_none()
            && self.lib.linked.is_none()
            && self.lib.files.iter().all(|f| f.starts_with(&*demo))
    }

    /// Called before a play is dropped, finished or not.
    pub(super) fn note_attempt(&mut self) {
        let Some(chart) = &self.chart else { return };
        if self.synthetic
            || self.playback.is_some()
            || self.launch.is_some()
            || !matches!(self.screen, Screen::Playing | Screen::Paused)
        {
            return;
        }
        let done = 100. * self.game.input.ms / chart.info.duration_ms;
        if !(0.5..).contains(&done) {
            return;
        }
        let file = self.lib.files.get(self.selected);
        let name = file.and_then(|f| f.file_name()).and_then(|f| f.to_str());
        let attempt = Attempt {
            map: chart.id.clone(),
            source: name.unwrap_or_default().into(),
            config: self.config.clone(),
            failed: self.game.health.failed,
            percent: done.round().clamp(1., 99.) as u8,
            unix_seconds: unix_seconds(),
        };
        let saved = serde_json::to_vec(&attempt)
            .map_err(|e| e.to_string())
            .and_then(|bytes| atomic(&self.lib.dir.join(FILE), &bytes));
        if let Err(e) = saved {
            self.ui.warn(format!("Could not remember this play. {e}"));
        }
        self.home.attempt = Some(attempt);
        self.home.read = true;
        self.home.key = None;
    }

    pub(super) fn last_play(&mut self) -> Option<LastPlay> {
        if !std::mem::replace(&mut self.home.read, true) {
            // A damaged file is left alone. The next attempt replaces it.
            self.home.attempt = std::fs::read(self.lib.dir.join(FILE))
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Attempt>(&bytes).ok())
                .filter(|a| a.config.validate().is_ok());
        }
        let plays = &self.ui.command_book().plays;
        let newest = plays.iter().max_by_key(|p| p.unix_seconds);
        let key = (
            self.link.revision,
            self.lib.maps.len(),
            plays.len(),
            newest.map_or(0, |p| p.unix_seconds),
        );
        if self.home.key != Some(key) {
            let attempt = self.home.attempt.as_ref();
            let left = attempt.filter(|a| newest.is_none_or(|p| a.unix_seconds >= p.unix_seconds));
            let last = if let Some(a) = left {
                let outcome = if a.failed {
                    Outcome::Failed(a.percent.min(99))
                } else {
                    Outcome::Left
                };
                self.map_row(&a.map, &a.source).map(|row| LastPlay {
                    row,
                    config: a.config.clone(),
                    outcome,
                    unix_seconds: a.unix_seconds,
                })
            } else {
                newest.and_then(|p| {
                    let config = p.replay_config().ok()?;
                    config.validate().ok()?;
                    Some(LastPlay {
                        row: self.score_map(p).ok()?,
                        config,
                        outcome: Outcome::Finished(p.accuracy),
                        unix_seconds: p.unix_seconds,
                    })
                })
            };
            self.home.last = last;
            self.home.key = Some(key);
        }
        self.home.last.clone()
    }

    pub(super) fn continue_play(&mut self, what: Resume, audio: &mut Audio) -> Result<(), String> {
        let last = self
            .last_play()
            .ok_or_else(|| ritsu_lang::tr("continue.missing"))?;
        if what == Resume::Queue {
            self.queue_command(ritsu_contracts::QueueAction::AddMany(vec![last.row]), audio)?;
            // The card shows the mods of that play.
            let mods = ritsu_contracts::picked::Picked::Standard(last.config);
            self.queue.keep(&self.lib, last.row, mods);
            return Ok(());
        }
        self.command(Action::Select(last.row), audio)?;
        self.command(Action::ApplyMods(last.config), audio)?;
        self.ui.reveal_difficulty(last.row);
        if what == Resume::Play {
            self.command(Action::Play, audio)?;
        }
        Ok(())
    }

    /// While the main menu is on screen.
    pub(super) fn home_frame(&mut self, audio: &mut Audio, music: bool) {
        let last = self.last_play();
        let empty = self.only_demo();
        self.ui.set_home(last, empty);

        let ready = music
            && self
                .loader
                .preview(self.link.revision, self.selected)
                .is_some();
        let status = self.preview.status().filter(|_| ready);
        let mut levels = [0.; ritsu_client::BARS];
        let mut beat = None;
        if let Some((seconds, _, false)) = status {
            self.preview.levels(&mut levels);
            beat = self
                .loader
                .chart()
                .and_then(|chart| chart.beat(seconds * 1000.));
        }
        self.ui.set_music(beat, levels);
        let next = self
            .home
            .ended(self.selected, status)
            .then(|| {
                self.ui.next_song(
                    &self.lib.maps,
                    self.link.revision,
                    self.selected,
                    self.settings.bar.shuffle,
                )
            })
            .flatten();
        if let Some(next) = next {
            self.preview.play_from_start();
            if let Err(e) = self.command(Action::Select(next), audio) {
                self.ui.warn(e);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritsu_contracts::profiles::Play;

    fn app(dir: &std::path::Path) -> App {
        App::new(dir.into(), None).unwrap()
    }
    /// In the middle of a play of the second map, with Hidden.
    fn playing(app: &mut App, ms: f64) {
        app.selected = 1;
        let chart = Chart::load(&app.lib.source(1).unwrap()).unwrap();
        app.lib.ids[1].clone_from(&chart.id);
        app.game = Game::prepared(&chart);
        app.game.input.ms = ms;
        app.chart = Some(chart.into());
        app.config = PlayConfig::standard(ritsu_contracts::mods::HD);
        app.screen = Screen::Paused;
    }
    fn half(app: &App) -> f64 {
        Chart::load(&app.lib.source(1).unwrap())
            .unwrap()
            .info
            .duration_ms
            / 2.
    }

    #[test]
    fn choices_of_the_bar_are_kept_without_a_word() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = app(dir.path());
        let bar = ritsu_contracts::Bar {
            clock: ritsu_contracts::Clock::Analog,
            shuffle: false,
            playlist: true,
        };
        app.command(Action::Bar(bar.clone()), &mut Audio::default())
            .unwrap();
        assert_eq!(app.ui.unread(), 0);
        let saved = crate::settings::load(&app.lib.dir).unwrap();
        assert_eq!(saved.bar, bar);
    }

    #[test]
    fn a_new_beatmap_starts_from_its_notice() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = app(dir.path());
        app.command(Action::PlayRow(1), &mut Audio::default())
            .unwrap();
        assert_eq!(app.selected, 1);
        assert!(app.launch.is_some());
    }

    #[test]
    fn a_play_left_or_failed_comes_back_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        for failed in [false, true] {
            let mut app = app(dir.path());
            let ms = half(&app);
            playing(&mut app, ms);
            app.game.health.failed = failed;
            app.command(Action::Back, &mut Audio::default()).unwrap();
            assert_eq!(app.screen, Screen::Select);
            for app in [&mut app, &mut self::app(dir.path())] {
                let last = app.last_play().unwrap();
                assert_eq!(last.row, 1);
                assert!(last.config.active("HD"));
                if failed {
                    assert!(matches!(last.outcome, Outcome::Failed(48..=52)));
                } else {
                    assert_eq!(last.outcome, Outcome::Left);
                }
            }
        }
    }

    #[test]
    fn only_real_plays_that_started_are_remembered() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = app(dir.path());
        assert_eq!(app.last_play(), None);
        let ms = half(&app);
        for case in 0..3 {
            playing(&mut app, if case == 0 { 0. } else { ms });
            app.synthetic = case == 1;
            app.playback = (case == 2).then_some((0, 0));
            app.note_attempt();
            app.synthetic = false;
            app.playback = None;
            assert_eq!(app.last_play(), None, "{case}");
        }
        assert!(!dir.path().join(FILE).exists());
    }

    #[test]
    fn the_newest_of_history_and_attempts_wins() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = app(dir.path());
        let ms = half(&app);
        playing(&mut app, ms);
        app.note_attempt();
        let play = |unix_seconds| Play {
            map: app.lib.ids[0].clone(),
            source: app.lib.files[0]
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .into(),
            accuracy: 96.81,
            unix_seconds,
            ..Default::default()
        };
        let (old, new) = (play(5), play(u64::MAX / 2));
        app.ui.set_profile_book(ritsu_contracts::profiles::Book {
            plays: vec![old.clone()],
            ..Default::default()
        });
        assert_eq!(app.last_play().unwrap().outcome, Outcome::Left);
        // Not always in order.
        app.ui.set_profile_book(ritsu_contracts::profiles::Book {
            plays: vec![new, old],
            ..Default::default()
        });
        let last = app.last_play().unwrap();
        assert_eq!((last.row, last.outcome), (0, Outcome::Finished(96.81)));
    }

    #[test]
    fn a_damaged_file_or_a_missing_map_shows_nothing_and_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        std::fs::write(&path, b"{ not json").unwrap();
        assert_eq!(app(dir.path()).last_play(), None);
        assert!(path.exists());
        let mut app = app(dir.path());
        let ms = half(&app);
        playing(&mut app, ms);
        app.note_attempt();
        app.lib.ids[1] = "another".into();
        let mut other = self::app(dir.path());
        other.lib.ids = vec!["x".into(); other.lib.ids.len()];
        assert_eq!(other.last_play(), None);
    }

    #[test]
    fn continue_selects_the_map_with_its_mods() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = app(dir.path());
        let mut audio = Audio::default();
        let ms = half(&app);
        playing(&mut app, ms);
        app.command(Action::Back, &mut audio).unwrap();
        app.selected = 0;
        app.config = PlayConfig::standard(0);
        app.ui.home();
        app.command(Action::Continue(Resume::Queue), &mut audio)
            .unwrap();
        assert!(app.ui.is_home());
        assert_eq!(app.selected, 0);
        app.command(Action::Continue(Resume::Reveal), &mut audio)
            .unwrap();
        assert!(!app.ui.is_home());
        assert_eq!(app.selected, 1);
        assert!(app.config.active("HD"));
        assert!(app.launch.is_none());
        app.command(Action::Continue(Resume::Play), &mut audio)
            .unwrap();
        assert!(app.launch.is_some());
    }

    #[test]
    fn the_bundled_maps_do_not_count_as_a_library() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = app(dir.path());
        assert!(app.only_demo());
        let folder = dir.path().join("songs");
        std::fs::create_dir(&folder).unwrap();
        let source = app.lib.source(0).unwrap();
        for file in std::fs::read_dir(source.parent().unwrap()).unwrap() {
            let file = file.unwrap();
            std::fs::copy(file.path(), folder.join(file.file_name())).unwrap();
        }
        app.lib.scan_folder(&folder).unwrap();
        assert!(!app.only_demo());
    }

    #[test]
    fn menu_settings_have_limits_and_old_files_keep_loading() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("settings.json"), b"{}").unwrap();
        let old = settings::load(dir.path()).unwrap();
        assert_eq!((old.menu_stacked, old.exit_hold_ms), (false, 200));
        assert_eq!(old.language, "en");
        for (ms, valid) in [(0, true), (500, true), (2000, false)] {
            let settings = Settings {
                exit_hold_ms: ms,
                ..Default::default()
            };
            assert_eq!(settings::validate(&settings).is_ok(), valid, "{ms}");
        }
    }

    #[test]
    fn a_song_that_starts_over_leads_to_the_next_one() {
        let mut home = Home::default();
        let mut wrap = |row, seconds, paused| home.ended(row, Some((seconds, 95., paused)));
        assert!(!wrap(0, 93.9, false));
        assert!(!wrap(0, 94.99, false));
        assert!(wrap(0, 0.02, false));
        assert!(!wrap(0, 0.04, false));
        // Another song, a seek, or a pause is not an end.
        assert!(!wrap(1, 94.9, false));
        assert!(!wrap(2, 0.1, false));
        assert!(!wrap(2, 40., false));
        assert!(!wrap(2, 0.1, false));
        assert!(!wrap(2, 94.9, false));
        assert!(!wrap(2, 0., true));
    }
}
