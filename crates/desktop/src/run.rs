//! What the game remembers about the play in progress: the attempts since it
//! was opened, the pauses, the pp so far and the pace of the best score.
use super::{difficulty, App, Chart, Frame, Game, Library, Screen};
use ritsu_contracts::{
    profiles::PlayConfig,
    run::{Cause, Clicks, Live, Mark, Past, Review, Run, Share},
    song_select::Skill,
    Stats,
};
use rosu_pp::{any::DifficultyAttributes, osu::OsuDifficultyAttributes};
use std::{collections::HashMap, sync::Arc, thread::JoinHandle};

/// Points of a beatmap where its difficulty so far is worked out.
const STEPS: usize = 600;
/// Clicks that make an average.
const HITS: usize = 50;
/// Attempts remembered for one difficulty.
const PAST: usize = 200;

/// The difficulty of the first objects, then of more and more of them.
struct Gauge {
    config: PlayConfig,
    step: usize,
    attributes: Vec<OsuDifficultyAttributes>,
}

impl Gauge {
    fn new(bytes: &[u8], config: &PlayConfig) -> Option<Self> {
        if !config.supports_pp() {
            return None;
        }
        let mut map = rosu_pp::Beatmap::from_bytes(bytes).ok()?;
        difficulty::apply_stats(&mut map, config);
        map.check_suspicion().ok()?;
        let step = map.hit_objects.len().div_ceil(STEPS).max(1);
        let mut rest = rosu_pp::Difficulty::new()
            .mods(config.mods)
            .clock_rate(config.rate())
            .lazer(true)
            .gradual_difficulty(&map);
        let mut attributes = Vec::new();
        // `nth` is reached without the values of those before it.
        while let Some(DifficultyAttributes::Osu(next)) = rest.nth(step - 1) {
            attributes.push(next);
        }
        Some(Self {
            config: config.clone(),
            step,
            attributes,
        })
    }

    /// The last point that was reached. None before the first one.
    fn point(&self, judged: u32) -> Option<usize> {
        let point = (judged as usize / self.step).checked_sub(1)?;
        Some(point.min(self.attributes.len().checked_sub(1)?))
    }
    /// The stars of what was played.
    fn stars(&self, stats: &Stats) -> f64 {
        let judged = stats.n300 + stats.n100 + stats.n50 + stats.misses;
        self.point(judged)
            .map_or(0., |point| self.attributes[point].stars)
    }

    /// The pp of what was played, at the last point that was reached.
    fn pp(&self, stats: &Stats) -> Option<f64> {
        let judged = stats.n300 + stats.n100 + stats.n50 + stats.misses;
        let Some(point) = self.point(judged) else {
            return (!self.attributes.is_empty()).then_some(0.);
        };
        let over = judged.saturating_sub(((point + 1) * self.step) as u32);
        let attributes = self.attributes[point].clone();
        let pp = attributes
            .performance()
            .mods(self.config.mods)
            .clock_rate(self.config.rate())
            .lazer(true)
            .combo(stats.max_combo)
            .n300(stats.n300.saturating_sub(over))
            .n100(stats.n100)
            .n50(stats.n50)
            .misses(stats.misses)
            .large_tick_hits(stats.tick_hits)
            .slider_end_hits(stats.tail_hits)
            .calculate()
            .ok()?
            .pp;
        pp.is_finite().then_some(pp)
    }
}

/// Worked out while the beatmap is played.
#[derive(Default)]
struct Pace {
    gauge: Option<Gauge>,
    /// Score of the best play after each judgement.
    rival: Vec<(f64, u64)>,
}

fn rival(library: &Library, key: &str, config: &PlayConfig) -> Option<Vec<(f64, u64)>> {
    let chart = library.load_chart_with_config(0, config).ok()?;
    let record = library.read_replay(&chart.id, f64::MAX, Some(key)).ok()?;
    let review = chart.review(&record.frames, None);
    Some(review.moments.iter().map(|m| (m.ms, m.score)).collect())
}

/// The score of a play at a time.
fn reached(rival: &[(f64, u64)], ms: f64) -> u64 {
    let after = rival.partition_point(|(at, _)| *at <= ms);
    after.checked_sub(1).map_or(0, |n| rival[n].1)
}

