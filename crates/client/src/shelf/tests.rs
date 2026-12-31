//! A player in front of the Library, with the little of desktop it needs.
use super::*;
use crate::song_select::tests::{fixture_map, select_view};
use egui::{Event, PointerButton, RawInput};
use ritsu_contracts::{Difficulty, Settings, Stats, catalogue::Found, profiles::PlayConfig};
use ritsu_framework::ui::cue;

/// As Windows sends it.
const CTRL: Modifiers = Modifiers {
    command: true,
    ..Modifiers::CTRL
};

pub(crate) struct Player {
    ctx: Context,
    pub client: Client,
    pub settings: Settings,
    maps: Vec<MapInfo>,
    revision: u64,
    size: egui::Vec2,
    time: f64,
    texts: Vec<ritsu_framework::ui::Painted>,
    held: Modifiers,
    /// All that was asked, except nothing.
    asked: Vec<Action>,
}

/// Two beatmaps, five difficulties: 0 to 2, then 3 and 4.
fn maps() -> Vec<MapInfo> {
    let map = |title: &str, version: &str, stars| MapInfo {
        title: title.into(),
        version: version.into(),
        creator: "Nora".into(),
        difficulty: Some(Difficulty {
            stars,
            bpm: 180.,
            ..Default::default()
        }),
        duration_ms: 60_000. * stars,
        ..fixture_map()
    };
    vec![
        map("Alpha", "Easy", 1.8),
        map("Alpha", "Hard", 3.1),
        map("Alpha", "Insane", 4.6),
        map("Beta", "Normal", 2.4),
        map("Beta", "Expert", 6.1),
    ]
}
fn node(id: u64, parent: Option<u64>, name: &str, own: &[usize]) -> Row {
    Row {
        id,
        parent,
        depth: usize::from(parent.is_some()),
        name: name.into(),
        own: own.iter().copied().collect(),
        maps: own.iter().copied().collect(),
        total: own.len(),
        ..Default::default()
    }
}
/// Aim holds 0 and 1, and its folder Jumps holds 4. Chill holds 3.
fn nodes() -> Vec<Row> {
    let mut aim = node(1, None, "Aim", &[0, 1]);
    aim.maps.insert(4);
    aim.total = 4;
    aim.mods.insert(1, Mods::Standard(PlayConfig::standard(16)));
    let mut smart = node(4, None, "Easy ones", &[]);
    smart.query = Some("stars<3".into());
    vec![
        aim,
        node(2, Some(1), "Jumps", &[4]),
        node(3, None, "Chill", &[3]),
        smart,
    ]
}

