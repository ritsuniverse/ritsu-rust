//! Where everything goes, for any window. Nothing here is drawn.
use super::state::{Item, View};
use egui::{Pos2, Rect, pos2, vec2};
use ritsu_framework::ui::{Grid, SLANT};

/// Half of the logo hides the inner part of the buttons next to it.
pub(super) const UNDER_LOGO: f32 = 14.4;
/// Height of the band behind the buttons, in grid units.
pub(super) const BAND: f32 = 13.6;

#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub screen: Rect,
    /// Grid unit: ten pixels at 1080p.
    pub u: f32,
    pub stacked: bool,
    /// Less wide than 3:2: the buttons get closer and their names wrap.
    pub narrow: bool,
    /// A small window, whatever the size of its parts.
    pub small: bool,
}

impl Frame {
    pub fn new(screen: Rect, stacked: bool) -> Self {
        let narrow = !stacked && screen.width() <= screen.height() * 1.5;
        Self {
            screen,
            u: Grid::new(screen).unit,
            stacked,
            narrow,
            small: narrow && screen.width() <= 900.,
        }
    }
    /// The same menu, larger or smaller.
    pub fn scaled(&self, scale: f32) -> Self {
        Self {
            screen: Rect::from_min_size(self.screen.min, self.screen.size() * scale),
            u: self.u * scale,
            ..*self
        }
    }
    /// What the open menu covers at rest: the logo and its first buttons.
    pub fn extent(&self) -> Rect {
        let (center, side) = self.logo(true);
        let width = |view, item| {
            if view == View::Top {
                self.width(view, item, false)
            } else {
                0.
            }
        };
        let all = self.buttons(center, width).into_iter();
        all.filter(|(view, ..)| *view == View::Top).fold(
            Rect::from_center_size(center, vec2(side, side)),
            |all, (_, _, rect)| all.union(slanted(rect)),
        )
    }

    /// Centre and side of the logo.
    pub fn logo(&self, open: bool) -> (Pos2, f32) {
        let (w, h, u) = (self.screen.width(), self.screen.height(), self.u);
        let (x, y, side) = match (open, self.stacked) {
            (false, _) => (0.5, 0.5, (66. * u).min(0.62 * h).min(0.88 * w)),
            (true, true) => (0.39, 0.46, self.stack()),
            (true, false) if self.small => (0.34, 0.51, 28. * u),
            (true, false) if self.narrow => (0.34, 0.51, 33. * u),
            (true, false) => (0.39, 0.51, 33. * u),
        };
        (self.screen.min + vec2(w * x, h * y), side)
    }

    /// Side of the logo next to stacked buttons, which follow its size.
    fn stack(&self) -> f32 {
        (60. * self.u)
            .min(0.56 * self.screen.height())
            .min(0.46 * self.screen.width())
    }
    fn stack_step(&self) -> f32 {
        self.stack() * 0.18
    }
    fn stack_width(&self) -> f32 {
        (64. * self.u).min(0.6 * self.screen.width() - 9. * self.u)
    }

    /// Height of a button.
    pub fn height(&self) -> f32 {
        if self.stacked {
            self.stack() * 0.16
        } else {
            BAND * self.u
        }
    }
    /// Size of a name on a button.
    pub fn text(&self) -> f32 {
        let u = self.u;
        if self.stacked {
            (3. * u)
                .min(self.height() * 0.4)
                .min(self.stack_width() * 0.045)
        } else if self.small {
            1.35 * u
        } else if self.narrow {
            1.6 * u
        } else {
            1.75 * u
        }
    }

