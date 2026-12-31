use super::{layout::Frame, music::Music, state::*, *};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, ViewportCommand, pos2, vec2};
use ritsu_contracts::{home::Outcome, profiles::PlayConfig};

/// A player in front of the menu, 20 ms at a time.
struct Player {
    ctx: Context,
    menu: Menu,
    settings: Settings,
    maps: Vec<MapInfo>,
    last: Option<LastPlay>,
    queue: Vec<Option<usize>>,
    downloads: Vec<String>,
    empty: bool,
    enabled: bool,
    focused: bool,
    time: f64,
    pointer: Pos2,
    closed: bool,
    beat: Option<Beat>,
    cues: Vec<Cue>,
}

fn key(key: Key, pressed: bool, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    }
}

impl Player {
    /// Still pictures, so a frame shows where things end up.
    fn new() -> Self {
        let settings = Settings {
            reduce_motion: true,
            ..Default::default()
        };
        Self {
            ctx: Context::default(),
            menu: Menu::default(),
            settings,
            maps: vec![MapInfo {
                catalogue: Default::default(),
                source: String::new(),
                difficulty: None,
                favorite: false,
                title: "Glass Harbor".into(),
                artist: "Ritsu".into(),
                version: "Tide".into(),
                creator: String::new(),
                duration_ms: 95000.,
                count: 3,
                best: 0,
            }],
            last: None,
            queue: vec![],
            downloads: vec![],
            empty: false,
            enabled: true,
            focused: true,
            time: 0.,
            pointer: pos2(-10., -10.),
            closed: false,
            beat: None,
            cues: vec![],
        }
    }
    fn at_top() -> Self {
        let mut player = Self::new();
        player.menu.open();
        player.frame(vec![]);
        player
    }
    fn frame(&mut self, events: Vec<Event>) -> Choice {
        self.time += 0.02;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1920., 1080.))),
            time: Some(self.time),
            focused: self.focused,
            events,
            ..Default::default()
        };
        let home = Home {
            settings: &self.settings,
            maps: &self.maps,
            revision: 1,
            last: self.last.as_ref(),
            queue: &self.queue,
            empty: self.empty,
            song: ("Glass Harbor", "Ritsu"),
            beat: self.beat,
            levels: &[0.; BARS],
            downloads: self.downloads.clone(),
        };
        let mut choice = Choice::None;
        let output = self.ctx.run(input, |ctx| {
            ritsu_framework::ui::motion::set_reduced(ctx, home.settings.reduce_motion);
            choice = self.menu.show(ctx, self.enabled, &home);
            self.cues = cue::take(ctx).iter().map(|said| said.cue).collect();
        });
        self.closed |= output
            .viewport_output
            .values()
            .any(|v| v.commands.contains(&ViewportCommand::Close));
        choice
    }
    fn wait(&mut self, seconds: f64) {
        for _ in 0..(seconds / 0.02).round() as usize {
            assert_eq!(self.frame(vec![]), Choice::None);
        }
    }
    fn hold(&mut self, which: Key) -> Choice {
        self.frame(vec![key(which, true, Modifiers::NONE)])
    }
    fn release(&mut self, which: Key) -> Choice {
        self.frame(vec![key(which, false, Modifiers::NONE)])
    }
    fn press(&mut self, which: Key) -> Choice {
        let choice = self.hold(which);
        let after = self.release(which);
        if choice == Choice::None {
            after
        } else {
            choice
        }
    }
    fn move_to(&mut self, at: Pos2) {
        self.pointer = at;
        self.frame(vec![Event::PointerMoved(at)]);
    }
    fn click(&mut self, at: Pos2, button: PointerButton) -> Choice {
        self.move_to(at);
        let event = |pressed| Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![event(true)]);
        self.frame(vec![event(false)])
    }
    fn layout(&self) -> Frame {
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1920., 1080.));
        Frame::new(screen, self.settings.menu_stacked)
    }
    fn find(&self, item: Item) -> Pos2 {
        let frame = self.layout();
        let (center, _) = frame.logo(true);
        let view = self.menu.view;
        let boxes = frame.buttons(center, |v, i| {
            if v == view {
                frame.width(v, i, false)
            } else {
                0.
            }
        });
        let found = boxes.iter().find(|b| b.0 == view && b.1 == item).unwrap().2;
        // Away from the logo, which covers the inner end.
        let left = matches!(item, Item::Settings | Item::Back);
        if left && !self.settings.menu_stacked {
            found.left_center() + vec2(60., 0.)
        } else {
            found.right_center() - vec2(60., 0.)
        }
    }
    fn click_on(&mut self, item: Item) -> Choice {
        let at = self.find(item);
        self.click(at, PointerButton::Primary)
    }
}

