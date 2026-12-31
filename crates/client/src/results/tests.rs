use super::{modern::Pane, timeline};
use crate::{
    Client,
    song_select::tests::{fixture_map, select_view},
};
use egui::{Context, Event, Id, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use ritsu_contracts::{
    Action, MapInfo, ResultReport, Screen, Settings, Stats, View,
    run::{Click, Event as Slip, Kind, Moment, Past, Results, Review, Run, Shape, Share, Under},
    simulation::{Change, Limits, Part, Simulation},
    song_select::{Insight, Score, Skill, Song},
};
use ritsu_framework::ui::{Painted, motion};
use std::sync::Arc;

fn slip(ms: f64, kind: Kind, grade: u32, object: usize) -> Slip {
    Slip {
        ms,
        kind,
        grade,
        object,
        cursor: [210., 180.],
        offset_ms: -42.,
        combo: 312,
    }
}

fn review() -> Review {
    let shape = |i: usize| Shape {
        start: i as f64 * 1000.,
        end: i as f64 * 1000. + 400.,
        pos: [100. + (i % 7) as f32 * 50., 200.],
        path: vec![[100. + (i % 7) as f32 * 50., 200.], [220., 100.]].into(),
        number: 1 + i % 9,
        spinner: false,
    };
    let moment = |i: usize| Moment {
        ms: i as f64 * 1000.,
        score: i as u64 * 5000,
        combo: (i as u32 * 7) % 400,
        accuracy: 97. + (i % 3) as f32,
        health: 0.8,
        pp: i as f32,
    };
    Review {
        length_ms: 180_000.,
        rate: 1.,
        radius: 32.,
        windows: [40., 90., 140.],
        events: vec![
            slip(20_000., Kind::Outside, 0, 20),
            slip(21_000., Kind::HitLate, 100, 21),
            slip(60_000., Kind::NoClick, 0, 60),
            slip(90_000., Kind::Left, 0, 90),
            slip(120_000., Kind::HitEarly, 50, 120),
            slip(150_000., Kind::Outside, 0, 150),
        ],
        moments: (0..180).map(moment).collect(),
        hits: (0..170)
            .map(|i| (f64::from(i) * 1000., f64::from(i % 9) - 6.))
            .collect(),
        clicks: vec![
            Click {
                at: [0.2, -0.3],
                grade: 300,
            },
            Click {
                at: [1.4, 0.3],
                grade: 0,
            },
        ],
        shapes: (0..180).map(shape).collect(),
        cursor: (0..1800)
            .map(|i| (f64::from(i) * 100., [250., 190.]))
            .collect(),
        breaks: vec![(70_000., 78_000.)],
        shares: [Skill::Aim, Skill::Speed, Skill::Reading, Skill::Accuracy]
            .map(|skill| Share {
                skill,
                got: 60.,
                most: 95.,
            })
            .into(),
        full_combo_pp: Some(268.),
    }
}

struct Player {
    ctx: Context,
    client: Client,
    settings: Settings,
    map: MapInfo,
    stats: Stats,
    can_replay: bool,
    replay: bool,
    failed: bool,
    size: egui::Vec2,
    time: f64,
    texts: Vec<Painted>,
    sim: Option<Simulation>,
    listed: bool,
    change: Option<Change>,
}

impl Player {
    fn new() -> Self {
        let own = Score {
            player: "Nathan".into(),
            own: true,
            points: 878_877,
            accuracy: 96.2,
            combo: 800,
            misses: 6,
            pp: Some(230.),
            grade: "A",
            ..Default::default()
        };
        let song = Song {
            insight: Some(Arc::new(Insight {
                curve: vec![0.4; 160],
                plain_curve: vec![0.3; 160],
                pp: Some([200., 250., 280., 320.]),
                ..Default::default()
            })),
            scores: vec![own].into(),
            ends: None,
        };
        let mut client = Client::default();
        client.set_run(Run {
            player: "Nathan".into(),
            song,
            past: vec![
                Past {
                    at: 1.,
                    score: 700_000,
                    accuracy: 95.,
                    combo: 500,
                    misses: 4,
                    pp: Some(210.),
                },
                Past {
                    at: 0.4,
                    score: 200_000,
                    accuracy: 90.,
                    combo: 90,
                    misses: 9,
                    pp: None,
                },
            ],
            ..Default::default()
        });
        client.set_review(Some(Arc::new(review())));
        client.scores.report = Some(ResultReport {
            pp: Some(241.),
            pp_delta: 2.4,
            best: false,
            rank: 2,
            attempts: 2,
            previous_best: 878_877,
        });
        Self {
            ctx: Context::default(),
            client,
            settings: Settings::default(),
            map: MapInfo {
                title: "Ridge Line".into(),
                artist: "Halvard Moe".into(),
                version: "Insane".into(),
                creator: "gneiss".into(),
                duration_ms: 180_000.,
                ..fixture_map()
            },
            stats: Stats {
                score: 750_697,
                max_combo: 612,
                n300: 800,
                n100: 31,
                n50: 2,
                misses: 4,
                possible: 1000,
                earned: 966,
                tail_hits: 85,
                tail_misses: 5,
                ..Default::default()
            },
            can_replay: true,
            replay: false,
            failed: false,
            size: vec2(1920., 1080.),
            time: 0.,
            texts: vec![],
            sim: None,
            listed: false,
            change: None,
        }
    }
    fn frame(&mut self, events: Vec<Event>) -> Action {
        self.time += 0.1;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            focused: true,
            events,
            ..Default::default()
        };
        let maps = [fixture_map(), self.map.clone()];
        let timing: Vec<_> = (0..200)
            .map(|i| (f64::from(i), f64::from(i % 9) - 6.))
            .collect();
        let mut action = Action::None;
        let _ = self.ctx.run(input, |ctx| {
            motion::set_reduced(ctx, true);
            let view = View {
                screen: Screen::Results,
                can_replay: self.can_replay,
                replay: self.replay,
                failed: self.failed,
                time_ms: 90_000.,
                timing: &timing,
                windows: [40., 90., 140.],
                ..select_view(&maps, &self.settings, &self.stats)
            };
            if let Some(sim) = &self.sim {
                let view = View {
                    stats: &sim.stats,
                    config: &sim.config,
                    timing: &[],
                    ..view
                };
                let done = self.client.simulation(ctx, &view, sim, &mut self.listed);
                (action, self.change) = done;
                return;
            }
            self.client.results_screen(ctx, &view, &mut action);
        });
        self.texts = ritsu_framework::ui::painted(&self.ctx);
        action
    }
    fn settle(&mut self) {
        for _ in 0..3 {
            self.frame(vec![]);
        }
    }
    fn button(&mut self, at: Pos2, pressed: bool) -> Action {
        self.frame(vec![Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }])
    }
    fn click_at(&mut self, at: Pos2) -> Action {
        self.frame(vec![Event::PointerMoved(at)]);
        self.button(at, true);
        self.button(at, false)
    }
    fn click(&mut self, id: Id) -> Action {
        self.settle();
        let found = self.ctx.read_response(id);
        let at = found.unwrap_or_else(|| panic!("{id:?}")).rect.center();
        self.click_at(at)
    }
    fn press(&mut self, key: Key) -> Action {
        self.frame(vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }])
    }
    fn says(&self, text: &str) -> bool {
        self.texts.iter().any(|t| t.text.contains(text))
    }
    fn all(&self) -> Vec<&str> {
        self.texts.iter().map(|t| t.text.as_str()).collect()
    }
}

