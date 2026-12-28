//! Ordered chain of unfinished objects, including future ones. The same links
//! serve hit testing, millisecond updates and visibility, with different cutoffs.
//! Slot zero is the first index. Slot i + 1 points to the object following i.
//! A forward sweep can therefore unlink its current object in constant time.
use super::State;

#[derive(Default)]
pub(super) struct Active {
    links: Vec<usize>,
    first: usize,
}

impl Active {
    pub fn new(len: usize, enabled: bool) -> Self {
        Self {
            links: if enabled {
                (0..=len).collect()
            } else {
                Vec::new()
            },
            first: 0,
        }
    }

    pub fn get(&self, slot: usize, len: usize) -> Option<usize> {
        // Unprepared previews and the baseline benchmark use a contiguous scan.
        let i = self
            .links
            .get(slot)
            .copied()
            .unwrap_or(slot.max(self.first));
        (i < len).then_some(i)
    }

    pub fn indices(&self, len: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(self.get(0, len), move |&i| self.get(i + 1, len))
    }

    pub fn remove(&mut self, previous: usize, i: usize) -> usize {
        if self.links.is_empty() {
            i + 1
        } else {
            self.links[previous] = self.links[i + 1];
            previous
        }
    }

    pub fn advance(&mut self, states: &[State]) {
        if self.links.is_empty() {
            while states.get(self.first).is_some_and(|s| s.done) {
                self.first += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Active;
    use crate::{Chart, Frame, Game};
    use std::{fmt::Write, path::Path};

    fn chart(rows: &str) -> Chart {
        let header = include_str!("../../../fixtures/turns.osu")
            .split_once("[HitObjects]")
            .unwrap()
            .0;
        Chart::parse(
            Path::new("test.osu"),
            format!("{header}[HitObjects]\n{rows}").as_bytes(),
            Some((Default::default(), None)),
        )
        .unwrap()
    }

    fn attempt(c: &Chart, enabled: bool) -> Game {
        let mut game = Game::prepared(c);
        game.active = Active::new(c.objects.len(), enabled);
        game.audit = Some(Vec::new());
        game.allow_failure_playback = true;
        game
    }

    #[test]
    fn simultaneous_heads_and_early_lock() {
        let c = chart("80,100,100,1,0\n250,100,200,1,0\n390,100,200,2,0,L|390:300,1,200\n");
        for enabled in [false, true] {
            let mut g = attempt(&c, enabled);
            let input = |ms, i: usize, keys| Frame {
                ms,
                pos: c.objects[i].pos,
                keys,
            };
            g.step(&c, input(80., 1, 1));
            assert!(g.trace.is_empty());
            g.step(&c, input(200., 2, 2));
            assert_eq!(g.trace, [(0, 0), (2, 300)]);
            g.step(&c, input(200., 1, 1));
            assert_eq!(g.trace, [(0, 0), (2, 300), (1, 300)]);
            assert_eq!(g.render_objects(&c, 200.).len(), 1);
            g.step(&c, input(1000., 1, 0));
            assert!(g.render_objects(&c, 1000.).is_empty());
        }
    }

    #[test]
    fn a_press_that_cannot_count_shakes_its_circle() {
        let c = chart("80,100,1000,1,0\n250,100,1100,1,0\n");
        let mut g = attempt(&c, true);
        let mut at = |ms, i: usize, keys| {
            let pos = c.objects[i].pos;
            g.step(&c, Frame { ms, pos, keys });
            g.prepare_objects(&c, ms);
            let seen = g.visible_objects().iter();
            seen.map(|o| (o.index, o.marks.shaken)).collect::<Vec<_>>()
        };
        // Too early even for a miss, then behind the one before it.
        assert_eq!(at(590., 0, 1), [(0, Some(590.)), (1, None)]);
        assert_eq!(at(950., 1, 2), [(0, Some(590.)), (1, Some(950.))]);
        at(1000., 0, 1);
        // Now it counts, and nothing shakes next to the circles.
        assert_eq!(at(1000., 1, 0), [(1, Some(950.))]);
        assert_eq!(at(1100., 1, 2), []);
        assert_eq!(g.trace, [(0, 300), (1, 300)]);
    }

    #[test]
    fn a_judged_object_stays_listed_for_its_last_animation() {
        let c = chart("80,100,1000,1,0\n390,100,2000,2,0,L|390:300,2,200\n");
        let mut g = attempt(&c, true);
        let mut at = |ms, i: usize, keys| {
            let pos = c.objects[i].pos;
            g.step(&c, Frame { ms, pos, keys });
            g.prepare_objects(&c, ms);
            let of = |all: &[crate::Object]| -> Vec<_> {
                all.iter().map(|o| (o.index, o.marks)).collect()
            };
            (of(g.visible_objects()), of(g.leaving_objects()))
        };
        assert!(at(985., 0, 0).1.is_empty());
        let (seen, leaving) = at(990., 0, 1);
        assert!(seen.iter().all(|o| o.0 != 0));
        assert_eq!(leaving.len(), 1);
        let head = leaving[0].1.head.unwrap();
        assert_eq!((head.result, head.at), (300, 990.));
        assert_eq!(at(990. + 1399., 1, 0).1.len(), 1);
        // The head of the slider was missed, and it is still being followed.
        let (seen, leaving) = at(990. + 1400., 1, 0);
        assert!(leaving.is_empty());
        assert_eq!(seen[0].1.head.unwrap().result, 0);
        let end = c.objects[1].end;
        let middle = (c.objects[1].start + end) / 2.;
        let (seen, _) = at(middle + 2., 1, 0);
        let turned = seen[0].1.passed.unwrap();
        assert!(turned.reversal && turned.judged.result == 0);
        let (seen, leaving) = at(end + 2., 1, 0);
        assert!(seen.is_empty());
        let marks = leaving[0].1;
        assert_eq!(marks.tail.unwrap().result, 0);
        assert!(at(end + 1400., 1, 0).1.is_empty());
    }

    #[test]
    fn every_press_counts_even_two_in_one_picture_but_not_in_a_break() {
        let mut c = chart("80,100,5000,1,0\n250,100,20000,1,0\n");
        let mut g = attempt(&c, true);
        let tap = |g: &mut Game, c: &Chart, ms: f64, keys: u8| {
            let pos = [400., 300.];
            g.step(c, Frame { ms, pos, keys });
            g.step(
                c,
                Frame {
                    ms: ms + 1.,
                    pos,
                    keys: 0,
                },
            );
        };
        // Long before the first object.
        tap(&mut g, &c, 1000., 1);
        assert_eq!(g.presses, [0; 4]);
        tap(&mut g, &c, 4000., 1);
        tap(&mut g, &c, 4002., 1);
        tap(&mut g, &c, 4004., 6);
        assert_eq!(g.presses, [2, 1, 1, 0]);
        g.step(
            &c,
            Frame {
                ms: 4010.,
                pos: [0.; 2],
                keys: 8,
            },
        );
        g.step(
            &c,
            Frame {
                ms: 4100.,
                pos: [9.; 2],
                keys: 8,
            },
        );
        assert_eq!(g.presses, [2, 1, 1, 1]);
        c = with_break(6000, 18000);
        let mut g = attempt(&c, true);
        tap(&mut g, &c, 10000., 1);
        tap(&mut g, &c, 19000., 1);
        assert_eq!(g.presses, [1, 0, 0, 0]);
    }

    fn with_break(start: u32, end: u32) -> Chart {
        let header = include_str!("../../../fixtures/turns.osu")
            .split_once("[HitObjects]")
            .unwrap()
            .0;
        let header = header.replacen(
            "[TimingPoints]",
            &format!("[Events]\n2,{start},{end}\n\n[TimingPoints]"),
            1,
        );
        let rows = "80,100,5000,1,0\n250,100,20000,1,0\n";
        Chart::parse(
            Path::new("test.osu"),
            format!("{header}[HitObjects]\n{rows}").as_bytes(),
            Some((Default::default(), None)),
        )
        .unwrap()
    }

    #[test]
    fn dense_overlap_keeps_order_and_skips_retired_objects() {
        let mut rows = String::from("96,192,0,2,0,L|376:192,8,280\n");
        for i in 1..=400 {
            writeln!(
                rows,
                "{},100,{},1,0",
                if i % 2 == 0 { 384 } else { 128 },
                i * 10
            )
            .unwrap();
        }
        rows.push_str("256,192,5000,8,0,6500\n");
        let c = chart(&rows);
        let mut old = attempt(&c, false);
        let mut new = attempt(&c, true);
        let mut lazy = Game {
            allow_failure_playback: true,
            audit: Some(Vec::new()),
            ..Game::default()
        };
        for (i, o) in c.objects.iter().enumerate() {
            let f = Frame {
                ms: o.start,
                pos: o.pos,
                keys: if i % 2 == 0 { 1 } else { 2 },
            };
            old.step(&c, f);
            new.step(&c, f);
            lazy.step(&c, f);
            old.prepare_objects(&c, f.ms);
            new.prepare_objects(&c, f.ms);
            let projected = |g: &Game| {
                g.visible_objects()
                    .iter()
                    .map(|o| o.start)
                    .collect::<Vec<_>>()
            };
            assert_eq!(projected(&new), projected(&old));
            if i == 400 {
                let visited = |g: &Game, ahead: f64| {
                    g.active
                        .indices(c.objects.len())
                        .take_while(|&j| c.objects[j].start <= f.ms + ahead)
                        .count()
                };
                assert_eq!(
                    (visited(&old, c.windows()[2]), visited(&new, c.windows()[2])),
                    (401, 1)
                );
                assert_eq!(
                    (visited(&old, c.preempt), visited(&new, c.preempt)),
                    (402, 2)
                );
            }
        }
        for g in [&mut old, &mut new, &mut lazy] {
            g.step(
                &c,
                Frame {
                    ms: 8100.,
                    ..Default::default()
                },
            );
            assert!(g.render_objects(&c, 8100.).is_empty());
        }
        for g in [&new, &lazy] {
            assert_eq!(g.audit, old.audit);
            assert_eq!(g.stats, old.stats);
            assert_eq!(g.sounds, old.sounds);
            assert_eq!(g.nested, old.nested);
            assert_eq!(g.health.value, old.health.value);
        }
    }

    #[test]
    fn prepared_first_frame_still_processes_stationary_input() {
        let c = chart("96,100,0,1,0\n");
        let mut g = Game::prepared(&c);
        g.step(
            &c,
            Frame {
                ms: -50.,
                ..Default::default()
            },
        );
        assert!(!g.started);
        g.step(
            &c,
            Frame {
                ms: 0.25,
                ..Default::default()
            },
        );
        assert_eq!(g.input.ms, 0.25);
    }
}
