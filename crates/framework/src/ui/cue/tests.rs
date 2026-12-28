use super::super::kit::{Button, Kind, Slider, Switch};
use super::*;
use egui::{Modifiers, PointerButton, Pos2, RawInput, Rect, Sense, Ui, pos2, vec2};

const AT: Pos2 = pos2(100., 50.);

struct Player {
    ctx: Context,
    time: f64,
}
impl Player {
    fn new() -> Self {
        Self {
            ctx: Context::default(),
            time: 0.,
        }
    }
    fn frame(&mut self, events: Vec<Event>, mut draw: impl FnMut(&mut Ui)) -> Vec<Said> {
        self.time += 0.05;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800., 600.))),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let mut said = vec![];
        let _ = self.ctx.clone().run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| draw(ui));
            said = take(ctx);
        });
        said
    }
    fn cues(&mut self, events: Vec<Event>, draw: impl FnMut(&mut Ui)) -> Vec<Cue> {
        self.frame(events, draw).iter().map(|s| s.cue).collect()
    }
    /// Without the taps of the mouse itself.
    fn click(&mut self, at: Pos2, mut draw: impl FnMut(&mut Ui)) -> Vec<Cue> {
        self.frame(vec![], &mut draw);
        self.frame(vec![Event::PointerMoved(at)], &mut draw);
        self.frame(vec![button(at, true)], &mut draw);
        let mut cues = self.cues(vec![button(at, false)], draw);
        cues.retain(|cue| *cue != Cue::Tap);
        cues
    }
}
fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}
fn key(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}
fn place() -> Rect {
    Rect::from_min_size(pos2(20., 20.), vec2(200., 60.))
}
/// A control of an older screen, which knows nothing about sounds.
fn plain(ui: &mut Ui) {
    ui.interact(place(), Id::new("plain"), Sense::click());
}

#[test]
fn any_control_answers_the_pointer_and_the_click() {
    let mut p = Player::new();
    p.frame(vec![], plain);
    assert_eq!(p.cues(vec![Event::PointerMoved(AT)], plain), [Cue::Hover]);
    let near = Event::PointerMoved(AT + vec2(5., 0.));
    assert_eq!(p.cues(vec![near], plain), [], "only when it is reached");
    assert_eq!(p.click(AT, plain), [Cue::Click]);
}

#[test]
fn the_mouse_taps_everywhere_but_only_controls_answer() {
    let mut p = Player::new();
    p.frame(vec![], plain);
    let away = pos2(500., 500.);
    p.frame(vec![Event::PointerMoved(away)], plain);
    let down = p.frame(vec![button(away, true)], plain);
    let up = p.frame(vec![button(away, false)], plain);
    assert_eq!([down.len(), up.len()], [1, 1]);
    assert!(down[0].pitch > up[0].pitch && down[0].volume > up[0].volume);
}

#[test]
fn screens_windows_and_sliders_do_not_answer_by_themselves() {
    let mut p = Player::new();
    let screen = |ui: &mut Ui| {
        ui.interact(ui.ctx().screen_rect(), Id::new("all"), Sense::click());
    };
    assert_eq!(p.click(AT, screen), []);
    let window = |ui: &mut Ui| {
        egui::Area::new(Id::new("card"))
            .fixed_pos(pos2(20., 20.))
            .show(ui.ctx(), |ui| ui.allocate_space(vec2(200., 60.)));
    };
    assert_eq!(p.click(AT, window), []);
    let handle = |ui: &mut Ui| {
        ui.interact(place(), Id::new("line"), Sense::click_and_drag());
    };
    assert_eq!(p.click(AT, handle), []);
}

