use super::*;
use ritsu_contracts::{profiles::PlayConfig, Action, Screen, Stats};
use std::time::Instant;

fn app(root: &Path) -> App {
    let mut app = App::new(root.join(preferences::FIRST), None).unwrap();
    app.init_profiles();
    app
}
/// Until nothing is being read any more.
fn settle(app: &mut App, ctx: &Context, audio: &mut Audio) {
    let start = Instant::now();
    loop {
        let _ = ctx.run(Default::default(), |ctx| app.frame(ctx, audio));
        let page = &app.page;
        if page.ready && page.reader.is_none() && page.others.is_none() && page.job.is_none() {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "still reading");
        thread::sleep(Duration::from_millis(2));
    }
}
fn play(app: &App, map: usize, pp: f64) -> Play {
    Play {
        map: app.lib.ids[map].clone(),
        score: 123,
        accuracy: 97.,
        pp: Some(pp),
        map_status: Some(1),
        unix_seconds: now() - 3600,
        stats: Some(Stats {
            n300: app.lib.maps[map].count as u32,
            score: 123,
            ..Default::default()
        }),
        ..Default::default()
    }
}
fn ask(app: &mut App, ask: Ask, audio: &mut Audio) {
    app.page_ask(ask, audio).unwrap();
}

#[test]
fn a_drained_time_leaves_breaks_out_once() {
    let bytes = b"osu file format v14\n[Events]\n2,0,2000\n2,1500,3000\n2,5500,7000\n[HitObjects]\n64,64,1000,1,0\n64,64,6000,1,0\n";
    assert_eq!(drain(bytes), Some(2500.));
    assert_eq!(drain(b"osu file format v14\n"), None);
}

#[test]
fn the_page_reads_every_profile_of_the_computer() {
    let tmp = tempfile::tempdir().unwrap();
    let mut app = app(tmp.path());
    let other = preferences::create(tmp.path(), "Tablet", None).unwrap();
    let theirs = Book {
        plays: vec![play(&app, 0, 200.)],
        country: "BE".into(),
        ..Default::default()
    };
    crate::atomic(
        &other.join(profiles::HISTORY),
        &serde_json::to_vec(&theirs).unwrap(),
    )
    .unwrap();
    let book = Book {
        plays: vec![play(&app, 0, 50.), play(&app, 1, 70.)],
        ..Default::default()
    };
    app.save_profile_book(book).unwrap();
    app.init_profiles();
    let (ctx, mut audio) = (Context::default(), Audio::default());
    app.command(Action::PlayerProfile, &mut audio).unwrap();
    settle(&mut app, &ctx, &mut audio);
    let report = app.ui.profile_report();
    assert_eq!(report.entries.len(), 2);
    assert!(report.seconds > 0.);
    let cards = app.ui.profile_cards();
    let all: Vec<_> = cards.iter().map(|c| (c.name.as_str(), c.plays)).collect();
    assert_eq!(all, [("Local", 2), ("Tablet", 1)]);
    assert!(cards[1].pp > 0. && cards[1].country == "BE" && cards[1].known);
    // A play that no longer counts changes the total, in the file too.
    let before = report.pp;
    ask(&mut app, Ask::Count(1, Reach::Play, false), &mut audio);
    settle(&mut app, &ctx, &mut audio);
    assert!(app.ui.profile_report().pp < before);
    assert!(profiles::read(&app.lib.dir).unwrap().plays[1].excluded);
}

#[test]
fn profiles_are_ordered_and_renamed_for_good() {
    let tmp = tempfile::tempdir().unwrap();
    let mut app = app(tmp.path());
    let other = preferences::create(tmp.path(), "New", None).unwrap();
    let other = other.file_name().unwrap().to_str().unwrap().to_owned();
    app.init_profiles();
    let mut audio = Audio::default();
    let order = vec![other.clone(), preferences::FIRST.to_owned()];
    ask(&mut app, Ask::Order(order), &mut audio);
    assert_eq!(preferences::profiles(tmp.path())[0].0, other);
    assert!(app
        .page_ask(Ask::Order(vec![other.clone()]), &mut audio)
        .is_err());
    ask(
        &mut app,
        Ask::Rename(other.clone(), " Pen ".into()),
        &mut audio,
    );
    assert_eq!(preferences::profiles(tmp.path())[0].1, "Pen");
    for (id, name) in [(other.as_str(), "local"), ("../escape", "Free")] {
        let refused = Ask::Rename(id.into(), name.into());
        assert!(app.page_ask(refused, &mut audio).is_err(), "{id} {name}");
    }
}

