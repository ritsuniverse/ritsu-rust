use super::*;
use crate::{mods, profiles::Play, Stats};

const DAY: u64 = 86_400;
/// Of the tests: the hundredth day, at noon.
const TODAY: u64 = 100;

fn play(day: u64, map: &str, pp: f64) -> Play {
    Play {
        map: map.into(),
        title: format!("Artist - {map} [Hard]"),
        score: 1000,
        accuracy: 97.,
        pp: Some(pp),
        unix_seconds: day * DAY + 3600,
        ..Default::default()
    }
}
fn report(plays: Vec<Play>) -> Report {
    known(plays, &HashMap::new())
}
fn known(plays: Vec<Play>, maps: &HashMap<String, Map>) -> Report {
    let book = Book {
        plays,
        ..Default::default()
    };
    Report::new(&Input {
        book: &book,
        mode: Ruleset::Osu,
        native: &[],
        maps,
        now: TODAY * DAY + DAY / 2,
        zone: 0,
    })
}
/// Many beatmaps, from the first day of the profile.
fn many() -> Vec<Play> {
    (0..30)
        .map(|n| play(10 + n, &format!("m{n}"), 50. + n as f64))
        .collect()
}

#[test]
fn the_total_is_the_one_of_the_book() {
    let mut plays = many();
    plays.push(play(60, "m3", 200.));
    plays[4].excluded = true;
    let book = Book {
        plays: plays.clone(),
        ..Default::default()
    };
    let (summary, report) = (book.summary(), report(plays));
    assert!((summary.pp - report.pp).abs() < 1e-6);
    assert!((summary.accuracy - report.accuracy).abs() < 1e-6);
    let best: Vec<_> = report
        .best
        .iter()
        .map(|&i| report.entries[i].play)
        .collect();
    assert_eq!(best, summary.best);
    assert_eq!(report.without_pp.len(), 1);
    assert_eq!(report.entries.last().unwrap().play, 30);
}
#[test]
fn a_play_brings_what_it_adds_to_the_total() {
    let r = report(vec![
        play(1, "a", 100.),
        play(2, "a", 80.),
        play(3, "a", 120.),
    ]);
    let gains: Vec<_> = r.entries.iter().map(|e| e.gain).collect();
    assert!(gains[0] > 100. && gains[1] == 0. && (gains[2] - 20.).abs() < 1e-9);
    assert_eq!(r.most, [(2, 3)]);
}
#[test]
fn news_only_tell_the_last_of_a_kind() {
    let mut plays = many();
    plays.push(play(95, "m0", 300.));
    plays.push(play(96, "m0", 320.));
    let r = report(plays);
    let news = r.news(Period::Month);
    let tops: Vec<_> = news
        .iter()
        .filter(|e| matches!(e.news, News::Top { .. }))
        .collect();
    assert_eq!(tops.len(), 1);
    assert_eq!(tops[0].day, 96);
    assert!(matches!(tops[0].news, News::Top { place: 1, gain } if gain > 15.));
    let all = r.news(Period::All);
    assert!(all.iter().any(|e| e.news == News::Milestone(1000)));
    assert!(all
        .iter()
        .any(|e| matches!(e.news, News::Mastery { key: 0, tier: 2 })));
}
#[test]
fn a_harder_s_is_news_once_the_profile_has_a_past() {
    let mut plays = many();
    plays.push(play(97, "hard", 10.));
    let mut maps: HashMap<_, _> = plays
        .iter()
        .map(|p| {
            (
                p.map.clone(),
                Map {
                    ms: 60_000.,
                    stars: Some(4.),
                },
            )
        })
        .collect();
    maps.get_mut("hard").unwrap().stars = Some(6.);
    let r = known(plays, &maps);
    let found: Vec<_> = r
        .events
        .iter()
        .filter(|e| matches!(e.news, News::Hardest(_)))
        .collect();
    assert_eq!((found.len(), found[0].news), (1, News::Hardest(6.)));
    assert_eq!((r.seconds, r.untimed), (31. * 60., 0));
}
#[test]
fn a_change_compares_with_the_start_or_the_period_before() {
    let mut plays = many();
    plays.push(play(60, "old", 1.));
    plays.push(play(61, "old", 1.));
    plays.push(play(99, "new", 400.));
    let r = report(plays);
    assert!(matches!(r.change(Metric::Pp, Period::Week), Change::By(pp) if pp > 300.));
    assert!(matches!(r.change(Metric::Rank, Period::Week), Change::By(up) if up > 0.));
    // The month before had plays, and this one a single play.
    assert_eq!(r.value(Metric::Plays, Period::Month), Some(1.));
    assert!(matches!(r.change(Metric::Plays, Period::Month), Change::By(n) if n < 0.));
    assert_eq!(r.change(Metric::Plays, Period::Quarter), Change::Unknown);
    assert_eq!(r.change(Metric::Accuracy, Period::All), Change::Unknown);
    assert_eq!(
        report(many()).change(Metric::Pp, Period::Week),
        Change::None
    );
}
#[test]
fn a_curve_keeps_the_last_value_on_quiet_days() {
    let r = report(vec![play(90, "a", 100.), play(95, "b", 100.)]);
    let curve = r.curve(Metric::Pp, Period::All);
    assert_eq!((curve.len(), curve[0].0, curve[10].0), (11, 90, 100));
    assert_eq!(curve[1].1, curve[0].1);
    assert_eq!(curve[10].1, r.pp);
    assert!(r
        .curve(Metric::Rank, Period::Week)
        .iter()
        .all(|p| p.1 >= 1.));
    assert_eq!(r.between(90, 95).0, 1);
    assert!(report(vec![]).curve(Metric::Pp, Period::All).is_empty());
}
#[test]
fn goals_name_a_combo_a_badge_and_a_total() {
    let mut plays = many();
    plays[29].misses = 3;
    let goals = report(plays).goals();
    assert!(matches!(goals[0], Goal::Combo { entry: 29, gain } if gain >= 1.));
    assert!(matches!(
        goals[1],
        Goal::Badge {
            key: 0,
            plays: 30,
            tier: 3
        }
    ));
    let Goal::Total { pp, rank } = goals[2] else {
        panic!("{goals:?}")
    };
    assert!(pp % 250 == 0 && rank.is_some());
    assert!(report(vec![]).goals().is_empty());
}
#[test]
fn grades_keep_the_best_of_each_beatmap_with_hidden_apart() {
    let mut plays = vec![play(1, "a", 1.), play(2, "a", 1.), play(3, "b", 1.)];
    plays[0].misses = 1;
    plays[1].mods = mods::HD;
    plays[2].accuracy = 100.;
    let r = report(plays);
    let named: Vec<_> = (0..12)
        .filter(|&i| r.grades[i] > 0)
        .map(|i| GRADES[i])
        .collect();
    assert_eq!(named, ["SS", "SH"]);
}
#[test]
fn judgements_and_streak() {
    let mut plays = vec![play(98, "a", 1.), play(99, "b", 1.), play(80, "c", 1.)];
    plays[0].stats = Some(Stats {
        n300: 3,
        misses: 1,
        ..Default::default()
    });
    let r = report(plays);
    assert_eq!(r.judged, Some(75.));
    // Nothing yet today: the streak still holds.
    assert_eq!((r.streak(), report(vec![]).streak()), (2, 0));
}
#[test]
fn the_other_modes_bring_their_own_grades_and_fails() {
    let mut plays = vec![play(1, "a", 10.), play(2, "b", 20.)];
    plays[1].mods = 0;
    let book = Book {
        plays,
        ..Default::default()
    };
    let native = [
        Native {
            mods: vec!["HR".into()],
            grade: "S",
            failed: false,
        },
        Native {
            grade: "F",
            failed: true,
            ..Default::default()
        },
    ];
    let r = Report::new(&Input {
        book: &book,
        mode: Ruleset::Taiko,
        native: &native,
        maps: &HashMap::new(),
        now: TODAY * DAY,
        zone: 0,
    });
    assert_eq!((r.best.len(), r.entries[1].pp), (1, None));
    assert_eq!((r.mastery[2], r.mastery[0]), (1, 0));
    assert_eq!(r.grades[11], 1);
}

#[test]
fn ranking_rules_never_override_explicit_exclusions() {
    let mut book: Book = serde_json::from_str("{}").unwrap();
    let mut play = Play {
        score: 1,
        pp: Some(31.),
        ..Default::default()
    };
    assert!(book.eligible(&play));
    book.ranked_only = true;
    assert_eq!(book.pp_reason(&play), Some("Unknown map status"));
    play.map_status = Some(2);
    let mut config = crate::profiles::PlayConfig::standard(0);
    config.toggle("MR");
    play.config = Some(config);
    assert_eq!(book.pp_reason(&play), Some("Unranked mods"));
    book.ignore_unranked_mods = true;
    assert!(book.eligible(&play));
    play.excluded = true;
    assert_eq!(book.pp_reason(&play), Some("Play excluded"));
    play.excluded = false;
    play.map_status = Some(-4);
    book.ranked_only = false;
    book.exclude_modified = true;
    assert_eq!(book.pp_reason(&play), Some("Locally modified map"));
}
