//! What an object does once it is judged. Durations and easings come from
//! DrawableHitCircle, DrawableSlider, the Legacy and Argon pieces and
//! DrawableOsuJudgement (ppy, MIT), on the clock of the map.
use super::{
    Color32, Object, Painter, Pos2, Stroke, WHITE, alpha, circle_number, radial_disk, shade,
};
use ritsu_contracts::{HitEffect, Judged, home::Beat};
use std::f32::consts::TAU;

/// An approach circle after the start of its object.
pub(super) const APPROACH: f64 = 50.;
/// A whole slider after its end.
pub(super) const SLIDER: f64 = 240.;
/// Its body, when it already drew back to its end.
pub(super) const BODY: f64 = 40.;
/// Its ball.
pub(super) const BALL: f64 = 50.;
/// A circle without its hit animation.
const PLAIN: f64 = 60.;
const LEGACY: f64 = 240.;
const MISSED: f64 = 100.;
/// The circle that follows a ball, next to the ball.
const FOLLOW: f32 = 2.4;

/// How far along, from 0 to 1.
fn part(ms: f64, of: f64) -> f32 {
    (ms / of.max(0.001)).clamp(0., 1.) as f32
}
/// What is left of a linear fade.
pub(super) fn left(ms: f64, of: f64) -> f32 {
    1. - part(ms, of)
}
/// Easing.Out of osu!framework.
fn out(t: f32) -> f32 {
    t * (2. - t)
}
fn out_quint(t: f32) -> f32 {
    1. - (1. - t).powi(5)
}
pub(super) fn out_elastic_half(t: f32) -> f32 {
    const PERIOD: f32 = TAU / 0.3;
    2_f32.powf(-10. * t) * ((0.5 * t - 0.075) * PERIOD).sin() + 1.
}
fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
    pub size: f32,
    pub opacity: f32,
    pub number_size: f32,
    pub number_opacity: f32,
}

/// A circle, and how long ago it was judged.
#[derive(Clone, Copy)]
pub(super) struct Circle {
    pub judged: Option<Judged>,
    pub time: f64,
    pub effect: HitEffect,
    /// The lighting of the hits is on.
    pub lit: bool,
    /// The flash of the choruses.
    pub kiai: f32,
}

impl Circle {
    /// LegacyMainCirclePiece. Any circle that was missed fades the same way.
    pub fn look(self, number_grows: bool) -> Look {
        let even = |size, opacity| Look {
            size,
            opacity,
            number_size: size,
            number_opacity: opacity,
        };
        let Some(judged) = self.judged else {
            return even(1., 1.);
        };
        let ms = self.time - judged.at;
        if self.effect == HitEffect::Instant {
            return even(1., 0.);
        }
        if judged.result == 0 {
            return even(1., left(ms, MISSED));
        }
        let plain = self.plain(ms);
        let size = 1. + 0.4 * out(part(ms, LEGACY));
        let mut look = even(size, left(ms, LEGACY) * plain);
        if !number_grows {
            look.number_size = 1.;
            look.number_opacity = plain;
            if self.effect == HitEffect::Burst {
                look.number_opacity = left(ms, LEGACY / 4.);
            }
        }
        look
    }

    fn plain(self, ms: f64) -> f32 {
        match self.effect {
            HitEffect::Classic => 1. - out(part(ms, PLAIN)),
            HitEffect::Burst => 1.,
            HitEffect::Instant => 0.,
        }
    }