fn foot(name: &'static str) -> Id {
    Id::new("results-foot").with(name)
}

#[test]
fn the_play_is_compared_with_my_best_or_my_last_attempt() {
    let mut p = Player::new();
    p.settle();
    for text in [
        "Ridge Line",
        "750,697",
        "−128,180 points",
        "Against your best",
        "612x",
        "268 with a full combo",
        "#2",
        "A",
        "S without the 4 misses",
        "85",
        "of 90",
    ] {
        assert!(p.says(text), "{text} in {:?}", p.all());
    }
    let shown = p.texts.iter().find(|t| t.text == "750,697").unwrap();
    assert!(shown.rect.left() > 0.);
    // The attempt that was stopped is not compared.
    p.settings.play.last_attempt = true;
    p.settle();
    assert!(p.says("+50,697 points") && p.says("Against your last attempt"));
    assert!(p.says("+112x"));
    let run = Run {
        past: vec![],
        ..(*p.client.run).clone()
    };
    p.client.set_run(run);
    p.settle();
    assert!(p.says("No earlier attempt"));
}

#[test]
fn pauses_take_a_part_of_the_pp_only_when_asked() {
    let mut p = Player::new();
    let run = Run {
        pauses: 2,
        ..(*p.client.run).clone()
    };
    p.client.set_run(run);
    p.settle();
    assert!(p.says("241") && !p.says("for 2 pauses"));
    p.settings.play.pause_penalty = true;
    p.settle();
    let text = format!("{:.0}", 241. * p.settings.play.kept(2));
    assert!(p.says(&text) && p.says("for 2 pauses"), "{:?}", p.all());
}

