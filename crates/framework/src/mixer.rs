//! How loud everything is: the volumes and mutes of the player, the fade of an
//! inactive window, and what screens do to the music.
//! Values and curves follow osu! (ppy Pty Ltd, MIT) and Ritsu.
use ritsu_contracts::volume::{Meter, Mutes};
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering::Relaxed},
};
use std::time::{Duration, Instant};

/// What the settings say, from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levels {
    pub master: f32,
    /// Part of the master kept while another window is used.
    pub inactive: f32,
    pub music: f32,
    pub effects: f32,
    pub hitsounds: f32,
    pub preview: f32,
}
impl Default for Levels {
    fn default() -> Self {
        Self {
            master: 1.,
            inactive: 1.,
            music: 1.,
            effects: 1.,
            hitsounds: 1.,
            preview: 1.,
        }
    }
}
impl From<&ritsu_contracts::Settings> for Levels {
    fn from(s: &ritsu_contracts::Settings) -> Self {
        Self {
            master: s.master,
            inactive: s.inactive_master,
            music: s.music,
            effects: s.effects,
            hitsounds: s.hitsound_volume,
            preview: s.preview_volume,
        }
    }
}

/// What the screen does to the music.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scene {
    #[default]
    Plain,
    /// A map is about to start: the song goes on, muffled.
    Loading,
    /// The loading screen leaves, and the song fades out.
    Leaving,
}

/// Makes room for something else. Several can be held at once: the strongest wins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Duck {
    pub volume: f32,
    /// Hertz. Higher notes are taken away.
    pub cutoff: f32,
    pub fade: Duration,
    pub restore: Duration,
}
impl Duck {
    /// A dialog that waits for an answer.
    pub const DIALOG: Self = Self {
        volume: 1.,
        cutoff: 300.,
        fade: Duration::from_millis(100),
        restore: Duration::from_millis(100),
    };
    /// A search that finds nothing.
    pub const NOTHING: Self = Self {
        volume: 1.,
        cutoff: 500.,
        fade: Duration::from_millis(250),
        restore: Duration::from_millis(2000),
    };
    /// The sound of a mode that was chosen.
    pub const MODE: Self = Self {
        volume: 0.25,
        cutoff: 300.,
        fade: Duration::ZERO,
        restore: Duration::from_millis(500),
    };
}

/// Above every audible note: the filter does nothing.
pub(super) const OPEN: f32 = 22049.;
const LEAVE: Duration = Duration::from_millis(240);

/// Read by the audio thread while sounds play.
#[derive(Debug)]
pub(super) struct Bus {
    pub effects: Level,
    pub hitsounds: Level,
    /// Hitsounds that the mods of the play leave alone.
    pub metronome: Level,
    pub low: Level,
    pub high: Level,
}
#[derive(Debug)]
pub(super) struct Level(AtomicU32);
impl Level {
    fn new(value: f32) -> Self {
        Self(AtomicU32::new(value.to_bits()))
    }
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Relaxed))
    }
    fn set(&self, value: f32) {
        self.0.store(value.to_bits(), Relaxed);
    }
}

#[derive(Clone, Copy)]
struct Ramp {
    from: f32,
    to: f32,
    start: Option<Instant>,
    duration: Duration,
    ease: fn(f32) -> f32,
    value: f32,
}
impl Ramp {
    fn new(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            start: None,
            duration: Duration::ZERO,
            ease: linear,
            value,
        }
    }
    /// From where it is now.
    fn go(&mut self, now: Instant, to: f32, duration: Duration, ease: fn(f32) -> f32) {
        *self = Self {
            from: self.value,
            to,
            start: Some(now),
            duration,
            ease,
            value: self.value,
        };
    }
    fn tick(&mut self, now: Instant) {
        let Some(start) = self.start else { return };
        let spent = now.saturating_duration_since(start);
        if spent >= self.duration {
            self.value = self.to;
            self.start = None;
        } else {
            let t = spent.as_secs_f32() / self.duration.as_secs_f32();
            self.value = self.from + (self.to - self.from) * (self.ease)(t);
        }
    }
}
fn linear(t: f32) -> f32 {
    t
}
fn in_quad(t: f32) -> f32 {
    t * t
}
fn out_quad(t: f32) -> f32 {
    t * (2. - t)
}
fn out_cubic(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}
pub(super) fn out_quint(t: f32) -> f32 {
    1. - (1. - t).powi(5)
}

struct Held {
    name: &'static str,
    duck: Duck,
    /// Let go by itself at this time.
    until: Option<Instant>,
}