#[test]
fn the_rules_of_a_profile_hold_for_the_mods() {
    use ritsu_contracts::mods::{DT, HD, HR};
    let tmp = tempfile::tempdir().unwrap();
    let mut app = app(tmp.path());
    let mut audio = Audio::default();
    ask(
        &mut app,
        Ask::Create(Kind::Ruled, "HD only".into()),
        &mut audio,
    );
    assert!(app.ui.profile_open() && app.ui.player_name() == "HD only");
    let sheet = Sheet {
        mods: HD,
        ..app.sheet
    };
    ask(&mut app, Ask::Sheet(sheet), &mut audio);
    let chosen = PlayConfig::standard(HD | DT);
    app.command(Action::ApplyMods(chosen), &mut audio).unwrap();
    assert_eq!(app.config.mods, HD);
    // Kept with the profile, and gone with another one.
    let id = app.ui.player_list().0.to_owned();
    let first = LocalAction::Switch(preferences::FIRST.into());
    app.command(Action::Local(first), &mut audio).unwrap();
    app.command(Action::ApplyMods(PlayConfig::standard(HR)), &mut audio)
        .unwrap();
    assert_eq!(app.config.mods, HR);
    app.command(Action::Local(LocalAction::Switch(id)), &mut audio)
        .unwrap();
    assert_eq!((app.sheet.rule, app.sheet.mods), (Rule::Only, HD));
    // In the other modes as well.
    app.switch_mode(Ruleset::Taiko).unwrap();
    app.set_mode_config(HD | HR, 1.).unwrap();
    app.keep_rules();
    assert_eq!(app.mode_bits(), HD);
}

#[test]
fn a_sudden_death_profile_ends_with_its_failed_play() {
    use ritsu_contracts::mods::SD;
    let tmp = tempfile::tempdir().unwrap();
    let mut app = app(tmp.path());
    let (ctx, mut audio) = (Context::default(), Audio::default());
    ask(
        &mut app,
        Ask::Create(Kind::Sudden, "SD Profile 1".into()),
        &mut audio,
    );
    assert_eq!(app.config.mods & SD, SD);
    app.command(Action::ApplyMods(PlayConfig::standard(0)), &mut audio)
        .unwrap();
    assert_eq!(app.config.mods & SD, SD, "it always plays with it");
    let dir = app.lib.dir.clone();
    app.screen = Screen::Paused;
    app.game.health.failed = true;
    app.over = app.is_over();
    assert!(app.over);
    let _ = ctx.run(Default::default(), |ctx| app.frame(ctx, &mut audio));
    assert!(dir.is_dir(), "not before the failed screen is left");
    // There is no other try.
    app.command(Action::Retry, &mut audio).unwrap();
    assert!(app.screen == Screen::Select);
    let _ = ctx.run(Default::default(), |ctx| app.frame(ctx, &mut audio));
    assert_eq!(app.ui.player_list().0, preferences::FIRST);
    let kept = format!("archived-{}", dir.file_name().unwrap().to_str().unwrap());
    assert!(!dir.exists() && tmp.path().join(kept).is_dir());
    assert!(!app.over && !app.is_over());
}

#[test]
fn the_profile_in_use_is_archived_and_the_first_one_never() {
    let tmp = tempfile::tempdir().unwrap();
    let mut app = app(tmp.path());
    let mut audio = Audio::default();
    ask(
        &mut app,
        Ask::Create(Kind::Normal, "Second".into()),
        &mut audio,
    );
    let id = app.ui.player_list().0.to_owned();
    ask(&mut app, Ask::Archive(id), &mut audio);
    assert_eq!(preferences::profiles(tmp.path()).len(), 1);
    let first = Ask::Archive(preferences::FIRST.into());
    assert!(app.page_ask(first, &mut audio).is_err());
}

#[test]
fn working_the_pp_out_again_leaves_the_other_scores_as_they_are() {
    let tmp = tempfile::tempdir().unwrap();
    let mut app = app(tmp.path());
    let mut plays: Vec<_> = (0..4).map(|_| play(&app, 0, 42.)).collect();
    plays[1].stats = None;
    plays[2].map = "wrong".into();
    plays[3].pp_version = Some(PP_VERSION + 1);
    app.save_profile_book(Book {
        plays,
        ..Default::default()
    })
    .unwrap();
    let start = profiles::read(&app.lib.dir).unwrap();
    app.estimate_again().unwrap();
    let preview = app.page.job.take().unwrap().worker.join().unwrap();
    assert_eq!(preview.skipped, 3);
    assert_eq!(profiles::read(&app.lib.dir).unwrap(), start);
    app.keep_estimates(&preview).unwrap();
    let end = profiles::read(&app.lib.dir).unwrap();
    assert_eq!(end.plays[0].pp_version, Some(PP_VERSION));
    assert_eq!(&end.plays[1..], &start.plays[1..]);
    // What changed since then is not overwritten.
    assert!(app.keep_estimates(&preview).is_err());
}

