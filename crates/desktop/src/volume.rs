//! Alt+wheel and Alt+arrows control master volume, and the wheel alone over the
//! main menu or the music button. The top bar asks for the rest.
//! Preserve Ctrl+wheel and AltGr for the UI.
use super::{atomic, settings, App, Audio, Context};
use egui::{Event, Id, MouseWheelUnit};
use ritsu_client::shortcuts::{consume, repeat, Command as Cmd};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

fn id() -> Id {
    Id::new("ritsu.master.wheel")
}
pub(super) fn capture(ctx: &Context, input: &mut egui::RawInput) {
    if !input.focused {
        return;
    }
    let mut steps = Vec::new();
    let menu = ritsu_client::wheel_sets_volume(ctx);
    input.events.retain(|e| {
        let Event::MouseWheel {
            unit,
            delta,
            modifiers: m,
        } = e
        else {
            return true;
        };
        if m.shift
            || m.mac_cmd
            || m.ctrl
            || !(m.alt || menu)
            || !delta.y.is_finite()
            || delta.y == 0.
        {
            return true;
        }
        steps.push(match unit {
            MouseWheelUnit::Point => delta.y / 40.,
            MouseWheelUnit::Line => delta.y,
            MouseWheelUnit::Page => delta.y * 5.,
        });
        false
    });
    if !steps.is_empty() {
        ctx.data_mut(|d| d.insert_temp(id(), steps));
    }
}

