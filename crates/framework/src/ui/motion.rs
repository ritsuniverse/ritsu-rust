//! Interruptible animations, keyed by egui id, and the easing curves they use.
use egui::{Context, Id, LayerId, Pos2, Vec2, emath::TSTransform, layers::ShapeIdx};

/// Longest fade of the light level, in seconds.
const LIGHT: f32 = 0.12;

// Keep the last displayed value when the pointer or selection changes
// mid-animation. Applying an easing curve to a reversed clock would jump.
#[derive(Clone, Copy)]
struct Motion {
    start: f64,
    from: f32,
    value: f32,
    target: f32,
}

/// Follows the player's "Reduce animations" setting. Movements and fades then
/// reach their end at once. Call it every frame, before drawing.
pub fn set_reduced(ctx: &Context, reduced: bool) {
    if self::reduced(ctx) == reduced {
        return;
    }
    ctx.data_mut(|d| d.insert_temp(Id::new("ritsu-reduced-motion"), reduced));
    // egui's own popups and scroll areas follow too.
    let usual = egui::Style::default();
    ctx.style_mut(|style| {
        style.animation_time = if reduced { 0. } else { usual.animation_time };
        style.scroll_animation = if reduced {
            egui::style::ScrollAnimation::none()
        } else {
            usual.scroll_animation
        };
    });
}

pub fn reduced(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp(Id::new("ritsu-reduced-motion")).unwrap_or(false))
}

/// How much the interface moves, when it does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Level {
    /// Short fades: nothing changes place.
    Light,
    /// The movements of osu!lazer, with its durations.
    #[default]
    Usual,
    /// Longer ones that bounce, and more of them.
    Lively,
}

/// Set it every frame, with `set_reduced`.
pub fn set_level(ctx: &Context, level: Level) {
    ctx.data_mut(|d| d.insert_temp(Id::new("ritsu-motion-level"), level));
}

/// None when nothing moves at all.
pub fn level(ctx: &Context) -> Option<Level> {
    let level = || ctx.data(|d| d.get_temp(Id::new("ritsu-motion-level")));
    (!reduced(ctx)).then(|| level().unwrap_or_default())
}
/// Things may change place, not only fade.
pub fn moves(ctx: &Context) -> bool {
    !matches!(level(ctx), None | Some(Level::Light))
}
pub fn lively(ctx: &Context) -> bool {
    level(ctx) == Some(Level::Lively)
}

/// Seconds that a movement of the interface takes, from those of osu!lazer.
pub fn pace(ctx: &Context, seconds: f32) -> f32 {
    match level(ctx) {
        None => 0.,
        Some(Level::Light) => seconds * 0.3,
        Some(Level::Usual) => seconds,
        Some(Level::Lively) => seconds * 1.15,
    }
}

/// Where something that appears stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Come {
    /// Its opacity.
    pub shown: f32,
    /// The part of its way that is left. Below zero, it went a little too far.
    pub left: f32,
}
impl Come {
    pub const DONE: Self = Self {
        shown: 1.,
        left: 0.,
    };
    /// A movement that starts this far from its place.
    pub fn slide(self, from: Vec2) -> TSTransform {
        TSTransform::from_translation(from * self.left)
    }
    /// A growth that starts at this size.
    pub fn zoom(self, from: f32, around: Pos2) -> TSTransform {
        let scale = (1. - (1. - from) * self.left).max(0.01);
        TSTransform::new(around.to_vec2() * (1. - scale), scale)
    }
}

#[derive(Clone, Copy)]
struct Entry {
    start: f64,
    seen: u64,
    of: u64,
}

/// Seconds since something appeared. `of` is what it shows: another one starts
/// again, as well as a frame without it. Without `of`, it only starts once.
fn since(ctx: &Context, id: Id, of: Option<u64>) -> f32 {
    let now = ctx.input(|i| i.time);
    let pass = ctx.cumulative_pass_nr();
    let start = ctx.data_mut(|d| {
        let new = Entry {
            start: now,
            seen: pass,
            of: of.unwrap_or(0),
        };
        let entry = d.get_temp_mut_or_insert_with(id, || new);
        if of.is_some_and(|of| entry.seen + 1 < pass || entry.of != of) {
            *entry = new;
        }
        entry.seen = pass;
        entry.start
    });
    (now - start) as f32
}