#[test]
fn the_page_is_read_again_after_every_change_of_profile() {
    let tmp = tempfile::tempdir().unwrap();
    let mut app = app(tmp.path());
    let book = Book {
        plays: vec![play(&app, 0, 50.)],
        ..Default::default()
    };
    app.save_profile_book(book).unwrap();
    app.init_profiles();
    let (ctx, mut audio) = (Context::default(), Audio::default());
    app.command(Action::PlayerProfile, &mut audio).unwrap();
    settle(&mut app, &ctx, &mut audio);
    let check = |app: &mut App, audio: &mut Audio, active: &str, count: usize, plays: usize| {
        settle(app, &ctx, audio);
        let cards = app.ui.profile_cards();
        assert_eq!(cards.len(), count, "{active}");
        let one = cards.iter().find(|c| c.name == active).expect("its card");
        assert!(one.known && one.plays == plays, "{one:?}");
        assert_eq!(app.ui.profile_report().entries.len(), plays, "{active}");
        assert!(app.ui.profile_open() && app.ui.player_name() == active);
    };
    for name in ["Two", "Three"] {
        ask(&mut app, Ask::Create(Kind::Normal, name.into()), &mut audio);
    }
    check(&mut app, &mut audio, "Three", 3, 0);
    let id = |app: &App, name: &str| {
        let cards = app.ui.profile_cards().iter();
        cards.clone().find(|c| c.name == name).unwrap().id.clone()
    };
    let (two, three) = (id(&app, "Two"), id(&app, "Three"));
    let go = LocalAction::Switch(preferences::FIRST.into());
    app.command(Action::Local(go), &mut audio).unwrap();
    check(&mut app, &mut audio, "Local", 3, 1);
    // Another one, then the one in use.
    ask(&mut app, Ask::Archive(two), &mut audio);
    check(&mut app, &mut audio, "Local", 2, 1);
    let go = LocalAction::Switch(three.clone());
    app.command(Action::Local(go), &mut audio).unwrap();
    check(&mut app, &mut audio, "Three", 2, 0);
    ask(&mut app, Ask::Archive(three), &mut audio);
    check(&mut app, &mut audio, "Local", 1, 1);
}

/// A linked osu!lazer folder with one difficulty, already read once.
fn linked(root: &Path) -> std::path::PathBuf {
    let folder = root.join("osu");
    let first = root.join(preferences::FIRST);
    let source = crate::demo(&first).unwrap().join("pulse.osu");
    let chart = crate::Chart::load(&source).unwrap();
    std::fs::create_dir_all(folder.join("files")).unwrap();
    let files = folder.join("files").canonicalize().unwrap();
    let (map, song) = ("aa".repeat(32), "bb".repeat(32));
    for (hash, path) in [(&map, source), (&song, chart.audio)] {
        let target = crate::lazer::hashed(&files, hash).unwrap();
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(path, target).unwrap();
    }
    let head = serde_json::json!({"layout": "53+", "hasOffset": false});
    let row = serde_json::json!({"map": map, "audio": song, "hits": [null, null, null, null],
        "artist": "Ritsu", "title": "Linked", "creator": "", "version": "Pulse",
        "count": 16, "duration_ms": 13000});
    let rows = format!("{head}\n{row}\n");
    crate::atomic(
        &crate::lazer::snapshot_path(&first, &files),
        rows.as_bytes(),
    )
    .unwrap();
    crate::atomic(
        &first.join("lazer.txt"),
        folder.to_str().unwrap().as_bytes(),
    )
    .unwrap();
    first
}

#[test]
fn the_page_answers_while_the_linked_library_is_read() {
    // It draws in French, which the tests beside it must not see.
    ritsu_lang::with("en", page_answers_during_a_read);
}

