use super::number::{Entry, Format};
use super::*;
use crate::ui::escape;
use crate::ui::press::tests::{Hands, down};
use egui::{Event, Key, Modifiers, PointerButton, Pos2};

const U: f32 = 10.;

fn at(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

/// Tab until this control has the focus.
fn reach<R>(hands: &mut Hands, id: Id, mut run: impl FnMut(&Ui) -> R) {
    hands.frame(vec![], &mut run);
    for _ in 0..12 {
        hands.key(Key::Tab, &mut run);
        hands.frame(vec![], &mut run);
        if hands.ctx.memory(|m| m.has_focus(id)) {
            hands.frame(vec![], &mut run);
            return;
        }
    }
    panic!("Tab never reached the control");
}

#[test]
fn typed_numbers_are_read_rounded_and_limited() {
    let format = Format {
        min: -10.,
        max: 152.,
        decimals: 2,
        suffix: " mm",
        clock: false,
    };
    for (text, value) in [
        ("76,25", Some(76.25)),
        ("1.005", Some(1.01)),
        ("999", Some(152.)),
        ("-99", Some(-10.)),
        ("1.2.3", Some(1.2)),
        (" + ", None),
        ("", None),
    ] {
        assert_eq!(format.parse(text), value, "{text}");
    }
    assert_eq!(format.show(-0.001), "0.00 mm");
    assert_eq!(format.show(-1.5), "\u{2212}1.50 mm");
}

#[test]
fn a_number_field_edits_like_any_text_field() {
    let mut e = Entry::new("120".into());
    // Everything starts selected, so typing replaces.
    e.insert("4a5");
    assert_eq!(e.text, "45");
    e.key(Key::ArrowLeft, Modifiers::NONE);
    e.key(Key::Backspace, Modifiers::NONE);
    assert_eq!(e.text, "5");
    e.key(Key::A, Modifiers::COMMAND);
    e.insert("\u{2212}12,5 px");
    assert_eq!(e.text, "-12,5");
    e.key(Key::Home, Modifiers::NONE);
    e.key(Key::ArrowRight, Modifiers::SHIFT);
    e.key(Key::Delete, Modifiers::NONE);
    assert_eq!(e.text, "12,5");
    e.insert("999999999999");
    assert_eq!(e.text.len(), 9);
}

#[test]
fn a_switch_reacts_anywhere_on_its_row() {
    let mut hands = Hands::new();
    let mut on = false;
    let id = Id::new("s");
    let mut run = |ui: &Ui| {
        Switch::new("Vertical sync").usual(false).show(
            ui,
            id,
            at(100., 100., 400., 50.),
            U,
            &mut on,
        )
    };
    assert!(hands.click(pos2(120., 125.), &mut run));
    reach(&mut hands, id, &mut run);
    assert!(hands.key(Key::Space, &mut run));
    assert!(hands.key(Key::Space, &mut run));
    assert!(hands.key(Key::Delete, &mut run));
    assert!(!on);
}

#[test]
fn a_control_on_a_row_painted_elsewhere_keeps_its_gestures() {
    let mut hands = Hands::new();
    let (mut on, id) = (false, Id::new("s"));
    let row = at(100., 100., 400., 50.);
    let mut run = |ui: &Ui| {
        Switch::within().usual(false).show(ui, id, row, U, &mut on);
        on
    };
    assert!(hands.click(pos2(120., 125.), &mut run));
    // No arrow of its own next to the switch, only Delete.
    assert!(!hands.click(pos2(414., 125.), &mut run));
    reach(&mut hands, id, &mut run);
    assert!(hands.key(Key::Space, &mut run));
    assert!(!hands.key(Key::Delete, &mut run));
}

#[test]
fn a_value_can_have_a_word_instead_of_a_number() {
    let hold = Slider::new("", 0., 500., 50.)
        .suffix(" ms")
        .word(0., "Always ask");
    assert_eq!(hold.text(0.), "Always ask");
    assert_eq!(hold.text(200.), "200 ms");
    assert_eq!(Slider::new("", 0., 1., 0.01).percent().text(0.78), "78%");
}

#[test]
fn choices_follow_clicks_and_arrows() {
    let mut hands = Hands::new();
    let mut chosen = 0;
    let id = Id::new("c");
    let mut run = |ui: &Ui| {
        Choice::new(&["Slanted", "Classic", "Compact"]).show(
            ui,
            id,
            at(100., 100., 300., 40.),
            U,
            &mut chosen,
        );
        chosen
    };
    assert_eq!(hands.click(pos2(250., 120.), &mut run), 1);
    reach(&mut hands, id, &mut run);
    assert_eq!(hands.key(Key::ArrowRight, &mut run), 2);
    assert_eq!(hands.key(Key::ArrowRight, &mut run), 2);
    assert_eq!(hands.key(Key::ArrowLeft, &mut run), 1);
}

const ROW: Rect = Rect {
    min: Pos2 { x: 100., y: 100. },
    max: Pos2 { x: 500., y: 160. },
};
/// Middle of the line inside the row.
const LINE: f32 = 145.;

fn slider(ui: &Ui, value: &mut f64) {
    Slider::new("Dim", 0., 1., 0.01)
        .percent()
        .usual(0.7)
        .show(ui, Id::new("dim"), ROW, U, value);
}

#[test]
fn dragging_follows_the_pointer_and_pressing_the_handle_does_not_move_it() {
    let mut hands = Hands::new();
    let mut v = 0.5;
    // Handle centre at one half. Press beside its centre: nothing moves.
    hands.click(pos2(308., LINE), |ui| slider(ui, &mut v));
    assert_eq!(v, 0.5);
    let press = hands.button(true, PointerButton::Primary);
    hands.frame(press, |ui| slider(ui, &mut v));
    let move_to = hands.point(pos2(900., LINE));
    hands.frame(move_to, |ui| slider(ui, &mut v));
    assert_eq!(v, 1.);
    let move_to = hands.point(pos2(308., LINE));
    hands.frame(move_to, |ui| slider(ui, &mut v));
    assert!((v - 0.5).abs() < 0.011, "{v}");
}

#[test]
fn double_click_restores_only_on_the_handle() {
    let mut hands = Hands::new();
    let mut v = 0.5;
    let here = pos2(300., LINE);
    hands.click(here, |ui| slider(ui, &mut v));
    hands.click(here, |ui| slider(ui, &mut v));
    assert_eq!(v, 0.7);
    // The first click on the line brings the handle under the pointer.
    hands.time += 1.;
    let far = pos2(150., LINE);
    hands.click(far, |ui| slider(ui, &mut v));
    let moved = v;
    assert!(moved < 0.2);
    hands.click(far, |ui| slider(ui, &mut v));
    assert_eq!(v, moved);
}

#[test]
fn a_click_on_the_number_types_it_and_escape_gives_up() {
    let mut hands = Hands::new();
    let mut v = 0.5;
    let number = pos2(470., 120.);
    hands.click(number, |ui| slider(ui, &mut v));
    hands.text("33", |ui| slider(ui, &mut v));
    let behind = hands.key(Key::Enter, |ui| {
        slider(ui, &mut v);
        ui.input(|i| i.key_pressed(Key::Enter))
    });
    assert!(!behind);
    assert_eq!(v, 0.33);
    // Opened with the pointer: the screen gets Enter back.
    hands.frame(vec![], |ui| slider(ui, &mut v));
    assert!(hands.ctx.memory(|m| m.focused().is_none()));

    hands.time += 1.;
    let screen = Id::new("screen");
    hands.frame(vec![], |ui| escape(ui.ctx(), screen));
    hands.click(number, |ui| {
        escape(ui.ctx(), screen);
        slider(ui, &mut v);
    });
    hands.text("90", |ui| {
        escape(ui.ctx(), screen);
        slider(ui, &mut v);
    });
    let closed = hands.key(Key::Escape, |ui| {
        let closed = escape(ui.ctx(), screen);
        slider(ui, &mut v);
        closed
    });
    assert!(!closed);
    assert_eq!(v, 0.33);
    assert!(hands.key(Key::Escape, |ui| escape(ui.ctx(), screen)));

    // A click elsewhere keeps what was typed, limited to the range.
    hands.time += 1.;
    hands.click(number, |ui| slider(ui, &mut v));
    hands.text("250", |ui| slider(ui, &mut v));
    hands.click(pos2(800., 500.), |ui| slider(ui, &mut v));
    assert_eq!(v, 1.);
}

#[test]
fn untouched_text_keeps_hidden_decimals() {
    let mut hands = Hands::new();
    let mut v = 0.33333;
    hands.click(pos2(470., 120.), |ui| slider(ui, &mut v));
    hands.key(Key::Enter, |ui| slider(ui, &mut v));
    assert_eq!(v, 0.33333);
}

#[test]
fn arrows_move_by_steps_and_enter_types() {
    let mut hands = Hands::new();
    let mut v = 0.505;
    let id = Id::new("dim");
    reach(&mut hands, id, |ui| slider(ui, &mut v));
    hands.key(Key::ArrowRight, |ui| slider(ui, &mut v));
    assert_eq!(v, 0.51);
    hands.key(Key::ArrowLeft, |ui| slider(ui, &mut v));
    assert_eq!(v, 0.5);
    hands.key(Key::End, |ui| slider(ui, &mut v));
    assert_eq!(v, 1.);
    hands.key(Key::Enter, |ui| slider(ui, &mut v));
    hands.text("12", |ui| slider(ui, &mut v));
    hands.key(Key::Enter, |ui| slider(ui, &mut v));
    assert_eq!(v, 0.12);
    hands.frame(vec![], |ui| slider(ui, &mut v));
    assert!(hands.ctx.memory(|m| m.has_focus(id)));
    hands.key(Key::Delete, |ui| slider(ui, &mut v));
    assert_eq!(v, 0.7);
}

const BAR: Rect = Rect {
    min: Pos2 { x: 100., y: 100. },
    max: Pos2 { x: 509., y: 132. },
};

fn stars(ui: &Ui, value: &mut [f64; 2]) {
    let fill = [(0., PINK), (1., BLUE)];
    Range::new(0., 10., 0.1, &fill)
        .decimals(1)
        .endless()
        .show(ui, Id::new("stars"), BAR, U, value);
}

#[test]
fn each_number_of_a_range_opens_its_own_field() {
    let mut hands = Hands::new();
    let mut v = [0., 10.];
    // Twice on the left number: same field, everything selected again.
    let left = pos2(126., 116.);
    hands.click(left, |ui| stars(ui, &mut v));
    hands.click(left, |ui| stars(ui, &mut v));
    hands.text("3.5", |ui| stars(ui, &mut v));
    hands.key(Key::Enter, |ui| stars(ui, &mut v));
    assert_eq!(v, [3.5, 10.]);
    hands.time += 1.;
    hands.click(pos2(482., 116.), |ui| stars(ui, &mut v));
    hands.text("2", |ui| stars(ui, &mut v));
    hands.key(Key::Enter, |ui| stars(ui, &mut v));
    assert_eq!(v, [3.5, 3.5]);
}

#[test]
fn range_handles_stop_at_each_other_and_reset_on_double_click() {
    let mut hands = Hands::new();
    let mut v = [2., 6.];
    let x = |value: f32| 104.5 + 40. * value;
    let start = hands.point(pos2(x(2.), 116.));
    hands.frame(start, |ui| stars(ui, &mut v));
    let press = hands.button(true, PointerButton::Primary);
    hands.frame(press, |ui| stars(ui, &mut v));
    let far = hands.point(pos2(x(9.), 116.));
    hands.frame(far, |ui| stars(ui, &mut v));
    assert_eq!(v, [6., 6.]);
    let release = hands.button(false, PointerButton::Primary);
    hands.frame(release, |ui| stars(ui, &mut v));
    hands.time += 1.;
    // Both at six: the one on top is the lowest, which can still move.
    for _ in 0..2 {
        hands.click(pos2(x(6.), 116.), |ui| stars(ui, &mut v));
    }
    assert_eq!(v, [0., 6.]);
    hands.time += 1.;
    for _ in 0..2 {
        hands.click(pos2(x(6.), 116.), |ui| stars(ui, &mut v));
    }
    assert_eq!(v, [0., 10.]);
}

const NAMES: [&str; 5] = ["Title", "Artist", "Added", "Stars", "Length"];

fn sort(ui: &Ui, value: &mut usize) {
    Select::new(&NAMES).disabled(&[2]).show(
        ui,
        Id::new("sort"),
        at(100., 100., 200., 36.),
        U,
        value,
    );
}

#[test]
fn a_list_opens_and_chooses_with_the_pointer() {
    let mut hands = Hands::new();
    let mut v = 0;
    let head = pos2(200., 118.);
    hands.click(head, |ui| sort(ui, &mut v));
    hands.frame(vec![], |ui| sort(ui, &mut v));
    // Rows start 6 + 5 points under the control and are 34 points high.
    let row = |i: f32| pos2(150., 136. + 11. + 34. * (i + 0.5));
    hands.click(row(2.), |ui| sort(ui, &mut v));
    assert_eq!(v, 0, "a disabled entry does nothing");
    hands.click(row(3.), |ui| sort(ui, &mut v));
    assert_eq!(v, 3);
    // Closed: the same place no longer chooses.
    hands.frame(vec![], |ui| sort(ui, &mut v));
    hands.time += 1.;
    hands.click(row(1.), |ui| sort(ui, &mut v));
    assert_eq!(v, 3);
}

#[test]
fn a_list_is_usable_from_the_keyboard_alone() {
    let mut hands = Hands::new();
    let mut v = 1;
    let id = Id::new("sort");
    reach(&mut hands, id, |ui| sort(ui, &mut v));
    hands.key(Key::Enter, |ui| sort(ui, &mut v));
    hands.frame(vec![], |ui| sort(ui, &mut v));
    // The disabled entry is skipped, and the page does not see the arrows.
    let seen = hands.key(Key::ArrowDown, |ui| {
        sort(ui, &mut v);
        ui.input(|i| i.key_pressed(Key::ArrowDown))
    });
    assert!(!seen);
    assert_eq!(v, 1, "nothing is chosen before Enter");
    hands.key(Key::Enter, |ui| sort(ui, &mut v));
    assert_eq!(v, 3);
    hands.frame(vec![], |ui| sort(ui, &mut v));
    assert!(hands.ctx.memory(|m| m.has_focus(id)));

    hands.key(Key::Enter, |ui| sort(ui, &mut v));
    hands.frame(vec![], |ui| sort(ui, &mut v));
    hands.text("l", |ui| sort(ui, &mut v));
    hands.key(Key::Enter, |ui| sort(ui, &mut v));
    assert_eq!(v, 4);

    let screen = Id::new("screen");
    hands.frame(vec![], |ui| {
        escape(ui.ctx(), screen);
        sort(ui, &mut v);
    });
    for key in [Key::Enter, Key::Home] {
        hands.key(key, |ui| {
            escape(ui.ctx(), screen);
            sort(ui, &mut v);
        });
    }
    let close = |hands: &mut Hands, v: &mut usize| {
        hands.key(Key::Escape, |ui| {
            let closed = escape(ui.ctx(), screen);
            sort(ui, v);
            closed
        })
    };
    assert!(!close(&mut hands, &mut v));
    assert_eq!(v, 4);
    assert!(close(&mut hands, &mut v));
}

#[test]
fn a_long_list_draws_only_what_is_visible() {
    let mut hands = Hands::new();
    let id = Id::new("rows");
    let rect = at(100., 100., 400., 300.);
    let mut selected = 0;
    let mut show = |hands: &mut Hands, events: Vec<Event>| {
        hands.frame(events, |ui| {
            let mut ui = Ui::new(
                ui.ctx().clone(),
                Id::new("list-ui"),
                egui::UiBuilder::new().max_rect(rect),
            );
            let mut drawn = Vec::new();
            let picked = List::new(10_000, 40., 10.).show(
                &mut ui,
                id,
                rect,
                U,
                &mut selected,
                |_, row, item| drawn.push((item.index, row)),
            );
            (drawn, picked, selected)
        })
    };
    let (drawn, ..) = show(&mut hands, vec![]);
    assert_eq!(drawn.len(), 6);
    motion::set_reduced(&hands.ctx, true);
    for _ in 0..3 {
        show(&mut hands, vec![down(Key::Tab, Modifiers::NONE)]);
    }
    show(&mut hands, vec![]);
    let (.., at_end) = show(&mut hands, vec![down(Key::End, Modifiers::NONE)]);
    assert_eq!(at_end, 9_999);
    let (drawn, ..) = show(&mut hands, vec![]);
    assert!(drawn.len() <= 7);
    assert!((drawn.last().unwrap().1.bottom() - rect.bottom()).abs() < 0.1);
    let (_, picked, _) = show(&mut hands, vec![down(Key::Enter, Modifiers::NONE)]);
    assert_eq!(picked.opened, Some(9_999));
}

#[test]
fn a_bare_slider_drags_and_follows_the_arrows() {
    let mut hands = Hands::new();
    let mut v = 0.5;
    let id = Id::new("bare");
    let mut run = |ui: &Ui| {
        Slider::new("", 0., 1., 0.01).bare(ui, id, at(100., 100., 236., 24.), U, &mut v);
        v
    };
    // The handle keeps 18 points free at each end.
    assert_eq!(hands.click(pos2(168., 112.), &mut run), 0.25);
    reach(&mut hands, id, &mut run);
    let value = hands.key(Key::ArrowRight, &mut run);
    assert!((value - 0.26).abs() < 1e-6);
}

#[test]
fn a_list_reports_single_clicks_and_reveals_a_row() {
    let mut hands = Hands::new();
    let mut selected = 0;
    let rect = at(100., 100., 200., 100.);
    let mut list = |ui: &Ui, reveal| {
        let mut ui = Ui::new(
            ui.ctx().clone(),
            Id::new("list-ui"),
            egui::UiBuilder::new().max_rect(rect),
        );
        let mut seen = vec![];
        let picked = List::new(100, 20., 0.).reveal(reveal).show(
            &mut ui,
            Id::new("l"),
            rect,
            U,
            &mut selected,
            |_, _, row| seen.push(row.index),
        );
        (picked.clicked, seen)
    };
    let (clicked, _) = hands.click(pos2(120., 130.), |ui| list(ui, None));
    assert_eq!(clicked, Some(1));
    let (clicked, _) = hands.frame(vec![], |ui| list(ui, Some(50)));
    assert_eq!(clicked, None);
    let (_, seen) = hands.frame(vec![], |ui| list(ui, None));
    assert_eq!((seen[0], seen.len()), (48, 5));
}

#[test]
fn tips_stay_in_the_window_and_wrap() {
    let screen = at(0., 0., 1280., 720.);
    let size = vec2(300., 60.);
    let low = super::tip::place(screen, at(1200., 680., 60., 30.), size, U);
    assert!(screen.contains_rect(low) && low.bottom() < 680.);
    let high = super::tip::place(screen, at(0., 10., 60., 30.), size, U);
    assert!(screen.contains_rect(high) && high.top() > 40.);
    let lines = super::tip::wrap("one two three four\nfive", |s| s.len() <= 9);
    assert_eq!(lines, ["one two", "three", "four", "five"]);
}

#[test]
fn a_tip_waits_for_the_pointer_and_leaves_on_a_click() {
    let mut hands = Hands::new();
    let rect = at(100., 100., 120., 40.);
    let run = |ui: &Ui| {
        let hit = Button::new("Save", Kind::Primary).show(ui, Id::new("b"), rect, U);
        tip(ui, &hit, U, "Saves the skin");
        ui.ctx().graphics(|g| {
            let layer = egui::LayerId::new(egui::Order::Tooltip, Id::new("ritsu-tip"));
            g.get(layer).is_some_and(|l| !l.is_empty())
        })
    };
    let over = hands.point(rect.center());
    hands.frame(over, run);
    assert!(!hands.frame(vec![], run));
    hands.time += 0.6;
    assert!(hands.frame(vec![], run));
    hands.click(rect.center(), run);
    hands.time += 1.;
    assert!(!hands.frame(vec![], run));
}

mod context_menu {
    use super::super::super::drawing::{PLAY, TRASH};
    use super::super::{Entry, Menu};
    use crate::ui::press::tests::Hands;
    use egui::{Id, Key, Pos2, pos2};

    const ENTRIES: [Entry<'_>; 3] = [
        Entry::new("Play", PLAY),
        Entry::new("Show", PLAY),
        Entry::new("Remove", TRASH).danger(),
    ];

    fn opened(at: Pos2) -> Hands {
        let mut hands = Hands::new();
        hands.frame(vec![], |ui| Menu::open(ui.ctx(), Id::new("card"), at));
        for _ in 0..2 {
            assert_eq!(hands.frame(vec![], show), None);
        }
        assert!(Menu::is_open(&hands.ctx));
        hands
    }
    fn show(ui: &egui::Ui) -> Option<usize> {
        Menu::show(ui, Id::new("card"), 10., &ENTRIES)
    }

    #[test]
    fn click_picks_the_entry_under_the_pointer_and_closes() {
        let mut hands = opened(pos2(100., 100.));
        assert_eq!(hands.click(pos2(160., 165.), show), Some(1));
        assert!(!Menu::is_open(&hands.ctx));
        assert_eq!(hands.frame(vec![], show), None);
    }

    #[test]
    fn click_outside_or_escape_closes_without_choosing() {
        let mut hands = opened(pos2(100., 100.));
        assert_eq!(hands.click(pos2(900., 600.), show), None);
        assert!(!Menu::is_open(&hands.ctx));
        let mut hands = opened(pos2(100., 100.));
        assert_eq!(hands.key(Key::Escape, show), None);
        assert!(!Menu::is_open(&hands.ctx));
    }

    #[test]
    fn arrows_and_enter_choose_and_wrap_around() {
        let mut hands = opened(pos2(100., 100.));
        hands.key(Key::ArrowUp, show);
        assert_eq!(hands.key(Key::Enter, show), Some(2));
        let mut hands = opened(pos2(100., 100.));
        hands.key(Key::ArrowDown, show);
        hands.key(Key::ArrowDown, show);
        assert_eq!(hands.key(Key::Enter, show), Some(1));
    }

    #[test]
    fn menus_opened_at_a_corner_stay_in_the_window() {
        let mut hands = opened(pos2(1275., 715.));
        // The last entry ends just above the bottom edge.
        assert_eq!(hands.click(pos2(1200., 685.), show), Some(2));
    }

    #[test]
    fn another_owner_does_not_draw_or_steal_it() {
        let mut hands = opened(pos2(100., 100.));
        let other = |ui: &egui::Ui| Menu::show(ui, Id::new("other"), 10., &ENTRIES);
        assert_eq!(hands.key(Key::Enter, other), None);
        assert!(Menu::is_open(&hands.ctx));
    }

    #[test]
    fn a_long_menu_scrolls_under_its_title_to_the_last_entry() {
        let titled = |ui: &egui::Ui| {
            let entries = [Entry::new("Folder", PLAY).level(2).checked(true); 60];
            Menu::titled(ui, Id::new("card"), 10., "Song", &entries)
        };
        let mut hands = Hands::new();
        hands.frame(vec![], |ui| {
            Menu::open(ui.ctx(), Id::new("card"), pos2(100., 100.))
        });
        for _ in 0..2 {
            assert_eq!(hands.frame(vec![], titled), None);
        }
        hands.key(Key::ArrowUp, titled);
        // It glides there.
        for _ in 0..90 {
            crate::ui::painted(&hands.ctx);
            hands.frame(vec![], titled);
        }
        let window = hands.ctx.screen_rect();
        let texts = crate::ui::painted(&hands.ctx);
        assert!(texts.iter().any(|t| t.text == "Song"));
        // The last one was brought into the window.
        let last = texts.iter().rfind(|t| t.text == "Folder").unwrap();
        assert!(window.contains_rect(last.rect), "{:?}", last.rect);
        let at = last.rect.center();
        assert_eq!(hands.click(at, titled), Some(59));
    }
}

#[test]
fn a_text_field_puts_the_caret_between_its_own_letters() {
    let ctx = egui::Context::default();
    let id = Id::new("f");
    let mut text = String::from("Will iiii");
    // Slow enough for no double click, which takes the whole word.
    let mut time = 0.;
    let mut frame = |events: Vec<Event>| {
        time += 0.4;
        let input = egui::RawInput {
            screen_rect: Some(at(0., 0., 1280., 720.)),
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut columns = vec![];
        let _ = ctx.run(input, |ctx| {
            let label = Label::new(2.4 * U, egui::Color32::WHITE);
            columns = label.columns(ctx, &text);
            let panel = egui::CentralPanel::default().frame(egui::Frame::NONE);
            panel.show(ctx, |ui| {
                let field = Field::new("Search").size(2.4).bare().most(12);
                field.show(ui, id, at(100., 100., 600., 60.), U, &mut text);
            });
        });
        let state = egui::TextEdit::load_state(&ctx, id);
        let range = state.and_then(|state| state.cursor.char_range());
        (
            columns,
            range.map(|range| range.primary.index),
            text.clone(),
        )
    };
    let (columns, ..) = frame(vec![]);
    assert_eq!(columns.len(), 10);
    // On the letters, then above and under them.
    for (letter, y) in [
        (0, 130.),
        (1, 136.),
        (5, 124.),
        (9, 130.),
        (2, 155.),
        (6, 103.),
    ] {
        let pos = pos2(100.5 + columns[letter], y);
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        frame(vec![Event::PointerMoved(pos)]);
        frame(vec![button(true)]);
        assert_eq!(frame(vec![button(false)]).1, Some(letter));
    }
    let typed = frame(vec![Event::Text("abcdef".into())]).2;
    assert_eq!(typed, "Will iabciii");
}

#[test]
fn a_list_that_fits_has_no_scroll_bar() {
    let mut hands = Hands::new();
    let rect = at(100., 100., 300., 200.);
    let id = |content: f32| Id::new(content.to_bits());
    let mut barred = |content: f32| {
        hands.frame(vec![], |ui: &Ui| {
            Scroll::default().update(ui, id(content), rect, content, U);
        });
        hands.ctx.read_response(id(content).with("bar")).is_some()
    };
    assert!(barred(300.));
    assert!(!barred(200.));
    // Heights worked out twice may differ by a rounding.
    assert!(!barred(200.0001));
}

#[test]
fn the_wheel_turns_the_column_under_it_then_the_whole() {
    let mut hands = Hands::new();
    let whole = at(100., 100., 300., 210.);
    let column = at(100., 100., 80., 200.);
    let mut states = [Scroll::default(); 2];
    let turn = |hands: &mut Hands, states: &mut [Scroll; 2], x: f32, y: f32, tall: f32| {
        let wheel = Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0., -40.),
            modifiers: Modifiers::NONE,
        };
        for events in [vec![Event::PointerMoved(pos2(x, y)), wheel], vec![], vec![]] {
            hands.frame(events, |ui: &Ui| {
                states[0].leaning(ui, Id::new("column"), column, tall, U, 0.2);
                states[1].across(ui, Id::new("whole"), whole, 600., U);
            });
        }
        states.map(|s| s.offset() > 0.)
    };
    // At the top of the column, its place is further to the right.
    assert_eq!(
        turn(&mut hands, &mut states, 105., 105., 400.),
        [false, true]
    );
    states = Default::default();
    assert_eq!(
        turn(&mut hands, &mut states, 215., 105., 400.),
        [true, false]
    );
    states = Default::default();
    assert_eq!(
        turn(&mut hands, &mut states, 215., 105., 150.),
        [false, true]
    );
}

