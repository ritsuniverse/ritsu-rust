use super::*;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Vec2, pos2, vec2};
use ritsu_framework::ui::{painted, spot::Form};

/// A screen that only marks its parts, and counts what reaches it.
struct Player {
    ctx: Context,
    guide: Guide,
    facts: Facts,
    style: Style,
    /// The parts of the screen are drawn.
    drawn: bool,
    size: Vec2,
    time: f64,
    keys: usize,
    clicks: usize,
}

impl Player {
    fn new(place: Place, style: Style) -> Self {
        let mut player = Self {
            ctx: Context::default(),
            guide: Guide {
                live: true,
                ..Default::default()
            },
            facts: Facts {
                place: Some(place),
                ..Default::default()
            },
            style,
            drawn: true,
            size: vec2(1920., 1080.),
            time: 0.,
            keys: 0,
            clicks: 0,
        };
        player.frame(vec![]);
        player
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.1;
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let Self {
            ctx, guide, facts, ..
        } = self;
        let (mut keys, mut clicks) = (0, 0);
        let u = self.size.x / 192.;
        let style = self.style;
        let drawn = self.drawn;
        let _ = ctx.run(raw, |ctx| {
            if guide.open.as_ref().is_some_and(Open::waits) {
                let deaf = crate::without_input(ctx);
                guide.held = Some(ctx.input_mut(|input| std::mem::replace(input, deaf)));
            }
            for (i, step) in steps(facts.place.unwrap())
                .iter()
                .enumerate()
                .filter(|_| drawn)
            {
                for name in step.at {
                    let corner = pos2(10. + 25. * i as f32, 12. + 12. * i as f32) * u;
                    let rect = Rect::from_min_size(corner, vec2(16., 8.) * u);
                    spot::mark(ctx, name, rect, Form::Upright);
                }
            }
            keys += ctx.input(|i| {
                i.events
                    .iter()
                    .filter(|e| matches!(e, Event::Key { .. }))
                    .count()
            });
            clicks += usize::from(ctx.input(|i| i.pointer.primary_clicked()));
            if let Some(input) = guide.held.take() {
                ctx.input_mut(|now| *now = input);
            }
            guide.follow(ctx, facts, true, style);
            guide.show(ctx, facts);
        });
        self.keys += keys;
        self.clicks += clicks;
    }

    fn rest(&mut self) {
        for _ in 0..12 {
            self.frame(vec![]);
        }
    }
    fn key(&mut self, key: Key) {
        self.frame(vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]);
    }
    fn click(&mut self, text: &str) {
        self.rest();
        let at = self.texts().into_iter().find(|t| t.text == text);
        let pos = at
            .unwrap_or_else(|| panic!("{text} is not there"))
            .rect
            .center();
        self.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
    }
    fn texts(&mut self) -> Vec<ritsu_framework::ui::Painted> {
        painted(&self.ctx);
        self.frame(vec![]);
        painted(&self.ctx)
    }
    fn says(&mut self, text: &str) -> bool {
        self.texts().iter().any(|t| t.text == text)
    }
    fn at(&self) -> Option<usize> {
        self.guide.open.as_ref().map(|open| open.at)
    }
}

#[test]
fn every_guide_fits_at_every_size_in_every_language() {
    for (language, _) in ritsu_lang::all() {
        ritsu_lang::with(language, || {
            for size in [
                vec2(1920., 1080.),
                vec2(1024., 768.),
                vec2(2560., 1080.),
                vec2(760., 720.),
            ] {
                for style in [Style::Steps, Style::All, Style::Try] {
                    for place in Place::ALL {
                        let mut p = Player::new(place, style);
                        p.size = size;
                        p.rest();
                        let screen = Rect::from_min_size(Pos2::ZERO, size).expand(1.);
                        while p.at().is_some() {
                            p.rest();
                            let Some(at) = p.at() else { break };
                            for t in p.texts() {
                                let what = format!(
                                    "{language} {size} {place:?} {style:?} {at} {}",
                                    t.text
                                );
                                assert!(!t.cut, "cut: {what}");
                                assert!(screen.contains_rect(t.rect), "outside: {what}");
                            }
                            let facts = p.facts.clone();
                            p.guide.go(&p.ctx.clone(), 1, &facts);
                        }
                    }
                }
            }
        });
    }
}

#[test]
fn every_step_has_its_texts() {
    for (language, _) in ritsu_lang::all() {
        ritsu_lang::with(language, || {
            for place in Place::ALL {
                assert!(!place.name().starts_with("guide."));
                for step in steps(place) {
                    for key in steps::keys(step) {
                        assert_ne!(tr(key), key, "{language}");
                    }
                }
            }
        });
    }
}

