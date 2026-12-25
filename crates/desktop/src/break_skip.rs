//! Playback remains in chart time. Seeking across a validated empty interval
//! leaves input timestamps, judgements and the replay timeline unchanged.
use super::{Audio, Context, Settings};
use egui::Key;
use ritsu_client::Skip;

/// Seconds to press again.
const AGAIN: f64 = 2.5;

#[derive(Clone, Copy, Default)]
struct Offer {
    pass: u64,
    target: f64,
    /// Where it began to be possible.
    from: f64,
    /// Shown until then, unless the pointer moves again.
    seen: f64,
    armed: f64,
}

pub(super) fn offer(
    ctx: &Context,
    audio: &mut Audio,
    s: &Settings,
    periods: &ritsu_core::Breaks,
    first: f64,
    offset: f64,
) -> Option<Skip> {
    let position = audio.position_ms() - offset;
    let rate = f64::from(audio.speed());
    let intro = intro_target(first, position, rate);
    let target = intro.or_else(|| {
        s.skip_breaks
            .then(|| periods.target(position, rate, s.skip_to_end))
            .flatten()
    })?;
    let id = egui::Id::new("break_skip");
    let pass = ctx.cumulative_pass_nr();
    let now = ctx.input(|i| i.time);
    let mut offer = ctx
        .data(|d| d.get_temp::<Offer>(id))
        .filter(|old| old.pass + 1 == pass && old.target == target)
        .unwrap_or(Offer {
            target,
            from: position,
            seen: now + 1.,
            ..Offer::default()
        });
    offer.pass = pass;
    let low = intro.is_none();
    let area = Skip::area(ctx.screen_rect(), low);
    let (moved, asked) = ctx.input(|i| {
        let clicked = i.pointer.primary_clicked()
            && i.pointer.interact_pos().is_some_and(|p| area.contains(p));
        let key = i.events.iter().any(|e| {
            matches!(e, egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. }
                if *key == Key::Space && modifiers.is_none()
                    || *key == Key::Enter && modifiers.ctrl)
        });
        let moved = i.pointer.delta() != egui::Vec2::ZERO;
        (moved, i.focused && (clicked || key))
    });
    if moved {
        offer.seen = offer.seen.max(now + 0.7);
    }
    let mut armed = now < offer.armed;
    if asked {
        if intro.is_some() || s.skip_once || armed {
            audio.seek_with_lead_in(target + offset);
            offer.armed = 0.;
        } else {
            offer.armed = now + AGAIN;
        }
        armed = now < offer.armed;
    }
    ctx.data_mut(|d| d.insert_temp(id, offer));
    let shown =
        ritsu_framework::ui::motion::toggle(ctx, id.with("shown"), armed || now < offer.seen, 0.3);
    Some(Skip {
        left: ((target - position) / (target - offer.from).max(1.)) as f32,
        shown,
        armed,
        low,
    })
}

fn intro_target(first: f64, position: f64, rate: f64) -> Option<f64> {
    let lead = 2000. * rate.max(1.);
    let target = first - lead;
    (target > 0. && target - position > lead).then_some(target)
}
#[test]
fn intro_skip_preserves_time_to_prepare() {
    assert_eq!(intro_target(20000., 100., 1.5), Some(17000.));
    assert_eq!(intro_target(20000., 16500., 1.), None);
    assert_eq!(intro_target(1500., -1500., 1.), None);
}
