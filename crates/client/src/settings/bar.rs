//! The order of what is on the right of the top bar, on every screen.
use crate::theme::*;
use egui::{Align2, CursorIcon, Id, Key, Modifiers, Rect, Sense, Ui, pos2, vec2};
use ritsu_contracts::interface::{BarPart, InterfaceSettings};
use ritsu_framework::ui::{Label, Panel, Region, keyboard, kit};
use ritsu_lang::tr;

fn name(part: BarPart) -> &'static str {
    tr(match part {
        BarPart::Music => "part.bar.music",
        BarPart::Clock => "part.bar.clock",
        BarPart::Profile => "part.bar.profile",
        BarPart::Notices => "part.bar.notices",
    })
}

/// A title, then one plate for each part that is dragged, 6.4 units in all.
pub(super) fn order(ui: &Ui, rect: Rect, u: f32, sets: &mut InterfaceSettings) {
    let ctx = ui.ctx();
    let mut order = sets.bar();
    let note = Label::new(1.45 * u, SECONDARY);
    let at = rect.left_top() + vec2(0., u);
    note.at(ui.painter(), at, Align2::LEFT_CENTER, tr("part.bar.order"));
    let gap = 0.6 * u;
    let width = (rect.width() - 3. * gap) / 4.;
    let cell = |i: usize| {
        let left = rect.left() + i as f32 * (width + gap);
        Rect::from_min_size(pos2(left, rect.top() + 2.6 * u), vec2(width, 3.4 * u))
    };
    let mut moves = None;
    for (i, part) in order.into_iter().enumerate() {
        // The name stays with the part, so a drag goes on when it moves.
        let id = Id::new(("bar-part", part.label()));
        let hit = ui.interact(cell(i), id, Sense::click_and_drag());
        let held = hit.dragged();
        if hit.hovered() || held {
            ctx.set_cursor_icon(if held {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            });
        }
        let shape = Panel::new(if held || hit.hovered() {
            HOVER
        } else {
            CONTROL
        });
        let shape = shape.rounded(0.6 * u);
        shape.paint(ui.painter(), Region::new(cell(i)));
        let inside = Region::new(cell(i)).pad_xy(0.4 * u, 0.);
        let label = Label::new(1.45 * u, TEXT).bold();
        label.paint(ui.painter(), inside, Align2::CENTER_CENTER, name(part));
        if hit.has_focus() && keyboard(ctx) {
            let ring = Region::new(cell(i).expand(0.3 * u));
            shape.ring(0.25 * u, LILAC).paint(ui.painter(), ring);
            let step = ctx.input_mut(|k| {
                let mut key = |key| k.consume_key(Modifiers::ALT, key);
                i32::from(key(Key::ArrowRight)) - i32::from(key(Key::ArrowLeft))
            });
            let to = i.saturating_add_signed(step as isize);
            if step != 0 && to < order.len() {
                moves = Some((i, to));
            }
        }
        if held && let Some(at) = hit.interact_pointer_pos() {
            let to = (0..order.len()).find(|to| cell(*to).x_range().contains(at.x));
            moves = to.filter(|to| *to != i).map(|to| (i, to)).or(moves);
        }
    }
    if let Some((from, to)) = moves {
        if from < to {
            order[from..=to].rotate_left(1);
        } else {
            order[to..=from].rotate_right(1);
        }
        sets.make_editable();
        sets.set_bar(order);
    }
    if sets.bar() != BarPart::USUAL {
        let right = pos2(rect.right(), rect.top() + u);
        if kit::reset(ui, Id::new("bar-part-usual"), right, u) {
            sets.set_bar(BarPart::USUAL);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, PointerButton, Pos2};

    #[test]
    fn dragging_a_part_of_the_bar_moves_it() {
        use BarPart::{Clock, Music, Notices, Profile};
        let ctx = egui::Context::default();
        let mut sets = InterfaceSettings::default();
        let area = Rect::from_min_size(pos2(0., 0.), vec2(400., 64.));
        let frame = |sets: &mut InterfaceSettings, events: Vec<Event>| {
            let input = egui::RawInput {
                screen_rect: Some(area),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                let panel = egui::CentralPanel::default().frame(egui::Frame::NONE);
                panel.show(ctx, |ui| order(ui, area, 10., sets));
            });
        };
        let button = |pos: Pos2, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let (bell, music) = (pos2(350., 40.), pos2(40., 40.));
        frame(&mut sets, vec![]);
        frame(&mut sets, vec![Event::PointerMoved(bell)]);
        frame(&mut sets, vec![button(bell, true)]);
        frame(&mut sets, vec![Event::PointerMoved(music)]);
        frame(&mut sets, vec![Event::PointerMoved(music)]);
        assert_eq!(sets.bar(), [Notices, Music, Clock, Profile]);
        assert!(sets.editable(), "a preset is copied first");
        frame(&mut sets, vec![button(music, false)]);
        assert_eq!(sets.bar(), [Notices, Music, Clock, Profile]);
    }
}
