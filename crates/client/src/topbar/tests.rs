use super::*;
use crate::{
    Client,
    media::{Transport, Volume},
    notices::About,
    song_select::tests::{fixture_map, select_view},
};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput};
use ritsu_contracts::{
    MapInfo, Screen, Settings, Stats,
    catalogue::{Download, Request, Source},
};

/// A player in front of a Full HD window, 20 ms at a time. The places come
/// from the approved page.
struct Player {
    ctx: Context,
    client: Client,
    settings: Settings,
    maps: Vec<MapInfo>,
    selected: usize,
    screen: Screen,
    time: f64,
    pointer: Pos2,
}

const SETTINGS: Pos2 = pos2(23., 20.);
const HOME: Pos2 = pos2(70., 20.);
const LIBRARY: Pos2 = pos2(117., 20.);
/// Next to a song with this short title.
const GET: Pos2 = pos2(1455., 20.);
const MODES: [Pos2; 4] = [
    pos2(300.5, 20.),
    pos2(347.5, 20.),
    pos2(394.5, 20.),
    pos2(441.5, 20.),
];
const SKIN: Pos2 = pos2(185.5, 20.);
const INTERFACE: Pos2 = pos2(232.5, 20.);
const FIND: Pos2 = pos2(900., 20.);
const CLOCK: Pos2 = pos2(1698., 20.);
const BELL: Pos2 = pos2(1896., 20.);
const PROFILE: Pos2 = pos2(1793., 20.);
/// Inside the music player, from its left and top in units.
fn music(x: f32, y: f32) -> Pos2 {
    pos2(1450. + 10. * x, 48. + 10. * y)
}

fn map(title: &str, set: &str) -> MapInfo {
    let mut map = MapInfo {
        title: title.into(),
        duration_ms: 90_000.,
        ..fixture_map()
    };
    map.catalogue.set_id = Some(set.into());
    map
}
fn set(id: u64, title: &str) -> Download {
    Download {
        source: Source::Auto,
        id,
        video: false,
        title: title.into(),
        into: None,
    }
}
fn press(key: Key, modifiers: Modifiers) -> Vec<Event> {
    [true, false]
        .map(|pressed| Event::Key {
            key,
            modifiers,
            physical_key: None,
            pressed,
            repeat: false,
        })
        .into()
}

impl Player {
    fn new() -> Self {
        let settings = Settings {
            reduce_motion: true,
            ..Default::default()
        };
        let mut player = Self {
            ctx: Context::default(),
            client: Client::default(),
            settings,
            maps: vec![map("Amber", "1"), map("Beige", "2"), map("Coral", "3")],
            selected: 1,
            screen: Screen::Select,
            time: 0.,
            pointer: pos2(960., 700.),
        };
        player.settings.bar.shuffle = false;
        player.frame(vec![]);
        player
    }
    fn frame(&mut self, events: Vec<Event>) -> Action {
        self.time += 0.02;
        let modifiers = events
            .iter()
            .find_map(|e| match e {
                Event::Key { modifiers, .. } => Some(*modifiers),
                _ => None,
            })
            .unwrap_or_default();
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1920., 1080.))),
            max_texture_side: Some(8192),
            time: Some(self.time),
            modifiers,
            events,
            ..Default::default()
        };
        let stats = Stats::default();
        let view = View {
            selected: self.selected,
            screen: self.screen,
            ..select_view(&self.maps, &self.settings, &stats)
        };
        let client = &mut self.client;
        let mut action = Action::None;
        let _ = self.ctx.run(input, |ctx| {
            action = client.show(ctx, &view);
        });
        if let Action::Bar(bar) = &action {
            self.settings.bar = bar.clone();
        }
        action
    }
    /// The first thing asked for by these frames.
    fn frames(&mut self, frames: Vec<Vec<Event>>) -> Action {
        let mut asked = Action::None;
        for events in frames {
            let action = self.frame(events);
            if matches!(asked, Action::None) {
                asked = action;
            }
        }
        asked
    }
    fn key(&mut self, key: Key, modifiers: Modifiers) -> Action {
        self.frames(vec![press(key, modifiers), vec![]])
    }
    fn click_with(&mut self, at: Pos2, button: PointerButton) -> Action {
        self.pointer = at;
        let pointer = |pressed| {
            vec![Event::PointerButton {
                pos: at,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            }]
        };
        // Long enough apart for two clicks to stay two clicks.
        self.time += 1.;
        let still = vec![Event::PointerMoved(at)];
        self.frames(vec![still, vec![], pointer(true), pointer(false), vec![]])
    }
    fn click(&mut self, at: Pos2) -> Action {
        self.click_with(at, PointerButton::Primary)
    }
    fn popup(&self) -> Option<Popup> {
        state(&self.ctx, |s| s.popup)
    }
}

