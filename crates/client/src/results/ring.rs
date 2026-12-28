//! The accuracy on a circle, with the ten grades: three degrees for one per
//! cent. The last three only differ by their mods, so they follow the circle.
use super::{
    modern::{LOW, Play, change},
    simulate,
};
use crate::song_select::modern::draw::SOFT;
use egui::{Align, Align2, Color32, Id, Mesh, Painter, Pos2, Rect, Shape, Ui, Vec2, pos2, vec2};
use ritsu_contracts::simulation::Part;
use ritsu_framework::ui::spot::{self, Form};
use ritsu_framework::ui::{Gradient, Label, Panel, Region, colors::*, kit, motion, press, turned};
use ritsu_lang::{fill, tr};

/// Name, where it starts and ends in degrees, and the accuracy it asks for.
const GRADES: [(&str, f32, f32, f64); 10] = [
    ("F", 0., 150., 0.),
    ("E", 150., 180., 50.),
    ("D", 180., 210., 60.),
    ("C", 210., 240., 70.),
    ("B", 240., 270., 80.),
    ("A", 270., 285., 90.),
    ("S", 285., 300., 95.),
    ("SS", 303., 321., 100.),
    ("SSS", 321., 339., 100.),
    ("X", 339., 357., 100.),
];
pub(super) const RADIUS: f32 = 20.4;
const WIDTH: f32 = 2.4;

pub(crate) fn color(grade: &str) -> Color32 {
    let (r, g, b) = match grade {
        "F" => (150, 62, 76),
        "E" => (143, 108, 142),
        "D" => (224, 61, 80),
        "C" => (240, 168, 30),
        "B" => (47, 138, 232),
        "A" => (92, 196, 30),
        "S" => (14, 160, 178),
        "SS" => (222, 49, 154),
        "SSS" => (255, 200, 60),
        _ => (168, 190, 255),
    };
    Color32::from_rgb(r, g, b)
}

fn toward(degrees: f32) -> Vec2 {
    let (x, y) = degrees.to_radians().sin_cos();
    vec2(x, -y)
}

/// Part of a ring, with a soft edge of one pixel.
fn band(p: &Painter, c: Pos2, inside: f32, outside: f32, from: f32, to: f32, ink: Color32) {
    if to <= from {
        return;
    }
    let soft = 1. / p.pixels_per_point();
    let steps = (((to - from) / 2.).ceil() as u32).max(1);
    let mut mesh = Mesh::default();
    for i in 0..=steps {
        let along = toward(from + (to - from) * i as f32 / steps as f32);
        for (radius, ink) in [
            (inside - soft, Color32::TRANSPARENT),
            (inside, ink),
            (outside, ink),
            (outside + soft, Color32::TRANSPARENT),
        ] {
            mesh.colored_vertex(c + along * radius, ink);
        }
        if i > 0 {
            let n = 4 * i;
            for k in 0..3 {
                mesh.add_triangle(n - 4 + k, n - 3 + k, n + k);
                mesh.add_triangle(n - 3 + k, n + k, n + 1 + k);
            }
        }
    }
    p.add(Shape::mesh(mesh));
}

fn letters(p: &Painter, at: Pos2, size: Vec2, u: f32, grade: &str, lit: f32, ring: bool) {
    let area = Rect::from_center_size(at, size);
    let base = color(grade);
    let top = base.lerp_to_gamma(Color32::WHITE, 0.25);
    let fill = match grade {
        "X" => Gradient::horizontal(base, base).stops(&[
            (0., Color32::from_rgb(143, 192, 251)),
            (0.5, Color32::WHITE),
            (1., Color32::from_rgb(247, 166, 216)),
        ]),
        _ => Gradient::vertical(top, base),
    };
    let mut p = p.clone();
    p.multiply_opacity(lit);
    let panel = Panel::new(base).gradient(fill).rounded(size.y * 0.5);
    let panel = if ring {
        panel.outline(0.28 * u, Color32::WHITE)
    } else {
        panel
    };
    panel.paint(&p, Region::new(area));
    let dark = matches!(grade, "SSS" | "X");
    let ink = if dark { INK } else { Color32::WHITE };
    let label = Label::new(size.y * 0.68, ink).weight(800);
    let label = if dark {
        label
    } else {
        label.shadow(vec2(0., 0.05 * size.y), Color32::from_black_alpha(90))
    };
    label.at(&p, at, Align2::CENTER_CENTER, grade);
}

