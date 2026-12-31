//! The beatmap goes with the song of the music player: same place, same pause.
use super::{stage::FULL, *};
use crate::Transport;

/// The song as it is played now, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Heard {
    pub at: f64,
    pub length: f64,
    pub playing: bool,
}

/// Further than this it was moved, not late.
const APART: f64 = 80.;

#[derive(Default)]
pub(super) struct Song {
    heard: Option<Heard>,
    /// Whether the scenes were playing before the beatmap followed the song.
    before: Option<bool>,
    /// The song waits while the beatmap is slower than it can be.
    waits: bool,
    /// The time line is held.
    pub held: bool,
    /// One at a time, each being heard before the next.
    asks: Vec<Transport>,
}

impl Panel {
    /// The song as it is before a frame. Without one the beatmap goes alone.
    pub fn follow_song(&mut self, heard: Option<Heard>) {
        self.song.heard = heard;
    }
    pub fn playing_map(&self) -> bool {
        self.show == Show::Map && self.playing && !self.song.held && self.song.asks.is_empty()
    }
    pub fn hears(&self) -> bool {
        self.song.heard.is_some()
    }
    /// What the player asked from the song through the scene.
    pub fn take_transport(&mut self) -> Option<Transport> {
        (!self.song.asks.is_empty()).then(|| self.song.asks.remove(0))
    }
    /// The song goes on when the workshop closes.
    pub fn let_song_go(&mut self) -> Option<Transport> {
        let waits = std::mem::take(&mut self.song.waits);
        (waits && self.playing).then_some(Transport::Toggle)
    }
    pub(super) fn keep_song(&mut self, old: &Self) {
        self.song.heard = old.song.heard;
        self.song.before = old.song.before;
        self.song.waits = old.song.waits;
    }

    /// Moves the scene, and gives the song it goes with.
    pub(super) fn advance(&mut self, ctx: &Context, until: &mut f64) -> Option<Heard> {
        let step = ctx.input(|i| f64::from(i.stable_dt.min(0.1))) * 1000.;
        let slow = self.slowness() != 1.;
        let heard = self.song.heard.filter(|_| self.show == Show::Map);
        let Some(heard) = heard else {
            if let Some(before) = self.song.before.take() {
                if self.song.heard.is_some() {
                    let back = self.let_song_go();
                    self.song.asks.extend(back);
                }
                self.song.waits = false;
                self.playing = before;
            }
            self.run(step, *until);
            return None;
        };
        *until = heard.length;
        if !self.song.asks.is_empty() {
            return None;
        }
        if self.song.before.is_none() {
            self.song.before = Some(self.playing);
            self.playing = heard.playing;
            self.time = heard.at;
        }
        if slow && !self.song.waits {
            self.song.waits = true;
            self.time = heard.at;
            if heard.playing {
                self.song.asks.push(Transport::Toggle);
            }
        } else if self.song.waits && (!slow || heard.playing) {
            // Back to its speed, from here or from the music player.
            self.song.waits = false;
            self.speed = FULL;
            self.song.asks.push(Transport::Seek(self.time / 1000.));
            if self.playing && !heard.playing {
                self.song.asks.push(Transport::Toggle);
            }
            return None;
        }
        if self.song.waits {
            self.run(step, *until);
            return None;
        }
        self.playing = heard.playing;
        if self.song.held {
            return Some(heard);
        }
        let late = heard.at - self.time;
        self.time = if !heard.playing || late.abs() > APART {
            heard.at
        } else {
            // Never back: the play would start again from its beginning.
            self.time + (step + (late - step) * 0.1).max(0.)
        };
        Some(heard)
    }
    fn run(&mut self, step: f64, until: f64) {
        if self.playing && self.live_drag.is_none() && !self.song.held {
            self.time = (self.time + step * self.slowness()).rem_euclid(until.max(1.));
        }
    }

