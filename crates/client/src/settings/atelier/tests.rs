use super::*;
use egui::{Event, PointerButton, RawInput};
use ritsu_contracts::run::{Element, Hud};

struct Player {
    ctx: Context,
    host: Host,
    saved: Settings,
    atelier: Atelier,
    time: f64,
    done: Done,
    /// Where the parts are when nothing was moved, in the scene.
    parts: Vec<(Slot, Rect)>,
}
const SCREEN: Rect = Rect {
    min: Pos2::ZERO,
    max: Pos2::new(1920., 1080.),
};

impl Player {
    fn new(on: Seen) -> Self {
        let mut atelier = Atelier::default();
        atelier.begin(Some(on), SCREEN);
        atelier.snap = false;
        atelier.on = on;
        let mut player = Self {
            ctx: Context::default(),
            host: Host::default(),
            saved: Settings::default(),
            atelier,
            time: 0.,
            done: Done::default(),
            parts: vec![],
        };
        let area = player.atelier.frame(SCREEN);
        let at = |x, y| Rect::from_min_size(area.min + vec2(x, y), vec2(120., 60.));
        player.parts = match on {
            Seen::Results => vec![
                (Slot::ResultHeader, at(40., 60.)),
                (Slot::ResultScore, at(300., 200.)),
                (Slot::ResultAccuracy, at(600., 340.)),
            ],
            _ => vec![(Slot::Hud(Hud::Lazer, Element::Combo), at(200., 300.))],
        };
        player.frame(vec![]);
        player.frame(vec![]);
        player
    }
    fn frame(&mut self, events: Vec<Event>) {
        self.with(events, Modifiers::NONE);
    }
    fn with(&mut self, events: Vec<Event>, modifiers: Modifiers) {
        self.time += 0.4;
        let area = self.atelier.frame(SCREEN);
        let unit = parts::unit(area);
        let sets = &self.host.now.interface;
        let seen = self.parts.iter().map(|&(slot, rect)| {
            let place = sets.placement(slot);
            let by = egui::Vec2::from(place.offset) * unit;
            arrange::Seen {
                slot,
                rect: Rect::from_center_size(rect.center() + by, rect.size() * place.scale),
                shown: parts::shows(&self.host, slot),
            }
        });
        self.atelier.found(seen.collect());
        let input = RawInput {
            screen_rect: Some(SCREEN),
            time: Some(self.time),
            events,
            modifiers,
            ..Default::default()
        };
        let _ = self.ctx.clone().run(input, |ctx| {
            let before = self.host.now.hud_look();
            self.done = self.atelier.show(ctx, &mut self.host, &self.saved);
            if self.atelier.on == Seen::Play {
                self.host.now.own_hud_look(before);
            }
        });
    }
    fn button(&mut self, pos: Pos2, pressed: bool, modifiers: Modifiers) {
        let event = Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers,
        };
        self.with(vec![event], modifiers);
    }
    fn hover(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![]);
    }
    fn click(&mut self, at: Pos2, modifiers: Modifiers) {
        self.hover(at);
        self.button(at, true, modifiers);
        self.button(at, false, modifiers);
        self.frame(vec![]);
    }
    fn drag(&mut self, from: Pos2, by: egui::Vec2) {
        self.hover(from);
        self.button(from, true, Modifiers::NONE);
        for step in 1..=4 {
            let at = from + by * (step as f32 / 4.);
            self.frame(vec![Event::PointerMoved(at)]);
        }
        self.button(from + by, false, Modifiers::NONE);
        self.frame(vec![]);
    }
    fn press(&mut self, key: Key, modifiers: Modifiers) {
        let event = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        self.with(vec![event(true)], modifiers);
        let done = self.done;
        self.with(vec![event(false)], modifiers);
        self.done = done;
    }
    fn middle(&self, n: usize) -> Pos2 {
        self.parts[n].1.center()
    }
    fn place(&self, slot: Slot) -> Placement {
        self.host.now.interface.placement(slot)
    }
}

#[test]
fn a_part_is_dragged_undone_and_saved_only_when_asked() {
    let mut p = Player::new(Seen::Results);
    let unit = parts::unit(p.atelier.frame(SCREEN));
    p.drag(p.middle(1), vec2(60., -30.));
    let moved = p.place(Slot::ResultScore).offset;
    assert!((moved[0] - 60. / unit).abs() < 0.2, "{moved:?}");
    assert!((moved[1] + 30. / unit).abs() < 0.2, "{moved:?}");
    assert!(p.host.now.interface.editable(), "a copy was made");
    assert!(!p.done.save);
    assert_eq!(p.place(Slot::ResultHeader), Placement::default());
    p.press(Key::Z, Modifiers::COMMAND);
    assert_eq!(p.host.now, p.saved, "one drag is one step");
    p.press(Key::Y, Modifiers::COMMAND);
    assert_eq!(p.place(Slot::ResultScore).offset, moved);
    p.press(Key::S, Modifiers::COMMAND);
    assert!(p.done.save && !p.done.leave);
}

#[test]
fn leaving_with_changes_asks_first() {
    let mut p = Player::new(Seen::Results);
    p.press(Key::Escape, Modifiers::NONE);
    assert!(p.done.leave, "nothing was changed");
    p.drag(p.middle(1), vec2(60., 0.));
    p.press(Key::Escape, Modifiers::NONE);
    assert!(!p.done.leave && p.atelier.chosen.is_empty());
    p.press(Key::Escape, Modifiers::NONE);
    assert!(!p.done.leave && matches!(p.atelier.ask, Some(Ask::Leave(false))));
    p.press(Key::Escape, Modifiers::NONE);
    assert!(p.atelier.ask.is_none() && !p.done.leave);
}