fn played(outcome: Outcome) -> Option<LastPlay> {
    Some(LastPlay {
        row: 0,
        config: PlayConfig::standard(0),
        outcome,
        unix_seconds: 0,
    })
}

#[test]
fn any_key_brings_the_buttons_back_without_using_them() {
    let mut player = Player::new();
    assert!(player.menu.alone());
    for ignored in [Key::F5, Key::F12] {
        player.press(ignored);
        assert!(player.menu.alone(), "{ignored:?}");
    }
    player.frame(vec![key(Key::A, true, Modifiers::CTRL)]);
    player.frame(vec![key(Key::Tab, true, Modifiers::ALT)]);
    assert!(player.menu.alone());
    assert_eq!(player.press(Key::Q), Choice::None);
    assert_eq!(player.menu.view, View::Top);
    assert!(!player.menu.confirming_exit());
}

#[test]
fn top_shortcuts_go_where_their_button_goes() {
    for (key, choice) in [
        (Key::P, Choice::Play),
        (Key::Enter, Choice::Play),
        (Key::L, Choice::Library),
        (Key::O, Choice::Settings),
        (Key::S, Choice::Settings),
        (Key::E, Choice::Editor),
        (Key::B, Choice::Editor),
        (Key::R, Choice::Play),
    ] {
        assert_eq!(Player::at_top().press(key), choice, "{key:?}");
    }
    let mut player = Player::at_top();
    player.last = played(Outcome::Left);
    assert_eq!(player.press(Key::R), Choice::Continue(Resume::Play));
}

#[test]
fn create_has_its_own_shortcuts_and_returns_to_the_top() {
    for (key, choice) in [
        (Key::E, Choice::Editor),
        (Key::Enter, Choice::Editor),
        (Key::S, Choice::SkinWorkshop),
        (Key::W, Choice::SkinWorkshop),
        (Key::I, Choice::InterfaceWorkshop),
        (Key::M, Choice::Mapperatorinator),
    ] {
        for enter in [Key::C, Key::W] {
            let mut player = Player::at_top();
            assert_eq!(player.press(enter), Choice::None);
            assert_eq!(player.menu.view, View::Create);
            assert_eq!(player.press(key), choice, "{key:?}");
            assert_eq!(player.menu.view, View::Top);
        }
    }
    let mut player = Player::at_top();
    player.press(Key::C);
    player.press(Key::Escape);
    assert_eq!(player.menu.view, View::Top);
}

#[test]
fn buttons_and_logo_answer_the_pointer_in_both_layouts() {
    for stacked in [false, true] {
        let top = || {
            let mut player = Player::at_top();
            player.settings.menu_stacked = stacked;
            player.frame(vec![]);
            player
        };
        for (item, choice) in [
            (Item::Play, Choice::Play),
            (Item::Library, Choice::Library),
            (Item::Settings, Choice::Settings),
        ] {
            assert_eq!(top().click_on(item), choice, "{item:?}");
        }
        for (item, choice) in [
            (Item::Editor, Choice::Editor),
            (Item::SkinWorkshop, Choice::SkinWorkshop),
            (Item::InterfaceWorkshop, Choice::InterfaceWorkshop),
            (Item::Mapperatorinator, Choice::Mapperatorinator),
        ] {
            let mut player = top();
            assert_eq!(player.click_on(Item::Create), Choice::None);
            assert_eq!(player.click_on(item), choice, "{item:?}");
        }
        let mut player = top();
        player.click_on(Item::Create);
        player.click_on(Item::Back);
        assert_eq!(player.menu.view, View::Top);
        let logo = player.layout().logo(true).0;
        assert_eq!(player.click(logo, PointerButton::Primary), Choice::Play);
    }
    let mut player = Player::new();
    let logo = player.layout().logo(false).0;
    assert_eq!(player.click(logo, PointerButton::Primary), Choice::None);
    assert_eq!(player.menu.view, View::Top);
}

#[test]
fn six_quiet_seconds_leave_the_logo_alone() {
    let mut player = Player::at_top();
    player.wait(5.5);
    player.move_to(pos2(100., 900.));
    player.wait(5.5);
    assert!(!player.menu.alone());
    player.wait(0.7);
    assert!(player.menu.alone());
    // Time spent in another screen or a panel does not count.
    let mut player = Player::at_top();
    player.enabled = false;
    player.wait(8.);
    player.enabled = true;
    player.wait(1.);
    assert!(!player.menu.alone());
}

#[test]
fn a_covered_menu_ignores_the_keyboard() {
    let mut player = Player::at_top();
    player.enabled = false;
    for key in [Key::P, Key::Escape, Key::Q] {
        assert_eq!(player.press(key), Choice::None);
    }
    player.enabled = true;
    player.frame(vec![]);
    assert_eq!(player.menu.view, View::Top);
    assert!(!player.menu.confirming_exit());
}

