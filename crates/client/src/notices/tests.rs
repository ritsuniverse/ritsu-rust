use super::*;
use ritsu_contracts::catalogue::Source;

fn message(text: &str) -> About {
    About::Message(text.into())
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
fn downloaded(id: u64, title: &str) -> About {
    About::Ready {
        sets: vec![(set(id, title).set_id(), title.into())],
        downloaded: true,
        into: None,
    }
}
fn failed(id: u64, title: &str) -> About {
    About::Failed {
        sets: vec![set(id, title)],
        reason: "HTTP 500".into(),
    }
}
/// Frames up to this time: a longer pause between two is another screen.
fn until(notices: &mut Notices, time: f64) {
    let mut now = notices.last.unwrap_or(0.);
    while now < time {
        now = (now + 0.1).min(time);
        notices.update(now, false, false);
    }
}
/// Titles of the cards in the corner that are not leaving.
fn corner(notices: &Notices) -> Vec<String> {
    let staying = notices.toasts.iter().filter(|t| !t.leaving);
    staying
        .map(|toast| match &toast.card {
            Card::Said(text) => text.clone(),
            Card::Notice(id) => match &notices.list.iter().find(|n| n.id == *id).unwrap().about {
                About::Message(text) | About::Problem(text) => text.clone(),
                other => format!("{other:?}"),
            },
        })
        .collect()
}

#[test]
fn the_newest_comes_first_and_a_repeated_message_shows_once() {
    let mut notices = Notices::default();
    for i in 0..60 {
        notices.add(message(&i.to_string()), false);
    }
    notices.add(message("57"), false);
    assert_eq!(notices.list().len(), KEPT);
    assert_eq!(notices.list()[0].about, message("57"));
    assert_eq!(notices.list()[1].about, message("59"));
    assert_eq!(
        notices
            .list()
            .iter()
            .filter(|n| n.about == message("57"))
            .count(),
        1
    );
    notices.add(message("  "), false);
    assert_eq!(notices.list()[0].about, message("57"));
}

#[test]
fn closing_the_list_marks_everything_read_and_quiet_ones_already_are() {
    let mut notices = Notices::default();
    notices.add(message("a"), false);
    notices.add(message("Settings saved"), true);
    assert_eq!(notices.unread(), 1);
    assert_eq!(corner(&notices), ["a"]);
    notices.read();
    assert_eq!(notices.unread(), 0);
    assert_eq!(notices.list().len(), 2);
}

#[test]
fn finished_downloads_share_one_notice_until_it_is_read() {
    let mut notices = Notices::default();
    notices.add(downloaded(1, "One"), false);
    assert_eq!(
        follow(&notices.list()[0].about),
        Some(Follow::Play("download-1".into()))
    );
    notices.add(downloaded(2, "Two"), false);
    assert_eq!(notices.list().len(), 1);
    assert_eq!(
        follow(&notices.list()[0].about),
        Some(Follow::Show("download-1".into()))
    );
    notices.read();
    notices.add(downloaded(3, "Three"), false);
    assert_eq!(notices.list().len(), 2);
    assert_eq!(corner(&notices).len(), 2);
}

#[test]
fn failures_ask_for_one_answer_and_survive_clear() {
    let mut notices = Notices::default();
    notices.add(message("a"), false);
    notices.add(failed(1, "One"), false);
    notices.read();
    notices.add(failed(2, "Two"), false);
    notices.clear();
    assert_eq!(notices.list().len(), 1);
    let id = notices.list()[0].id;
    assert!(notices.list()[0].todo());
    assert_eq!(
        notices.follow(id),
        Some(Follow::Retry(vec![set(1, "One"), set(2, "Two")]))
    );
    assert!(notices.list().is_empty());
    assert!(corner(&notices).is_empty());
}

#[test]
fn cards_leave_after_five_seconds_or_twelve_when_there_is_something_to_do() {
    let mut notices = Notices::default();
    notices.update(0., false, false);
    notices.add(message("a"), false);
    notices.add(failed(1, "One"), false);
    until(&mut notices, 4.9);
    assert_eq!(notices.toasts.iter().filter(|t| !t.leaving).count(), 2);
    until(&mut notices, 5.1);
    assert_eq!(notices.toasts.iter().filter(|t| !t.leaving).count(), 1);
    until(&mut notices, 5.5);
    assert_eq!(notices.toasts.len(), 1);
    until(&mut notices, 12.1);
    until(&mut notices, 12.5);
    assert!(notices.toasts.is_empty());
    assert_eq!(notices.list().len(), 2);
}

#[test]
fn a_card_waits_while_another_screen_hides_it() {
    let mut notices = Notices::default();
    notices.update(0., false, false);
    notices.add(message("a"), false);
    notices.update(300., false, false);
    assert_eq!(corner(&notices), ["a"]);
}

#[test]
fn a_card_stays_under_the_pointer() {
    let mut notices = Notices::default();
    notices.update(0., false, false);
    notices.say("Top bar hidden".into());
    notices.hovered = Some(Card::Said("Top bar hidden".into()));
    until(&mut notices, 60.);
    assert_eq!(corner(&notices), ["Top bar hidden"]);
    notices.hovered = None;
    until(&mut notices, 65.1);
    assert!(corner(&notices).is_empty());
    assert!(notices.list().is_empty());
}

#[test]
fn three_cards_at_most_and_none_while_the_list_is_open() {
    let mut notices = Notices::default();
    for text in ["a", "b", "c", "d"] {
        notices.add(message(text), false);
    }
    assert_eq!(corner(&notices), ["d", "c", "b"]);
    notices.update(1., false, true);
    assert!(corner(&notices).is_empty());
    notices.add(message("e"), false);
    notices.update(1.1, false, true);
    assert!(corner(&notices).is_empty());
    assert_eq!(notices.list().len(), 5);
}

#[test]
fn a_play_is_never_disturbed_and_the_last_three_come_after_it() {
    let mut notices = Notices::default();
    notices.update(0., false, false);
    notices.add(message("before"), false);
    notices.update(1., true, false);
    assert!(corner(&notices).is_empty());
    for text in ["a", "b", "c"] {
        notices.add(message(text), false);
    }
    notices.update(90., true, false);
    assert!(corner(&notices).is_empty());
    notices.update(100., false, false);
    notices.update(100.5, false, false);
    assert!(corner(&notices).is_empty());
    notices.update(100.7, false, false);
    assert_eq!(corner(&notices), ["c", "b", "a"]);
}

#[test]
fn an_advice_on_the_offset_waits_until_it_is_followed() {
    let mut notices = Notices::default();
    let advice = |ms| About::Offset(Advice { ms, offset: ms });
    notices.add(advice(-5), false);
    notices.add(advice(-6), false);
    assert_eq!(notices.list().len(), 1);
    notices.clear();
    notices.offset_is(0);
    assert_eq!(notices.list()[0].about, advice(-6));
    assert_eq!(follow(&advice(-6)), Some(Follow::Offset(-6)));
    // Set by hand in the settings.
    notices.offset_is(-6);
    assert!(notices.list().is_empty());
    assert_eq!([signed(-6), signed(0), signed(6)], ["−6", "0", "+6"]);
}

#[test]
fn downloads_say_their_collection_while_they_share_one() {
    let into = |id, name: Option<&str>| {
        let About::Ready { sets, .. } = downloaded(id, "Song") else {
            unreachable!()
        };
        About::Ready {
            sets,
            downloaded: true,
            into: name.map(Into::into),
        }
    };
    let mut notices = Notices::default();
    let named = |notices: &Notices| match &notices.list()[0].about {
        About::Ready { into, .. } => into.clone(),
        other => panic!("{other:?}"),
    };
    notices.add(into(1, Some("Streams")), false);
    notices.add(into(2, Some("Streams")), false);
    assert_eq!(named(&notices).as_deref(), Some("Streams"));
    notices.add(into(3, None), false);
    assert_eq!(named(&notices), None);
}

#[test]
fn the_requests_of_the_chat_share_one_notice_that_follows_them() {
    let ask = |all: &[(&str, &str)]| {
        let all = all.iter().map(|(a, b)| (a.to_string(), b.to_string()));
        all.collect::<Vec<_>>()
    };
    let mut notices = Notices::default();
    notices.requests(vec![], false, false);
    assert!(notices.list().is_empty());
    let first = ask(&[("Mira", "Glass Harbor")]);
    notices.requests(first.clone(), true, false);
    notices.requests(first.clone(), false, false);
    assert_eq!(corner(&notices), [format!("{:?}", About::Requests(first))]);
    let two = ask(&[("Mira", "Glass Harbor"), ("Leo", "Night")]);
    notices.requests(two.clone(), true, false);
    assert_eq!(notices.list().len(), 1);
    assert_eq!(notices.list()[0].about, About::Requests(two.clone()));
    assert!(notices.list()[0].new);
    assert_eq!(follow(&About::Requests(two)), Some(Follow::Queue));
    // Answered from the queue.
    notices.requests(vec![], false, true);
    assert!(notices.list().is_empty() && corner(&notices).is_empty());
}