    /// ArgonMainCirclePiece: the ring draws in, the rest flashes and goes.
    pub fn burst(
        self,
        painter: &Painter,
        center: Pos2,
        radius: f32,
        color: Color32,
        opacity: f32,
        number: Option<usize>,
    ) {
        const FLASH: f64 = 150.;
        let ms = self.judged.map_or(0., |judged| self.time - judged.at);
        let gone = if self.lit { 800. } else { 640. };
        let whole = opacity * self.plain(ms) * (1. - out(part(ms, gone)));
        if whole <= 0. {
            return;
        }
        let size = |ms: f64| 1. - 0.2 * out_elastic_half(part(ms, 400.));
        let fill = whole * (1. - out_quint(part(ms, FLASH)));
        let dark = shade(color, 0.2);
        if fill > 0. {
            radial_disk(
                painter,
                center,
                radius,
                &[(0., alpha(dark, fill)), (0.94, alpha(dark, fill))],
            );
        }
        // It starts a little after the ring.
        let late = ms - FLASH / 12.;
        let disk = whole * left(late - 80., FLASH);
        if disk > 0. {
            let tint = color.lerp_to_gamma(WHITE, part(late, 80.));
            let stops = [(0., alpha(tint, disk)), (0.862, alpha(tint, disk))];
            radial_disk(painter, center, radius * size(late), &stops);
        }
        if fill > 0. {
            let pale = shade(color, 0.61);
            let stops = [
                (0., alpha(dark, fill)),
                (0.38, alpha(dark, fill)),
                (0.55, alpha(pale, fill)),
                (0.56, alpha(pale, fill)),
            ];
            radial_disk(painter, center, radius, &stops);
        }
        flash_disk(painter, center, radius, color, fill * self.kiai);
        let name = whole * left(ms, FLASH / 2.);
        if let Some(number) = number.filter(|_| name > 0.) {
            circle_number(painter, center, radius, number, name);
        }
        let shine = if self.lit {
            1.
        } else {
            1. - out_quint(part(ms - FLASH, FLASH))
        };
        let shine = whole * out_quint(part(ms, FLASH)) * shine;
        if shine > 0. {
            let light = |amount: f32| {
                let [r, g, b, _] = alpha(color, shine * amount).to_array();
                Color32::from_rgb_additive(r, g, b)
            };
            let reach = if self.lit { 1.7 } else { 1.1 };
            radial_disk(
                painter,
                center,
                radius * reach,
                &[
                    (0., light(1.)),
                    (0.3, light(0.8)),
                    (0.6, light(0.35)),
                    (0.85, light(0.08)),
                    (1., Color32::TRANSPARENT),
                ],
            );
        }
        let edge = WHITE.lerp_to_gamma(alpha(color, 0.25), part(ms, 800.));
        let width = radius * 0.069;
        painter.circle_stroke(
            center,
            radius * size(ms) - width * 0.5,
            Stroke::new(width, alpha(edge, whole)),
        );
    }
}

/// DrawableOsuHitObject: grey until a press counts, a miss included.
pub(super) fn grey(before: f64) -> f32 {
    mix(195. / 255., 1., part(400. - before, 100.))
}

/// DrawableExtensions.Shake, in units of the circle.
pub(super) fn shake(ms: f64) -> f32 {
    if !(0.0..120.).contains(&ms) {
        return 0.;
    }
    8. * (TAU * ms as f32 / 60.).sin()
}

/// LegacyKiaiFlashingDrawable, and KiaiFlash without a skin: on each beat of a
/// chorus.
pub(super) fn kiai(beat: Option<Beat>, skinned: bool) -> f32 {
    const RISE: f32 = 80.;
    let Some(beat) = beat.filter(|beat| beat.kiai) else {
        return 0.;
    };
    let out_sine = |t: f32| (t.clamp(0., 1.) * TAU / 4.).sin();
    let fall = (beat.length_ms - RISE).max(RISE);
    let ms = beat.phase * beat.length_ms;
    if skinned {
        return 0.3 * (1. - out_sine(ms / fall));
    }
    // It rises before the beat.
    let due = beat.length_ms - ms;
    if due < RISE {
        return 0.25 * out_quint(1. - due / RISE);
    }
    0.25 * (1. - out_sine(ms / fall))
}

/// A light over a circle without a skin.
pub(super) fn flash_disk(
    painter: &Painter,
    center: Pos2,
    radius: f32,
    color: Color32,
    amount: f32,
) {
    if amount > 0. {
        let [r, g, b, _] = alpha(color, amount).to_array();
        let light = Color32::from_rgb_additive(r, g, b);
        radial_disk(painter, center, radius, &[(0., light), (1., light)]);
    }
}

