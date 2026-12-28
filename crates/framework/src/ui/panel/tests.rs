use super::*;
use Color32 as C;

fn rect(w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(40., 30.), vec2(w, h))
}

fn all(panel: Panel, r: Rect, dpi: f32) -> Mesh {
    let mut whole = Mesh::default();
    for mut mesh in panel.meshes(r, dpi) {
        mesh.texture_id = Default::default();
        whole.append(mesh);
    }
    whole
}

/// Surface weighted by opacity, exact for linear triangles.
fn ink(mesh: &Mesh) -> f32 {
    mesh.indices
        .chunks(3)
        .map(|t| {
            let v = [t[0], t[1], t[2]].map(|i| mesh.vertices[i as usize]);
            let (a, b) = (v[1].pos - v[0].pos, v[2].pos - v[0].pos);
            let alpha: f32 = v.iter().map(|v| v.color.a() as f32 / 255.).sum();
            (a.x * b.y - a.y * b.x).abs() * 0.5 * alpha / 3.
        })
        .sum()
}

#[test]
fn painted_surface_matches_the_exact_shape() {
    let r = rect(200., 50.);
    let slant = 10.;
    for dpi in [1., 1.25, 2.] {
        let straight = (r.width() - slant) * r.height();
        let mesh = all(Panel::new(C::WHITE).slanted(), r, dpi);
        assert!((ink(&mesh) - straight).abs() < 1.5, "{}", ink(&mesh));
        let round = straight - (4. - std::f32::consts::PI) * 12. * 12.;
        let mesh = all(Panel::new(C::WHITE).slanted().rounded(12.), r, dpi);
        assert!((ink(&mesh) - round).abs() < 4., "{} {round}", ink(&mesh));
    }
}

#[test]
fn edges_stay_within_a_pixel_of_the_rectangle() {
    let r = rect(120., 34.);
    for panel in [
        Panel::new(C::RED).slanted().rounded(6.),
        Panel::new(C::RED).corners([10., 10., 0., 0.]),
        Panel::new(C::RED).slanted().border(2., C::WHITE),
    ] {
        let limit = r.expand2(vec2(0.62, 0.501));
        let bounds = all(panel, r, 1.).calc_bounds();
        assert!(limit.contains_rect(bounds), "{bounds:?}");
        // A rounded corner stops short of a slanted side's tip.
        assert!(
            bounds.contains_rect(r.shrink2(vec2(1.5, 0.01))),
            "{bounds:?}"
        );
    }
}

#[test]
fn border_has_its_own_width_whatever_the_slant() {
    let r = rect(200., 100.);
    let mesh = all(
        Panel::new(C::TRANSPARENT).slanted().border(4., C::WHITE),
        r,
        1.,
    );
    let side = (1_f32 + SLANT * SLANT).sqrt() * 100.;
    let expected = 4. * 2. * (180. + side) - 4. * 16.;
    assert!(
        (ink(&mesh) - expected).abs() < 8.,
        "{} {expected}",
        ink(&mesh)
    );
}

#[test]
fn stops_are_exact_and_follow_the_slant() {
    let r = rect(220., 100.);
    let gradient = Gradient::horizontal(C::BLACK, C::BLACK).stops(&[
        (0., C::BLACK),
        (0.25, C::RED),
        (0.75, C::RED),
        (1., C::BLUE),
    ]);
    let panel = Panel::new(C::BLACK).gradient(gradient).slanted();
    let mesh = all(panel, r, 1.);
    // Upright width is 200. The quarter mark leans with the sides.
    for (y, x) in [(r.top() + 0.5, 109.9), (r.bottom() - 0.5, 90.1)] {
        assert!(
            mesh.vertices
                .iter()
                .any(|v| { v.color == C::RED && (v.pos - pos2(x, y)).length() < 0.2 })
        );
    }
    assert!((ink(&mesh) - 20000.).abs() < 5.);
}

#[test]
fn equal_stops_blend_over_one_physical_pixel() {
    let gradient = Gradient::vertical(C::RED, C::RED).stops(&[(0.5, C::RED), (0.5, C::BLUE)]);
    for dpi in [1., 2.] {
        let mesh = all(Panel::new(C::RED).gradient(gradient), rect(80., 40.), dpi);
        let edge = |color: C, last: bool| {
            let ys = mesh.vertices.iter().filter(|v| v.color == color);
            let ys = ys.map(|v| v.pos.y);
            if last {
                ys.fold(f32::MIN, f32::max)
            } else {
                ys.fold(f32::MAX, f32::min)
            }
        };
        assert!((edge(C::RED, true) - (50. - 0.5 / dpi)).abs() < 0.01);
        assert!((edge(C::BLUE, false) - (50. + 0.5 / dpi)).abs() < 0.01);
    }
}

#[test]
fn two_colours_never_mix_on_the_edge() {
    let r = rect(80., 40.);
    let panel = Panel::new(C::RED).corners([6., 6., 0., 0.]).slanted();
    let foot = all(
        panel.gradient(Gradient::foot(C::RED, C::BLUE, r, 4.)),
        r,
        1.,
    );
    let start = all(
        panel.gradient(Gradient::start(C::BLUE, C::RED, r, 10.)),
        r,
        1.,
    );
    let seen = |v: &&egui::epaint::Vertex| v.color == C::BLUE;
    assert!(foot.vertices.iter().any(|v| seen(&v)));
    assert!(
        foot.vertices
            .iter()
            .filter(seen)
            .all(|v| v.pos.y > r.bottom() - 4.)
    );
    assert!(start.vertices.iter().any(|v| seen(&v)));
    let edge = |y: f32| r.left() + 10. + (r.bottom() - y) * SLANT;
    assert!(
        start
            .vertices
            .iter()
            .filter(seen)
            .all(|v| v.pos.x < edge(v.pos.y))
    );
}

