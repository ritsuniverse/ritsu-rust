//! Where each layout of the HUD puts its elements, in units of the 192 by 108
//! grid. Whatever is asked for on the right is stacked under the counters.
use super::{argon, *};
use ritsu_contracts::run::Hud;
use ritsu_framework::ui::Grid;

/// From the back to the front.
pub(super) const ALL: [HudKind; 19] = [
    Timing,
    Score,
    Health,
    Accuracy,
    Combo,
    Board,
    Pace,
    Pp,
    Rank,
    UnstableRate,
    Stars,
    Bpm,
    Clicks,
    PpTable,
    Judgments,
    Mods,
    Keys,
    Progress,
    Replay,
];
/// Those under the counters, from the top.
const STACK: [HudKind; 8] = [
    Rank,
    UnstableRate,
    Stars,
    Bpm,
    Clicks,
    PpTable,
    Judgments,
    Mods,
];

/// Size of what looks the same in every layout.
fn size(kind: HudKind) -> Vec2 {
    match kind {
        Rank => vec2(14., 3.8),
        UnstableRate | Stars | Bpm | Clicks => vec2(14., 4.1),
        PpTable => vec2(14., 9.),
        Judgments => vec2(12., 9.7),
        Mods => vec2(24., 2.6),
        _ => Vec2::ZERO,
    }
}

pub(super) struct Places {
    pub u: f32,
    screen: Rect,
    layout: Hud,
    argon: argon::Layout,
    stack: [f32; STACK.len()],
    keys: bool,
}
impl Places {
    pub fn new(layout: Hud, screen: Rect, field: Rect, shown: impl Fn(HudKind) -> bool) -> Self {
        let pp = shown(Pp);
        let mut y = match layout {
            Hud::Lazer if pp => 15.6,
            Hud::Lazer => 9.6,
            Hud::Stable if pp => 17.,
            Hud::Stable => 12.,
            Hud::Focus if pp => 7.4,
            Hud::Focus => 1.6,
            Hud::Centred => 2.6,
            // Under the counters of a skin.
            Hud::Skin if pp => 21.6,
            Hud::Skin => 17.,
        };
        // One that is not shown would come next.
        let stack = STACK.map(|kind| {
            let top = y;
            if shown(kind) {
                y += size(kind).y + 0.9;
            }
            top
        });
        Self {
            u: Grid::new(screen).unit,
            screen,
            layout,
            argon: argon::Layout::new(screen, field),
            stack,
            keys: shown(Keys),
        }
    }

    /// From the left, or from the right side when `x` is below zero, and the
    /// same from the top or the bottom.
    fn corner(&self, x: f32, y: f32, size: Vec2) -> Rect {
        let (s, u) = (self.screen, self.u);
        let size = size * u;
        let left = if x.is_sign_negative() {
            s.right() + x * u - size.x
        } else {
            s.left() + x * u
        };
        let top = if y.is_sign_negative() {
            s.bottom() + y * u - size.y
        } else {
            s.top() + y * u
        };
        Rect::from_min_size(Pos2::new(left, top), size)
    }
    /// Its middle at `x` from the middle of the window.
    fn middle(&self, x: f32, y: f32, size: Vec2) -> Rect {
        let rect = self.corner(0., y, size);
        rect.translate(vec2(
            self.screen.center().x + x * self.u - rect.center().x,
            0.,
        ))
    }