#[test]
fn short_escape_asks_and_long_escape_closes() {
    let mut player = Player::at_top();
    player.press(Key::Escape);
    assert!(player.menu.alone() && !player.menu.confirming_exit());
    player.press(Key::Escape);
    assert!(player.menu.confirming_exit() && !player.closed);
    // Stay is selected first.
    player.press(Key::Enter);
    assert!(!player.menu.confirming_exit() && !player.closed);

    player.hold(Key::Escape);
    player.wait(0.1);
    assert!(!player.menu.confirming_exit());
    player.wait(0.2);
    assert!(player.closed);
}

#[test]
fn escape_held_to_close_a_panel_does_not_close_ritsu() {
    let mut player = Player::new();
    player.enabled = false;
    player.hold(Key::Escape);
    player.enabled = true;
    player.wait(1.);
    assert!(!player.closed && !player.menu.confirming_exit());
}

#[test]
fn leaving_the_window_forgets_a_held_escape() {
    let mut player = Player::new();
    player.hold(Key::Escape);
    player.focused = false;
    player.wait(1.);
    player.focused = true;
    player.wait(1.);
    assert!(!player.closed && !player.menu.confirming_exit());
}

#[test]
fn hold_time_follows_the_setting_and_zero_always_asks() {
    let mut player = Player::new();
    player.settings.exit_hold_ms = 500;
    player.hold(Key::Escape);
    player.wait(0.4);
    assert!(!player.closed);
    player.wait(0.2);
    assert!(player.closed);
    let mut player = Player::new();
    player.settings.exit_hold_ms = 0;
    player.hold(Key::Escape);
    player.wait(1.);
    assert!(player.menu.confirming_exit() && !player.closed);
}

#[test]
fn exit_button_closes_but_its_key_asks() {
    let mut player = Player::at_top();
    player.click_on(Item::Exit);
    player.wait(0.1);
    assert!(player.closed);
    let mut player = Player::at_top();
    player.press(Key::Q);
    assert!(player.menu.confirming_exit());
    player.press(Key::Escape);
    assert!(!player.menu.confirming_exit());
    player.press(Key::Q);
    player.press(Key::ArrowDown);
    player.press(Key::Enter);
    player.wait(0.1);
    assert!(player.closed);
}

#[test]
fn a_download_always_asks_first() {
    let mut player = Player::at_top();
    player.downloads = vec!["Red Marble".into()];
    player.click_on(Item::Exit);
    player.wait(0.1);
    assert!(player.menu.confirming_exit() && !player.closed);
    let mut player = Player::new();
    player.downloads = vec!["Red Marble".into()];
    player.hold(Key::Escape);
    player.wait(0.5);
    assert!(player.menu.confirming_exit() && !player.closed);
}

#[test]
fn closing_fades_out_when_animations_are_on() {
    let mut player = Player::at_top();
    player.settings.reduce_motion = false;
    player.wait(1.);
    player.click_on(Item::Exit);
    player.wait(1.);
    assert!(!player.closed && player.menu.confirming_exit());
    player.wait(0.6);
    assert!(player.closed);
}

#[test]
fn right_click_on_a_card_offers_the_other_actions() {
    let mut player = Player::at_top();
    player.last = played(Outcome::Left);
    player.queue = vec![None, Some(0)];
    let frame = player.layout();
    let cards = frame
        .cards(frame.logo(true).0, true, true)
        .map(Option::unwrap);
    for (card, row, choice) in [
        (0, 0, Choice::Continue(Resume::Play)),
        (0, 1, Choice::Continue(Resume::Reveal)),
        (0, 2, Choice::Continue(Resume::Queue)),
        (1, 1, Choice::ShowQueue),
        (1, 2, Choice::ClearQueue),
    ] {
        let at = cards[card].center();
        assert_eq!(player.click(at, PointerButton::Secondary), Choice::None);
        player.frame(vec![]);
        for _ in 0..=row {
            assert_eq!(player.press(Key::ArrowDown), Choice::None);
        }
        assert_eq!(player.press(Key::Enter), choice);
    }
    let at = cards[0].center();
    let resume = Choice::Continue(Resume::Play);
    assert_eq!(player.click(at, PointerButton::Primary), resume);
    let at = cards[1].center();
    assert_eq!(player.click(at, PointerButton::Primary), Choice::PlayQueue);
}

#[test]
fn an_empty_library_offers_two_ways_to_fill_it() {
    let mut player = Player::at_top();
    player.empty = true;
    player.frame(vec![]);
    player.press(Key::ArrowDown);
    assert_eq!(player.press(Key::Enter), Choice::Catalogue);
    player.press(Key::ArrowDown);
    player.press(Key::ArrowRight);
    assert_eq!(player.press(Key::Enter), Choice::Link);
}

