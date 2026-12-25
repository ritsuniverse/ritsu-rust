//! The play queue over Song Select and over the main menu.
use super::*;
use crate::queue::Command;
use ritsu_contracts::{QueueLabel, mods, picked::Picked, profiles::PlayConfig, twitch};

fn standard(bits: u32) -> Picked {
    Picked::Standard(PlayConfig::standard(bits))
}

/// The panel open on Song Select, with these rows in the queue.
fn with(rows: &[Option<usize>]) -> Player {
    let mut p = Player::new();
    p.queue(rows, false);
    p.press(Key::Tab);
    p.frame(vec![]);
    p
}

impl Player {
    fn queue(&mut self, rows: &[Option<usize>], running: bool) {
        let label = |row: &Option<usize>| QueueLabel {
            title: row.map_or("Gone [Hard]".into(), |row| self.maps[row].title.clone()),
            viewer: (*row == Some(3)).then(|| "mochi_tan".into()),
            stars: (*row == Some(2)).then_some(7.77),
            mods: (*row == Some(2)).then(|| standard(mods::HR | mods::DT)),
        };
        let labels = rows.iter().map(label).collect();
        let saved = vec![("Evening".into(), 3)];
        self.client.set_queue(rows.to_vec(), labels, running, saved);
    }
    fn asks(&mut self, id: impl std::hash::Hash + std::fmt::Debug, wanted: Command) {
        match self.click(id) {
            Action::Queue(asked) => assert_eq!(asked, wanted),
            other => panic!("{other:?} instead of {wanted:?}"),
        }
    }
    fn picks(&mut self, entry: &str) -> Action {
        // egui measures a new menu first.
        self.frame(vec![]);
        self.frame(vec![]);
        let at = self.place(entry);
        let action = self.click_at(at, PointerButton::Primary);
        if matches!(action, Action::None) {
            self.frame(vec![])
        } else {
            action
        }
    }
    fn has(&self, id: impl std::hash::Hash) -> bool {
        let pass = self.ctx.read_response(Id::new(id));
        pass.is_some()
    }
}

const ALL: [Option<usize>; 4] = [Some(0), Some(2), None, Some(3)];

#[test]
fn the_selected_difficulty_joins_the_queue_from_its_card() {
    let mut p = with(&[]);
    assert!(p.says("Selected") && p.says("Build your next session"));
    p.asks("queue-add", Command::Add);
    p.asks("queue-next", Command::Next);
    p.queue(&[Some(0), Some(1)], false);
    p.frame(vec![]);
    assert!(p.says("In queue · #2 · Remove"));
    p.asks("queue-add", Command::Remove(1));
    p.asks("queue-next", Command::Next);
    p.queue(&[Some(1)], false);
    assert!(
        matches!(p.click("queue-next"), Action::None),
        "already next"
    );
}

#[test]
fn song_select_goes_on_behind_the_queue() {
    let mut p = with(&ALL);
    let focus = p.ctx.memory(|m| m.focused());
    assert_eq!(focus, None, "Tab only opened the queue");
    assert!(matches!(p.press(Key::ArrowUp), Action::Select(0)));
    assert!(p.client.queue.open);
    p.press(Key::Escape);
    assert!(
        !p.client.queue.open && !p.client.home,
        "one thing at a time"
    );
    p.press(Key::Tab);
    p.press(Key::Tab);
    assert!(!p.client.queue.open);
    p.press(Key::Tab);
    assert!(p.client.queue.open);
    assert!(matches!(p.press(Key::Enter), Action::Play));
    assert!(!p.client.queue.open, "closed after the play");
}

#[test]
fn a_click_on_the_queue_stays_in_the_queue() {
    let mut p = with(&[]);
    let title = p.place("Build your next session");
    let before = p.selected;
    assert!(matches!(
        p.click_at(title, PointerButton::Primary),
        Action::None
    ));
    assert_eq!(p.selected, before);
    p.click_at(title, PointerButton::Secondary);
    assert!(!Menu::is_open(&p.ctx));
}

#[test]
fn a_row_shows_its_map_plays_or_leaves() {
    let mut p = with(&ALL);
    assert!(p.says("4 beatmaps · 6:42"));
    assert!(p.says("Gone [Hard]") && p.says("Not in this library"));
    assert!(p.says("mochi_tan"));
    p.asks(("queue-row", 1usize), Command::Reveal(1));
    p.asks(("queue-now", 1usize), Command::Play(1));
    p.asks(("queue-del", 1usize), Command::Remove(1));
    assert!(matches!(p.click(("queue-row", 2usize)), Action::None));
    assert!(!p.has(("queue-now", 2usize)), "nothing to play");
    p.asks(("queue-del", 2usize), Command::Remove(2));
}

