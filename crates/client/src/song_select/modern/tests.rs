//! A player in front of the 4.0 Song Select.
mod mods;
mod queue;

use super::*;
use crate::song_select::tests::{fixture_map, select_view};
use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput};
use ritsu_contracts::{
    Difficulty, Settings, Stats,
    profiles::{Book, Play},
    song_select::{Insight, SLICES, Skill, Titles},
};
use std::sync::Arc;

struct Player {
    ctx: Context,
    client: Client,
    settings: Settings,
    maps: Vec<MapInfo>,
    selected: usize,
    revision: u64,
    config: ritsu_contracts::profiles::PlayConfig,
    textures: Vec<egui::TextureId>,
    shapes: Vec<egui::epaint::ClippedShape>,
    size: egui::Vec2,
    time: f64,
    texts: Vec<ritsu_framework::ui::Painted>,
    /// What was heard since the last look, without the mouse itself.
    cues: Vec<Cue>,
}

fn difficulty(stars: f64) -> Difficulty {
    Difficulty {
        stars,
        bpm: 180.,
        cs: 4.,
        ar: 9.,
        od: 8.,
        hp: 5.,
        circles: 366,
        sliders: 219,
        spinners: 1,
        max_combo: 812,
        clock_rate: 1.,
        ..Default::default()
    }
}

fn score(own: bool, points: u64, mods: &[&str]) -> Score {
    Score {
        player: if own { "Me" } else { "Guest" }.into(),
        own,
        points,
        accuracy: 97.5,
        combo: 640,
        misses: 2,
        pp: Some(210.),
        grade: "S",
        unix_seconds: points,
        mods: mods.iter().map(|m| (*m).into()).collect(),
        index: own.then_some(0),
        ..Default::default()
    }
}