    /// What the frame changed is asked from the song.
    pub(super) fn answer(&mut self, heard: Option<Heard>, moved: bool) {
        let Some(heard) = heard else {
            return;
        };
        if moved {
            self.song.asks.push(Transport::Seek(self.time / 1000.));
        }
        if self.playing != heard.playing {
            self.song.asks.push(Transport::Toggle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A panel over a song, 20 ms at a time.
    struct Pair {
        ctx: Context,
        panel: Panel,
        song: Heard,
        time: f64,
    }
    impl Pair {
        fn new() -> Self {
            let panel = Panel {
                show: Show::Map,
                ..Default::default()
            };
            let song = Heard {
                at: 45_000.,
                length: 117_000.,
                playing: true,
            };
            Self {
                ctx: Context::default(),
                panel,
                song,
                time: 0.,
            }
        }
        fn frame(&mut self, mut change: impl FnMut(&mut Panel) -> bool) {
            self.time += 0.02;
            if self.song.playing {
                self.song.at += 20.;
            }
            match self.panel.take_transport() {
                Some(Transport::Toggle) => self.song.playing ^= true,
                Some(Transport::Seek(at)) => self.song.at = at * 1000.,
                _ => {}
            }
            self.panel.follow_song(Some(self.song));
            let input = egui::RawInput {
                time: Some(self.time),
                ..Default::default()
            };
            let _ = self.ctx.clone().run(input, |ctx| {
                let mut until = 1.;
                let heard = self.panel.advance(ctx, &mut until);
                assert!(self.panel.show != Show::Map || until == self.song.length);
                let moved = change(&mut self.panel);
                self.panel.answer(heard, moved);
            });
        }
        fn rest(&mut self) {
            for _ in 0..5 {
                self.frame(|_| false);
            }
        }
        fn together(&self) -> bool {
            (self.panel.time - self.song.at).abs() < APART
        }
    }

    #[test]
    fn the_beatmap_is_where_the_song_is() {
        let mut desk = Pair::new();
        desk.frame(|_| false);
        assert!(desk.together());
        let mut last = desk.panel.time;
        for _ in 0..50 {
            desk.frame(|_| false);
            assert!(desk.panel.time >= last && desk.together());
            last = desk.panel.time;
        }
        // Moved in the music player.
        desk.song.at = 10_000.;
        desk.frame(|_| false);
        assert!(desk.together());
    }

    #[test]
    fn a_pause_on_either_side_stops_both() {
        let mut desk = Pair::new();
        desk.rest();
        desk.frame(|panel| {
            panel.playing = false;
            false
        });
        desk.rest();
        assert!(!desk.song.playing && !desk.panel.playing);
        assert_eq!(desk.panel.time, desk.song.at);
        desk.song.playing = true;
        desk.rest();
        assert!(desk.panel.playing && desk.together());
    }

    #[test]
    fn the_time_line_moves_the_song() {
        let mut desk = Pair::new();
        desk.song.playing = false;
        desk.rest();
        desk.frame(|panel| {
            panel.time = 90_000.;
            true
        });
        desk.rest();
        assert_eq!(desk.song.at, 90_000.);
        assert_eq!(desk.panel.time, 90_000.);
        assert!(!desk.song.playing);
    }

    #[test]
    fn a_slow_beatmap_lets_the_song_wait() {
        let mut desk = Pair::new();
        desk.rest();
        desk.panel.speed = 0;
        desk.rest();
        assert!(!desk.song.playing && desk.panel.playing);
        let from = desk.panel.time;
        desk.rest();
        assert!(desk.panel.time > from && desk.panel.time < from + 60.);
        desk.panel.speed = FULL;
        desk.rest();
        assert!(desk.song.playing && desk.panel.playing && desk.together());
        // Play in the music player gives its speed back.
        desk.panel.speed = 1;
        desk.rest();
        desk.song.playing = true;
        desk.rest();
        assert_eq!(desk.panel.speed, FULL);
        assert!(desk.song.playing && desk.together());
    }

    #[test]
    fn the_other_scenes_leave_the_song_alone() {
        let mut desk = Pair::new();
        desk.song.playing = false;
        desk.rest();
        assert!(!desk.panel.playing);
        desk.panel.show = Show::All;
        desk.rest();
        assert!(desk.panel.playing && !desk.song.playing);
        desk.song.playing = true;
        desk.panel.show = Show::Map;
        desk.panel.speed = 0;
        desk.rest();
        assert!(!desk.song.playing);
        desk.panel.show = Show::All;
        desk.rest();
        assert!(desk.song.playing, "it does not wait any more");
    }
}