#[test]
fn a_replay_or_a_failure_compares_nothing() {
    let mut p = Player::new();
    p.replay = true;
    p.settle();
    assert!(p.says("Replay") && !p.says("Against your best") && !p.says("#2"));
    // Its own replay keeps what was known.
    let run = Run {
        again: true,
        ..(*p.client.run).clone()
    };
    p.client.set_run(run);
    p.settle();
    assert!(p.says("Against your best") && p.says("#2"));
    p.failed = true;
    p.settle();
    assert!(p.says("Failed at 50%") && p.says("A failed play is always F"));
}

#[test]
fn keys_and_buttons_lead_to_each_part() {
    let mut p = Player::new();
    p.settle();
    assert!(matches!(p.press(Key::F1), Action::Replay));
    assert!(matches!(p.press(Key::F2), Action::ExportReplay(None)));
    let retry = p.ctx.read_response(foot("results.retry")).unwrap().rect;
    let library = p.ctx.read_response(foot("results.library")).unwrap().rect;
    assert!(retry.left() > library.right() && retry.width() > library.width());
    assert!(retry.center().x > p.ctx.screen_rect().width() * 0.9);
    assert!(matches!(p.click(foot("results.retry")), Action::Retry));
    p.press(Key::A);
    assert_eq!(p.client.results.pane, Pane::Analysis);
    assert!(matches!(p.press(Key::S), Action::None));
    assert_eq!(p.client.results.pane, Pane::Scores);
    // Escape closes the panel, then leaves.
    assert!(matches!(p.press(Key::Escape), Action::None));
    assert_eq!(p.client.results.pane, Pane::None);
    assert!(matches!(p.press(Key::Escape), Action::Back));
    p.click(foot("results.library"));
    assert!(p.client.result_collections.open);
    p.can_replay = false;
    p.settle();
    assert!(!matches!(p.press(Key::F1), Action::Replay));
}

#[test]
fn the_queue_offers_its_next_beatmap() {
    let mut p = Player::new();
    p.settle();
    assert!(!p.says("Next beatmap"));
    let run = Run {
        queue: Some((2, "Another".into())),
        ..(*p.client.run).clone()
    };
    p.client.set_run(run);
    p.settle();
    assert!(p.says("Next beatmap"));
    for size in [vec2(800., 600.), vec2(1280., 720.), vec2(2560., 1080.)] {
        p.size = size;
        p.settle();
        let retry = p.ctx.read_response(foot("results.retry")).unwrap().rect;
        let library = p.ctx.read_response(foot("results.library")).unwrap().rect;
        assert!(
            library.right() < retry.left() && retry.right() <= size.x,
            "{size:?}"
        );
    }
    assert!(matches!(p.press(Key::N), Action::Back));
    p.settings.play.next_up = false;
    p.settle();
    assert!(!p.says("Next beatmap"));
}

