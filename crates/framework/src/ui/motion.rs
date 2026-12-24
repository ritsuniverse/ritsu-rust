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