#[derive(Default)]
pub(super) struct Track {
    run: Run,
    map: String,
    past: HashMap<String, Vec<Past>>,
    /// Of the last finished play, by difficulty.
    clicks: HashMap<String, Clicks>,
    /// Where the play went on after a pause.
    resumed: Option<f64>,
    pace: Pace,
    pacing: Option<JoinHandle<Pace>>,
    judged: Option<u32>,
    live: Live,
    /// Inputs of a play that ended, for its analysis and its replay.
    pub frames: Arc<Vec<Frame>>,
    review: Option<JoinHandle<Review>>,
    pub reviewed: Option<Arc<Review>>,
    /// The next replay is the one of the results, of a play that was just
    /// finished or not.
    pub keep: Option<bool>,
}

impl Track {
    pub(super) fn clicks(&self, map: &str) -> Option<&Clicks> {
        self.clicks.get(map)
    }
    /// One second of play between two pauses, as in the C# client (Player.cs).
    pub(super) fn may_pause(&self, ms: f64) -> bool {
        self.resumed.is_none_or(|from| ms >= from + 1000.)
    }
    pub(super) fn pause(&mut self) {
        self.run.pauses += 1;
    }
    pub(super) fn resume(&mut self, ms: f64) {
        self.resumed = Some(ms);
    }
    /// The replay of the play that was just finished.
    pub(super) fn again(&self) -> bool {
        self.run.again
    }
    fn push(&mut self, past: Past) {
        let list = self.past.entry(self.map.clone()).or_default();
        list.push(past);
        if list.len() > PAST {
            list.remove(0);
        }
    }
}

fn past(at: f32, stats: &Stats, pp: Option<f64>) -> Past {
    Past {
        at,
        score: stats.score,
        accuracy: stats.accuracy().into(),
        combo: stats.max_combo,
        misses: stats.misses,
        pp,
    }
}

fn cause(game: &Game, chart: &Chart) -> Cause {
    use ritsu_contracts::mods::{PF, SD};
    if game.health.value <= 0. {
        Cause::Health
    } else if chart.mods & PF != 0 {
        Cause::Perfect
    } else if chart.mods & SD != 0 || chart.config.active("TP") {
        Cause::Miss
    } else {
        Cause::Rule
    }
}

/// What each skill gave, and what the misses cost.
fn shares(bytes: &[u8], config: &PlayConfig, stats: &Stats) -> Option<(Vec<Share>, f64)> {
    if !config.supports_pp() {
        return None;
    }
    let mut map = rosu_pp::Beatmap::from_bytes(bytes).ok()?;
    difficulty::apply_stats(&mut map, config);
    let base = || {
        rosu_pp::osu::OsuPerformance::new(&map)
            .mods(config.mods)
            .clock_rate(config.rate())
            .lazer(true)
    };
    let got = base()
        .combo(stats.max_combo)
        .n300(stats.n300)
        .n100(stats.n100)
        .n50(stats.n50)
        .misses(stats.misses)
        .large_tick_hits(stats.tick_hits)
        .slider_end_hits(stats.tail_hits)
        .checked_calculate()
        .ok()?;
    let most = base().accuracy(100.).checked_calculate().ok()?;
    let full = base()
        .n300(stats.n300 + stats.misses)
        .n100(stats.n100)
        .n50(stats.n50)
        .misses(0)
        .checked_calculate()
        .ok()?;
    let parts = [
        (Skill::Aim, got.pp_aim, most.pp_aim),
        (Skill::Speed, got.pp_speed, most.pp_speed),
        (Skill::Reading, got.pp_reading, most.pp_reading),
        (Skill::Flashlight, got.pp_flashlight, most.pp_flashlight),
        (Skill::Accuracy, got.pp_acc, most.pp_acc),
    ];
    // The game adds them up in its own way: their shares fill the totals.
    let sum = |of: fn(&(Skill, f64, f64)) -> f64| parts.iter().map(of).sum::<f64>().max(1e-9);
    let (all, top) = (sum(|p| p.1), sum(|p| p.2));
    let shares = parts
        .iter()
        .filter(|p| p.2 > 0.)
        .map(|&(skill, a, b)| Share {
            skill,
            got: a / all * got.pp,
            most: b / top * most.pp,
        })
        .collect();
    Some((shares, full.pp))
}

fn bytes(path: std::path::PathBuf) -> Option<Vec<u8>> {
    crate::native_maps::bytes(&path)
}