impl Player {
    /// Two sets of two difficulties, without animation.
    fn new() -> Self {
        let map = |title: &str, version: &str, stars| MapInfo {
            title: title.into(),
            version: version.into(),
            difficulty: Some(difficulty(stars)),
            duration_ms: 134_000.,
            ..fixture_map()
        };
        let mut client = Client::default();
        client.set_profile_book(Book {
            plays: vec![Play {
                map: "id".into(),
                score: 900,
                ..Default::default()
            }],
            ..Default::default()
        });
        let mut player = Self {
            ctx: Context::default(),
            client,
            settings: Settings {
                reduce_motion: true,
                ..Default::default()
            },
            maps: vec![
                map("Alpha", "Easy", 1.8),
                map("Alpha", "Insane", 4.6),
                map("Beta", "Normal", 2.4),
                map("Beta", "Expert", 6.1),
            ],
            selected: 1,
            revision: 1,
            config: ritsu_contracts::profiles::PlayConfig::standard(16),
            size: vec2(1920., 1080.),
            time: 0.,
            texts: vec![],
            textures: vec![],
            shapes: vec![],
            cues: vec![],
        };
        player.know(4.6, 4.6);
        player.frame(vec![]);
        player.frame(vec![]);
        player
    }
    fn know(&mut self, plain: f64, now: f64) {
        let curve: Vec<f32> = (0..160).map(|i| (i % 40) as f32 / 40.).collect();
        self.client.set_song(Song {
            insight: Some(Arc::new(Insight {
                plain: difficulty(plain),
                now: difficulty(now),
                pp: Some([180., 210., 230., 260.]),
                plain_pp: Some([90., 105., 115., 130.]),
                multiplier: 1.12,
                skills: vec![
                    (Skill::Aim, 140.),
                    (Skill::Speed, 70.),
                    (Skill::Accuracy, 50.),
                ],
                plain_curve: curve.iter().map(|v| v * 0.8).collect(),
                curve,
                source: "A game".into(),
                tags: ["stream", "electronic"].map(Into::into).into(),
            })),
            scores: vec![score(true, 900, &["HR"]), score(false, 1200, &[])].into(),
            ends: Some([0; SLICES]),
        });
    }
    fn frame(&mut self, events: Vec<Event>) -> Action {
        self.time += 0.4;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            modifiers: events.iter().fold(Modifiers::NONE, |all, e| match e {
                Event::Key { modifiers, .. } => *modifiers,
                _ => all,
            }),
            events,
            ..Default::default()
        };
        let stats = Stats::default();
        let mut action = Action::None;
        let (client, settings) = (&mut self.client, &self.settings);
        let view = View {
            selected: self.selected,
            library_revision: self.revision,
            config: &self.config,
            mods: self.config.mods,
            ..select_view(&self.maps, settings, &stats)
        };
        let output = self.ctx.run(input, |ctx| {
            ritsu_framework::ui::motion::set_reduced(ctx, true);
            action = client.show(ctx, &view);
            let said = cue::take(ctx).into_iter().map(|said| said.cue);
            let quiet = [Cue::Tap, Cue::Hover, Cue::HoverButton];
            self.cues.extend(said.filter(|cue| !quiet.contains(cue)));
        });
        self.texts = ritsu_framework::ui::painted(&self.ctx);
        let textures = output.shapes.iter().map(|s| s.shape.texture_id());
        self.textures = textures.collect();
        self.shapes = output.shapes;
        // What desktop does with these.
        match &action {
            Action::SongSelect(look) => self.settings.song_select = *look,
            Action::ShowConverted(shown) => self.settings.show_converted = *shown,
            Action::Select(row) => self.selected = *row,
            Action::ApplyMods(config) => self.config = config.clone(),
            Action::ModeMods(bits, rate) => {
                let mode = &self.client.mode;
                let (mode, options) = (mode.ruleset, mode.options);
                self.client.select_ruleset(mode, *bits, options);
                self.client.set_mode_rate(*rate);
            }
            _ => {}
        }
        action
    }
    /// Points painted in exactly this colour, where they may be seen.
    fn painted_in(&self, color: egui::Color32) -> Vec<Pos2> {
        let mut found = vec![];
        for clipped in &self.shapes {
            if let egui::Shape::Mesh(mesh) = &clipped.shape {
                let same = mesh.vertices.iter().filter(|v| v.color == color);
                let seen = same.filter(|v| clipped.clip_rect.contains(v.pos));
                found.extend(seen.map(|v| v.pos));
            }
        }
        found
    }
    fn rect(&mut self, id: impl std::hash::Hash + std::fmt::Debug) -> Rect {
        // egui answers with the frame before the last one.
        self.frame(vec![]);
        let name = format!("{id:?}");
        let found = self.ctx.read_response(Id::new(id));
        found.unwrap_or_else(|| panic!("no {name}")).rect
    }
    fn click_at(&mut self, at: Pos2, button: PointerButton) -> Action {
        self.frame(vec![Event::PointerMoved(at)]);
        let event = |pressed| Event::PointerButton {
            pos: at,
            button,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let first = self.frame(vec![event(true)]);
        let second = self.frame(vec![event(false)]);
        if matches!(second, Action::None) {
            first
        } else {
            second
        }
    }
    fn click(&mut self, id: impl std::hash::Hash + std::fmt::Debug) -> Action {
        let at = self.rect(id).center();
        self.click_at(at, PointerButton::Primary)
    }
    fn press_with(&mut self, key: Key, modifiers: Modifiers) -> Action {
        let event = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        let first = self.frame(vec![event(true)]);
        let second = self.frame(vec![event(false)]);
        if matches!(first, Action::None) {
            second
        } else {
            first
        }
    }
    fn press(&mut self, key: Key) -> Action {
        self.press_with(key, Modifiers::NONE)
    }
    fn texts(&self) -> &[ritsu_framework::ui::Painted] {
        &self.texts
    }
    fn says(&self, text: &str) -> bool {
        self.texts().iter().any(|t| t.text.contains(text))
    }
    fn place(&self, text: &str) -> Pos2 {
        let found = self.texts().iter().rev().find(|t| t.text == text);
        found.unwrap_or_else(|| panic!("no {text}")).rect.center()
    }
    /// How far a row is from the middle of the list.
    fn off_centre(&self, name: &str) -> f32 {
        let screen = Rect::from_min_size(Pos2::ZERO, self.size);
        let top = 40. * self.size.y / 1080.;
        let areas = frames(screen, top, &self.settings.interface, OPEN);
        let list = areas.iter().find(|a| a.0 == Slot::List).unwrap().1;
        // The name is on the first of the two lines of its row.
        let mut texts = self.texts().iter();
        let row = texts.rfind(|t| t.text == name && t.rect.left() > list.left());
        row.expect("the row").rect.center().y - list.center().y
    }
    fn footer(&mut self, module: footer::Module) -> Action {
        self.click(("song-footer", module as u8))
    }
}

