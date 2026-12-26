//! A player in front of the page, with the little of desktop it needs.
use super::*;
use crate::song_select::tests::{fixture_map, select_view};
use egui::{Event, PointerButton, RawInput};
use ritsu_contracts::profiles::Book;
use ritsu_contracts::{
    Settings, Stats,
    profiles::{
        Play,
        page::{Banner as Picture9, Counting, Reach, Rule},
        report::Input,
    },
    ranked::Player as Rival,
};
use ritsu_framework::ui::cue;

const DAY: u64 = 86_400;
const NOW: u64 = 400 * DAY + DAY / 2;
const SIZE: Vec2 = vec2(1920., 1080.);

fn book() -> Book {
    let play = |n: u64| Play {
        map: format!("{:064x}", n % 25),
        title: format!("Artist - Song {} [Hard]", n % 25),
        score: 1000 + n,
        accuracy: 95. + (n % 5) as f64,
        pp: Some(60. + n as f64),
        mods: if n.is_multiple_of(3) { 16 } else { 0 },
        combo: 300,
        stats: Some(Stats {
            n300: 300,
            n100: 20,
            misses: (n % 3) as u32,
            ..Default::default()
        }),
        replay: Some(format!("{n}.rrp")),
        set: Some(format!("set{}", n % 25)),
        unix_seconds: (300 + n) * DAY,
        ..Default::default()
    };
    Book {
        plays: (0..100).map(play).collect(),
        country: "FR".into(),
        ..Default::default()
    }
}
fn cards() -> Vec<Card> {
    let card = |id: &str, name: &str, pp| Card {
        id: id.into(),
        name: name.into(),
        pp,
        plays: 10,
        known: true,
        ..Default::default()
    };
    vec![
        card("local-001", "Main", 900.),
        card("b", "Tablet", 1200.),
        card("c", "HR only", 0.),
    ]
}

struct Player {
    ctx: Context,
    client: Client,
    settings: Settings,
    maps: Vec<MapInfo>,
    size: Vec2,
    time: f64,
    texts: Vec<ritsu_framework::ui::Painted>,
    asked: Vec<Action>,
}
impl Player {
    fn new() -> Self {
        Self::with(book(), SIZE, Look::default())
    }
    fn with(book: Book, size: Vec2, look: Look) -> Self {
        let mut client = Client::default();
        let cards = cards();
        let names = cards.iter().map(|c| (c.id.clone(), c.name.clone()));
        client.set_profiles("local-001".into(), names.collect());
        client.set_profile_book(book.clone());
        client.set_profile_cards(cards);
        client.open_profile(None);
        let mut player = Self {
            ctx: Context::default(),
            client,
            settings: Settings {
                reduce_motion: true,
                profile: look,
                ..Default::default()
            },
            maps: vec![fixture_map(), fixture_map()],
            size,
            time: 0.,
            texts: vec![],
            asked: vec![],
        };
        player.frame(vec![]);
        let read = player.asked.pop();
        assert!(matches!(read, Some(Action::Page(Ask::Read(Ruleset::Osu)))));
        let report = Report::new(&Input {
            book: &book,
            mode: Ruleset::Osu,
            native: &[],
            maps: &HashMap::new(),
            now: NOW,
            zone: 0,
        });
        let rows = HashMap::from([(format!("{:064x}", 24), 1)]);
        player.client.set_profile_report(Arc::new(report), rows);
        player.frame(vec![]);
        player.frame(vec![]);
        player
    }
    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.4;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let stats = Stats::default();
        let mut action = Action::None;
        let (client, settings) = (&mut self.client, &self.settings);
        let view = select_view(&self.maps, settings, &stats);
        let _ = self.ctx.run(input, |ctx| {
            action = client.show(ctx, &view);
            cue::take(ctx);
        });
        self.texts = ritsu_framework::ui::painted(&self.ctx);
        match action {
            Action::None => {}
            Action::ProfileLook(look) => self.settings.profile = look,
            action => self.asked.push(action),
        }
    }
    fn button(&mut self, pos: Pos2, button: PointerButton, pressed: bool) {
        self.frame(vec![Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }
    fn click_at(&mut self, at: Pos2, button: PointerButton) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.button(at, button, true);
        self.button(at, button, false);
        self.frame(vec![]);
        self.frame(vec![]);
    }
    fn click(&mut self, text: &str) {
        self.click_at(self.place(text), PointerButton::Primary);
    }
    fn right_click(&mut self, text: &str) {
        self.click_at(self.place(text), PointerButton::Secondary);
    }
    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.frame(vec![Event::PointerMoved(from)]);
        self.button(from, PointerButton::Primary, true);
        for part in [0.2, 0.6, 1.] {
            self.frame(vec![Event::PointerMoved(from + (to - from) * part)]);
        }
        self.button(to, PointerButton::Primary, false);
        self.frame(vec![]);
        self.frame(vec![]);
    }
    fn key(&mut self, key: Key) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.frame(vec![]);
    }
    fn write(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.into())]);
        self.frame(vec![]);
    }
    fn says(&self, text: &str) -> bool {
        self.texts.iter().any(|t| t.text.contains(text))
    }
    /// The last one painted, so what is in front comes first.
    fn place(&self, text: &str) -> Pos2 {
        let found = self.texts.iter().rev().find(|t| t.text == text);
        let found = found.unwrap_or_else(|| panic!("no {text}: {:?}", self.all()));
        found.rect.center()
    }
    fn all(&self) -> Vec<&str> {
        self.texts.iter().map(|t| t.text.as_str()).collect()
    }
    /// Below what is under the tabs.
    fn open(&mut self, tab: &str) {
        let at = self.texts.iter().filter(|t| t.text == tab);
        let at = at
            .map(|t| t.rect.center())
            .min_by(|a, b| a.y.total_cmp(&b.y));
        self.click_at(at.expect("its tab"), PointerButton::Primary);
        for _ in 0..4 {
            self.frame(vec![]);
        }
    }
    fn ask(&mut self) -> Ask {
        match self.asked.pop() {
            Some(Action::Page(ask)) => ask,
            other => panic!("nothing asked: {other:?}"),
        }
    }
}

