//! What changes the volumes: the wheel with Alt, or alone where nothing scrolls,
//! the shortcuts and the top bar. Preserve Ctrl+wheel and AltGr for the UI.
use super::{atomic, settings, App, Audio, Context, Screen};
use egui::{Event, Id, MouseWheelUnit};
use ritsu_client::{Turn, VolumePanel, Volumes, Wheel};
use ritsu_contracts::volume::{Meter, Mutes};
use ritsu_framework::{
    ui::cue::{self, Cue, Said},
    Duck, Levels, Scene,
};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// Below this, the music of a map cannot be heard.
const TOO_LOW: f32 = 0.01;

fn id() -> Id {
    Id::new("ritsu.volume.turns")
}
pub(super) fn capture(ctx: &Context, input: &mut egui::RawInput) {
    if !input.focused {
        return;
    }
    let mut turns = Vec::new();
    let alone = ritsu_client::wheel_sets_volume(ctx);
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
            || !(m.alt || alone.is_some())
            || !delta.y.is_finite()
            || delta.y == 0.
        {
            return true;
        }
        let (amount, precise) = match unit {
            MouseWheelUnit::Point => (delta.y / 40., true),
            MouseWheelUnit::Line => (delta.y, delta.y.abs() < 1.),
            MouseWheelUnit::Page => (delta.y * 5., false),
        };
        turns.push(Turn { amount, precise });
        false
    });
    if !turns.is_empty() {
        let master = alone == Some(Wheel::Master);
        ctx.data_mut(|d| d.insert_temp(id(), (turns, master)));
    }
}

fn volumes(s: &ritsu_contracts::Settings) -> Volumes {
    Meter::ALL.map(|meter| s.volume(meter))
}
fn store(s: &mut ritsu_contracts::Settings, volumes: Volumes) {
    for (meter, value) in Meter::ALL.into_iter().zip(volumes) {
        *s.volume_mut(meter) = value;
    }
}

#[derive(Default)]
pub(super) struct Volume {
    pub panel: VolumePanel,
    changed: Option<Instant>,
    pending: Option<(PathBuf, Volumes)>,
    /// What the audio device knows.
    sent: Option<(Levels, Mutes)>,
    /// The player was told that nothing can be heard. Once is enough.
    warned: bool,
    found_nothing: bool,
    /// Pages, panels and the launch of a map, as last seen.
    open: Option<(u8, u8, bool)>,
    /// Said before the sounds were made: Ritsu opens faster than that.
    early: Option<Said>,
}
impl Volume {
    fn flush(&mut self) -> Result<(), String> {
        let Some((dir, volumes)) = self.pending.take() else {
            return Ok(());
        };
        // Preserve any other settings changed while the wheel was moving.
        let mut current = settings::load(&dir)?;
        store(&mut current, volumes);
        atomic(
            &dir.join("settings.json"),
            &serde_json::to_vec_pretty(&current).map_err(|e| e.to_string())?,
        )
    }
}
impl Drop for Volume {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}
impl App {
    fn native_game(&self) -> bool {
        self.practice.as_ref().is_some_and(|s| s.in_game())
            || self.catch.as_ref().is_some_and(|s| s.in_game())
            || self.mania.as_ref().is_some_and(|s| s.in_game())
    }

    /// The results of a mode, which its game still holds.
    fn native_ended(&mut self) -> bool {
        self.practice.as_mut().and_then(|s| s.results()).is_some()
            || self.catch.as_mut().and_then(|s| s.results()).is_some()
            || self.mania.as_mut().and_then(|s| s.results()).is_some()
    }