#[test]
fn several_parts_are_grouped_and_move_together() {
    let mut p = Player::new(Seen::Results);
    p.click(p.middle(0), Modifiers::NONE);
    p.click(p.middle(1), Modifiers::COMMAND);
    assert_eq!(p.atelier.chosen.len(), 2);
    p.press(Key::G, Modifiers::COMMAND);
    assert_eq!(p.host.now.interface.groups().len(), 1);
    p.press(Key::Escape, Modifiers::NONE);
    p.drag(p.middle(0), vec2(50., 0.));
    let [a, b] = [Slot::ResultHeader, Slot::ResultScore].map(|s| p.place(s).offset);
    assert!(a[0] > 10. && a == b, "{a:?} {b:?}");
    p.atelier.align(&mut p.host, SCREEN, 1, 0);
    p.frame(vec![]);
    let tops = [0, 1].map(|n| p.atelier.rect(p.parts[n].0).unwrap().top());
    assert!((tops[0] - tops[1]).abs() < 0.5, "{tops:?}");
}

#[test]
fn a_locked_part_stays_and_a_hidden_one_comes_back() {
    let mut p = Player::new(Seen::Results);
    let sets = &mut p.host.now.interface;
    parts::change(sets, Slot::ResultScore, |place| place.locked = true);
    p.drag(p.middle(1), vec2(60., 0.));
    assert_eq!(p.place(Slot::ResultScore).offset, [0.; 2]);
    p.click(p.middle(0), Modifiers::NONE);
    p.press(Key::Delete, Modifiers::NONE);
    assert!(!p.place(Slot::ResultHeader).visible);
    p.press(Key::Z, Modifiers::COMMAND);
    assert!(p.place(Slot::ResultHeader).visible);
}

#[test]
fn a_counter_of_the_hud_is_hidden_by_its_own_setting() {
    let mut p = Player::new(Seen::Play);
    p.click(p.middle(0), Modifiers::NONE);
    p.press(Key::ArrowRight, Modifiers::NONE);
    let slot = p.parts[0].0;
    assert_eq!(p.place(slot).offset, [2., 0.]);
    p.press(Key::Delete, Modifiers::NONE);
    assert!(!p.host.now.hud_shows(Hud::Lazer, Element::Combo));
    p.press(Key::F2, Modifiers::NONE);
    assert!(p.host.now.hud_shows(Hud::Lazer, Element::Combo));
    assert_eq!(p.place(slot), Placement::default());
}

#[test]
fn layers_go_before_the_one_they_are_dropped_on() {
    let mut p = Player::new(Seen::Results);
    let first = |p: &Player| p.atelier.all(&p.host).last().copied().unwrap();
    let front = first(&p);
    let slot = Slot::ResultHeader;
    p.atelier.drop_layer(&mut p.host, slot, Ok(front));
    assert_eq!(first(&p), slot);
    p.atelier.chosen = vec![slot];
    p.atelier.stack(&mut p.host, false);
    assert_eq!(p.atelier.all(&p.host)[0], slot);
    p.atelier.chosen = vec![Slot::ResultScore, front];
    p.atelier.group(&mut p.host);
    p.atelier.drop_layer(&mut p.host, slot, Err(0));
    assert_eq!(p.host.now.interface.groups()[0].parts.len(), 3);
    p.atelier
        .drop_layer(&mut p.host, slot, Ok(Slot::ResultCompare));
    assert_eq!(p.host.now.interface.groups()[0].parts.len(), 2);
}

#[test]
fn a_choice_is_seen_before_it_is_kept() {
    let mut p = Player::new(Seen::Results);
    p.press(Key::Tab, Modifiers::NONE);
    assert!(p.atelier.library);
    p.frame(vec![]);
    let id = Id::new(("atelier-library", Seen::Results)).with(("against", 1usize));
    let at = p.ctx.read_response(id).expect("the card").rect.center();
    p.hover(at);
    let shown = p.atelier.shown(&p.host.now, &p.saved);
    assert!(shown.play.last_attempt && !p.host.now.play.last_attempt);
    p.click(at, Modifiers::NONE);
    assert!(p.host.now.play.last_attempt);
}

#[test]
fn the_scene_keeps_the_shape_of_the_window_it_stands_for() {
    let mut atelier = Atelier::default();
    atelier.begin(None, SCREEN);
    assert_eq!(atelier.shape, 2, "the one of the player");
    for (shape, (_, ratio)) in SHAPES.into_iter().enumerate() {
        atelier.shape = shape;
        for (full, library) in [(false, false), (false, true), (true, false)] {
            atelier.full = full;
            atelier.library = library;
            let area = atelier.frame(SCREEN);
            assert!((area.width() / area.height() - ratio).abs() < 0.001);
            assert!(SCREEN.contains_rect(area.shrink(0.01)));
            assert!(area.height() > 250., "{area}");
        }
    }
    atelier.test = true;
    assert_eq!(atelier.frame(SCREEN), SCREEN);
}

#[test]
fn colours_and_points_are_read_from_what_is_given() {
    assert_eq!(crate::bench::from_hex("#FF66ab"), Some([255, 102, 171]));
    for wrong in ["", "FF66", "GG66ab", "ééé"] {
        assert_eq!(crate::bench::from_hex(wrong), None, "{wrong}");
    }
    let at = |x, y| Rect::from_center_size(pos2(x, y), vec2(10., 10.));
    assert_eq!(inspector::nearest(SCREEN, at(20., 20.)), 0);
    assert_eq!(inspector::nearest(SCREEN, at(960., 540.)), 4);
    assert_eq!(inspector::nearest(SCREEN, at(1900., 540.)), 5);
}
