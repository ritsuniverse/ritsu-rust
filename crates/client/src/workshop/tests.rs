use super::*;
use crate::skin::look::{Hue, Paint, Size};
use egui::{Event, PointerButton, RawInput, Vec2};

struct Player {
    ctx: Context,
    game: Gameplay,
    settings: ritsu_contracts::Settings,
    skins: Vec<PathBuf>,
    active: Option<PathBuf>,
    saved: Sources,
    sources: Sources,
    panel: Panel,
    screen: Vec2,
    time: f64,
    intent: Intent,
    stage: Option<Stage>,
}
impl Player {
    fn new(active: Option<&str>) -> Self {
        let mut player = Self {
            ctx: Context::default(),
            game: Gameplay::default(),
            settings: Default::default(),
            skins: vec!["One.osk".into(), "Two.osk".into()],
            active: active.map(PathBuf::from),
            saved: Sources::default(),
            sources: Sources::default(),
            panel: Panel::default(),
            screen: vec2(1920., 1080.),
            time: 0.,
            intent: Intent::None,
            stage: None,
        };
        player.rest();
        player
    }
    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.2;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, self.screen)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let mut intent = Intent::None;
        let _ = self.ctx.clone().run(input, |ctx| {
            let project = Project {
                game: &self.game,
                settings: &self.settings,
                skins: &self.skins,
                kept: &[],
                active_skin: self.active.as_deref(),
                items: &[],
                skin: "One",
                until: 5000.,
                dirty: self.sources != self.saved,
                sources: &mut self.sources,
                editor: None,
                editor_error: "",
                has_map: true,
                has_recording: false,
                can_drag: true,
            };
            (intent, self.stage) = self.panel.show(ctx, project);
        });
        self.intent = intent;
    }
    fn rest(&mut self) {
        self.frame(vec![]);
        self.frame(vec![]);
    }
    fn key(&mut self, key: Key) -> Intent {
        let event = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![event(true), event(false)]);
        let intent = std::mem::take(&mut self.intent);
        self.rest();
        intent
    }
    fn click(&mut self, id: Id) -> Intent {
        let hit = self.ctx.read_response(id).expect("it is on screen");
        let pos = hit.interact_rect.center();
        let mut intent = Intent::None;
        self.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
            if self.intent != Intent::None {
                intent = std::mem::take(&mut self.intent);
            }
        }
        self.rest();
        intent
    }
    fn category(&mut self, category: Category) {
        self.click(Id::new(("bench-category", category.name())));
        assert_eq!(self.panel.category, category);
    }
}

