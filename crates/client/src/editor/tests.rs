use super::*;
use egui::{Event, PointerButton, Pos2, RawInput, Vec2};

struct Player {
    ctx: Context,
    screen: Screen,
    size: Vec2,
    sheet: Option<Sheet>,
    mapper: Option<Mapper>,
    drafts: Vec<Row>,
    time: f64,
    asked: Do,
}
impl Player {
    fn new(notes: &[&str]) -> Self {
        let mut doc = Document::parse("").unwrap();
        let notes = notes.iter().map(|note| Note::parse(note).unwrap());
        Arc::make_mut(&mut doc.notes).extend(notes);
        let mut player = Self {
            ctx: Context::default(),
            screen: Screen::default(),
            size: vec2(1920., 1080.),
            sheet: Some(Sheet::new(doc, true)),
            mapper: None,
            drafts: vec![],
            time: 0.,
            asked: Do::None,
        };
        player.rest();
        player
    }
    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.2;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let mut asked = Do::None;
        let _ = self.ctx.clone().run(input, |ctx| {
            let around = Around {
                drafts: &self.drafts,
                sheet: self.sheet.as_mut(),
                playing: false,
                selected: Some("A song".into()),
                mapper: self.mapper.as_mut(),
            };
            asked = self.screen.show(ctx, around);
        });
        if asked != Do::None {
            self.asked = asked;
        }
    }
    fn rest(&mut self) {
        self.frame(vec![]);
        self.frame(vec![]);
    }
    fn key(&mut self, key: Key) -> Do {
        self.asked = Do::None;
        let event = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![event(true), event(false)]);
        self.rest();
        self.asked
    }
    fn press(&mut self, pos: Pos2, button: PointerButton) -> Do {
        self.asked = Do::None;
        self.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.rest();
        self.asked
    }
    fn click(&mut self, id: Id) -> Do {
        let hit = self.ctx.read_response(id).expect("it is on screen");
        self.press(hit.interact_rect.center(), PointerButton::Primary)
    }
    /// Somewhere in the playfield.
    fn at(&self, x: f32, y: f32) -> Pos2 {
        let field = self
            .ctx
            .read_response(Id::new("editor-field"))
            .unwrap()
            .rect;
        let scale = (field.width() / 560.).min(field.height() / 432.);
        field.center() + vec2(x - 256., y - 192.) * scale
    }
    fn sheet(&mut self) -> &mut Sheet {
        self.sheet.as_mut().unwrap()
    }
}
const ALL: [&str; 3] = [
    "100,100,500,1,0,0:0:0:0:",
    "256,192,800,2,0,L|396:192,2,140",
    "256,192,2000,8,0,3000,0:0:0:0:",
];

#[test]
fn every_page_draws_in_every_window() {
    let mut player = Player::new(&ALL);
    let row = |objects| Row {
        title: "A long title".repeat(9),
        artist: "Someone".into(),
        version: "Hard".into(),
        objects,
    };
    player.drafts = vec![row(Some(3)), row(None)];
    for size in [[640., 480.], [1280., 720.], [1024., 1366.], [2560., 1080.]] {
        player.size = size.into();
        for selected in [None, Some(0), Some(1), Some(2)] {
            for tab in 0..3 {
                player.sheet().selected = selected;
                player.sheet().tab = tab;
                player.rest();
            }
        }
        let sheet = player.sheet.take();
        player.rest();
        for state in [State::Missing, State::Working, State::Ready] {
            player.mapper = Some(Mapper {
                state,
                ..Default::default()
            });
            player.rest();
        }
        player.mapper = None;
        player.sheet = sheet;
    }
    assert!(!player.sheet().changed(), "drawing changed the draft");
}

#[test]
fn a_click_adds_and_a_right_click_removes() {
    let mut player = Player::new(&[]);
    player.sheet().cursor = 1010;
    let at = player.at(200., 100.);
    player.press(at, PointerButton::Primary);
    let note = &player.sheet().doc.notes[0];
    assert_eq!(note.time, 1000);
    assert!((note.x - 200).abs() <= 1 && (note.y - 100).abs() <= 1);
    assert_eq!(player.sheet().selected, Some(0));
    assert!(player.sheet().changed());
    player.press(at, PointerButton::Secondary);
    assert!(player.sheet().doc.notes.is_empty());
    player.click(Id::new(("editor-turn", false)));
    assert_eq!(player.sheet().doc.notes.len(), 1);
    player.click(Id::new(("editor-turn", false)));
    assert!(player.sheet().doc.notes.is_empty());
    player.click(Id::new(("editor-turn", true)));
    assert_eq!(player.sheet().doc.notes.len(), 1);
}

#[test]
fn the_keys_do_what_they_say() {
    let mut player = Player::new(&ALL);
    assert_eq!(player.key(Key::Space), Do::Play);
    assert_eq!(player.key(Key::F5), Do::Test);
    assert_eq!(player.key(Key::ArrowRight), Do::Stop);
    assert_eq!(player.sheet().cursor, 125);
    for (key, tool) in [
        (Key::Num1, 0),
        (Key::Num3, 2),
        (Key::Num4, 8),
        (Key::Num2, 1),
    ] {
        player.key(key);
        assert_eq!(player.sheet().tool, tool);
    }
    player.sheet().selected = Some(1);
    player.key(Key::Delete);
    assert_eq!(player.sheet().doc.notes.len(), 2);
}

#[test]
fn leaving_asks_only_when_something_would_be_lost() {
    let mut player = Player::new(&ALL);
    assert_eq!(player.key(Key::Escape), Do::Close);
    player.sheet().doc.fields[0] = "Another".into();
    assert_eq!(player.key(Key::Escape), Do::Stop);
    // Escape again stays.
    assert_eq!(player.key(Key::Escape), Do::None);
    player.key(Key::Escape);
    let question = Id::new("bench-question");
    assert_eq!(player.click(question.with(0usize)), Do::SaveAndClose);
    player.key(Key::Escape);
    assert_eq!(player.click(question.with(1usize)), Do::Close);
    player.sheet = None;
    assert_eq!(player.key(Key::Escape), Do::Back);
    player.mapper = Some(Mapper::default());
    assert_eq!(player.key(Key::Escape), Do::CloseMapper);
}

#[test]
fn a_slider_moves_as_a_whole() {
    let mut note = Note::parse(ALL[1]).unwrap();
    note.move_to(200, 100);
    assert_eq!(note.points().collect::<Vec<_>>(), [(340, 100)]);
    assert_eq!(note.line(), Some((340, 100, 2)));
    note.set_line(200, 200, 3);
    assert_eq!(&*note.tail, "L|200:200,3,100");
    let mut curve = Note::parse("10,10,0,2,0,B|20:20|30:10,1,25,2|0").unwrap();
    assert!(curve.line().is_none());
    curve.move_to(20, 30);
    assert_eq!(&*curve.tail, "B|30:40|40:30,1,25,2|0");
}