impl Player {
    pub(crate) fn new() -> Self {
        let mut player = Self {
            ctx: Context::default(),
            client: Client::default(),
            settings: Settings {
                reduce_motion: true,
                ..Default::default()
            },
            maps: maps(),
            revision: 1,
            size: vec2(1920., 1080.),
            time: 0.,
            texts: vec![],
            held: Modifiers::NONE,
            asked: vec![],
        };
        player.collections(nodes());
        player.client.set_grades(HashMap::from([(1, ("S", 97.8))]));
        player.client.open_library();
        player.frame(vec![]);
        player.frame(vec![]);
        player.asked.clear();
        player
    }
    fn collections(&mut self, rows: Vec<Row>) {
        self.client.set_collections(Snapshot {
            rows,
            can_undo: true,
            ..Default::default()
        });
    }
    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.4;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            modifiers: self.held,
            events,
            ..Default::default()
        };
        let stats = Stats::default();
        let mut action = Action::None;
        let (client, settings) = (&mut self.client, &self.settings);
        let view = View {
            library_revision: self.revision,
            ..select_view(&self.maps, settings, &stats)
        };
        let _ = self.ctx.run(input, |ctx| {
            action = client.show(ctx, &view);
            cue::take(ctx);
        });
        self.texts = ritsu_framework::ui::painted(&self.ctx);
        match action {
            Action::None => {}
            Action::Settings(settings) => self.settings = settings,
            action => self.asked.push(action),
        }
    }
    fn button(&mut self, pos: Pos2, button: PointerButton, pressed: bool) {
        self.frame(vec![Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: self.held,
        }]);
    }
    fn click_at(&mut self, at: Pos2, button: PointerButton) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.button(at, button, true);
        self.button(at, button, false);
        self.frame(vec![]);
    }
    fn click(&mut self, text: &str) {
        let at = self.place(text);
        self.click_at(at, PointerButton::Primary);
    }
    fn right_click(&mut self, text: &str) {
        let at = self.place(text);
        self.click_at(at, PointerButton::Secondary);
        self.frame(vec![]);
    }
    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.hold(from, to);
        self.button(to, PointerButton::Primary, false);
        self.frame(vec![]);
    }
    fn hold(&mut self, from: Pos2, to: Pos2) {
        self.frame(vec![Event::PointerMoved(from)]);
        self.button(from, PointerButton::Primary, true);
        for part in [0.2, 0.6, 1.] {
            self.frame(vec![Event::PointerMoved(from + (to - from) * part)]);
        }
        self.frame(vec![]);
    }
    fn key(&mut self, key: Key) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: self.held,
            }]);
        }
        self.frame(vec![]);
    }
    fn with(&mut self, held: Modifiers, act: impl FnOnce(&mut Self)) {
        self.held = held;
        act(self);
        self.held = Modifiers::NONE;
    }
    fn write(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.into())]);
        self.frame(vec![]);
    }
    /// Where a control was with the last frame.
    fn answer(&self, id: Id) -> Pos2 {
        let found = self.ctx.read_response(id);
        found.expect("on the screen").interact_rect.center()
    }
    fn says(&self, text: &str) -> bool {
        self.texts.iter().any(|t| t.text.contains(text))
    }
    /// The first one from the top, in the list rather than in the bar.
    fn place(&self, text: &str) -> Pos2 {
        let found = self.texts.iter().find(|t| t.text == text);
        let found = found.unwrap_or_else(|| panic!("no {text}"));
        found.rect.center()
    }
    /// A line of the list, not the title of the details.
    fn row(&self, text: &str) -> Pos2 {
        let (left, right) = (330., 1500.);
        let mut texts = self.texts.iter();
        let row = texts.find(|t| {
            t.text == text && t.rect.left() > left && t.rect.right() < right && t.rect.top() > 190.
        });
        row.unwrap_or_else(|| panic!("no line {text}"))
            .rect
            .center()
    }
    fn edit(&mut self) -> Edit {
        let last = self.asked.pop();
        match last {
            Some(Action::Collection(edit)) => edit,
            other => panic!("not an edit: {other:?}"),
        }
    }
    fn open(&mut self, name: &str) {
        self.click(name);
        self.asked.clear();
    }
    fn picked(&self) -> Vec<Item> {
        self.client.shelf.picked.items.iter().copied().collect()
    }
}

#[test]
fn the_installed_beatmaps_come_with_their_details() {
    let mut p = Player::new();
    assert_eq!(p.picked(), [Item::Set(0)]);
    for text in [
        "2 beatmaps",
        "Insane",
        "97.80%",
        "Not played",
        "Aim › Jumps",
    ] {
        assert_eq!(p.says(text), text != "Aim › Jumps", "{text}");
    }
    let beta = p.row("Beta");
    p.click_at(beta, PointerButton::Primary);
    assert_eq!(p.picked(), [Item::Set(1)]);
    assert!(p.says("Aim › Jumps") && p.says("Chill"));
    // A link leads to the folder, with the same beatmap.
    p.click("Aim › Jumps");
    assert_eq!(p.client.shelf.place, Place::Node(2));
    assert_eq!(p.picked(), [Item::Map(4)]);
}

#[test]
fn a_second_click_closes_the_details() {
    let mut p = Player::new();
    let beta = p.row("Beta");
    p.click_at(beta, PointerButton::Primary);
    assert!(p.says("Show in Song Select"));
    p.click_at(beta, PointerButton::Primary);
    assert!(p.picked().is_empty() && !p.says("Show in Song Select"));
    p.click_at(beta, PointerButton::Primary);
    assert!(p.says("Show in Song Select"));
}

