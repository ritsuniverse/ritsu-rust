//! Where a card goes: next to what it shows, and where it hides the least.
use egui::{Pos2, Rect, Vec2, pos2, vec2};

/// Something else to keep in sight.
#[derive(Clone, Copy)]
pub(super) struct Other {
    pub rect: Rect,
    /// Another card: never covered.
    pub card: bool,
}

fn area(rect: Rect) -> f32 {
    rect.width().max(0.) * rect.height().max(0.)
}
pub(super) fn shared(a: Rect, b: Rect) -> f32 {
    let common = a.intersect(b);
    if common.is_positive() {
        area(common)
    } else {
        0.
    }
}

/// `shown` is what the card is about. A small part stays whole, a large one may
/// be covered a little.
pub(super) fn card(
    shown: Option<Rect>,
    size: Vec2,
    screen: Rect,
    u: f32,
    others: &[Other],
) -> Rect {
    let small = |rect: Rect| area(rect) < size.x * size.y * 2.;
    let inside = screen.shrink(1.4 * u);
    let hold = |at: Pos2| {
        let x = at.x.min(inside.right() - size.x).max(inside.left());
        let y = at.y.min(inside.bottom() - size.y).max(inside.top());
        pos2(x, y)
    };
    let hidden = |card: Rect| -> f32 {
        let each = others.iter().map(|other| {
            let weight = match other {
                Other { card: true, .. } => 600.,
                Other { rect, .. } if small(*rect) => 30.,
                _ => 4.,
            };
            shared(card, other.rect) * weight
        });
        each.sum()
    };
    let at = |corner: Pos2| Rect::from_min_size(corner, size);
    let mut best = (f32::INFINITY, at(screen.center() - size * 0.5));
    let mut weigh = |card: Rect, cost: f32| {
        if cost < best.0 {
            best = (cost, card);
        }
    };
    let Some(shown) = shown else {
        if others.is_empty() {
            return best.1;
        }
        for row in 0..9 {
            for column in 0..9 {
                let part = vec2(column as f32, row as f32) / 8.;
                let card = at(hold(inside.min + (inside.size() - size) * part));
                let away = (column as f32 - 4.).abs() + (row as f32 - 4.).abs();
                weigh(card, hidden(card) + away);
            }
        }
        return best.1;
    };
    let gap = 1.8 * u;
    let middle = shown.center() - size * 0.5;
    let mut places = vec![];
    for y in [middle.y, shown.top(), shown.bottom() - size.y] {
        places.push(pos2(shown.right() + gap, y));
        places.push(pos2(shown.left() - size.x - gap, y));
    }
    for x in [middle.x, shown.left(), shown.right() - size.x] {
        places.push(pos2(x, shown.top() - size.y - gap));
        places.push(pos2(x, shown.bottom() + gap));
    }
    if !others.is_empty() {
        for row in 1..6 {
            for column in 1..6 {
                let part = vec2(column as f32, row as f32) / 6.;
                places.push(shown.min + (shown.size() - size) * part);
            }
        }
    }
    let own = match (others.is_empty(), small(shown)) {
        (true, _) => 3.,
        (_, true) => 30.,
        _ => 0.25,
    };
    for (rank, wished) in places.into_iter().enumerate() {
        let corner = hold(wished);
        let card = at(corner);
        let moved = (corner - wished).abs();
        let cost = shared(card, shown) * own + hidden(card) + (moved.x + moved.y) * 4.;
        weigh(card, cost + rank as f32 * 6.);
    }
    if !others.is_empty() {
        // Everything near is taken: the closest place that is free.
        for row in 0..9 {
            for column in 0..9 {
                let part = vec2(column as f32, row as f32) / 8.;
                let card = at(hold(inside.min + (inside.size() - size) * part));
                let away = card.center().distance(shown.center()) / u;
                weigh(
                    card,
                    shared(card, shown) * own + hidden(card) + 100. + 8. * away,
                );
            }
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Rect = Rect {
        min: Pos2::ZERO,
        max: Pos2::new(1920., 1080.),
    };

    #[test]
    fn a_card_stays_in_the_window_and_leaves_what_it_shows_in_sight() {
        let size = vec2(440., 220.);
        for (x, y) in [
            (0., 0.),
            (1800., 0.),
            (900., 500.),
            (1850., 1030.),
            (0., 1040.),
        ] {
            let shown = Rect::from_min_size(pos2(x, y), vec2(60., 40.));
            let card = card(Some(shown), size, SCREEN, 10., &[]);
            assert!(SCREEN.contains_rect(card), "{card}");
            assert_eq!(shared(card, shown), 0., "{shown} {card}");
        }
    }

    #[test]
    fn cards_do_not_cover_each_other() {
        let size = vec2(320., 130.);
        let mut others = vec![];
        for x in 0..5 {
            let shown = Rect::from_min_size(pos2(400. + 90. * x as f32, 400.), vec2(80., 60.));
            let rect = card(Some(shown), size, SCREEN, 10., &others);
            assert!(others.iter().all(|o: &Other| shared(o.rect, rect) == 0.));
            others.push(Other { rect, card: true });
        }
    }
}