#[test]
fn a_button_of_the_kit_has_its_own_sounds() {
    let mut p = Player::new();
    let mut on = true;
    let draw = |on: bool| {
        move |ui: &mut Ui| {
            let button = Button::new("Play", Kind::Normal).slanted().enabled(on);
            button.show(ui, Id::new("play"), place(), 10.);
        }
    };
    p.frame(vec![], draw(on));
    let over = p.cues(vec![Event::PointerMoved(AT)], draw(on));
    assert_eq!(over, [Cue::HoverButton]);
    assert_eq!(p.click(AT, draw(on)), [Cue::Press]);
    // The corner that the slant takes away.
    let corner = place().left_top() + vec2(1., 1.);
    assert_eq!(p.click(corner, draw(on)), []);
    on = false;
    assert_eq!(p.click(AT, draw(on)), [Cue::Refused]);
}

#[test]
fn enter_sounds_like_a_click() {
    let mut p = Player::new();
    let draw = |ui: &mut Ui| {
        Button::new("Play", Kind::Normal).show(ui, Id::new("play"), place(), 10.);
    };
    p.frame(vec![], draw);
    p.frame(vec![key(Key::Tab)], draw);
    assert_eq!(p.cues(vec![key(Key::Enter)], draw), [Cue::Press]);
}

#[test]
fn a_switch_says_which_way_it_goes() {
    let mut p = Player::new();
    let value = std::cell::Cell::new(false);
    let draw = |ui: &mut Ui| {
        let mut on = value.get();
        let _ = Switch::new("Storyboard").show(ui, Id::new("s"), place(), 10., &mut on);
        value.set(on);
    };
    assert_eq!(p.click(AT, draw), [Cue::On]);
    p.time += 1.;
    assert_eq!(p.click(AT, draw), [Cue::Off]);
}

#[test]
fn a_slider_ticks_higher_as_it_rises_and_not_too_often() {
    let mut p = Player::new();
    let value = std::cell::Cell::new(20.);
    let draw = |ui: &mut Ui| {
        let mut now = value.get();
        let _ = Slider::new("Dim", 0., 100., 1.).bare(ui, Id::new("d"), place(), 10., &mut now);
        value.set(now);
    };
    p.frame(vec![], draw);
    let mut pitches = vec![];
    p.frame(vec![Event::PointerMoved(pos2(110., 50.))], draw);
    for x in [110., 140., 170.] {
        let at = pos2(x, 50.);
        let mut events = vec![Event::PointerMoved(at)];
        if pitches.is_empty() {
            events.push(button(at, true));
        }
        let said = p.frame(events, draw);
        pitches.extend(said.iter().filter(|s| s.cue == Cue::Tick).map(|s| s.pitch));
    }
    assert_eq!(pitches.len(), 3);
    assert!(pitches.windows(2).all(|p| p[0] < p[1]), "{pitches:?}");
    let ctx = &p.ctx;
    tick(ctx, 0.3);
    state(ctx, |s| s.said.clear());
    tick(ctx, 0.4);
    assert!(state(ctx, |s| s.said.is_empty()));
}

#[test]
fn letters_are_heard_only_in_a_field() {
    let mut p = Player::new();
    let text = std::cell::RefCell::new(String::new());
    let id = Id::new("field");
    let field = |ui: &mut Ui| {
        ui.add(egui::TextEdit::singleline(&mut *text.borrow_mut()).id(id));
    };
    let letter = || vec![Event::Text("a".into())];
    assert_eq!(p.cues(letter(), field), []);
    p.ctx.memory_mut(|m| m.request_focus(id));
    p.frame(vec![], field);
    assert_eq!(p.cues(letter(), field), [Cue::Letter]);
    assert_eq!(p.cues(vec![key(Key::Backspace)], field), [Cue::Erase]);
}

#[test]
fn a_click_says_one_thing_and_nothing_is_said_twice() {
    let mut p = Player::new();
    let draw = |ui: &mut Ui| {
        let hit = ui.interact(place(), Id::new("row"), Sense::click());
        if hit.clicked() {
            play(ui.ctx(), Cue::Set);
            play(ui.ctx(), Cue::Set);
            play(ui.ctx(), Cue::PanelIn);
        }
    };
    assert_eq!(p.click(AT, draw), [Cue::Set, Cue::PanelIn]);
}