pub(super) struct Mix {
    levels: Levels,
    mutes: Mutes,
    /// Music and hitsounds, from the mods of the play.
    mods: [f32; 2],
    focused: bool,
    focus: Ramp,
    ducks: Vec<Held>,
    duck_volume: Ramp,
    duck_low: Ramp,
    scene: Scene,
    scene_volume: Ramp,
    scene_low: Ramp,
    scene_high: Ramp,
    /// How far the music slowed down after a failure.
    failing: Option<f32>,
    pub bus: Arc<Bus>,
}
impl Default for Mix {
    fn default() -> Self {
        Self {
            levels: Levels::default(),
            mutes: Mutes::default(),
            mods: [1.; 2],
            focused: true,
            focus: Ramp::new(1.),
            ducks: Vec::new(),
            duck_volume: Ramp::new(1.),
            duck_low: Ramp::new(OPEN),
            scene: Scene::Plain,
            scene_volume: Ramp::new(1.),
            scene_low: Ramp::new(OPEN),
            scene_high: Ramp::new(0.),
            failing: None,
            bus: Arc::new(Bus {
                effects: Level::new(1.),
                hitsounds: Level::new(1.),
                metronome: Level::new(1.),
                low: Level::new(OPEN),
                high: Level::new(0.),
            }),
        }
    }
}
impl Mix {
    pub fn set_levels(&mut self, levels: Levels) {
        let levels = Levels {
            master: gain(levels.master),
            inactive: gain(levels.inactive),
            music: gain(levels.music),
            effects: gain(levels.effects),
            hitsounds: gain(levels.hitsounds),
            preview: gain(levels.preview),
        };
        if !self.focused && self.levels.inactive != levels.inactive {
            self.focus = Ramp::new(levels.inactive);
        }
        self.levels = levels;
        self.publish();
    }
    pub fn set_mutes(&mut self, mutes: Mutes) {
        self.mutes = mutes;
        self.publish();
    }
    pub fn set_mods(&mut self, music: f32, effects: f32) {
        self.mods = [gain(music), gain(effects)];
        self.publish();
    }
    /// Four seconds to fade when the window is left, and back at once.
    pub fn set_focus(&mut self, focused: bool, now: Instant) -> bool {
        if self.focused == focused {
            return false;
        }
        self.focused = focused;
        let (to, ms) = if focused {
            (1., 400)
        } else {
            (self.levels.inactive, 4000)
        };
        self.focus.go(now, to, Duration::from_millis(ms), out_quint);
        true
    }

    pub fn set_scene(&mut self, scene: Scene, now: Instant) {
        if self.scene == scene {
            return;
        }
        self.scene = scene;
        match scene {
            Scene::Plain => {
                self.scene_volume = Ramp::new(1.);
                self.scene_low = Ramp::new(OPEN);
                self.scene_high = Ramp::new(0.);
            }
            Scene::Loading => {
                self.scene_volume = Ramp::new(1.);
                self.scene_low
                    .go(now, 1000., Duration::from_millis(650), out_quint);
                self.scene_high = Ramp::new(300.);
                self.scene_high
                    .go(now, 0., Duration::from_millis(1250), linear);
            }
            Scene::Leaving => {
                self.scene_volume.go(now, 0., LEAVE, out_cubic);
                self.scene_low.go(now, OPEN, LEAVE, linear);
                self.scene_high.go(now, 0., LEAVE, linear);
            }
        }
        self.publish();
    }

    pub fn scene(&self) -> Scene {
        self.scene
    }

    /// Holds a duck for as long as it is asked for, frame after frame.
    pub fn hold(&mut self, name: &'static str, duck: Option<Duck>, now: Instant) {
        let held = self.ducks.iter().position(|d| d.name == name);
        match (held, duck) {
            (None, Some(duck)) => self.duck(name, duck, None, now),
            (Some(at), None) => self.release(at, now),
            _ => {}
        }
    }
    /// Lets go by itself.
    pub fn duck_for(&mut self, name: &'static str, duck: Duck, time: Duration, now: Instant) {
        self.ducks.retain(|d| d.name != name);
        self.duck(name, duck, Some(now + time), now);
    }
    fn duck(&mut self, name: &'static str, duck: Duck, until: Option<Instant>, now: Instant) {
        // Strange when nothing else can be heard.
        if self.levels.effects == 0. {
            return;
        }
        self.ducks.push(Held { name, duck, until });
        self.apply_ducks(duck.fade, out_quad, now);
    }
    fn release(&mut self, at: usize, now: Instant) {
        let gone = self.ducks.remove(at);
        self.apply_ducks(gone.duck.restore, in_quad, now);
    }
    fn apply_ducks(&mut self, time: Duration, ease: fn(f32) -> f32, now: Instant) {
        let least = |of: fn(&Duck) -> f32, none| {
            self.ducks.iter().map(|d| of(&d.duck)).fold(none, f32::min)
        };
        let (volume, cutoff) = (least(|d| d.volume, 1.), least(|d| d.cutoff, OPEN));
        self.duck_volume.go(now, volume, time, ease);
        self.duck_low.go(now, cutoff, time, ease);
    }