#[test]
fn every_button_leads_where_it_says() {
    let mut player = Player::new();
    player.click(HOME);
    assert!(player.client.is_home());
    for (at, mode) in
        MODES
            .into_iter()
            .zip([Ruleset::Osu, Ruleset::Taiko, Ruleset::Catch, Ruleset::Mania])
    {
        player.client.home();
        let action = player.click(at);
        assert!(matches!(action, Action::ChooseMode(m) if m == mode));
        assert!(!player.client.is_home());
    }
    assert!(matches!(player.click(FIND), Action::Palette));
    player.click(PROFILE);
    assert!(player.client.profile_open());
    player.click(GET);
    assert!(player.client.catalogue_open());
    // The bar stays above the catalogue, and the same button leaves it.
    player.click(GET);
    assert!(!player.client.catalogue_open());
    player.click(GET);
    player.click(HOME);
    assert!(player.client.is_home() && !player.client.catalogue_open());
    player.click(LIBRARY);
    assert!(player.client.collections_open());
    let mut player = Player::new();
    player.click(SETTINGS);
    assert!(player.client.settings_open());
}

#[test]
fn the_clock_goes_through_its_four_faces() {
    let mut player = Player::new();
    let mut seen = vec![];
    for _ in 0..4 {
        assert!(matches!(player.click(CLOCK), Action::Bar(_)));
        seen.push(player.settings.bar.clock);
    }
    let faces = [Clock::Run, Clock::Digital, Clock::Analog, Clock::Full];
    assert_eq!(seen, faces);
}

#[test]
fn keys_reach_what_the_bar_offers() {
    let mut player = Player::new();
    let ctrl = Modifiers::CTRL;
    assert!(matches!(player.key(Key::K, ctrl), Action::Palette));
    player.key(Key::P, ctrl);
    assert!(player.client.profile_open());
    let taiko = player.key(Key::Num2, ctrl);
    assert!(matches!(taiko, Action::ChooseMode(Ruleset::Taiko)));
    player.key(Key::Home, Modifiers::ALT);
    assert!(player.client.is_home());
    player.key(Key::B, ctrl);
    assert!(player.client.catalogue_open());
    player.key(Key::B, ctrl);
    assert!(!player.client.catalogue_open());
    for (key, with, popup) in [
        (Key::F6, Modifiers::NONE, Popup::Music),
        (Key::N, ctrl, Popup::Notices),
    ] {
        player.client.reveal_map();
        player.key(key, with);
        assert_eq!(player.popup(), Some(popup));
        player.key(key, with);
        assert_eq!(player.popup(), None);
        player.key(key, with);
        // Escape closes the panel only, then leaves the screen.
        player.key(Key::Escape, Modifiers::NONE);
        assert_eq!(player.popup(), None);
        assert!(!player.client.is_home());
        player.key(Key::Escape, Modifiers::NONE);
        assert!(player.client.is_home());
    }
    // Not over a drawer that covers the screen.
    player.key(Key::O, ctrl);
    assert!(player.client.settings_open());
    assert!(matches!(player.key(Key::K, ctrl), Action::None));
}

#[test]
fn a_click_outside_a_panel_only_closes_it() {
    let mut player = Player::new();
    let heart = pos2(40., 184.);
    for button in [BELL, pos2(1543., 20.)] {
        player.click(button);
        assert!(player.popup().is_some());
        assert!(is_open(&player.ctx));
        // On the heart of the beatmap, in Song Select.
        let action = player.click(heart);
        assert!(matches!(action, Action::None), "{action:?}");
        assert_eq!(player.popup(), None);
    }
    assert!(matches!(player.click(heart), Action::Favorite(_)));
    // One panel at a time, and the same button closes it.
    player.click(BELL);
    player.click(pos2(1543., 20.));
    assert_eq!(player.popup(), Some(Popup::Music));
    player.click(pos2(1543., 20.));
    assert_eq!(player.popup(), None);
}

