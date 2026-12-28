//! The transport works in chart milliseconds. Changing playback speed never
//! changes the engine rate or the original input stream.
use super::Cmd;
use crate::Audio;
use egui::{Context, Key};
use ritsu_client::{
    native_play::{options, Edit},
    shortcuts::Command,
    Playback,
};
use ritsu_contracts::{profiles::Ruleset, Action, Settings};
use ritsu_lang::tr;
use std::{path::Path, time::Instant};

#[derive(Default)]
pub(crate) struct Controls {
    since: Option<Instant>,
    visible: Option<bool>,
    normal_speed: Option<f32>,
    draft: Option<Settings>,
    error: String,
}

pub(crate) struct Session<'a> {
    pub mode: Ruleset,
    pub replay: bool,
    pub paused: bool,
    pub position: f64,
    pub first: f64,
    pub end: f64,
    pub accuracy: f64,
    pub keys: &'a [u16],
    pub dir: &'a Path,
}

pub(crate) enum Input {
    Exit(Cmd),
    Resume,
    Pause,
    Seek(f64, bool),
    None,
}

pub(crate) fn adjacent<T>(
    events: &[T],
    now: f64,
    forward: bool,
    time: impl Fn(&T) -> f64,
) -> Option<f64> {
    let index = if forward {
        events.partition_point(|e| time(e) <= now)
    } else {
        events.partition_point(|e| time(e) < now).checked_sub(1)?
    };
    events.get(index).map(time)
}

