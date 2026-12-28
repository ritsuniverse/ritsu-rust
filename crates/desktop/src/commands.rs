//! The commands of the search (Ctrl+K), adapted from RitsuCommandRegistry (MIT).
//! The client finds and draws; here they get their rows and are carried out.
use super::*;
use egui::Modifiers;
use ritsu_client::{
    finder::{Event, Finder, Graph, Row, Run, Sheet},
    shortcuts::{consume, Command},
};
use ritsu_contracts::{
    profiles::{page::Section, PlayConfig},
    CaptureMode as Mode, ProfileAction, QueueAction as Q,
};
use ritsu_lang::{fill, tr};
mod combos;
mod list;
mod modes;
pub(super) use modes::codes as mode_codes;
mod native_files;
mod reports;
mod skills;
mod values;

#[derive(Default)]
pub(super) struct Palette {
    finder: Finder,
    /// Asked for by the top bar, for the next frame.
    wanted: bool,
    /// With the simulated pp of the selected difficulty.
    simulating: bool,
    /// What the rows of the answers do, by number.
    choices: Vec<Choice>,
    /// The command that was answered last.
    asked: &'static str,
    /// Read once per opening: it goes through every replay of the mode.
    history: Option<std::rc::Rc<crate::profiles::native::History>>,
    others: Option<Vec<reports::Other>>,
    combos: combos::Combos,
    skills: skills::Skills,
}
impl Palette {
    pub(super) fn is_open(&self) -> bool {
        self.wanted || self.finder.is_open()
    }
    fn sheet(&mut self, report: Report) -> Sheet {
        let rows = report.rows.into_iter().map(|(mut row, choice)| {
            if !matches!(choice, Choice::Info) {
                row.marks = matches!(choice, Choice::Score(_) | Choice::Native(..));
                row.run = Run::Choice(self.choices.len());
                self.choices.push(choice);
            }
            row
        });
        Sheet {
            rows: rows.collect(),
            title: report.title,
            graph: report.graph,
        }
    }
}
/// What a command answers.
#[derive(Default)]
struct Report {
    title: String,
    rows: Vec<(Row, Choice)>,
    graph: Option<Graph>,
}
#[derive(Clone, Debug, Default, PartialEq)]
enum Choice {
    #[default]
    Info,
    Map(usize, bool),
    Score(usize),
    Native(String, String),
    Toggle(u32),
    Tempo(String),
    SaveSession(String),
    Ranking,
    Run(&'static str, String),
}

impl App {
    pub(super) fn open_palette(&mut self) {
        self.commands.wanted = true;
    }
    /// The pp of a play that was not made. The other modes answer in the search.
    pub(super) fn simulate(&mut self) {
        if self.modes.active() {
            self.commands.wanted = true;
            self.commands.simulating = true;
        } else {
            self.open_analysis(true, false);
        }
    }
    fn found_rows(&self, ctx: &Context) -> Vec<Row> {
        let map = self.browser_library().maps.get(self.browser_selected());
        let mut rows = self.ui.find_rows(ctx, &self.settings, map);
        rows.extend(self.command_rows());
        rows
    }
    fn open_finder(&mut self, ctx: &Context, paused: bool) {
        let mut finder = std::mem::take(&mut self.commands).finder;
        let rows = if paused {
            ritsu_client::Client::find_settings(&self.settings)
        } else {
            let mode = self.modes.mode.unwrap_or_default();
            let maps = &self.browser_library().maps;
            finder.sync(maps, self.browser_revision(), mode);
            self.found_rows(ctx)
        };
        finder.open(rows, self.ui.found_before().to_vec(), paused);
        self.commands.finder = finder;
        ctx.memory_mut(|m| m.close_popup());
    }
    pub(super) fn finds(&self) -> bool {
        self.commands.finder.is_open()
    }
    /// The search takes the frame while it is open.
    pub(super) fn commands_frame(&mut self, ctx: &Context, audio: &mut Audio) -> bool {
        // The card stays when the search is closed.
        self.poll_skills(ctx);
        let paused = self.screen == Screen::Paused
            && self.playback.is_none()
            && self.resuming.is_none()
            && self.failure.is_none();
        if self.screen != Screen::Select && !paused
            || self.launch.is_some()
            || self.link.busy()
            || self.synthetic
        {
            self.commands.finder.close();
            self.commands.wanted = false;
            return false;
        }
        let wanted = std::mem::take(&mut self.commands.wanted);
        let open = self.commands.finder.is_open();
        // The top bar opens it with the other key, when there is one.
        let toggle = ctx.input_mut(|i| {
            i.modifiers.ctrl
                && i.modifiers.shift
                && !i.modifiers.alt
                && i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::P)
        }) || (open || wanted || paused && !self.ui.settings_open())
            && consume(ctx, Command::Find);
        if toggle && (open || wanted) {
            self.commands.finder.close();
            ctx.request_repaint();
            return false;
        }
        if !open {
            let free = if paused {
                !self.ui.settings_open()
            } else {
                self.ui.commands_available(ctx)
            };
            if !(wanted || toggle) || !free {
                return false;
            }
            self.open_finder(ctx, paused);
            if std::mem::take(&mut self.commands.simulating) && !paused {
                match self.mode_analysis("simulate", "") {
                    Ok(report) => {
                        let sheet = self.commands.sheet(report);
                        self.commands.finder.answer(sheet);
                    }
                    Err(why) => self.commands.finder.say(why),
                }
            }
        }
        ritsu_client::underlay(ctx, || self.draw(ctx));
        self.poll_combos(ctx);
        let mut finder = std::mem::take(&mut self.commands.finder);
        let revision = self.browser_revision();
        let event = finder.show(ctx, &self.browser_library().maps, revision);
        self.commands.finder = finder;
        if let Some(event) = event {
            self.found(ctx, audio, event);
        }
        if !self.commands.finder.is_open() {
            ctx.request_repaint();
        }
        true
    }
    fn found(&mut self, ctx: &Context, audio: &mut Audio, event: Event) {
        match event {
            Event::Ask(name, text) => {
                self.commands.choices.clear();
                self.commands.asked = name;
                let report = self.answer(name, &text).unwrap_or_else(|why| Report {
                    rows: vec![(Row::reason(why, ""), Choice::Info)],
                    ..Default::default()
                });
                let sheet = self.commands.sheet(report);
                self.commands.finder.answer(sheet);
            }
            Event::Run { run, keep } => match self.run_found(ctx, audio, run) {
                Ok(Some(report)) => {
                    let sheet = self.commands.sheet(report);
                    self.commands.finder.answer(sheet);
                }
                Ok(None) => {
                    let recent = self.commands.finder.recent().to_vec();
                    self.ui.keep_found(recent);
                    if keep {
                        let rows = self.found_rows(ctx);
                        self.commands.finder.renew(rows);
                    } else {
                        self.commands.finder.close();
                    }
                }
                Err(why) => self.commands.finder.say(why),
            },
            Event::Mark(Run::Choice(at)) => {
                let marked = match self.commands.choices.get(at).cloned() {
                    Some(Choice::Score(i)) => self.toggle_mark(i),
                    Some(Choice::Native(id, file)) => self.toggle_native_mark(&id, &file),
                    _ => return,
                };
                match marked {
                    Ok(()) => self.commands.finder.ask_again(),
                    Err(why) => self.commands.finder.say(why),
                }
            }
            Event::Mark(_) => {}
        }
    }
    fn run_found(
        &mut self,
        ctx: &Context,
        audio: &mut Audio,
        run: Run,
    ) -> Result<Option<Report>, String> {
        let choice = match run {
            Run::Nothing => return Ok(None),
            Run::Client(what) => {
                self.ui.follow_found(what);
                return Ok(None);
            }
            Run::Setting(page, label) => {
                self.ui.open_setting(ctx, &self.settings, page, label);
                return Ok(None);
            }
            Run::FindSetting(text) => {
                self.ui.find_setting(&self.settings, &text);
                return Ok(None);
            }
            Run::Here(text) => {
                self.ui.search_here(text);
                return Ok(None);
            }
            Run::Online(text) => {
                self.ui.open_catalogue_search(text);
                return Ok(None);
            }
            Run::Map(i) => Choice::Map(i, false),
            Run::Command(name, args) => Choice::Run(name, args),
            Run::Choice(at) => {
                let choice = self.commands.choices.get(at).cloned();
                choice.ok_or("Search again")?
            }
        };
        self.invoke(audio, choice)
    }
    fn invoke(&mut self, audio: &mut Audio, choice: Choice) -> Result<Option<Report>, String> {
        let (name, args) = match choice {
            Choice::Run(n, a) => (n, a),
            Choice::Info => return Ok(None),
            Choice::Map(i, simulate) => {
                if self.modes.active() {
                    self.mode_action(Action::Select(i), audio)?;
                } else {
                    self.command(Action::Select(i), audio)?;
                }
                self.ui.reveal_difficulty(i);
                if simulate {
                    if self.modes.active() {
                        return self.mode_analysis("simulate", "").map(Some);
                    }
                    self.open_analysis(true, false);
                }
                return Ok(None);
            }
            Choice::Native(id, file) => {
                let mode = self.modes.mode.ok_or("Mode changed")?;
                self.command(
                    Action::NativeReplay(mode, id, file, ritsu_contracts::ReplayUse::Results),
                    audio,
                )?;
                return Ok(None);
            }
            Choice::Score(i) => {
                self.open_score(i, audio)?;
                return Ok(None);
            }
            Choice::Toggle(bit) => {
                self.toggle_mode_mod(bit)?;
                return Ok(None);
            }
            Choice::Tempo(input) => {
                self.set_tempo(&input)?;
                return Ok(None);
            }
            Choice::SaveSession(name) => {
                self.replace_session(&name)?;
                return Ok(None);
            }
            Choice::Ranking => {
                self.open_player(Some(Section::Ranking));
                return Ok(None);
            }
        };
        if let Some(mode) = self.modes.mode {
            match name {
                "rate" => {
                    if args.is_empty() {
                        self.bpm_command("")?;
                    } else {
                        self.set_mode_rate(
                            args.trim_end_matches('x')
                                .replace(',', ".")
                                .parse()
                                .map_err(|_| "Enter playback speed, e.g. /rate 1.15")?,
                        )?;
                        self.ui.note(format!("Speed · {:.2}×", self.mode_rate()));
                    }
                    return Ok(None);
                }
                "import replay" => return self.import_native_files(mode),
                n if n.starts_with("mods ") => return self.mode_presets(mode, name, &args),
                "mods" => return self.mode_mod_command(mode, &args),
                "map" => return self.mode_analysis(name, &args).map(Some),
                "recent" => return self.command_report(name, &args).map(Some),
                _ => {}
            }
        }
        match name {
            "map" | "simulate" | "compare score" => {
                self.open_analysis(name == "simulate", name == "compare score")
            }
            "profile" => self.open_player(None),
            "skillcard" => self.open_skills(),
            "scores manage" => self.open_player(Some(Section::Scores)),
            "ranking" => self.open_player(Some(Section::Ranking)),
            "mastery" => self.open_player(Some(Section::Mastery)),
            "timeline" => self.open_player(Some(Section::History)),
            "mods reset" if self.modes.active() => self.toggle_mode_mod(0)?,
            "mods reset" => self.command(Action::ApplyMods(PlayConfig::standard(0)), audio)?,
            "speedrun" => self.ui.open_speedrun(),
            "recent" => {
                let i = self
                    .ui
                    .command_book()
                    .plays
                    .iter()
                    .enumerate()
                    .max_by_key(|(_, p)| p.unix_seconds)
                    .ok_or("No local scores")?
                    .0;
                self.open_score(i, audio)?;
            }
            "import replay" => {
                if let Some(action) = self.ui.command_import() {
                    self.command(action, audio)?;
                }
            }
            "watch replay" => {
                if let Some(path) = ritsu_client::ruleset_replay_source() {
                    self.command(Action::OpenReplay(path), audio)?;
                }
            }
            "hide" | "restore maps" => {
                let message = self.change_hidden(name == "hide")?;
                self.ui.notify(message);
            }
            "favorite" if self.modes.active() => {
                self.mode_action(Action::Favorite(self.browser_selected()), audio)?
            }
            "favorite" => self.command(Action::Favorite(self.selected), audio)?,
            "bpm" => self.bpm_command(&args)?,
            "session load" => self.session_command("load", &args)?,
            "session delete" => self.forget_session(&args)?,
            "mods" => {
                let preset = self.presets.iter().find(|p| p.name == args);
                let config = preset.ok_or("Preset unavailable")?.config.clone();
                self.command(Action::ApplyMods(config), audio)?;
                self.ui.note(fill("command.loaded", &[("name", &args)]));
            }
            "queue add" => self.queue_command(Q::Add, audio)?,
            "queue next" => {
                let n = self
                    .ui
                    .command_queue()
                    .iter()
                    .enumerate()
                    .find_map(|(n, item)| item.map(|_| n))
                    .ok_or_else(|| ritsu_lang::tr("queue.none_playable"))?;
                self.queue_command(Q::Reveal(n), audio)?;
                self.queue_command(Q::Remove(n), audio)?;
            }
            "queue remove" | "queue up" | "queue down" => {
                let queue = self.ui.command_queue();
                let action = |i: usize| match name {
                    "queue up" if i > 0 => Some(Q::Move(i, i - 1)),
                    "queue down" if i + 1 < queue.len() => Some(Q::Move(i, i + 1)),
                    "queue remove" => Some(Q::Remove(i)),
                    _ => None,
                };
                let cmd = args
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| i.checked_sub(1))
                    .filter(|&i| i < queue.len())
                    .and_then(action)
                    .ok_or("Choose a valid queue position")?;
                self.queue_command(cmd, audio)?;
            }
            "profiler stop" => self.profile_command(ProfileAction::Stop),
            "profiler start" | "profiler continuous" | "profiler spikes" => {
                if self.profiler.active() || self.comparison.running() {
                    return Err("Capture already running".into());
                }
                let mode = match name {
                    "profiler start" => Mode::Timed,
                    "profiler continuous" => Mode::Continuous,
                    _ => Mode::Spikes,
                };
                self.profile_command(ProfileAction::Start(mode, self.ui.profile_gpu()));
            }
            _ => return self.command_report(name, &args).map(Some),
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_key_of_the_bar_opens_and_closes_the_search() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let mut audio = Audio::default();
        let ctx = Context::default();
        app.ui.home();
        for open in [true, false, true] {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280., 720.),
                )),
                modifiers: Modifiers::CTRL,
                events: [true, false]
                    .map(|pressed| egui::Event::Key {
                        key: Key::K,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: Modifiers::CTRL,
                    })
                    .into(),
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| app.frame(ctx, &mut audio));
            assert_eq!(app.commands.is_open(), open);
        }
    }
    #[test]
    fn only_a_paused_play_can_be_searched_and_only_for_settings() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let mut audio = Audio::default();
        let ctx = Context::default();
        let mut key = |app: &mut App, key, modifiers| {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280., 720.),
                )),
                modifiers,
                events: [true, false]
                    .map(|pressed| egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers,
                    })
                    .into(),
                ..Default::default()
            };
            let _ = ctx.run(raw, |ctx| {
                app.commands_frame(ctx, &mut audio);
            });
        };
        app.screen = Screen::Playing;
        key(&mut app, Key::K, Modifiers::CTRL);
        assert!(!app.commands.is_open());
        app.screen = Screen::Paused;
        key(&mut app, Key::K, Modifiers::CTRL);
        assert!(app.commands.is_open());
        key(&mut app, Key::Enter, Modifiers::NONE);
        assert!(!app.commands.is_open());
        assert!(app.ui.settings_open());
        assert_eq!(app.screen, Screen::Paused);
    }
    #[test]
    fn the_skill_card_is_read_once_the_search_is_closed() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let mut audio = Audio::default();
        app.ui.set_profile_book(ritsu_contracts::profiles::Book {
            plays: vec![ritsu_contracts::profiles::Play {
                map: "0".repeat(64),
                score: 900_000,
                accuracy: 99.,
                combo: 400,
                pp: Some(100.),
                ..Default::default()
            }],
            ..Default::default()
        });
        app.open_skills();
        assert!(app.commands.skills.reads() && !app.commands.is_open());
        let ctx = Context::default();
        let start = std::time::Instant::now();
        while app.commands.skills.reads() {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                assert!(!app.commands_frame(ctx, &mut audio));
            });
            assert!(start.elapsed() < std::time::Duration::from_secs(5));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(app.ui.skills_open());
    }
    #[test]
    fn projected_find_and_queue_use_the_visible_library() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let mut audio = Audio::default();
        let source = app.lib.source(0).unwrap();
        std::fs::write(
            source.with_file_name("native.osu"),
            std::fs::read_to_string(&source)
                .unwrap()
                .replace("Mode: 0", "Mode: 1")
                .replace("Title:", "Title:NativeFixture "),
        )
        .unwrap();
        app.native_folder = Some(source.parent().unwrap().to_owned());
        app.switch_mode(ritsu_contracts::profiles::Ruleset::Taiko)
            .unwrap();
        let listed = |app: &mut App| {
            let start = std::time::Instant::now();
            while app.browser_library().maps.is_empty() {
                app.tick_mode_index().unwrap();
                assert!(start.elapsed() < std::time::Duration::from_secs(30));
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        listed(&mut app);
        app.ui.reveal_map();
        for name in ["map", "recent"] {
            let report = app.invoke(&mut audio, Choice::Run(name, String::new()));
            assert!(report.unwrap().is_some(), "{name}");
        }
        for name in ["strains", "simulate", "scores", "history", "mods", "rate"] {
            app.answer(name, "").unwrap();
        }
        assert!(app.answer("strains", "").unwrap().graph.is_some());
        assert!(app.answer("simulate", "NaN").is_err());
        assert_eq!(app.answer("simulate", "98.5 1").unwrap().rows.len(), 1);
        let bits = app.mode_bits();
        let row = app.answer("mods", "HD").unwrap().rows.remove(0);
        assert_eq!(row.0.chips, ["HD"]);
        assert_eq!(app.mode_bits(), bits, "nothing changes before Enter");
        app.invoke(&mut audio, row.1).unwrap();
        assert_eq!(app.active_mods(), ["HD"]);
        listed(&mut app);

        let maps = &app.browser_library().maps;
        let native = maps.iter().position(|m| m.title.contains("NativeFixture"));
        let native = native.unwrap();
        let before = app.selected;
        app.invoke(&mut audio, Choice::Map(native, false)).unwrap();
        app.invoke(&mut audio, Choice::Run("queue add", String::new()))
            .unwrap();
        app.sync_queue();
        app.mode_action(Action::Select(1 - native), &mut audio)
            .unwrap();
        assert_eq!(app.answer("queue remove", "").unwrap().rows.len(), 1);
        app.invoke(&mut audio, Choice::Run("queue next", String::new()))
            .unwrap();
        assert_eq!(app.browser_selected(), native);
        assert_eq!(app.selected, before);
    }
}