#[test]
fn the_open_set_precedes_other_visible_sets_for_ratings() {
    let mut p = Player::new();
    for selected in [1, 3] {
        p.selected = selected;
        p.frame(vec![]);
        p.frame(vec![]);
        let list = p.client.rating_priority();
        let other = if selected == 1 { 2 } else { 0 };
        let position = |id| list.iter().position(|&i| i == id).unwrap();
        assert!(
            position(selected) < position(other) && position(selected - 1) < position(other),
            "{list:?}"
        );
    }
}

#[test]
fn song_tips_follow_the_hovered_item() {
    let mut p = Player::new();
    let hover = |p: &mut Player, id: Id, expected: &str| {
        p.frame(vec![]);
        let at = p.ctx.read_response(id).unwrap().rect.center();
        p.frame(vec![Event::PointerMoved(at)]);
        for _ in 0..3 {
            p.frame(vec![]);
        }
        assert!(p.says(expected), "{expected}");
    };
    hover(&mut p, Id::new("song-active-mod").with(0usize), "Hard Rock");
    hover(&mut p, Id::new(("song-stat-list", 0usize)), "Circle radius");
    p.click("song-stats");
    hover(&mut p, Id::new(("song-stat-bar", 1usize)), "600 ms");
    hover(&mut p, Id::new("song-stars-tip"), "Star rating");
}

#[test]
fn score_speed_is_only_in_the_correct_mod_tip() {
    let mut p = Player::new();
    let mut saved = score(true, 900, &["DT"]);
    saved.rate = Some(1.2);
    p.client.about.song.scores = vec![saved].into();
    p.frame(vec![]);
    p.frame(vec![]);
    assert!(!p.says("1.20×"));
    let id = Id::new(("song-score", 0usize)).with("mods").with(0usize);
    let at = p.ctx.read_response(id).unwrap().rect.center();
    p.frame(vec![Event::PointerMoved(at)]);
    for _ in 0..3 {
        p.frame(vec![]);
    }
    assert!(p.says("1.20×"));
    p.click_at(at, PointerButton::Primary);
    assert_eq!(p.client.scores.open, Some(0));
    assert!(crate::mods::score_tip("DT", Some(1.2)).contains("1.20×"));
    assert!(!crate::mods::score_tip("HD", Some(1.2)).contains("1.20×"));
}

#[test]
fn active_da_only_lists_changed_values() {
    let mut p = Player::new();
    p.config.toggle("DA");
    p.config.set_value("DA", "CS", 2.5);
    let tip = crate::mods::tooltip(&ritsu_contracts::picked::Picked::Standard(p.config), "DA");
    assert!(
        tip.contains("Circle size · 2.5") && !tip.contains("Approach rate ·"),
        "{tip}"
    );
}

#[test]
fn accuracy_windows_use_the_rate_once() {
    for rate in [0.75, 1.5] {
        let stat = stats::Stat {
            kind: stats::Kind::Accuracy,
            plain: 8.,
            now: (80. - 32. / rate) / 6.,
        };
        let tip = stat.tooltip(Ruleset::Osu, rate);
        for ms in [31.5, 75.5, 119.5] {
            assert!(tip.contains(&format!("±{:.2} ms", ms / rate)), "{tip}");
        }
    }
}

#[test]
fn the_panel_of_the_beatmap_reacts() {
    let mut p = Player::new();
    assert!(matches!(p.click("song-heart"), Action::Favorite(1)));
    assert!(p.says("95%"));
    assert!(p.says("260pp"));
    // Closed, the bars come back and the pp leave.
    assert!(matches!(p.click("song-stats"), Action::SongSelect(l) if !l.open));
    p.frame(vec![]);
    assert!(p.says("Circle size") && !p.says("260pp"));
    p.click("song-best");
    assert_eq!(p.client.scores.open, Some(0));
}

