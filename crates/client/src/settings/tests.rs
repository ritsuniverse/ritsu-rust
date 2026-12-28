use super::{
    page::To,
    tree::{self, Kind},
    *,
};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use ritsu_contracts::{CaptureMode, PrecalcAction, ProfileAction};
use ritsu_framework::ui::{cue, painted};
use ritsu_lang::tr;

/// Someone in front of the settings. The game keeps what it is given.
struct Player {
    ctx: Context,
    panel: SettingsPanel,
    current: Settings,
    time: f64,
    size: egui::Vec2,
    /// Settings handed over, then everything else that was asked.
    saved: Vec<Settings>,
    asked: Vec<Action>,
    /// The game says no.
    refuses: bool,
    texts: Vec<String>,
    cut: std::collections::BTreeSet<String>,
}

impl Player {
    fn new() -> Self {
        Self::with(Settings::default())
    }
    fn with(current: Settings) -> Self {
        let mut player = Self {
            ctx: Context::default(),
            panel: SettingsPanel::default(),
            current,
            time: 0.,
            size: vec2(1920., 1080.),
            saved: vec![],
            asked: vec![],
            refuses: false,
            texts: vec![],
            cut: Default::default(),
        };
        player.panel.host.local.manage = true;
        player.panel.host.can_manage = true;
        player.panel.open(&player.current);
        painted(&player.ctx);
        player.rest();
        player
    }
    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.05;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            focused: true,
            events,
            ..Default::default()
        };
        let mut action = Action::None;
        let _ = self.ctx.run(input, |ctx| {
            shortcuts::install(ctx, &self.current);
            action = self.panel.show(ctx, &self.current, None);
        });
        match action {
            Action::None => {}
            Action::Settings(next) => {
                if !self.refuses {
                    self.current = next.clone();
                }
                self.saved.push(next);
            }
            other => self.asked.push(other),
        }
        let painted = painted(&self.ctx);
        let cut = painted.iter().filter(|t| t.cut).map(|t| t.text.clone());
        self.cut.extend(cut);
        self.texts = painted.into_iter().map(|t| t.text).collect();
    }
    /// Long enough for what moves and for what waits before it is saved.
    fn rest(&mut self) {
        for _ in 0..24 {
            self.frame(vec![]);
        }
    }
    fn go(&mut self, key: &'static str) {
        self.panel.page.go(To::Item(key));
        self.rest();
    }
    fn at(&self, id: Id) -> Pos2 {
        let hit = self.ctx.read_response(id);
        hit.unwrap_or_else(|| panic!("nothing at {id:?} in {:?}", self.texts))
            .rect
            .center()
    }
    fn button(&mut self, pos: Pos2, pressed: bool) {
        self.frame(vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            },
        ]);
    }
    fn click(&mut self, id: Id) {
        let pos = self.at(id);
        self.frame(vec![Event::PointerMoved(pos)]);
        self.button(pos, true);
        self.button(pos, false);
    }
    fn press(&mut self, key: Key) {
        self.press_with(key, Modifiers::NONE);
    }
    fn press_with(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }]);
        }
    }
    fn write(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.into())]);
        self.frame(vec![]);
    }
    fn reads(&self, text: &str) -> bool {
        self.texts.iter().any(|t| t == text)
    }
}
fn set(key: &'static str) -> Id {
    Id::new(("set", key))
}

#[test]
fn every_setting_has_its_texts_in_every_language() {
    let mut missing = vec![];
    let mut seen = std::collections::HashSet::new();
    for (code, _) in ritsu_lang::all() {
        ritsu_lang::with(code, || {
            let mut need = |key: &'static str| {
                if tr(key) == key {
                    missing.push(format!("{code} {key}"));
                }
            };
            for category in tree::ALL {
                need(category.group);
                assert_ne!(category.name(), format!("set.cat.{}.name", category.id));
                for part in category.parts {
                    assert_ne!(part.name(), format!("set.part.{}.name", part.id));
                }
            }
            for command in shortcuts::ALL {
                assert_ne!(command.name(), format!("keys.{command:?}"));
            }
            for (_, _, item) in tree::items() {
                let named = match &item.kind {
                    Kind::Pick(pick) => {
                        pick.options.iter().for_each(|key| need(key));
                        true
                    }
                    Kind::Buttons(all) => {
                        all.iter().for_each(|(key, _)| need(key));
                        false
                    }
                    Kind::Draft(_, _, all) => {
                        all.iter().for_each(|(key, _)| need(key));
                        need(item.hint());
                        true
                    }
                    Kind::Text(..) => {
                        need(item.hint());
                        true
                    }
                    Kind::Ask { button, yes, .. } => {
                        need(button);
                        need(yes);
                        true
                    }
                    Kind::Say(_) | Kind::Drawn(_) => false,
                    _ => true,
                };
                if named && item.name().is_none() {
                    need(item.key);
                }
                if item.needs.is_some() && item.need().is_empty() {
                    need(item.key);
                }
                if code == "en" {
                    assert!(seen.insert(item.key), "{} is there twice", item.key);
                }
            }
        });
    }
    assert!(missing.is_empty(), "{missing:#?}");
}