#[test]
fn a_held_button_pulls_the_content_and_clicks_nothing() {
    let mut hands = Hands::new();
    let (view, row) = (at(100., 100., 300., 200.), Id::new("row"));
    let (mut scroll, mut clicks, mut v) = (Scroll::default(), 0, 0.5);
    let mut run = |ui: &Ui| {
        let button = Button::new("Row", Kind::Normal);
        clicks += usize::from(button.show(ui, row, at(100., 100., 200., 100.), U).clicked);
        let slider = at(100., 210., 236., 24.);
        Slider::new("", 0., 1., 0.01).bare(ui, Id::new("slider"), slider, U, &mut v);
        scroll.update(ui, Id::new("pulled"), view, 2000., U);
        (scroll.offset(), clicks, v)
    };
    let mut pull = |hands: &mut Hands, from: egui::Pos2, by: f32| {
        let events = hands.point(from);
        hands.frame(events, &mut run);
        let events = hands.button(true, PointerButton::Primary);
        hands.frame(events, &mut run);
        for step in 1..=10 {
            let events = hands.point(from + vec2(0., by * step as f32 * 0.1));
            hands.frame(events, &mut run);
        }
        let held = hands.frame(vec![], &mut run);
        let events = hands.button(false, PointerButton::Primary);
        hands.frame(events, &mut run);
        for _ in 0..100 {
            hands.frame(vec![], &mut run);
        }
        (held, hands.frame(vec![], &mut run))
    };
    let (held, after) = pull(&mut hands, pos2(150., 180.), -60.);
    assert!((50. ..=60.).contains(&held.0), "{held:?}");
    assert!(after.0 > held.0 + 5., "it goes on for a while {after:?}");
    assert_eq!(after.1, 0);
    // A slider keeps its own gesture.
    let (_, slid) = pull(&mut hands, pos2(200., 222.), -60.);
    assert_eq!(slid.0, after.0);
    // From elsewhere, nothing moves.
    let (_, out) = pull(&mut hands, pos2(600., 180.), -60.);
    assert_eq!(out.0, after.0);
}