#[test]
fn the_ranking_follows_its_choices() {
    let mut p = Player::new();
    assert!(p.says("Guest"));
    assert!(p.place("1,200").y < p.place("900").y);
    let turn = Id::new("song-scores-sort").with("turn");
    let at = p.ctx.read_response(turn).unwrap().rect.center();
    assert!(matches!(
        p.click_at(at, PointerButton::Primary),
        Action::SongSelect(l) if l.reversed
    ));
    p.frame(vec![]);
    assert!(p.place("1,200").y > p.place("900").y);
    // The wheel button does the same.
    p.click_at(at, PointerButton::Middle);
    assert!(!p.settings.song_select.reversed);
    // The fixture plays with HR.
    p.click("song-same-mods");
    p.frame(vec![]);
    assert!(!p.says("Guest"));
    p.click("song-same-mods");
    p.settings.song_select.all_profiles = false;
    p.frame(vec![]);
    assert!(!p.says("Guest") && p.says("900"));
    // Mine opens, the one of another player does not.
    p.settings.song_select.all_profiles = true;
    p.frame(vec![]);
    p.click(("song-score", 0));
    assert_eq!(p.client.scores.open, None);
    p.click(("song-score", 1));
    assert_eq!(p.client.scores.open, Some(0), "no replay, only its numbers");
    p.client.close_score_details();
    p.client.settings.host.local.book.plays[0].replay = Some("x".into());
    p.frame(vec![]);
    assert!(matches!(p.click(("song-score", 1)), Action::ShowScore(0)));
    assert_eq!(p.client.scores.open, None);
    // A right click shows them in short, and no other menu.
    let at = p.rect(("song-score", 1)).center();
    p.click_at(at, PointerButton::Secondary);
    assert_eq!(p.client.scores.open, Some(0));
    assert!(!Menu::is_open(&p.ctx));
}

#[test]
fn details_show_the_beatmap_and_search_a_tag() {
    let mut p = Player::new();
    p.click(("song-tab", "details"));
    p.frame(vec![]);
    for text in [
        "Where the pp come from",
        "140pp",
        "A game",
        "stream",
        "812x",
    ] {
        assert!(p.says(text), "{text}");
    }
    p.click(("song-tag", 0));
    assert_eq!(p.client.search, "stream");
}

#[test]
fn the_calculator_opens_from_the_beatmap() {
    let mut p = Player::new();
    p.frame(vec![]);
    assert!(matches!(p.click("song-simulate"), Action::Simulate));
}

#[test]
fn every_button_of_the_footer_works() {
    use footer::Module;
    let mut p = Player::new();
    assert!(matches!(p.footer(Module::Random), Action::Select(i) if i != 1));
    let back = p.rect(("song-footer", Module::Random as u8)).center();
    p.click_at(back, PointerButton::Secondary);
    assert_eq!(p.selected, 1, "right click goes back");
    let mods = p.rect(("song-footer", Module::Mods as u8)).center();
    assert!(matches!(
        p.click_at(mods, PointerButton::Secondary),
        Action::Mods(0)
    ));
    p.footer(Module::Mods);
    assert!(p.client.song.mods_open);
    p.client.song.mods_open = false;
    p.footer(Module::Queue);
    assert!(p.client.queue.open);
    p.press(Key::Escape);
    p.footer(Module::Collections);
    assert!(p.client.collections_open());

    let mut p = Player::new();
    p.footer(Module::Options);
    assert!(Menu::is_open(&p.ctx));
    p.press(Key::Escape);
    assert!(!Menu::is_open(&p.ctx) && !p.client.home);
    p.footer(Module::Edit);
    assert!(p.client.settings_open());

    let mut p = Player::new();
    p.click("song-back");
    assert!(p.client.home);
}

#[test]
fn every_option_leads_somewhere() {
    let mut p = Player::new();
    let mut choose = |name: &str| {
        p.client.settings = Default::default();
        p.client.ranked = Default::default();
        p.press(Key::F3);
        p.frame(vec![]);
        let at = p.place(name);
        let action = p.click_at(at, PointerButton::Primary);
        let next = p.frame(vec![]);
        assert!(!Menu::is_open(&p.ctx));
        if matches!(action, Action::None) {
            next
        } else {
            action
        }
    };
    assert!(matches!(choose("Simulate score"), Action::Simulate));
    assert!(matches!(choose("Edit beatmap"), Action::BeatmapEditor));
    assert!(matches!(
        choose("View on osu!"),
        Action::Catalogue(ritsu_contracts::catalogue::Request::Page)
    ));
    assert!(matches!(
        choose("Look for similar · BoBERT"),
        Action::Catalogue(ritsu_contracts::catalogue::Request::Similar)
    ));
    assert!(matches!(
        choose("Hide this difficulty"),
        Action::HideDifficulty
    ));
    assert!(matches!(
        choose("Add to the queue"),
        Action::Queue(QueueAction::AddMany(rows)) if rows == [1]
    ));
    choose("Local ranked");
    assert!(p.client.profile_open());
}