#[test]
fn a_difficulty_is_shown_played_or_queued() {
    let mut p = Player::new();
    p.click("Easy");
    p.click("Add to the queue");
    let queued = p.asked.pop();
    assert!(
        matches!(&queued, Some(Action::Queue(QueueAction::AddWith(rows))) if rows[..] == [(0, None)]),
        "{queued:?}"
    );
    p.click("Show in Song Select");
    assert!(matches!(p.asked.pop(), Some(Action::Select(0))));
    assert!(!p.client.library_open() && !p.client.is_home());
}

#[test]
fn mods_saved_in_a_collection_follow_its_difficulties() {
    let mut p = Player::new();
    p.open("Aim");
    let hard = p.row("Hard");
    p.click_at(hard, PointerButton::Primary);
    assert!(p.says("Saved with"));
    p.click("Use these mods");
    assert!(matches!(p.asked.pop(), Some(Action::ApplyMods(config)) if config.mods == 16));
    p.with(CTRL, |p| p.key(Key::A));
    p.with(CTRL, |p| p.key(Key::Q));
    let Some(Action::Queue(QueueAction::AddWith(rows))) = p.asked.pop() else {
        panic!("not queued");
    };
    let with: Vec<_> = rows
        .iter()
        .map(|(row, mods)| (*row, mods.is_some()))
        .collect();
    assert_eq!(with, [(0, false), (1, true), (4, false)]);
}

#[test]
fn lines_are_selected_with_the_mouse_and_the_keyboard() {
    let mut p = Player::new();
    p.open("Aim");
    assert_eq!(p.picked(), [Item::Map(0)]);
    let last = p.row("Expert");
    p.with(Modifiers::SHIFT, |p| {
        p.click_at(last, PointerButton::Primary)
    });
    assert_eq!(p.picked().len(), 3);
    assert!(p.says("3 difficulties selected"));
    p.with(CTRL, |p| p.click_at(last, PointerButton::Primary));
    assert_eq!(p.picked(), [Item::Map(0), Item::Map(1)]);
    p.key(Key::Delete);
    assert!(matches!(p.edit(), Edit::Remove(1, rows) if rows == [0, 1]));
    p.key(Key::ArrowUp);
    assert_eq!(p.picked().len(), 1);
    p.key(Key::Enter);
    assert!(matches!(p.asked.pop(), Some(Action::Select(_))));
}

#[test]
fn the_list_is_searched_and_sorted() {
    let mut p = Player::new();
    p.with(CTRL, |p| p.key(Key::F));
    p.write("expert");
    assert_eq!(p.client.shelf.list, [Item::Set(1)]);
    assert!(p.says("1 result"));
    // Escape leaves the field, then the Library.
    p.key(Key::Escape);
    assert!(p.client.library_open());
    p.key(Key::Escape);
    assert!(!p.client.library_open());

    let mut p = Player::new();
    p.click("Sort");
    assert_eq!(p.client.shelf.list, [Item::Set(1), Item::Set(0)]);
}

#[test]
fn names_are_typed_in_place() {
    let mut p = Player::new();
    p.open("Aim");
    p.key(Key::F2);
    p.write("Precision");
    p.key(Key::Enter);
    assert!(matches!(p.edit(), Edit::Rename(1, name) if name == "Precision"));
    p.key(Key::F2);
    p.write("Gone");
    p.key(Key::Escape);
    assert!(p.asked.is_empty() && p.client.shelf.naming.is_none());
    assert!(p.client.library_open());
}

#[test]
fn a_new_folder_opens_with_its_name_to_type() {
    let mut p = Player::new();
    p.open("Aim");
    p.click("New folder");
    assert!(matches!(p.edit(), Edit::Create(Some(1), name) if name == "New folder"));
    let mut rows = nodes();
    rows.insert(2, node(9, Some(1), "New folder", &[]));
    p.collections(rows);
    p.client.collection_result(Ok(Some(9)));
    p.frame(vec![]);
    p.frame(vec![]);
    assert_eq!(p.client.shelf.place, Place::Node(9));
    p.write("Streams");
    p.key(Key::Enter);
    assert!(matches!(p.edit(), Edit::Rename(9, name) if name == "Streams"));
}