/// The colour of the flash of a skin: never too dark to be seen.
pub(super) fn flash_colour(color: Color32) -> Color32 {
    let [r, g, b, _] = color.to_array();
    let sum = i32::from(r) + i32::from(g) + i32::from(b);
    let add = (300 - sum).clamp(25, 255) as u8;
    let [r, g, b] = [r, g, b].map(|part| part.saturating_add(add));
    Color32::from_rgb(r, g, b)
}

/// SkinnableLighting: its size next to its image, and its strength.
pub(super) fn lighting(ms: f64) -> Option<(f32, f32)> {
    if !(0.0..1400.).contains(&ms) {
        return None;
    }
    let strength = part(ms, 200.) * left(ms - 400., 1000.);
    Some((mix(0.8, 1.2, out(part(ms, 600.))), strength))
}

/// The arrow of a reversal once the ball is past: its size and what is left.
pub(super) fn arrow(ms: f64, span: f64, hit: bool) -> Option<(f32, f32)> {
    let t = part(ms, span.min(300.));
    match hit {
        _ if t >= 1. => None,
        true => Some((1. + 0.4 * out(t), 1. - out(t))),
        false => Some((1., 1. - t)),
    }
}
/// An arrow beats until then.
pub(super) fn pulse(ms: f64) -> f32 {
    const BEAT: f64 = 300.;
    mix(1.3, 1., out(part(ms.rem_euclid(BEAT), BEAT)))
}
pub(super) fn tick(ms: f64, hit: bool) -> Option<(f32, f32)> {
    let t = part(ms, 150.);
    let size = if hit { 1. + 0.5 * out(t) } else { 1. };
    (t < 1.).then(|| (size, 1. - out_quint(t)))
}

/// Since when a slider is followed, or not any more.
#[derive(Clone, Copy, Default)]
pub(super) struct Held(Option<(bool, f64)>);

impl Held {
    pub fn advance(&mut self, tracking: bool, ms: f64) {
        match self.0 {
            Some((held, _)) if held == tracking => {}
            // Already so when the view opened.
            None => self.0 = Some((tracking, f64::NEG_INFINITY)),
            _ => self.0 = Some((tracking, ms)),
        }
    }

