use super::*;
use crate::song_select::tests::fixture_map;
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput};
use ritsu_contracts::{
    Difficulty,
    song_select::{Insight, Score, Song},
};
use ritsu_framework::ui::Painted;
use std::sync::Arc;

struct Player {
    ctx: Context,
    client: Client,
    settings: Settings,
    offset: i32,
    config: PlayConfig,
    map: MapInfo,
    clicks: Option<Clicks>,
    left: Option<usize>,
    replay: bool,
    size: egui::Vec2,
    time: f32,
    focused: bool,
    texts: Vec<Painted>,
}

fn difficulty(stars: f64) -> Difficulty {
    Difficulty {
        stars,
        bpm: 180.,
        ..Default::default()
    }
}

impl Player {
    fn new() -> Self {
        let mut client = Client::default();
        client.set_song(Song {
            insight: Some(Arc::new(Insight {
                plain: difficulty(4.6),
                now: difficulty(5.9),
                source: "A game".into(),
                curve: vec![0.2; 160],
                plain_curve: vec![0.1; 160],
                ..Default::default()
            })),
            scores: vec![
                Score {
                    own: true,
                    points: 878_877,
                    ..Default::default()
                },
                Score {
                    points: 999_999,
                    ..Default::default()
                },
            ]
            .into(),
            ends: None,
        });
        let mut config = PlayConfig::standard(0);
        config.toggle("DT");
        let mut player = Self {
            ctx: Context::default(),
            client,
            settings: Settings::default(),
            offset: 0,
            config,
            map: MapInfo {
                title: "Ridge Line".into(),
                artist: "Halvard Moe".into(),
                version: "Insane".into(),
                creator: "gneiss".into(),
                duration_ms: 180_000.,
                ..fixture_map()
            },
            clicks: None,
            left: None,
            replay: false,
            size: vec2(1920., 1080.),
            time: 0.,
            focused: true,
            texts: vec![],
        };
        player.point(pos2(900., 300.));
        player
    }
    fn frame(&mut self, events: Vec<Event>) -> Response {
        self.time += 0.1;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time.into()),
            focused: self.focused,
            events,
            ..Default::default()
        };
        let mut answer = Response::default();
        let _ = self.ctx.run(input, |ctx| {
            motion::set_reduced(ctx, true);
            let page = Launch {
                map: &self.map,
                cover: None,
                revision: 0,
                config: &self.config,
                elapsed: self.time,
                enabled: true,
                replay: self.replay,
                clicks: self.clicks.as_ref(),
                most: 50,
                left: self.left,
                progress: Some(0.4),
            };
            let (settings, offset) = (&mut self.settings, &mut self.offset);
            answer = self.client.launch(ctx, &page, settings, offset);
        });
        self.texts = ritsu_framework::ui::painted(&self.ctx);
        answer
    }
    fn wait(&mut self, seconds: f32) -> Response {
        for _ in 0..(seconds * 10.) as usize {
            self.frame(vec![]);
        }
        self.frame(vec![])
    }
    fn at(&self, id: Id) -> Pos2 {
        let found = self.ctx.read_response(id);
        found.unwrap_or_else(|| panic!("{id:?}")).rect.center()
    }
    fn point(&mut self, at: Pos2) -> Response {
        self.frame(vec![Event::PointerMoved(at)])
    }
    fn button(&mut self, at: Pos2, pressed: bool) -> Response {
        self.frame(vec![Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }])
    }
    fn click(&mut self, id: Id) -> Response {
        self.frame(vec![]);
        let at = self.at(id);
        self.point(at);
        self.button(at, true);
        self.button(at, false)
    }
    fn press(&mut self, key: Key) -> Response {
        self.frame(vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }])
    }
    fn says(&self, text: &str) -> bool {
        self.texts.iter().any(|t| t.text.contains(text))
    }
}

fn quick(name: &str) -> Id {
    Id::new("launch").with("quick").with(name)
}

#[test]
fn it_shows_the_beatmap_at_the_chosen_speed_and_my_own_best() {
    let mut p = Player::new();
    p.frame(vec![]);
    for text in [
        "Ridge Line",
        "Halvard Moe",
        "Insane",
        "4.60",
        "5.90",
        "A game",
        "gneiss",
        "2:00",
        "878,877",
        "Best score to beat",
    ] {
        assert!(p.says(text), "{text}");
    }
    // The score of someone else is not mine to beat.
    assert!(!p.says("999,999"));
    p.client.set_song(Song::default());
    p.left = Some(2);
    p.frame(vec![]);
    assert!(p.says("Set the first record") && p.says("2 more after this one"));
    p.settings.play.before = Before::Nothing;
    p.frame(vec![]);
    assert!(!p.says("Set the first record"));
}

#[test]
fn what_the_pointer_lies_on_holds_the_start_until_it_rests() {
    let mut p = Player::new();
    assert!(!p.wait(0.5).paused);
    let dim = p.at(quick("Background dim"));
    let on = p.point(dim);
    assert!(on.paused && on.visual_hover);
    assert!(p.wait(1.).paused);
    assert!(!p.wait(1.).paused);
    p.button(dim, true);
    assert!(p.wait(4.).paused);
    p.button(dim, false);
    assert!(!p.point(pos2(900., 300.)).paused);
    p.focused = false;
    assert!(p.frame(vec![]).paused);
    p.replay = true;
    assert!(!p.frame(vec![]).paused);
}

