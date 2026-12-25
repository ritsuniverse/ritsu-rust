//! Local command palette adapted from RitsuCommandRegistry (MIT).
use super::*;
use egui::{Color32, Modifiers};
use ritsu_client::shortcuts::{consume, Command};
use ritsu_contracts::{CaptureMode as Mode, ProfileAction, QueueAction as Q};
mod modes;
mod native_files;
mod reports;

const COMMANDS: &[(&str, &str)] = &[
    ("map", "Map attributes and perfect PP"),
    ("simulate", "Simulate PP"),
    ("visualize", "Visualize score and PP"),
    ("profile", "Active local profile"),
    ("speedrun", "Create a speedrun or check your goal"),
    ("scores manage", "Local PP rules and score management"),
    ("profile compare", "Compare local performance"),
    ("import replay", "Import Ritsu JSON replay folder"),
    ("watch replay", "Open an .osr or .orr replay"),
    ("top", "Best local plays"),
    ("recent", "Open last local score"),
    ("compare", "Compare local scores"),
    ("queue add", "Add selected difficulty"),
    ("queue next", "Select next queued difficulty"),
    ("queue remove", "Remove queued difficulty"),
    ("queue up", "Move earlier"),
    ("queue down", "Move later"),
    ("mods save", "Save current mods and playback rate"),
    ("mods load", "Load a named preset"),
    ("mods delete", "Delete a named preset"),
    ("mods import", "Import mode presets from JSON"),
    ("mods export", "Export mode presets as JSON"),
    ("rate", "Set playback rate [0.50–2.00]"),
    ("mods", "Load mod preset"),
    ("session save", "Save session"),
    ("session load", "Load session"),
    ("session delete", "Delete session"),
    ("bpm", "Set tempo [target] [--keep-ar]"),
    ("profiler start", "Record 30 seconds"),
    ("profiler continuous", "Record until stopped"),
    ("profiler spikes", "Record slow frames"),
    ("profiler stop", "Stop recording"),
    ("map find", "Find imported difficulty by title or set ID"),
    ("simulate map", "Find difficulty to simulate"),
    ("hide", "Hide difficulty from Song Select in this mode"),
    (
        "restore maps",
        "Restore all hidden difficulties in this profile",
    ),
    ("favorite", "Toggle favorite"),
    ("attributes", "Inspect map with mods"),
    ("strains", "Aim and speed over time"),
    ("compare score", "Compare selected difficulty scores"),
    ("compare top", "Best plays by local profile"),
    ("compare profile", "Compare local profiles"),
    ("pinned", "Marked local scores"),
    ("scores", "Scores on selected difficulty"),
    ("history", "All local plays"),
    ("mapper top", "Best plays by mapper"),
    ("mostplayed", "Most played local maps"),
    ("nochoke", "Estimate a local score with full combo"),
    ("whatif", "Project profile PP <score PP>"),
    ("reach", "Required score PP <target PP>"),
    ("recommend", "Unplayed maps near your average star rating"),
];