fn layout(layout: Layout) -> Look {
    Look {
        layout,
        ..Default::default()
    }
}

#[test]
fn every_layout_draws_at_every_size_with_and_without_plays() {
    for &kind in Layout::ALL {
        for size in [SIZE, vec2(960., 540.), vec2(800., 600.), vec2(2560., 1080.)] {
            for book in [book(), Book::default()] {
                let mut p = Player::with(book, size, layout(kind));
                for tab in tabs(&p.settings.profile) {
                    p.client.page.go(tab);
                    for _ in 0..3 {
                        p.frame(vec![]);
                    }
                }
                assert!(p.says("Main"), "{kind:?} {size:?}");
                assert!(p.asked.is_empty(), "{:?}", p.asked);
            }
        }
    }
}

#[test]
fn a_tab_brings_its_section_into_view() {
    let mut p = Player::new();
    p.open("Ranking");
    assert_eq!(p.client.page.tab, Some(Tab::Of(Section::Ranking)));
    assert!(p.says("On this PC"));
    p.key(Key::ArrowLeft);
    p.frame(vec![]);
    assert_eq!(p.client.page.tab, Some(Tab::Of(Section::Goals)));
}

#[test]
fn a_tab_dragged_onto_another_moves_its_section() {
    let mut p = Player::new();
    let of = |p: &Player, text: &str| {
        let tabs = p.texts.iter().filter(|t| t.text == text);
        let at = tabs.map(|t| t.rect.center());
        at.min_by(|a, b| a.y.total_cmp(&b.y)).unwrap()
    };
    let (from, to) = (of(&p, "Ranking"), of(&p, "Scores"));
    p.drag(from, to - vec2(30., 0.));
    assert_eq!(p.settings.profile.shown()[0], Section::Ranking);
    assert_eq!(p.settings.profile.shown().len(), 6);
}

#[test]
fn escape_closes_what_is_in_front_then_the_page() {
    let mut p = Player::new();
    p.click("Profile settings");
    assert!(p.says("Danger zone") || p.says("Identity"));
    p.key(Key::Escape);
    p.frame(vec![]);
    assert!(p.client.page.drawer.is_none() && p.client.profile_open());
    p.click("New profile");
    assert!(p.says("Speedrun"));
    p.key(Key::Escape);
    assert!(p.client.profile_open() && !p.client.page.creating);
    p.key(Key::Escape);
    assert!(!p.client.profile_open());
}

#[test]
fn each_kind_of_profile_is_created_with_a_free_name() {
    let mut p = Player::new();
    p.click("New profile");
    p.click("SD Profile");
    assert_eq!(p.ask(), Ask::Create(Kind::Sudden, "SD Profile 1".into()));
    p.click("New profile");
    p.click("Speedrun");
    p.write("abc");
    p.click("Start the run");
    assert!(p.asked.is_empty());
    for _ in 0..3 {
        p.key(Key::Backspace);
    }
    p.write("#5000");
    p.key(Key::Enter);
    assert_eq!(p.ask(), Ask::Create(Kind::Speedrun, "#5000".into()));
}

