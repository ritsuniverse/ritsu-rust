//! Line drawings on a 24 unit square, written like the preview's SVG paths.
use egui::{Color32, Painter, Pos2, Stroke, Vec2, pos2, vec2};

/// Each path starts with a move. Commands: M L H V C S A Z, in both cases.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drawing(pub &'static str);

pub const GEAR: Drawing = Drawing(
    "M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7ZM10.6 3h2.8l.5 2.6 1.9.8 2.2-1.5 2 2-1.5 2.2.8 1.9 2.7.5v2.8l-2.7.5-.8 1.9 1.5 2.2-2 2-2.2-1.5-1.9.8-.5 2.6h-2.8l-.5-2.6-1.9-.8L6 20.4l-2-2 1.5-2.2-.8-1.9L2 13.8V11l2.7-.5.8-1.9L4 6.4l2-2 2.2 1.5 1.9-.8Z",
);
pub const BACK: Drawing = Drawing("M15 5l-7 7 7 7");
pub const FOLDER: Drawing = Drawing("M3 6h6.5l2 2.5H21V19H3Z");
pub const BRUSH: Drawing =
    Drawing("M20 4 10 14M10 14c-3 0-4 2-4 4s-1.5 2-2.5 2c2 1.5 8 1.5 8.5-3 0-1.5-.8-2.7-2-3Z");
pub const CROSS: Drawing = Drawing("M6 6l12 12M18 6 6 18");
pub const PENCIL: Drawing = Drawing("M4 20l1-4.5L16.5 4 20 7.5 8.5 19ZM14 6.5l3.5 3.5");
pub const RINGS: Drawing =
    Drawing("M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16ZM12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7Z");
pub const WINDOW: Drawing = Drawing("M3 5h18v14H3ZM3 10h18M10 10v9");
pub const WAND: Drawing = Drawing("M4 20 15 9M17 3v4M15 5h4M19 11v3M17.5 12.5h3M9 4v3M7.5 5.5h3");
pub const BULB: Drawing =
    Drawing("M9 17.5h6M10 20.5h4M9 15c-1.8-1.3-3-3-3-5.5a6 6 0 0 1 12 0c0 2.5-1.2 4.2-3 5.5Z");
pub const PLAY: Drawing = Drawing("M7 4.5v15l12-7.5Z");
pub const QUEUE: Drawing = Drawing("M3 6h12M3 11h12M3 16h7M15 14.5v6l5-3Z");
pub const NOTE: Drawing = Drawing(
    "M9 18V5l11-2v13M9 18a3 2.5 0 1 1-6 0 3 2.5 0 0 1 6 0ZM20 16a3 2.5 0 1 1-6 0 3 2.5 0 0 1 6 0Z",
);
pub const TRASH: Drawing = Drawing("M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13");
pub const HOUSE: Drawing = Drawing("M3 11.5 12 4l9 7.5M5.5 10v10h13V10M10 20v-6h4v6");
pub const DOWNLOAD: Drawing = Drawing("M12 4v11M7.5 11l4.5 4.5L16.5 11M4 20h16");
pub const SEARCH: Drawing =
    Drawing("M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13ZM15.3 15.3 21 21");
pub const BELL: Drawing = Drawing("M6 16V10.5a6 6 0 0 1 12 0V16l2 2.5H4ZM10 21h4");
pub const USER: Drawing =
    Drawing("M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8ZM4 21c.5-4.5 3.5-6.5 8-6.5s7.5 2 8 6.5");
pub const CHECK: Drawing = Drawing("M4.5 12.5 10 18 20 6.5");
pub const PLUS: Drawing = Drawing("M12 5v14M5 12h14");
pub const GLOBE: Drawing = Drawing(
    "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18M3 12h18M12 3c2.6 2.6 3.8 5.7 3.8 9s-1.2 6.4-3.8 9c-2.6-2.6-3.8-5.7-3.8-9s1.2-6.4 3.8-9",
);
pub const PAUSE: Drawing = Drawing("M8 5v14M16 5v14");
pub const NEXT: Drawing = Drawing("M5 5v14l10-7ZM18.5 5v14");
pub const PREVIOUS: Drawing = Drawing("M19 5v14L9 12ZM5.5 5v14");
pub const SHUFFLE: Drawing =
    Drawing("M3 7h3.5L16 17h5M18 14l3 3-3 3M3 17h3.5l2.7-2.8M13 10l3-3h5M18 4l3 3-3 3");