/// Something that appears and comes from the side, with the seconds that both
/// take in osu!lazer.
pub fn come(
    ctx: &Context,
    id: Id,
    of: impl std::hash::Hash,
    delay: f32,
    fade: f32,
    travel: f32,
) -> Come {
    let since = since(ctx, id, Some(Id::new(of).value()));
    let part = |delay: f32, seconds: f32| ((since - delay) / seconds).clamp(0., 1.);
    let (come, end) = match level(ctx) {
        None => return Come::DONE,
        Some(Level::Light) => {
            let fade = fade.min(LIGHT);
            let shown = out_quint(part(0., fade));
            (Come { shown, left: 0. }, fade)
        }
        Some(Level::Usual) => {
            let shown = out_quint(part(delay, fade));
            let left = 1. - out_quint(part(delay, travel));
            (Come { shown, left }, delay + fade.max(travel))
        }
        Some(Level::Lively) => {
            let (delay, travel) = (delay * 1.7, travel * 1.4);
            let shown = out_quint(part(delay, fade));
            let left = 1.5 * (1. - out_back(part(delay, travel)));
            (Come { shown, left }, delay + fade.max(travel))
        }
    };
    if since < end {
        ctx.request_repaint();
        come
    } else {
        Come::DONE
    }
}

/// A window that opens: PopupDialog of osu!lazer grows with a small bounce.
pub fn pop(ctx: &Context, id: Id, of: impl std::hash::Hash) -> Come {
    let since = since(ctx, id, Some(Id::new(of).value()));
    let part = |seconds: f32| (since / seconds).clamp(0., 1.);
    let (come, end) = match level(ctx) {
        None => return Come::DONE,
        Some(Level::Light) => {
            let shown = out_quint(part(LIGHT));
            (Come { shown, left: 0. }, LIGHT)
        }
        Some(Level::Usual) => {
            let left = 1. - out_elastic_half(part(0.75));
            let shown = out_quint(part(0.5));
            (Come { shown, left }, 0.75)
        }
        Some(Level::Lively) => {
            let left = 1.4 * (1. - out_elastic(part(1.)));
            let shown = out_quint(part(0.4));
            (Come { shown, left }, 1.)
        }
    };
    if since < end {
        ctx.request_repaint();
        come
    } else {
        Come::DONE
    }
}

/// Only the opacity of what appears.
pub fn enter(ctx: &Context, id: Id, of: impl std::hash::Hash, duration: f32) -> f32 {
    come(ctx, id, of, 0., duration, duration).shown
}

/// A number that counts up to its value, the first time only.
/// ACCURACY_TRANSFORM_DURATION and its easing in osu!lazer.
pub fn count(ctx: &Context, id: Id) -> f32 {
    let since = since(ctx, id, None);
    let (seconds, power) = match level(ctx) {
        None => return 1.,
        Some(Level::Light) => (0.35, 5),
        Some(_) => (3., 10),
    };
    let t = (since / seconds).clamp(0., 1.);
    if t < 1. {
        ctx.request_repaint();
    }
    1. - (1. - t).powi(power)
}

/// How large a button is: it sinks while it is held and springs back, as
/// ShearedButton does in osu!lazer. The lively one also grows under the pointer.
pub fn squash(ctx: &Context, id: Id, down: bool, hover: f32) -> f32 {
    let (low, more) = match level(ctx) {
        None | Some(Level::Light) => return 1.,
        Some(Level::Usual) => (0.9, 0.),
        Some(Level::Lively) => (0.84, 0.04),
    };
    let id = id.with("squash");
    let size = if down {
        animate(ctx, id, low, 0., 2., out_quint)
    } else {
        animate(ctx, id, 1., 0., 1., out_elastic)
    };
    size + more * hover
}

/// The place in the layer where what is drawn next begins.
pub fn mark(ctx: &Context, layer: LayerId) -> ShapeIdx {
    ctx.graphics_mut(|g| g.entry(layer).next_idx())
}
/// Moves what was drawn since the mark. What reacts to the pointer is already
/// where it will be.
pub fn place(ctx: &Context, layer: LayerId, from: ShapeIdx, by: TSTransform) {
    if by == TSTransform::IDENTITY {
        return;
    }
    ctx.graphics_mut(|g| {
        let list = g.entry(layer);
        let to = list.next_idx();
        list.transform_range(from, to, by);
    });
}

/// From 0 to 1 while `on`, and back.
pub fn toggle(ctx: &Context, id: Id, on: bool, duration: f32) -> f32 {
    animate(ctx, id, f32::from(on), 0., duration, |t| t)
}

pub fn animate(
    ctx: &Context,
    id: egui::Id,
    target: f32,
    delay: f32,
    duration: f32,
    ease: fn(f32) -> f32,
) -> f32 {
    let now = ctx.input(|i| i.time);
    let still = reduced(ctx);
    let duration = match level(ctx) {
        Some(Level::Light) => duration * 0.5,
        _ => duration,
    };
    let motion = ctx.data_mut(|d| {
        let m = d.get_temp_mut_or_insert_with(id, || Motion {
            start: now,
            from: target,
            value: target,
            target,
        });
        if m.target != target {
            m.start = now + f64::from(delay);
            m.from = m.value;
            m.target = target;
        }
        let t = ((now - m.start) as f32 / duration).max(0.);
        m.value = if still || t >= 1. {
            target
        } else {
            m.from + (target - m.from) * ease(t)
        };
        *m
    });
    if motion.value != target {
        ctx.request_repaint();
    }
    motion.value
}