impl Controls {
    pub fn input(
        &mut self,
        ctx: &Context,
        audio: &mut Audio,
        settings: &mut Settings,
        session: Session<'_>,
        step: impl FnOnce(bool) -> Option<f64>,
    ) -> Input {
        let Session {
            mode,
            replay,
            paused,
            position,
            first,
            end,
            accuracy,
            keys,
            dir,
        } = session;
        let lost = audio.gameplay_input_focus_lost() || !ctx.input(|i| i.focused);
        if lost && !paused {
            self.since = None;
            return Input::Pause;
        }
        if let Some(draft) = &mut self.draft {
            match options(ctx, mode, draft, &self.error) {
                Edit::Cancel => self.draft = None,
                Edit::Apply => match crate::settings::save(dir, settings, draft) {
                    Ok(()) => {
                        *settings = self.draft.take().unwrap();
                        self.visible = None;
                    }
                    Err(e) => self.error = e,
                },
                Edit::Stay => {}
            }
            return Input::None;
        }
        let mut action = Action::None;
        if replay {
            let shift = ctx.input(|i| i.focused && i.modifiers.shift);
            if shift && self.normal_speed.is_none() {
                self.normal_speed = Some(audio.speed());
                audio.set_speed(audio.speed() * 2.);
            } else if !shift {
                if let Some(rate) = self.normal_speed.take() {
                    audio.set_speed(rate);
                }
            }
            if paused && ctx.input(|i| Command::Settings.binding(settings).once(i)) {
                self.draft = Some(settings.clone());
                self.error.clear();
                return Input::None;
            }
            let bar = Playback {
                paused,
                position,
                end: end.max(0.),
                rate: audio.speed().into(),
            };
            let visible = self.visible.get_or_insert(settings.show_replay_settings);
            if ctx.input(|i| Command::Hud.binding(settings).once(i)) {
                *visible = !*visible;
            }
            if *visible {
                bar.draw_scrolling(ctx, &mut action);
            } else {
                ctx.set_cursor_icon(egui::CursorIcon::None);
            }
            if matches!(action, Action::None) {
                action = ctx.input(|i| bar.shortcut(i, settings));
            }
        } else {
            // A bound lane (notably R in wide mania layouts) always wins.
            let retry = Command::Retry.binding(settings);
            let pause = Command::Pause.binding(settings);
            let alternate = mode != Ruleset::Mania
                && !keys.contains(&32)
                && !settings.hold_to_pause
                && ctx.input(|i| {
                    i.modifiers.is_none()
                        && i.events.iter().any(|e| {
                            matches!(
                                e,
                                egui::Event::Key {
                                    key: Key::Space,
                                    pressed: true,
                                    repeat: false,
                                    ..
                                }
                            )
                        })
                });
            if paused {
                self.since = None;
                let progress = (position / end.max(1.) * 100.).clamp(0., 100.);
                let info = [
                    (tr("pause.progress"), format!("{progress:.0}%")),
                    (tr("select.accuracy"), format!("{accuracy:.2}%")),
                ];
                if ritsu_client::pause_menu(
                    ctx,
                    settings,
                    false,
                    position - first,
                    &info,
                    &mut action,
                ) || ctx.input(|i| Command::Settings.binding(settings).once(i))
                {
                    self.draft = Some(settings.clone());
                    self.error.clear();
                    return Input::None;
                }
                if alternate
                    || ctx.input(|i| {
                        pause.once(i)
                            || i.events.iter().any(|e| {
                                matches!(
                                    e,
                                    egui::Event::Key {
                                        key: Key::Escape,
                                        pressed: true,
                                        repeat: false,
                                        ..
                                    }
                                )
                            })
                    })
                {
                    action = Action::Resume;
                }
            } else {
                ctx.set_cursor_icon(egui::CursorIcon::None);
                if alternate
                    || if pause.conflicts_with(keys) {
                        ctx.input(|i| i.key_pressed(Key::Escape))
                    } else {
                        crate::settings::pause_requested(ctx, settings, &mut self.since)
                    }
                {
                    action = Action::Pause;
                }
            }
            if !retry.conflicts_with(keys) && ctx.input(|i| retry.once(i)) {
                action = Action::Retry;
            }
        }
        if lost {
            return Input::None;
        }
        match action {
            Action::Back => Input::Exit(Cmd::Back),
            Action::Retry => Input::Exit(Cmd::Retry),
            Action::Resume => Input::Resume,
            Action::Pause => Input::Pause,
            Action::ReplaySeek(t) => Input::Seek(t.clamp(-1500., end.max(0.)), paused),
            Action::ReplayStep(forward) => {
                audio.pause();
                step(forward).map_or(Input::Pause, |t| Input::Seek(t, true))
            }
            Action::ReplaySpeed(rate) => {
                audio.set_speed(((rate * 100.).round() / 100.) as f32);
                Input::None
            }
            _ => Input::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, RawInput};
    #[test]
    fn replay_steps_skip_chords_and_keep_submillisecond_times() {
        let events = [5.125, 7.25, 7.25, 9.875];
        let step = |now, forward| adjacent(&events, now, forward, |&t| t);
        assert_eq!(step(7.25, false), Some(5.125));
        assert_eq!(step(7.25, true), Some(9.875));
        assert_eq!(step(7.249, true), Some(7.25));
        assert_eq!(step(5.125, false), None);
        assert_eq!(step(9.875, true), None);
    }

    #[test]
    fn native_controls_preserve_lane_keys_and_separate_replay_speed() {
        let mut settings = Settings {
            show_replay_settings: false,
            ..Default::default()
        };
        let mut audio = Audio::default();
        audio.start_silent(false);
        let mut controls = Controls::default();
        let ctx = Context::default();
        let run =
            |key, replay, controls: &mut Controls, audio: &mut Audio, settings: &mut Settings| {
                let input = RawInput {
                    focused: true,
                    events: [true, false]
                        .into_iter()
                        .map(|pressed| Event::Key {
                            key,
                            physical_key: Some(key),
                            pressed,
                            repeat: false,
                            modifiers: Default::default(),
                        })
                        .collect(),
                    ..Default::default()
                };
                let mut action = Input::None;
                let _ = ctx.run(input, |ctx| {
                    action = controls.input(
                        ctx,
                        audio,
                        settings,
                        Session {
                            mode: Ruleset::Mania,
                            replay,
                            paused: false,
                            position: 1200.,
                            first: 0.,
                            end: 9000.,
                            accuracy: 98.,
                            keys: &[82, 32],
                            dir: Path::new("."),
                        },
                        |_| Some(1599.125),
                    );
                });
                action
            };
        for key in [Key::R, Key::Space] {
            assert!(matches!(
                run(key, false, &mut controls, &mut audio, &mut settings),
                Input::None
            ));
        }
        assert!(matches!(
            run(Key::Escape, false, &mut controls, &mut audio, &mut settings),
            Input::Pause
        ));
        settings.hold_to_pause = true;
        assert!(matches!(
            run(Key::Escape, false, &mut controls, &mut audio, &mut settings),
            Input::None
        ));
        run(Key::ArrowUp, true, &mut controls, &mut audio, &mut settings);
        assert_eq!(audio.speed(), 1.1);
        assert!(matches!(
            run(Key::Period, true, &mut controls, &mut audio, &mut settings),
            Input::Seek(1599.125, true)
        ));
        assert!(matches!(
            run(Key::Escape, true, &mut controls, &mut audio, &mut settings),
            Input::Exit(Cmd::Back)
        ));
    }
}