#[test]
fn arrows_walk_buttons_then_cards() {
    use Item::*;
    let row = View::Top.buttons(false);
    let cards = [Resume, Queue];
    let go = |from, key| walk(from, key, row, &cards, false);
    assert_eq!(go(None, Key::ArrowRight), Some(Play));
    assert_eq!(go(None, Key::ArrowLeft), Some(Settings));
    assert_eq!(go(Some(Exit), Key::ArrowRight), Some(Settings));
    assert_eq!(go(Some(Library), Key::ArrowDown), Some(Resume));
    assert_eq!(go(Some(Resume), Key::ArrowRight), Some(Queue));
    assert_eq!(go(Some(Queue), Key::ArrowUp), Some(Play));
    assert_eq!(walk(None, Key::ArrowDown, row, &[], false), Some(Play));

    let stack = View::Top.buttons(true);
    let go = |from, key| walk(from, key, stack, &cards, true);
    assert_eq!(go(None, Key::ArrowDown), Some(Play));
    assert_eq!(go(None, Key::ArrowUp), Some(Exit));
    assert_eq!(go(Some(Play), Key::ArrowDown), Some(Library));
    assert_eq!(go(Some(Exit), Key::ArrowDown), Some(Resume));
    assert_eq!(go(Some(Resume), Key::ArrowRight), Some(Queue));
    assert_eq!(go(Some(Queue), Key::ArrowDown), Some(Play));
    assert_eq!(go(Some(Queue), Key::ArrowUp), Some(Exit));
    assert_eq!(go(Some(Play), Key::ArrowUp), Some(Resume));
    let alone = |from, key| walk(from, key, stack, &[], true);
    assert_eq!(alone(Some(Exit), Key::ArrowDown), Some(Play));
    assert_eq!(alone(Some(Play), Key::ArrowUp), Some(Exit));
}

const WINDOWS: [[f32; 2]; 7] = [
    [800., 600.],
    [1024., 768.],
    [1280., 720.],
    [1280., 1024.],
    [1920., 1080.],
    [2560., 1600.],
    [3440., 1440.],
];

#[test]
fn every_button_and_card_stays_in_the_window() {
    for size in WINDOWS {
        let screen = Rect::from_min_size(pos2(40., 20.), size.into());
        for stacked in [false, true] {
            let frame = Frame::new(screen, stacked);
            let (center, _) = frame.logo(true);
            for view in [View::Top, View::Create] {
                for &over in view.buttons(stacked) {
                    let width = |v, i| {
                        if v == view {
                            frame.width(v, i, i == over)
                        } else {
                            0.
                        }
                    };
                    let shown = |b: &(View, Item, Rect)| b.0 == view;
                    let boxes = frame.buttons(center, width);
                    assert_eq!(boxes.iter().filter(|b| shown(b)).count(), 5);
                    for (_, item, rect) in boxes.into_iter().filter(shown) {
                        let painted = layout::slanted(rect);
                        assert!(screen.contains_rect(painted), "{size:?} {item:?}");
                        assert!(rect.width() > 40., "{size:?} {item:?}");
                    }
                }
            }
            let cards = frame.cards(center, true, true).map(Option::unwrap);
            for card in [cards[0], cards[1], frame.empty(center)] {
                assert!(screen.contains_rect(layout::slanted(card)), "{size:?}");
            }
            assert!(cards[0].right() < cards[1].left());
        }
        let (center, side) = Frame::new(screen, false).logo(false);
        assert!(screen.contains_rect(Rect::from_center_size(center, vec2(side, side))));
    }
}

#[test]
fn full_hd_matches_the_approved_measures() {
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1920., 1080.));
    let frame = Frame::new(screen, false);
    let (center, side) = frame.logo(true);
    assert!((center - pos2(748.8, 550.8)).length() < 0.1);
    assert_eq!((side, frame.logo(false).1.round()), (330., 660.));
    let boxes = frame.buttons(center, |v, i| {
        f32::from(v == View::Top) * frame.width(v, i, false)
    });
    let of = |item| boxes.iter().find(|b| b.1 == item).unwrap().2;
    assert!((of(Item::Play).left() - 748.8).abs() < 0.1);
    assert!((of(Item::Exit).right() - 1636.8).abs() < 0.1);
    assert!((of(Item::Settings).left() - 418.8).abs() < 0.1);
    assert!((of(Item::Play).height() - 136.).abs() < 0.1);
    let card = frame.cards(center, true, true)[0].unwrap();
    assert!((card.min - pos2(888.8, 638.8)).length() < 0.1);
    assert!((card.size() - vec2(520., 94.)).length() < 0.1);
}