#[test]
fn every_setting_goes_back_to_usual() {
    let mut host = Host {
        now: Settings {
            fps: 240,
            ..Default::default()
        },
        ..Default::default()
    };
    for (_, _, item) in tree::items() {
        match &item.kind {
            Kind::Switch(get, field) => *field(&mut host.now) = !*get(&Settings::default()),
            Kind::Number(number) => {
                let low = number.slider().text((number.at)(&host.now));
                (number.to)(&mut host.now, 1.);
                let same = number.slider().text((number.at)(&host.now)) == low;
                if same {
                    (number.to)(&mut host.now, 50.);
                }
            }
            Kind::Pick(pick) => {
                let next = ((pick.at)(&host.now) + 1) % pick.options.len();
                (pick.to)(&mut host.now, next);
                assert_eq!((pick.at)(&host.now), next, "{}", item.key);
            }
            _ => {}
        }
    }
    for (_, _, item) in tree::items() {
        item.restore(&mut host);
        assert!(!item.changed(&host), "{}", item.key);
    }
    assert_eq!(host.now, Settings::default());
}

#[test]
fn a_switch_is_saved_shortly_after_and_once() {
    let mut p = Player::new();
    p.go("trail");
    p.click(set("trail"));
    assert_eq!(p.saved.len(), 0);
    p.rest();
    assert_eq!(p.saved.len(), 1);
    assert_ne!(p.current.trail, Settings::default().trail);
    p.rest();
    assert_eq!(p.saved.len(), 1);
    // The gold arrow beside it.
    p.click(set("trail").with("reset"));
    p.rest();
    assert_eq!(p.current, Settings::default());
}

#[test]
fn a_slider_is_saved_when_it_is_let_go() {
    let mut p = Player::new();
    p.go("dim");
    let track = set("dim").with("track");
    let rect = p.ctx.read_response(track).unwrap().rect;
    p.button(rect.left_center() + vec2(60., 0.), true);
    for _ in 0..30 {
        p.frame(vec![]);
    }
    let dim = p.panel.host.now.dim;
    assert_ne!(dim, p.current.dim);
    assert!(p.saved.is_empty(), "still held");
    p.button(rect.left_center() + vec2(60., 0.), false);
    p.rest();
    assert_eq!(p.current.dim, dim);
    assert_eq!(p.saved.len(), 1);
}

#[test]
fn closing_saves_what_was_just_changed() {
    let mut p = Player::new();
    p.go("numbers");
    p.click(set("numbers"));
    p.press(Key::Escape);
    assert!(!p.panel.is_open());
    assert_ne!(p.current.numbers, Settings::default().numbers);
}

#[test]
fn a_refused_change_is_not_asked_again() {
    let mut p = Player::new();
    p.refuses = true;
    p.go("trail");
    p.click(set("trail"));
    p.rest();
    p.rest();
    assert_eq!(p.saved.len(), 1);
}

#[test]
fn a_channel_is_joined_once_it_is_written() {
    let mut p = Player::new();
    p.go("twitch");
    p.click(set("twitch"));
    p.rest();
    assert!(p.saved.is_empty(), "no channel yet");
    assert!(p.reads(tr("set.twitch_state.channel")));
    p.click(set("channel"));
    for letter in ["some", "_", "channel"] {
        p.write(letter);
        p.rest();
    }
    assert!(p.saved.is_empty(), "still typing");
    p.press(Key::Enter);
    p.rest();
    assert_eq!(p.saved.len(), 1);
    assert!(p.current.twitch.enabled);
    assert_eq!(p.current.twitch.channel, "some_channel");
}