#[test]
fn it_opens_once_and_keeps_the_screen_waiting() {
    let mut p = Player::new(Place::Home, Style::Steps);
    assert_eq!(p.at(), None, "the screen settles first");
    p.rest();
    assert_eq!(p.at(), Some(0));
    p.key(Key::ArrowRight);
    p.key(Key::P);
    p.key(Key::ArrowLeft);
    assert_eq!(p.at(), Some(0));
    p.click("Next");
    assert_eq!(p.at(), Some(1));
    p.key(Key::Escape);
    assert_eq!((p.at(), p.keys, p.clicks), (None, 0, 0));
    p.guide.tried = None;
    p.rest();
    assert_eq!(p.at(), None, "seen");
    p.key(Key::P);
    assert_eq!(p.keys, 1, "the screen reacts again");
}

#[test]
fn a_click_on_what_is_shown_goes_on_and_beside_it_does_nothing() {
    let mut p = Player::new(Place::Home, Style::Steps);
    p.rest();
    let click = |p: &mut Player, pos| {
        for pressed in [true, false] {
            p.frame(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                },
            ]);
        }
    };
    click(&mut p, pos2(1700., 1000.));
    assert_eq!(p.at(), Some(0));
    click(&mut p, pos2(180., 160.));
    assert_eq!(p.at(), Some(1));
}

#[test]
fn it_can_be_turned_off_from_the_first_card() {
    let mut p = Player::new(Place::Select, Style::Steps);
    p.rest();
    p.click("Turn off guides");
    assert_eq!(p.at(), None);
    assert!(p.guide.off);
}

#[test]
fn any_key_closes_the_whole_view() {
    let mut p = Player::new(Place::Select, Style::All);
    p.rest();
    assert!(p.says("Your scores") && p.says("Narrow the list"));
    p.key(Key::B);
    assert_eq!((p.at(), p.keys), (None, 0));
    assert!(p.guide.knows(Place::Select));
}

#[test]
fn a_gesture_moves_the_hands_on_guide_and_nothing_is_held_back() {
    let mut p = Player::new(Place::Select, Style::Try);
    p.rest();
    assert!(p.says("Choose another beatmap."));
    p.key(Key::B);
    assert_eq!((p.at(), p.keys), (Some(0), 1));
    p.facts.selected = 3;
    assert!(p.says("Done"));
    p.rest();
    assert_eq!(p.at(), Some(1));
    // Away, then back: it goes on from there.
    p.facts.place = Some(Place::Home);
    p.guide.seen.insert("home".into());
    p.rest();
    assert_eq!(p.at(), None);
    assert!(!p.guide.knows(Place::Select));
    p.facts.place = Some(Place::Select);
    p.guide.tried = None;
    p.rest();
    assert_eq!(p.at(), Some(1));
    // The play starts: the goal is reached, whatever was skipped.
    p.facts.place = Some(Place::Launch);
    p.frame(vec![]);
    assert!(p.guide.knows(Place::Select));
}

#[test]
fn a_screen_without_gestures_is_read_step_by_step() {
    let mut p = Player::new(Place::Launch, Style::Try);
    p.rest();
    assert_eq!(
        p.guide.open.as_ref().map(|open| open.style),
        Some(Style::Steps)
    );
}

#[test]
fn a_replay_is_held_until_its_bar_is_there() {
    let mut p = Player::new(Place::Replay, Style::Steps);
    p.drawn = false;
    p.rest();
    assert_eq!(p.at(), None);
    assert!(p.guide.holds_replay(), "so the bar comes back");
    p.drawn = true;
    p.rest();
    assert_eq!(p.guide.open.as_ref().map(|open| open.steps.len()), Some(3));
    p.key(Key::Escape);
    assert!(!p.guide.holds_replay());
}

#[test]
fn a_screen_without_its_parts_is_not_held_for_ever() {
    let mut p = Player::new(Place::Replay, Style::Steps);
    p.drawn = false;
    for _ in 0..3 {
        p.rest();
    }
    assert_eq!(p.at(), None);
    assert!(!p.guide.holds_replay());
}

#[test]
fn no_small_card_is_placed_under_the_closing_button() {
    // In units of a 16:9 screen, with the tallest text.
    let button = Rect::from_min_max(pos2(89., 101.4), pos2(103., 105.8));
    for step in Place::ALL.into_iter().flat_map(steps) {
        let Some([x, y]) = step.card else { continue };
        let card = Rect::from_min_size(pos2(x, y.min(95.)), vec2(32., 12.));
        assert!(!card.intersects(button), "{}", step.text());
    }
}

#[test]
fn the_start_of_a_play_waits_for_its_guide() {
    let mut settings = Settings::default();
    let mut p = Player::new(Place::Launch, Style::Steps);
    assert!(p.guide.holds_launch(&settings), "before it opens");
    p.rest();
    assert!(p.guide.holds_launch(&settings));
    p.key(Key::Escape);
    assert!(!p.guide.holds_launch(&settings));
    p.guide.seen.clear();
    p.guide.tried = None;
    settings.guides.open = false;
    assert!(!p.guide.holds_launch(&settings));
    assert!(
        !Guide::default().holds_launch(&Settings::default()),
        "captures"
    );
}