#[test]
fn a_column_keeps_its_place_when_the_window_changes_size() {
    let mut hands = Hands::new();
    let mut scroll = Scroll::default();
    let mut at_unit = |u: f32, to: Option<f32>| {
        hands.frame(vec![], |ui: &Ui| {
            if let Some(to) = to {
                scroll.set(to);
            }
            let rect = at(0., 0., 30. * u, 20. * u);
            scroll.update(ui, Id::new("sized"), rect, 200. * u, u);
            scroll.offset()
        })
    };
    at_unit(10., None);
    assert_eq!(at_unit(10., Some(500.)), 500.);
    assert_eq!(at_unit(7., None), 350.);
    assert_eq!(at_unit(10., None), 500.);
}

#[test]
fn a_searched_list_shows_what_matches() {
    let mut hands = Hands::new();
    let mut v = 0;
    let screen = Id::new("screen");
    let mut run = |ui: &Ui| {
        let closed = escape(ui.ctx(), screen);
        let rect = at(100., 100., 200., 36.);
        let list = Select::new(&NAMES).search("Search", "Nothing");
        list.show(ui, Id::new("searched"), rect, U, &mut v);
        (v, closed)
    };
    hands.click(pos2(200., 118.), &mut run);
    hands.frame(vec![], &mut run);
    hands.frame(vec![], &mut run);
    hands.text("t", &mut run);
    hands.text("AR", &mut run);
    hands.key(Key::Backspace, &mut run);
    hands.key(Key::Backspace, &mut run);
    hands.key(Key::Backspace, &mut run);
    hands.text("ar", &mut run);
    // Artist, Stars.
    hands.key(Key::ArrowDown, &mut run);
    assert_eq!(hands.key(Key::Enter, &mut run).0, 3);
    // The search starts again each time, and Escape clears it first.
    hands.time += 1.;
    hands.click(pos2(200., 118.), &mut run);
    hands.frame(vec![], &mut run);
    hands.frame(vec![], &mut run);
    hands.text("zz", &mut run);
    assert_eq!(hands.key(Key::Enter, &mut run).0, 3);
    assert!(!hands.key(Key::Escape, &mut run).1);
    assert!(Select::is_open(&hands.ctx));
    hands.frame(vec![], &mut run);
    assert!(!hands.key(Key::Escape, &mut run).1);
    hands.frame(vec![], &mut run);
    hands.frame(vec![], &mut run);
    assert!(!Select::is_open(&hands.ctx));
    assert!(hands.key(Key::Escape, &mut run).1);
}

