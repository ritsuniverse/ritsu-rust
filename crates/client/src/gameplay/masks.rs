//! Based on OsuModBlinds and OsuModNoScope (ppy Pty Ltd, MIT).
use super::{Color32, GameplaySnapshot, Kind, Painter, Pos2, Rect};

#[derive(Default)]
pub(super) struct Blinds {
    health: Option<f32>,
    close_at: Option<f64>,
    opening: Option<(f64, f32)>,
    closure: f32,
}

impl Blinds {
    pub fn advance(&mut self, view: &GameplaySnapshot<'_>, last: Option<f64>) {
        let now = view.time_ms;
        let dt = last.map_or(200., |t| (now - t) as f32);
        let health = self.health.get_or_insert(view.health);
        *health += (view.health - *health) * (1. - (1. - (dt / 200.).clamp(0., 1.)).powi(5));

        // Snapshots expose the current break, without advance notice of the next one.
        if view.break_progress > 0. {
            let (start, from) = *self.opening.get_or_insert((now, self.closure));
            let t = ((now - start) / 1000.).clamp(0., 1.) as f32;
            self.closure = from * (1. - (std::f32::consts::FRAC_PI_2 * t).sin());
        } else {
            if self.opening.take().is_some() {
                self.close_at = Some(now + 250.);
            }
            let start = self
                .close_at
                .unwrap_or(view.first_hit_ms - view.preempt_ms + 250.);
            self.closure = out_bounce(((now - start) / 2500.).clamp(0., 1.) as f32);
        }
    }

    fn half_gap(&self, field: Rect) -> f32 {
        let h = self.health.unwrap_or(1.).clamp(0., 1.) * self.closure;
        field.width() * 0.55 * (1. - h * (0.6 * h + 0.4))
    }

    pub fn draw(&self, painter: &Painter, field: Rect, screen: Rect) {
        let half = self.half_gap(field);
        let x = field.center().x;
        let left = Pos2::new(x - half, screen.bottom());
        let right = Pos2::new(x + half, screen.top());
        for rect in [
            Rect::from_min_max(screen.min, left),
            Rect::from_min_max(right, screen.max),
        ] {
            if rect.is_positive() {
                painter.rect_filled(rect, 0, Color32::BLACK);
            }
        }
    }
}

fn out_bounce(t: f32) -> f32 {
    let (shift, floor) = if t < 1. / 2.75 {
        (0., 0.)
    } else if t < 2. / 2.75 {
        (1.5 / 2.75, 0.75)
    } else if t < 2.5 / 2.75 {
        (2.25 / 2.75, 0.9375)
    } else {
        (2.625 / 2.75, 0.984375)
    };
    (7.5625 * (t - shift).powi(2) + floor).min(1.)
}

pub(super) fn no_scope(
    view: &GameplaySnapshot<'_>,
    previous: Option<f32>,
    last: Option<f64>,
) -> f32 {
    let threshold = view.config.value("NS", "hidden_combo_count") as f32;
    let target = if view.break_progress > 0.
        || view.objects.iter().any(|o| {
            matches!(o.kind, Kind::Spinner) && (o.start - 100. ..=o.end).contains(&view.time_ms)
        }) {
        1.
    } else if threshold == 0. {
        0.
    } else {
        (1. - view.stats.combo as f32 / threshold).max(0.)
    };
    let dt = last.map_or(100., |t| (view.time_ms - t) as f32);
    let alpha = previous.unwrap_or(1.);
    alpha + (target - alpha) * (dt / 100.).clamp(0., 1.)
}

pub(super) fn classic_fade(late: f64, [_, ok, meh]: [f64; 3]) -> f32 {
    ((meh - late) / (meh - ok).max(1.)).clamp(0., 1.) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gameplay::preview::snapshot;
    use ritsu_contracts::{Object, Settings, Stats, profiles::PlayConfig};

    #[test]
    fn blinds_follow_health_open_on_break_and_bounce_back() {
        let settings = Settings::default();
        let stats = Stats::default();
        let mut v = snapshot(&settings, &stats, &[], -100.);
        let field = Rect::from_min_size(Pos2::ZERO, egui::vec2(200., 150.));
        let mut b = Blinds::default();
        let mut last = None;
        let mut gap = |ms, health, progress| {
            v.time_ms = ms;
            v.health = health;
            v.break_progress = progress;
            b.advance(&v, last);
            last = Some(ms);
            b.half_gap(field)
        };
        assert_eq!(gap(-100., 1., 0.), 110.);
        assert!(gap(2500., 1., 0.) < 0.001);
        assert!((gap(2700., 0.5, 0.) - 71.5).abs() < 0.001);
        gap(3000., 1., 1.);
        assert_eq!(gap(4000., 1., 1.), 110.);
        assert_eq!(gap(4500., 1., 0.), 110.);
        assert_eq!(gap(4750., 1., 0.), 110.);
        assert!(gap(7250., 1., 0.) < 0.001);
    }

    #[test]
    fn no_scope_reveals_cursor_on_break_and_before_spinner() {
        let settings = Settings::default();
        let stats = Stats {
            combo: 5,
            ..Default::default()
        };
        let mut config = PlayConfig::standard(0);
        config.toggle("NS");
        let spinner = [Object {
            index: 0,
            combo_start: 0.,
            decoy: None,
            flick: None,
            pos: [256., 192.],
            start: 500.,
            end: 1000.,
            number: 1,
            combo_index: 0,
            map_colour: None,
            marks: Default::default(),
            kind: Kind::Spinner,
        }];
        let mut v = snapshot(&settings, &stats, &spinner, 300.);
        v.config = &config;
        assert_eq!(no_scope(&v, None, None), 0.5);
        assert_eq!(no_scope(&v, Some(1.), Some(250.)), 0.75);
        let mut always = config.clone();
        always.set_value("NS", "hidden_combo_count", 0.);
        v.config = &always;
        assert_eq!(no_scope(&v, None, None), 0.);
        v.time_ms = 400.;
        assert_eq!(no_scope(&v, None, None), 1.);
        v.time_ms = 1001.;
        assert_eq!(no_scope(&v, None, None), 0.);
        v.break_progress = 0.2;
        assert_eq!(no_scope(&v, None, None), 1.);
    }

    #[test]
    fn classic_fades_between_ok_and_meh() {
        for (late, expected) in [(0., 1.), (80., 1.), (110., 0.5), (140., 0.), (180., 0.)] {
            assert_eq!(classic_fade(late, [30., 80., 140.]), expected);
        }
    }
}
