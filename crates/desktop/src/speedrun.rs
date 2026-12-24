//! LocalSpeedrun and LocalProfileManager.Speedrun (Ritsu contributors, MIT).
//! A run follows its profile and ruleset, independent of the selected map or tab.
use crate::{library::atomic, preferences, App, Audio};
use crate::{
    profiles::native::{History, Sources},
    statistics::rank_name,
};
use egui::{Context, Key};
use ritsu_contracts::profiles::{ranks, Ruleset};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

fn label(mode: Ruleset) -> &'static str {
    match mode {
        Ruleset::Osu => "osu!",
        Ruleset::Taiko => "taiko",
        Ruleset::Catch => "catch",
        Ruleset::Mania => "mania",
    }
}

const FILE: &str = "speedrun-v1.json";
const INTERVAL: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub(super) struct Goal {
    pp: Option<u32>,
    rank: Option<u32>,
}

impl Goal {
    fn parse(text: &str) -> Result<Self, &'static str> {
        let text = text.trim();
        let rank = text.starts_with('#');
        let digits = text.strip_prefix('#').unwrap_or(text);
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err("Enter whole PP or a rank such as #10000.");
        }
        let value = digits
            .parse::<u32>()
            .ok()
            .filter(|v| *v > 0)
            .ok_or("Enter a positive whole number up to 4294967295.")?;
        Ok(Self {
            pp: (!rank).then_some(value),
            rank: rank.then_some(value),
        })
    }

    fn reached(self, mode: Ruleset, pp: f64) -> bool {
        pp.is_finite()
            && pp > 0.
            && (self.pp.is_some() || self.rank.is_some())
            && self.pp.is_none_or(|p| pp.round_ties_even() >= f64::from(p))
            && self
                .rank
                .is_none_or(|r| ranks::estimate(rank_name(mode), pp).is_some_and(|v| v <= r))
    }

    fn describe(self, mode: Ruleset) -> String {
        match (self.pp, self.rank) {
            (Some(p), Some(r)) => format!("{p}pp and #{r}"),
            (Some(p), None) => format!(
                "{p}pp · ≈ #{}",
                ranks::estimate(rank_name(mode), p.into()).unwrap()
            ),
            (None, Some(r)) => format!(
                "#{r} · ≈ {}pp",
                ranks::pp_for_rank(rank_name(mode), r).unwrap()
            ),
            _ => String::new(),
        }
    }

    pub(super) fn save_new(self, dir: &Path, mode: Ruleset) -> Result<(), String> {
        Record {
            mode,
            goal: self,
            elapsed: Duration::ZERO,
            completed_unix: None,
        }
        .save(dir)
    }
}

