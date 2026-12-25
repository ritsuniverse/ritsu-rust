use super::*;
use crate::song_select::tests::fixture_map;
use egui::{Context, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use ritsu_contracts::Settings;
use ritsu_framework::ui::motion;

/// Someone in front of a Full HD window, 20 ms at a time.
struct Player {
    ctx: Context,
    finder: Finder,
    maps: Vec<MapInfo>,
    time: f64,
    events: Vec<Event>,
}

fn map(title: &str, version: &str, set: &str) -> MapInfo {
    let mut map = MapInfo {
        title: title.into(),
        version: version.into(),
        ..fixture_map()
    };
    map.catalogue.set_id = Some(set.into());
    map
}
fn place(id: &str, name: &str) -> Row {
    Row {
        group: Group::Places,
        run: Run::Here(id.into()),
        ..Row::new(id, name)
    }
}
fn command(name: &'static str, does: &str, takes: Takes) -> Row {
    Row {
        command: Some(name),
        takes,
        run: Run::Command(name, String::new()),
        ..Row::new(format!("command:{name}"), does)
    }
}
fn rows() -> Vec<Row> {
    let mut rows = vec![
        place("library", "Library"),
        place("queue", "Play queue"),
        command("top", "Best scores", Takes::Choice),
        command("bpm", "Change the BPM", Takes::Value),
        command("map", "Beatmap details", Takes::Nothing),
        command("map find", "Find a beatmap", Takes::Map),
        Row {
            why: "The queue is empty".into(),
            ..command("queue clear", "Empty the queue", Takes::Nothing)
        },
        Row {
            sure: true,
            ..command("session delete", "Delete the session", Takes::Nothing)
        },
    ];
    rows.extend(crate::settings::find_rows(&Settings::default()));
    rows
}

impl Player {
    fn new(paused: bool) -> Self {
        let ctx = Context::default();
        motion::set_reduced(&ctx, true);
        let maps = vec![
            map("Sunrise", "Hard", "1"),
            map("Sunrise", "Insane", "1"),
            map("Moonlight", "Easy", "2"),
        ];
        let mut finder = Finder::default();
        finder.sync(&maps, 1, Ruleset::Osu);
        finder.open(rows(), vec![], paused);
        let mut player = Self {
            ctx,
            finder,
            maps,
            time: 0.,
            events: vec![],
        };
        player.wait(2);
        player
    }
    fn frame(&mut self, events: Vec<egui::Event>) {
        self.time += 0.02;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1920., 1080.))),
            time: Some(self.time),
            focused: true,
            events,
            ..Default::default()
        };
        let mut found = None;
        let _ = self.ctx.clone().run(input, |ctx| {
            found = self.finder.show(ctx, &self.maps, 1);
        });
        self.events.extend(found);
    }
    fn wait(&mut self, frames: usize) {
        for _ in 0..frames {
            self.frame(vec![]);
        }
    }
    fn press(&mut self, key: Key) {
        self.press_with(key, Modifiers::NONE);
    }
    fn press_with(&mut self, key: Key, modifiers: Modifiers) {
        let event = |pressed| egui::Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        self.frame(vec![event(true)]);
        self.frame(vec![event(false)]);
    }
    fn write(&mut self, text: &str) {
        self.frame(vec![egui::Event::Text(text.into())]);
        self.wait(1);
    }
    fn point(&mut self, at: Pos2) {
        self.frame(vec![egui::Event::PointerMoved(at)]);
        self.wait(1);
    }
    fn click(&mut self, at: Pos2) {
        self.point(at);
        let event = |pressed| egui::Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![event(true)]);
        self.frame(vec![event(false)]);
    }
    fn names(&self) -> Vec<&str> {
        self.finder.shown().map(|row| &row.name[..]).collect()
    }
    fn groups(&self) -> Vec<&str> {
        let sections = self.finder.sections.iter();
        sections.map(|section| &section.title[..]).collect()
    }
    fn chosen(&self) -> &str {
        &self.finder.shown().nth(self.finder.at).unwrap().name
    }
    fn ran(&mut self) -> Vec<Run> {
        let events = std::mem::take(&mut self.events).into_iter();
        let run = |event| match event {
            Event::Run { run, .. } => Some(run),
            _ => None,
        };
        events.filter_map(run).collect()
    }
}