#[test]
fn a_right_click_on_the_profile_switches_to_another() {
    let open = || {
        let mut player = Player::new();
        let profiles = [("a", "Local"), ("b", "Second")];
        let profiles = profiles.map(|(id, name)| (id.into(), name.into())).into();
        player.client.set_profiles("a".into(), profiles);
        player.click_with(PROFILE, PointerButton::Secondary);
        assert!(is_open(&player.ctx));
        player
    };
    // The menu ends at the right edge, 46 px under the bar.
    let row = |i: f32| pos2(1700., 52. + 19.5 + 39. * i);
    let action = open().click(row(1.));
    assert!(matches!(action, Action::Local(LocalAction::Switch(id)) if id == "b"));
    let mut player = open();
    assert!(matches!(player.click(row(0.)), Action::None));
    assert!(!is_open(&player.ctx));
    let mut player = open();
    player.click(row(2.3));
    assert!(player.client.profile_open());
    let mut player = open();
    player.click(row(3.3));
    assert!(player.client.profile_open());
    let mut player = open();
    player.key(Key::Escape, Modifiers::NONE);
    assert!(!is_open(&player.ctx) && !player.client.is_home());
}

#[test]
fn the_player_controls_the_song() {
    let mut player = Player::new();
    player.client.set_transport(Some((2., 90., false)));
    player.key(Key::F6, Modifiers::NONE);
    let mut heard = |at| {
        let action = player.click(at);
        (action, player.client.take_transport())
    };
    let (_, asked) = heard(music(23., 21.7));
    assert_eq!(asked, Some(Transport::Toggle));
    let (action, asked) = heard(music(28.1, 21.7));
    assert!(matches!(action, Action::Select(2)));
    assert_eq!(asked, Some(Transport::Start));
    let (action, _) = heard(music(17.9, 21.7));
    assert!(matches!(action, Action::Select(0)), "{action:?}");
    let (_, asked) = heard(music(23., 17.4));
    let Some(Transport::Seek(at)) = asked else {
        panic!("{asked:?}")
    };
    assert!((44. ..46.).contains(&at), "{at}");

    let (action, _) = heard(music(3.3, 21.7));
    assert!(matches!(action, Action::Bar(bar) if bar.shuffle));
    // Late in a song, going back starts it again.
    player.settings.bar.shuffle = false;
    player.client.set_transport(Some((9., 90., false)));
    assert!(matches!(player.click(music(17.9, 21.7)), Action::None));
    assert_eq!(player.client.take_transport(), Some(Transport::Start));
}

#[test]
fn the_player_sets_the_volume() {
    let mut player = Player::new();
    player.key(Key::F6, Modifiers::NONE);
    player.click(music(3.3, 26.6));
    assert_eq!(player.client.take_volume(), Some(Volume::Mute));
    player.click(music(22.05, 26.6));
    let volume = player.client.take_volume();
    let Some(Volume::Set(value)) = volume else {
        panic!("{volume:?}")
    };
    assert!((value - 0.5).abs() < 0.02, "{value}");
    // The wheel does too, over the button.
    player.key(Key::Escape, Modifiers::NONE);
    player.frames(vec![vec![Event::PointerMoved(pos2(960., 600.))], vec![]]);
    assert_eq!(
        crate::wheel_sets_volume(&player.ctx),
        Some(crate::Wheel::Volume)
    );
    let over = vec![Event::PointerMoved(pos2(1543., 20.))];
    player.frames(vec![over, vec![]]);
    assert_eq!(
        crate::wheel_sets_volume(&player.ctx),
        Some(crate::Wheel::Master)
    );
}

