use super::{Button, Clock};
use crate::theme::{CONTROL, PINK, TEXT};
use egui::{Color32, Painter, Rect, Shape, Stroke, Vec2, vec2};
use std::f32::consts::TAU;

pub(super) fn paint(p: &Painter, chip: Rect, s: f32, button: Button, clock: &Clock) {
    let c = chip.center();
    let at = |x, y| c + vec2(x, y) * s;
    let stroke = Stroke::new(1.35 * s, TEXT);
    let path = |points: &[(f32, f32)]| {
        p.add(Shape::line(
            points.iter().map(|&(x, y)| at(x, y)).collect(),
            stroke,
        ));
    };
    match button {
        Button::Settings => {
            let teeth = (0..8)
                .flat_map(|i| {
                    [
                        (-0.5, 6.1),
                        (-0.24, 6.1),
                        (-0.15, 8.0),
                        (0.15, 8.0),
                        (0.24, 6.1),
                    ]
                    .map(move |(offset, r)| {
                        c + Vec2::angled((i as f32 + offset) * TAU / 8.) * r * s
                    })
                })
                .collect();
            p.add(Shape::closed_line(teeth, stroke));
            p.circle_stroke(c, 2.7 * s, stroke);
        }
        Button::Home => {
            path(&[(-8.5, -2.8), (0., -7.), (8.5, -2.8)]);
            path(&[
                (-6., -1.6),
                (-6., 6.),
                (-5., 7.),
                (5., 7.),
                (6., 6.),
                (6., -1.6),
            ]);
        }
        Button::Standard => {
            let mint = Color32::from_rgb(0, 255, 170);
            p.circle_filled(c, 5.7 * s, mint);
            p.circle_stroke(c, 8.5 * s, Stroke::new(2. * s, mint));
            p.line_segment([at(-7., 16.5), at(7., 16.5)], Stroke::new(2. * s, TEXT));
        }
        Button::Workshop => {
            path(&[
                (-2., 1.),
                (4., -7.),
                (6., -8.),
                (7., -7.),
                (6.5, -5.),
                (1., 3.),
                (-2., 1.),
            ]);
            path(&[
                (-3., 2.),
                (-5., 3.),
                (-6., 6.),
                (-8., 7.),
                (-4., 7.),
                (-1., 6.),
                (0., 4.),
                (-3., 2.),
            ]);
        }
        Button::Library => {
            path(&[(-8., 5.), (-8., -8.), (4., -8.), (4., 5.), (-8., 5.)]);
            path(&[(-4., 8.), (8., 8.), (8., -5.)]);
            path(&[(-2., 1.), (-2., -4.), (1., -5.)]);
            p.circle_filled(at(-3.3, 1.), 1.65 * s, TEXT);
        }
        Button::Music => {
            path(&[(-9., 4.), (-9., -5.), (0., -7.), (0., 2.)]);
            for (x, y) in [(-11., 4.5), (-2., 2.5)] {
                p.circle_stroke(at(x, y), 2.1 * s, stroke);
            }
            p.line_segment([at(11., -9.), at(11., 9.)], Stroke::new(2. * s, TEXT));
        }
        Button::Clock => clock.paint(p, chip, s),
        Button::Notifications => {
            path(&[
                (-7., 5.),
                (-5., 1.),
                (-4.5, -4.),
                (-3.2, -6.5),
                (0., -7.5),
                (3.2, -6.5),
                (4.5, -4.),
                (5., 1.),
                (7., 5.),
                (-7., 5.),
            ]);
            path(&[(-2., 7.), (0., 8.), (2., 7.)]);
        }
        Button::Profile => {
            let center = chip.right_center() - vec2(14., 0.) * s;
            p.text(
                at(-10., 0.),
                egui::Align2::CENTER_CENTER,
                "Local",
                egui::FontId::proportional(14. * s),
                TEXT,
            );
            p.rect_filled(
                Rect::from_center_size(center, Vec2::splat(22. * s)),
                5. * s,
                CONTROL,
            );
            p.circle_filled(center - vec2(0., 3.5) * s, 3.8 * s, TEXT);
            p.rect_filled(
                Rect::from_center_size(center + vec2(0., 4.5) * s, vec2(13., 6.) * s),
                3. * s,
                TEXT,
            );
        }
    }
}

impl Clock {
    fn paint(&self, p: &Painter, chip: Rect, s: f32) {
        let c = chip.left_center() + vec2(20., 0.) * s;
        if matches!(self.mode, 0 | 3) {
            p.circle_stroke(c, 9.5 * s, Stroke::new(1.4 * s, TEXT));
            for (period, length, color) in [(43200., 5., TEXT), (3600., 8., TEXT), (60., 9., PINK)]
            {
                let v = Vec2::angled((self.seconds as f32 / period - 0.25) * TAU);
                p.line_segment(
                    [c - v * 1.5 * s, c + v * length * s],
                    Stroke::new(1.1 * s, color),
                );
            }
        }
        if self.mode != 3 {
            let x = if self.mode == 0 { 36. } else { 10. };
            let t = chip.left_center() + vec2(x, 0.) * s;
            let runtime = self.mode < 2;
            p.text(
                t - vec2(0., if runtime { 3. } else { 0. }) * s,
                egui::Align2::LEFT_CENTER,
                &self.time,
                egui::FontId::proportional(14. * s),
                TEXT,
            );
            if runtime {
                p.text(
                    t + vec2(0., 7.5) * s,
                    egui::Align2::LEFT_CENTER,
                    &self.runtime,
                    egui::FontId::proportional(9. * s),
                    PINK,
                );
            }
        }
    }
}