    /// From 0 when the player just failed, to 1. None: no failure.
    pub fn set_failing(&mut self, progress: Option<f32>) {
        self.failing = progress;
        self.publish();
    }

    /// True while something still moves.
    pub fn tick(&mut self, now: Instant) -> bool {
        while let Some(at) = self
            .ducks
            .iter()
            .position(|d| d.until.is_some_and(|t| now >= t))
        {
            self.release(at, now);
        }
        let mut moving = self.ducks.iter().any(|d| d.until.is_some());
        for ramp in [
            &mut self.focus,
            &mut self.duck_volume,
            &mut self.duck_low,
            &mut self.scene_volume,
            &mut self.scene_low,
            &mut self.scene_high,
        ] {
            moving |= ramp.start.is_some();
            ramp.tick(now);
        }
        if moving {
            self.publish();
        }
        moving
    }

    fn heard(&self, meter: Meter) -> f32 {
        f32::from(!self.mutes[meter as usize])
    }
    fn master(&self) -> f32 {
        self.levels.master * self.focus.value * self.heard(Meter::Master)
    }
    pub fn music(&self) -> f32 {
        let failing = if self.failing.is_some() { 0.5 } else { 1. };
        self.levels.music
            * self.heard(Meter::Music)
            * self.master()
            * self.mods[0]
            * self.duck_volume.value
            * self.scene_volume.value
            * failing
    }
    pub fn preview(&self) -> f32 {
        self.music() * self.levels.preview
    }
    fn publish(&self) {
        let effects = self.levels.effects * self.heard(Meter::Effects) * self.master();
        let hitsounds = effects * self.levels.hitsounds * self.heard(Meter::Hitsounds);
        self.bus.effects.set(effects);
        self.bus.hitsounds.set(hitsounds * self.mods[1]);
        self.bus.metronome.set(hitsounds);
        let mut low = self.duck_low.value.min(self.scene_low.value);
        let mut high = self.scene_high.value;
        if let Some(t) = self.failing {
            low = low.min(OPEN + (300. - OPEN) * out_cubic(t));
            high = high.max(300.);
            // The song slows down after the filters, which lowers them too.
            let speed = fail_speed(t);
            if low < OPEN {
                low /= speed;
            }
            high /= speed;
        }
        self.bus.low.set(low);
        self.bus.high.set(high);
    }
}
/// The music slows down until it stops.
pub(super) fn fail_speed(progress: f32) -> f32 {
    (1. - progress.clamp(0., 1.)).max(0.06)
}

