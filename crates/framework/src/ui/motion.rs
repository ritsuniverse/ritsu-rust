//! Interruptible animations, keyed by egui id, and the easing curves they use.
use egui::Context;

// Keep the last displayed value when the pointer or selection changes
// mid-animation. Applying an easing curve to a reversed clock would jump.
#[derive(Clone, Copy)]
struct Motion {
    start: f64,
    from: f32,
    value: f32,
    target: f32,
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
        m.value = if t >= 1. {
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
