//! Lines a part sticks to while it is moved.
use egui::{Rect, Vec2, vec2};

/// Compare the moving bounds with the canvas and its visible neighbours.
/// Keep drag offsets absolute, so releasing Alt never accumulates rounding.
pub(crate) fn snap(
    moving: Rect,
    targets: impl Iterator<Item = Rect>,
    reach: f32,
) -> (Vec2, [Option<f32>; 2]) {
    let mut correction = Vec2::ZERO;
    let mut guides = [None; 2];
    let mut distance = vec2(reach, reach);
    for target in targets {
        for axis in 0..2 {
            for at in [target.min, target.center(), target.max] {
                for edge in [moving.min, moving.center(), moving.max] {
                    let delta = at[axis] - edge[axis];
                    if delta.abs() < distance[axis] {
                        correction[axis] = delta;
                        distance[axis] = delta.abs();
                        guides[axis] = Some(at[axis]);
                    }
                }
            }
        }
    }
    (correction, guides)
}

#[test]
fn closer_component_wins_over_screen_and_far_edges_are_ignored() {
    use egui::pos2;
    let area = Rect::from_min_size(pos2(0., 0.), vec2(300., 200.));
    let neighbour = Rect::from_min_size(pos2(153., 50.), vec2(35., 20.));
    let moving = Rect::from_min_size(pos2(152., 81.), vec2(42., 26.));
    assert_eq!(
        snap(moving, [area, neighbour].into_iter(), 3.5),
        (vec2(1., 0.), [Some(153.), None])
    );
}