#[test]
fn typing_searches_and_escape_goes_back_one_step_at_a_time() {
    let mut p = Player::with(Settings {
        skip_breaks: false,
        ..Default::default()
    });
    p.write("skip");
    p.rest();
    assert!(p.reads("Skip breaks"));
    assert!(!p.reads("Cursor trail"));
    // One that waits for another says which.
    assert!(p.reads("Only used with “Skip breaks”"), "{:?}", p.texts);
    p.press(Key::Escape);
    p.rest();
    assert!(p.panel.is_open());
    assert_eq!(p.panel.page.search, "");
    p.press(Key::Escape);
    assert!(!p.panel.is_open());
}

#[test]
fn letters_go_to_the_search_after_a_click_elsewhere() {
    let mut p = Player::new();
    p.go("trail");
    p.click(set("trail"));
    p.write("bl");
    p.write("ur");
    assert_eq!(p.panel.page.search, "blur");
}

#[test]
fn a_search_that_is_already_written_goes_on_at_its_end() {
    let mut p = Player::new();
    p.press(Key::Escape);
    p.panel.open(&p.current);
    p.panel.page.search = "ski".into();
    p.rest();
    p.write("p");
    assert_eq!(p.panel.page.search, "skip");
}

#[test]
fn a_search_understands_french_and_every_word_counts() {
    let mut p = Player::new();
    for (text, there, not) in [
        (
            "souris molette",
            "Wheel does not change volume in game",
            "Sensitivity",
        ),
        ("décalage", "Universal offset", "Sensitivity"),
        ("vulkan", "Renderer", "Fullscreen"),
        ("tablet", "Use the pen area", "Sensitivity"),
    ] {
        p.panel.page.search = text.into();
        p.rest();
        assert!(p.reads(there), "{text}: {:?}", p.texts);
        assert!(!p.reads(not), "{text}");
    }
    p.panel.page.search = "zzzz".into();
    p.rest();
    assert!(p.reads("No setting matches “zzzz”."));
    p.click(Id::new("settings-everywhere"));
    p.rest();
    assert!(matches!(p.asked[..], [Action::Palette]));
    assert!(!p.panel.is_open());
}

#[test]
fn only_the_changed_settings_can_show_then_all_go_back() {
    let mut p = Player::with(Settings {
        dim: 0.2,
        trail: !Settings::default().trail,
        ..Default::default()
    });
    assert!(p.reads("2 changed"));
    p.click(Id::new("settings-changed"));
    p.rest();
    assert!(p.reads("Background dim") && p.reads("Cursor trail"));
    assert!(!p.reads("Background blur"));
    p.click(Id::new(("settings-back-to-usual", "set.reset_all")));
    p.rest();
    assert!(p.saved.is_empty(), "it asks first");
    p.click(Id::new(("settings-back-to-usual", "set.reset_sure")));
    p.rest();
    assert_eq!(p.current, Settings::default());
}

#[test]
fn a_setting_opened_from_the_search_is_in_view() {
    let settings = Settings::default();
    for row in find_rows(&settings) {
        let crate::finder::Run::Setting(page, key) = row.run else {
            panic!("{}", row.id)
        };
        assert!(tree::ALL.iter().any(|category| category.id == page));
        assert!(key.is_empty() || row.id.contains(key), "{}", row.id);
    }
    for (page, key, name) in [
        ("gameplay", "hud", "Show the HUD"),
        ("screens", "hud", "Show the HUD"),
        ("debug", "gpu", "Also read the graphics card"),
        ("input", "threshold", "Threshold"),
    ] {
        let mut p = Player::new();
        p.panel.select_category(page);
        p.panel.page.go_to(page, key);
        p.rest();
        p.rest();
        if tree::items().any(|(category, _, item)| category.id == page && item.key == key) {
            assert!(p.reads(name), "{key}");
            let y = p.at(set(key)).y;
            assert!((100. ..1000.).contains(&y), "{key} {y}");
        }
    }
}

#[test]
fn the_list_on_the_left_leads_to_each_category() {
    let mut p = Player::new();
    for category in tree::ALL {
        p.click(Id::new(("settings-nav", category.id)));
        p.rest();
        p.rest();
        assert!(p.reads(category.name()), "{}", category.id);
        assert_eq!(p.panel.page.place().0, category.id);
    }
}