#[test]
fn deleting_a_folder_asks_what_becomes_of_the_rest() {
    let mut p = Player::new();
    p.open("Jumps");
    p.click("Delete");
    p.frame(vec![]);
    assert!(p.asked.is_empty());
    p.click("Delete, keep subfolders");
    assert!(matches!(p.edit(), Edit::Dissolve(2)));
    assert_eq!(p.client.shelf.place, Place::Node(1));
    p.open("Chill");
    p.click("Delete");
    assert!(matches!(p.edit(), Edit::Delete(3)), "with a way back");
    p.with(CTRL, |p| p.key(Key::Z));
    assert!(matches!(p.edit(), Edit::Undo));
}

#[test]
fn beatmaps_are_dropped_on_collections_and_folders() {
    let mut p = Player::new();
    let (beta, chill) = (p.row("Beta"), p.place("Chill"));
    p.hold(beta, chill);
    assert!(p.says("Add here"));
    p.button(chill, PointerButton::Primary, false);
    assert!(matches!(p.edit(), Edit::Put(3, rows) if rows == [3, 4]));
    // One that fills itself refuses.
    let smart = p.place("Easy ones");
    p.drag(beta, smart);
    assert!(p.asked.is_empty());

    p.open("Aim");
    let (hard, jumps) = (p.row("Hard"), p.place("Jumps"));
    p.hold(hard, chill);
    assert!(p.says("Copy to this collection"));
    p.button(chill, PointerButton::Primary, false);
    assert!(matches!(p.edit(), Edit::PutWith(3, rows, _) if rows == [1]));
    p.with(CTRL, |p| p.drag(hard, chill));
    assert!(matches!(
        p.edit(),
        Edit::MoveMembers { source: 1, target: 3, maps } if maps == [1]
    ));
    p.drag(hard, jumps);
    assert!(matches!(
        p.edit(),
        Edit::MoveMembers { source: 1, target: 2, maps } if maps == [1]
    ));
    // Escape drops nothing, and stays here.
    p.hold(hard, jumps);
    p.key(Key::Escape);
    p.button(jumps, PointerButton::Primary, false);
    assert!(p.asked.is_empty() && p.client.library_open());
}

#[test]
fn beatmaps_are_dropped_on_the_queue() {
    let mut p = Player::new();
    let (beta, queue) = (p.row("Beta"), p.place("Queue"));
    p.drag(beta, queue);
    let queued = p.asked.pop();
    assert!(
        matches!(&queued, Some(Action::Queue(QueueAction::AddWith(rows))) if rows[..] == [(4, None)]),
        "{queued:?}"
    );
}

#[test]
fn folders_stay_in_their_collection() {
    let mut p = Player::new();
    let (jumps, chill) = (p.place("Jumps"), p.place("Chill"));
    p.hold(jumps, chill);
    assert!(p.says("Folders stay in their collection"));
    p.button(chill, PointerButton::Primary, false);
    assert!(p.asked.is_empty());
    let facts = nodes();
    assert!(items::inside(&facts, 2, 1));
}

#[test]
fn the_menu_of_collections_puts_and_removes() {
    let mut p = Player::new();
    p.click("Easy");
    p.right_click("Easy");
    // The last one painted is the menu, over the rest.
    let entry = |p: &Player, name: &str| {
        let found = p.texts.iter().rev().find(|t| t.text == name);
        found.expect("an entry").rect.center()
    };
    let choose = entry(&p, "Collections…");
    p.click_at(choose, PointerButton::Primary);
    p.frame(vec![]);
    assert!(p.says("Alpha · Easy"));
    let chill = entry(&p, "Chill");
    p.click_at(chill, PointerButton::Primary);
    assert!(matches!(p.edit(), Edit::Put(3, rows) if rows == [0]));
    p.click("Collections…");
    p.frame(vec![]);
    let aim = entry(&p, "Aim");
    p.click_at(aim, PointerButton::Primary);
    assert!(matches!(p.edit(), Edit::Remove(1, rows) if rows == [0]));
    p.click("Collections…");
    p.frame(vec![]);
    let new = entry(&p, "New collection");
    p.click_at(new, PointerButton::Primary);
    assert!(matches!(p.edit(), Edit::Gather(_, rows, None) if rows == [0]));
}

#[test]
fn a_missing_difficulty_can_be_forgotten() {
    let mut p = Player::new();
    p.open("Aim");
    assert!(p.says("1 unavailable difficulty"));
    // Answers come from the frame before.
    p.frame(vec![]);
    let id = Id::new("library-gone");
    let at = p.ctx.read_response(id).expect("the cross").rect.center();
    p.click_at(at, PointerButton::Primary);
    assert!(matches!(p.edit(), Edit::Forget(1)));
}