    /// Nothing for what the skin draws itself.
    pub fn of(&self, kind: HudKind) -> Rect {
        let wide = self.screen.width() / self.u;
        let high = self.screen.height() / self.u;
        if let Some(at) = STACK.iter().position(|k| *k == kind) {
            let right = match self.layout {
                Hud::Lazer | Hud::Centred => 4.4,
                Hud::Focus => 2.4,
                Hud::Stable | Hud::Skin if self.keys => 6.,
                Hud::Stable | Hud::Skin => 1.4,
            };
            return self.corner(-right, self.stack[at], size(kind));
        }
        match (self.layout, kind) {
            (Hud::Lazer, Board) => self.corner(5.1, 18., vec2(31.6, 38.4)),
            (Hud::Lazer, Pp) => self.corner(-2.8, 9.4, vec2(14., 5.2)),
            (Hud::Lazer, Pace) => self.corner(11.2, 13.6, vec2(24., 4.)),
            (Hud::Lazer, Keys) => self.corner(-5., -9.3, vec2(28., 4.8)),
            (Hud::Lazer, _) => self.argon.region(kind, self.screen),

            (Hud::Focus, Health) => self.middle(0., 1.2, vec2(44., 0.5)),
            (Hud::Focus, Combo) => self.middle(-27.4, -1.3, vec2(18., 3.2)),
            (Hud::Focus, Accuracy) => self.middle(27.4, -1.3, vec2(18., 3.2)),
            (Hud::Focus, Timing) => self.middle(0., -1.5, vec2(32., 2.4)),
            (Hud::Focus, Progress) => self.corner(0., -0., vec2(wide, 0.4)),
            (Hud::Focus, Score) => self.corner(2.4, 1.6, vec2(30., 3.6)),
            (Hud::Focus, Pace) => self.corner(2.4, 6., vec2(24., 4.)),
            (Hud::Focus, Pp) => self.corner(-2.4, 1.6, vec2(14., 4.6)),
            (Hud::Focus, Board) => self.corner(2.4, 14., vec2(31.6, 38.4)),
            (Hud::Focus, Keys) => self.corner(-2.4, -2.4, vec2(28., 4.8)),
            (Hud::Focus, Replay) => self.middle(0., 3.6, vec2(20., 3.4)),

            (Hud::Stable, Health) => self.corner(0.8, 0.8, vec2(58., 1.8)),
            (Hud::Stable, Score) => self.corner(-1.4, 0.4, vec2(44., 6.2)),
            (Hud::Stable, Accuracy) => self.corner(-1.4, 7., vec2(16., 3.6)),
            (Hud::Stable, Combo) => self.corner(1.4, -0.6, vec2(30., 8.4)),
            (Hud::Stable, Timing) => self.middle(0., -0.4, vec2(32., 2.4)),
            (Hud::Stable, Progress) => self.corner(-20., 7., vec2(3.8, 3.8)),
            (Hud::Stable, Pace) => self.corner(1.4, 4., vec2(24., 4.)),
            (Hud::Stable, Pp) => self.corner(-1.4, 11.6, vec2(14., 4.4)),
            (Hud::Stable, Replay) => self.middle(0., 1., vec2(20., 3.4)),
            (Hud::Stable | Hud::Skin, Board) => {
                self.corner(1.4, 0.5 * high - 19., vec2(31.6, 38.4))
            }
            (Hud::Stable, Keys) => self.corner(-0., 0.5 * high - 10.2, vec2(4.8, 20.4)),

            (Hud::Centred, Health) => self.corner(0., 0., vec2(wide, 0.7)),
            (Hud::Centred, Score) => self.middle(0., 2.6, vec2(32., 5.4)),
            (Hud::Centred, Accuracy) => self.middle(-25.4, 3.4, vec2(18., 2.9)),
            (Hud::Centred, Combo) => self.middle(25.4, 3.4, vec2(18., 2.9)),
            (Hud::Centred, Pp) => self.middle(0., 8.2, vec2(20., 2.5)),
            (Hud::Centred, Timing) => self.argon.region(Timing, self.screen),
            (Hud::Centred, Board) => self.corner(5.6, 8.4, vec2(31.6, 38.4)),
            (Hud::Centred, Progress) => self.corner(0., -0., vec2(wide, 3.4)),
            (Hud::Centred, Pace) => self.corner(5.6, 2.4, vec2(24., 4.)),
            (Hud::Centred, Keys) => self.corner(-2.8, -5.6, vec2(28., 4.8)),
            (Hud::Centred, Replay) => self.middle(0., 11.6, vec2(20., 3.4)),

            (Hud::Skin, Pp) => self.corner(-1.4, 16.4, vec2(14., 4.4)),
            (Hud::Skin, Pace) => self.corner(1.4, 12., vec2(24., 4.)),
            _ => Rect::NOTHING,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places(layout: Hud, size: Vec2, hidden: &[HudKind]) -> (Rect, Places) {
        let screen = Rect::from_min_size(Pos2::new(17., 29.), size);
        let places = Places::new(layout, screen, field(screen), |k| !hidden.contains(&k));
        (screen, places)
    }

    #[test]
    fn everything_stays_in_the_window_in_every_layout() {
        for layout in Hud::ALL {
            for size in [vec2(1440., 1080.), vec2(1920., 1080.), vec2(3440., 1440.)] {
                let (screen, places) = places(layout, size, &[]);
                for kind in ALL {
                    let rect = places.of(kind);
                    if rect == Rect::NOTHING {
                        assert_eq!(layout, Hud::Skin, "{kind:?}");
                        continue;
                    }
                    assert!(
                        rect.is_positive() && screen.expand(0.1).contains_rect(rect),
                        "{layout:?} {kind:?} {size:?} {rect:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn what_is_hidden_leaves_no_hole_on_the_right() {
        let size = vec2(1920., 1080.);
        let (_, all) = places(Hud::Lazer, size, &[]);
        let (_, few) = places(Hud::Lazer, size, &[Pp, Rank, UnstableRate]);
        assert!(all.of(UnstableRate).top() > all.of(Rank).bottom());
        assert_eq!(few.of(Stars).top() - 29., 96.);
        for pair in STACK.windows(2) {
            assert!(all.of(pair[0]).bottom() < all.of(pair[1]).top());
        }
        // The keys of a classic layout push it aside.
        let (_, stable) = places(Hud::Stable, size, &[]);
        assert!(stable.of(Judgments).right() <= stable.of(Keys).left());
    }

    #[test]
    fn full_hd_matches_the_approved_measures() {
        let (screen, focus) = places(Hud::Focus, vec2(1920., 1080.), &[]);
        let at = |rect: Rect| rect.translate(-screen.min.to_vec2());
        let combo = at(focus.of(Combo));
        assert!((combo.right() - (960. - 184.)).abs() < 0.1, "{combo:?}");
        assert!((combo.bottom() - 1067.).abs() < 0.1);
        assert!((at(focus.of(Accuracy)).left() - (960. + 184.)).abs() < 0.1);
        let (_, stable) = places(Hud::Stable, vec2(1920., 1080.), &[]);
        assert!((at(stable.of(Progress)).right() - 1720.).abs() < 0.1);
        assert!((at(stable.of(Board)).top() - 350.).abs() < 0.1);
    }
}
