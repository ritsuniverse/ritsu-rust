//! Visibility effects from OsuModObjectScaleTween and OsuModFlashlight (ppy, MIT).
use super::{Color32, GameplaySnapshot, Object, Painter, Rect, point};

pub(super) fn scale(view: &GameplaySnapshot<'_>, object: &Object) -> Option<f32> {
    if object.start == view.first_hit_ms || view.time_ms >= object.start {
        return None;
    }
    if view.config.active("TP") {
        let remaining =
            ((object.start - view.time_ms) / view.preempt_ms.max(1.)).clamp(0., 1.) as f32;
        return Some(1. - 0.5 * remaining);
    }
    let code = ["GR", "DF"]
        .into_iter()
        .find(|code| view.config.active(code))?;
    let initial = view.config.value(code, "start_scale") as f32;
    let remaining = ((object.start - view.time_ms) / view.preempt_ms.max(1.)).clamp(0., 1.) as f32;
    Some(1. + (initial - 1.) * (1. - (remaining * std::f32::consts::FRAC_PI_2).cos()))
}

#[derive(Clone, Copy)]
pub(super) struct Flashlight {
    position: [f32; 2],
    radius: f32,
}

impl Flashlight {
    pub fn advance(previous: Option<Self>, view: &GameplaySnapshot<'_>, last: Option<f64>) -> Self {
        let factor = if view.break_progress > 0. {
            2.5
        } else if view.config.value("FL", "combo_based_size") == 0. {
            1.
        } else {
            match view.stats.combo {
                200.. => 0.625,
                100.. => 0.8125,
                _ => 1.,
            }
        };
        let target = 125. * factor * view.config.value("FL", "size_multiplier") as f32;
        let (Some(old), Some(last)) = (previous, last) else {
            return Self {
                position: view.cursor,
                radius: target,
            };
        };
        let dt = (view.time_ms - last).max(0.) as f32;
        let delay = (view.config.value("FL", "follow_delay") as f32).max(1.);
        let weight = 1. - (1. - (dt / delay).min(1.)).powi(2);
        let speed = 125. * 0.001875 * dt;
        Self {
            position: std::array::from_fn(|i| {
                old.position[i] + (view.cursor[i] - old.position[i]) * weight
            }),
            radius: old.radius + (target - old.radius).clamp(-speed, speed),
        }
    }

    pub fn draw(self, painter: &Painter, field: Rect, screen: Rect, tracking: bool) {
        let center = point(field, self.position[0], self.position[1]);
        let radius = self.radius * field.width() / 512.;
        let outer = (center.distance(screen.center()) + screen.size().length()).max(radius * 1.5);
        let dim = if tracking { 204 } else { 0 };
        let shade = |amount: f32| {
            Color32::from_black_alpha((dim as f32 + (255 - dim) as f32 * amount).round() as u8)
        };
        // One annular mesh, including opaque coverage beyond every corner.
        painter.geometry().rings(
            center,
            &[
                (0., shade(0.)),
                (radius * 0.6, shade(0.)),
                (radius * 0.8, shade(0.15625)),
                (radius, shade(0.5)),
                (radius * 1.2, shade(0.84375)),
                (radius * 1.4, Color32::BLACK),
                (outer, Color32::BLACK),
            ],
            radius,
            1.,
        );
    }
}

#[test]
fn flashlight_follows_with_delay_and_changes_size_at_combo_boundaries() {
    use ritsu_contracts::{Settings, Stats, mods, profiles::PlayConfig};
    let c = PlayConfig::standard(mods::FL);
    let settings = Settings::default();
    for (combo, factor) in [(99, 1.), (100, 0.8125), (199, 0.8125), (200, 0.625)] {
        let stats = Stats {
            combo,
            ..Default::default()
        };
        let mut v = super::preview::snapshot(&settings, &stats, &[], 0.);
        v.config = &c;
        let a = Flashlight::advance(None, &v, None);
        assert_eq!(a.radius, 125. * factor);
        v.time_ms = 60.;
        v.cursor[0] += 100.;
        v.break_progress = 1.;
        let b = Flashlight::advance(Some(a), &v, Some(0.));
        assert_eq!(b.position[0], a.position[0] + 75.);
        assert!(b.radius > a.radius && b.radius < 312.5);
    }
}