pub(super) fn gain(volume: f32) -> f32 {
    if volume.is_finite() {
        volume.clamp(0., 1.)
    } else {
        0.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn levels() -> Levels {
        Levels {
            master: 0.5,
            inactive: 0.25,
            music: 0.8,
            effects: 0.6,
            hitsounds: 0.5,
            preview: 0.5,
        }
    }
    fn near(a: f32, b: f32) {
        assert!((a - b).abs() < 0.0005, "{a} {b}");
    }
    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    #[test]
    fn hitsounds_go_through_effects_and_the_master() {
        let mut mix = Mix::default();
        mix.set_levels(levels());
        near(mix.music(), 0.4);
        near(mix.preview(), 0.2);
        near(mix.bus.effects.get(), 0.3);
        near(mix.bus.hitsounds.get(), 0.15);
    }

    #[test]
    fn each_meter_mutes_what_goes_through_it_and_gives_it_back() {
        let mut mix = Mix::default();
        mix.set_levels(levels());
        let heard = |mix: &Mix| {
            [mix.music(), mix.bus.effects.get(), mix.bus.hitsounds.get()].map(|volume| volume > 0.)
        };
        for (meter, expected) in [
            (Meter::Master, [false; 3]),
            (Meter::Music, [false, true, true]),
            (Meter::Effects, [true, false, false]),
            (Meter::Hitsounds, [true, true, false]),
        ] {
            let mut mutes = Mutes::default();
            mutes[meter as usize] = true;
            mix.set_mutes(mutes);
            assert_eq!(heard(&mix), expected, "{meter:?}");
            // Another volume chosen meanwhile stays silent too.
            mix.set_levels(levels());
            assert_eq!(heard(&mix), expected, "{meter:?}");
        }
        mix.set_mutes(Mutes::default());
        near(mix.music(), 0.4);
    }

    #[test]
    fn mods_change_the_music_and_the_hits_but_not_the_metronome() {
        let mut mix = Mix::default();
        mix.set_mods(0.25, 0.5);
        assert_eq!((mix.music(), mix.bus.hitsounds.get()), (0.25, 0.5));
        assert_eq!((mix.bus.metronome.get(), mix.bus.effects.get()), (1., 1.));
    }

    #[test]
    fn an_inactive_window_fades_everything_together() {
        let mut mix = Mix::default();
        mix.set_levels(levels());
        let start = Instant::now();
        assert!(mix.set_focus(false, start));
        assert!(!mix.set_focus(false, start));
        assert!(mix.tick(start + ms(1000)));
        assert!(mix.music() > 0.1 && mix.music() < 0.4);
        near(mix.bus.effects.get() / mix.music(), 0.75);
        mix.tick(start + ms(4000));
        near(mix.music(), 0.1);
        assert!(!mix.tick(start + ms(4001)));
        // Changed while the window is still inactive.
        mix.set_levels(Levels {
            inactive: 0.,
            ..levels()
        });
        near(mix.music(), 0.);
        mix.set_focus(true, start);
        mix.tick(start + ms(400));
        near(mix.music(), 0.4);
    }

    #[test]
    fn the_music_is_muffled_while_a_map_loads_then_fades_out() {
        let mut mix = Mix::default();
        let start = Instant::now();
        mix.set_scene(Scene::Loading, start);
        assert_eq!(mix.bus.high.get(), 300.);
        mix.tick(start + ms(625));
        near(mix.bus.high.get(), 150.);
        mix.tick(start + ms(1250));
        assert_eq!((mix.bus.low.get(), mix.bus.high.get()), (1000., 0.));
        assert_eq!(mix.music(), 1.);
        let start = start + ms(2000);
        mix.set_scene(Scene::Leaving, start);
        mix.tick(start + LEAVE);
        assert_eq!((mix.bus.low.get(), mix.music()), (OPEN, 0.));
        mix.set_scene(Scene::Plain, start);
        assert_eq!((mix.bus.low.get(), mix.music()), (OPEN, 1.));
    }

    #[test]
    fn a_duck_lasts_as_long_as_it_is_held_and_the_strongest_wins() {
        let mut mix = Mix::default();
        let start = Instant::now();
        let quiet = Duck {
            volume: 0.25,
            cutoff: 800.,
            ..Duck::DIALOG
        };
        mix.hold("dialog", Some(Duck::DIALOG), start);
        mix.duck_for("other", quiet, ms(400), start);
        mix.tick(start + ms(100));
        assert_eq!((mix.bus.low.get(), mix.music()), (300., 0.25));
        // Asked for again on every frame, it does not start over.
        mix.hold("dialog", Some(Duck::DIALOG), start + ms(100));
        mix.tick(start + ms(400));
        mix.tick(start + ms(500));
        assert_eq!((mix.bus.low.get(), mix.music()), (300., 1.));
        mix.hold("dialog", None, start + ms(600));
        mix.tick(start + ms(700));
        assert_eq!(mix.bus.low.get(), OPEN);
        assert!(!mix.tick(start + ms(701)));
        // Without effects to make room for, the music stays as it is.
        mix.set_levels(Levels {
            effects: 0.,
            ..Default::default()
        });
        mix.hold("dialog", Some(Duck::DIALOG), start);
        mix.tick(start + ms(100));
        assert_eq!(mix.bus.low.get(), OPEN);
    }

    #[test]
    fn a_failure_halves_the_music_and_takes_its_high_notes_away() {
        let mut mix = Mix::default();
        mix.set_failing(Some(0.));
        assert_eq!(mix.music(), 0.5);
        assert_eq!((mix.bus.low.get(), mix.bus.high.get()), (OPEN, 300.));
        mix.set_failing(Some(0.5));
        // 300 Hz are heard, whatever the speed of the song.
        near(mix.bus.high.get() * fail_speed(0.5), 300.);
        near(
            mix.bus.low.get() * fail_speed(0.5) / 1000.,
            (OPEN + (300. - OPEN) * 0.875) / 1000.,
        );
        mix.set_failing(None);
        assert_eq!((mix.bus.low.get(), mix.music()), (OPEN, 1.));
    }

    #[test]
    fn nonsense_is_silence_and_too_much_is_full() {
        let mut mix = Mix::default();
        mix.set_levels(Levels {
            music: f32::NAN,
            effects: 1.5,
            ..Default::default()
        });
        assert_eq!((mix.music(), mix.bus.effects.get()), (0., 1.));
    }
}
