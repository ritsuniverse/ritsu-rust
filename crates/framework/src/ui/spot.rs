//! Named places of a screen, for what points at them from outside: a guide, a
//! tour. A screen marks a part as it draws it, and nothing has to know where
//! that part is.
use egui::{Context, Id, Rect};
use std::collections::HashMap;

/// The outline of a part. A leaning one gives the box around its slant.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    #[default]
    Upright,
    Leaning,
    Round,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub rect: Rect,
    pub form: Form,
}

type Known = HashMap<&'static str, (u64, Spot)>;

fn id() -> Id {
    Id::new("ritsu-spots")
}

/// Every frame, where the part is drawn.
pub fn mark(ctx: &Context, name: &'static str, rect: Rect, form: Form) {
    if !rect.is_positive() || !rect.is_finite() {
        return;
    }
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let known = d.get_temp_mut_or_default::<Known>(id());
        known.insert(name, (pass, Spot { rect, form }));
    });
}

/// Where it is now, or nothing once it is no longer drawn.
pub fn find(ctx: &Context, name: &str) -> Option<Spot> {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| {
        let known = d.get_temp::<Known>(id())?;
        let (seen, spot) = known.get(name)?;
        (seen + 1 >= pass).then_some(*spot)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2};

    #[test]
    fn a_place_is_forgotten_when_it_is_no_longer_drawn() {
        let ctx = Context::default();
        let rect = Rect::from_min_size(pos2(1., 2.), vec2(3., 4.));
        let _ = ctx.run(Default::default(), |ctx| {
            mark(ctx, "part", rect, Form::Round);
            mark(ctx, "empty", Rect::NOTHING, Form::Upright);
        });
        let _ = ctx.run(Default::default(), |ctx| {
            assert_eq!(find(ctx, "part").unwrap().rect, rect);
            assert_eq!(find(ctx, "empty"), None);
        });
        let _ = ctx.run(Default::default(), |ctx| {
            assert_eq!(find(ctx, "part"), None);
        });
    }
}
