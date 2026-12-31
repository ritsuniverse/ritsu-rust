//! Replay controls operate in chart time. Speed only changes the audio clock,
//! never the timestamps, hit windows or stored score.
use super::*;

/// Run on the loading thread. Derive misses from the recorded play, never
/// from the partial simulation currently being inspected by the player.
pub(super) fn analyse(chart: &Chart, frames: &[Frame]) -> ReplayReview {
    let mut game = Game::prepared(chart);
    game.allow_failure_playback = true;
    let mut review = ReplayReview {
        starts: chart.objects.iter().map(|o| o.start).collect(),
        samples: Vec::with_capacity(frames.len()),
        ..Default::default()
    };
    let mut keys = 0;
    for &frame in frames {
        review.samples.push(ReplaySample {
            ms: frame.ms,
            pos: frame.pos,
            pressed: frame.keys & !keys,
        });
        keys = frame.keys;
        game.step(chart, frame);
    }
    game.step(
        chart,
        Frame {
            ms: chart.info.duration_ms + 650.,
            ..game.input
        },
    );
    for (index, grade) in game.trace {
        if grade == 0 {
            review.misses.push(chart.objects[index].start);
        }
    }
    review.misses.sort_by(f64::total_cmp);
    review
}

impl App {
    pub(super) fn review_replay(
        &mut self,
        audio: &mut Audio,
        cmd: ReviewCommand,
    ) -> Result<(), String> {
        if !self.replay_active() {
            return Ok(());
        }
        let now = self
            .loader
            .display
            .unwrap_or(self.game.input.ms)
            .clamp(0., self.chart.as_ref().unwrap().info.duration_ms);
        let review = &mut self.review;
        match cmd {
            ReviewCommand::SetA => {
                review.loop_a = Some(now);
                review.loop_b = None;
            }
            ReviewCommand::SetB => {
                if let Some(a) = review.loop_a.filter(|a| now - a >= 100.) {
                    review.loop_b = Some(now);
                    self.seek_replay(audio, a)?;
                }
            }
            ReviewCommand::ClearLoop => {
                review.loop_a = None;
                review.loop_b = None;
            }
            ReviewCommand::ToggleBookmark => {
                let i = review.bookmarks.partition_point(|&ms| ms < now - 100.);
                if review.bookmarks.get(i).is_some_and(|&ms| ms <= now + 100.) {
                    review.bookmarks.remove(i);
                } else {
                    review.bookmarks.insert(i, now);
                }
            }
            ReviewCommand::Jump(ms) => {
                if self.screen == Screen::Playing {
                    self.command(Action::Pause, audio)?;
                }
                self.seek_replay(audio, ms)?;
            }
        }
        Ok(())
    }

    pub(super) fn loop_replay(&mut self, audio: &mut Audio, now: f64) -> bool {
        if let (Some(a), Some(b)) = (self.review.loop_a, self.review.loop_b) {
            if self.screen == Screen::Playing && self.playback.is_some() && now >= b {
                if let Err(e) = self.seek_replay(audio, a) {
                    self.load_error(audio, e);
                }
                return true;
            }
        }
        false
    }

    pub(super) fn replay_shortcut(&self, input: &egui::InputState) -> Action {
        ritsu_client::Playback {
            paused: self.screen == Screen::Paused,
            position: self.game.input.ms,
            end: self.chart.as_ref().map_or(0., |c| c.info.duration_ms),
            rate: self.replay_speed,
        }
        .shortcut(input, &self.settings)
    }

    pub(super) fn step_replay(&mut self, audio: &mut Audio, forward: bool) -> Result<(), String> {
        if !self.replay_active() || self.frames.is_empty() {
            return Ok(());
        }
        let now = self.loader.display.unwrap_or(self.game.input.ms);
        let index = if forward {
            self.frames
                .partition_point(|f| f.ms <= now)
                .min(self.frames.len() - 1)
        } else {
            self.frames
                .partition_point(|f| f.ms < now)
                .saturating_sub(1)
        };
        let target = self.frames[index].ms;
        if self.screen == Screen::Playing {
            self.command(Action::Pause, audio)?;
        }
        self.seek_replay(audio, target)
    }

    fn replay_active(&self) -> bool {
        self.playback.is_some() && matches!(self.screen, Screen::Playing | Screen::Paused)
    }

    pub(super) fn seek_replay(&mut self, audio: &mut Audio, ms: f64) -> Result<(), String> {
        if !self.replay_active() {
            return Ok(());
        }
        if !ms.is_finite() {
            return Err("Invalid replay position".into());
        }
        let chart = self.chart.as_ref().ok_or("Missing replay chart")?;
        let target = ms.clamp(0., chart.info.duration_ms);
        // A manual seek outside the loop ends repetition without losing A.
        if let (Some(a), Some(b)) = (self.review.loop_a, self.review.loop_b) {
            if !(a..b).contains(&target) {
                self.review.loop_b = None;
            }
        }
        if target < self.game.input.ms {
            // Slider tracking, spinner history, HP and combo depend on every
            // prior input. Restore them from the immutable recording.
            self.game = Game::prepared(chart);
            self.game.allow_failure_playback = true;
            self.playback.as_mut().unwrap().0 = 0;
        }
        self.advance_replay(target);
        self.game.clear_sounds();
        self.game.invalidate_objects();

        let offset = live::delay(
            &self.settings,
            self.chart.as_ref().unwrap(),
            self.replay_speed,
        );
        audio.seek_with_lead_in(target + offset);
        // During the lead-in the music is paused even though the game is playing.
        let resume = self.loader.armed && self.screen == Screen::Playing;
        self.loader.reset_clock();
        if resume {
            audio.resume();
        }
        Ok(())
    }