#[test]
fn last_play_reads_like_a_sentence() {
    assert_eq!(cards::outcome(Outcome::Finished(96.814)), "96.81%");
    assert_eq!(cards::outcome(Outcome::Failed(43)), "Failed at 43%");
    assert_eq!(cards::outcome(Outcome::Failed(0)), "Failed");
    assert_eq!(cards::outcome(Outcome::Left), "Not finished");
    for (seconds, text) in [
        (20, "just now"),
        (12 * 60, "12 min ago"),
        (5 * 3600, "5 h ago"),
        (30 * 3600, "yesterday"),
        (9 * 86400, "9 days ago"),
    ] {
        assert_eq!(cards::ago(seconds), text);
    }
    let mut config = PlayConfig::standard(0);
    assert!(config.codes().is_empty());
    for code in ["HD", "NC", "RD"] {
        config.toggle(code);
    }
    assert_eq!(config.codes(), ["NC", "HD", "RD"]);
}

#[test]
fn the_song_title_never_sits_behind_the_top_bar() {
    let mut player = Player::new();
    player.wait(0.3);
    assert!(player.menu.song_start.is_some());
    player.press(Key::Space);
    player.wait(0.5);
    assert!(player.menu.song_start.is_none());
    // Buttons already out, as after a change of profile.
    let player = Player::at_top();
    assert!(player.menu.song_start.is_none());
    // Nothing covers it when the bar hides by itself.
    let mut player = Player::new();
    player.settings.hide_toolbar = true;
    player.menu.open();
    player.wait(0.3);
    assert!(player.menu.song_start.is_some());
}

#[test]
fn mods_without_room_are_counted_instead_of_forgotten() {
    let widths = [30., 30., 30.];
    let fit = |room| draw::fit(&widths, 4., 20., room);
    assert_eq!(fit(200.), 3);
    assert_eq!(fit(98.), 3);
    // Two and "+1", then one and "+2", then only "+3".
    assert_eq!(fit(97.), 2);
    assert_eq!(fit(87.), 1);
    assert_eq!(fit(53.), 0);
    assert_eq!(draw::fit(&[], 4., 20., 0.), 0);
}

#[test]
fn tips_change_each_time_and_name_the_real_shortcut() {
    let ctx = Context::default();
    let mut settings = Settings::default();
    settings.shortcuts.insert("Music".into(), "Ctrl+M".into());
    crate::shortcuts::install(&ctx, &settings);
    let all = tips::all(&ctx);
    assert!(all.iter().any(|tip| tip.starts_with("*Ctrl+M*")));
    assert!(all.iter().all(|tip| tip.matches('*').count() % 2 == 0));
    for random in 0..50 {
        for last in [None, Some(0), Some(all.len() - 1)] {
            let next = tips::pick(all.len(), last, random);
            assert!(next < all.len() && Some(next) != last);
        }
    }
}

#[test]
fn tips_leave_time_to_read_them() {
    assert_eq!(tips::opacity(0.5, 50), 0.);
    assert_eq!(tips::opacity(1.5, 50), 1.);
    // 600 ms, then 1.8 s and 80 ms per letter, then a two second fade.
    assert_eq!(tips::opacity(6.3, 50), 1.);
    let fading = tips::opacity(7.4, 50);
    assert!(fading > 0. && fading < 1.);
    assert_eq!(tips::opacity(8.5, 50), 0.);
}

#[test]
fn select_logo_ignores_disabled_clicks_and_transparent_corners() {
    let ctx = Context::default();
    let mut menu = Menu::default();
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.));
    let logo = Rect::from_center_size(egui::pos2(1213., 689.), vec2(180., 180.));
    let mut frame = |pos, pressed, enabled| {
        let input = egui::RawInput {
            screen_rect: Some(screen),
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        let mut selected = false;
        let _ = ctx.run(input, |ctx| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    selected = menu.select_logo(ui, logo, enabled);
                });
        });
        selected
    };
    frame(logo.center(), false, true);
    for (pos, enabled, expected) in [
        (logo.left_top() + vec2(3., 3.), true, false),
        (logo.center(), false, false),
        (logo.center(), true, true),
    ] {
        assert!(!frame(pos, true, enabled));
        assert_eq!(frame(pos, false, enabled), expected);
    }
}

/// A minute of music at 120 BPM would be long: a few beats, 10 ms at a time.
fn play(music: &mut Music, from: i64, beats: i64, kiai: bool, mut look: impl FnMut(&Music, i64)) {
    for step in 0..beats * 50 {
        let beat = Beat {
            index: from + step / 50,
            phase: (step % 50) as f32 / 50.,
            length_ms: 500.,
            kiai,
        };
        music.update(0.01, Some(beat), &[0.5; BARS]);
        look(music, beat.index);
    }
}