#[test]
fn trial_reset_is_confirmed_and_separate_from_ratings() {
    let mut p = Player::new();
    p.panel.host.trial_ready = true;
    p.go("trial_reset");
    p.click(set("trial_reset"));
    p.rest();
    assert!(!p.panel.host.restart_trial);
    p.press(Key::Escape);
    p.rest();
    assert!(!p.panel.host.restart_trial);
    p.click(set("trial_reset"));
    p.rest();
    p.click(set("trial_reset").with("yes"));
    p.rest();
    assert!(p.panel.host.restart_trial && p.asked.is_empty());
}

#[test]
fn clearing_the_cache_asks_first() {
    let mut p = Player::new();
    p.go("grid_clear");
    p.click(set("grid_clear"));
    p.rest();
    assert!(p.asked.is_empty());
    p.press(Key::Escape);
    p.rest();
    assert!(p.panel.is_open() && p.panel.host.asking.is_none());
    p.click(set("grid_clear"));
    p.rest();
    p.click(set("grid_clear").with("yes"));
    p.rest();
    assert!(matches!(
        p.asked[..],
        [Action::Precalc(PrecalcAction::Clear)]
    ));
}

#[test]
fn what_is_asked_follows_what_was_just_changed() {
    let mut p = Player::new();
    p.panel.host.status.map_available = true;
    p.go("numbers");
    p.click(set("numbers"));
    p.panel.host.leave(Action::Workshop);
    p.frame(vec![]);
    assert_eq!((p.saved.len(), p.asked.len()), (1, 0));
    assert!(p.panel.is_open());
    p.frame(vec![]);
    assert!(matches!(p.asked[..], [Action::Workshop]));
    assert!(!p.panel.is_open());
}

#[test]
fn a_recording_starts_and_stops() {
    let mut p = Player::new();
    p.panel.host.gpu = true;
    p.go("record_stop");
    p.panel.page.go(To::Part("debug", "profiler"));
    p.rest();
    p.click(set("record").with(0_usize));
    p.panel.host.status.active = Some(CaptureMode::Continuous);
    p.rest();
    p.click(set("record_stop").with(0_usize));
    p.rest();
    assert!(matches!(
        p.asked[..],
        [
            Action::Profile(ProfileAction::Start(CaptureMode::Continuous, true)),
            Action::Profile(ProfileAction::Stop)
        ]
    ));
}

#[test]
fn a_click_on_a_miss_sound_plays_it_and_keeps_it() {
    use ritsu_framework::voices::misses;
    let mut p = Player::new();
    p.panel.page.go(To::Part("debug", "miss"));
    p.rest();
    for (n, name) in (0_u8..).zip(misses::NAMES) {
        cue::take(&p.ctx);
        p.click(Id::new(("set-miss", n)));
        let cues: Vec<_> = cue::take(&p.ctx).iter().map(|said| said.cue).collect();
        assert!(cues.contains(&cue::Cue::Miss(n)), "{name} {cues:?}");
        assert!(!cues.contains(&cue::Cue::Press), "{name} {cues:?}");
        p.rest();
        assert_eq!(p.current.miss_sound, n, "{name}");
    }
}

#[test]
fn a_key_is_changed_with_a_click_then_a_press() {
    let mut p = Player::new();
    p.go("keys");
    p.click(Id::new("set-configure"));
    p.rest();
    p.panel.host.keys.search("mods");
    p.rest();
    let id = |name: &str| Id::new(("set-key", name.to_owned()));
    p.click(id("Command(Mods)"));
    p.press(Key::F2);
    p.rest();
    assert!(p.reads("F2 is already used by “Random”."));
    assert!(p.saved.is_empty());
    p.click(Id::new("set-key-clash").with("swap"));
    p.rest();
    let command = |command: shortcuts::Command| command.binding(&p.current).label();
    assert_eq!(command(shortcuts::Command::Mods), "F2");
    assert_eq!(command(shortcuts::Command::Random), "F1");
    // Escape cancels, then leaves the search, the keys and the settings.
    p.click(id("Command(Mods)"));
    p.press(Key::Escape);
    p.rest();
    assert!(!p.panel.host.keys.waits());
    assert_eq!(p.panel.host.pane, Pane::Keys);
    p.press(Key::Escape);
    p.rest();
    p.press(Key::Escape);
    p.rest();
    assert_eq!(p.panel.host.pane, Pane::None);
    assert!(p.panel.is_open());
}

