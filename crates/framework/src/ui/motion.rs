//! Interruptible animations, keyed by egui id, and the easing curves they use.
use egui::{Context, Id};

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

/// How far and how long what appears moves, around 1. Set it every frame too.
pub fn set_reach(ctx: &Context, reach: f32) {
    ctx.data_mut(|d| d.insert_temp(Id::new("ritsu-motion-reach"), reach));
}

/// The distance to multiply a movement by. Nothing moves without animations.
pub fn reach(ctx: &Context) -> f32 {
    if reduced(ctx) {
        return 0.;
    }
    ctx.data(|d| d.get_temp(Id::new("ritsu-motion-reach")).unwrap_or(1.))
}

#[derive(Clone, Copy)]
struct Entry {
    start: f64,
    seen: u64,
    of: u64,
}

fn entered(ctx: &Context, id: Id, of: Option<u64>, delay: f32, duration: f32) -> f32 {
    let reach = reach(ctx);
    if reach <= 0. {
        return 1.;
    }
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
    // A lively movement takes a little longer, a light one is over sooner.
    let duration = duration * (0.4 + 0.6 * reach);
    let t = (((now - start) as f32 - delay) / duration).clamp(0., 1.);
    if t < 1. {
        ctx.request_repaint();
    }
    out_quint(t)
}

/// From 0 to 1 when something appears: the first time, when it comes back after
/// a frame without it, and when `of`, what it shows, is another one.
pub fn enter(ctx: &Context, id: Id, of: impl std::hash::Hash, duration: f32) -> f32 {
    enter_after(ctx, id, of, 0., duration)
}

/// The same, a little later: the rows of a list come one after the other.
pub fn enter_after(
    ctx: &Context,
    id: Id,
    of: impl std::hash::Hash,
    delay: f32,
    duration: f32,
) -> f32 {
    entered(ctx, id, Some(Id::new(of).value()), delay, duration)
}

/// From 0 to 1 the first time only.
pub fn once(ctx: &Context, id: Id, duration: f32) -> f32 {
    entered(ctx, id, None, 0., duration)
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
        assert_eq!(reach(&ctx), 0.);
    }

    #[test]
    fn a_count_goes_up_once() {
        let ctx = Context::default();
        let get = |time| {
            let mut value = -1.;
            at(&ctx, time, |ctx| value = once(ctx, Id::new("n"), 1.));
            value
        };
        assert_eq!(get(0.), 0.);
        assert_eq!(get(2.), 1.);
        at(&ctx, 2.1, |_| {});
        assert_eq!(get(2.2), 1.);
    }

    #[test]
    fn a_light_movement_is_shorter() {
        let value = |reach| {
            let ctx = Context::default();
            set_reach(&ctx, reach);
            let mut value = 0.;
            for time in [0., 0.05] {
                at(&ctx, time, |ctx| value = enter(ctx, Id::new("it"), 0, 0.3));
            }
            value
        };
        assert!(value(0.5) > value(1.) && value(1.) > value(1.7));
    }
}