#[test]
fn a_song_of_the_playlist_plays_with_one_click() {
    let mut player = Player::new();
    player.key(Key::F6, Modifiers::NONE);
    let row = |i: f32| music(10., 36. + 1.9 + 3.8 * i);
    // Closed at first, so nothing is there.
    player.click(music(42.7, 21.7));
    assert!(player.settings.bar.playlist);
    assert!(matches!(player.click(row(2.)), Action::Select(2)));
    assert_eq!(player.client.take_transport(), Some(Transport::Start));
    // The current one starts again, without selecting anything.
    assert!(matches!(player.click(row(1.)), Action::None));
    assert_eq!(player.client.take_transport(), Some(Transport::Start));
    player.click(music(10., 33.));
    player.frame(vec![Event::Text("amb".into())]);
    assert!(matches!(player.click(row(0.)), Action::Select(0)));
}

#[test]
fn the_music_player_leads_to_the_song_from_the_main_menu() {
    let mut player = Player::new();
    player.client.home();
    player.key(Key::F6, Modifiers::NONE);
    player.click(music(40., 2.6));
    assert!(!player.client.is_home());
    assert_eq!(player.popup(), None);
}

#[test]
fn song_keys_leave_song_select_its_own() {
    let mut player = Player::new();
    player.client.set_transport(Some((2., 90., false)));
    player.client.home();
    let next = player.key(Key::F5, Modifiers::NONE);
    assert!(matches!(next, Action::Select(2)));
    player.client.take_transport();
    player.key(Key::F3, Modifiers::NONE);
    assert_eq!(player.client.take_transport(), Some(Transport::Toggle));
    player.client.reveal_map();
    player.key(Key::F3, Modifiers::NONE);
    assert_eq!(player.client.take_transport(), None);
}

#[test]
fn the_bar_goes_away_until_it_is_called_back() {
    let mut player = Player::new();
    player.key(Key::T, Modifiers::CTRL);
    player.click(HOME);
    assert!(!player.client.is_home());
    player.key(Key::T, Modifiers::CTRL);
    player.click(HOME);
    assert!(player.client.is_home());
}

#[test]
fn downloads_finish_fail_and_start_again_from_the_bell() {
    let mut player = Player::new();
    player.client.download(vec![set(7, "Dune")]);
    let asked = player.frame(vec![]);
    let started = |action: &Action, id| matches!(action, Action::Catalogue(Request::Download(_, got)) if *got == id);
    assert!(started(&asked, 7), "{asked:?}");
    player.client.set_download(true, 0.4);
    player.click(BELL);
    assert_eq!(state(&player.ctx, |s| s.live.running), Some(0.4));
    // Its cross gives it up, without a word.
    player.click(pos2(1470. + 12. + 416. - 21., 48. + 82. + 22.));
    assert!(player.client.take_download_stop());
    player.client.catalogue_result(Err("Cancelled".into()));
    assert_eq!(player.client.notices.unread(), 0);

    player.client.download(vec![set(8, "Dune")]);
    player.client.set_download(false, 0.);
    let asked = player.frame(vec![]);
    assert!(started(&asked, 8));
    player.client.catalogue_result(Err("HTTP 500".into()));
    player.client.set_download(false, 0.);
    // The panel was open, so the button is there: under two lines of text.
    let asked = player.click(pos2(1470. + 12. + 70., 48. + 82. + 61. + 17.));
    assert!(started(&asked, 8), "{asked:?}");
    assert!(player.client.notices.list().is_empty());
}

#[test]
fn a_new_beatmap_plays_from_its_card() {
    let new = |sets: &[(&str, &str)]| {
        let mut player = Player::new();
        player.client.home();
        let sets = sets.iter().map(|(id, name)| ((*id).into(), (*name).into()));
        player.client.library_ready(sets.collect());
        player.time += 1.;
        player.frame(vec![]);
        player
    };
    // Anywhere on the card, in the corner.
    let action = new(&[("3", "Coral")]).click(pos2(1700., 60.));
    assert!(matches!(action, Action::PlayRow(2)), "{action:?}");
    let mut player = new(&[("1", "Amber"), ("3", "Coral")]);
    let action = player.click(pos2(1700., 60.));
    assert!(matches!(action, Action::Select(0)), "{action:?}");
    assert!(!player.client.is_home());
}