#[test]
fn a_bubble_closes_with_escape_or_a_press_elsewhere() {
    let anchor = Rect::from_min_size(pos2(100., 100.), vec2(80., 30.));
    let shown = |ui: &egui::Ui| {
        let mut place = Rect::NOTHING;
        let close = Bubble::show(
            ui.ctx(),
            Id::new("bubble"),
            anchor,
            vec2(300., 120.),
            10.,
            |_, rect| place = rect,
        );
        (close, place)
    };
    let mut hands = Hands::new();
    let (close, place) = hands.frame(vec![], shown);
    assert!(!close && place.top() > anchor.bottom());
    let press = |hands: &mut Hands, at| {
        let events = hands.point(at);
        hands.frame(events, shown);
        let events = hands.button(true, egui::PointerButton::Primary);
        let close = hands.frame(events, shown).0;
        let events = hands.button(false, egui::PointerButton::Primary);
        hands.frame(events, shown);
        close
    };
    assert!(!press(&mut hands, place.center()));
    assert!(!press(&mut hands, anchor.center()));
    assert!(press(&mut hands, pos2(900., 600.)));
    assert!(hands.key(Key::Escape, shown).0);
}

#[test]
fn a_length_is_shown_and_typed_in_minutes() {
    let format = Format {
        min: 0.,
        max: 600.,
        decimals: 0,
        suffix: "",
        clock: true,
    };
    assert_eq!(format.show(95.), "1:35");
    for (text, value) in [("1:30", 90.), ("90", 90.), (":45", 45.), ("99:00", 600.)] {
        assert_eq!(format.parse(text), Some(value), "{text}");
    }
    assert_eq!(format.parse("soon"), None);
}