#[test]
fn a_right_click_on_a_row_acts_on_that_row() {
    let mut p = Player::new();
    let at = p.place("Beta");
    p.click_at(at, PointerButton::Secondary);
    p.frame(vec![]);
    let heart = p.place("Add to favourites");
    assert!(matches!(
        p.click_at(heart, PointerButton::Primary),
        Action::Favorite(2)
    ));
    // These act on the selected difficulty: it is selected first.
    p.click_at(at, PointerButton::Secondary);
    p.frame(vec![]);
    let edit = p.place("Edit beatmap");
    assert!(matches!(
        p.click_at(edit, PointerButton::Primary),
        Action::Select(2)
    ));
    assert!(matches!(p.frame(vec![]), Action::BeatmapEditor));
}

#[test]
fn the_keyboard_reaches_everything() {
    let mut p = Player::new();
    assert!(matches!(p.press(Key::Enter), Action::Play));
    assert!(matches!(p.press(Key::ArrowUp), Action::Select(0)));
    assert!(matches!(p.press(Key::F9), Action::SongSelect(l) if !l.open));
    let shift = Modifiers::SHIFT;
    assert!(matches!(
        p.press_with(Key::F9, shift),
        Action::SongSelect(l) if l.changes == Changes::Difference
    ));
    p.press(Key::F2);
    assert_ne!(p.selected, 0);
    p.press_with(Key::F2, shift);
    assert_eq!(p.selected, 0);
    p.press(Key::F3);
    assert!(Menu::is_open(&p.ctx));
    // The keys now belong to the menu.
    assert!(matches!(p.press(Key::F9), Action::None));
    p.press(Key::Escape);
    p.press_with(Key::F, Modifiers::CTRL);
    assert!(p.ctx.memory(|m| m.has_focus(Id::new("song-search"))));
    p.frame(vec![Event::Text("beta".into())]);
    p.frame(vec![]);
    assert_eq!(p.client.search, "beta");
    assert!(p.selected >= 2, "goes to a listed beatmap");
    p.press(Key::Escape);
    assert!(!p.client.home);
    p.press_with(Key::S, Modifiers::CTRL | Modifiers::SHIFT);
    assert!(p.client.settings_open());
    let mut p = Player::new();
    p.press(Key::Tab);
    assert!(p.client.queue.open);
}

#[test]
fn filters_narrow_the_list() {
    let mut p = Player::new();
    p.maps[3].favorite = true;
    p.click("song-favourites");
    p.frame(vec![]);
    assert_eq!(p.client.search_index.matches, [3]);
    p.click("song-favourites");
    let turn = Id::new(("song-sorting", "Sort")).with("turn");
    let at = p.ctx.read_response(turn).unwrap().rect.center();
    let first = p.client.search_index.matches.clone();
    p.click_at(at, PointerButton::Primary);
    assert_ne!(p.client.search_index.matches, first);
    p.client.search = "nothing at all".into();
    p.frame(vec![]);
    p.frame(vec![]);
    assert!(p.says("No beatmap matches"));
    p.click(("song-nothing", 0));
    p.frame(vec![]);
    assert_eq!(p.client.search_index.matches.len(), 4);
}

#[test]
fn an_empty_library_says_how_to_fill_it() {
    let mut p = Player::new();
    p.maps.clear();
    p.frame(vec![]);
    p.frame(vec![]);
    assert!(p.says("No beatmaps yet"));
    p.click(("song-nothing", 1));
    assert!(p.client.data_source.open);
}

#[test]
fn the_other_modes_choose_their_beatmaps_here() {
    let mut p = Player::new();
    p.client.select_ruleset(Ruleset::Mania, 0, &[(1, "NF")]);
    for (i, map) in p.maps.iter_mut().enumerate() {
        map.catalogue.keys = Some(4 + i as u8 % 2);
        map.catalogue.converted = i < 2;
    }
    p.frame(vec![]);
    p.frame(vec![]);
    assert!(p.says("Converted · 5K"));
    p.press(Key::F3);
    p.frame(vec![]);
    let at = p.place("Keys & replays");
    assert!(matches!(
        p.click_at(at, PointerButton::Primary),
        Action::ModeAdvanced
    ));
    p.click("song-advanced");
    p.frame(vec![]);
    assert!(matches!(
        p.click("song-converted"),
        Action::ShowConverted(false)
    ));
    p.frame(vec![]);
    assert_eq!(p.client.search_index.matches, [2, 3]);
    assert!(matches!(
        p.click("song-converted"),
        Action::ShowConverted(true)
    ));
    p.frame(vec![]);
    assert_eq!(p.client.search_index.matches.len(), 4);
    p.rect("song-keys");
    // The mods of the keys only play converted beatmaps.
    p.client
        .select_ruleset(Ruleset::Mania, 1 << 15, &[(1 << 15, "4K")]);
    p.frame(vec![]);
    p.frame(vec![]);
    assert_eq!(p.client.search_index.matches, [0, 1]);
    assert!(p.says("Key mods only play converted beatmaps"));
}