pub(super) fn approach_scale(c: &ritsu_contracts::profiles::PlayConfig, remaining: f32) -> f32 {
    if !c.active("AD") {
        return 1. + 3. * remaining;
    }
    let t = 1. - remaining;
    let ease = match c.value("AD", "style") as usize {
        1 => t * t * (2.70158 * t - 1.70158),
        2 => {
            if t < 0.5 {
                4. * t.powi(3)
            } else {
                1. - 4. * remaining.powi(3)
            }
        }
        3 => {
            if t < 0.5 {
                16. * t.powi(5)
            } else {
                1. - 16. * remaining.powi(5)
            }
        }
        4 => t * t,
        5 => t.powi(3),
        6 => t.powi(5),
        7 => 1. - remaining * remaining,
        8 => 1. - remaining.powi(3),
        9 => 1. - remaining.powi(5),
        _ => t,
    };
    1. + (c.value("AD", "scale") as f32 - 1.) * (1. - ease)
}
pub(super) fn transform(
    painter: &Painter,
    view: &GameplaySnapshot<'_>,
    field: Rect,
    o: &Object,
) -> Option<Painter> {
    use super::{Kind, TAU, Vec2, vec2};
    let projection = ritsu_contracts::visual_mods::Projection::at(
        view.config,
        o,
        view.time_ms,
        view.preempt_ms,
        view.cursor,
    );
    let pos = projection.point(o.pos);
    let origin = point(field, o.pos[0], o.pos[1]);
    let center = point(field, pos[0], pos[1]);
    let mut sx = projection.scale * scale(view, o).unwrap_or(1.);
    let mut sy = sx;
    let mut angle = 0.;
    if o.start != view.first_hit_ms && view.time_ms < o.start && view.config.active("SI") {
        let t = ((o.start - view.time_ms) / view.preempt_ms.max(1.)).min(1.) as f32;
        let w = (1. - (t * std::f32::consts::PI).cos()) / 2.;
        sy *= 1. - w;
        if matches!(o.kind, Kind::Circle) {
            sx *= 1. + w;
            angle = TAU * w;
        } else {
            sx = sy;
        }
    }
    if sx == 1. && sy == 1. && center == origin {
        return None;
    }
    let axis = Vec2::angled(angle);
    let x = axis * sx;
    let y = vec2(-axis.y, axis.x) * sy;
    Some(painter.transformed(center - x * origin.x - y * origin.y, x, y))
}
#[test]
fn approach_endpoints() {
    let mut c = ritsu_contracts::profiles::PlayConfig::standard(0);
    c.toggle("AD");
    c.set_value("AD", "scale", 8.);
    for i in 0..10 {
        c.set_value("AD", "style", i as f64);
        assert!((approach_scale(&c, 0.) - 1.).abs() < 1e-5);
        assert_eq!(approach_scale(&c, 1.), 8.);
    }
}

pub(super) fn appearance_reference(view: &GameplaySnapshot<'_>, o: &Object) -> f64 {
    if view.config.active("FR") {
        o.combo_start
    } else {
        o.start
    }
}
// OsuModBubbles (ppy, MIT). Derive each stage from map time for replay seeks.
pub(super) fn bubbles(painter: &Painter, view: &GameplaySnapshot<'_>, field: Rect, radius: f32) {
    use super::{PALETTE, Stroke, alpha};
    let duration = ritsu_contracts::visual_mods::bubble_duration(view.preempt_ms);
    let max_size = (1.25 + 0.005 * view.stats.combo as f32).min(1.75);
    for &(pos, result, stamp) in view.hits {
        let t = ((view.time_ms - stamp) / duration) as f32;
        if !(0.0..1.).contains(&t) {
            continue;
        }
        let pop = ((t - 0.8) * 5.).clamp(0., 1.);
        let size = if t < 0.8 {
            1. + (max_size - 1.) * t / 0.8
        } else {
            max_size * (1.5 - 0.5 * (1. - pop).powi(5))
        };
        let opacity = 1. - (1. - (1. - pop).powi(2)).sqrt();
        let center = point(field, pos[0], pos[1]);
        let r = 0.95 * radius * size;
        let color = if result == 0 {
            Color32::BLACK
        } else {
            PALETTE[stamp as usize % PALETTE.len()]
        };
        painter.circle_filled(center, r, alpha(color, opacity * 0.9));
        if result != 0 && t < 0.3 {
            let border = (1. - t / 0.3).powi(5);
            let width = radius * 0.54 * border;
            painter.circle_stroke(
                center,
                r - width * 0.5,
                Stroke::new(width, alpha(Color32::WHITE, border)),
            );
        }
    }
}