    pub fn width(&self, view: View, item: Item, over: bool) -> f32 {
        let buttons = view.buttons(self.stacked);
        let place = buttons.iter().position(|&b| b == item).unwrap_or(0) as f32;
        let u = self.u;
        if self.stacked {
            let lean = (2. - place) * self.stack_step() * 0.18;
            // The names of the second page are longer.
            let more = f32::from(view == View::Create) * 0.16 * self.stack_width();
            return self.stack_width() + more + lean + f32::from(over) * 4. * u;
        }
        // One on each side of the logo starts under it.
        let first = place < 2.;
        if self.narrow {
            let room = (0.66 * self.screen.width() - 21. * u) / 4.;
            let base = (18.6 * u).min(room);
            return base + (f32::from(first) * UNDER_LOGO + f32::from(over) * 1.4) * u;
        }
        match (first, over) {
            (true, false) => 33. * u,
            (true, true) => 37. * u,
            (false, false) => 18.6 * u,
            (false, true) => 23. * u,
        }
    }

    /// Both rows at once, so one can fold while the other unfolds.
    pub fn buttons(
        &self,
        center: Pos2,
        width: impl Fn(View, Item) -> f32,
    ) -> Vec<(View, Item, Rect)> {
        let (h, step) = (self.height(), self.stack_step());
        let mut right = center.x;
        let mut left = center.x;
        let mut boxes = Vec::with_capacity(10);
        // Back sits closer to the logo than Settings.
        for view in [View::Create, View::Top] {
            let buttons = view.buttons(self.stacked);
            if self.stacked {
                for (place, &item) in buttons.iter().enumerate() {
                    let y = center.y + (place as f32 - 2.) * step - h * 0.5;
                    let size = vec2(width(view, item), h);
                    boxes.push((view, item, Rect::from_min_size(pos2(center.x, y), size)));
                }
            } else {
                let w = width(view, buttons[0]);
                left -= w;
                let min = pos2(left, center.y - h * 0.5);
                boxes.push((view, buttons[0], Rect::from_min_size(min, vec2(w, h))));
            }
        }
        if !self.stacked {
            for view in [View::Top, View::Create] {
                for &item in &view.buttons(false)[1..] {
                    let w = width(view, item);
                    let min = pos2(right, center.y - h * 0.5);
                    boxes.push((view, item, Rect::from_min_size(min, vec2(w, h))));
                    right += w;
                }
            }
        }
        boxes
    }

    /// Corner and widest extent of the cards under the buttons.
    fn below(&self, center: Pos2) -> (Pos2, f32) {
        let u = self.u;
        if self.stacked {
            let from = center + vec2(9. * u, self.stack() * 0.5 - 0.6 * u);
            let room = (67. * u).min(0.6 * self.screen.width() - 12. * u);
            (from, room.max(self.stack_width() - 13. * u).min(82. * u))
        } else {
            let from = center + vec2(14., 8.8) * u;
            (
                from,
                (self.screen.right() - center.x - 16. * u).min(82. * u),
            )
        }
    }
    /// The last play, then the queue.
    pub fn cards(&self, center: Pos2, last: bool, queue: bool) -> [Option<Rect>; 2] {
        let u = self.u;
        let (from, room) = self.below(center);
        let shared = ((room - u) / 81.).min(u);
        let of = |basis: f32, alone: bool| {
            if alone {
                (basis * u).min(room)
            } else {
                basis * shared
            }
        };
        let first = last.then(|| Rect::from_min_size(from, vec2(of(52., !queue), 9.4 * u)));
        let left = first.map_or(from.x, |r| r.right() + u);
        let second = queue.then(|| {
            let size = vec2(of(29., !last), 9.4 * u);
            Rect::from_min_size(pos2(left, from.y), size)
        });
        [first, second]
    }
    /// Shown instead when there is nothing to play yet.
    pub fn empty(&self, center: Pos2) -> Rect {
        let (from, room) = self.below(center);
        Rect::from_min_size(from, vec2((56. * self.u).min(room), 11.6 * self.u))
    }
}

/// The painted box of a slanted button, whose sides cross the given ones halfway.
pub(super) fn slanted(rect: Rect) -> Rect {
    rect.expand2(vec2(rect.height() * SLANT * 0.5, 0.))
}