#[test]
fn what_is_typed_is_found_and_enter_runs_it() {
    let mut p = Player::new(false);
    p.write("libr");
    assert_eq!(p.chosen(), "Library");
    p.press(Key::Enter);
    assert_eq!(p.ran(), [Run::Here("library".into())]);
}

#[test]
fn the_same_text_finds_beatmaps_and_settings() {
    let mut p = Player::new(false);
    p.write("sunri");
    assert_eq!(p.groups()[0], "Beatmaps");
    p.press(Key::Enter);
    assert!(matches!(p.ran()[..], [Run::Map(0 | 1)]));

    let mut p = Player::new(false);
    p.write("cursor size");
    assert_eq!(p.chosen(), "Cursor size");
    p.press(Key::Enter);
    assert_eq!(p.ran(), [Run::Setting("gameplay", "cursor_size")]);
}

#[test]
fn arrows_go_around_and_pages_stop_at_the_ends() {
    // Every page of the settings.
    let mut p = Player::new(true);
    let last = p.finder.count() - 1;
    assert!(last > 8);
    p.press(Key::ArrowUp);
    assert_eq!(p.finder.at, last);
    p.press(Key::ArrowDown);
    assert_eq!(p.finder.at, 0);
    p.press(Key::PageDown);
    assert_eq!(p.finder.at, 8);
    p.press(Key::PageUp);
    p.press(Key::PageUp);
    assert_eq!(p.finder.at, 0);
}

#[test]
fn tab_goes_to_the_next_group_and_back() {
    let mut p = Player::new(false);
    p.write("s");
    assert!(p.groups().len() > 2);
    let second = p.finder.sections[0].rows.len();
    p.press(Key::Tab);
    assert_eq!(p.finder.at, second);
    p.press_with(Key::Tab, Modifiers::SHIFT);
    assert_eq!(p.finder.at, 0);
    p.write("u");
    assert_eq!(p.finder.text, "su", "the text keeps the keyboard");
}

#[test]
fn tab_writes_a_command_and_escape_takes_it_back() {
    let mut p = Player::new(false);
    p.write("/to");
    p.press(Key::Tab);
    assert_eq!(p.finder.text, "/top ");
    assert_eq!(p.events, [Event::Ask("top", String::new())]);
    p.press(Key::Escape);
    assert_eq!(p.finder.text, "/to");
    p.press(Key::Escape);
    assert!(!p.finder.is_open());
}

#[test]
fn letters_after_a_written_command_go_to_its_end() {
    let mut p = Player::new(false);
    p.write("/bp");
    p.press(Key::Enter);
    p.write("200");
    assert_eq!(p.finder.text, "/bpm 200");
}

#[test]
fn enter_waits_for_the_answer() {
    let mut p = Player::new(false);
    p.write("/top ");
    p.press(Key::Enter);
    assert!(p.ran().is_empty());
    p.finder.answer(Sheet {
        title: "Best scores".into(),
        rows: vec![Row {
            run: Run::Choice(4),
            ..Row::new("a", "Sunrise")
        }],
        graph: None,
    });
    p.wait(2);
    assert_eq!(p.names(), ["Sunrise"]);
    assert_eq!(p.ran(), [Run::Choice(4)]);
}

#[test]
fn a_value_is_asked_again_with_each_letter() {
    let mut p = Player::new(false);
    p.write("/bpm 2");
    p.finder.answer(Sheet::default());
    p.write("0");
    let ask = |text: &str| Event::Ask("bpm", text.into());
    assert_eq!(p.events, [ask("2"), ask("20")]);
}

#[test]
fn map_find_lists_beatmaps() {
    let mut p = Player::new(false);
    p.write("/map find moon");
    p.press(Key::Enter);
    assert_eq!(p.ran(), [Run::Map(2)]);
}

#[test]
fn what_cannot_run_says_why_and_does_nothing() {
    let mut p = Player::new(false);
    p.write("/queue cl");
    let row = p.finder.shown().next().unwrap();
    assert_eq!(row.value, "The queue is empty");
    p.press(Key::Enter);
    assert!(p.events.is_empty() && p.finder.is_open());
}

#[test]
fn deleting_asks_for_enter_twice() {
    let mut p = Player::new(false);
    p.write("/session delete");
    p.press(Key::Enter);
    assert!(p.ran().is_empty());
    p.press(Key::Enter);
    assert_eq!(p.ran().len(), 1);
}