fn create_run(root: &Path, mode: Ruleset, goal: Goal) -> Result<PathBuf, String> {
    let count = root.join("speedrun-count.txt");
    let mut n: u32 = match fs::read_to_string(&count) {
        Ok(v) => v.trim().parse().map_err(|_| "Invalid speedrun counter.")?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => 0,
        Err(e) => return Err(e.to_string()),
    };
    let profiles = preferences::profiles(root);
    loop {
        n = n.checked_add(1).ok_or("Speedrun counter full.")?;
        let name = format!("SP Profile {n}");
        if !profiles.iter().any(|(_, s)| s.eq_ignore_ascii_case(&name)) {
            atomic(&count, n.to_string().as_bytes())?;
            return preferences::create(root, &name, Some((mode, goal)));
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    mode: Ruleset,
    goal: Goal,
    elapsed: Duration,
    completed_unix: Option<u64>,
}

impl Record {
    fn save(&self, dir: &Path) -> Result<(), String> {
        atomic(
            &dir.join(FILE),
            &serde_json::to_vec(self).map_err(|e| e.to_string())?,
        )
    }
}

fn time(cs: u128) -> String {
    let minutes = cs / 6000;
    let tail = format!("{:02}.{:02}", cs / 100 % 60, cs % 100);
    if minutes >= 60 {
        format!("{}:{:02}:{tail}", minutes / 60, minutes % 60)
    } else {
        format!("{minutes}:{tail}")
    }
}

// Read native scores only on activation and score changes. Dropping the
// handle on profile switches or edits discards stale results, even if the
// old read completes after the new one. The worker never writes to disk.
enum Total {
    Refresh,
    Reading(std::thread::JoinHandle<Result<f64, String>>),
    Ready(f64),
    Unavailable,
}

struct Timer {
    dir: PathBuf,
    record: Record,
    since: Instant,
    last_attempt: Instant,
    pending: bool,
    shown: Option<(u128, bool)>,
    description: String,
    total: Total,
}

impl Timer {
    fn elapsed(&self, now: Instant) -> Duration {
        if self.record.completed_unix.is_some() {
            self.record.elapsed
        } else {
            self.record
                .elapsed
                .saturating_add(now.duration_since(self.since))
        }
    }

    fn checkpoint(&mut self, now: Instant) -> Result<(), String> {
        if self.record.completed_unix.is_some() && !self.pending {
            return Ok(());
        }
        self.record.elapsed = self.elapsed(now);
        self.since = now;
        self.last_attempt = now;
        self.pending = true;
        self.record.save(&self.dir)?;
        self.pending = false;
        Ok(())
    }

    fn finish(&mut self, now: Instant, pp: f64) -> bool {
        if self.record.completed_unix.is_some() || !self.record.goal.reached(self.record.mode, pp) {
            return false;
        }
        let cs = (self.elapsed(now).as_secs_f64() * 100.).round_ties_even() as u64;
        self.record.elapsed = Duration::from_millis(cs.saturating_mul(10));
        self.record.completed_unix = Some(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        );
        self.pending = true;
        true
    }

    fn display(&mut self, now: Instant) -> Option<String> {
        let cs = self.elapsed(now).as_millis() / 10;
        let done = self.record.completed_unix.is_some();
        if self.shown.replace((cs, done)) == Some((cs, done)) {
            return None;
        }
        let status = if done { "Done" } else { "Speedrun" };
        let mode = self.record.mode;
        let progress = if done {
            String::new()
        } else {
            match self.total {
                Total::Ready(pp) => {
                    let rank = ranks::estimate(rank_name(mode), pp)
                        .map_or_else(String::new, |n| format!(" · ≈ #{n}"));
                    format!("{pp:.2}pp{rank} → ")
                }
                Total::Unavailable => "PP unavailable → ".into(),
                _ => "Reading PP… → ".into(),
            }
        };
        Some(format!(
            "{status} · {} · {} · {progress}{}",
            time(cs),
            label(mode),
            self.description
        ))
    }
}

struct Dialog {
    mode: Ruleset,
    text: String,
    error: Option<String>,
    focused: bool,
}

#[derive(Default)]
pub(super) struct State {
    timer: Option<Timer>,
    dialog: Option<Dialog>,
    result: Option<Ruleset>,
}

impl State {
    pub(super) fn is_open(&self) -> bool {
        self.dialog.is_some()
    }

    pub(super) fn load(&mut self, dir: &Path) -> Result<(), String> {
        // Archiving another profile refreshes the picker on the same App.
        if self.timer.is_some() {
            return Ok(());
        }
        let path = dir.join(FILE);
        match fs::symlink_metadata(&path) {
            Ok(m) if m.is_file() && m.len() <= 4096 => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            _ => return Err("Invalid speedrun file.".into()),
        }
        let record: Record = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        let goal = record.goal;
        if goal.pp == Some(0) || goal.rank == Some(0) || (goal.pp.is_none() && goal.rank.is_none())
        {
            return Err("Unknown mode or invalid goal.".into());
        }
        let now = Instant::now();
        self.timer = Some(Timer {
            dir: dir.into(),
            description: goal.describe(record.mode),
            record,
            since: now,
            last_attempt: now,
            pending: false,
            shown: None,
            total: Total::Refresh,
        });
        Ok(())
    }

    fn running(&mut self, mode: Ruleset) -> Option<&mut Timer> {
        self.timer
            .as_mut()
            .filter(|t| t.record.mode == mode && t.record.completed_unix.is_none())
    }

    pub(super) fn profile_total(&mut self, mode: Ruleset, pp: f64) {
        if let Some(t) = self.running(mode) {
            t.total = Total::Ready(pp);
        }
    }

    pub(super) fn refresh(&mut self, mode: Ruleset) {
        if let Some(t) = self.running(mode) {
            t.total = Total::Refresh;
        }
    }

    pub(super) fn observe_result(&mut self, mode: Option<Ruleset>) {
        if mode != self.result {
            self.result = mode;
            if let Some(m) = mode {
                self.refresh(m);
            }
        }
    }

    pub(super) fn flush(&mut self) -> Result<(), String> {
        if let Some(t) = &mut self.timer {
            t.checkpoint(Instant::now())?;
        }
        Ok(())
    }

    pub(super) fn deactivate(&mut self) {
        self.timer = None;
    }
}

impl Drop for State {
    fn drop(&mut self) {
        if let Err(e) = self.flush() {
            eprintln!("Could not save speedrun time. {e}");
        }
    }
}

impl App {
    pub(super) fn open_speedrun(&mut self) {
        self.open_speedrun_for(self.modes.mode.unwrap_or(Ruleset::Osu));
    }

    pub(super) fn open_speedrun_for(&mut self, mode: Ruleset) {
        self.speedrun.dialog = Some(Dialog {
            mode,
            text: String::new(),
            error: None,
            focused: false,
        });
    }

    fn speedrun_total(&mut self) -> Result<(), String> {
        let Some(t) = self
            .speedrun
            .timer
            .as_ref()
            .filter(|t| t.record.completed_unix.is_none())
        else {
            return Ok(());
        };
        let mode = t.record.mode;
        if mode == Ruleset::Osu {
            self.speedrun
                .profile_total(mode, self.ui.profile_summary().0);
        } else if matches!(t.total, Total::Refresh) {
            let dir = t.dir.clone();
            let sources = Sources::for_total(self, mode);
            let timer = self.speedrun.timer.as_mut().unwrap();
            timer.total = Total::Unavailable;
            let reader = std::thread::Builder::new()
                .name("speedrun-pp".into())
                .spawn(move || {
                    let history = History::load(&dir, mode, sources)?;
                    Ok(history.book.summary().pp)
                })
                .map_err(|e| e.to_string())?;
            timer.total = Total::Reading(reader);
        } else if matches!(&t.total, Total::Reading(handle) if handle.is_finished()) {
            let timer = self.speedrun.timer.as_mut().unwrap();
            if let Total::Reading(reader) = std::mem::replace(&mut timer.total, Total::Unavailable)
            {
                let pp = reader.join().map_err(|_| "Score reader stopped")??;
                timer.total = Total::Ready(pp);
            }
        }
        Ok(())
    }

    pub(super) fn speedrun_frame(&mut self, ctx: &Context, audio: &mut Audio) {
        if let Err(e) = self.speedrun_total() {
            self.ui.notify(format!("Speedrun PP unavailable. {e}"));
        }
        if let Some(timer) = &mut self.speedrun.timer {
            let now = Instant::now();
            let finished = match timer.total {
                Total::Ready(pp) => timer.finish(now, pp),
                _ => false,
            };
            if finished {
                self.ui.notify(format!(
                    "DONE! You've completed the run in {}!",
                    time(timer.record.elapsed.as_millis() / 10)
                ));
            }
            if finished
                || ((timer.record.completed_unix.is_none() || timer.pending)
                    && now.duration_since(timer.last_attempt) >= INTERVAL)
            {
                if let Err(e) = timer.checkpoint(now) {
                    self.ui
                        .notify(format!("Speedrun time could not be saved. {e}"));
                }
            }
            if let Some(display) = timer.display(now) {
                self.ui.set_speedrun(Some(display));
            }
        }
        let Some(mut d) = self.speedrun.dialog.take() else {
            return;
        };
        let mut start = false;
        let mut cancel = false;
        let response = egui::Modal::new("speedrun_goal".into()).show(ctx, |ui| {
            ui.set_width((ctx.screen_rect().width() - 72.).clamp(180., 380.));
            ui.heading("New speedrun profile");
            ui.horizontal_wrapped(|ui| {
                for mode in [Ruleset::Osu, Ruleset::Taiko, Ruleset::Catch, Ruleset::Mania] {
                    if ui.selectable_value(&mut d.mode, mode, label(mode)).changed() {
                        d.error = None;
                        d.focused = false;
                    }
                }
            });
            ui.separator();
            ui.label("Only the chosen mode counts. Start from zero. Time includes menus and other modes. Switch profiles to pause.");
            ui.label("Local PP or estimated #rank");
            let field = ui.add(egui::TextEdit::singleline(&mut d.text)
                .desired_width(f32::INFINITY).char_limit(16).hint_text("1000 or #10000"));
            if !d.focused {
                field.request_focus();
                d.focused = true;
            }
            if field.changed() {
                d.error = None;
            }
            start = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let goal = Goal::parse(&d.text);
            if let Some(e) = &d.error {
                ui.colored_label(ui.visuals().error_fg_color, e);
            } else if let Ok(goal) = goal {
                ui.strong(goal.describe(d.mode));
            } else if d.text.is_empty() {
                ui.weak("Enter a goal to preview its estimate.");
            } else if let Err(e) = goal {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            ui.horizontal_wrapped(|ui| {
                let text = egui::RichText::new("Start the run").strong().color(ui.visuals().hyperlink_color);
                start |= ui.add_enabled(goal.is_ok(), egui::Button::new(text)).clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if cancel || response.should_close() || ctx.input(|i| i.key_pressed(Key::Escape)) {
            return;
        }
        if start {
            match Goal::parse(&d.text)
                .map_err(str::to_owned)
                .and_then(|goal| {
                    self.activate_profile(audio, |root| create_run(root, d.mode, goal))
                }) {
                Ok(_) => {
                    if let Err(e) = self.switch_mode(d.mode) {
                        self.ui.notify(format!(
                            "Speedrun started. Select {} manually. {e}",
                            label(d.mode)
                        ));
                    } else {
                        self.ui
                            .notify(format!("{} speedrun started", label(d.mode)));
                    }
                    return;
                }
                Err(e) => {
                    d.error = Some(e);
                    d.focused = false;
                }
            }
        }
        self.speedrun.dialog = Some(d);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritsu_contracts::LocalAction;

    #[test]
    fn goals_use_profile_rounding_and_the_same_rank_estimate_as_the_preview() {
        for s in [
            "",
            "0",
            "#",
            "#0",
            "-1",
            "3.5",
            "+2",
            "# 1",
            "１",
            "4294967296",
        ] {
            assert!(Goal::parse(s).is_err(), "{s}");
        }
        let goal = Goal::parse(" 101 ").unwrap();
        assert!(!goal.reached(Ruleset::Osu, 100.5));
        assert!(goal.reached(Ruleset::Osu, 100.51));
        assert!(!goal.reached(Ruleset::Osu, f64::NAN));
        let rank = Goal::parse("#10000").unwrap();
        let pp = ranks::pp_for_rank("osu", 10000).unwrap();
        assert!(rank.describe(Ruleset::Osu).contains(&format!("{pp}pp")));
        assert!(!rank.reached(Ruleset::Osu, (pp - 1).into()));
        assert!(rank.reached(Ruleset::Osu, pp.into()));
        assert!(!Goal::parse("#5000000").unwrap().reached(Ruleset::Osu, 0.));
        let both = Goal {
            pp: Some(pp + 1),
            rank: rank.rank,
        };
        assert!(!both.reached(Ruleset::Osu, pp.into()));
        assert!(both.reached(Ruleset::Osu, (pp + 1).into()));
        assert_eq!(time(24732), "4:07.32");
        assert_eq!(time(384732), "1:04:07.32");
    }

    #[test]
    fn checkpoints_preserve_active_time_and_completion_is_permanent() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        Goal::parse("100")
            .unwrap()
            .save_new(dir, Ruleset::Osu)
            .unwrap();
        let mut state = State::default();
        state.load(dir).unwrap();
        let t = state.timer.as_mut().unwrap();
        let first = t.since;
        t.checkpoint(first + INTERVAL).unwrap();
        state.deactivate();
        state.load(dir).unwrap();
        let second = state.timer.as_ref().unwrap().since;
        state.load(dir).unwrap();
        let t = state.timer.as_mut().unwrap();
        assert_eq!(t.since, second);
        assert_eq!(t.elapsed(second), INTERVAL);
        let now = second + Duration::from_millis(126);
        assert!(!t.finish(now, 99.4));
        assert!(t.display(now).unwrap().contains("1:00.12"));
        assert!(t.display(now).is_none());
        assert!(t.finish(now, 99.6));
        t.checkpoint(now).unwrap();
        assert!(t.display(now).unwrap().contains("Done · 1:00.13"));
        let saved = fs::read(dir.join(FILE)).unwrap();
        drop(state);
        let mut state = State::default();
        state.load(dir).unwrap();
        let t = state.timer.as_mut().unwrap();
        let later = t.since + INTERVAL;
        assert!(!t.finish(later, 500.));
        assert_eq!(t.elapsed(later), Duration::from_millis(60130));
        drop(state);
        assert_eq!(fs::read(dir.join(FILE)).unwrap(), saved);
    }

    #[test]
    fn start_switch_resume_and_archive_do_not_reuse_numbers_or_scores() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let mut app = App::new(root.join("local-001"), None).unwrap();
        let mut audio = Audio::default();
        let goal = Goal::parse("#1").unwrap();
        app.open_speedrun();
        assert_eq!(preferences::profiles(root).len(), 1);
        let ctx = Context::default();
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(320., 360.),
            )),
            ..Default::default()
        };
        let _ = ctx.run(input.clone(), |ctx| app.speedrun_frame(ctx, &mut audio));
        assert!(app.speedrun.is_open());
        input.events.push(egui::Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: input.modifiers,
        });
        let _ = ctx.run(input, |ctx| app.speedrun_frame(ctx, &mut audio));
        assert!(!app.speedrun.is_open());
        assert_eq!(preferences::profiles(root).len(), 1);
        assert!(!root.join("speedrun-count.txt").exists());
        app.local_action(
            LocalAction::RenameProfile("sp profile 1".into()),
            &mut audio,
        )
        .unwrap();
        app.activate_profile(&mut audio, |p| create_run(p, Ruleset::Osu, goal))
            .unwrap();
        assert_eq!(preferences::profiles(root)[1].1, "SP Profile 2");
        assert_eq!(app.ui.profile_summary().2, 0);
        let id = preferences::profiles(root)[1].0.clone();
        let timer = app.speedrun.timer.as_mut().unwrap();
        timer.record.elapsed = Duration::from_secs(8);
        app.local_action(LocalAction::Switch("local-001".into()), &mut audio)
            .unwrap();
        assert!(app.speedrun.timer.is_none());
        app.local_action(LocalAction::Switch(id.clone()), &mut audio)
            .unwrap();
        let t = app.speedrun.timer.as_ref().unwrap();
        assert!(t.record.elapsed >= Duration::from_secs(8));
        assert_eq!(t.record.goal, goal);
        app.local_action(LocalAction::Switch("local-001".into()), &mut audio)
            .unwrap();
        app.local_action(LocalAction::ArchiveProfile(id), &mut audio)
            .unwrap();
        app.activate_profile(&mut audio, |p| create_run(p, Ruleset::Osu, goal))
            .unwrap();
        assert_eq!(preferences::profiles(root)[1].1, "SP Profile 3");
    }

    #[test]
    fn keyboard_creation_keeps_the_selected_mode_in_a_narrow_window() {
        let temp = tempfile::tempdir().unwrap();
        let mut app = App::new(temp.path().join("local-001"), None).unwrap();
        let mut audio = Audio::default();
        let ctx = Context::default();
        app.switch_mode(Ruleset::Catch).unwrap();
        app.open_speedrun();
        for events in [
            vec![],
            vec![egui::Event::Text("#10000".into())],
            vec![egui::Event::Key {
                key: Key::Enter,
                physical_key: Some(Key::Enter),
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            }],
        ] {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(320., 360.),
                )),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.speedrun_frame(ctx, &mut audio));
        }
        assert!(!app.speedrun.is_open());
        let record = &app.speedrun.timer.as_ref().unwrap().record;
        assert_eq!(record.mode, Ruleset::Catch);
        assert_eq!(record.goal.rank, Some(10000));
        assert_eq!(app.modes.mode, Some(Ruleset::Catch));
        assert_eq!(preferences::profiles(temp.path()).len(), 2);
    }

    #[test]
    fn rank_goals_use_their_own_curve_and_restore_the_recorded_mode() {
        for (mode, curve) in [
            (Ruleset::Osu, "osu"),
            (Ruleset::Taiko, "taiko"),
            (Ruleset::Catch, "fruits"),
            (Ruleset::Mania, "mania"),
        ] {
            let temp = tempfile::tempdir().unwrap();
            let goal = Goal::parse("#10000").unwrap();
            let dir = create_run(temp.path(), mode, goal).unwrap();
            let mut state = State::default();
            state.load(&dir).unwrap();
            let threshold = ranks::pp_for_rank(curve, 10000).unwrap();
            let t = state.timer.as_mut().unwrap();
            assert_eq!(t.record.mode, mode);
            assert!(t.description.contains(&format!("{threshold}pp")));
            assert!(!t.finish(t.since, f64::from(threshold - 1)));
            assert!(t.finish(t.since, threshold.into()));
            drop(state);
            let mut reopened = State::default();
            reopened.load(&dir).unwrap();
            let t = reopened.timer.as_ref().unwrap();
            assert!(t.record.completed_unix.is_some());
            assert_eq!(t.record.mode, mode);
        }
    }

    fn wait_for_total(app: &mut App) -> f64 {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            app.speedrun_total().unwrap();
            if let Total::Ready(pp) = app.speedrun.timer.as_ref().unwrap().total {
                return pp;
            }
            assert!(Instant::now() < deadline, "Speedrun history timed out");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn only_eligible_saved_plays_in_the_goal_mode_can_finish_the_run() {
        use ritsu_contracts::profiles::{Book, Edit, Play};
        let temp = tempfile::tempdir().unwrap();
        let mode = Ruleset::Taiko;
        let dir = create_run(temp.path(), mode, Goal::parse("102").unwrap()).unwrap();
        let mut app = App::new(dir.clone(), None).unwrap();
        app.init_profiles();
        app.ui.set_profile_book(Book {
            plays: vec![Play {
                map: "standard".into(),
                score: 1000,
                pp: Some(999.),
                ..Default::default()
            }],
            ..Default::default()
        });
        assert!(app.ui.profile_summary().0 > 102.);
        app.speedrun.profile_total(Ruleset::Mania, 999.);
        assert_eq!(wait_for_total(&mut app), 0.);
        let score = crate::taiko_scores::Score {
            rate: None,
            id: "a".repeat(64),
            md5: "b".repeat(32),
            mods: 0,
            time: 1000,
            score: 1000000,
            great: 2,
            ok: 0,
            miss: 0,
            combo: 2,
            acc: 100.,
            pp: Some(100.),
            failed: false,
            strong: 0,
            bonus: 0,
        };
        score.save(&dir, &[]).unwrap();
        app.speedrun.observe_result(Some(Ruleset::Catch));
        assert_eq!(wait_for_total(&mut app), 0.);
        let mut history = History::load(&dir, mode, Sources::default()).unwrap();
        let mut book = history.book.clone();
        book.edit(Edit::Score(0, false)).unwrap();
        history.save(book.clone()).unwrap();
        app.speedrun.observe_result(Some(mode));
        assert_eq!(wait_for_total(&mut app), 0.);
        book.edit(Edit::Score(0, true)).unwrap();
        let expected = book.summary().pp;
        history.save(book).unwrap();
        app.speedrun.observe_result(Some(mode));
        assert_eq!(wait_for_total(&mut app), 0., "same result must not rescan");
        app.speedrun.refresh(mode);
        assert_eq!(wait_for_total(&mut app), expected);
        let t = app.speedrun.timer.as_mut().unwrap();
        let text = t.display(t.since).unwrap();
        assert!(
            text.contains("taiko") && text.contains("102.08pp"),
            "{text}"
        );
        let mut audio = Audio::default();
        app.speedrun_frame(&Context::default(), &mut audio);
        assert!(app
            .speedrun
            .timer
            .as_ref()
            .unwrap()
            .record
            .completed_unix
            .is_some());
        let record: Record = serde_json::from_slice(&fs::read(dir.join(FILE)).unwrap()).unwrap();
        assert!(record.completed_unix.is_some());
    }

    #[test]
    fn unreadable_record_is_preserved() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(FILE);
        fs::write(&path, "broken").unwrap();
        let mut state = State::default();
        assert!(state.load(temp.path()).is_err());
        drop(state);
        assert_eq!(fs::read_to_string(path).unwrap(), "broken");
    }
}