#[test]
fn the_advanced_filters_come_out_and_go_away() {
    let mut p = Player::new();
    for (map, pp) in p.maps.iter_mut().zip([90., 210., 0., 400.]) {
        map.difficulty.as_mut().unwrap().max_pp = Some(pp);
    }
    p.revision += 1 << 32;
    p.frame(vec![]);
    assert!(!p.says("Show converts"));
    assert!(p.ctx.read_response(Id::new(("song-pp", 0))).is_none());
    assert!(matches!(p.click("song-advanced"), Action::SongSelect(l) if l.advanced));
    p.frame(vec![]);
    p.frame(vec![]);
    for text in ["Max pp", "pp groups", "Calculate pp", "Show converts"] {
        assert!(p.says(text), "{text}");
    }
    // In osu! this is only remembered for the other modes.
    assert!(matches!(
        p.click("song-converted"),
        Action::ShowConverted(false)
    ));
    p.frame(vec![]);
    assert_eq!(p.client.search_index.matches.len(), 4);
    assert!(matches!(p.click("song-pp-calc"), Action::SongSelect(l) if !l.pp_calc));

    // From 100 to 300 pp.
    p.client.search_index.set_pp([100, 300]);
    p.frame(vec![]);
    assert_eq!(p.client.search_index.matches, [1]);
    p.click("song-advanced");
    p.frame(vec![]);
    p.frame(vec![]);
    assert!(!p.says("Show converts"));
    assert_eq!(p.client.search_index.matches, [1], "still in use");
    p.client.search = "nothing at all".into();
    p.frame(vec![]);
    p.frame(vec![]);
    p.click(("song-nothing", 0));
    p.frame(vec![]);
    assert_eq!(p.client.search_index.matches.len(), 4);
}

#[test]
fn beatmaps_can_be_grouped_by_pp() {
    let mut p = Player::new();
    for (map, pp) in p.maps.iter_mut().zip([90., 200., 0., 1240.]) {
        map.difficulty.as_mut().unwrap().max_pp = Some(pp);
    }
    p.revision += 1 << 32;
    p.client.search_index.group_by_pp();
    p.settings.expand_all_groups = true;
    p.frame(vec![]);
    p.frame(vec![]);
    let names = |p: &Player| -> Vec<String> {
        let groups = p.client.search_index.groups().iter();
        groups
            .map(|(name, _)| crate::library::pp_group_name(name).unwrap_or(name).into())
            .collect()
    };
    // As in the C# client, 200 pp end a group instead of starting the next.
    assert_eq!(
        names(&p),
        ["0–100 pp", "100–200 pp", "1200–1300 pp", "No pp"]
    );
    assert!(p.says("100–200 pp"));
    p.settings.song_select.pp_step = 500;
    p.frame(vec![]);
    assert_eq!(names(&p), ["0–500 pp", "1000–1500 pp", "No pp"]);
}

#[test]
fn the_selected_row_stays_in_the_middle_of_a_resized_window() {
    let mut p = Player::new();
    for size in [
        vec2(1024., 768.),
        vec2(2560., 1080.),
        vec2(1920., 1080.),
        vec2(1280., 420.),
        vec2(1920., 1080.),
    ] {
        p.size = size;
        p.frame(vec![]);
        p.frame(vec![]);
        let off = p.off_centre("Insane");
        assert!(off.abs() < size.y * 0.02, "{off} {size:?}");
    }
}

#[test]
fn a_copy_can_dress_the_panels_with_the_skin() {
    use crate::select_skin::Part;
    let dir = tempfile::tempdir().unwrap();
    image::RgbaImage::from_pixel(690, 85, image::Rgba([200, 40, 90, 255]))
        .save(dir.path().join("menu-button-background.png"))
        .unwrap();
    let mut p = Player::new();
    p.client.game.skin = crate::skin::Skin::load(dir.path()).unwrap();
    assert!(p.settings.interface.create("Mine"));
    for dressed in [false, true] {
        p.settings.interface.set_skin_priority(dressed);
        p.frame(vec![]);
        p.frame(vec![]);
        let mut art = p.client.game.skin.selection(true);
        let image = art.image(&p.ctx, Part::Panel).expect("the panel");
        assert_eq!(p.textures.contains(&image.texture.id()), dressed);
    }
}

