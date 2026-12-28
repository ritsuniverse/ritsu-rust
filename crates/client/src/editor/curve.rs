//! The path of a slider, from what the file says of it.
use super::Note;

/// Points along it, in the playfield.
pub(super) fn points(note: &Note) -> Vec<[f32; 2]> {
    let mut control = vec![[note.x as f32, note.y as f32]];
    control.extend(note.points().map(|(x, y)| [x as f32, y as f32]));
    let path = match note.tail.chars().next() {
        Some('P') if control.len() == 3 => arc(&control).unwrap_or(control),
        Some('B' | 'P') => {
            let mut all = vec![control[0]];
            let mut start = 0;
            // A point that is there twice ends a curve and starts another one.
            for end in 1..control.len() {
                if end + 1 == control.len() || control[end] == control[end + 1] {
                    bezier(&control[start..=end], &mut all);
                    start = end + 1;
                }
            }
            all
        }
        _ => control,
    };
    let length = note.tail.split(',').nth(2).and_then(|l| l.parse().ok());
    cut(path, length)
}

fn bezier(control: &[[f32; 2]], out: &mut Vec<[f32; 2]>) {
    if control.len() < 2 {
        return;
    }
    let steps = 8 * control.len().min(12);
    for step in 1..=steps {
        let t = step as f32 / steps as f32;
        let mut points = control.to_vec();
        while points.len() > 1 {
            let mix = |a: f32, b: f32| a + (b - a) * t;
            points = points
                .windows(2)
                .map(|p| [mix(p[0][0], p[1][0]), mix(p[0][1], p[1][1])])
                .collect();
        }
        out.push(points[0]);
    }
}

/// The circle through three points. None when they are on a line.
fn arc(points: &[[f32; 2]]) -> Option<Vec<[f32; 2]>> {
    let [a, b, c] = [points[0], points[1], points[2]];
    let d = 2. * (a[0] * (b[1] - c[1]) + b[0] * (c[1] - a[1]) + c[0] * (a[1] - b[1]));
    if d.abs() < 1e-2 {
        return None;
    }
    let sq = |p: [f32; 2]| p[0] * p[0] + p[1] * p[1];
    let x = (sq(a) * (b[1] - c[1]) + sq(b) * (c[1] - a[1]) + sq(c) * (a[1] - b[1])) / d;
    let y = (sq(a) * (c[0] - b[0]) + sq(b) * (a[0] - c[0]) + sq(c) * (b[0] - a[0])) / d;
    let radius = (a[0] - x).hypot(a[1] - y);
    let angle = |p: [f32; 2]| (p[1] - y).atan2(p[0] - x);
    let turn = std::f32::consts::TAU;
    let start = angle(a);
    let to = |p| (angle(p) - start).rem_euclid(turn);
    // The way that goes through the middle one.
    let sweep = if to(b) < to(c) { to(c) } else { to(c) - turn };
    Some(
        (0..=48)
            .map(|i| {
                let at = start + sweep * i as f32 / 48.;
                [x + radius * at.cos(), y + radius * at.sin()]
            })
            .collect(),
    )
}

/// As long as the file says, even when its points go further.
fn cut(path: Vec<[f32; 2]>, length: Option<f32>) -> Vec<[f32; 2]> {
    let Some(mut left) = length.filter(|length| *length > 0.) else {
        return path;
    };
    let mut out = vec![path[0]];
    for pair in path.windows(2) {
        let [a, b] = [pair[0], pair[1]];
        let long = (b[0] - a[0]).hypot(b[1] - a[1]);
        if long >= left {
            let t = left / long.max(1e-3);
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
            return out;
        }
        left -= long;
        out.push(b);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(tail: &str) -> Vec<[f32; 2]> {
        points(&Note::parse(&format!("100,100,0,2,0,{tail}")).unwrap())
    }
    fn close(a: [f32; 2], b: [f32; 2]) {
        assert!((a[0] - b[0]).hypot(a[1] - b[1]) < 1., "{a:?} {b:?}");
    }

    #[test]
    fn every_kind_of_curve_goes_where_it_should() {
        close(*path("L|200:100,1,60").last().unwrap(), [160., 100.]);
        close(*path("L|200:100,1,500").last().unwrap(), [200., 100.]);
        let curve = path("B|150:0|200:100,1,900");
        close(curve[curve.len() / 2], [150., 50.]);
        // Two lines, as one of its points is there twice.
        let corner = path("B|100:200|100:200|200:200,1,900");
        assert!(corner.iter().any(|p| (p[0] - 100.).hypot(p[1] - 200.) < 1.));
        let half = path("P|150:50|200:100,1,900");
        close(half[half.len() / 2], [150., 50.]);
        close(
            *path("P|150:100|200:100,1,900").last().unwrap(),
            [200., 100.],
        );
    }
}