/// What the grade above asks for.
pub(super) fn next(
    grade: &str,
    accuracy: f64,
    misses: u32,
    failed: bool,
    mods: &[String],
) -> String {
    if failed {
        return tr("results.always_f").into();
    }
    let has = |code: &str| mods.iter().any(|m| m == code);
    match grade {
        "X" => return tr("results.highest").into(),
        "SSS" => return fill("results.with_mods", &[("grade", &"X"), ("mods", &"FL")]),
        "SS" => {
            let mut left: Vec<_> = ["HD", "HR"].into_iter().filter(|m| !has(m)).collect();
            if !has("DT") && !has("NC") {
                left.push("DT");
            }
            let left = left.join(" + ");
            return fill("results.with_mods", &[("grade", &"SSS"), ("mods", &left)]);
        }
        _ => {}
    }
    let at = GRADES.iter().position(|g| g.0 == grade).unwrap_or(0);
    let (up, _, _, wanted) = GRADES[at + 1];
    if accuracy >= wanted {
        let misses = ritsu_lang::count("results.without", misses as usize);
        return fill("results.but", &[("grade", &up), ("misses", &misses)]);
    }
    let gap = format!("{:.2}", (wanted - accuracy).max(0.01));
    fill("results.from", &[("n", &gap), ("grade", &up)])
}

/// `size`: of the usual one. Below it, nothing says what the next grade asks
/// for. True when the player asks for the analysis.
pub(super) fn show(ui: &Ui, c: Pos2, whole: f32, size: f32, play: &Play<'_>, come: f32) -> bool {
    let ctx = ui.ctx();
    let id = Id::new("results-ring");
    // AccuracyCircle.APPEAR_DURATION of osu!lazer, from nothing.
    let grow = motion::come(ctx, id.with("come"), 0, 0., 0.2, 0.2);
    let u = whole * size * (1. - grow.left).max(0.01);
    let area = Rect::from_center_size(c, Vec2::splat(2. * (RADIUS + 1.) * u));
    spot::mark(ctx, "results.grade", area, Form::Round);
    let disc = Panel::new(BACKGROUND).rounded(area.width() * 0.5);
    // A simulation has no analysis: its accuracy is typed there.
    let hit = play.sim.is_none().then(|| press(ui, id, &disc, area));
    let hover = hit.as_ref().map_or(0., |hit| hit.hover);
    let mut p = ui.painter().clone();
    p.multiply_opacity(come);
    let p = &p;
    let (inside, outside) = ((RADIUS - WIDTH) * u, RADIUS * u);
    let face = Color32::from_rgba_premultiplied(25, 23, 33, 236);
    p.circle_filled(c, inside, face.lerp_to_gamma(CONTROL, 0.35 * hover));

    // A value that is changed by hand is there at once.
    let turn = match play.sim {
        Some(_) => 1.,
        None => motion::count(ctx, id.with(play.view.stats.score)),
    };
    let reached = play.accuracy as f32 * 3. * turn;
    let pixel = 1.5 / u;
    for (name, from, to, _) in &GRADES[..7] {
        let ink = color(name);
        let stop = reached.clamp(*from, *to);
        band(p, c, inside, outside, *from, stop, ink);
        let rest = ink.lerp_to_gamma(BACKGROUND, 0.72);
        band(p, c, inside, outside, stop, *to, rest);
    }
    for (_, from, ..) in &GRADES[1..7] {
        band(p, c, inside, outside, from - 0.4, from + 0.4, BACKGROUND);
    }
    if play.accuracy < 100. {
        let from = (RADIUS - WIDTH - 0.5) * u;
        let to = (RADIUS + 0.5) * u;
        band(
            p,
            c,
            from,
            to,
            reached - 0.9 - pixel,
            reached + 0.9 + pixel,
            BACKGROUND,
        );
        band(p, c, from, to, reached - 0.8, reached + 0.8, Color32::WHITE);
    }
    for (i, (name, from, to, _)) in GRADES.iter().enumerate() {
        let here = *name == play.grade;
        let last = i > 6;
        let radius = if last { RADIUS } else { RADIUS + 4.9 };
        let size = if last { vec2(5.4, 3.1) } else { vec2(3.4, 2.1) };
        let size = if here { size * 1.35 } else { size };
        let at = c + toward((from + to) * 0.5) * radius * u;
        let lit = if here {
            1.
        } else if last {
            0.6
        } else {
            0.72
        };
        if last {
            let angle = ((from + to) * 0.5 - 360.).to_radians();
            turned(p, at, angle, |p| {
                letters(p, at, size * u, u, name, lit, here)
            });
        } else {
            letters(p, at, size * u, u, name, lit, here);
        }
    }

    letters(
        p,
        c - vec2(0., 5.1 * u),
        vec2(14.6, 8.3) * u,
        u,
        play.grade,
        1.,
        false,
    );
    let label = Label::new(4.4 * u, TEXT).bold().tabular();
    let center = Align2::CENTER_CENTER;
    let at = c + vec2(0., 1.8 * u);
    let text = label.at(p, at, center, &super::modern::shown(play));
    simulate::value(ui, play, Part::Accuracy, (text, Align::Center), 4.4, u);
    if let Some(gap) = play.accuracy_gap() {
        let (text, ink) = change(gap, format!("{:.2}%", gap.abs()), false);
        let label = Label::new((1.9 * u).max(1.5 * whole), ink).bold().tabular();
        label.at(p, c + vec2(0., 5.7 * u), center, &text);
    }
    if size == 1. {
        wanted(ui, c, u, play);
    }
    let Some(hit) = hit else { return false };
    if hit.focused {
        band(p, c, outside + 0.4 * u, outside + 0.7 * u, 0., 360., LILAC);
    }
    kit::tip(ui, &hit, whole, &format!("{}  A", tr("results.open")));
    hit.clicked
}