    pub(super) fn speed_replay(&mut self, audio: &mut Audio, speed: f64) -> Result<(), String> {
        if !self.replay_active() {
            return Ok(());
        }
        if !speed.is_finite() {
            return Err("Invalid replay speed".into());
        }
        self.replay_speed = (speed.clamp(0.05, 2.) * 100.).round() / 100.;
        audio.set_speed(self.replay_speed as f32);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_uses_recorded_misses_and_restores_loop_state() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let chart = Chart::load(&dir.path().join("demo-v1/pulse.osu")).unwrap();
        app.frames = trace::generate(&chart, "miss");
        app.review = analyse(&chart, &app.frames);
        assert_eq!(app.review.misses.first(), Some(&chart.objects[0].start));
        assert!(app.review.samples.iter().any(|f| f.pressed != 0));
        app.game = Game::prepared(&chart);
        app.chart = Some(chart.into());
        app.screen = Screen::Playing;
        let mut audio = Audio::default();
        audio.start_silent(false);
        use ReviewCommand::*;
        app.review_replay(&mut audio, SetA).unwrap();
        assert_eq!(app.review.loop_a, None);
        app.playback = Some((0, 0));
        app.review_replay(&mut audio, Jump(3000.)).unwrap();
        assert!(app.screen == Screen::Paused);
        app.review_replay(&mut audio, SetA).unwrap();
        app.review_replay(&mut audio, SetB).unwrap();
        assert_eq!(app.review.loop_b, None);
        app.review_replay(&mut audio, ToggleBookmark).unwrap();
        app.seek_replay(&mut audio, 6000.).unwrap();
        app.review_replay(&mut audio, SetB).unwrap();
        assert_eq!(app.game.input.ms, 3000.);
        let stats = app.game.stats.clone();
        app.review_replay(&mut audio, ToggleBookmark).unwrap();
        assert!(app.review.bookmarks.is_empty());
        assert!(!app.loop_replay(&mut audio, 6010.));
        app.command(Action::Resume, &mut audio).unwrap();
        app.advance_replay(5900.);
        assert!(app.loop_replay(&mut audio, 6010.));
        assert_eq!(app.game.stats, stats);
        assert_eq!(app.game.input.ms, 3000.);
        app.seek_replay(&mut audio, 7000.).unwrap();
        assert!(!app.loop_replay(&mut audio, 7000.));
    }
    #[test]
    fn replay_seeks_restore_slider_spinner_and_final_score() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let chart = Chart::load(&dir.path().join("demo-v1/pulse.osu")).unwrap();
        let mut chart = chart;
        chart.info.catalogue.online_offset_ms = 24;
        let end = chart.info.duration_ms + 650.;
        app.frames = trace::generate(&chart, "clean");
        let mut expected = Game::prepared(&chart);
        for &frame in &app.frames {
            expected.step(&chart, frame);
        }
        expected.step(
            &chart,
            Frame {
                ms: end,
                ..expected.input
            },
        );
        assert!(expected.stats.score > 0);

        app.game = Game::prepared(&chart);
        app.game.allow_failure_playback = true;
        app.chart = Some(chart.into());
        app.screen = Screen::Paused;
        app.settings.offset_ms = -80;
        app.settings.map_offset_ms = -30;
        app.loader.armed = true;
        let mut audio = Audio::default();
        audio.start_silent(true);

        // These actions must never modify a live play.
        app.seek_replay(&mut audio, 3000.).unwrap();
        app.speed_replay(&mut audio, 2.).unwrap();
        assert_eq!(app.game.input.ms, 0.);
        assert_eq!(audio.speed(), 1.);

        app.playback = Some((0, expected.stats.score));
        app.settings.map_offset_ms = -120;
        app.seek_replay(&mut audio, 0.).unwrap();
        assert_eq!(audio.position_ms(), -16.);
        assert_eq!(app.game.input.ms, 0.);
        app.settings.map_offset_ms = -30;
        for (ms, speed) in [(12000., 0.05), (6770., 2.), (11000., 1.), (2000., 0.75)] {
            app.speed_replay(&mut audio, speed).unwrap();
            app.seek_replay(&mut audio, ms).unwrap();
            assert!(!app.loader.armed);
            assert!(app.screen == Screen::Paused);
            assert_eq!(audio.speed(), speed as f32);
            assert!((audio.position_ms() - ms + 30. - 104. * speed).abs() < 0.001);
            let restored = live::time(
                &app.settings,
                audio.position_ms(),
                app.chart.as_ref().unwrap(),
                speed,
            );
            assert!((restored - ms).abs() < 0.001);
            assert_eq!(app.game.input.ms, ms);
            assert_eq!(
                app.playback.unwrap().0,
                app.frames.partition_point(|f| f.ms <= ms)
            );
            assert!(app.game.sounds.is_empty());
            assert!(app.game.allow_failure_playback);
        }
        app.command(Action::Resume, &mut audio).unwrap();
        app.command(Action::ReplayStep(true), &mut audio).unwrap();
        assert!(app.screen == Screen::Paused);
        let next = app.game.input.ms;
        assert!(next > 2000.);
        app.command(Action::ReplayStep(false), &mut audio).unwrap();
        assert!(app.game.input.ms < next);
        app.command(Action::ReplayStep(true), &mut audio).unwrap();
        assert_eq!(app.game.input.ms, next);
        app.advance_replay(end);
        assert_eq!(app.game.stats, expected.stats);
        assert_eq!(app.game.trace, expected.trace);
        assert_eq!(app.game.result_timing, expected.result_timing);
        assert_eq!(app.game.nested, expected.nested);
        assert_eq!(app.playback, Some((app.frames.len(), expected.stats.score)));
    }
}