    /// The circle that follows the ball: its size next to the full one, and
    /// its opacity. LegacyFollowCircle and ArgonFollowCircle.
    pub fn follow(self, o: &Object, ms: f64, skinned: bool) -> Option<(f32, f32)> {
        let broken = |at: f64| {
            let t = part(ms - at, 100.);
            (t < 1.).then_some((1. + t, 1. - t))
        };
        let ended = ms - o.end;
        if ended > 0. {
            let tail = o.marks.tail?;
            return match (tail.result > 0, skinned) {
                (true, true) => {
                    let t = part(ended, 200.);
                    Some((mix(1., 0.8, out(t)), 1. - t * t))
                }
                (true, false) => {
                    let size = mix(1., 1. / FOLLOW, out_quint(part(ended, 300.)));
                    Some((size, 1. - out_quint(part(ended, 150.))))
                }
                (false, true) => broken(tail.at),
                (false, false) => None,
            }
            .filter(|(_, opacity)| *opacity > 0.);
        }
        let (held, since) = self.0?;
        if held {
            let from = since.max(o.start);
            let e = ms - from;
            if !skinned {
                let t = out_quint(part(e, 300.));
                return Some((mix(1. / FOLLOW, 1., t), t));
            }
            let whole = o.end - from;
            let hit = o.marks.passed.filter(|p| p.judged.result > 0);
            let beat = hit.map_or(0., |p| left(ms - p.judged.at, 200.));
            let size = mix(0.5, 1., out(part(e, whole.min(180.))));
            let size = if size >= 1. { 1. + 0.1 * beat } else { size };
            return Some((size, part(e, whole.min(60.))));
        }
        // It was never held.
        if since <= o.start {
            return None;
        }
        if !skinned {
            let t = out_quint(part(ms - since, 150.));
            return (t < 1.).then_some((1. + 0.2 * t, 1. - t));
        }
        // A skin keeps it until something is missed.
        let passed = o.marks.passed.map(|p| p.judged);
        let missed = [passed, o.marks.tail].into_iter().flatten();
        let missed = missed.filter(|j| j.result == 0 && j.at >= since);
        match missed.map(|j| j.at).reduce(f64::min) {
            Some(at) => broken(at),
            None => Some((1., 1.)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Verdict {
    pub size: f32,
    pub opacity: f32,
    /// Below its place, in units of the playfield at the usual circle size.
    pub drop: f32,
    pub turn: f32,
}

/// LegacyJudgementPieceOld. `still`: its image moves by itself. `falls`: a
/// miss does since version 2. `seed`: which way it turns.
pub(super) fn judgement(
    ms: f64,
    hit: bool,
    still: bool,
    falls: bool,
    seed: f32,
) -> Option<Verdict> {
    const IN: f64 = 120.;
    const ALL: f64 = 1100.;
    if !(0.0..ALL).contains(&ms) {
        return None;
    }
    let mut look = Verdict {
        size: 1.,
        opacity: part(ms, IN) * left(ms - 500., 600.),
        drop: 0.,
        turn: 0.,
    };
    if still {
        return Some(look);
    }
    if hit {
        let t = (ms / IN) as f32;
        look.size = match t {
            ..0.8 => mix(0.6, 1.1, t / 0.8),
            ..1. => 1.1,
            ..1.2 => mix(1.1, 0.9, (t - 1.) / 0.2),
            ..1.4 => mix(0.95, 1., (t - 1.2) / 0.2),
            _ => 1.,
        };
        return Some(look);
    }
    look.size = mix(1.6, 1., part(ms, 100.).powi(2));
    if falls {
        look.drop = -5. + 80. * part(ms, ALL).powi(2);
    }
    let side = (seed * 12.9898).sin() * 8.6_f32.to_radians();
    look.turn = side * (part(ms, IN) + part(ms - IN, ALL - IN).powi(2));
    Some(look)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn circle(result: u32, ms: f64, effect: HitEffect) -> Circle {
        Circle {
            judged: Some(Judged { result, at: 1000. }),
            time: 1000. + ms,
            effect,
            lit: false,
            kiai: 0.,
        }
    }

    #[test]
    fn a_circle_is_grey_until_a_press_counts() {
        let dark = 195. / 255.;
        assert_eq!([grey(900.), grey(400.)], [dark; 2]);
        assert!(grey(350.) > dark && grey(350.) < 1.);
        assert_eq!([grey(300.), grey(0.), grey(-50.)], [1.; 3]);
    }

    #[test]
    fn a_shake_goes_twice_each_way_and_stops() {
        assert!((shake(15.) - 8.).abs() < 0.01 && (shake(45.) + 8.).abs() < 0.01);
        assert!((shake(75.) - 8.).abs() < 0.01);
        assert_eq!([shake(-1.), shake(0.), shake(120.)], [0.; 3]);
    }

    #[test]
    fn choruses_flash_on_the_beat() {
        let beat = |phase, kiai| {
            Some(Beat {
                index: 0,
                phase,
                length_ms: 400.,
                kiai,
            })
        };
        assert_eq!(kiai(beat(0., false), true), 0.);
        assert_eq!(kiai(None, true), 0.);
        assert_eq!(kiai(beat(0., true), true), 0.3);
        assert!(kiai(beat(0.4, true), true) < 0.15);
        assert!(kiai(beat(0.8, true), true) < 0.001);
        // Without a skin it starts 80 ms before.
        assert!(kiai(beat(0.79, true), false) < 0.01);
        assert!(kiai(beat(0.95, true), false) > 0.2);
        assert_eq!(kiai(beat(0., true), false), 0.25);
        assert_eq!(flash_colour(Color32::BLACK), Color32::from_gray(255));
        assert_eq!(
            flash_colour(Color32::from_rgb(200, 200, 240)),
            Color32::from_rgb(225, 225, 255)
        );
    }

    #[test]
    fn a_hit_circle_grows_while_it_fades_for_240_ms() {
        let look = |ms| circle(300, ms, HitEffect::Burst).look(false);
        assert_eq!((look(0.).size, look(0.).opacity), (1., 1.));
        assert!((look(120.).size - 1.3).abs() < 1e-5);
        assert!((look(120.).opacity - 0.5).abs() < 1e-5);
        assert_eq!((look(240.).size, look(240.).opacity), (1.4, 0.));
        // The number only fades, four times as fast.
        assert_eq!((look(30.).number_size, look(30.).number_opacity), (1., 0.5));
        assert_eq!(look(60.).number_opacity, 0.);
        let old = circle(300, 120., HitEffect::Burst).look(true);
        assert_eq!(
            (old.number_size, old.number_opacity),
            (old.size, old.opacity)
        );
    }

    #[test]
    fn the_classic_circle_fades_for_60_ms() {
        let look = |ms| circle(300, ms, HitEffect::Classic).look(false);
        assert!((0.1..0.3).contains(&look(30.).opacity));
        assert!((0.2..0.3).contains(&look(30.).number_opacity));
        assert_eq!((look(60.).opacity, look(60.).number_opacity), (0., 0.));
    }

    #[test]
    fn an_instant_circle_leaves_nothing() {
        for result in [0, 50, 300] {
            let look = circle(result, 0., HitEffect::Instant).look(false);
            assert_eq!((look.opacity, look.number_opacity), (0., 0.));
        }
    }

    #[test]
    fn a_missed_circle_fades_in_place_for_100_ms() {
        let look = |ms| circle(0, ms, HitEffect::Burst).look(false);
        assert_eq!((look(50.).size, look(50.).opacity), (1., 0.5));
        assert_eq!(look(100.).number_opacity, 0.);
    }

    #[test]
    fn a_judgement_stays_for_1100_ms() {
        let hit = |ms| judgement(ms, true, false, true, 3.);
        assert_eq!(hit(500.).unwrap().opacity, 1.);
        assert!((hit(800.).unwrap().opacity - 0.5).abs() < 1e-5);
        assert_eq!(hit(1100.), None);
        assert!((hit(96.).unwrap().size - 1.1).abs() < 1e-5);
        assert_eq!(hit(200.).unwrap().size, 1.);
        let miss = judgement(1099., false, false, true, 3.).unwrap();
        assert!(miss.drop > 74. && miss.turn != 0.);
        assert_eq!(judgement(1000., false, false, false, 3.).unwrap().drop, 0.);
    }

    #[test]
    fn the_follow_circle_opens_and_closes_with_the_tail() {
        let mut o = Object {
            index: 0,
            combo_start: 0.,
            decoy: None,
            flick: None,
            pos: [0.; 2],
            start: 1000.,
            end: 2000.,
            kind: ritsu_contracts::Kind::Circle,
            number: 1,
            combo_index: 0,
            map_colour: None,
            marks: Default::default(),
        };
        let mut held = Held::default();
        held.advance(false, 0.);
        assert_eq!(held.follow(&o, 1100., true), None);
        // The head was hit early: it opens at the start.
        held.advance(true, 990.);
        assert_eq!(held.follow(&o, 1000., true), Some((0.5, 0.)));
        assert_eq!(held.follow(&o, 1180., true), Some((1., 1.)));
        assert!(held.follow(&o, 1030., false).unwrap().0 < 1.);
        o.marks.tail = Some(Judged {
            result: 150,
            at: 1964.,
        });
        assert_eq!(held.follow(&o, 2200., true), None);
        let (size, opacity) = held.follow(&o, 2100., true).unwrap();
        assert!((size - 0.85).abs() < 1e-5 && (opacity - 0.75).abs() < 1e-5);
        // Let go of: a skin keeps it until the miss.
        o.marks.tail = None;
        held.advance(false, 1500.);
        assert_eq!(held.follow(&o, 1600., true), Some((1., 1.)));
        assert_eq!(held.follow(&o, 1650., false), None);
        o.marks.passed = Some(ritsu_contracts::Passed {
            judged: Judged {
                result: 0,
                at: 1700.,
            },
            pos: [0.; 2],
            reversal: false,
        });
        assert_eq!(held.follow(&o, 1750., true), Some((1.5, 0.5)));
        assert_eq!(held.follow(&o, 1800., true), None);
    }
}