#[test]
fn during_a_play_only_settings_are_found() {
    let mut p = Player::new(true);
    assert!(p.finder.shown().all(|row| row.group == Group::Settings));
    p.write("sunrise");
    assert_eq!(p.names(), [""; 0]);
    let mut p = Player::new(true);
    p.write("/top");
    assert!(p.finder.shown().all(|row| row.command.is_none()));
    let mut p = Player::new(true);
    p.write("dim");
    assert_eq!(p.chosen(), "Background dim");
}

#[test]
fn what_was_chosen_comes_first_next_time() {
    let mut p = Player::new(false);
    p.write("queue");
    p.press(Key::Enter);
    let recent = p.finder.recent().to_vec();
    assert_eq!(recent, ["queue"]);
    p.finder.close();
    p.finder.open(rows(), recent, false);
    p.wait(2);
    assert_eq!(p.groups()[0], "Recent");
    assert_eq!(p.chosen(), "Play queue");
}

/// Middle of a row when the list is at its top, under one title.
fn row_at(row: usize) -> Pos2 {
    pos2(900., 140.4 + 70. + 38. + 46. * row as f32 + 23.)
}

#[test]
fn a_click_runs_the_row_under_it_and_outside_closes() {
    let mut p = Player::new(false);
    p.write("/");
    p.click(row_at(1));
    let second = p.finder.command().map(|(row, _)| row.command);
    assert_eq!(second, Some(Some("bpm")));

    let mut p = Player::new(false);
    p.click(pos2(900., 170.));
    assert!(p.finder.is_open(), "the text is part of the panel");
    p.click(pos2(200., 600.));
    assert!(!p.finder.is_open());
}

#[test]
fn a_still_pointer_leaves_the_choice_to_the_keyboard() {
    let mut p = Player::new(false);
    p.write("/");
    p.point(row_at(5));
    assert_eq!(p.finder.at, 0, "it only came to be there");
    p.point(row_at(2) + vec2(1., 0.));
    assert_eq!(p.finder.at, 2);
    p.press(Key::ArrowDown);
    p.wait(3);
    assert_eq!(p.finder.at, 3);
}

#[test]
fn the_chosen_row_stays_in_view() {
    let mut p = Player::new(true);
    for _ in 0..p.finder.count() - 1 {
        p.press(Key::ArrowDown);
    }
    p.wait(60);
    let row = p.finder.at as f32;
    let from = p.finder.offset();
    let top = 38. + 46. * row - from;
    assert!(top > 0. && top + 46. <= 0.74 * 1080. - 70., "{top} {from}");
}

#[test]
fn a_right_click_marks_a_score() {
    let mut p = Player::new(false);
    p.write("/top ");
    p.finder.answer(Sheet {
        rows: vec![Row {
            marks: true,
            run: Run::Choice(0),
            ..Row::new("a", "Sunrise")
        }],
        ..Sheet::default()
    });
    p.wait(1);
    p.events.clear();
    let at = row_at(0);
    p.point(at);
    for pressed in [true, false] {
        p.frame(vec![egui::Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }
    assert_eq!(p.events, [Event::Mark(Run::Choice(0))]);
}

#[test]
fn an_answer_wears_the_icon_of_its_command() {
    let mut finder = Finder::default();
    let row = Row {
        icon: Icon::Drawing(drawing::METRONOME),
        ..command("bpm", "Change the BPM", Takes::Value)
    };
    finder.asked = Some(("bpm", "200".into()));
    finder.sheet = Sheet {
        rows: vec![
            Row::new("answer", "Set 200 BPM"),
            Row {
                icon: Icon::Drawing(drawing::TRASH),
                ..Row::new("other", "Delete")
            },
        ],
        ..Default::default()
    };
    assert!(finder.choices(&row, "200", &[]).is_none());
    let icons: Vec<_> = finder.sections[0].rows.iter().map(|row| row.icon).collect();
    let wanted = [drawing::METRONOME, drawing::TRASH].map(Icon::Drawing);
    assert_eq!(icons, wanted);
}

#[test]
fn a_command_that_does_not_exist_leaves_no_title() {
    let mut player = Player::new(false);
    player.write("/zzzz");
    assert!(player.finder.sections.is_empty());
}