#[test]
fn the_bell_counts_what_was_not_seen() {
    let mut player = Player::new();
    player.client.notify("One".into());
    player.client.warn("Two".into());
    player.client.note("Quiet".into());
    player.frame(vec![]);
    assert_eq!(state(&player.ctx, |s| s.live.unread), 2);
    player.click(BELL);
    assert_eq!(state(&player.ctx, |s| s.live.unread), 0);
    player.click(BELL);
    assert_eq!(player.client.notices.unread(), 0);
    // A right click removes one.
    player.click(BELL);
    let card = pos2(1600., 48. + 82. + 20.);
    player.click_with(card, PointerButton::Secondary);
    let left: Vec<_> = player.client.notices.list().iter().collect();
    assert_eq!(left.len(), 2);
    assert_eq!(left[0].about, About::Problem("Two".into()));
}

#[test]
fn nothing_shows_in_the_corner_during_a_play() {
    let mut player = Player::new();
    player.screen = Screen::Playing;
    player.frame(vec![]);
    player.client.notify("Imported".into());
    player.frame(vec![]);
    assert_eq!(player.client.notices.pause(player.time), None);
    player.screen = Screen::Select;
    for _ in 0..40 {
        player.frame(vec![]);
    }
    assert!(player.client.notices.pause(player.time).is_some());
}

/// The bar alone, as the screens draw it.
fn show(ctx: &Context, current: Destination, enabled: bool) -> Destination {
    let mut state = begin(ctx, current, enabled);
    state.popup = None;
    let mut hit = draw::Hit::new();
    bar(ctx, &mut state, current, enabled, false, &mut hit);
    ctx.data_mut(|d| d.insert_temp(state_id(), state));
    hit.go.unwrap_or(Destination::None)
}

/// Click on a bar without a client around it.
fn limited(at: Pos2, current: Destination, tucked: bool) -> Destination {
    let ctx = Context::default();
    let mut result = Destination::None;
    for (i, pressed) in [None, None, Some(true), Some(false)]
        .into_iter()
        .enumerate()
    {
        let mut events = vec![Event::PointerMoved(at)];
        events.extend(pressed.map(|pressed| Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }));
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1920., 1080.))),
            time: Some(i as f64 * 0.5),
            events,
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| {
            tuck(ctx, tucked);
            result = show(ctx, current, true);
        });
    }
    result
}

#[test]
fn a_screen_of_its_own_only_offers_the_ways_out() {
    let click = |at| limited(at, Destination::Workshop, false);
    assert_eq!(click(SETTINGS), Destination::Settings);
    assert_eq!(click(HOME), Destination::Home);
    assert_eq!(click(MODES[0]), Destination::Select);
    for at in [LIBRARY, GET, MODES[2], FIND, BELL, PROFILE] {
        assert_eq!(click(at), Destination::None, "{at:?}");
    }
}

#[test]
fn a_tucked_bar_ignores_the_pointer() {
    let click = |tucked| limited(SETTINGS, Destination::Home, tucked);
    assert_eq!(click(false), Destination::Settings);
    assert_eq!(click(true), Destination::None);
}

#[test]
fn both_workshops_open_from_the_bar_which_stays_over_them() {
    let mut player = Player::new();
    player.client.open_menu();
    player.frame(vec![]);
    assert!(matches!(player.click(SKIN), Action::Workshop));
    player.click(INTERFACE);
    player.frame(vec![]);
    assert!(player.client.settings.interface_open());
    // The song is chosen from there, and the screen of the scene follows it.
    let song = pos2(1520., 20.);
    player.click(song);
    assert!(is_open(&player.ctx));
    player.frame(press(Key::Escape, Modifiers::NONE));
    player.frame(vec![]);
    assert!(!is_open(&player.ctx));
    assert!(
        player.client.settings.interface_open(),
        "only the panel closed"
    );
    player.click(LIBRARY);
    player.frame(vec![]);
    assert!(!player.client.settings.interface_open());
    assert!(player.client.library_open());
}

#[test]
fn the_other_workshop_is_reached_from_the_bar() {
    let mut player = Player::new();
    player.click(INTERFACE);
    player.frame(vec![]);
    let mut asked = matches!(player.click(SKIN), Action::Workshop);
    for _ in 0..3 {
        asked |= matches!(player.frame(vec![]), Action::Workshop);
    }
    assert!(asked);
    assert!(!player.client.settings.interface_open());
}