#[test]
fn shift_can_be_a_key_of_the_game_and_a_shortcut() {
    use ritsu_framework::keyboard::spare_named;
    let mut p = Player::new();
    p.go("keys");
    p.click(Id::new("set-configure"));
    p.rest();
    let (shift, ctrl) = (spare_named("LeftShift"), spare_named("LeftCtrl"));
    let (shift, ctrl) = (shift.unwrap(), ctrl.unwrap());
    let id = |name: &str| Id::new(("set-key", name.to_owned()));
    let retry = |p: &Player| shortcuts::Command::Retry.binding(&p.current).label();
    p.panel.host.keys.search("retry");
    p.rest();
    p.click(id("Command(Retry)"));
    p.press_with(shift, Modifiers::SHIFT);
    p.rest();
    assert_eq!(retry(&p), "Left Shift");
    // Held before a letter, it only goes with it.
    p.click(id("Command(Retry)"));
    let event = |key, pressed, modifiers| Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    };
    p.frame(vec![event(ctrl, true, Modifiers::CTRL)]);
    assert!(p.panel.host.keys.waits());
    p.frame(vec![event(Key::U, true, Modifiers::CTRL)]);
    p.frame(vec![event(ctrl, false, Modifiers::NONE)]);
    p.rest();
    assert_eq!(retry(&p), "Ctrl+U");
    p.panel.host.keys.search("");
    for (name, search) in [("Hit(0)", "osu"), ("Mode(Catch, 1)", "catch")] {
        p.panel.host.keys.search(search);
        p.rest();
        p.click(id(name));
        p.press_with(ctrl, Modifiers::CTRL);
        p.rest();
        assert!(!p.panel.host.keys.waits(), "{name}");
    }
    assert_eq!(p.current.keys[0], 162);
    assert_eq!(p.current.native_keys.catch[1], 162);
}

#[test]
fn escape_leaves_the_workshop_before_the_settings() {
    let mut p = Player::new();
    p.go("workshops");
    p.panel.page.go(To::Part("appearance", "workshops"));
    p.rest();
    p.click(Id::new(("set-workshop", "interface")));
    p.rest();
    assert!(p.panel.interface_open());
    assert!(p.reads("Beatmap panels"));
    p.press(Key::Escape);
    p.rest();
    assert!(p.panel.is_open() && !p.panel.interface_open());
    p.press(Key::Escape);
    assert!(!p.panel.is_open());
}

#[test]
fn a_click_beside_the_panel_closes_it() {
    let mut p = Player::new();
    p.click(Id::new("settings-dismiss"));
    assert!(!p.panel.is_open());
    assert!(!p.panel.select_category("online"));
}

#[test]
fn leaving_fullscreen_stays_on_the_same_setting() {
    let mut p = Player::new();
    p.panel.page.go(To::Category("graphics"));
    p.rest();
    let before = p.at(set("fullscreen")).y / p.size.y;
    for size in [vec2(1280., 720.), vec2(1920., 1080.), vec2(1600., 900.)] {
        p.click(set("fullscreen"));
        p.size = size;
        p.rest();
        let after = p.at(set("fullscreen")).y / size.y;
        assert!((after - before).abs() < 0.005, "{size} {before} {after}");
        assert_eq!(p.panel.page.place().0, "graphics", "{size}");
    }
}

#[test]
fn a_part_of_the_screens_opens_alone_over_its_screen() {
    let fold = |part: &'static str| Id::new(("set-fold", part));
    let mut p = Player::new();
    p.panel.host.behind = Some(Seen::Home);
    p.panel.page.go(To::Category("screens"));
    p.rest();
    assert!(!p.reads("Beatmap panels") && !p.reads("Menu tips"));
    p.click(fold("select"));
    p.rest();
    assert!(p.reads("Beatmap panels"));
    assert_eq!(p.panel.host.go.take(), Some(Seen::Select));
    p.panel.host.behind = Some(Seen::Select);
    p.click(fold("menus"));
    p.rest();
    assert!(p.reads("Menu tips") && !p.reads("Beatmap panels"));
    assert_eq!(p.panel.host.go.take(), Some(Seen::Home));
    p.click(fold("mods"));
    assert_eq!(p.panel.host.go.take(), Some(Seen::Mods));
    p.rest();
    // A second click closes it and goes nowhere.
    p.click(fold("mods"));
    p.rest();
    assert!(!p.reads("Mod badges"));
    assert_eq!(p.panel.host.go.take(), None);
    // Nothing to go to from here for what only shows in a game.
    p.click(fold("playing"));
    p.rest();
    assert!(p.reads("Show the HUD"));
    assert_eq!(p.panel.host.go.take(), None);
    // During a game it only opens.
    p.panel.host.behind = Some(Seen::Play);
    p.panel.page.go(To::Category("screens"));
    p.rest();
    p.click(fold("select"));
    p.rest();
    assert!(p.reads("Beatmap panels"));
    assert_eq!(p.panel.host.go.take(), None);
    // The search and Ctrl+K reach what is closed.
    p.write("badges");
    p.rest();
    assert!(p.reads("Mod badges"));
    p.go("tips");
    assert!(p.reads("Menu tips"));
    assert_eq!(p.panel.host.go.take(), None);
}