/// What the next grade asks for.
fn wanted(ui: &Ui, c: Pos2, u: f32, play: &Play<'_>) {
    let p = ui.painter();
    let view = play.view;
    let text = next(
        play.grade,
        play.accuracy,
        view.stats.misses,
        view.failed,
        &play.mods,
    );
    let mut y = c.y + 8.3 * u;
    for line in Label::new(1.6 * u, SOFT).lines(ui.ctx(), &text, 27. * u) {
        let label = Label::new(1.6 * u, if view.failed { LOW } else { SOFT });
        label.at(p, pos2(c.x, y), Align2::CENTER_CENTER, &line);
        y += 2.1 * u;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_grade_above_says_what_it_needs() {
        let mods = |list: &[&str]| list.iter().map(|m| m.to_string()).collect::<Vec<_>>();
        let text = |grade, accuracy, misses, list: &[&str]| {
            next(grade, accuracy, misses, false, &mods(list))
        };
        assert_eq!(text("A", 96.66, 4, &[]), "S without the 4 misses");
        assert_eq!(text("A", 96., 1, &[]), "S without the miss");
        assert_eq!(text("A", 94.5, 1, &[]), "0.50% from S");
        assert_eq!(text("S", 99.5, 0, &[]), "0.50% from SS");
        assert_eq!(text("SS", 100., 0, &["HR", "NC"]), "SSS with HD");
        assert_eq!(text("SSS", 100., 0, &["HD", "HR", "DT"]), "X with FL");
        assert_eq!(next("F", 99., 1, true, &[]), "A failed play is always F");
    }

    #[test]
    fn the_circle_is_whole() {
        for pair in GRADES[..7].windows(2) {
            assert_eq!(pair[0].2, pair[1].1);
            assert_eq!(pair[1].1 as f64, pair[1].3 * 3.);
        }
    }
}
