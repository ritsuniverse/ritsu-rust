//! One moving slot drives the whole board, so displaced rows never race
//! each other when a combo overtakes several scores in quick succession.
use super::{MINE, WHITE, alpha};
use egui::{Color32, Context, Id, Painter, Rect, Stroke, pos2, vec2};
use ritsu_contracts::{
    GameplaySnapshot,
    run::{Overtake, Run},
};
use ritsu_framework::ui::motion;
use std::sync::{Arc, Weak};

#[derive(Clone, Default)]
struct Slide {
    run: Weak<Run>,
    last_ms: f64,
    seen: f64,
    start: f64,
    from: f32,
    target: usize,
    duration: f32,
}

pub(super) struct Frame {
    slot: f32,
    phase: f32,
}

impl Slide {
    fn sample(&self, now: f64, style: Overtake) -> Frame {
        let t = if self.duration > 0. {
            ((now - self.start) as f32 / self.duration).clamp(0., 1.)
        } else {
            1.
        };
        let progress = match style {
            Overtake::Stable => 1. - (1. - t).powi(3),
            Overtake::Ritsu => t * t * (3. - 2. * t),
        };
        Frame {
            slot: self.from + (self.target as f32 - self.from) * progress,
            phase: t,
        }
    }

    fn update(&mut self, now: f64, rank: usize, style: Overtake, reset: bool) -> Frame {
        if reset || rank > self.target {
            self.duration = 0.;
            self.from = rank as f32;
            self.target = rank;
        } else if rank < self.target {
            self.from = self.sample(now, style).slot;
            self.start = now;
            self.target = rank;
            self.duration = match style {
                Overtake::Stable => 0.24,
                Overtake::Ritsu => 0.30,
            } + (self.from - rank as f32 - 1.).clamp(0., 5.) * 0.022;
        }
        self.sample(now, style)
    }
}

pub(super) fn frame(
    ctx: &Context,
    run: &Arc<Run>,
    view: &GameplaySnapshot,
    rank: usize,
    covered: bool,
) -> Frame {
    let now = ctx.input(|i| i.time);
    let still = covered
        || view.settings.reduce_motion
        || motion::reduced(ctx)
        || motion::level(ctx) == Some(motion::Level::Light);
    let frame = ctx.data_mut(|data| {
        let state = data.get_temp_mut_or_default::<Slide>(Id::new("leaderboard-slide"));
        let new_run = !std::ptr::eq(state.run.as_ptr(), Arc::as_ptr(run));
        let reset = still
            || new_run
            || view.time_ms < state.last_ms
            || view.time_ms - state.last_ms > 600.
            || now - state.seen > 0.5;
        if new_run {
            state.run = Arc::downgrade(run);
        }
        state.last_ms = view.time_ms;
        state.seen = now;
        state.update(now, rank, view.settings.play.overtake, reset)
    });
    if frame.phase < 1. {
        ctx.request_repaint();
    }
    frame
}

impl Frame {
    pub(super) fn row(&self, rank: usize, mine: usize) -> f32 {
        if rank == mine {
            return self.slot;
        }
        let base = (rank - usize::from(rank > mine)) as f32;
        base + (base + 1. - self.slot).clamp(0., 1.)
    }

    pub(super) fn color(&self, style: Overtake) -> Color32 {
        let t = self.phase;
        let light = match style {
            Overtake::Stable => 0.9 * (1. - t).powi(2),
            Overtake::Ritsu => 0.22 * 4. * t * (1. - t),
        };
        MINE.lerp_to_gamma(WHITE, light)
    }

    pub(super) fn lift(
        &self,
        p: &Painter,
        area: Rect,
        u: f32,
        style: Overtake,
        left: bool,
    ) -> Rect {
        if self.phase >= 1. {
            return area;
        }
        match style {
            Overtake::Stable => {
                let glow = (1. - self.phase).powi(2);
                for i in [3., 2., 1.] {
                    p.rect_filled(area.expand(i * 0.21 * u), 1. * u, alpha(WHITE, 0.17 * glow));
                }
                area
            }
            Overtake::Ritsu => {
                // Step out of the column and leave a pair of golden chevrons
                // behind the rising card, mirrored for a right-aligned HUD.
                let arc = 4. * self.phase * (1. - self.phase);
                let side = if left { 1. } else { -1. };
                let card = area.translate(vec2(side * 1.35 * u * arc, 0.));
                let x = if left {
                    card.left() - 0.63 * u
                } else {
                    card.right() + 0.63 * u
                };
                for i in [0., 1.] {
                    let y = card.center().y + (i * 0.93 + 0.75 - 2. * self.phase) * u;
                    let tip = pos2(x, y);
                    let pen = Stroke::new(0.21 * u, alpha(MINE, arc * (1. - i * 0.42)));
                    for dx in [-0.39, 0.39] {
                        p.line_segment([tip, tip + vec2(dx, 0.46) * u], pen);
                    }
                }
                card
            }
        }
    }
}

#[test]
fn jumps_start_immediately_and_chain_from_the_visible_position() {
    for style in [Overtake::Ritsu, Overtake::Stable] {
        let mut slide = Slide::default();
        assert_eq!(slide.update(0., 7, style, true).slot, 7.);
        let first = slide.update(1., 4, style, false);
        assert_eq!(first.row(4, 4), 7.);
        assert_eq!(first.row(7, 4), 6.);
        let middle = slide.update(1.09, 4, style, false);
        assert!(middle.slot > 4. && middle.slot < 7.);
        let next = slide.update(1.09, 1, style, false);
        assert_eq!(next.slot, middle.slot);
        let done = slide.update(1.6, 1, style, false);
        for i in 0..8 {
            assert_eq!(done.row(i, 1), i as f32);
        }
        assert_eq!(done.color(style), MINE);
        assert_eq!(slide.update(2., 0, style, true).phase, 1.);
    }
}