#[test]
fn a_click_on_a_mistake_watches_it() {
    let mut p = Player::new();
    p.settle();
    let line = Id::new("results-line").with("graph");
    let area = p.ctx.read_response(line).unwrap().rect;
    let x = |ms: f32| area.left() + area.width() * ms / 180_000.;
    // Just beside the mark, two seconds before the note.
    let at = pos2(x(60_000.) + 3., area.center().y);
    let Action::WatchFrom(ms) = p.click_at(at) else {
        panic!()
    };
    assert_eq!(ms, 58_000.);
    let Action::WatchFrom(ms) = p.click_at(pos2(x(100_000.), area.center().y)) else {
        panic!()
    };
    assert!((ms - 100_000.).abs() < 200., "{ms}");
    // A failed play has nothing after its end.
    p.failed = true;
    p.settle();
    let after = p.click_at(pos2(x(150_000.), area.center().y));
    assert!(matches!(after, Action::None));
}

#[test]
fn the_analysis_filters_steps_and_watches() {
    let mut p = Player::new();
    p.press(Key::A);
    p.settle();
    assert!(p.says("All mistakes") && p.says("1 of 4"), "{:?}", p.all());
    p.press(Key::ArrowLeft);
    p.settle();
    assert!(p.says("4 of 4"));
    p.click(Id::new("analysis-said").with("cause").with(Kind::NoClick));
    p.settle();
    assert!(p.says("1 of 1") && p.says("No click. The cursor passed"));
    let Action::WatchFrom(ms) = p.click(Id::new("analysis-list").with("watch")) else {
        panic!()
    };
    assert_eq!(ms, 58_000.);
    p.click(Id::new("analysis-said").with("all"));
    p.settle();
    assert!(p.says("1 of 4"));
}

#[test]
fn a_chip_opens_its_own_mistakes() {
    let mut p = Player::new();
    p.click(Id::new("results-line").with(Kind::Outside));
    assert_eq!(p.client.results.pane, Pane::Analysis);
    assert_eq!(p.client.results.only, Some(Kind::Outside));
}

#[test]
fn without_a_replay_nothing_is_made_up() {
    let mut p = Player::new();
    p.client.set_review(None);
    p.settle();
    assert!(p.says("Reading the replay"));
    p.can_replay = false;
    p.settle();
    assert!(p.says("No replay to look at"));
    p.press(Key::A);
    p.settle();
    assert!(p.says("No replay to look at"));
    // A play without a mistake, and an empty one.
    p.client.set_review(Some(Arc::new(Review {
        events: vec![],
        ..review()
    })));
    p.settle();
    assert!(p.says("Every note was a 300"));
    p.client.set_review(Some(Arc::new(Review::default())));
    p.settle();
}