impl Player {
    /// Two plays with Hard Rock, one of them clean, and one without.
    fn plays(&mut self) {
        let play = |mods: &[&str], accuracy, misses| ritsu_contracts::song_select::Score {
            own: true,
            accuracy,
            misses,
            mods: mods.iter().map(|m| (*m).into()).collect(),
            ..Default::default()
        };
        self.client.set_plays(HashMap::from([
            (1, vec![play(&["HR"], 98.2, 3)]),
            (3, vec![play(&["HR"], 90., 9), play(&[], 99., 0)]),
        ]));
        self.frame(vec![]);
    }
    fn new_smart(&mut self) {
        let plus = self.answer(Id::new("library-new"));
        self.click_at(plus, PointerButton::Secondary);
        self.frame(vec![]);
        self.click("New smart collection");
        self.frame(vec![]);
    }
    fn chip(&self, block: usize, at: usize) -> Pos2 {
        self.answer(Id::new(("library-rule", block, at)))
    }
}

#[test]
fn a_smart_collection_changes_its_conditions() {
    let mut p = Player::new();
    p.open("Easy ones");
    assert!(p.says("Stars < 3"));
    p.click("Edit the conditions");
    p.click_at(p.chip(0, 0), PointerButton::Primary);
    p.frame(vec![]);
    assert!(p.says("At least") && p.says("Remove"));
    p.click("6");
    p.frame(vec![]);
    // The list follows at once, and nothing is saved yet.
    assert!(p.says("Stars < 6") && p.says("4 difficulties"));
    assert!(p.asked.is_empty());
    p.click("At least");
    p.frame(vec![]);
    assert!(p.says("Stars ≥ 6") && p.says("1 difficulty"));
    p.row("Beta");
    p.click("Done");
    assert!(matches!(p.edit(), Edit::SetQuery(4, rule) if rule == "stars>=6"));
}

#[test]
fn blocks_combine_what_a_play_has_to_meet() {
    let mut p = Player::new();
    p.plays();
    p.new_smart();
    // The buttons are there at once.
    assert!(p.says("On a single play") && p.says("0 difficulties"));
    p.click("HR");
    p.frame(vec![]);
    assert!(p.says("2 difficulties") && p.says("HR · 98.20 % · 3 misses"));
    p.click_at(
        p.answer(Id::new(("library-rule-add", 0_usize))),
        PointerButton::Primary,
    );
    p.frame(vec![]);
    p.click("Accuracy");
    p.frame(vec![]);
    assert!(p.says("Accuracy ≥ 97 %") && p.says("1 difficulty"));
    p.key(Key::Escape);
    assert!(!p.says("At least"));
    // Another block: one of them is enough.
    p.click("or…");
    p.frame(vec![]);
    let hard_rock = p.answer(Id::new("library-rule-palette").with(5_usize));
    p.click_at(hard_rock, PointerButton::Secondary);
    p.frame(vec![]);
    assert!(p.says("without HR") && p.says("2 difficulties"));
    assert!(p.says("NM · 99.00 % · 0 misses"));
    p.click("Done");
    let Edit::CreateSmart { query, .. } = p.edit() else {
        panic!("no new collection")
    };
    assert_eq!(query, "mod=HR acc>=97 | mod!=HR");
}

#[test]
fn a_button_of_a_condition_turns_it_or_takes_it_away() {
    let mut p = Player::new();
    p.plays();
    p.new_smart();
    p.click("HR");
    p.frame(vec![]);
    p.click_at(p.chip(0, 0), PointerButton::Primary);
    assert!(p.says("without HR") && p.says("1 difficulty"));
    p.click_at(p.chip(0, 0), PointerButton::Secondary);
    p.frame(vec![]);
    assert!(p.says("Nothing here yet") && p.says("0 difficulties"));
    // Nothing to save, then Escape forgets it.
    p.click("Done");
    assert!(p.asked.is_empty() && p.says("Nothing here yet"));
    p.key(Key::Escape);
    p.frame(vec![]);
    assert!(!p.says("Nothing here yet") && p.says("Installed"));
}