#[test]
fn stars_that_arrive_late_leave_the_selected_row_in_place() {
    let mut p = Player::new();
    // The hardest of its set until then: it was last, it comes first.
    p.maps[1].difficulty = Some(difficulty(1.));
    // Only what is known about the beatmaps changed, not the library.
    p.revision += 1 << 32;
    p.frame(vec![]);
    p.frame(vec![]);
    assert!(p.place("Easy").y > p.place("Insane").y);
    let off = p.off_centre("Insane");
    assert!(off.abs() < 22., "{off}");
}

#[test]
fn a_long_name_pushes_its_value() {
    ritsu_lang::with("fr", || {
        let mut p = Player::new();
        p.settings.language = "fr".into();
        p.size = vec2(1024., 768.);
        p.client.select_ruleset(Ruleset::Mania, 0, &[(1, "NF")]);
        p.frame(vec![]);
        p.frame(vec![]);
        let texts = p.texts();
        let name = texts.iter().position(|t| t.text == "Touches").unwrap();
        assert!(texts[name].rect.right() + 2. < texts[name + 1].rect.left());
    });
}

#[test]
fn everything_stays_in_the_window() {
    for size in [
        vec2(1920., 1080.),
        vec2(1024., 768.),
        vec2(1366., 768.),
        vec2(2560., 1080.),
        vec2(700., 900.),
        vec2(640., 480.),
    ] {
        for (lang, _) in ritsu_lang::all() {
            for (stats, titles) in [
                (StatsView::Swap, Titles::Colour),
                (StatsView::Keep, Titles::Panel),
                (StatsView::Open, Titles::Border),
            ] {
                let mania = stats == StatsView::Keep;
                ritsu_lang::with(lang, || {
                    let mut p = Player::new();
                    p.size = size;
                    p.settings.language = lang.into();
                    p.settings.song_select.stats = stats;
                    p.settings.song_select.titles = titles;
                    p.settings.song_select.advanced = stats != StatsView::Swap;
                    if mania {
                        p.client.select_ruleset(Ruleset::Mania, 0, &[(1, "NF")]);
                    }
                    for map in &mut p.maps {
                        map.title = "A very long title that never seems to end ".repeat(4);
                        map.version = "An endless difficulty name ".repeat(4);
                        map.creator = "Someone".repeat(5);
                    }
                    p.know(4.6, 6.2);
                    p.frame(vec![]);
                    p.frame(vec![]);
                    let screen = Rect::from_min_size(Pos2::ZERO, size);
                    for id in ["song-heart", "song-best", "song-back", "song-same-mods"] {
                        let rect = p.rect(id);
                        let inside = screen.expand(size.y * 0.02).contains_rect(rect);
                        assert!(inside, "{id} {rect:?} {size:?}");
                    }
                    if stats != StatsView::Swap {
                        let mut wanted = vec!["song-pp-step", "song-converted"];
                        wanted.push(if mania { "song-keys" } else { "song-pp-calc" });
                        wanted.push("song-advanced");
                        let mut seen: Vec<Rect> = vec![];
                        for id in wanted {
                            let cell = p.rect(id);
                            assert!(screen.contains_rect(cell), "{id} {cell:?} {size:?}");
                            let free = seen.iter().all(|r| !r.shrink(0.5).intersects(cell));
                            assert!(free && cell.is_positive(), "{id} {cell:?} {size:?}");
                            seen.push(cell);
                        }
                    }
                    let list = frames(screen, 0., &p.settings.interface, OPEN)[1].1;
                    assert!(p.texts().len() > 40);
                    for painted in p.texts() {
                        let (text, rect, clip) = (&painted.text, painted.rect, painted.clip);
                        // Rows leave the window at the bottom.
                        if rect.right() > list.left() && rect.top() > list.top() {
                            continue;
                        }
                        // A list that scrolls cuts its first and last rows.
                        let clip = if clip.contains_rect(screen) {
                            clip
                        } else {
                            Rect::from_x_y_ranges(clip.x_range(), screen.y_range())
                        };
                        let shown = clip.intersect(screen).expand(1.5);
                        assert!(
                            shown.contains_rect(rect) || !shown.intersects(rect),
                            "{text:?} {rect:?} {clip:?} {size:?} {lang}"
                        );
                    }
                });
            }
        }
    }
}