    /// Before the screen.
    pub(super) fn volume_frame(&mut self, ctx: &Context, audio: &Arc<Mutex<Audio>>) {
        let now = ctx.input(|i| i.time);
        if self.native_game()
            && !self.settings.disable_gameplay_volume_wheel
            && !self.ui.settings_open()
        {
            ritsu_client::let_wheel_set_volume(ctx, Wheel::Volume);
        }
        let mut new = volumes(&self.settings);
        if ctx.memory(|m| m.focused().is_none() && !m.any_popup_open()) {
            self.volume.panel.keys(ctx, &mut new);
        }
        if let Some((turns, master)) = ctx.data_mut(|d| d.remove_temp::<(Vec<Turn>, bool)>(id())) {
            for turn in turns {
                if master {
                    self.volume.panel.select(Meter::Master);
                }
                self.volume.panel.turn(&mut new, turn, now);
            }
        }
        match self.ui.take_volume() {
            Some(ritsu_client::Volume::Set(value)) => {
                self.volume.panel.reveal(now);
                self.volume.panel.select(Meter::Master);
                new[0] = value.clamp(0., 1.);
            }
            Some(ritsu_client::Volume::Mute) => self.volume.panel.mute(Meter::Master, now),
            Some(ritsu_client::Volume::Restore) => {
                // Halfway only, so nobody is surprised by a loud song.
                for meter in [Meter::Master, Meter::Music] {
                    self.volume.panel.mutes[meter as usize] = false;
                    new[meter as usize] = new[meter as usize].max(0.5);
                }
                self.volume.panel.reveal(now);
            }
            None => {}
        }
        self.set_volumes(new);
        self.send_volumes(audio);
        if self.volume.pending.is_some()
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

    /// After the screen, which may use the same keys for its own controls.
    pub(super) fn volume_after(&mut self, ctx: &Context, audio: &Arc<Mutex<Audio>>) {
        let mut new = volumes(&self.settings);
        self.volume.panel.keys(ctx, &mut new);
        self.volume.panel.show(ctx, &mut new);
        self.set_volumes(new);
        self.send_volumes(audio);
        let ticks = self.volume.panel.take_ticks();
        if let Some(level) = ticks.last() {
            cue::tick(ctx, *level);
        }
        let mut said = self.cues(ctx);
        if Audio::can_say() {
            said.extend(self.volume.early.take());
        } else {
            let welcome = said.iter().find(|said| said.cue == Cue::Welcome);
            self.volume.early = self.volume.early.or(welcome.copied());
            if self.volume.early.is_some() {
                ctx.request_repaint();
            }
        }
        if !said.is_empty() {
            let mut audio = audio.lock().unwrap();
            said.into_iter().for_each(|said| audio.say(said));
        }
    }

    /// The sounds of the interface. A play is only heard through its own.
    fn cues(&mut self, ctx: &Context) -> Vec<Said> {
        let bit = |open, place: u8| u8::from(open) << place;
        let game = self.practice.is_some() || self.catch.is_some() || self.mania.is_some();
        let pages = bit(self.workshop.is_some(), 0) | bit(self.editor.is_some(), 1) | bit(game, 2);
        let panels =
            bit(self.finds(), 0) | bit(self.sessions.open(), 1) | bit(self.analysis.is_some(), 2);
        let launch = self.launch.is_some();
        let now = (pages, panels, launch);
        if let Some(was) = self.volume.open.replace(now) {
            ritsu_client::moved(ctx, was.0, pages, [Cue::ScreenIn, Cue::Back]);
            ritsu_client::moved(ctx, was.1, panels, [Cue::PanelIn, Cue::PanelOut]);
            if was.2 && !launch && self.screen == Screen::Select {
                cue::play(ctx, Cue::Back);
            }
        }
        let testing = self.playtest.as_ref().map(|test| test.app.screen);
        let plays = testing.unwrap_or(self.screen) == Screen::Playing && self.playback.is_none();
        let quiet =
            (plays || self.native_game() && !self.native_ended()) && !self.ui.settings_open();
        let mut said = cue::take(ctx);
        said.retain(|said| !quiet || said.cue == Cue::Tick);
        said
    }

    fn set_volumes(&mut self, new: Volumes) {
        if new == volumes(&self.settings) {
            return;
        }
        store(&mut self.settings, new);
        self.ui.sync_volumes(new);
        if let Some(launch) = self.launch.as_mut() {
            store(launch.draft(), new);
        }
        if let Some(test) = self.playtest.as_mut() {
            store(&mut test.app.settings, new);
        }
        self.volume.changed = Some(Instant::now());
        self.volume.pending = Some((self.lib.dir.clone(), new));
    }

    /// With the settings open, the volumes being chosen are heard at once.
    fn send_volumes(&mut self, audio: &Arc<Mutex<Audio>>) {
        let mutes = self.volume.panel.mutes;
        self.ui.set_muted(mutes[Meter::Master as usize]);
        let heard = self.ui.draft_settings().unwrap_or(&self.settings);
        let sent = Some((Levels::from(heard), mutes));
        if self.volume.sent != sent {
            let mut audio = audio.lock().unwrap();
            audio.set_levels(Levels::from(heard));
            audio.set_mutes(mutes);
            self.volume.sent = sent;
        }
    }

    /// What the screens do to the music, from osu!: muffled while a map loads or
    /// a dialog waits, and for a moment when a search finds nothing.
    pub(super) fn shape_music(&mut self, audio: &mut Audio) {
        audio.set_scene(match &self.launch {
            Some(launch) if launch.leaving() => Scene::Leaving,
            Some(_) => Scene::Loading,
            None => Scene::Plain,
        });
        let asks = self.screen == Screen::Select && (self.ui.asks() || self.sessions.open());
        audio.hold_duck("dialog", asks.then_some(Duck::DIALOG));
        let nothing = self.screen == Screen::Select && self.ui.finds_nothing();
        if nothing && !std::mem::replace(&mut self.volume.found_nothing, nothing) {
            audio.duck_for("nothing", Duck::NOTHING, Duration::from_millis(400));
        }
        self.volume.found_nothing = nothing;
    }

    /// Says it once when a map starts and its music cannot be heard.
    pub(super) fn warn_silence(&mut self) {
        let mutes = self.volume.panel.mutes;
        let silent = mutes[Meter::Master as usize]
            || mutes[Meter::Music as usize]
            || self.settings.master * self.settings.music <= TOO_LOW;
        if silent && !std::mem::replace(&mut self.volume.warned, true) {
            self.ui.warn_silence();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Key, Modifiers};

    struct Player {
        app: App,
        ctx: Context,
        audio: Arc<Mutex<Audio>>,
        time: f64,
        _dir: tempfile::TempDir,
    }
    impl Player {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let mut app = App::new(dir.path().into(), None).unwrap();
            store(&mut app.settings, [0.5; 4]);
            Self {
                app,
                ctx: Context::default(),
                audio: Arc::default(),
                time: 0.,
                _dir: dir,
            }
        }
        fn input(&mut self, events: Vec<Event>) -> egui::RawInput {
            self.time += 0.02;
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280., 720.),
                )),
                time: Some(self.time),
                modifiers: events
                    .iter()
                    .find_map(|e| match e {
                        Event::Key { modifiers, .. } => Some(*modifiers),
                        _ => None,
                    })
                    .unwrap_or_default(),
                events,
                ..Default::default()
            }
        }
        /// Everything of a frame but the drawing of the screen, unless asked.
        fn frame(&mut self, events: Vec<Event>, draw: bool, focus: bool) -> egui::RawInput {
            let mut raw = self.input(events);
            capture(&self.ctx, &mut raw);
            let kept = raw.clone();
            let ctx = self.ctx.clone();
            let _ = ctx.run(raw, |ctx| {
                if focus {
                    ctx.memory_mut(|m| m.request_focus(Id::new("list")));
                }
                self.app.volume_frame(ctx, &self.audio);
                if draw {
                    self.app.draw(ctx);
                }
                if focus {
                    ctx.input_mut(|i| i.consume_key(Modifiers::ALT, Key::ArrowUp));
                }
                self.app.volume_after(ctx, &self.audio);
            });
            kept
        }
        fn wheel(&mut self, modifiers: Modifiers) -> usize {
            let event = Event::MouseWheel {
                unit: MouseWheelUnit::Line,
                delta: egui::vec2(0., 1.),
                modifiers,
            };
            self.frame(vec![event], true, false).events.len()
        }
        fn key(&mut self, key: Key, modifiers: Modifiers, focus: bool) {
            for pressed in [true, false] {
                let event = Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers,
                };
                self.frame(vec![event], false, focus && pressed);
            }
        }
        fn master(&self) -> f32 {
            self.app.settings.master
        }
        /// What a frame of the whole game says.
        fn cues(&mut self, events: Vec<Event>) -> Vec<Cue> {
            let raw = self.input(events);
            let ctx = self.ctx.clone();
            let mut said = vec![];
            let _ = ctx.run(raw, |ctx| {
                self.app.volume_frame(ctx, &self.audio);
                self.app.draw(ctx);
                said = self.app.cues(ctx);
            });
            said.into_iter().map(|said| said.cue).collect()
        }
        fn click(&mut self, x: f32, y: f32) -> Vec<Cue> {
            let pos = egui::pos2(x, y);
            let button = |pressed| Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.cues(vec![Event::PointerMoved(pos)]);
            self.cues(vec![]);
            [button(true), button(false)]
                .into_iter()
                .flat_map(|event| self.cues(vec![event]))
                .filter(|cue| *cue != Cue::Tap)
                .collect()
        }
    }

    #[test]
    fn only_alt_wheel_controls_volume_and_ctrl_is_untouched() {
        let ctx = Context::default();
        let mut raw = egui::RawInput::default();
        for modifiers in [
            Modifiers::CTRL,
            Modifiers::ALT,
            Modifiers::ALT,
            Modifiers::ALT | Modifiers::SHIFT,
            Modifiers::NONE,
            Modifiers::CTRL | Modifiers::ALT,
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
            matches!(raw.events[0], Event::MouseWheel { modifiers, .. } if modifiers == Modifiers::CTRL)
        );
        let (turns, master) = ctx
            .data_mut(|d| d.remove_temp::<(Vec<Turn>, bool)>(id()))
            .unwrap();
        let down = Turn {
            amount: -1.,
            precise: false,
        };
        assert_eq!((turns, master), (vec![down; 2], false));
    }

    #[test]
    fn keys_change_the_volumes_and_they_are_saved() {
        let mut p = Player::new();
        let alt = Modifiers::ALT;
        p.key(Key::ArrowUp, alt, false);
        assert_eq!(p.master(), 0.5, "the first one only shows the meters");
        p.key(Key::ArrowUp, alt, false);
        assert_eq!(p.master(), 0.51);
        // A focused control sees the key first.
        p.key(Key::ArrowUp, alt, true);
        assert_eq!(p.master(), 0.51);
        p.key(Key::ArrowRight, alt, false);
        p.key(Key::ArrowDown, alt, false);
        assert!(p.app.settings.music < 0.5);
        p.key(Key::F4, Modifiers::CTRL, false);
        assert!(p.app.volume.panel.mutes[0]);

        p.app.volume.changed = Some(Instant::now() - Duration::from_secs(1));
        p.frame(vec![], false, false);
        let saved = settings::load(&p.app.lib.dir).unwrap();
        assert_eq!(volumes(&saved), volumes(&p.app.settings));
    }

    #[test]
    fn the_wheel_alone_works_where_nothing_scrolls() {
        let mut p = Player::new();
        p.app.ui.home();
        p.frame(vec![], true, false);
        assert_eq!(p.wheel(Modifiers::NONE), 0);
        p.wheel(Modifiers::NONE);
        assert!(p.master() > 0.5);
        // In Song Select, the beatmaps and the scores keep their wheel.
        p.app.ui.reveal_map();
        for (x, y, left) in [(1100., 400., 1), (300., 400., 1), (300., 100., 0)] {
            let over = Event::PointerMoved(egui::pos2(x, y));
            p.frame(vec![over], true, false);
            p.frame(vec![], true, false);
            assert_eq!(p.wheel(Modifiers::NONE), left, "{x} {y}");
        }
    }

    #[test]
    fn a_play_keeps_the_wheel_only_if_asked_and_never_with_alt() {
        let mut p = Player::new();
        let chart = ritsu_core::Chart::load(&p.app.lib.source(0).unwrap()).unwrap();
        p.app.game = super::super::Game::prepared(&chart);
        p.app.chart = Some(chart.into());
        for (screen, blocked, taken) in [
            (Screen::Playing, false, true),
            (Screen::Playing, true, false),
            (Screen::Paused, true, true),
        ] {
            p.app.screen = screen;
            p.app.settings.disable_gameplay_volume_wheel = blocked;
            for _ in 0..3 {
                p.frame(vec![], true, false);
            }
            assert_eq!(p.wheel(Modifiers::NONE) == 0, taken);
            assert_eq!(p.wheel(Modifiers::ALT), 0);
        }
    }

    #[test]
    fn what_opens_and_closes_is_heard_whatever_opened_it() {
        let mut p = Player::new();
        p.app.ui.reveal_map();
        p.cues(vec![]);
        assert_eq!(p.cues(vec![]), []);
        let settings = p.app.settings.clone();
        p.app.ui.open_settings(&settings);
        assert_eq!(p.cues(vec![]), [Cue::PanelIn]);
        assert_eq!(p.cues(vec![]), []);
        p.app.ui.home();
        assert!(p.cues(vec![]).contains(&Cue::Back));
    }

    #[test]
    fn the_menu_of_the_profile_sounds_like_a_menu_only() {
        let mut p = Player::new();
        p.app.ui.reveal_map();
        p.cues(vec![]);
        p.cues(vec![]);
        ritsu_client::open_profiles(&p.ctx);
        let mut heard = p.cues(vec![]);
        heard.extend(p.cues(vec![]));
        assert_eq!(heard, [Cue::Open]);
    }

    #[test]
    fn each_mode_has_its_own_sound() {
        let mut p = Player::new();
        p.app.ui.reveal_map();
        for _ in 0..3 {
            p.cues(vec![]);
        }
        p.app
            .ui
            .select_ruleset(ritsu_contracts::profiles::Ruleset::Taiko, 0, &[]);
        assert_eq!(p.cues(vec![]), [Cue::Taiko]);
    }

    #[test]
    fn a_play_hears_only_its_own_sounds() {
        let mut p = Player::new();
        let chart = ritsu_core::Chart::load(&p.app.lib.source(0).unwrap()).unwrap();
        p.app.game = super::super::Game::prepared(&chart);
        p.app.chart = Some(chart.into());
        p.app.screen = Screen::Playing;
        p.cues(vec![]);
        assert_eq!(p.click(600., 400.), []);
        assert_eq!(p.wheel(Modifiers::ALT), 0);
        p.wheel(Modifiers::ALT);
        cue::tick(&p.ctx, 0.5);
        assert_eq!(p.cues(vec![]), [Cue::Tick]);
        p.app.screen = Screen::Paused;
        cue::play(&p.ctx, Cue::Press);
        assert!(p.cues(vec![]).contains(&Cue::Press));
    }

    #[test]
    fn the_end_of_a_play_is_heard_in_every_mode() {
        use ritsu_contracts::{profiles::Ruleset, Action};
        let worth = |cues: Vec<Cue>| {
            let ends = [Cue::Perfect, Cue::Great, Cue::Fair, Cue::Poor];
            cues.into_iter().filter(|cue| ends.contains(cue)).count()
        };
        let mut p = Player::new();
        p.cues(vec![]);
        let chart = ritsu_core::Chart::load(&p.app.lib.source(0).unwrap()).unwrap();
        p.app.game = super::super::Game::prepared(&chart);
        p.app.chart = Some(chart.into());
        p.app.screen = Screen::Results;
        assert_eq!(worth(p.cues(vec![])), 1);
        assert_eq!(worth(p.cues(vec![])), 0);

        // The other modes draw their results themselves.
        let whole = |p: &mut Player| {
            let raw = p.input(vec![]);
            let ctx = p.ctx.clone();
            let mut said = vec![];
            let _ = ctx.run(raw, |ctx| {
                p.app.frame(ctx, &mut p.audio.lock().unwrap());
                said = p.app.cues(ctx);
            });
            said.into_iter().map(|said| said.cue).collect::<Vec<_>>()
        };
        let mut p = Player::new();
        p.app.switch_mode(Ruleset::Taiko).unwrap();
        let start = Instant::now();
        while p.app.browser_library().maps.is_empty() {
            p.app.tick_mode_index().unwrap();
            assert!(start.elapsed() < Duration::from_secs(30));
            std::thread::sleep(Duration::from_millis(5));
        }
        let audio = p.audio.clone();
        let mut audio = audio.lock().unwrap();
        p.app.mode_action(Action::Play, &mut audio).unwrap();
        audio.start_silent(false);
        drop(audio);
        let start = Instant::now();
        while !p.app.native_game() {
            whole(&mut p);
            assert!(start.elapsed() < Duration::from_secs(30));
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!p.app.native_ended());
        cue::play(&p.ctx, Cue::Press);
        assert_eq!(whole(&mut p), [], "a play is only heard through its own");
        p.audio.lock().unwrap().seek_with_lead_in(600000.);
        let start = Instant::now();
        let mut heard = 0;
        while !p.app.native_ended() {
            heard += worth(whole(&mut p));
            assert!(start.elapsed() < Duration::from_secs(30));
        }
        for _ in 0..3 {
            heard += worth(whole(&mut p));
        }
        assert_eq!(heard, 1);
    }

    #[test]
    fn the_song_is_muffled_from_the_launch_to_the_play() {
        let mut p = Player::new();
        let mut audio = Audio::default();
        p.app
            .command(ritsu_contracts::Action::Play, &mut audio)
            .unwrap();
        p.app.shape_music(&mut audio);
        assert_eq!(audio.scene(), Scene::Loading);
        p.app.launch.as_mut().unwrap().leave_now();
        p.app.shape_music(&mut audio);
        assert_eq!(audio.scene(), Scene::Leaving);
        p.app
            .command(ritsu_contracts::Action::Back, &mut audio)
            .unwrap();
        p.app.shape_music(&mut audio);
        assert_eq!(audio.scene(), Scene::Plain);
    }

    #[test]
    fn a_silent_map_is_announced_once_and_the_sound_comes_back() {
        let mut p = Player::new();
        p.app.warn_silence();
        assert_eq!(p.app.ui.unread(), 0);
        store(&mut p.app.settings, [0.3, 0.02, 1., 1.]);
        p.app.volume.panel.mutes[1] = true;
        p.app.warn_silence();
        p.app.warn_silence();
        assert_eq!(p.app.ui.unread(), 1);
        p.app.ui.restore_volume();
        p.frame(vec![], false, false);
        assert_eq!(volumes(&p.app.settings), [0.5, 0.5, 1., 1.]);
        assert_eq!(p.app.volume.panel.mutes, [false; 4]);
    }

    #[test]
    fn volumes_preserve_other_saved_preferences_on_close() {
        let dir = tempfile::tempdir().unwrap();
        let s = ritsu_contracts::Settings {
            dim: 0.37,
            ..Default::default()
        };
        atomic(
            &dir.path().join("settings.json"),
            &serde_json::to_vec(&s).unwrap(),
        )
        .unwrap();
        let mut w = Volume::default();
        w.pending = Some((dir.path().to_owned(), [0.42, 0.1, 0.2, 0.3]));
        drop(w);
        let saved = settings::load(dir.path()).unwrap();
        assert_eq!((volumes(&saved), saved.dim), ([0.42, 0.1, 0.2, 0.3], 0.37));
    }

    #[test]
    fn a_new_profile_starts_like_the_other_client_and_old_files_keep_their_volume() {
        let dir = tempfile::tempdir().unwrap();
        let new = settings::load(dir.path()).unwrap();
        assert_eq!((volumes(&new), new.inactive_master), ([0.6; 4], 0.25));
        // Written before these settings existed, when everything was at full.
        std::fs::write(dir.path().join("settings.json"), br#"{"master":0.16}"#).unwrap();
        let old = settings::load(dir.path()).unwrap();
        assert_eq!(
            (volumes(&old), old.inactive_master),
            ([0.16, 1., 1., 1.], 1.)
        );
    }
}