#[test]
fn a_right_click_on_a_queued_map_offers_more() {
    let mut p = with(&ALL);
    let choose = |p: &mut Player, row: usize, entry: &str| {
        let at = p.rect(("queue-row", row)).center();
        p.click_at(at, PointerButton::Secondary);
        p.picks(entry)
    };
    let asked = |action| match action {
        Action::Queue(asked) => asked,
        other => panic!("{other:?}"),
    };
    assert_eq!(asked(choose(&mut p, 1, "Play now")), Command::Play(1));
    let first = p.rect(("queue-row", 3usize)).center();
    p.click_at(first, PointerButton::Secondary);
    p.frame(vec![]);
    let next = p.texts().iter().filter(|t| t.text == "Play next").count();
    assert_eq!(next, 2, "on the card and in the menu");
    p.press(Key::Escape);
    assert!(p.client.queue.open, "Escape was for the menu");
    assert_eq!(asked(choose(&mut p, 3, "Remove")), Command::Remove(3));
}

#[test]
fn a_row_shows_its_mods_and_can_take_the_current_ones() {
    let mut p = with(&ALL);
    let codes = |p: &Player| {
        let texts = p.texts();
        let shown = |code: &str| texts.iter().any(|t| t.text == code);
        ["HR", "DT", "HD"].map(shown)
    };
    assert_eq!(codes(&p), [true, true, false]);
    assert!(p.says("★ 7.77"), "the stars are those of its mods");
    let at = p.rect(("queue-row", 1usize)).center();
    p.click_at(at, PointerButton::Secondary);
    let action = p.picks("Use the current mods");
    assert!(matches!(action, Action::Queue(Command::Mods(1))));
}

#[test]
fn twitch_is_switched_on_from_the_queue() {
    let mut p = with(&ALL);
    assert!(p.says("Twitch requests") && p.says("No channel"));
    p.click("queue-reads");
    assert!(p.client.settings_open(), "it asks for the channel");
    let mut p = with(&ALL);
    p.settings.twitch.channel = "some_channel".into();
    p.frame(vec![]);
    assert!(p.says("Off · #some_channel"));
    assert!(!p.has("queue-open"));
    let asked = p.click("queue-reads");
    assert!(matches!(
        asked,
        Action::Twitch(twitch::Command::Enable(true))
    ));
    p.settings.twitch.enabled = true;
    p.frame(vec![]);
    assert!(p.says("Connecting · #some_channel"));
    let asked = p.click("queue-reads");
    assert!(matches!(
        asked,
        Action::Twitch(twitch::Command::Enable(false))
    ));
}

#[test]
fn rows_move_with_the_pointer() {
    let mut p = with(&ALL);
    let row = p.rect(("queue-row", 0usize));
    let last = p.rect(("queue-row", 3usize));
    let press = |at, pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let from = row.center();
    let to = last.center() + vec2(0., 5.);
    p.frame(vec![Event::PointerMoved(from)]);
    p.frame(vec![press(from, true)]);
    p.frame(vec![Event::PointerMoved(from + vec2(0., 20.))]);
    p.frame(vec![Event::PointerMoved(to)]);
    let action = p.frame(vec![press(to, false)]);
    assert!(matches!(action, Action::Queue(Command::Move(0, 3))));
    assert_eq!(p.client.queue.items, [Some(2), None, Some(3), Some(0)]);

    p.frame(vec![press(from, true)]);
    p.frame(vec![Event::PointerMoved(from + vec2(0., 20.))]);
    p.frame(vec![Event::PointerMoved(to)]);
    p.press(Key::Escape);
    let action = p.frame(vec![press(to, false)]);
    assert!(matches!(action, Action::None));
    assert!(p.client.queue.open);
}

#[test]
fn the_queue_starts_stops_shuffles_and_empties() {
    let mut p = with(&ALL);
    p.asks("queue-start", Command::Start);
    p.asks("queue-shuffle", Command::Shuffle);
    p.asks("queue-clear", Command::Clear);
    p.queue(&[Some(0)], true);
    p.frame(vec![]);
    assert!(p.says("PLAYING"));
    p.asks("queue-start", Command::Stop);
    assert!(matches!(p.click("queue-shuffle"), Action::None));
    let mut p = with(&[None]);
    assert!(matches!(p.click("queue-start"), Action::None), "none here");
}

#[test]
fn queues_are_saved_and_come_back() {
    let mut p = with(&ALL);
    p.click("queue-saved");
    p.picks("Save this queue");
    p.frame(vec![Event::Text("evening".into())]);
    p.frame(vec![]);
    assert!(p.says("Replace"), "this name is taken");
    p.asks("queue-save", Command::Save("Evening".into()));
    p.click("queue-saved");
    p.picks("Evening · 3 beatmaps");
    let action = p.picks("Replace the queue");
    assert!(matches!(action, Action::Queue(Command::Load(0))));
    p.click("queue-saved");
    p.picks("Evening · 3 beatmaps");
    let action = p.picks("Delete");
    assert!(matches!(action, Action::Queue(Command::Delete(0))));
}