#[test]
fn hit_test_follows_the_visible_outline() {
    let r = rect(100., 40.);
    let region = Region::new(r);
    let panel = Panel::new(C::WHITE).slanted();
    assert!(!panel.contains(region, r.left_top() + vec2(2., 1.)));
    assert!(panel.contains(region, r.left_top() + vec2(9., 1.)));
    assert!(panel.contains(region, r.left_bottom() + vec2(1., -1.)));
    assert!(!panel.contains(region, r.right_bottom() - vec2(2., 1.)));
    let round = Panel::new(C::WHITE).corners([20., 0., 0., 0.]);
    assert!(!round.contains(region, r.left_top() + vec2(2., 2.)));
    assert!(round.contains(region, r.right_top() + vec2(-1., 1.)));
    assert!(round.contains(region, r.center()));
}

#[test]
fn pictures_cover_without_stretching_and_stay_upright() {
    let r = rect(200., 100.);
    let picture = Picture {
        texture: TextureId::User(7),
        size: vec2(100., 100.),
        tint: Gradient::horizontal(C::WHITE, C::WHITE),
    };
    let meshes = Panel::new(C::BLACK)
        .slanted()
        .picture(picture)
        .meshes(r, 1.);
    assert_eq!(meshes.len(), 2);
    assert_eq!(meshes[1].texture_id, TextureId::User(7));
    for v in &meshes[1].vertices {
        assert!((v.uv.x - (v.pos.x - r.left()) / 200.).abs() < 1e-3);
        assert!((v.uv.y - 0.5 - (v.pos.y - r.center().y) / 200.).abs() < 1e-3);
    }
}

#[test]
fn shadow_fades_out_at_the_blur_distance() {
    let r = rect(100., 100.);
    let mesh = all(
        Panel::new(C::WHITE).shadow(vec2(0., 6.), 20., C::BLACK),
        r,
        1.,
    );
    let reach = r.translate(vec2(0., 6.)).expand(20.);
    assert!((mesh.calc_bounds().bottom() - reach.bottom()).abs() < 0.1);
    for v in &mesh.vertices {
        assert!(reach.expand(0.1).contains(v.pos));
        if !r.translate(vec2(0., 6.)).expand(19.9).contains(v.pos) {
            assert_eq!(v.color.a(), 0);
        }
    }
}

#[test]
fn tiny_and_oversized_values_stay_finite() {
    for (w, h) in [(0.2, 0.2), (1., 60.), (60., 1.), (3., 3.)] {
        let panel = Panel::new(C::WHITE)
            .slanted()
            .rounded(500.)
            .border(40., C::RED)
            .shadow(vec2(1., 1.), 30., C::BLACK);
        for v in all(panel, rect(w, h), 1.25).vertices {
            assert!(v.pos.is_finite());
        }
    }
}

#[test]
fn slanted_controls_have_one_physical_pixel_of_coverage() {
    for dpi in [1., 1.25, 2.] {
        let panel = Panel::new(C::WHITE).sheared(6.12).rounded(5.1);
        let mesh = all(panel, rect(120., 34.), dpi);
        let edge = mesh.vertices.iter().find(|v| v.color.a() == 0).unwrap();
        let distance = mesh
            .vertices
            .iter()
            .filter(|v| v.color.a() > 0)
            .map(|v| v.pos.distance(edge.pos))
            .fold(f32::INFINITY, f32::min);
        assert!((distance * dpi - 1.).abs() < 0.03, "{distance} at {dpi}");
    }
}

#[test]
fn outline_stays_outside_and_keeps_the_fill_visible() {
    let r = rect(100., 40.);
    let mesh = all(Panel::new(C::TRANSPARENT).outline(3., C::WHITE), r, 1.);
    assert!(
        (ink(&mesh) - (106. * 46. - 100. * 40.)).abs() < 0.1,
        "{}",
        ink(&mesh)
    );
    assert!((mesh.calc_bounds().left() - (r.left() - 3.5)).abs() < 0.01);
}

#[test]
fn long_spectrums_keep_every_colour() {
    let stops: Vec<_> = (0..STOPS + 2)
        .map(|i| (i as f32 / 11., C::from_gray((20 * i).min(255) as u8)))
        .collect();
    let panel = Panel::new(C::RED).gradient(Gradient::horizontal(C::RED, C::RED).stops(&stops));
    let r = rect(330., 32.);
    let mesh = all(panel, r, 1.);
    for i in 1..11 {
        let x = r.left() + 30. * i as f32;
        let wanted = 20 * i as u8;
        let near = mesh.vertices.iter().filter(|v| (v.pos.x - x).abs() < 0.01);
        assert!(near.clone().count() > 0);
        assert!(
            near.clone().any(|v| v.color.r().abs_diff(wanted) <= 1),
            "{i}"
        );
    }
}

#[test]
fn one_colour_shares_its_points_between_bands() {
    let corners = 4 * 11;
    let panel = Panel::new(C::RED).rounded(20.).slanted();
    let mesh = all(panel, rect(200., 50.), 1.);
    assert!(
        mesh.vertices.len() <= 3 * corners,
        "{}",
        mesh.vertices.len()
    );
}