#[derive(Default)]
pub(super) struct Wheel {
    last: Option<Instant>,
    /// Last change that the player should see in numbers.
    told: Option<Instant>,
    /// Asked for by keys since the last frame.
    keys: f32,
    muted: bool,
    changed: Option<Instant>,
    factor: f32,
    pending: Option<(PathBuf, f32)>,
}
impl Wheel {
    fn adjust(&mut self, mut value: f32, steps: Vec<f32>, now: Instant) -> f32 {
        for step in steps {
            if self
                .last
                .is_none_or(|t| now.duration_since(t) >= Duration::from_millis(150))
            {
                self.factor = 1.;
            }
            value = (value + step * self.factor * 0.01).clamp(0., 1.);
            self.factor = (self.factor * 1.8).min(5.);
            self.last = Some(now);
        }
        value
    }
    fn flush(&mut self) -> Result<(), String> {
        let Some((dir, value)) = self.pending.take() else {
            return Ok(());
        };
        // Preserve any other settings changed while the wheel was moving.
        let mut current = settings::load(&dir)?;
        current.master = value;
        atomic(
            &dir.join("settings.json"),
            &serde_json::to_vec_pretty(&current).map_err(|e| e.to_string())?,
        )
    }
    fn keys(&mut self, ctx: &Context) {
        for (cmd, step) in [(Cmd::VolumeUp, 0.05), (Cmd::VolumeDown, -0.05)] {
            if repeat(ctx, cmd) {
                self.keys += step;
            }
        }
        if consume(ctx, Cmd::Mute) {
            self.muted = !self.muted;
            self.told = Some(Instant::now());
        }
    }
    /// After the screen, which may use the same keys for its own controls.
    pub(super) fn after(&mut self, ctx: &Context, value: f32) {
        self.keys(ctx);
        if self.keys != 0. {
            ctx.request_repaint();
        }
        if let Some(told) = self.told {
            let age = told.elapsed().as_secs_f32();
            ritsu_client::volume_bubble(ctx, value, self.muted, age);
        }
    }
}
impl Drop for Wheel {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}
impl App {
    pub(super) fn volume_frame(&mut self, ctx: &Context, audio: &Arc<Mutex<Audio>>) {
        let steps = ctx.data_mut(|d| d.remove_temp::<Vec<f32>>(id()));
        let blocked = self.settings.disable_gameplay_volume_wheel
            && (self.screen == super::Screen::Playing
                || self.practice.as_ref().is_some_and(|s| s.in_game())
                || self.catch.as_ref().is_some_and(|s| s.in_game())
                || self.mania.as_ref().is_some_and(|s| s.in_game()));
        if ctx.memory(|m| m.focused().is_none() && !m.any_popup_open()) {
            self.volume.keys(ctx);
        }
        let now = Instant::now();
        let mut value = self.settings.master;
        if let Some(steps) = steps.filter(|_| !blocked) {
            value = self.volume.adjust(value, steps, now);
            self.volume.told = Some(now);
        }
        let keys = std::mem::take(&mut self.volume.keys);
        if keys != 0. {
            value = ((value + keys).clamp(0., 1.) * 100.).round() / 100.;
            self.volume.told = Some(now);
        }
        match self.ui.take_volume() {
            Some(ritsu_client::Volume::Set(new)) => value = new.clamp(0., 1.),
            Some(ritsu_client::Volume::Mute) => self.volume.muted = !self.volume.muted,
            None => {}
        }
        self.ui.set_muted(self.volume.muted);
        audio.lock().unwrap().set_muted(self.volume.muted);
        if value != self.settings.master {
            self.volume.changed = Some(now);
            self.settings.master = value;
            self.ui.sync_master(value);
            if let Some(launch) = self.launch.as_mut() {
                launch.sync_master(value);
            }
            if let Some(test) = self.playtest.as_mut() {
                test.app.settings.master = value;
            }
            audio.lock().unwrap().set_master(
                value,
                self.settings.inactive_master,
                self.settings.preview_volume,
            );
            self.volume.pending = Some((self.lib.dir.clone(), value));
        } else if self.volume.pending.is_some()
            && self
                .volume
                .changed
                .is_some_and(|t| t.elapsed() > Duration::from_millis(350))
        {
            if let Err(e) = self.volume.flush() {
                self.ui.warn(format!("Could not save volume · {e}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gameplay_volume_lock_discards_steps_without_delaying_them() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let ctx = Context::default();
        let audio = Arc::new(Mutex::new(Audio::default()));
        app.settings.master = 0.5;
        app.settings.disable_gameplay_volume_wheel = true;
        app.screen = super::super::Screen::Playing;
        ctx.data_mut(|d| d.insert_temp(id(), vec![1.0f32]));
        app.volume_frame(&ctx, &audio);
        app.screen = super::super::Screen::Select;
        app.volume_frame(&ctx, &audio);
        assert_eq!(app.settings.master, 0.5);
        ctx.data_mut(|d| d.insert_temp(id(), vec![1.0f32]));
        app.volume_frame(&ctx, &audio);
        assert!(app.settings.master > 0.5);
    }
    #[test]
    fn only_alt_wheel_controls_volume_and_ctrl_is_untouched() {
        let ctx = Context::default();
        let mut raw = egui::RawInput::default();
        for modifiers in [
            egui::Modifiers::CTRL,
            egui::Modifiers::ALT,
            egui::Modifiers::ALT,
            egui::Modifiers::ALT | egui::Modifiers::SHIFT,
            egui::Modifiers::NONE,
            egui::Modifiers::CTRL | egui::Modifiers::ALT,
        ] {
            raw.events.push(Event::MouseWheel {
                unit: MouseWheelUnit::Line,
                delta: egui::vec2(0., -1.),
                modifiers,
            });
        }
        capture(&ctx, &mut raw);
        assert_eq!(raw.events.len(), 4);
        assert!(
            matches!(raw.events[0],Event::MouseWheel{modifiers,..} if modifiers==egui::Modifiers::CTRL)
        );
        let steps = ctx.data_mut(|d| d.remove_temp::<Vec<f32>>(id())).unwrap();
        let mut w = Wheel::default();
        let now = Instant::now();
        let v = w.adjust(1., steps, now);
        assert!((v - 0.972).abs() < 0.0001);
        assert!((w.adjust(v, vec![1.], now + Duration::from_millis(151)) - 0.982).abs() < 0.0001);
        assert_eq!(w.adjust(v, vec![100.], now + Duration::from_secs(1)), 1.);
    }
    #[test]
    fn keys_change_the_volume_and_the_bar_can_mute() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let ctx = Context::default();
        let audio = Arc::new(Mutex::new(Audio::default()));
        app.settings.master = 0.5;
        let press = |app: &mut App, key, modifiers, focus: bool| {
            let raw = egui::RawInput {
                modifiers,
                events: vec![Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers,
                }],
                ..Default::default()
            };
            let mut seen = false;
            let _ = ctx.run(raw, |ctx| {
                if focus {
                    ctx.memory_mut(|m| m.request_focus(Id::new("list")));
                }
                app.volume_frame(ctx, &audio);
                seen = ctx.input(|i| i.key_pressed(key));
                if focus {
                    ctx.input_mut(|i| i.consume_key(modifiers, key));
                }
                app.volume.after(ctx, app.settings.master);
            });
            seen
        };
        let alt = egui::Modifiers::ALT;
        assert!(!press(&mut app, egui::Key::ArrowUp, alt, false));
        assert_eq!(app.settings.master, 0.55);
        // Held down, it goes on.
        assert!(!press(&mut app, egui::Key::ArrowUp, alt, false));
        assert_eq!(app.settings.master, 0.6);
        press(&mut app, egui::Key::ArrowDown, alt, false);
        press(&mut app, egui::Key::ArrowDown, alt, false);
        assert_eq!(app.settings.master, 0.5);
        press(&mut app, egui::Key::F4, egui::Modifiers::CTRL, false);
        assert!(app.volume.muted);
        // A focused control sees the key first.
        assert!(press(&mut app, egui::Key::ArrowUp, alt, true));
        assert_eq!(app.settings.master, 0.5);

        app.volume.changed = Some(Instant::now() - Duration::from_secs(1));
        app.volume_frame(&ctx, &audio);
        let saved = settings::load(&app.lib.dir).unwrap();
        assert_eq!(saved.master, 0.5);
    }
    #[test]
    fn plain_wheel_over_the_main_menu_changes_the_volume() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        app.ui.home();
        let ctx = Context::default();
        let wheel = |ctx: &Context| {
            let mut raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280., 720.),
                )),
                ..Default::default()
            };
            raw.events.push(Event::MouseWheel {
                unit: MouseWheelUnit::Line,
                delta: egui::vec2(0., 1.),
                modifiers: egui::Modifiers::NONE,
            });
            capture(ctx, &mut raw);
            raw
        };
        for _ in 0..2 {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                app.draw(ctx);
            });
        }
        assert!(wheel(&ctx).events.is_empty());
        assert!(ctx.data_mut(|d| d.remove_temp::<Vec<f32>>(id())).is_some());
        // Lists keep their wheel everywhere else.
        app.ui.reveal_map();
        for _ in 0..2 {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                app.draw(ctx);
            });
        }
        assert_eq!(wheel(&ctx).events.len(), 1);
        assert!(ctx.data_mut(|d| d.remove_temp::<Vec<f32>>(id())).is_none());
    }
    #[test]
    fn master_preserves_other_saved_preferences_on_close() {
        let dir = tempfile::tempdir().unwrap();
        let s = ritsu_contracts::Settings {
            music: 0.37,
            ..Default::default()
        };
        atomic(
            &dir.path().join("settings.json"),
            &serde_json::to_vec(&s).unwrap(),
        )
        .unwrap();
        let w = Wheel {
            pending: Some((dir.path().to_owned(), 0.42)),
            ..Default::default()
        };
        drop(w);
        let saved = settings::load(dir.path()).unwrap();
        assert_eq!((saved.master, saved.music), (0.42, 0.37));
    }
}