impl App {
    /// Once the beatmap is loaded, before the first object.
    pub(super) fn begin_run(&mut self) {
        let Some(chart) = &self.chart else { return };
        let track = &mut self.track;
        let same_map = track.map == chart.id;
        let same = same_map && track.pace.gauge.is_some();
        track.map.clone_from(&chart.id);
        track.resumed = None;
        track.judged = None;
        track.live = Live::default();
        self.ui.set_live(Live::default());
        self.ui.set_skip(None);
        self.ui.set_clicks(track.clicks.get(&chart.id).copied());
        if let Some(own) = track.keep.take().filter(|_| same_map) {
            track.run.again = own;
            self.ui.set_run(track.run.clone());
            return;
        }
        track.frames = Arc::default();
        track.review = None;
        track.reviewed = None;
        track.run = Run {
            player: self.ui.player_name().into(),
            profile: self.ui.player_list().0.into(),
            song: self.ui.known_song().clone(),
            // The break card must clear before the next approach circle.
            // Keep the original breaks in drain, skipping and replay data.
            breaks: chart
                .drain
                .breaks()
                .iter()
                .map(|&(start, end)| {
                    let i = chart.objects.partition_point(|object| object.start < start);
                    let until = chart
                        .objects
                        .get(i)
                        .map_or(end, |object| end.min(object.start - chart.preempt));
                    (start, until)
                })
                .collect(),
            past: track.past.get(&chart.id).cloned().unwrap_or_default(),
            ..Default::default()
        };
        self.ui.set_review(None);
        self.ui.set_run(track.run.clone());
        if self.synthetic {
            return;
        }
        // A retry with the same mods against the same score keeps its answers.
        let best = track.run.best().and_then(|s| s.index);
        let config = chart.config.clone();
        let kept = same
            && track
                .pace
                .gauge
                .as_ref()
                .is_some_and(|g| g.config == config)
            && !track.pace.rival.is_empty();
        if kept || track.pacing.is_some() {
            return;
        }
        track.pace = Pace::default();
        let Ok(library) = self.lib.selection(self.selected) else {
            return;
        };
        let watched = self.playback.is_some();
        let play = best
            .filter(|_| !watched)
            .and_then(|i| self.ui.command_book().plays.get(i).cloned());
        let job = std::thread::Builder::new()
            .name("play-pace".into())
            .spawn(move || Pace {
                rival: play
                    .and_then(|p| rival(&library, p.replay.as_deref()?, &p.replay_config().ok()?))
                    .unwrap_or_default(),
                gauge: library
                    .source(0)
                    .ok()
                    .and_then(bytes)
                    .and_then(|b| Gauge::new(&b, &config)),
            });
        self.track.pacing = job.ok();
    }

    /// The numbers of this frame.
    pub(super) fn follow_run(&mut self) {
        let track = &mut self.track;
        if track.pacing.as_ref().is_some_and(|job| job.is_finished()) {
            track.pace = track.pacing.take().unwrap().join().unwrap_or_default();
            track.judged = None;
            // Another beatmap was opened meanwhile.
            let config = self.chart.as_ref().map(|c| &c.config);
            if track
                .pace
                .gauge
                .as_ref()
                .is_some_and(|g| Some(&g.config) != config)
            {
                track.pace = Pace::default();
            }
        }
        if !matches!(self.screen, Screen::Playing | Screen::Paused) {
            return;
        }
        let stats = &self.game.stats;
        let judged = stats.n300 + stats.n100 + stats.n50 + stats.misses;
        let key = Some(judged * 2 + u32::from(track.pace.gauge.is_some()));
        if track.judged != key {
            track.judged = key;
            track.live.pp = track.pace.gauge.as_ref().and_then(|g| g.pp(stats));
            track.live.stars = track.pace.gauge.as_ref().map(|g| g.stars(stats));
        }
        let ms = self.game.input.ms;
        track.live.ahead = (!track.pace.rival.is_empty())
            .then(|| stats.score as i64 - reached(&track.pace.rival, ms) as i64);
        self.ui.set_live(track.live);
    }

    /// Tells the screens about a pause, a failure or the end.
    pub(super) fn tell_run(&mut self) {
        let Some(chart) = &self.chart else { return };
        let track = &mut self.track;
        track.run.marks = self
            .game
            .trace
            .iter()
            .map(|&(i, grade)| Mark {
                ms: chart.objects[i].start,
                grade,
            })
            .collect();
        track.run.cause = cause(&self.game, chart);
        track.run.queue = self.queue.waiting();
        track.run.over = self.over;
        self.ui.set_run(track.run.clone());
    }