fn page_answers_during_a_read() {
    let tmp = tempfile::tempdir().unwrap();
    let first = linked(tmp.path());
    let mut app = App::new(first.clone(), None).unwrap();
    app.settings.language = "fr".into();
    app.init_profiles();
    let (ctx, mut audio) = (Context::default(), Audio::default());
    assert!(app.link.busy());
    app.command(Action::PlayerProfile, &mut audio).unwrap();
    app.command(Action::Page(Ask::Read(Ruleset::Osu)), &mut audio)
        .unwrap();
    assert!(app.page.reader.is_some(), "the page was never read");
    // This one needs the library: it is done as soon as it is there.
    let create = Ask::Create(Kind::Normal, "Two".into());
    app.command(Action::Page(create), &mut audio).unwrap();
    assert!(app.waiting.is_some());
    let start = Instant::now();
    while app.ui.player_name() != "Two" {
        let _ = ctx.run(Default::default(), |ctx| app.frame(ctx, &mut audio));
        assert!(start.elapsed() < Duration::from_secs(20), "never created");
        thread::sleep(Duration::from_millis(2));
    }
    // It has the same library at once, and the same settings.
    assert!(!app.link.busy() && app.waiting.is_none());
    assert_eq!(&*app.lib.maps[app.selected].title, "Linked");
    assert_eq!(app.settings.language, "fr");
    settle(&mut app, &ctx, &mut audio);
    assert_eq!(app.ui.profile_cards().len(), 2);
    let id = app.ui.player_list().0.to_owned();
    app.command(Action::Page(Ask::Archive(id)), &mut audio)
        .unwrap();
    settle(&mut app, &ctx, &mut audio);
    let cards = app.ui.profile_cards();
    assert!(cards.len() == 1 && cards[0].known && cards[0].name == "Local");
    assert_eq!(app.lib.dir, first);
}

#[test]
fn the_guides_go_on_with_another_profile() {
    let tmp = tempfile::tempdir().unwrap();
    let mut app = app(tmp.path());
    let file = tmp.path().join("guides.json");
    std::fs::write(&file, b"[\"home\"]").unwrap();
    app.start_guides(file);
    let mut audio = Audio::default();
    ask(
        &mut app,
        Ask::Create(Kind::Normal, "Two".into()),
        &mut audio,
    );
    assert!(app.has_guides());
}

/// Frames until the song of the selected map is there. Without a sound.
fn hear(app: &mut App, ctx: &Context, audio: &mut Audio) -> (f64, f64, bool) {
    let start = Instant::now();
    loop {
        app.settings.master = 0.;
        crate::settings::apply(&app.settings, audio);
        let _ = ctx.run(Default::default(), |ctx| {
            app.prepare_frame(ctx).unwrap();
            app.frame(ctx, audio);
        });
        let ready = app.loader.preview(app.link.revision, app.selected);
        if let Some(status) = app.preview.status().filter(|_| ready.is_some()) {
            return status;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "no music");
        thread::sleep(Duration::from_millis(2));
    }
}
fn pause(app: &mut App, audio: &mut Audio) {
    let key = (app.link.revision, app.selected);
    let toggle = Some(ritsu_client::Transport::Toggle);
    app.preview
        .tick(
            audio,
            &app.loader,
            key,
            toggle,
            ritsu_framework::MusicRate::standard(&app.config),
        )
        .unwrap();
}

#[test]
#[ignore = "requires an available physical output"]
fn a_paused_song_stays_paused_with_another_profile() {
    let tmp = tempfile::tempdir().unwrap();
    let mut app = app(tmp.path());
    let (ctx, mut audio) = (Context::default(), Audio::default());
    assert!(!hear(&mut app, &ctx, &mut audio).2);
    pause(&mut app, &mut audio);
    assert!(hear(&mut app, &ctx, &mut audio).2);
    // Each profile has its own copy of the bundled maps: it is another file.
    let two = Ask::Create(Kind::Normal, "Two".into());
    ask(&mut app, two, &mut audio);
    assert!(hear(&mut app, &ctx, &mut audio).2, "it started again");
    // What plays goes on.
    pause(&mut app, &mut audio);
    ask(
        &mut app,
        Ask::Create(Kind::Normal, "Three".into()),
        &mut audio,
    );
    assert!(!hear(&mut app, &ctx, &mut audio).2);
}

#[test]
#[ignore = "requires an available physical output"]
fn the_song_goes_on_when_both_profiles_have_it() {
    let tmp = tempfile::tempdir().unwrap();
    let first = linked(tmp.path());
    let mut app = App::new(first, None).unwrap();
    app.init_profiles();
    let (ctx, mut audio) = (Context::default(), Audio::default());
    hear(&mut app, &ctx, &mut audio);
    pause(&mut app, &mut audio);
    let (before, ..) = hear(&mut app, &ctx, &mut audio);
    ask(
        &mut app,
        Ask::Create(Kind::Normal, "Two".into()),
        &mut audio,
    );
    let (after, _, paused) = hear(&mut app, &ctx, &mut audio);
    assert!(paused, "it started again");
    assert!((after - before).abs() < 0.01, "{before} then {after}");
}