#[test]
fn texts_stay_on_the_screen_and_apart() {
    let mut p = Player::new();
    let run = Run {
        queue: Some((2, "Another".into())),
        pauses: 1,
        ..(*p.client.run).clone()
    };
    p.client.set_run(run);
    let mut wrong = Vec::new();
    for (language, _) in ritsu_lang::all() {
        ritsu_lang::with(language, || {
            for (width, height) in [
                (1920., 1080.),
                (1280., 720.),
                (1024., 768.),
                (3440., 1440.),
                (800., 600.),
            ] {
                p.size = vec2(width, height);
                for pane in [Pane::None, Pane::Analysis] {
                    for under in [Under::Timeline, Under::Timing] {
                        p.client.results.pane = pane;
                        p.settings.play.under = under;
                        p.settle();
                        let place = format!("{language} {width} {pane:?} {under:?}");
                        wrong.extend(misplaced(&p, &place));
                    }
                }
            }
        });
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_other_layouts_say_the_same_and_stay_on_the_screen() {
    let mut p = Player::new();
    let mut scores = p.client.run.song.scores.to_vec();
    for i in 0..6 {
        scores.push(Score {
            player: format!("A player with a long name {i}").into(),
            points: 500_000 + 90_000 * i,
            accuracy: 95.4,
            combo: 700,
            misses: i as u32,
            grade: "A",
            mods: vec!["HD".into(), "DT".into()],
            ..Default::default()
        });
    }
    let mut run = (*p.client.run).clone();
    run.song.scores = scores.into();
    p.client.set_run(run);
    let mut wrong = Vec::new();
    for (language, _) in ritsu_lang::all() {
        ritsu_lang::with(language, || {
            for results in [Results::Lazer, Results::Stable] {
                for size in [
                    vec2(1920., 1080.),
                    vec2(1280., 720.),
                    vec2(1024., 768.),
                    vec2(1280., 1024.),
                    vec2(3440., 1440.),
                ] {
                    for under in [Under::Timeline, Under::Timing, Under::Nothing] {
                        p.size = size;
                        p.settings.set_results(results);
                        p.settings.play.under = under;
                        p.settle();
                        let place = format!("{language} {results:?} {size:?} {under:?}");
                        wrong.extend(misplaced(&p, &place));
                        for text in ["750,697", "612", "241", "31", "Ridge Line", "#5"] {
                            let digits = text.replace(',', "");
                            let there = p.says(text) || p.says(&digits);
                            assert!(there, "{place}: {text} in {:?}", p.all());
                        }
                    }
                }
            }
        });
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_other_layouts_lead_to_the_same_parts() {
    for results in [Results::Lazer, Results::Stable] {
        let mut p = Player::new();
        p.settings.set_results(results);
        p.click(Id::new("results-ring"));
        assert_eq!(p.client.results.pane, Pane::Analysis);
        p.press(Key::Escape);
        let Action::Favorite(1) = p.click(Id::new("results-heart")) else {
            panic!("{results:?}")
        };
        let Action::Quick(next) = p.click(Id::new("results-against").with(1usize)) else {
            panic!("{results:?}")
        };
        assert!(next.play.last_attempt);
        let line = Id::new("results-line").with("graph");
        assert!(matches!(p.click(line), Action::WatchFrom(_)));
        p.failed = true;
        p.settle();
        assert!(p.says("Failed at 50%"), "{results:?}");
    }
    let mut p = Player::new();
    p.settings.set_results(Results::Lazer);
    p.click(Id::new("results-other").with(0usize));
    assert_eq!(p.client.results.pane, Pane::Scores);
}

#[test]
fn stable_counts_the_whole_combos_from_the_replay() {
    let mut p = Player::new();
    p.settings.set_results(Results::Stable);
    p.settle();
    let (geki, katu) = p.client.review.as_ref().unwrap().whole_combos();
    assert!(geki > 0 && p.says(&format!("{geki}x")) && p.says(&format!("{katu}x")));
    assert!(p.says("Geki") && p.says("00750697"));
    p.client.set_review(None);
    p.settle();
    assert!(!p.says(&format!("{geki}x")) && p.says("-"));
}

/// Every text that leaves the screen or covers another one.
fn misplaced(p: &Player, place: &str) -> Vec<String> {
    let mut found = Vec::new();
    let screen = Rect::from_min_size(Pos2::ZERO, p.size);
    let seen = |t: &&Painted| !t.text.trim().is_empty() && t.clip.intersects(t.rect);
    let texts: Vec<_> = p.texts.iter().filter(seen).collect();
    assert!(texts.len() > 20);
    for (i, a) in texts.iter().enumerate() {
        if !screen.expand(1.).contains_rect(a.rect) {
            found.push(format!("{place}: {:?}", a.text));
        }
        for b in &texts[i + 1..] {
            // Without the air above and below the letters.
            let letters = |t: &Painted| t.rect.shrink2(vec2(0., 0.18 * t.rect.height()));
            let both = letters(a).intersect(letters(b));
            if both.width() > 1.5 && both.height() > 1. {
                found.push(format!("{place}: {:?} over {:?}", a.text, b.text));
            }
        }
    }
    found
}

#[test]
fn every_cause_has_its_words() {
    let review = review();
    for (language, _) in ritsu_lang::all() {
        ritsu_lang::with(language, || {
            for kind in [
                Kind::Outside,
                Kind::Early,
                Kind::Late,
                Kind::NoClick,
                Kind::Locked,
                Kind::Released,
                Kind::Left,
                Kind::Spinner,
                Kind::HitEarly,
                Kind::HitLate,
            ] {
                let (_, name, key) = timeline::cause(kind);
                let text = timeline::words(&slip(0., kind, 0, 3), &review);
                for text in [name, &ritsu_lang::count(key, 2), &text] {
                    assert!(!text.contains("cause.") && !text.contains('{'), "{text}");
                }
            }
        });
    }
}

fn simulated(from: bool) -> Player {
    let mut p = Player::new();
    let mut sim = Simulation {
        limits: Limits {
            objects: 837,
            combo: 1204,
            ticks: 41,
            ends: 90,
        },
        stars: 5.43,
        pp: Some(312.),
        full: Some(355.),
        ..Default::default()
    };
    sim.perfect();
    if from {
        sim.from = Some((p.stats.clone(), Some(241.)));
        sim.set(Part::Misses, 3.);
    }
    p.sim = Some(sim);
    p
}

#[test]
fn a_simulation_is_the_same_screen_with_values_to_change() {
    let mut wrong = Vec::new();
    for from in [false, true] {
        let mut p = simulated(from);
        for (language, _) in ritsu_lang::all() {
            ritsu_lang::with(language, || {
                for results in [Results::Modern, Results::Lazer, Results::Stable] {
                    for (w, h) in [
                        (1920., 1080.),
                        (1280., 720.),
                        (1024., 768.),
                        (3440., 1440.),
                        (800., 600.),
                    ] {
                        p.size = vec2(w, h);
                        p.settings.set_results(results);
                        p.settle();
                        let place = format!("{language} {results:?} {w} {from}");
                        wrong.extend(misplaced(&p, &place));
                        for text in ["Ridge Line", "312", "355"] {
                            assert!(p.says(text), "{place}: {text} in {:?}", p.all());
                        }
                    }
                }
            });
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_numbers_of_a_simulation_are_typed_over() {
    for results in [Results::Modern, Results::Lazer, Results::Stable] {
        for (part, typed, value) in [
            (Part::Accuracy, "97.5", 97.5),
            (Part::Combo, "612", 612.),
            (Part::N300, "700", 700.),
            (Part::N100, "12", 12.),
            (Part::N50, "3", 3.),
            (Part::Misses, "7", 7.),
            // 80 hits of 90 are 10 misses.
            (Part::Ends, "80", 10.),
            (Part::Pp, "300", 300.),
        ] {
            let mut p = simulated(false);
            p.settings.set_results(results);
            let id = Id::new("simulate").with(part);
            p.click(id);
            p.frame(vec![Event::Text(typed.into())]);
            p.press(Key::Enter);
            let asked = Some(Change::Set(part, value));
            assert_eq!(p.change, asked, "{results:?} {part:?}");
        }
        // A right click goes back to the play it started from.
        let mut p = simulated(true);
        p.settings.set_results(results);
        p.settle();
        let id = Id::new("simulate").with(Part::Misses);
        let at = p.ctx.read_response(id).unwrap().rect.center();
        p.frame(vec![Event::PointerMoved(at)]);
        for pressed in [true, false] {
            p.frame(vec![Event::PointerButton {
                pos: at,
                button: PointerButton::Secondary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
        assert_eq!(p.change, Some(Change::Set(Part::Misses, 4.)));
    }
}

#[test]
fn a_replay_says_its_pp() {
    let mut p = Player::new();
    p.replay = true;
    p.settle();
    // The four shares of its review.
    assert!(
        p.says("240") && !p.says("No pp for this play"),
        "{:?}",
        p.all()
    );
}

#[test]
fn a_simulation_says_what_was_asked() {
    let mut p = simulated(true);
    // The list of the mods opens under them. Hidden is the second one.
    p.click(Id::new("simulate-mods"));
    p.settle();
    p.press(Key::ArrowDown);
    p.press(Key::ArrowDown);
    p.press(Key::Enter);
    assert_eq!(p.change, Some(Change::Mod(ritsu_contracts::mods::HD)));
    p.press(Key::Escape);
    p.settle();
    let foot = Id::new("simulate-foot");
    p.click(foot.with("simulate.perfect"));
    assert_eq!(p.change, Some(Change::Perfect));
    p.click(foot.with("simulate.reset"));
    assert_eq!(p.change, Some(Change::Reset));
    // Escape closes the scores first.
    p.click(foot.with("results.scores"));
    assert!(p.listed);
    p.press(Key::Escape);
    assert!(!p.listed && p.change.is_none());
    p.press(Key::Escape);
    assert_eq!(p.change, Some(Change::Close));
    p.click(foot.with("back"));
    assert_eq!(p.change, Some(Change::Close));
}