    /// Called before a play is dropped, finished or not.
    pub(super) fn note_past(&mut self, at: f32, pp: Option<f64>) {
        let past = past(at.clamp(0., 1.), &self.game.stats, pp);
        self.track.push(past);
    }

    /// The inputs of a play that ended, looked at on a thread.
    pub(super) fn review_run(&mut self, frames: Vec<Frame>) {
        self.track.frames = Arc::new(frames);
        let Some(chart) = self.chart.clone() else {
            return;
        };
        let rate = chart.config.rate();
        // Fewer than that say nothing, as in BeatmapOffsetControl.
        let enough = self.game.result_timing.len() >= HITS && self.playback.is_none();
        if let Some(mut clicks) = Clicks::new(&self.game.result_timing, rate) {
            clicks.offset = self.settings.map_offset_ms;
            if enough {
                self.track.clicks.insert(chart.id.clone(), clicks);
            }
        }
        if self.synthetic || self.track.frames.is_empty() {
            return;
        }
        let frames = self.track.frames.clone();
        let until = self.game.health.failed.then_some(self.game.input.ms);
        let until = until.filter(|_| self.playback.is_none());
        let stats = self.game.stats.clone();
        let source = self.lib.source(self.selected).ok();
        let job = std::thread::Builder::new()
            .name("play-review".into())
            .spawn(move || {
                let mut review = chart.review(&frames, until);
                let Some(bytes) = source.and_then(bytes) else {
                    return review;
                };
                if until.is_none() {
                    if let Some((shares, full)) = shares(&bytes, &chart.config, &stats) {
                        review.shares = shares;
                        review.full_combo_pp = Some(full);
                    }
                }
                if let Some(gauge) = Gauge::new(&bytes, &chart.config) {
                    chart.pp_so_far(&frames, until, &mut review, |stats| gauge.pp(stats));
                }
                review
            });
        self.track.review = job.ok();
    }

    pub(super) fn poll_review(&mut self) {
        let track = &mut self.track;
        if track.review.as_ref().is_some_and(|job| job.is_finished()) {
            let done = track.review.take().unwrap().join().ok().map(Arc::new);
            track.reviewed.clone_from(&done);
            self.ui.set_review(done);
        }
    }

