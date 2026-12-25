//! A recorded play, looked at note by note. It only says what the inputs show:
//! where the cursor was, when a key went down, which note was waiting.
use crate::{distance, slider_position, Chart, Frame, Game, Kind, Object};
use ritsu_contracts::run::{Click, Event, Kind as Cause, Moment, Review, Shape};

/// How long after a miss a click still says something about it.
const LATE: f64 = 180.;

struct Press {
    ms: f64,
    pos: [f32; 2],
    /// The note that took it.
    object: Option<usize>,
}

/// A slider follows the cursor this far from its ball, in radii.
const REACH: f32 = 2.4;

impl Chart {
    fn shape(&self, o: &Object) -> Shape {
        Shape {
            start: o.start,
            end: o.end,
            pos: o.pos,
            path: match &o.kind {
                Kind::Slider { path, .. } => path.clone(),
                _ => [].into(),
            },
            number: o.number,
            spinner: matches!(o.kind, Kind::Spinner),
        }
    }

    /// Runs the play again. `until` is where it stopped, when it was not finished.
    pub fn review(&self, frames: &[Frame], until: Option<f64>) -> Review {
        let mut game = Game::prepared(self);
        game.allow_failure_playback = until.is_none();
        game.audit = Some(Vec::with_capacity(self.objects.len() * 2));
        let mut review = Review {
            length_ms: self.info.duration_ms,
            rate: self.config.rate(),
            radius: self.radius,
            windows: self.windows(),
            shapes: self.objects.iter().map(|o| self.shape(o)).collect(),
            cursor: frames.iter().map(|f| (f.ms, f.pos)).collect(),
            breaks: self.drain.breaks().to_vec(),
            ..Default::default()
        };
        let mut presses: Vec<Press> = Vec::new();
        let mut missed = vec![false; self.objects.len()];
        let (mut seen, mut keys, mut combo) = (0, 0, 0);
        let last = Frame {
            ms: until.unwrap_or(self.info.duration_ms + 650.),
            ..frames.last().copied().unwrap_or_default()
        };
        for frame in frames.iter().copied().chain([last]) {
            // What happened before this input belongs to its own time.
            let before = Frame {
                ms: frame.ms - 0.001,
                ..game.input
            };
            for f in [before, frame] {
                if f.ms < game.input.ms {
                    continue;
                }
                game.step(self, f);
                if f.keys & !keys != 0 {
                    presses.push(Press {
                        ms: f.ms,
                        pos: f.pos,
                        object: None,
                    });
                }
                keys = f.keys;
                let rows = game.audit.as_ref().unwrap();
                if rows.len() == seen {
                    continue;
                }
                for &(i, nested, ms, value, health, score) in &rows[seen..] {
                    let o = &self.objects[i];
                    let spinner = matches!(o.kind, Kind::Spinner);
                    let press = presses.last_mut().filter(|p| p.ms == ms);
                    if nested == 0 && !spinner {
                        let taken = press.filter(|p| {
                            p.object.is_none()
                                && (value > 0
                                    || ms < o.start && distance(p.pos, o.pos) <= self.radius)
                        });
                        if let Some(p) = taken {
                            p.object = Some(i);
                        }
                    }
                    if nested == 0 {
                        review.moments.push(Moment {
                            ms,
                            score,
                            combo: game.stats.combo,
                            accuracy: game.stats.accuracy(),
                            health: health as f32,
                            pp: 0.,
                        });
                    }
                    let mut event = Event {
                        ms,
                        kind: Cause::NoClick,
                        grade: value,
                        object: i,
                        cursor: f.pos,
                        offset_ms: ms - o.start,
                        combo: if game.stats.combo == 0 { combo } else { 0 },
                    };
                    match (nested, value) {
                        (0, _) if spinner => {
                            if value == 0 {
                                event.kind = Cause::Spinner;
                                review.events.push(event);
                            }
                        }
                        (0, 0) => {
                            missed[i] = true;
                            review.events.push(event);
                        }
                        (0, _) => {
                            review.hits.push((ms, ms - o.start));
                            let [x, y] = [0, 1].map(|n| (f.pos[n] - o.pos[n]) / self.radius);
                            review.clicks.push(Click {
                                at: [x, y],
                                grade: value,
                            });
                            if value < 300 {
                                event.kind = if ms < o.start {
                                    Cause::HitEarly
                                } else {
                                    Cause::HitLate
                                };
                                review.events.push(event);
                            }
                        }
                        (_, 0) if !missed[i] => {
                            // One mistake, however many ticks it costs.
                            missed[i] = true;
                            let from = self.checks[i][..nested - 1]
                                .last()
                                .map_or(o.start, |check| check.0);
                            let (lost, held) = self.lost(o, frames, from, ms);
                            event.kind = if held { Cause::Left } else { Cause::Released };
                            event.ms = lost.ms;
                            event.cursor = lost.pos;
                            event.offset_ms = lost.ms - o.end;
                            review.events.push(event);
                        }
                        _ => {}
                    }
                }
                seen = game.audit.as_ref().unwrap().len();
                combo = game.stats.combo;
            }
        }
        for event in &mut review.events {
            if event.kind == Cause::NoClick {
                self.explain(event, &mut presses, review.windows[2]);
                let o = &self.objects[event.object];
                if event.kind != Cause::NoClick {
                    let at = [0, 1].map(|n| (event.cursor[n] - o.pos[n]) / self.radius);
                    review.clicks.push(Click { at, grade: 0 });
                } else if let Some(f) = nearest(frames, o.start, self.windows()[2], o.pos) {
                    event.cursor = f.pos;
                }
            }
        }
        review.events.sort_by(|a, b| a.ms.total_cmp(&b.ms));
        review
    }

