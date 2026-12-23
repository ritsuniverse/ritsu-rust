//! Replay controls operate in chart time. Speed only changes the audio clock,
//! never the timestamps, hit windows or stored score.
use super::*;

impl App {
    pub(super) fn replay_shortcut(&self, input: &egui::InputState) -> Action {
        let pressed = |key| input.key_pressed(key);
        let once = |key| {
            input.events.iter().any(|e| matches!(e, Event::Key { key: k, pressed: true, repeat: false, .. } if *k == key))
        };
        if once(Key::Escape) {
            Action::Back
        } else if pressed(Key::Comma) || pressed(Key::Period) {
            Action::ReplayStep(pressed(Key::Period))
        } else if once(Key::Space) || input.pointer.button_clicked(PointerButton::Middle) {
            if self.screen == Screen::Paused {
                Action::Resume
            } else {
                Action::Pause
            }
        } else if pressed(Key::ArrowLeft) || pressed(Key::ArrowRight) {
            let step = if pressed(Key::ArrowLeft) {
                -5000.
            } else {
                5000.
            };
            Action::ReplaySeek(self.game.input.ms + step * self.replay_speed)
        } else if pressed(Key::ArrowUp) || pressed(Key::ArrowDown) {
            let step = if pressed(Key::ArrowUp) { 0.1 } else { -0.1 };
            Action::ReplaySpeed(self.replay_speed + step)
        } else if once(Key::Home) || once(Key::R) {
            Action::ReplaySeek(0.)
        } else if once(Key::End) {
            Action::ReplaySeek(self.chart.as_ref().unwrap().info.duration_ms)
        } else {
            Action::None
        }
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
        if target < self.game.input.ms {
            // Slider tracking, spinner history, HP and combo depend on every
            // prior input. Restore them from the immutable recording.
            self.game = Game::prepared(chart);
            self.game.allow_failure_playback = true;
            self.playback.as_mut().unwrap().0 = 0;
        }
        self.advance_replay(target);
        self.game.sounds.clear();
        self.game.invalidate_objects();

        let offset = f64::from(self.settings.offset_ms + self.settings.map_offset_ms);
        audio.seek_ms((target + offset).max(0.));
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
    fn replay_seeks_restore_slider_spinner_and_final_score() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let chart = Chart::load(&dir.path().join("demo-v1/pulse.osu")).unwrap();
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
        app.settings.offset_ms = 80;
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
        for (ms, speed) in [(12000., 0.05), (6770., 2.), (11000., 1.), (2000., 0.75)] {
            app.speed_replay(&mut audio, speed).unwrap();
            app.seek_replay(&mut audio, ms).unwrap();
            assert!(!app.loader.armed);
            assert!(app.screen == Screen::Paused);
            assert_eq!(audio.speed(), speed as f32);
            assert!((audio.position_ms() - ms - 50.).abs() < 0.001);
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