#[test]
fn edges_flash_every_four_beats_and_alternate_in_the_chorus() {
    let mut music = Music::default();
    let mut peaks = [[0_f32; 2]; 9];
    play(&mut music, 0, 9, false, |m, beat| {
        for (side, peak) in peaks[beat as usize].iter_mut().enumerate() {
            *peak = peak.max(m.sides[side]);
        }
    });
    for beat in [4, 8] {
        assert!((peaks[beat][0] - 0.34).abs() < 0.05, "{peaks:?}");
        assert_eq!(peaks[beat][0], peaks[beat][1]);
    }
    assert!(peaks[2][0] < 0.01 && peaks[6][1] < 0.01, "{peaks:?}");

    let mut music = Music::default();
    let mut peaks = [[0_f32; 2]; 4];
    play(&mut music, 0, 4, true, |m, beat| {
        for (side, peak) in peaks[beat as usize].iter_mut().enumerate() {
            *peak = peak.max(m.sides[side]);
        }
    });
    assert!(peaks[2][0] > 0.55 && peaks[2][1] < 0.1, "{peaks:?}");
    assert!(peaks[3][1] > 0.55 && peaks[3][0] < 0.1, "{peaks:?}");
}

#[test]
fn stars_rise_once_when_a_chorus_starts_then_leave() {
    let mut music = Music::default();
    play(&mut music, 0, 2, false, |m, _| assert!(m.stars.is_empty()));
    let mut most = 0;
    play(&mut music, 2, 2, true, |m, _| {
        most = most.max(m.stars.len())
    });
    assert!((200..=480).contains(&most), "{most}");
    assert!(music.stars.iter().any(|s| s.y < 0.5));
    play(&mut music, 4, 8, true, |_, _| {});
    assert!(music.stars.is_empty());
}

#[test]
fn bars_follow_the_sound_and_fall_when_it_stops() {
    let mut music = Music::default();
    play(&mut music, 0, 1, false, |_, _| {});
    assert!(music.bars.iter().all(|b| *b > 0.4 && *b <= 0.51));
    assert!(music.moving());
    for _ in 0..300 {
        music.update(0.02, None, &[0.; BARS]);
    }
    assert!(music.bars.iter().all(|b| *b < 0.01));
    assert!(!music.moving() && music.sides == [0.; 2]);
}

#[test]
fn a_seek_or_a_long_frame_does_not_flash_or_throw_stars_far() {
    let mut music = Music::default();
    play(&mut music, 0, 1, false, |_, _| {});
    // Jump from beat 0 to beat 40, a multiple of four.
    play(&mut music, 40, 1, false, |m, _| {
        assert_eq!(m.sides, [0.; 2])
    });
    let beat = Beat {
        index: 41,
        phase: 0.,
        length_ms: 500.,
        kiai: true,
    };
    music.update(30., Some(beat), &[f32::NAN; BARS]);
    assert!(music.stars.len() < 50);
    assert!(music.bars.iter().all(|b| b.is_finite()));
}

#[test]
fn tab_goes_through_buttons_and_cards_both_ways() {
    use Item::*;
    let row = View::Top.buttons(false);
    let mut seen = vec![];
    let mut focus = None;
    for _ in 0..8 {
        focus = tab(focus, false, row, &[Resume, Queue]);
        seen.push(focus.unwrap());
    }
    assert_eq!(
        seen,
        [
            Settings, Play, Library, Create, Exit, Resume, Queue, Settings
        ]
    );
    assert_eq!(tab(None, true, row, &[Resume]), Some(Resume));
    assert_eq!(tab(Some(Settings), true, row, &[]), Some(Exit));
}

#[test]
fn the_menu_speaks_the_chosen_language() {
    ritsu_lang::with("fr", || {
        assert_eq!(cards::outcome(Outcome::Failed(43)), "Échoué à 43\u{a0}%");
        assert_eq!(cards::outcome(Outcome::Left), "Pas terminé");
        assert_eq!(cards::ago(12 * 60), "il y a 12 min");
        assert_eq!(cards::ago(9 * 86400), "il y a 9 jours");
        let ctx = Context::default();
        crate::shortcuts::install(&ctx, &Settings::default());
        // The first letter may be more than one byte.
        assert_eq!(draw::hint(&ctx, Item::Play), "Jouer  P");
        assert!(draw::hint(&ctx, Item::Editor).starts_with("Éditeur de beatmaps  "));
        let tips = tips::all(&ctx);
        assert!(tips.iter().any(|tip| tip.contains("ouvre les réglages")));
        assert!(tips.iter().all(|tip| tip.matches('*').count() % 2 == 0));
    });
}