#[test]
fn a_skin_is_found_by_its_name() {
    let mut p = Player::new();
    let skin = |name: &str| ritsu_contracts::SkinChoice {
        name: name.into(),
        path: name.into(),
        active: false,
        pinned: false,
        lazer: false,
    };
    p.panel.host.skins = ["WhiteCat", "Aristia", "White night"].map(skin).into();
    p.go("skin");
    p.click(set("skin"));
    p.rest();
    p.write("whi ni");
    p.rest();
    assert!(p.reads("White night") && !p.reads("Aristia") && !p.reads("WhiteCat"));
    p.press(Key::Enter);
    p.rest();
    assert!(matches!(&p.asked[..], [Action::Skin(Some(path))] if path.ends_with("White night")));
    assert_eq!(p.panel.page.search, "");
}

#[test]
fn tab_brings_each_setting_into_view() {
    let mut p = Player::new();
    p.press(Key::ArrowDown);
    let mut met = std::collections::HashSet::new();
    for _ in 0..115 {
        p.press(Key::Tab);
        p.frame(vec![]);
        let Some(id) = p.ctx.memory(|m| m.focused()) else {
            continue;
        };
        assert!(met.insert(id), "back to {id:?} after {}", met.len());
        for _ in 0..12 {
            p.frame(vec![]);
        }
        let rect = p.ctx.read_response(id).unwrap().rect;
        assert!((0. ..1080.).contains(&rect.center().y), "{rect:?}");
    }
}

#[test]
fn fps_limit_keeps_custom_values_out_of_the_presets() {
    let mut p = Player::with(Settings {
        fps: 165,
        ..Default::default()
    });
    let host = &mut p.panel.host;
    let (_, _, item) = tree::items().find(|(_, _, i)| i.key == "fps").unwrap();
    let Kind::List(list) = &item.kind else {
        panic!()
    };
    assert_eq!(item.value(host), "165 FPS");
    assert_eq!((list.options)(host).len(), 6);
    assert_eq!((list.at)(host), 6);
    for (row, fps) in [0, 60, 144, 240, 1000, 2000].into_iter().enumerate() {
        (list.to)(host, row);
        assert_eq!(host.now.fps, fps);
        assert_eq!((list.at)(host), row);
    }
}

#[test]
fn everything_draws_at_every_size_and_changes_nothing() {
    let mut open = Settings {
        key_debounce: true,
        screen_scaling: true,
        automatic_profile: true,
        fps: 1000,
        ..Default::default()
    };
    open.tablet.enabled = true;
    open.twitch.enabled = true;
    open.twitch.channel = "channel".into();
    let mut cut = Vec::new();
    for (code, _) in ritsu_lang::all() {
        open.language = code.into();
        ritsu_lang::with(code, || {
            // The widest window changes the place, not the length of a text.
            let sizes = [vec2(1024., 768.), vec2(420., 720.), vec2(1920., 1080.)];
            for size in sizes.into_iter().take(if code == "en" { 3 } else { 2 }) {
                let mut p = Player::with(open.clone());
                p.size = size;
                for category in tree::ALL {
                    p.panel.page.go(To::Category(category.id));
                    p.rest();
                    for part in category.parts.iter().filter(|_| category.id == "screens") {
                        p.panel.page.go(To::Part(category.id, part.id));
                        p.rest();
                    }
                }
                p.panel.host.pane = Pane::Keys;
                p.rest();
                if !p.cut.is_empty() {
                    cut.push(format!("{code} {size} {:?}", p.cut));
                }
                assert!(p.saved.is_empty() && p.asked.is_empty());
                assert_eq!(p.panel.host.now, open);
            }
        });
    }
    assert!(cut.is_empty(), "{cut:#?}");
}
