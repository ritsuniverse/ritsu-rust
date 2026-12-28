use super::*;
use crate::ui::colors::PINK;
use egui::{PointerButton, Pos2, RawInput, pos2, vec2};

/// Drives a context without a window, 20 ms at a time.
pub(crate) struct Hands {
    pub ctx: Context,
    pub time: f64,
    pub pointer: Pos2,
}

impl Hands {
    pub fn new() -> Self {
        Self {
            ctx: Context::default(),
            time: 0.,
            pointer: pos2(-10., -10.),
        }
    }
    pub fn frame<R>(&mut self, events: Vec<Event>, mut run: impl FnMut(&Ui) -> R) -> R {
        self.time += 0.02;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let mut out = None;
        let _ = self.ctx.run(input, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| out = Some(run(ui)));
        });
        out.unwrap()
    }
    pub fn point(&mut self, at: Pos2) -> Vec<Event> {
        self.pointer = at;
        vec![Event::PointerMoved(at)]
    }
    pub fn button(&self, pressed: bool, button: PointerButton) -> Vec<Event> {
        vec![Event::PointerButton {
            pos: self.pointer,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        }]
    }
    /// Move, press and release, one frame each. Returns the last frame.
    pub fn click<R>(&mut self, at: Pos2, mut run: impl FnMut(&Ui) -> R) -> R {
        let events = self.point(at);
        self.frame(events, &mut run);
        let events = self.button(true, PointerButton::Primary);
        self.frame(events, &mut run);
        let events = self.button(false, PointerButton::Primary);
        self.frame(events, &mut run)
    }
    pub fn key<R>(&mut self, key: Key, run: impl FnMut(&Ui) -> R) -> R {
        self.frame(vec![down(key, Modifiers::NONE)], run)
    }
    pub fn text<R>(&mut self, text: &str, run: impl FnMut(&Ui) -> R) -> R {
        self.frame(vec![Event::Text(text.into())], run)
    }
}

pub(crate) fn down(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

const RECT: Rect = Rect {
    min: Pos2 { x: 100., y: 100. },
    max: Pos2 { x: 300., y: 150. },
};

fn slanted(ui: &Ui) -> Press {
    press(ui, Id::new("a"), &Panel::new(PINK).slanted(), RECT)
}

#[test]
fn only_the_painted_shape_reacts() {
    let mut hands = Hands::new();
    assert!(hands.click(RECT.center(), slanted).clicked);
    // Inside the rectangle, outside the slanted side.
    let corner = hands.click(pos2(103., 104.), slanted);
    assert!(!corner.clicked && corner.response.clicked());
}

#[test]
fn tab_shows_the_ring_and_a_click_hides_it() {
    let mut hands = Hands::new();
    hands.frame(vec![], slanted);
    assert!(!hands.click(RECT.center(), slanted).focused);
    hands.key(Key::Tab, slanted);
    assert!(hands.frame(vec![], slanted).focused);
    hands.click(pos2(600., 600.), slanted);
    let after = hands.frame(vec![], slanted);
    assert!(!after.focused && !after.response.has_focus());
}

#[test]
fn enter_reaches_the_focused_control_and_not_the_screen() {
    let mut hands = Hands::new();
    hands.frame(vec![], slanted);
    hands.key(Key::Tab, slanted);
    let (clicked, behind) = hands.key(Key::Enter, |ui| {
        let clicked = slanted(ui).clicked;
        (clicked, ui.input(|i| i.key_pressed(Key::Enter)))
    });
    assert!(clicked && !behind);
    // Without focus, Enter stays with the screen.
    hands.click(pos2(600., 600.), slanted);
    let (clicked, behind) = hands.key(Key::Enter, |ui| {
        let clicked = slanted(ui).clicked;
        (clicked, ui.input(|i| i.key_pressed(Key::Enter)))
    });
    assert!(!clicked && behind);
}

#[test]
fn escape_closes_one_thing_at_a_time() {
    let mut hands = Hands::new();
    let ids = ["screen", "panel", "list"].map(Id::new);
    let mut open = 1;
    let step = |hands: &mut Hands, open: &mut usize, press: bool| {
        let events = press.then(|| down(Key::Escape, Modifiers::NONE));
        let n = *open;
        let closed = hands.frame(events.into_iter().collect(), |ui| {
            ids[..n]
                .iter()
                .map(|id| escape(ui.ctx(), *id))
                .collect::<Vec<_>>()
        });
        *open -= closed.iter().filter(|c| **c).count();
    };
    step(&mut hands, &mut open, false);
    open = 2;
    step(&mut hands, &mut open, false);
    open = 3;
    step(&mut hands, &mut open, false);
    for left in [2, 1, 0] {
        step(&mut hands, &mut open, true);
        assert_eq!(open, left);
    }
}

#[test]
fn animations_resume_and_can_be_reduced() {
    let mut hands = Hands::new();
    let id = Id::new("t");
    let at = |on: bool| move |ui: &Ui| motion::toggle(ui.ctx(), id, on, 0.2);
    hands.frame(vec![], at(false));
    for _ in 0..6 {
        hands.frame(vec![], at(true));
    }
    let middle = hands.frame(vec![], at(true));
    assert!(middle > 0.4 && middle < 0.8, "{middle}");
    // Turning back starts from the last value, without a jump.
    let back = hands.frame(vec![], at(false));
    assert!((back - middle).abs() < 0.01);
    motion::set_reduced(&hands.ctx, true);
    assert_eq!(hands.frame(vec![], at(true)), 1.);
    assert_eq!(hands.frame(vec![], at(false)), 0.);
    assert_eq!(hands.ctx.style().animation_time, 0.);
    motion::set_reduced(&hands.ctx, false);
    assert!(hands.ctx.style().animation_time > 0.);
    assert!(hands.frame(vec![], at(true)) < 0.2);
}