#[derive(Default)]
pub(super) struct Palette {
    open: bool,
    query: String,
    selected: usize,
    error: String,
    report: Option<Report>,
}
#[derive(Default)]
struct Report {
    title: String,
    rows: Vec<(String, Choice)>,
    graph: Vec<Vec<f64>>,
    labels: Vec<&'static str>,
}
#[derive(Clone, Default)]
enum Choice {
    #[default]
    Info,
    Map(usize, bool),
    Score(usize),
    Native(String, String),
    NativeMark(String, String),
    Mark(usize),
    FullCombo(usize),
    Toggle(u32),
    NativeCombo(Box<ritsu_contracts::profiles::Play>, std::path::PathBuf),
    Run(&'static str, String),
}

#[cfg(test)]
fn suggestions(input: &str) -> Vec<(&'static str, String, String)> {
    suggestions_for(input, false)
}
fn suggestions_for(input: &str, projected: bool) -> Vec<(&'static str, String, String)> {
    let raw = input.trim().trim_start_matches('/');
    let q = raw.to_ascii_lowercase();
    let mut list = Vec::new();
    for &(name, title) in COMMANDS {
        if !projected
            && matches!(
                name,
                "rate" | "mods save" | "mods load" | "mods delete" | "mods import" | "mods export"
            )
        {
            continue;
        }
        if name.starts_with(&q) || title.to_ascii_lowercase().contains(&q) {
            list.push((name, String::new(), title.into()));
        } else if let Some(args) = q.strip_prefix(name).and_then(|s| s.strip_prefix(' ')) {
            if projected
                && name == "mods"
                && ["save", "load", "delete", "import", "export"]
                    .contains(&args.split_whitespace().next().unwrap_or(""))
            {
                continue;
            }
            if projected
                && matches!(
                    name,
                    "simulate" | "visualize" | "mods save" | "mods load" | "mods delete" | "rate"
                )
                && !q.starts_with("simulate map")
                || matches!(
                    name,
                    "bpm"
                        | "session save"
                        | "session load"
                        | "session delete"
                        | "map find"
                        | "simulate map"
                        | "whatif"
                        | "reach"
                        | "mapper top"
                        | "mods"
                        | "queue remove"
                        | "queue up"
                        | "queue down"
                )
            {
                let arg = raw[raw.len() - args.len()..].trim();
                list.push((name, arg.into(), title.into()));
            }
        }
    }
    list.sort_by_key(|(name, args, _)| {
        if *name == q || !args.is_empty() {
            0
        } else if name.starts_with(&q) {
            1
        } else {
            2
        }
    });
    list
}
impl Palette {
    fn show(&mut self, ctx: &Context, projected: bool) -> Option<Choice> {
        let mut pick = None;
        let (down, up, enter, tab, esc) = ctx.input_mut(|i| {
            let mut key = |k| i.consume_key(Modifiers::NONE, k);
            (
                key(Key::ArrowDown),
                key(Key::ArrowUp),
                key(Key::Enter),
                key(Key::Tab),
                key(Key::Escape),
            )
        });
        let pink = Color32::from_rgb(255, 131, 180);
        let response = egui::Modal::new("ritsu-commands".into())
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(35, 33, 47))
                    .inner_margin(14)
                    .corner_radius(10.),
            )
            .show(ctx, |ui| {
                ui.set_width((ctx.screen_rect().width() - 55.).clamp(125., 590.));
                ui.spacing_mut().button_padding = egui::vec2(6., 4.);
                let mut back = false;
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(
                        pink,
                        egui::RichText::new(
                            self.report
                                .as_ref()
                                .map_or("Commands", |r| r.title.as_str()),
                        )
                        .heading(),
                    );
                    back = ui
                        .small_button(if self.report.is_some() {
                            "Back"
                        } else {
                            "Close"
                        })
                        .clicked();
                });
                if back || esc {
                    if self.report.take().is_none() {
                        self.open = false;
                    }
                    self.error.clear();
                    self.selected = 0;
                    return;
                }
                if self.report.is_none() {
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut self.query)
                            .id_salt("command-input")
                            .hint_text("Type a command or search…")
                            .desired_width(f32::INFINITY)
                            .char_limit(180),
                    );
                    field.request_focus();
                    if field.changed() {
                        self.selected = 0;
                        self.error.clear();
                    }
                }
                let mut results = Report::default();
                let report = if let Some(r) = &self.report {
                    r
                } else {
                    for (name, args, title) in suggestions_for(&self.query, projected) {
                        let title = match (projected, name) {
                            (true, "import replay") => {
                                "Import validated native replay files from a Ritsu profile".into()
                            }
                            (true, "mods") => {
                                "Choose mods or enter a combination, e.g. HD DT".into()
                            }
                            (true, "strains") => "Difficulty over time".into(),
                            (true, "bpm") => "Set target BPM for this difficulty".into(),
                            (true, "recent") => "Show most recent play".into(),
                            (true, "simulate" | "visualize") => {
                                "Estimate PP [accuracy] [misses] [combo]".into()
                            }
                            _ => title,
                        };
                        results.rows.push((
                            format!("/{name} {args}   ·   {title}"),
                            Choice::Run(name, args),
                        ));
                    }
                    &results
                };
                let n = report.rows.len();
                let mut jump = down || up;
                if n > 0 {
                    self.selected %= n;
                    if down {
                        self.selected = (self.selected + 1) % n;
                    }
                    if up {
                        self.selected = (self.selected + n - 1) % n;
                    }
                    if tab {
                        if let Choice::Run(name, _) = report.rows[self.selected].1 {
                            self.query = format!("/{name} ");
                            self.selected = 0;
                            jump = true;
                        }
                    } else if enter {
                        pick = Some(report.rows[self.selected].1.clone());
                    }
                } else if report.graph.is_empty() {
                    ui.label("No matches");
                }
                if !self.error.is_empty() {
                    ui.colored_label(pink, &self.error);
                }
                egui::ScrollArea::vertical()
                    .id_salt(&report.title)
                    .max_height((ctx.screen_rect().height() - 190.).clamp(65., 400.))
                    .show(ui, |ui| {
                        if !report.graph.is_empty() {
                            reports::graph(ui, &report.graph, &report.labels);
                        }
                        for (i, (text, choice)) in report.rows.iter().enumerate() {
                            if matches!(choice, Choice::Info) {
                                ui.label(text);
                                continue;
                            }
                            let row = ui.selectable_label(i == self.selected, text);
                            if row.clicked() {
                                pick = Some(choice.clone());
                            }
                            if let Choice::Score(i) = choice {
                                if row.secondary_clicked() {
                                    pick = Some(Choice::Mark(*i));
                                }
                                row.clone()
                                    .on_hover_text("Right-click to mark or unmark this score");
                            }
                            if let Choice::Native(id, file) = choice {
                                if row.secondary_clicked() {
                                    pick = Some(Choice::NativeMark(id.clone(), file.clone()));
                                }
                                row.clone()
                                    .on_hover_text("Play replay · Right-click to mark or unmark");
                            }
                            if jump && i == self.selected {
                                row.scroll_to_me(None);
                            }
                        }
                    });
                ui.weak("⬆ ⬇ Select    Tab Complete    Enter Run    Esc Back");
            });
        if response.backdrop_response.clicked() {
            self.open = false;
        }
        pick
    }
}
impl App {
    pub(super) fn open_palette(&mut self) {
        self.commands = Palette {
            open: true,
            ..Default::default()
        };
    }
    pub(super) fn commands_frame(&mut self, ctx: &Context, audio: &mut Audio) -> bool {
        if self.screen != Screen::Select
            || self.launch.is_some()
            || self.link.busy()
            || self.synthetic
        {
            self.commands.open = false;
            return false;
        }
        // The top bar opens it with the other key.
        let toggle = ctx.input_mut(|i| {
            i.modifiers.ctrl
                && i.modifiers.shift
                && !i.modifiers.alt
                && i.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::P)
        }) || self.commands.open && consume(ctx, Command::Find);
        if toggle && self.commands.open {
            self.commands.open = false;
            return true;
        }
        if !self.commands.open {
            if !toggle || !self.ui.commands_available(ctx) {
                return false;
            }
            self.open_palette();
            ctx.memory_mut(|m| m.close_popup());
        }
        ritsu_client::underlay(ctx, || self.draw(ctx));
        if let Some(choice) = self.commands.show(ctx, self.modes.active()) {
            self.commands.error.clear();
            match self.invoke(audio, choice) {
                Ok(Some(report)) => {
                    self.commands.report = Some(report);
                    self.commands.selected = 0;
                }
                Ok(None) => self.commands.open = false,
                Err(err) => self.commands.error = err,
            }
        }
        if !self.commands.open {
            ctx.request_repaint();
        }
        true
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
                self.command(Action::NativeReplay(mode, id, file, false), audio)?;
                return Ok(None);
            }
            Choice::NativeMark(id, file) => {
                self.toggle_native_mark(&id, &file)?;
                self.ui.note("Score marks updated".into());
                return Ok(None);
            }
            Choice::Mark(i) => {
                self.toggle_mark(i)?;
                self.ui.note("Score marks updated".into());
                return Ok(None);
            }
            Choice::Score(i) => {
                self.ui.score_details(i);
                return Ok(None);
            }
            Choice::NativeCombo(p, path) => return self.native_fc(&p, &path).map(Some),
            Choice::Toggle(bit) => {
                self.toggle_mode_mod(bit)?;
                return Ok(None);
            }
            Choice::FullCombo(i) => return self.full_combo(i).map(Some),
        };
        let mut results = Report {
            title: format!("/{name}"),
            ..Default::default()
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
                "map" | "attributes" | "simulate" | "visualize" | "strains" => {
                    return self.mode_analysis(name, &args).map(Some)
                }
                "recent" | "compare" | "compare score" => {
                    return self.command_report(name, &args).map(Some)
                }
                _ => {}
            }
        }
        match name {
            "map" | "attributes" | "simulate" | "visualize" | "compare" | "compare score" => {
                self.open_analysis(
                    matches!(
                        name,
                        "simulate"
                            | "visualize"
                            | "mods save"
                            | "mods load"
                            | "mods delete"
                            | "rate"
                    ),
                    name.starts_with("compare"),
                );
            }
            "profile" | "profile compare" | "scores manage" => {
                self.open_player(name == "profile compare", name == "scores manage")
            }
            "speedrun" => self.open_speedrun(),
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
                self.ui.score_details(i);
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
            "session save" | "session load" | "session delete" => {
                let action = &name[8..];
                if args.is_empty() && action != "save" {
                    for (preset, label) in self.session_choices()? {
                        results
                            .rows
                            .push((format!("{preset} · {label}"), Choice::Run(name, preset)));
                    }
                    return Ok(Some(results));
                }
                self.session_command(action, &args)?;
            }
            "mods" => {
                let mut matches = self
                    .presets
                    .iter()
                    .filter(|p| p.name.to_lowercase().contains(&args.to_lowercase()));
                if let Some(p) = matches.clone().find(|p| p.name == args) {
                    self.command(Action::ApplyMods(p.config.clone()), audio)?;
                } else {
                    for preset in &mut matches {
                        results
                            .rows
                            .push((preset.name.clone(), Choice::Run(name, preset.name.clone())));
                    }
                    return Ok(Some(results));
                }
            }
            "queue add" => self.queue_command(Q::Add, audio)?,
            "queue next" => {
                let n = self
                    .ui
                    .command_queue()
                    .iter()
                    .enumerate()
                    .find_map(|(n, item)| item.map(|_| n))
                    .ok_or("No available difficulty in queue")?;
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
                if args.is_empty() {
                    for (n, item) in queue
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| action(*i).is_some())
                    {
                        let title = item
                            .and_then(|i| self.browser_library().maps.get(i))
                            .map_or("Missing map".into(), |m| {
                                format!("{} [{}]", m.title, m.version)
                            });
                        results.rows.push((
                            format!("{}. {title}", n + 1),
                            Choice::Run(name, (n + 1).to_string()),
                        ));
                    }
                    return Ok(Some(results));
                }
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
            assert_eq!(app.commands.open, open);
        }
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
        let start = std::time::Instant::now();
        while app.browser_library().maps.is_empty() {
            app.tick_mode_index().unwrap();
            assert!(start.elapsed() < std::time::Duration::from_secs(30));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let report = app.command_report("map find", "NativeFixture").unwrap();
        assert_eq!(report.rows.len(), 1);
        for name in [
            "attributes",
            "map",
            "strains",
            "simulate",
            "visualize",
            "scores",
            "history",
            "compare",
            "recent",
        ] {
            let r = app
                .invoke(&mut audio, Choice::Run(name, String::new()))
                .unwrap()
                .unwrap();
            assert!(r.title.contains("Taiko"));
        }
        assert!(app.mode_analysis("simulate", "NaN").is_err());
        assert_eq!(
            app.mode_analysis("simulate", "98.5 1").unwrap().rows.len(),
            1
        );
        let before = app.selected;
        app.invoke(&mut audio, report.rows[0].1.clone()).unwrap();
        app.invoke(&mut audio, Choice::Run("queue add", String::new()))
            .unwrap();
        app.sync_queue();
        app.mode_action(Action::Select(1), &mut audio).unwrap();
        app.invoke(&mut audio, Choice::Run("queue next", String::new()))
            .unwrap();
        assert_eq!(app.browser_selected(), 0);
        assert_eq!(app.selected, before);
    }
    #[test]
    fn registry_is_unique_and_exact_names_win() {
        for &(name, _) in COMMANDS {
            let rows = suggestions_for(&format!("/{}", name.to_uppercase()), true);
            assert_eq!(rows[0].0, name);
            assert_eq!(rows.iter().filter(|row| row.0 == name).count(), 1);
        }
    }
    #[test]
    fn keeps_arguments_and_matches_whole_aliases() {
        assert_eq!(
            suggestions_for("/simulate map Test", true)[0].0,
            "simulate map"
        );
        assert_eq!(suggestions_for("/simulate 98 1", true)[0].1, "98 1");
        assert_eq!(
            suggestions_for("/mods save Training", true)[0].0,
            "mods save"
        );
        assert_eq!(suggestions_for("/rate 1.15", true)[0].1, "1.15");
        assert_eq!(suggestions("/session load Été 2")[0].1, "Été 2");
        assert_eq!(suggestions("/bpm 185 --keep-ar")[0].1, "185 --keep-ar");
        assert!(suggestions("/queue remover").is_empty());
    }
}