    /// Fills the pp of each moment of a review, from the counters at that time.
    pub fn pp_so_far(
        &self,
        frames: &[Frame],
        until: Option<f64>,
        review: &mut Review,
        mut pp: impl FnMut(&ritsu_contracts::Stats) -> Option<f64>,
    ) {
        let mut game = Game::prepared(self);
        game.allow_failure_playback = until.is_none();
        let end = until.unwrap_or(self.info.duration_ms + 650.);
        let mut at = 0;
        let mut value = 0.;
        let last = Frame {
            ms: end,
            ..frames.last().copied().unwrap_or_default()
        };
        for f in frames.iter().copied().chain([last]) {
            game.step(self, f);
            let reached = review.moments.partition_point(|m| m.ms <= f.ms);
            if reached > at {
                value = pp(&game.stats).unwrap_or(value);
                for moment in &mut review.moments[at..reached] {
                    moment.pp = value as f32;
                }
                at = reached;
            }
        }
    }

    /// The click that was meant for a missed note.
    fn explain(&self, event: &mut Event, presses: &mut [Press], window: f64) {
        let o = &self.objects[event.object];
        let inside = |p: &Press| distance(p.pos, o.pos) <= self.radius;
        let index = presses
            .iter()
            .position(|p| p.object == Some(event.object))
            .or_else(|| {
                let from = presses.partition_point(|p| p.ms < o.start - window);
                let near = presses[from..]
                    .iter()
                    .take_while(|p| p.ms <= o.start + window + LATE);
                let free = near
                    .enumerate()
                    .filter(|(_, p)| p.object.is_none() && (p.ms <= o.start + window || inside(p)));
                // Inside the circle first, then the closest in time.
                let key = |p: &Press| (!inside(p), (p.ms - o.start).abs());
                free.min_by(|(_, a), (_, b)| {
                    let (a, b) = (key(a), key(b));
                    a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
                })
                .map(|(n, _)| from + n)
            });
        let Some(index) = index else { return };
        let press = &mut presses[index];
        press.object = Some(event.object);
        let offset = press.ms - o.start;
        event.kind = if !inside(press) {
            Cause::Outside
        } else if offset < -window {
            Cause::Early
        } else if offset > window {
            Cause::Late
        } else {
            Cause::Locked
        };
        event.cursor = press.pos;
        event.offset_ms = offset;
    }

    /// Where a slider stopped being followed, and whether a key was still held.
    fn lost(&self, o: &Object, frames: &[Frame], from: f64, to: f64) -> (Frame, bool) {
        let follows = |f: &Frame| {
            f.keys != 0 && distance(f.pos, slider_position(o, f.ms)) <= self.radius * REACH
        };
        let first = frames.partition_point(|f| f.ms <= from).saturating_sub(1);
        let at = |ms: f64| Frame {
            ms,
            ..frames[frames
                .partition_point(|f| f.ms <= ms)
                .clamp(1, frames.len())
                - 1]
        };
        let near = frames[first..].iter().take_while(|f| f.ms <= to);
        let mut lost = at(to);
        for f in near {
            let f = Frame {
                ms: f.ms.max(from),
                ..*f
            };
            if !follows(&f) {
                lost = f;
                break;
            }
        }
        (lost, lost.keys != 0)
    }
}