#[test]
fn changes_are_kept_when_the_player_opens_another_list() {
    let mut p = Player::new();
    for cancel in [false, true] {
        p.open("Easy ones");
        p.click("Edit the conditions");
        p.click_at(p.chip(0, 0), PointerButton::Primary);
        p.frame(vec![]);
        p.click("5");
        p.frame(vec![]);
        if cancel {
            p.click("Cancel");
        }
        p.click("Aim");
        p.frame(vec![]);
        if cancel {
            assert!(p.asked.is_empty());
        } else {
            assert!(matches!(p.edit(), Edit::SetQuery(4, rule) if rule == "stars<5"));
        }
    }
}

#[test]
fn many_blocks_leave_room_for_the_list() {
    let mut p = Player::new();
    p.size = vec2(1024., 768.);
    p.frame(vec![]);
    p.frame(vec![]);
    p.new_smart();
    p.key(Key::Escape);
    for _ in 0..5 {
        p.click("or…");
        p.key(Key::Escape);
    }
    p.frame(vec![]);
    assert!(!p.says("or…"), "six at most");
    assert!(p.place("Done").y < 0.75 * p.size.y);
}

#[test]
fn every_way_to_show_the_list_draws() {
    for size in [vec2(1920., 1080.), vec2(1024., 768.), vec2(720., 1280.)] {
        for rows in [Rows::Comfortable, Rows::Compact, Rows::Cards] {
            for (details, grouped) in [(Details::Side, true), (Details::Under, false)] {
                let mut p = Player::new();
                p.size = size;
                p.settings.library = Look {
                    rows,
                    details,
                    grouped,
                    spread: ritsu_contracts::shelf::Spread::Range,
                    ..Default::default()
                };
                p.frame(vec![]);
                p.frame(vec![]);
                assert!(p.says("Alpha") && p.says("Beta"), "{size} {rows:?}");
                assert!(p.says("Show in Song Select"), "{size} {rows:?} {details:?}");
                p.open("Aim");
                assert!(p.says("Hard") && p.says("Expert"), "{size} {rows:?}");
            }
        }
    }
}

#[test]
fn only_the_visible_lines_are_drawn() {
    let mut p = Player::new();
    p.maps = (0..20_000)
        .map(|index| MapInfo {
            title: format!("Song {index:05}"),
            ..maps().remove(0)
        })
        .collect();
    p.revision = 2;
    p.frame(vec![]);
    p.frame(vec![]);
    assert_eq!(p.client.shelf.list.len(), 20_000);
    assert!(p.texts.len() < 700, "{}", p.texts.len());
}

/// In front of the catalogues, with what they answered.
fn shop(sets: std::ops::Range<u64>) -> Player {
    let mut p = Player::new();
    p.client.open_catalogue();
    p.frame(vec![]);
    let Some(Action::Catalogue(Request::Search(query, None))) = p.asked.pop() else {
        panic!("no search");
    };
    assert_eq!(query.ruleset, Some(Ruleset::Osu));
    p.client.catalogue_found(Found {
        query,
        more: false,
        page: Ok(shop::tests::page(sets, false)),
        health: Health {
            torii: Some(true),
            hinai: None,
        },
    });
    p.frame(vec![]);
    p.frame(vec![]);
    assert!(p.asked.is_empty());
    p
}

#[test]
fn a_beatmap_is_downloaded_into_a_collection() {
    let mut p = shop(0..6);
    assert!(p.says("Song 3") && p.says("Put downloads in"));
    p.click("No collection");
    p.click("Aim › Jumps");
    p.click("Song 3");
    p.click("Download");
    let asked = p.asked.pop();
    assert!(
        matches!(
            asked,
            Some(Action::Catalogue(Request::Download(Source::Torii, 3)))
        ),
        "{asked:?}"
    );
    p.client.catalogue_result(Ok(()));
    p.client.library_ready(vec![]);
    p.maps[4].catalogue.set_id = Some("download-3".into());
    p.revision = 2;
    p.frame(vec![]);
    assert!(matches!(p.edit(), Edit::Put(2, rows) if rows == [4]));
    // The list now says it is there, and offers to play it.
    p.frame(vec![]);
    assert!(p.says("Show in Song Select"));
}