    /// Waits for what is worked out on threads.
    #[cfg(test)]
    pub(super) fn settle_run(&mut self) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while self.track.pacing.is_some() || self.track.review.is_some() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(5));
            self.follow_run();
            self.poll_review();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{trace, Action, Audio};

    fn app() -> (tempfile::TempDir, App) {
        let dir = tempfile::tempdir().unwrap();
        let app = App::new(dir.path().join("local-001"), None).unwrap();
        (dir, app)
    }

    /// Plays the demo as recorded, and stays on the last frame.
    fn play(app: &mut App, case: &str, until: f64) {
        let chart = Arc::new(app.lib.load_chart(app.selected).unwrap());
        app.frames = trace::generate(&chart, case);
        app.frames.retain(|f| f.ms <= until);
        app.game = Game::prepared(&chart);
        app.chart = Some(chart.clone());
        app.screen = Screen::Playing;
        app.begin_run();
        for &f in &app.frames {
            app.game.step(&chart, f);
        }
        let last = Frame {
            ms: until.min(chart.info.duration_ms + 650.),
            ..app.game.input
        };
        app.game.step(&chart, last);
    }

    #[test]
    fn the_pp_so_far_end_at_those_of_the_whole_play() {
        let (_dir, mut app) = app();
        play(&mut app, "clean", f64::MAX);
        app.settle_run();
        let id = app.lib.ids[0].clone();
        let whole = crate::profiles::estimate(&app.lib, 0, &id, &app.config, &app.game.stats);
        let live = app.track.live.pp.unwrap();
        assert!((live - whole.unwrap()).abs() < 1e-6, "{live} {whole:?}");
        play(&mut app, "clean", 3000.);
        app.settle_run();
        app.follow_run();
        let part = app.track.live.pp.unwrap();
        assert!(part < live, "{part} {live}");
    }

    #[test]
    fn the_best_score_sets_the_pace_from_its_own_replay() {
        let (_dir, mut app) = app();
        play(&mut app, "clean", f64::MAX);
        app.finish_play().unwrap();
        app.settle_run();
        let best = app.ui.command_book().plays[0].clone();
        app.show_scores_for_test();
        play(&mut app, "clean", f64::MAX);
        app.settle_run();
        app.follow_run();
        assert_eq!(app.track.run.best().unwrap().points, best.score);
        assert_eq!(app.track.live.ahead, Some(0));
        play(&mut app, "miss", 6000.);
        app.settle_run();
        app.follow_run();
        assert!(app.track.live.ahead.unwrap() < 0);
    }

    #[test]
    fn attempts_stay_with_their_difficulty_for_the_session() {
        let (_dir, mut app) = app();
        let mut audio = Audio::default();
        play(&mut app, "clean", 5000.);
        app.command(Action::Back, &mut audio).unwrap();
        play(&mut app, "miss", f64::MAX);
        assert_eq!(app.track.run.past.len(), 1);
        let end = app.track.run.past[0].at;
        assert!((0.1..0.9).contains(&end), "{end}");
        app.tell_run();
        assert!(app.track.run.marks.iter().any(|m| m.grade == 0));
        app.finish_play().unwrap();
        play(&mut app, "clean", 100.);
        assert_eq!(app.track.run.past.len(), 2);
        assert_eq!(app.track.run.past[1].at, 1.);
        app.selected = 1;
        play(&mut app, "clean", 100.);
        assert!(app.track.run.past.is_empty());
    }

    #[test]
    fn a_finished_play_is_reviewed_with_its_pp() {
        let (_dir, mut app) = app();
        play(&mut app, "miss", f64::MAX);
        app.finish_play().unwrap();
        app.settle_run();
        let review = app.track.reviewed.clone().unwrap();
        assert!(review.mistakes().count() > 0);
        let total: f64 = review.shares.iter().map(|s| s.got).sum();
        let pp = app.ui.command_book().plays[0].pp.unwrap();
        assert!((total - pp).abs() < 1e-6, "{total} {pp}");
        assert!(review.full_combo_pp.unwrap() >= pp);
        let last = review.moments.last().unwrap();
        assert!((f64::from(last.pp) - pp).abs() < 0.01, "{} {pp}", last.pp);
        // A few clicks are no average.
        let id = app.lib.ids[0].clone();
        assert!(app.game.result_timing.len() < HITS);
        assert!(app.track.clicks(&id).is_none());
        app.game.result_timing = (0..HITS).map(|n| (n as f64, 4.)).collect();
        app.review_run(vec![]);
        assert_eq!(app.track.clicks(&id).unwrap().mean_ms, 4.);
    }

    #[test]
    fn its_own_replay_keeps_what_is_known_about_a_play() {
        let (_dir, mut app) = app();
        app.synthetic = true;
        let mut audio = Audio::default();
        play(&mut app, "miss", f64::MAX);
        app.track.pause();
        app.finish_play().unwrap();
        app.screen = Screen::Results;
        let marks = app.track.run.marks.len();
        let pp = app.ui.result_pp();
        let known = Arc::new(Review::default());
        app.track.reviewed = Some(known.clone());

        app.command(Action::WatchFrom(5000.), &mut audio).unwrap();
        assert_eq!(app.screen, Screen::Playing);
        assert!((app.game.input.ms - 5000.).abs() < 1.);
        assert!(app.track.run.again);
        assert_eq!(app.track.run.pauses, 1);
        assert_eq!(app.track.run.marks.len(), marks);
        assert!(Arc::ptr_eq(app.track.reviewed.as_ref().unwrap(), &known));
        assert_eq!(app.ui.result_pp(), pp);

        // Any other start forgets it.
        app.screen = Screen::Select;
        app.command(Action::Replay, &mut audio).unwrap();
        assert!(!app.track.run.again);
        assert_eq!(app.track.run.pauses, 0);
        assert!(app.track.reviewed.is_none());
    }

    #[test]
    fn tab_hides_the_board_and_brings_it_back() {
        use ritsu_contracts::run::Board;
        let (_dir, mut app) = app();
        app.settings.play.board = Board::Full;
        app.flip_board();
        assert_eq!(app.settings.play.board, Board::Hidden);
        app.flip_board();
        assert_eq!(app.settings.play.board, Board::Full);
        // Hidden in the settings: the usual one comes.
        app.settings.play.board = Board::Hidden;
        app.board = Board::default();
        app.flip_board();
        assert_eq!(app.settings.play.board, Board::Compact);
    }

    #[test]
    fn a_pause_waits_for_one_second_of_play() {
        let mut track = Track::default();
        assert!(track.may_pause(0.));
        track.pause();
        track.resume(4000.);
        assert!(!track.may_pause(4900.));
        assert!(track.may_pause(5000.));
        assert_eq!(track.run.pauses, 1);
    }
}