/// Where the cursor came closest around a time.
fn nearest(frames: &[Frame], ms: f64, within: f64, to: [f32; 2]) -> Option<Frame> {
    let from = frames.partition_point(|f| f.ms < ms - within);
    let near = frames[from..].iter().take_while(|f| f.ms <= ms + within);
    near.min_by(|a, b| distance(a.pos, to).total_cmp(&distance(b.pos, to)))
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    /// Three circles 500 ms apart, far from each other, then a slider.
    fn chart(circles: &str) -> Chart {
        let text = format!(
            "osu file format v14\n[Difficulty]\nHPDrainRate:0\nCircleSize:4\n\
             OverallDifficulty:5\nApproachRate:9\nSliderMultiplier:1\nSliderTickRate:1\n\
             [TimingPoints]\n0,500,4,2,0,50,1,0\n[HitObjects]\n{circles}\n"
        );
        Chart::parse_with_mods(
            Path::new("review.osu"),
            text.as_bytes(),
            Some((PathBuf::new(), None)),
            0,
        )
        .unwrap()
    }
    const THREE: &str = "100,100,1000,1,0\n300,100,1500,1,0\n100,300,2000,1,0";
    fn frame(ms: f64, pos: [f32; 2], keys: u8) -> Frame {
        Frame { ms, pos, keys }
    }
    /// Moves to a place, presses and lets go.
    fn click(ms: f64, pos: [f32; 2]) -> [Frame; 3] {
        [
            frame(ms - 30., pos, 0),
            frame(ms, pos, 1),
            frame(ms + 30., pos, 0),
        ]
    }
    fn causes(review: &Review) -> Vec<Cause> {
        review.events.iter().map(|e| e.kind).collect()
    }

    #[test]
    fn a_clean_play_has_nothing_to_explain() {
        let frames = [
            click(1000., [100., 100.]),
            click(1504., [310., 100.]),
            click(2000., [100., 300.]),
        ]
        .concat();
        let review = chart(THREE).review(&frames, None);
        assert_eq!(causes(&review), []);
        assert_eq!(review.moments.len(), 3);
        assert_eq!(review.moments[2].combo, 3);
        assert_eq!(review.hits, [(1000., 0.), (1504., 4.), (2000., 0.)]);
        assert!((review.clicks[1].at[0] - 10. / review.radius).abs() < 1e-3);
    }

    #[test]
    fn a_miss_is_told_by_the_click_that_was_meant_for_it() {
        let play = |second: &[Frame]| {
            let frames = [
                &click(1000., [100., 100.])[..],
                second,
                &click(2000., [100., 300.]),
            ]
            .concat();
            let review = chart(THREE).review(&frames, None);
            let mistakes: Vec<_> = review.mistakes().copied().collect();
            assert_eq!(mistakes.len(), 1, "{:?}", causes(&review));
            assert_eq!(mistakes[0].object, 1);
            assert_eq!(mistakes[0].combo, 1);
            (mistakes[0].kind, mistakes[0].offset_ms)
        };
        assert_eq!(play(&click(1510., [380., 100.])), (Cause::Outside, 10.));
        assert_eq!(play(&click(1300., [300., 100.])), (Cause::Early, -200.));
        assert_eq!(play(&click(1700., [300., 100.])), (Cause::Late, 200.));
        assert_eq!(play(&[frame(1500., [300., 100.], 0)]).0, Cause::NoClick);
    }

    #[test]
    fn a_click_in_time_on_a_waiting_note_was_blocked() {
        // The first note is still waiting when the second one is clicked early.
        let near = "100,100,1000,1,0\n300,100,1060,1,0\n100,300,2000,1,0";
        let frames = [
            &[frame(970., [300., 100.], 0), frame(980., [300., 100.], 1)][..],
            &[frame(985., [300., 100.], 0)],
            &click(1020., [100., 100.])[1..],
            &click(2000., [100., 300.]),
        ]
        .concat();
        let review = chart(near).review(&frames, None);
        let mistakes: Vec<_> = review.mistakes().map(|e| (e.object, e.kind)).collect();
        assert_eq!(mistakes, [(1, Cause::Locked)]);
    }

    #[test]
    fn hundreds_and_fifties_say_their_side() {
        let frames = [
            click(940., [100., 100.]),
            click(1580., [300., 100.]),
            click(2000., [100., 300.]),
        ]
        .concat();
        let review = chart(THREE).review(&frames, None);
        assert_eq!(causes(&review), [Cause::HitEarly, Cause::HitLate]);
        assert_eq!(review.mistakes().count(), 0);
        assert_eq!(review.events[0].offset_ms, -60.);
    }

    #[test]
    fn a_slider_says_whether_the_key_or_the_cursor_left() {
        let chart = chart("100,100,1000,2,0,L|400:100,1,300");
        let o = &chart.objects[0];
        assert!(o.end > 2000.);
        let follow = |keys: &dyn Fn(f64) -> u8, off: &dyn Fn(f64) -> f32| {
            let mut frames = vec![frame(980., o.pos, 0)];
            let mut ms = 1000.;
            while ms < o.end + 40. {
                let [x, y] = slider_position(o, ms);
                frames.push(frame(ms, [x, y + off(ms)], keys(ms)));
                ms += 10.;
            }
            chart.review(&frames, None)
        };
        assert_eq!(causes(&follow(&|_| 1, &|_| 0.)), []);
        let released = follow(&|ms| u8::from(ms < 1400.), &|_| 0.);
        assert_eq!(causes(&released), [Cause::Released]);
        assert_eq!(released.events[0].ms, 1400.);
        let left = follow(&|_| 1, &|ms| if ms < 1300. { 0. } else { 200. });
        assert_eq!(causes(&left), [Cause::Left]);
        assert_eq!(left.events[0].ms, 1300.);
        assert_eq!(left.events[0].offset_ms, 1300. - o.end);
    }

    #[test]
    fn a_play_that_stopped_is_only_read_until_then() {
        let review = chart(THREE).review(&click(1000., [100., 100.]), Some(1400.));
        assert_eq!(causes(&review), []);
        assert_eq!(review.moments.len(), 1);
    }
}