#[test]
fn a_dragged_beatmap_brings_the_collections() {
    let mut p = shop(0..6);
    assert!(!p.says("Chill"));
    let from = p.place("Song 1");
    p.hold(from, pos2(900., 700.));
    let chill = p.place("Chill");
    p.frame(vec![Event::PointerMoved(chill)]);
    p.frame(vec![]);
    assert!(p.says("Download and add"));
    p.button(chill, PointerButton::Primary, false);
    p.frame(vec![]);
    assert!(matches!(
        p.asked.pop(),
        Some(Action::Catalogue(Request::Download(_, 1)))
    ));
    assert!(p.texts.iter().all(|t| t.text != "Chill"), "they leave");
}

#[test]
fn an_extract_is_heard_only_there() {
    let mut p = shop(0..3);
    p.click("Song 1");
    p.click("Listen");
    let media = shop::tests::online(1).media;
    assert_eq!(p.client.listens(), Some(media));
    assert!(!p.client.preview_enabled(), "the song leaves it alone");
    p.click("Stop");
    assert_eq!(p.client.listens(), None);
    p.click("Listen");
    p.key(Key::Escape);
    assert!(p.client.collections_open(), "back to the list it came from");
    assert_eq!(p.client.listens(), None);
}

#[test]
fn filters_ask_again_and_stay_in_the_settings() {
    let mut p = shop(0..3);
    p.click("More filters");
    p.click("Explicit");
    p.frame(vec![]);
    assert!(p.settings.catalogue_explicit);
    let asked = p.asked.pop();
    assert!(
        matches!(&asked, Some(Action::Catalogue(Request::Search(query, None))) if query.explicit),
        "{asked:?}"
    );
    assert!(p.says("More filters · 1"));
}

#[test]
fn the_catalogues_draw_in_every_window() {
    for size in [vec2(640., 480.), vec2(1366., 768.), vec2(720., 1280.)] {
        for look in [Catalogue::Cards, Catalogue::List] {
            let mut p = shop(0..60);
            p.size = size;
            p.settings.library.catalogue = look;
            p.client.shelf.shop.more = true;
            p.frame(vec![]);
            p.frame(vec![]);
            assert!(p.says("Song 0"), "{size} {look:?}");
        }
    }
    let mut p = shop(0..1);
    p.client.shelf.shop.query.genre = 3;
    p.frame(vec![]);
    let Some(Action::Catalogue(Request::Search(query, _))) = p.asked.pop() else {
        panic!("no search");
    };
    p.client.catalogue_found(Found {
        query,
        more: false,
        page: Err(ritsu_contracts::catalogue::UNREACHABLE.into()),
        health: Health::default(),
    });
    p.frame(vec![]);
    p.frame(vec![]);
    assert!(p.says("The catalogues do not answer"));
    p.click("Try again");
    p.frame(vec![]);
    assert!(matches!(p.asked.pop(), Some(Action::Catalogue(_))));
}

#[test]
fn song_select_opens_the_collection_of_its_difficulty() {
    let mut client = Client::default();
    client.set_collections(Snapshot {
        rows: nodes(),
        ..Default::default()
    });
    client.open_collections_of(3);
    assert_eq!(client.shelf.place, Place::Node(3));
    assert_eq!(client.shelf.picked.single(), Some(Item::Map(3)));
    // In none of them: the first one.
    client.open_collections_of(2);
    assert_eq!(client.shelf.place, Place::Node(1));
    assert!(client.shelf.picked.items.is_empty());
    client.close_library();
    client.open_library();
    assert_eq!(client.shelf.place, Place::Node(1), "the last list");
}

#[test]
fn add_from_song_select_preserves_existing_difficulties() {
    let mut p = Player::new();
    p.open("Chill");
    p.click("Add from Song Select");
    p.frame(vec![]);
    assert!(p.says("Alpha · Hard"));
    p.click("This difficulty");
    assert!(matches!(p.edit(), Edit::Put(3, rows) if rows == [1]));
    p.open("Aim");
    p.click("Add from Song Select");
    p.frame(vec![]);
    p.click("Entire beatmap set");
    assert!(matches!(p.edit(), Edit::Put(1, rows) if rows == [2]));
}
