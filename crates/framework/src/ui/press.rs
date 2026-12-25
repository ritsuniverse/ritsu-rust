//! Pointer and keyboard behaviour shared by every control. The keyboard ring
//! only shows for players who use the keyboard, and Escape closes one thing at
//! a time, the most recent first.
use super::{Panel, Region, colors::LILAC, cue, motion};
use egui::{Context, CursorIcon, Event, Id, Key, Modifiers, Painter, Rect, Response, Sense, Ui};

/// What happened to a control this frame.
pub struct Press {
    pub response: Response,
    /// Fades from 0 to 1 under the pointer or with the keyboard ring.
    pub hover: f32,
    /// Shrinks a button slightly while it is held.
    pub held: f32,
    pub clicked: bool,
    pub secondary: bool,
    /// Reached with the keyboard: draw the ring.
    pub focused: bool,
}

/// Clicks follow the painted shape: slanted corners do not react. Enter and
/// Space activate the focused control, and the screen behind does not see them.
pub fn press(ui: &Ui, id: Id, panel: &Panel, rect: Rect) -> Press {
    press_with(ui, id, panel, rect, Sense::click())
}

/// With `Sense::CLICK`, the control is not a stop for Tab: rows of a list that
/// already follows the arrows, or parts of a larger control.
pub fn press_with(ui: &Ui, id: Id, panel: &Panel, rect: Rect, sense: Sense) -> Press {
    let response = ui.interact(rect, id, sense);
    let ctx = ui.ctx();
    let inside = ctx
        .pointer_latest_pos()
        .is_some_and(|p| panel.contains(Region::new(rect), p));
    let by_key = keyboard(ctx);
    if response.has_focus() && !by_key {
        // After a click elsewhere, Enter belongs to the screen again.
        response.surrender_focus();
    }
    let focused = by_key && response.has_focus();
    let pointer = response.clicked_by(egui::PointerButton::Primary);
    let key = response.clicked() && !pointer;
    if key {
        cue::pressed(ctx, id);
        ctx.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::Enter);
            i.consume_key(Modifiers::NONE, Key::Space);
        });
    }
    let over = response.hovered() && inside;
    if response.hovered() && !inside {
        cue::voice(ctx, id, cue::Voice::SILENT);
    }
    if over && sense.senses_click() {
        ctx.set_cursor_icon(CursorIcon::PointingHand);
    }
    let down = over && response.is_pointer_button_down_on();
    Press {
        hover: motion::animate(
            ctx,
            id.with("hover"),
            f32::from(over || focused),
            0.,
            0.15,
            motion::out_quint,
        ),
        held: motion::toggle(ctx, id.with("held"), down, 0.08),
        clicked: key || (pointer && inside),
        secondary: response.secondary_clicked() && inside,
        focused,
        response,
    }
}

impl Press {
    /// The ring of the focused control, in the shape of its panel.
    pub fn ring(&self, painter: &Painter, panel: Panel, rect: Rect, unit: f32) {
        if self.focused {
            panel
                .ring(0.25 * unit, LILAC)
                .paint(painter, Region::new(rect));
        }
    }
}

/// Whether the player last moved with the keyboard rather than the pointer.
pub fn keyboard(ctx: &Context) -> bool {
    let id = Id::new("ritsu-by-keyboard");
    let pass = ctx.cumulative_pass_nr();
    let (seen, was) = ctx
        .data(|d| d.get_temp::<(u64, bool)>(id))
        .unwrap_or((u64::MAX, false));
    if seen == pass {
        return was;
    }
    let now = ctx.input(|i| {
        i.events.iter().fold(was, |was, event| match event {
            Event::PointerButton { pressed: true, .. } => false,
            Event::Key {
                key: Key::Tab | Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight,
                pressed: true,
                ..
            } => true,
            _ => was,
        })
    });
    ctx.data_mut(|d| d.insert_temp(id, (pass, now)));
    now
}

#[derive(Clone, Default)]
struct Open(Vec<(Id, u64)>);

/// Call every frame while something is open: a screen, a panel, a list. Returns
/// true when Escape is meant for it, so one press never closes two things.
pub fn escape(ctx: &Context, id: Id) -> bool {
    let pass = ctx.cumulative_pass_nr();
    let last = ctx.data_mut(|d| {
        let open = &mut d.get_temp_mut_or_default::<Open>(Id::new("ritsu-escape")).0;
        open.retain(|(_, seen)| seen + 1 >= pass);
        match open.iter_mut().find(|(other, _)| *other == id) {
            Some(entry) => entry.1 = pass,
            None => open.push((id, pass)),
        }
        open.last().is_some_and(|(last, _)| *last == id)
    });
    let close = last && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    if close {
        ctx.data_mut(|d| {
            let open = d.get_temp_mut_or_default::<Open>(Id::new("ritsu-escape"));
            open.0.pop();
        });
    }
    close
}

/// Everything typed this frame, for a control that keeps the keyboard to itself.
#[derive(Default)]
pub(super) struct Keys {
    pub pressed: Vec<(Key, Modifiers)>,
    pub text: Vec<String>,
    pub copy: bool,
    pub cut: bool,
}

/// Removes the keys from the input, except those `pass` lets through.
pub(super) fn take_keys(ctx: &Context, pass: impl Fn(Key, Modifiers) -> bool) -> Keys {
    let mut keys = Keys::default();
    ctx.input_mut(|i| {
        i.events.retain(|event| {
            match event {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => {
                    keys.pressed.push((*key, *modifiers));
                    return pass(*key, *modifiers);
                }
                Event::Text(text)
                | Event::Paste(text)
                | Event::Ime(egui::ImeEvent::Commit(text)) => keys.text.push(text.clone()),
                Event::Copy => keys.copy = true,
                Event::Cut => keys.cut = true,
                _ => return true,
            }
            false
        });
    });
    keys
}

/// Keeps arrows, Tab and Escape on the focused control.
pub(super) fn hold_keys(ctx: &Context, id: Id, filter: egui::EventFilter) {
    ctx.memory_mut(|m| m.set_focus_lock_filter(id, filter));
}

#[cfg(test)]
pub(super) mod tests;
