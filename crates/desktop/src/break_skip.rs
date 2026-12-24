//! Playback remains in chart time. Seeking across a validated empty interval
//! leaves input timestamps, judgements and the replay timeline unchanged.
use super::{Audio, Context, Settings};
pub(super) fn offer(
    ctx: &Context,
    audio: &mut Audio,
    s: &Settings,
    periods: &ritsu_core::Breaks,
    first: f64,
    offset: f64,
) {
    let position = audio.position_ms() - offset;
    let rate = f64::from(audio.speed());
    let intro = intro_target(first, position, rate);
    let Some(target) = intro.or_else(|| {
        if s.skip_breaks {
            periods.target(position, rate, s.skip_to_end)
        } else {
            None
        }
    }) else {
        return;
    };
    let id = egui::Id::new(("break_skip", intro.is_some()));
    let pass = ctx.cumulative_pass_nr();
    let now = ctx.input(|i| i.time);
    let mut until = ctx
        .data(|d| d.get_temp::<(u64, f64, f64)>(id))
        .filter(|&(last, t, _)| last + 1 == pass && t == target)
        .map_or(0., |v| v.2);
    let armed = now < until;
    let label = if intro.is_some() {
        "Skip intro"
    } else if armed {
        "Confirm skip"
    } else {
        "Skip break"
    };
    let rect = egui::Rect::from_min_size(
        ctx.screen_rect().right_bottom() - egui::vec2(236., 80.),
        egui::vec2(220., 55.),
    );
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, id));
    p.rect_filled(rect, 7., egui::Color32::from_black_alpha(213));
    p.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        format!("{label} · Ctrl + Enter"),
        egui::FontId::proportional(15.),
        egui::Color32::from_rgb(255, 209, 89),
    );
    let clicked = ctx.input(|i| {
        i.focused
            && ((i.pointer.primary_clicked()
                && i.pointer.interact_pos().is_some_and(|p| rect.contains(p)))
                || (i.modifiers.ctrl
                    && i.events.iter().any(|e| {
                        matches!(
                            e,
                            egui::Event::Key {
                                key: egui::Key::Enter,
                                pressed: true,
                                repeat: false,
                                ..
                            }
                        )
                    })))
    });
    if clicked {
        if intro.is_some() || s.skip_once || armed {
            audio.seek_with_lead_in(target + offset);
            until = 0.;
        } else {
            until = now + 2.5;
        }
    }
    ctx.data_mut(|d| d.insert_temp(id, (pass, target, until)));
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