pub const LIST: Drawing = Drawing("M8 6h13M8 12h13M8 18h13M3.5 6h.5M3.5 12h.5M3.5 18h.5");
pub const SOUND: Drawing =
    Drawing("M4 9.5v5h3.5L12 19V5L7.5 9.5ZM15.5 9a4 4 0 0 1 0 6M18 6.5a8 8 0 0 1 0 11");
pub const MUTE: Drawing = Drawing("M4 9.5v5h3.5L12 19V5L7.5 9.5ZM16 9.5l5 5M21 9.5l-5 5");
pub const WARNING: Drawing = Drawing("M12 4 2.5 20h19ZM12 10v5M12 17.5v.1");
#[cfg(test)]
const ALL: &[Drawing] = &[
    GEAR, BACK, FOLDER, BRUSH, CROSS, PENCIL, RINGS, WINDOW, WAND, BULB, PLAY, QUEUE, NOTE, TRASH,
    HOUSE, DOWNLOAD, SEARCH, BELL, USER, CHECK, PLUS, GLOBE, PAUSE, NEXT, PREVIOUS, SHUFFLE, LIST,
    SOUND, MUTE, WARNING,
];

impl Drawing {
    /// Centred on a point and turned by an angle in radians. The stroke width is
    /// in units of the 24 unit square.
    pub fn paint(self, p: &Painter, at: Pos2, size: f32, width: f32, color: Color32, turn: f32) {
        let scale = size / 24.;
        let pen = Stroke::new(width * scale, color);
        let (sin, cos) = turn.sin_cos();
        for line in self.lines() {
            let points: Vec<_> = line
                .into_iter()
                .map(|q| {
                    let v = (q - pos2(12., 12.)) * scale;
                    at + vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos)
                })
                .collect();
            // Round joints and ends.
            for (i, &q) in points.iter().enumerate() {
                let bend = match (i.checked_sub(1).map(|j| points[j]), points.get(i + 1)) {
                    (Some(a), Some(&b)) => (q - a).normalized().dot((b - q).normalized()),
                    _ => -1.,
                };
                if bend < 0.9 {
                    p.circle_filled(q, 0.5 * pen.width, color);
                }
            }
            p.add(egui::Shape::line(points, pen));
        }
    }

    fn lines(self) -> Vec<Vec<Pos2>> {
        let mut read = Reader(self.0);
        let mut lines: Vec<Vec<Pos2>> = vec![];
        let (mut pen, mut start) = (Pos2::ZERO, Pos2::ZERO);
        let mut control = None;
        let mut command = 'M';
        while let Some(next) = read.command(command) {
            command = next;
            let base = if command.is_ascii_lowercase() {
                pen.to_vec2()
            } else {
                Vec2::ZERO
            };
            let previous = control.take();
            let kind = command.to_ascii_uppercase();
            if kind == 'M' {
                pen = read.point() + base;
                start = pen;
                lines.push(vec![pen]);
                // Further pairs after a move are lines.
                command = if command == 'm' { 'l' } else { 'L' };
                continue;
            }
            let Some(line) = lines.last_mut() else { break };
            match kind {
                'L' => pen = read.point() + base,
                'H' => pen.x = read.number() + base.x,
                'V' => pen.y = read.number() + base.y,
                'Z' => pen = start,
                'C' | 'S' => {
                    let a = if kind == 'C' {
                        read.point() + base
                    } else {
                        previous.map_or(pen, |c| pen + (pen - c))
                    };
                    let b = read.point() + base;
                    let end = read.point() + base;
                    let from = pen;
                    line.extend((1..STEPS).map(|i| {
                        let t = i as f32 / STEPS as f32;
                        let s = 1. - t;
                        (from.to_vec2() * s * s * s
                            + a.to_vec2() * 3. * s * s * t
                            + b.to_vec2() * 3. * s * t * t
                            + end.to_vec2() * t * t * t)
                            .to_pos2()
                    }));
                    control = Some(b);
                    pen = end;
                }
                'A' => {
                    let radius = read.point().to_vec2();
                    let _rotation = read.number();
                    let (large, sweep) = (read.flag(), read.flag());
                    let end = read.point() + base;
                    arc(line, pen, end, radius, large, sweep);
                    pen = end;
                }
                _ => break,
            }
            line.push(pen);
        }
        lines
    }
}

const STEPS: usize = 10;