#[test]
fn every_language_fits_on_the_buttons() {
    let ctx = Context::default();
    let _ = ctx.run(RawInput::default(), |_| {});
    let mut wide = Vec::new();
    for (code, _) in ritsu_lang::all() {
        ritsu_lang::with(code, || {
            for size in WINDOWS {
                let screen = Rect::from_min_size(Pos2::ZERO, size.into());
                for stacked in [false, true] {
                    let frame = Frame::new(screen, stacked);
                    let label =
                        ritsu_framework::ui::Label::new(frame.text(), Color32::WHITE).bold();
                    for view in [View::Top, View::Create] {
                        for &item in view.buttons(stacked) {
                            let room = draw::room(&frame, view, item);
                            let lines = draw::lines(&ctx, &frame, view, item);
                            assert!(lines.len() <= 3, "{code} {size:?} {lines:?}");
                            for line in lines {
                                let width = label.measure(&ctx, &line).x;
                                if width > room {
                                    wide.push(format!("{code} {size:?} {line}: {width} > {room}"));
                                }
                            }
                        }
                    }
                }
                let u = Frame::new(screen, false).u;
                let label = ritsu_framework::ui::Label::new(1.7 * u, Color32::WHITE).bold();
                let card = Frame::new(screen, false).empty(screen.center());
                let texts = ["empty.get", "empty.link"].map(ritsu_lang::tr);
                for (rect, text) in draw::choices(&ctx, u, card).into_iter().zip(texts) {
                    let width = label.measure(&ctx, text).x;
                    if width > rect.width() - 2.4 * u {
                        wide.push(format!("{code} {size:?} {text}"));
                    }
                }
            }
        });
    }
    assert!(wide.is_empty(), "{wide:#?}");
}

#[test]
fn english_keeps_its_approved_single_line_in_full_hd() {
    let ctx = Context::default();
    let _ = ctx.run(RawInput::default(), |_| {});
    let frame = Frame::new(Rect::from_min_size(Pos2::ZERO, vec2(1920., 1080.)), false);
    for view in [View::Top, View::Create] {
        for &item in view.buttons(false) {
            assert_eq!(draw::lines(&ctx, &frame, view, item).len(), 1, "{item:?}");
        }
    }
}

#[test]
fn no_name_goes_behind_the_logo() {
    let ctx = Context::default();
    let _ = ctx.run(RawInput::default(), |_| {});
    for (code, _) in ritsu_lang::all() {
        ritsu_lang::with(code, || {
            for size in WINDOWS {
                let frame = Frame::new(Rect::from_min_size(Pos2::ZERO, size.into()), false);
                let (center, side) = frame.logo(true);
                let label = ritsu_framework::ui::Label::new(frame.text(), Color32::WHITE).bold();
                for shown in [View::Top, View::Create] {
                    // The other row is folded.
                    let width = |v, i| f32::from(v == shown) * frame.width(v, i, false);
                    let boxes = frame.buttons(center, width);
                    for (view, item, rect) in boxes.into_iter().filter(|b| b.0 == shown) {
                        let middle = draw::visible(&frame, item, rect).center().x;
                        for line in draw::lines(&ctx, &frame, view, item) {
                            let half = label.measure(&ctx, &line).x * 0.5;
                            let gap = (middle - center.x).abs() - half - side * 0.5;
                            assert!(gap >= 0., "{code} {size:?} {line}: {gap}");
                        }
                    }
                }
            }
        });
    }
}

#[test]
fn the_menu_says_what_it_does() {
    let mut p = Player::at_top();
    p.frame(vec![key(Key::ArrowRight, true, Modifiers::NONE)]);
    assert_eq!(p.cues, [Cue::HoverButton]);
    p.frame(vec![key(Key::Escape, true, Modifiers::NONE)]);
    assert_eq!(p.cues, [Cue::Fold]);
    p.frame(vec![key(Key::Escape, false, Modifiers::NONE)]);
    p.frame(vec![key(Key::Space, true, Modifiers::NONE)]);
    assert_eq!(p.cues, [Cue::Logo]);
    p.menu.ask_exit();
    p.frame(vec![]);
    assert_eq!(p.cues, [Cue::DialogIn]);
    p.frame(vec![key(Key::Escape, true, Modifiers::NONE)]);
    assert_eq!(p.cues, [Cue::Cancel]);
    p.frame(vec![]);
    assert_eq!(p.cues, [Cue::DialogOut]);
}

#[test]
fn the_logo_beats_only_under_the_pointer() {
    let mut p = Player::new();
    let beat = |index| {
        Some(Beat {
            index,
            phase: 0.,
            length_ms: 400.,
            kiai: false,
        })
    };
    p.beat = beat(3);
    p.frame(vec![]);
    p.beat = beat(4);
    p.frame(vec![]);
    assert_eq!(p.cues, []);
    let (center, _) =
        Frame::new(Rect::from_min_size(Pos2::ZERO, vec2(1920., 1080.)), false).logo(false);
    p.frame(vec![Event::PointerMoved(center)]);
    p.frame(vec![]);
    for (index, cue) in [
        (5, Cue::Beat),
        (6, Cue::Beat),
        (7, Cue::Beat),
        (8, Cue::Downbeat),
    ] {
        p.beat = beat(index);
        p.frame(vec![]);
        assert_eq!(p.cues, [cue], "{index}");
        p.frame(vec![]);
        assert_eq!(p.cues, []);
    }
}