#[test]
fn quick_settings_change_and_fold() {
    let mut p = Player::new();
    let colours = p.settings.beatmap_colours;
    p.click(quick("Beatmap colours"));
    assert_ne!(p.settings.beatmap_colours, colours);
    p.frame(vec![]);
    let head = Id::new("launch").with("quick").with(("shut", 0u8));
    p.click(head);
    p.wait(0.5);
    assert!(!p.says("Background dim") && p.says("Beatmap hitsounds"));
}

#[test]
fn the_last_play_sets_the_offset() {
    let mut p = Player::new();
    assert!(!p.says("Previous play"));
    let mut clicks = Clicks::new(&[(0., -8.), (1., -12.)], 1.).unwrap();
    // Those clicks were already played with an offset.
    clicks.offset = 4;
    p.clicks = Some(clicks);
    p.frame(vec![]);
    assert!(p.says("10.0 ms early on average"));
    p.click(quick("calibrate"));
    assert_eq!(p.offset, -6);
    p.frame(vec![]);
    assert!(p.says("Calibrated") && p.says("hit objects appear earlier"));
}

#[test]
fn keys_and_buttons_start_go_back_and_open_the_mods() {
    let mut p = Player::new();
    let id = Id::new("launch");
    assert!(p.press(Key::Enter).start);
    assert!(p.press(Key::Space).start);
    assert!(p.press(Key::Escape).back);
    assert!(p.press(Key::F1).mods);
    assert!(p.click(id.with("start")).start);
    assert!(p.click(id.with("mods")).mods);
    assert!(p.click(id.with("back")).back);
    p.replay = true;
    p.frame(vec![]);
    p.frame(vec![]);
    assert!(!p.press(Key::F1).mods);
}

#[test]
fn everything_stays_on_the_screen_at_any_size() {
    let mut p = Player::new();
    p.clicks = Clicks::new(&[(0., 2.)], 1.);
    p.left = Some(3);
    p.settings.play.before = Before::Both;
    for (language, _) in ritsu_lang::all() {
        ritsu_lang::with(language, || {
            for size in [
                vec2(1920., 1080.),
                vec2(1280., 720.),
                vec2(1024., 768.),
                vec2(3440., 1440.),
                vec2(800., 600.),
            ] {
                p.size = size;
                p.frame(vec![]);
                p.frame(vec![]);
                let title = p.texts.iter().find(|t| t.text == "Ridge Line").unwrap();
                assert!(title.rect.left() > 0. && title.rect.right() < size.x);
                let last = p.texts.iter().find(|t| t.text.contains('3')).unwrap();
                assert!(last.rect.bottom() < size.y, "{size:?}");
            }
        });
    }
}

#[test]
fn at_the_edge_the_quick_settings_open_under_the_pointer() {
    let mut p = Player::new();
    p.settings.play.quick_edge = true;
    p.point(pos2(900., 300.));
    p.wait(1.);
    assert!(!p.says("Background dim"));
    assert!(p.point(pos2(1910., 300.)).paused);
    p.wait(0.6);
    assert!(p.says("Background dim"));
}

#[test]
fn the_other_places_of_the_beatmap_say_the_same() {
    let mut p = Player::new();
    p.left = Some(2);
    for (language, _) in ritsu_lang::all() {
        ritsu_lang::with(language, || {
            for loading in [Loading::Logo, Loading::Corner] {
                for before in [Before::Nothing, Before::Both] {
                    for size in [
                        vec2(1920., 1080.),
                        vec2(1024., 768.),
                        vec2(3440., 1440.),
                        vec2(800., 600.),
                    ] {
                        p.settings.set_loading(loading);
                        p.settings.play.before = before;
                        p.settings.play.quick_edge = true;
                        p.size = size;
                        p.point(pos2(0.5 * size.x, 10.));
                        p.wait(0.6);
                        let place = format!("{language} {loading:?} {before:?} {size:?}");
                        for text in ["Ridge Line", "Halvard Moe", "Insane", "gneiss", "5.90"] {
                            assert!(p.says(text), "{place}: {text}");
                        }
                        let seen: Vec<_> = p.texts.iter().filter(|t| !t.text.is_empty()).collect();
                        let screen = Rect::from_min_size(Pos2::ZERO, size);
                        for (i, a) in seen.iter().enumerate() {
                            assert!(screen.contains_rect(a.rect), "{place}: {:?}", a.text);
                            for b in &seen[i + 1..] {
                                let letters =
                                    |t: &Painted| t.rect.shrink2(vec2(0., 0.18 * t.rect.height()));
                                let both = letters(a).intersect(letters(b));
                                let over = both.width() > 1.5 && both.height() > 1.;
                                assert!(!over, "{place}: {:?} over {:?}", a.text, b.text);
                            }
                        }
                    }
                }
            }
        });
    }
}

#[test]
fn a_held_start_shows_in_every_place() {
    for loading in [Loading::Cover, Loading::Logo, Loading::Corner] {
        let mut p = Player::new();
        p.settings.set_loading(loading);
        p.point(pos2(300., 300.));
        p.wait(1.);
        assert!(!p.says("Loading paused"), "{loading:?}");
        p.focused = false;
        p.wait(1.);
        assert!(p.says("Loading paused"), "{loading:?}");
    }
}