#[test]
fn another_profile_is_played_reordered_renamed_or_archived() {
    let mut p = Player::new();
    p.click("Tablet");
    assert!(matches!(p.asked.pop(), Some(Action::Local(LocalAction::Switch(id))) if id == "b"));
    p.right_click("Tablet");
    p.click("Rename");
    assert!(p.says("Profile name") || p.client.page.dialog.is_some());
    p.write("Pen");
    p.key(Key::Enter);
    assert_eq!(p.ask(), Ask::Rename("b".into(), "Pen".into()));
    p.right_click("Tablet");
    p.click("Archive this profile…");
    assert!(p.asked.is_empty() && p.says("Archive “Tablet”?"));
    p.key(Key::Enter);
    assert!(p.asked.is_empty(), "Enter alone never archives");
    p.click("Archive profile");
    assert_eq!(p.ask(), Ask::Archive("b".into()));
}

#[test]
fn a_name_already_used_is_refused() {
    let mut p = Player::new();
    p.right_click("Tablet");
    p.click("Rename");
    p.write("main");
    p.key(Key::Enter);
    assert!(p.asked.is_empty() && p.says("Another profile already has this name."));
}

#[test]
fn what_counts_and_the_mod_rules_are_in_the_settings_of_the_profile() {
    let mut p = Player::new();
    p.click("Profile settings");
    p.frame(vec![]);
    p.click("Relax and Autopilot");
    let expected = Counting {
        assist: true,
        every_map: true,
        ..Default::default()
    };
    assert_eq!(p.ask(), Ask::Rules(expected));
    p.click("Allows every mod");
    p.click("Blocks");
    let Ask::Sheet(sheet) = p.ask() else { panic!() };
    assert_eq!(sheet.rule, Rule::Block);
}

#[test]
fn a_score_is_opened_and_taken_out_of_the_total() {
    let mut p = Player::new();
    p.open("Scores");
    let title = p
        .texts
        .iter()
        .find(|t| t.text == fixture_map().title && t.rect.top() > 200.);
    let at = title.expect("the best play").rect.center();
    p.click_at(at, PointerButton::Secondary);
    p.click("Do not count this play");
    assert_eq!(p.ask(), Ask::Count(99, Reach::Play, false));
    p.click_at(at, PointerButton::Secondary);
    p.click("Move to another profile…");
    p.frame(vec![]);
    p.click("HR only");
    assert_eq!(p.ask(), Ask::Transfer(99, "c".into()));
    p.click_at(at, PointerButton::Secondary);
    p.click("Show in Song Select");
    assert!(matches!(p.asked.pop(), Some(Action::Select(1))));
    assert!(!p.client.profile_open());
}

#[test]
fn a_banner_is_moved_then_saved() {
    let mut p = Player::new();
    let image = egui::ColorImage::new([200, 100], Color32::RED);
    let ctx = p.ctx.clone();
    let banner = Some((image, [0.5, 0.5], 1.));
    p.client.set_profile_banner(&ctx, banner, true);
    p.frame(vec![]);
    p.drag(pos2(900., 150.), pos2(900., 190.));
    p.click("Save");
    let Ask::Banner(Picture9::Frame(focal, zoom)) = p.ask() else {
        panic!()
    };
    assert!(focal[1] < 0.5 && zoom == 1., "{focal:?} {zoom}");
}

#[test]
fn the_ranking_compares_the_profiles_of_the_computer() {
    let mut p = Player::new();
    p.open("Ranking");
    let rank = |name: &str, p: &Player| {
        let rows = p.texts.iter().filter(|t| t.text == name);
        rows.map(|t| t.rect.top()).fold(0., f32::max)
    };
    assert!(rank("Tablet", &p) < rank("HR only", &p));
    let me = p.client.take_ranked_player().unwrap();
    let mut other = Rival::from_book("b".into(), "Tablet".into(), &book());
    other
        .scores
        .retain(|score| score.map != format!("{:064x}", 1));
    p.client.ranked_result(Some(Board::new(me, vec![other], 0)));
    p.frame(vec![]);
    p.click("Compare");
    p.frame(vec![]);
    assert!(p.says("24 shared beatmaps"), "{:?}", p.all());
}