#[test]
fn ritsu_says_hello_once_and_goodbye_as_it_fades() {
    let mut player = Player::new();
    player.settings.reduce_motion = false;
    player.frame(vec![]);
    assert_eq!(player.cues, [Cue::Welcome]);
    player.frame(vec![]);
    assert_eq!(player.cues, []);
    // Back from another screen: the menu was already open.
    let _ = player.ctx.run(RawInput::default(), |_| {});
    let _ = player.ctx.run(RawInput::default(), |_| {});
    player.frame(vec![]);
    assert!(!player.cues.contains(&Cue::Welcome));

    player.menu.ask_exit();
    player.frame(vec![]);
    assert_eq!(player.cues, [Cue::DialogIn]);
    player.hold(Key::ArrowDown);
    player.hold(Key::Enter);
    let mut heard = player.cues.clone();
    for _ in 0..10 {
        player.frame(vec![]);
        heard.extend(player.cues.clone());
    }
    assert_eq!(heard, [Cue::Goodbye]);
    assert!(!player.closed, "the window waits for the sound");
    player.wait(1.5);
    assert!(player.closed);
}

#[test]
fn without_animation_the_window_closes_at_once_and_says_less() {
    let mut player = Player::at_top();
    player.menu.ask_exit();
    player.frame(vec![]);
    player.hold(Key::ArrowDown);
    player.hold(Key::Enter);
    assert_eq!(player.cues, [Cue::Confirm]);
    player.frame(vec![]);
    assert!(!player.cues.contains(&Cue::Goodbye));
}

#[test]
fn the_parts_of_the_menu_are_moved_and_hidden_like_those_of_other_screens() {
    use ritsu_contracts::interface::{Placement, Slot};
    let mut player = Player::at_top();
    player.last = played(Outcome::Left);
    player.queue = vec![Some(0)];
    let seen = |player: &mut Player| {
        arrange::watch(&player.ctx);
        player.frame(vec![]);
        arrange::parts(&player.ctx)
    };
    for stacked in [false, true] {
        player.settings.menu_stacked = stacked;
        let parts = seen(&mut player);
        for slot in [
            Slot::HomeMenu,
            Slot::HomeLast,
            Slot::HomeQueue,
            Slot::HomeSong,
            Slot::HomeTip,
        ] {
            assert!(parts.iter().any(|part| part.slot == slot), "{slot:?}");
        }
    }
    player.settings.menu_stacked = false;
    player.wait(1.);
    let play = player.find(Item::Play);
    let sets = &mut player.settings.interface;
    sets.make_editable();
    let lower = Placement {
        offset: [0., 100.],
        ..Default::default()
    };
    assert!(sets.set_placement(Slot::HomeMenu, lower));
    player.wait(1.);
    assert_eq!(player.click(play, PointerButton::Primary), Choice::None);
    let there = play + vec2(0., 100. * 1080. / 768.);
    assert_eq!(player.click(there, PointerButton::Primary), Choice::Play);
    // Hidden, the keys still lead everywhere.
    let hidden = Placement {
        visible: false,
        ..lower
    };
    let sets = &mut player.settings.interface;
    assert!(sets.set_placement(Slot::HomeMenu, hidden));
    player.menu.open();
    player.wait(1.);
    assert_eq!(player.click(there, PointerButton::Primary), Choice::None);
    assert_eq!(player.press(Key::P), Choice::Play);
}

#[test]
fn live_motion_changes_keep_the_open_menu_and_respect_reduced_motion() {
    let mut player = Player::at_top();
    player.settings.menu_parallax = true;
    player.settings.reduce_motion = false;
    let at = pos2(1920., 540.);
    player.frame(vec![Event::PointerMoved(at)]);
    assert!((player.menu.lean.x - 0.0952).abs() < 0.001);
    let mut client = crate::Client {
        menu: player.menu,
        ..Default::default()
    };
    let changed = br#"{"parallax_scale":1.5,"response_ms":10,"silk_strength":0}"#;
    client.apply_menu_update(&player.ctx, MenuUpdate::motion(changed).unwrap());
    assert!(
        MenuUpdate::motion(br#"{"parallax_scale":3,"response_ms":0,"silk_strength":1}"#).is_err()
    );
    player.menu = client.menu;
    player.frame(vec![]);
    assert!(player.menu.lean.x > 0.85);
    assert_eq!(player.menu.tuning.parallax_scale, 1.5);
    assert!(player.menu.at_top());
    player.settings.reduce_motion = true;
    player.wait(0.2);
    assert_eq!(player.menu.lean, Vec2::ZERO);
}