#[test]
fn each_choice_has_its_sound() {
    let mut p = Player::new();
    let heard = |p: &mut Player| std::mem::take(&mut p.cues);
    p.frame(vec![]);
    heard(&mut p);
    p.press(Key::ArrowUp);
    assert_eq!(heard(&mut p), [Cue::Difficulty]);
    p.press(Key::F2);
    p.frame(vec![]);
    assert_eq!(heard(&mut p), [Cue::Random], "not the beatmap as well");
    p.click("song-heart");
    assert_eq!(heard(&mut p), [Cue::On]);
    let open = p.settings.song_select.open;
    p.press(Key::F9);
    let back = p.press(Key::F9);
    assert!(matches!(back, Action::SongSelect(look) if look.open == open));
    let both = if open {
        [Cue::Close, Cue::Open]
    } else {
        [Cue::Open, Cue::Close]
    };
    assert_eq!(heard(&mut p), both);
    p.click("song-same-mods");
    assert_eq!(heard(&mut p), [Cue::On]);
    p.press(Key::Enter);
    assert_eq!(heard(&mut p), [Cue::Start]);
    p.press(Key::F3);
    assert_eq!(heard(&mut p), [Cue::Open]);
    p.press(Key::Escape);
    assert_eq!(heard(&mut p), [Cue::Close]);
    p.click("song-back");
    assert_eq!(heard(&mut p), [Cue::Back, Cue::Press]);
}

#[test]
fn another_set_sounds_different_from_another_difficulty() {
    let mut p = Player::new();
    p.frame(vec![]);
    p.cues.clear();
    p.press(Key::ArrowRight);
    assert_eq!(p.cues, [Cue::Set]);
}

#[test]
fn the_wheel_scrolls_the_lists_and_sets_the_volume_elsewhere() {
    let mut p = Player::new();
    let list = p.rect(("song-score", 0)).center();
    let mut over = |at| {
        p.frame(vec![Event::PointerMoved(at)]);
        p.frame(vec![]);
        p.frame(vec![]);
        crate::wheel_sets_volume(&p.ctx).is_some()
    };
    // The information of the beatmap, the scores, then the beatmaps.
    assert!(over(egui::pos2(300., 150.)));
    assert!(!over(list));
    assert!(!over(egui::pos2(1700., 600.)));
}

#[test]
fn a_coloured_line_stays_at_the_foot_of_its_button() {
    let mut p = Player::new();
    let u = p.size.y / 108.;
    let queue = p.rect(("song-footer", 2u8));
    let tab = p.rect(("song-tab", "ranking"));
    let gold = egui::Color32::from_rgb(0xff, 0xd9, 0x66);
    for (button, color, line) in [
        (queue, gold, 0.6 * u),
        (tab, ritsu_framework::ui::colors::PINK, 0.3 * u),
    ] {
        let points = p.painted_in(color);
        // Without the icon, in the middle.
        let inside = points
            .iter()
            .filter(|at| button.expand(1.).contains(**at))
            .filter(|at| (at.x - button.center().x).abs() > 2. * u);
        let (above, below): (Vec<Pos2>, Vec<_>) =
            inside.partition(|at| at.y < button.bottom() - line - 1.);
        assert!(!below.is_empty(), "{color:?}");
        assert!(above.is_empty(), "{color:?} {above:?}");
    }
}

#[test]
fn only_the_player_makes_a_beatmap_sound() {
    let mut p = Player::new();
    p.frame(vec![]);
    p.cues.clear();
    // A search leaves the selected one out: the first found takes its place.
    p.client.search = "Beta".into();
    p.frame(vec![]);
    p.frame(vec![]);
    assert_eq!((p.selected, &p.cues[..]), (2, &[][..]));
    p.press(Key::ArrowDown);
    assert_eq!(std::mem::take(&mut p.cues), [Cue::Difficulty]);
    // A mode shows its beatmaps while the key that chose it is still down.
    p.client.select_ruleset(Ruleset::Taiko, 0, &[]);
    p.press(Key::ArrowUp);
    assert_eq!(p.cues, [Cue::Taiko]);
}