#[test]
fn every_category_fits_every_window() {
    for active in [None, Some("One.osk")] {
        let mut player = Player::new(active);
        for screen in [[800., 600.], [1280., 720.], [1024., 1366.], [2560., 1080.]] {
            player.screen = screen.into();
            for library in [false, true] {
                player.panel.library = library;
                for category in Category::ALL {
                    player.panel.category = category;
                    player.rest();
                    let stage = player.stage;
                    if category == Category::Gameplay {
                        // With the shape of the window, and its choices under it.
                        let area = stage.expect("the HUD is always seen").rect;
                        assert!(area.height() > 0.25 * player.screen.y, "{screen:?} {area}");
                        assert!(area.width() < player.screen.x);
                        continue;
                    }
                    assert_eq!(stage.is_none(), library);
                    if let Some(stage) = stage {
                        assert!(stage.rect.width() > 0.3 * player.screen.x, "{screen:?}");
                        assert!(stage.rect.height() > 0.5 * player.screen.y, "{screen:?}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_skin_that_draws_itself_has_no_elements() {
    let mut player = Player::new(None);
    player.panel.category = Category::Elements;
    player.rest();
    assert_eq!(player.panel.category, Category::Circles);
}

#[test]
fn a_colour_opens_and_undo_takes_it_back() {
    let mut player = Player::new(None);
    player.click(Id::new(("skin-hue", Hue::Approach)).with("swatch"));
    assert!(player.panel.open.is_some());
    // A gradient, then back to one colour.
    let editor = Id::new(("skin-paint", paint::Spot::Hue(Hue::Approach)));
    let kind = player.ctx.read_response(editor.with("kind").with(1usize));
    assert!(kind.is_some(), "the editor is under the colour");
    player.click(editor.with("kind").with(1usize));
    let made = player.sources.look.paint(Hue::Approach).cloned();
    assert!(matches!(made, Some(Paint::Gradient(_))));
    player.click(Id::new(("bench-head", HeadDo::Undo as u8)));
    assert!(player.sources.look.is_empty());
    player.click(Id::new(("bench-head", HeadDo::Redo as u8)));
    assert_eq!(player.sources.look.paint(Hue::Approach).cloned(), made);
}

#[test]
fn reset_only_touches_the_category() {
    let mut player = Player::new(Some("One.osk"));
    let look = &mut player.sources.look;
    look.sizes.insert(Size::Circle, 1.4);
    look.sizes.insert(Size::Cursor, 0.8);
    look.paints.insert(Hue::Miss, Paint::Fixed([1, 2, 3]));
    player.key(Key::F2);
    let look = &player.sources.look;
    assert_eq!(look.sizes.keys().collect::<Vec<_>>(), [&Size::Cursor]);
    assert!(look.paints.is_empty());
    player.category(Category::Cursor);
    player.key(Key::F2);
    assert!(player.sources.look.is_empty());
}

#[test]
fn escape_closes_one_thing_at_a_time_and_asks_before_losing_changes() {
    let mut player = Player::new(Some("One.osk"));
    player.sources.look.sizes.insert(Size::Circle, 1.4);
    player.key(Key::Tab);
    assert!(player.panel.library);
    assert_eq!(player.key(Key::Escape), Intent::None);
    assert!(!player.panel.library);
    player.key(Key::F4);
    assert!(player.panel.full);
    assert_eq!(player.key(Key::Escape), Intent::None);
    assert!(!player.panel.full);
    assert_eq!(player.key(Key::Escape), Intent::None);
    assert!(player.panel.ask.is_some());
    // Cancelled: nothing is lost.
    assert_eq!(player.key(Key::Escape), Intent::None);
    assert!(player.panel.ask.is_none());
    player.key(Key::Escape);
    let question = Id::new("bench-question");
    assert_eq!(player.click(question.with(1usize)), Intent::Close);
    player.sources = player.saved.clone();
    assert_eq!(player.key(Key::Escape), Intent::Close);
}

#[test]
fn another_skin_waits_for_the_answer() {
    let mut player = Player::new(Some("One.osk"));
    player.sources.look.sizes.insert(Size::Circle, 1.4);
    player.click(Id::new("bench-picker"));
    // Argon, One, Two.
    player.click(Id::new("bench-list").with(2usize));
    assert!(player.panel.switch_skin.is_none());
    let save = player.click(Id::new("bench-question").with(0usize));
    assert_eq!(save, Intent::Save);
    assert_eq!(player.panel.switch_skin, Some("Two.osk".into()));
}

#[test]
fn the_other_workshop_closes_this_one() {
    let mut player = Player::new(None);
    assert_eq!(player.click(Id::new(("bench-tab", false))), Intent::Close);
    assert!(player.panel.interface);
}

#[test]
fn the_buttons_leave_the_time_line_free() {
    let mut player = Player::new(None);
    for screen in [[1024., 768.], [1920., 1080.]] {
        player.screen = screen.into();
        player.rest();
        let u = Grid::new(Rect::from_min_size(pos2(0., 0.), player.screen)).unit;
        let bottom = player.stage.unwrap().rect.bottom() + 3. * u;
        let foot = player.ctx.read_response(Id::new("skin-foot").with(0usize));
        assert!(bottom < foot.unwrap().rect.top(), "{screen:?}");
    }
}

#[test]
fn compare_cuts_the_same_picture_in_two() {
    let mut player = Player::new(None);
    player.key(Key::F3);
    let stage = player.stage.unwrap();
    let (mine, skin) = (stage.mine.unwrap(), stage.skin.unwrap());
    assert_eq!(skin.right(), mine.left());
    assert_eq!(skin.union(mine), stage.rect);
    player.panel.compare_alone();
    player.rest();
    let stage = player.stage.unwrap();
    assert!(stage.mine.is_none());
    assert_eq!(stage.skin, Some(stage.rect));
}

#[test]
fn space_stops_the_scene_and_it_starts_again_at_its_end() {
    let mut player = Player::new(None);
    let before = player.panel.time;
    player.rest();
    assert!(player.panel.time > before);
    player.key(Key::Space);
    let before = player.panel.time;
    player.rest();
    assert_eq!(player.panel.time, before);
    player.panel.time = 4990.;
    player.key(Key::Space);
    assert!(player.panel.time < 1000.);
}

#[test]
fn dropped_files_find_their_place_by_name() {
    use crate::skin::Component;
    use picker::{Target, target};
    let to = |name: &str| target(Path::new(name)).map(|file| file.to());
    let circle = Target::Image(Component::HitCircle, "hitcircle");
    assert_eq!(to("a/HitCircle@2x.PNG"), Some(Some(circle)));
    let clap = Target::Sound("soft-hitclap".into());
    assert_eq!(to("soft-hitclap.wav"), Some(Some(clap)));
    assert_eq!(to("holiday.png"), Some(None));
    assert_eq!(to("notes.txt"), None);
}

#[test]
fn every_file_has_a_name() {
    for category in Category::ALL {
        for component in gallery::components(category) {
            for layer in component.layers() {
                assert_ne!(picker::layer(layer), tr("skin.part.numbers"), "{layer}");
            }
        }
    }
}

#[test]
fn the_hud_is_arranged_for_this_skin() {
    use ritsu_contracts::{
        interface::Slot,
        run::{Element, Hud},
    };
    let mut player = Player::new(Some("One.osk"));
    player.category(Category::Gameplay);
    let area = player.stage.expect("the game").rect;
    assert!((area.width() / area.height() - 16. / 9.).abs() < 0.01);
    let slot = Slot::Hud(Hud::Lazer, Element::Combo);
    let rect = Rect::from_center_size(area.center(), vec2(120., 60.));
    let seen = crate::arrange::Seen {
        slot,
        rect,
        shown: true,
    };
    player.panel.desk.found(vec![seen]);
    player.rest();
    player.click(Id::new(("atelier-part", slot)));
    player.key(Key::ArrowRight);
    let mut worn = player.settings.clone();
    worn.set_skin_hud(player.sources.play.clone());
    assert_eq!(worn.interface.placement(slot).offset, [2., 0.]);
    // It is a change of the skin like the others.
    let undo = Event::Key {
        key: Key::Z,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::COMMAND,
    };
    player.frame(vec![undo]);
    assert_eq!(player.sources.play, None);
    player.panel.desk.found(vec![seen]);
    player.rest();
    player.key(Key::Delete);
    let own = player.sources.play.clone().expect("the counter is hidden");
    worn.set_skin_hud(Some(own));
    assert!(!worn.hud_shows(Hud::Lazer, Element::Combo));
    player.key(Key::F2);
    assert_eq!(player.sources.play, None);
}

#[test]
fn the_bar_asks_before_it_leads_away_from_changes() {
    let mut player = Player::new(Some("One.osk"));
    let home = || crate::Errand {
        to: crate::topbar::Destination::Home,
        action: Default::default(),
    };
    player.sources.prefer_skin = true;
    player.rest();
    player.panel.leave_for(home(), true);
    player.rest();
    assert_eq!(player.intent, Intent::None);
    assert!(!player.panel.at_rest(&player.ctx));
    assert_eq!(player.key(Key::Escape), Intent::None);
    assert!(player.panel.errand.is_none(), "it was given up");
    player.panel.leave_for(home(), false);
    player.frame(vec![]);
    assert_eq!(player.intent, Intent::Close);
    assert!(player.panel.errand.is_some());
}