pub fn out_quint(t: f32) -> f32 {
    1. - (1. - t).powi(5)
}

pub fn out_expo(t: f32) -> f32 {
    1. - 2_f32.powf(-10. * t)
}

/// Goes a little too far, then comes back.
pub fn out_back(t: f32) -> f32 {
    let t = t - 1.;
    1. + 2.4 * t.powi(3) + 1.4 * t.powi(2)
}

/// OutElasticHalf of osu!framework.
pub fn out_elastic_half(t: f32) -> f32 {
    if t >= 1. {
        return 1.;
    }
    1. + 2_f32.powf(-10. * t) * ((0.5 * t - 0.075) * std::f32::consts::TAU / 0.3).sin()
}

pub fn out_elastic(t: f32) -> f32 {
    1. - 2_f32.powf(-10. * t) * (t * std::f32::consts::TAU / 0.3).cos()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(ctx: &Context, time: f64, draw: impl FnMut(&Context)) {
        let input = egui::RawInput {
            time: Some(time),
            ..Default::default()
        };
        let _ = ctx.run(input, draw);
    }

    #[test]
    fn what_appears_moves_again_only_when_it_left_or_changed() {
        let ctx = Context::default();
        let id = Id::new("it");
        let get = |time, of: u8| {
            let mut value = -1.;
            at(&ctx, time, |ctx| value = enter(ctx, id, of, 0.2));
            value
        };
        assert_eq!(get(0., 1), 0.);
        let half = get(0.1, 1);
        assert!(half > 0. && half < 1.);
        assert_eq!(get(0.5, 1), 1.);
        assert_eq!(get(0.6, 1), 1.);
        assert_eq!(get(0.7, 2), 0.);
        assert_eq!(get(1., 2), 1.);
        at(&ctx, 1.1, |_| {});
        assert_eq!(get(1.2, 2), 0.);
        set_reduced(&ctx, true);
        assert_eq!(get(1.3, 3), 1.);
        assert_eq!(level(&ctx), None);
    }

    #[test]
    fn a_count_goes_up_once() {
        let ctx = Context::default();
        let get = |time| {
            let mut value = -1.;
            at(&ctx, time, |ctx| value = count(ctx, Id::new("n")));
            value
        };
        assert_eq!(get(0.), 0.);
        assert!(get(1.) > 0.9);
        assert_eq!(get(3.), 1.);
        at(&ctx, 3.1, |_| {});
        assert_eq!(get(3.2), 1.);
    }

    #[test]
    fn each_level_moves_more_than_the_one_below() {
        let run = |level| {
            let ctx = Context::default();
            let mut all = vec![];
            for i in 0..80 {
                at(&ctx, f64::from(i) * 0.01, |ctx| {
                    match level {
                        Some(level) => set_level(ctx, level),
                        None => set_reduced(ctx, true),
                    }
                    all.push(come(ctx, Id::new("it"), 0, 0., 0.3, 0.5));
                });
            }
            all
        };
        let still = run(None);
        assert!(still.iter().all(|c| *c == Come::DONE));
        // Only a fade, and a short one.
        let light = run(Some(Level::Light));
        assert!(light.iter().all(|c| c.left == 0.) && light[0].shown == 0.);
        assert_eq!(light[13], Come::DONE);
        // From its whole way, never too far.
        let usual = run(Some(Level::Usual));
        assert_eq!(usual[0].left, 1.);
        assert!(usual.iter().all(|c| c.left >= 0.));
        // From further, and with a bounce.
        let lively = run(Some(Level::Lively));
        assert!(lively[0].left > 1.4 && lively.iter().any(|c| c.left < -0.01));
        for all in [usual, lively] {
            assert_eq!(all[79], Come::DONE);
        }
    }

    #[test]
    fn a_held_button_sinks_only_from_the_usual_level() {
        for (level, sinks) in [(Level::Light, false), (Level::Usual, true)] {
            let ctx = Context::default();
            let mut size = 1.;
            for (time, down) in [(0., false), (0.1, true), (0.6, true)] {
                at(&ctx, time, |ctx| {
                    set_level(ctx, level);
                    size = squash(ctx, Id::new("b"), down, 0.);
                });
            }
            assert_eq!(size < 0.97, sinks);
        }
    }
}