/// Points between two ends of an upright ellipse, both ends excluded.
fn arc(line: &mut Vec<Pos2>, from: Pos2, to: Pos2, radius: Vec2, large: bool, sweep: bool) {
    // On a unit circle, the centre is on the bisector of both ends.
    let (a, b) = (from.to_vec2() / radius, to.to_vec2() / radius);
    let half = (b - a) * 0.5;
    let away = (1. / half.length_sq() - 1.).max(0.).sqrt();
    let side = if large == sweep { 1. } else { -1. };
    let center = (a + b) * 0.5 + vec2(half.y, -half.x) * away * side;
    let first = (a - center).angle();
    let mut turn = (b - center).angle() - first;
    let full = std::f32::consts::TAU;
    if sweep && turn < 0. {
        turn += full;
    } else if !sweep && turn > 0. {
        turn -= full;
    }
    let steps = (turn.abs() * STEPS as f32 / 1.6).ceil() as usize + 1;
    line.extend((1..steps).map(|i| {
        let angle = first + turn * i as f32 / steps as f32;
        ((center + Vec2::angled(angle)) * radius).to_pos2()
    }));
}

/// Numbers may touch: "1-1.5.5" holds three.
struct Reader(&'static str);
impl Reader {
    fn skip(&mut self) {
        self.0 = self.0.trim_start_matches([' ', ',']);
    }
    /// The written command, or the last one again when a number follows.
    fn command(&mut self, last: char) -> Option<char> {
        self.skip();
        let next = self.0.chars().next()?;
        if next.is_ascii_alphabetic() {
            self.0 = &self.0[1..];
            Some(next)
        } else {
            Some(last)
        }
    }
    fn number(&mut self) -> f32 {
        self.skip();
        let mut dot = false;
        let end = self
            .0
            .char_indices()
            .find(|&(i, c)| match c {
                '-' => i > 0,
                '.' => std::mem::replace(&mut dot, true),
                _ => !c.is_ascii_digit(),
            })
            .map_or(self.0.len(), |(i, _)| i);
        let (value, rest) = self.0.split_at(end);
        self.0 = rest;
        value.parse().unwrap_or(0.)
    }
    fn flag(&mut self) -> bool {
        self.skip();
        let (value, rest) = self.0.split_at(self.0.len().min(1));
        self.0 = rest;
        value == "1"
    }
    fn point(&mut self) -> Pos2 {
        pos2(self.number(), self.number())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: Pos2, b: Pos2) -> bool {
        a.distance(b) < 0.02
    }

    #[test]
    fn straight_commands_follow_the_pen() {
        let lines = Drawing("M3 6h6.500l2 2.500H21V19H3Z").lines();
        let want = [
            (3., 6.),
            (9.5, 6.),
            (11.5, 8.5),
            (21., 8.5),
            (21., 19.),
            (3., 19.),
            (3., 6.),
        ];
        assert_eq!(lines, [want.map(|(x, y)| pos2(x, y)).to_vec()]);
    }

    #[test]
    fn numbers_may_touch_and_moves_repeat_as_lines() {
        let lines = Drawing("M6 6l12 12M18 6 6 18m1-1.5.5.5").lines();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[1], [pos2(18., 6.), pos2(6., 18.)]);
        assert_eq!(lines[2], [pos2(7., 16.5), pos2(7.5, 17.)]);
    }

    #[test]
    fn arcs_stay_on_their_circle_and_close_it() {
        let lines = Drawing("M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16Z").lines();
        let c = pos2(12., 12.);
        assert!(lines[0].len() > 16);
        assert!(lines[0].iter().all(|p| (p.distance(c) - 8.).abs() < 0.02));
        assert!(near(lines[0][0], *lines[0].last().unwrap()));
        // Both halves: the drawing reaches the left and the right side.
        for x in [4., 20.] {
            assert!(lines[0].iter().any(|p| p.distance(pos2(x, 12.)) < 0.8));
        }
    }

    #[test]
    fn curves_end_where_written() {
        let lines = Drawing("M20 4 10 14M10 14c-3 0-4 2-4 4s-1.500 2-2.500 2").lines();
        assert!(near(*lines[1].last().unwrap(), pos2(3.5, 20.)));
        assert!(lines[1].iter().any(|&p| near(p, pos2(6., 18.))));
    }

    #[test]
    fn every_bundled_drawing_stays_in_its_square() {
        for drawing in ALL {
            let lines = drawing.lines();
            assert!(!lines.is_empty(), "{drawing:?}");
            for p in lines.iter().flatten() {
                assert!(p.x >= 0. && p.x <= 24. && p.y >= 0. && p.y <= 24., "{p:?}");
            }
        }
    }
}