#[test]
fn requests_from_twitch_wait_above_the_queue() {
    let mut p = with(&ALL);
    let request = |id, row: Option<usize>, resolving| twitch::Request {
        id,
        viewer: "lateralus7".into(),
        title: format!("Beatmap #{id}"),
        row,
        link: format!("https://osu.ppy.sh/b/{id}"),
        resolving,
    };
    p.client.twitch_status(twitch::Status {
        state: twitch::State::Connected,
        connection: "Connected · #channel".into(),
        requests: vec![
            request(1, Some(0), false),
            request(2, None, false),
            request(3, None, true),
        ],
    });
    p.settings.twitch.enabled = true;
    p.settings.twitch.channel = "channel".into();
    p.frame(vec![]);
    assert!(p.says("Twitch requests") && p.says("Connected · #channel"));
    assert!(p.says("Easy · requested by lateralus7"));
    let twitch = |action| match action {
        Action::Twitch(asked) => asked,
        other => panic!("{other:?}"),
    };
    let id = |n: u64, part: &'static str| ("queue-request", n, part);
    assert!(matches!(
        twitch(p.click(id(1, "do"))),
        twitch::Command::Accept(1)
    ));
    assert!(matches!(
        twitch(p.click(id(2, "do"))),
        twitch::Command::Search(2)
    ));
    assert!(matches!(
        twitch(p.click(id(1, "drop"))),
        twitch::Command::Dismiss(1)
    ));
    assert!(matches!(
        twitch(p.click("queue-open")),
        twitch::Command::Open(false)
    ));
    p.click("queue-twitch");
    assert!(p.client.settings_open());
}

#[test]
fn the_main_menu_has_the_same_queue() {
    let mut p = Player::new();
    p.queue(&ALL, false);
    p.client.home = true;
    p.client.open_menu();
    p.frame(vec![]);
    p.client.open_queue();
    p.frame(vec![]);
    p.frame(vec![]);
    assert!(p.client.home && p.says("Up next") && !p.says("Selected"));
    p.asks(("queue-row", 1usize), Command::Reveal(1));
    // What desktop does then.
    p.client.reveal_difficulty(2);
    p.frame(vec![]);
    assert!(p.client.queue.open && !p.client.home, "still there");
    p.client.home = true;
    p.frame(vec![]);
    assert!(!p.client.queue.open, "another screen");
    p.client.open_queue();
    p.frame(vec![]);
    p.press(Key::Escape);
    assert!(!p.client.queue.open && p.client.home);
}

#[test]
fn the_keyboard_adds_the_selected_difficulty() {
    let mut p = Player::new();
    let ctrl = Modifiers::CTRL;
    assert!(matches!(
        p.press_with(Key::Q, ctrl),
        Action::Queue(Command::Add)
    ));
    assert!(matches!(
        p.press_with(Key::Q, ctrl | Modifiers::SHIFT),
        Action::Queue(Command::Next)
    ));
}

#[test]
fn a_right_click_in_the_list_puts_a_map_next() {
    let mut p = Player::new();
    let at = p.place("Beta");
    p.click_at(at, PointerButton::Secondary);
    let action = p.picks("Play next");
    assert!(matches!(action, Action::Queue(Command::First(2))));
}

#[test]
fn a_panel_of_the_bar_opens_over_the_queue() {
    let mut p = with(&ALL);
    // Not under the panel itself.
    let start = p.rect("queue-start").center();
    p.click_at(start, PointerButton::Primary);
    p.press_with(Key::N, Modifiers::CTRL);
    p.frame(vec![]);
    assert!(topbar::is_open(&p.ctx));
    assert!(matches!(
        p.click_at(start, PointerButton::Primary),
        Action::None
    ));
    p.frame(vec![]);
    assert!(!topbar::is_open(&p.ctx) && p.client.queue.open);
}

#[test]
fn the_wheel_scrolls_the_queue_not_the_volume() {
    let many: Vec<_> = (0..40).map(|i| Some(i % 4)).collect();
    let mut p = with(&many);
    let at = p.rect(("queue-row", 2usize)).center();
    p.frame(vec![Event::PointerMoved(at)]);
    p.frame(vec![Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: vec2(0., -600.),
        modifiers: Modifiers::NONE,
    }]);
    assert_eq!(crate::wheel_sets_volume(&p.ctx), None);
    for _ in 0..12 {
        p.frame(vec![]);
    }
    assert!(
        p.texts()
            .iter()
            .any(|t| t.text == "9" && t.clip.contains(t.rect.center()))
    );
}

#[test]
fn the_queue_fits_every_window_in_both_languages() {
    let sizes = [vec2(1920., 1080.), vec2(1024., 768.), vec2(720., 1280.)];
    for (size, lang) in sizes.into_iter().flat_map(|s| [(s, "en"), (s, "fr")]) {
        ritsu_lang::with(lang, || {
            let mut p = Player::new();
            p.size = size;
            p.settings.language = lang.into();
            p.queue(&ALL, true);
            p.press(Key::Tab);
            p.frame(vec![]);
            let row = p.rect(("queue-row", 0usize));
            let start = p.rect("queue-start");
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            assert!(screen.contains_rect(start) && screen.contains_rect(row));
            assert!(start.top() > row.bottom());
            let inside = p.texts().iter().filter(|t| t.rect.left() >= start.left());
            for text in inside.filter(|t| t.rect.top() < start.bottom()) {
                assert!(
                    text.rect.right() <= size.x + 1.,
                    "{size:?} {lang}: {}",
                    text.text
                );
            }
        });
    }
}
