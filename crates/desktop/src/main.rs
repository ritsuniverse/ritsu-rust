mod audition;
mod bank;
mod benchmark;
mod comparison;
mod difficulty;
mod favorites;
mod intro;
mod launch_check;
mod launch_flow;
mod lazer;
mod library;
mod live;
mod loading;
mod monitor;
mod playback;
mod preferences;
mod profiler;
mod settings;
mod smoke;
mod trace;
mod workshop;
use egui::{Context, Event, Key, PointerButton};
use library::*;
use ritsu_core::*;
use ritsu_framework::Audio;
use std::path::PathBuf;

struct App {
    transfer: Option<std::thread::JoinHandle<Result<String, String>>>,
    launch: Option<launch_flow::Launch>,
    failure: Option<std::time::Instant>,
    retries: u32,
    entered: Option<std::time::Instant>,
    resuming: Option<std::time::Instant>,
    ratings: difficulty::Ratings,
    preview: audition::Preview,
    favorites: favorites::Favorites,
    mods: u32,
    filter_revision: u32,
    ratings_dirty: Option<std::time::Instant>,
    workshop: Option<workshop::Session>,
    skin_source: Option<PathBuf>,
    comparison: comparison::Comparison,
    monitor: monitor::Monitor,
    profiler: profiler::Profiler,
    settings: Settings,
    bank: bank::Bank,
    synthetic: bool,
    sounds_dirty: bool,
    ui: ritsu_client::Client,
    lib: Library,
    link: lazer::Link,
    selected: usize,
    screen: Screen,
    chart: Option<std::sync::Arc<Chart>>,
    loader: loading::Loader,
    game: Game,
    frames: Vec<Frame>,
    debounce: live::KeyDebounce,
    playback: Option<(usize, u64)>,
    replay_speed: f64,
    pause_held_since: Option<std::time::Instant>,
    replay_options: Option<Settings>,
    normal_speed: Option<f64>,
    error: Option<String>,
}
impl App {
    fn new(dir: PathBuf, folder: Option<PathBuf>) -> Result<Self, String> {
        let demo = demo(&dir)?;
        let mut lib = Library::new(dir);
        lib.scan(&demo)?;
        let restore = folder.is_none();
        let folder = folder.or_else(|| {
            std::fs::read_to_string(lib.dir.join("folder.txt"))
                .ok()
                .map(PathBuf::from)
        });
        let mut error = folder.and_then(|path| lib.scan(&path).unwrap_or_else(Some));
        let mut ui = ritsu_client::Client::default();
        let mut skin_source = None;
        let config = lib.dir.join("skin.txt");
        if config.exists() {
            match std::fs::read_to_string(config) {
                Ok(s) if !s.trim().is_empty() => {
                    skin_source = Some(PathBuf::from(s.trim()));
                }
                Err(e) => error = Some(format!("Cannot read skin preference. {e}")),
                _ => {}
            }
        }
        match workshop::saved_visuals(&lib.dir, skin_source.as_deref()) {
            Ok(visuals) => ui.install_visuals(visuals),
            Err(e) => {
                error = Some(format!("Using original graphics. {e}"));
                if let Err(e) = ui.set_skin(skin_source.as_deref()) {
                    skin_source = None;
                    error = Some(format!("Skin unavailable. Using Argon. {e}"));
                }
            }
        }
        let mut link = lazer::Link::default();
        link.detected = lazer::detect();
        if restore {
            if let Ok(value) = std::fs::read_to_string(lib.dir.join("lazer.txt")) {
                if !value.trim().is_empty() {
                    let root = PathBuf::from(value.trim());
                    link.root = Some(root.clone());
                    link.start(lib.dir.clone(), root);
                }
            }
        }
        let settings = settings::load(&lib.dir).unwrap_or_else(|e| {
            error = Some(format!("Settings reset for this session: {e}"));
            Settings::default()
        });
        Ok(Self {
            transfer: None,
            workshop: None,
            skin_source,
            comparison: Default::default(),
            monitor: monitor::Monitor::default(),
            profiler: profiler::Profiler::new(settings.vsync),
            settings,
            bank: bank::Bank::default(),
            link,
            synthetic: false,
            sounds_dirty: true,
            ui,
            lib,
            selected: 0,
            screen: Screen::Select,
            chart: None,
            loader: Default::default(),
            launch: None,
            failure: None,
            retries: 0,
            entered: None,
            resuming: None,
            ratings: Default::default(),
            preview: Default::default(),
            favorites: Default::default(),
            mods: 0,
            filter_revision: 0,
            ratings_dirty: None,
            game: Game::default(),
            frames: vec![],
            debounce: live::KeyDebounce::default(),
            playback: None,
            replay_speed: 1.,
            pause_held_since: None,
            replay_options: None,
            normal_speed: None,
            error,
        })
    }
    fn command(&mut self, action: Action, audio: &mut Audio) -> Result<(), String> {
        if self.link.busy()
            && !matches!(
                action,
                Action::Profile(_)
                    | Action::Skin(_)
                    | Action::Settings(_)
                    | Action::Local(_)
                    | Action::None
            )
        {
            return Ok(());
        }
        if matches!(
            action,
            Action::Folder(_)
                | Action::LinkLazer(_)
                | Action::RefreshLazer
                | Action::UnlinkLazer
                | Action::Skin(_)
                | Action::Workshop
        ) || matches!(action, Action::Select(i) if i != self.selected)
        {
            self.loader.invalidate();
        }
        if matches!(
            action,
            Action::Pause | Action::Back | Action::Retry | Action::Play | Action::Replay
        ) {
            self.pause_held_since = None;
        }
        match action {
            Action::Favorite(i) => {
                self.favorites.toggle(&mut self.lib, i)?;
                self.filter_revision = self.filter_revision.wrapping_add(1);
            }
            Action::Mods(bits) => {
                self.loader.invalidate();
                self.mods = bits;
                self.filter_revision = self.filter_revision.wrapping_add(1);
            }
            Action::Replay if self.mods != 0 => {
                return Err("Turn off practice mods to watch a replay".into())
            }
            Action::Local(cmd) => {
                let status = self.local_action(cmd, audio).unwrap_or_else(|e| e);
                self.ui.settings_message(status);
            }
            Action::Profile(cmd) => self.profile_command(cmd),
            Action::Settings(s) => {
                let persist = || {
                    settings::validate(&s)?;
                    atomic(
                        &self.lib.dir.join("settings.json"),
                        &serde_json::to_vec_pretty(&s).map_err(|e| e.to_string())?,
                    )
                };
                if let Err(e) = persist() {
                    self.error = Some(e);
                    return Ok(());
                }
                settings::apply(&s, audio);
                self.monitor.reset_mode();
                self.settings = s;
                self.debounce = live::KeyDebounce::default();
                self.error = None;
            }
            Action::LinkLazer(path) => {
                self.error = None;
                self.link.start(self.lib.dir.clone(), path);
            }
            Action::RefreshLazer => {
                self.error = None;
                self.link.start(
                    self.lib.dir.clone(),
                    self.link.root.clone().ok_or("Link a folder first")?,
                );
            }
            Action::UnlinkLazer => {
                self.link.disconnect(&mut self.lib, &mut self.selected)?;
                self.error = None;
            }
            Action::Select(i) => {
                self.lib.select_cover(i)?;
                self.selected = i;
                self.error = None
            }
            Action::Folder(path) => {
                if self.link.root.is_some() {
                    return Err("Disconnect lazer before opening a local folder.".into());
                }
                self.error = self.lib.scan(&path)?;
                self.link.revision += 1;
                self.selected = 0;
                atomic(
                    &self.lib.dir.join("folder.txt"),
                    path.to_string_lossy().as_bytes(),
                )?;
            }
            Action::Skin(path) => {
                let visuals = workshop::saved_visuals(&self.lib.dir, path.as_deref())?;
                workshop::select_skin(&self.lib.dir, path.as_deref())?;
                self.skin_source = path;
                self.ui.install_visuals(visuals);
                self.sounds_dirty = true;
                self.error = None
            }
            Action::Workshop => {
                self.workshop = Some(workshop::Session::open(self)?);
                self.error = None;
            }
            Action::Play => {
                self.retries = 0;
                if !self.synthetic {
                    self.launch = Some(launch_flow::Launch::new(self)?);
                }
                self.start(audio, false)?;
            }
            Action::Retry => {
                if self.failure.take().is_some() {
                    audio.stop();
                }
                self.resuming = None;
                self.retries = self.retries.saturating_add(1);
                self.start(audio, false)?;
            }
            Action::ReplayStep(forward) => self.step_replay(audio, forward)?,
            Action::ReplayOptions(options) => {
                if self.playback.is_some() {
                    self.replay_options = Some(options);
                }
            }
            Action::ReplaySeek(ms) => self.seek_replay(audio, ms)?,
            Action::ReplaySpeed(rate) => self.speed_replay(audio, rate)?,
            Action::Replay => {
                self.retries = 0;
                if !self.synthetic {
                    self.launch = Some(launch_flow::Launch::new(self)?);
                }
                self.start(audio, true)?;
            }
            Action::Resume if self.game.health.failed && self.playback.is_none() => return Ok(()),
            Action::Resume => {
                self.game.invalidate_objects();
                if self.loader.armed {
                    self.loader.intro.resume(std::time::Instant::now());
                } else {
                    audio.resume();
                    audio.set_gameplay_input(!self.synthetic && self.playback.is_none());
                }
                self.screen = Screen::Playing
            }
            Action::Pause => {
                self.game.invalidate_objects();
                self.loader.intro.pause(std::time::Instant::now());
                audio.pause();
                self.screen = Screen::Paused;
                self.debounce = live::KeyDebounce::default();
                if self.playback.is_none() && !self.loader.armed {
                    self.record(Frame {
                        ms: live::time(
                            &self.settings,
                            audio.position_ms(),
                            self.chart.as_ref().unwrap().info.duration_ms,
                        )
                        .max(self.game.input.ms),
                        keys: 0,
                        ..self.game.input
                    })
                }
            }
            Action::Back => {
                self.failure = None;
                self.launch = None;
                self.resuming = None;
                self.entered = None;
                self.settings.map_offset_ms = 0;
                if self.loader.pending() {
                    self.loader.invalidate();
                }
                self.loader.reset_clock();
                audio.stop();
                self.screen = Screen::Select;
                self.replay_options = None;
                self.playback = None;
                self.chart = None;
                self.game.clear_objects();
                self.frames.clear()
            }
            Action::None => {}
        }
        Ok(())
    }
    fn record(&mut self, f: Frame) {
        live::record(
            &mut self.game,
            &mut self.frames,
            self.chart.as_ref().unwrap(),
            f,
        )
    }
    fn raw_events(
        &mut self,
        events: Vec<ritsu_framework::GameplayInput>,
        rect: egui::Rect,
        now: f64,
    ) {
        live::raw(
            &mut self.game,
            &mut self.frames,
            self.chart.as_ref().unwrap(),
            &self.settings,
            &mut self.debounce,
            events,
            rect,
            now,
        )
    }
    fn advance_replay(&mut self, now: f64) {
        let (index, _) = self.playback.as_mut().unwrap();
        let c = self.chart.as_ref().unwrap();
        while let Some(&f) = self.frames.get(*index) {
            if f.ms > now {
                break;
            }
            self.game.step(c, f);
            *index += 1;
        }
        self.game.step(
            c,
            Frame {
                ms: now,
                ..self.game.input
            },
        );
    }
    fn advance(&mut self, ctx: &Context, audio: &mut Audio) {
        let duration = self.chart.as_ref().unwrap().info.duration_ms;
        let raw = audio.drain_gameplay_input();
        let now = live::time(&self.settings, audio.position_ms(), duration).max(self.game.input.ms);
        self.game.sounds.clear();
        if self.playback.is_some() {
            self.advance_replay(now);
        } else if let Some(events) = raw {
            self.raw_events(
                events,
                ritsu_client::game_field(ctx.screen_rect(), &self.settings),
                now,
            );
        } else {
            let rect = ritsu_client::game_field(ctx.screen_rect(), &self.settings);
            let gain = self.settings.sensitivity;
            let convert = |p: egui::Pos2| live::convert([p.x, p.y], rect, gain);
            let mut f = Frame {
                ms: now,
                ..self.game.input
            };
            ctx.input(|i| {
                for event in &i.events {
                    let (mask, pressed) = match *event {
                        Event::PointerMoved(p) => {
                            f.pos = convert(p);
                            self.record(f);
                            continue;
                        }
                        Event::PointerButton {
                            pos,
                            button,
                            pressed,
                            ..
                        } => {
                            f.pos = convert(pos);
                            (
                                match button {
                                    PointerButton::Primary if self.settings.mouse_buttons => 4,
                                    PointerButton::Secondary if self.settings.mouse_buttons => 8,
                                    _ => continue,
                                },
                                pressed,
                            )
                        }
                        Event::Key {
                            key,
                            pressed,
                            repeat: false,
                            ..
                        } => {
                            (
                                if let Some(i) = self.settings.keys.iter().position(|k| {
                                    ritsu_framework::keyboard::fallback(key) == Some(*k)
                                }) {
                                    1 << i
                                } else {
                                    continue;
                                },
                                pressed,
                            )
                        }
                        _ => continue,
                    };
                    self.debounce
                        .button(&mut f.keys, mask, pressed, now, &self.settings);
                    self.record(f)
                }
                if let Some(p) = i.pointer.hover_pos().filter(|_| {
                    i.events
                        .iter()
                        .all(|e| !matches!(e, Event::PointerMoved(_) | Event::PointerButton { .. }))
                }) {
                    f.pos = convert(p)
                }
            });
            self.record(f);
        }
        self.bank.play(
            audio,
            &mut self.game,
            self.replay_options.as_ref().unwrap_or(&self.settings),
        );
        if self.game.health.failed && self.playback.is_none() {
            if self.synthetic {
                audio.stop();
            } else {
                audio.set_gameplay_input(false);
                self.failure = Some(std::time::Instant::now());
            }
            self.screen = Screen::Paused;
            self.frames.clear();
            return;
        }
        if now >= duration + 650. {
            audio.stop();
            self.replay_options = None;
            self.screen = Screen::Results;
            if let Some((_, score)) = self.playback {
                if score != self.game.stats.score {
                    self.error = Some("Replay score mismatch".into())
                }
            } else if self.mods != 0 {
                self.frames.clear();
            } else if let Err(e) = self.lib.save(
                self.selected,
                self.game.stats.score,
                std::mem::take(&mut self.frames),
            ) {
                self.error = Some(e)
            } else {
                self.filter_revision = self.filter_revision.wrapping_add(1);
            }
        }
    }
    fn draw(&mut self, ctx: &Context) -> Action {
        self.draw_layer(ctx, false)
    }
    fn draw_layer(&mut self, ctx: &Context, overlay_only: bool) -> Action {
        let now = self.loader.display.unwrap_or(self.game.input.ms);
        let objects = match (&self.chart, self.screen) {
            (Some(chart), Screen::Playing | Screen::Paused) => {
                if self.game.health.failed && self.playback.is_none() && self.failure.is_none() {
                    &[]
                } else {
                    self.game.prepare_objects(chart, now);
                    self.game.visible_objects()
                }
            }
            _ => &[],
        };
        let view = View {
            retries: self.retries,
            failure_progress: self
                .failure
                .map(|t| (t.elapsed().as_secs_f32() / 2.5).min(1.))
                .or_else(|| {
                    (self.screen == Screen::Paused
                        && self.game.health.failed
                        && self.playback.is_none())
                    .then_some(1.)
                }),
            cover: self
                .lib
                .covers
                .get(self.selected)
                .and_then(|path| path.as_deref()),
            settings: self.replay_options.as_ref().unwrap_or(&self.settings),
            screen: if self.resuming.is_some() {
                Screen::Playing
            } else {
                self.screen
            },
            maps: &self.lib.maps,
            lazer_linked: self.link.root.as_deref(),
            lazer_detected: &self.link.detected,
            lazer_busy: self.link.busy(),
            library_revision: self.link.revision | (u64::from(self.filter_revision) << 32),
            selected: self.selected,
            stats: &self.game.stats,
            replay: self.playback.is_some() || self.loader.pending_replay(),
            replay_speed: self.replay_speed,
            replay_duration_ms: self.chart.as_ref().map_or(0., |c| c.info.duration_ms),
            mods: self.mods,
            can_replay: (self.screen == Screen::Select
                || (self.screen == Screen::Results && !self.game.health.failed))
                && self.mods == 0
                && self.lib.has(self.selected),
            error: self.error.as_deref(),
            time_ms: now,
            first_hit_ms: self
                .chart
                .as_ref()
                .and_then(|c| c.objects.first())
                .map_or(0., |o| o.start),
            preempt_ms: self.chart.as_ref().map_or(1200., |c| c.preempt),
            radius: self.chart.as_ref().map_or(32., |c| c.radius),
            cursor: self.game.input.pos,
            objects,
            timing: if self.screen == Screen::Results {
                &self.game.result_timing
            } else {
                &self.game.timing
            },
            windows: self
                .chart
                .as_ref()
                .map_or([49.5, 99.5, 149.5], |c| c.windows()),
            health: self.game.health.value as f32,
            break_progress: if self.settings.lighten_breaks {
                self.chart
                    .as_ref()
                    .map_or(0., |c| c.drain.break_progress(now))
            } else {
                0.
            },
            failed: self.game.health.failed && self.playback.is_none(),
            tracking: self.game.tracking,
            pressed: self.game.input.keys != 0,
            keys: self.game.input.keys,
            spinner_progress: self.game.spinner_progress,
            spinner_angle: self.game.spinner_angle,
            spinner_rpm: self.game.spinner_rpm,
            hits: &self.game.hits,
            last_hit: self.game.last,
        };
        if overlay_only {
            self.ui.settings_layer(ctx, &view, false)
        } else {
            self.ui.show(ctx, &view)
        }
    }
    fn frame(&mut self, ctx: &Context, audio: &mut Audio) {
        use ritsu_client::shortcuts::{self, Command as Cmd};
        shortcuts::install(ctx, &self.settings);
        if self.transfer.as_ref().is_some_and(|job| job.is_finished()) {
            let result = self
                .transfer
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Transfer interrupted".into()));
            self.ui.settings_message(result.unwrap_or_else(|e| e));
            self.ratings = Default::default();
            self.filter_revision = self.filter_revision.wrapping_add(1);
        }
        if let Some(result) = self.link.poll(&mut self.lib, &mut self.selected) {
            self.loader.invalidate();
            self.error = result.err();
        }
        if self.screen == Screen::Select {
            self.favorites.sync(&mut self.lib, self.link.revision);
            if !self.link.busy()
                && self.workshop.is_none()
                && !self.synthetic
                && self.ui.in_selection()
                && self
                    .ratings
                    .tick(&mut self.lib, self.link.revision, self.mods, self.selected)
            {
                self.ratings_dirty
                    .get_or_insert_with(std::time::Instant::now);
            }
            // Paint badges as they arrive, but batch sorting and grouping for large libraries.
            if self
                .ratings_dirty
                .is_some_and(|t| t.elapsed() >= std::time::Duration::from_millis(250))
            {
                self.filter_revision = self.filter_revision.wrapping_add(1);
                self.ratings_dirty = None;
            }
        }
        let enabled = !self.synthetic
            && self.screen == Screen::Select
            && self.ui.preview_enabled()
            && self.workshop.is_none()
            && !self.link.busy()
            && ctx.input(|i| i.focused);
        let offset = self
            .lib
            .maps
            .get(self.selected)
            .and_then(|m| m.difficulty)
            .map_or(-1., |d| d.preview_ms);
        self.preview.tick(
            audio,
            &self.loader,
            self.link.revision,
            self.selected,
            enabled,
            offset,
        );
        if let Some(session) = &mut self.workshop {
            if self.ui.settings_open() {
                ritsu_client::underlay(ctx, || {
                    session.frame(
                        ctx,
                        &mut self.ui,
                        &mut self.sounds_dirty,
                        &mut self.skin_source,
                    )
                });
                let action = self.draw_layer(ctx, true);
                if let Err(e) = self.command(action, audio) {
                    self.error = Some(e);
                }
                return;
            }
            self.ui.settings_transition(ctx);
            if session.frame(
                ctx,
                &mut self.ui,
                &mut self.sounds_dirty,
                &mut self.skin_source,
            ) {
                self.ui.leave_workshop(&session.panel, &self.settings);
                self.workshop = None;
            } else if std::mem::take(&mut session.panel.settings_requested) {
                self.ui.open_settings(&self.settings);
            } else if let Some(sample) = session.panel.audition.take() {
                if let Err(error) = audio.audition(sample) {
                    session.panel.message = error;
                }
            }
            return;
        }
        if self.loader.pending() {
            self.profiler.loading = true;
            if self.launch.is_some() {
                match self.show_launch(ctx, audio) {
                    Ok(true) => return,
                    Err(e) => {
                        self.load_error(audio, e);
                        return;
                    }
                    Ok(false) => {}
                }
            }
            if self.loader.upload_complete {
                if let Err(e) = self.publish(audio) {
                    self.load_error(audio, e);
                    return;
                }
                if self.entered.is_some() {
                    launch_flow::shade(ctx, 1.);
                    self.first_draw();
                    return;
                }
            } else {
                let action = self.draw(ctx);
                ctx.set_cursor_icon(egui::CursorIcon::Progress);
                ctx.request_repaint();
                if matches!(
                    action,
                    Action::Select(_)
                        | Action::Mods(_)
                        | Action::Back
                        | Action::Folder(_)
                        | Action::RefreshLazer
                        | Action::UnlinkLazer
                        | Action::LinkLazer(_)
                        | Action::Skin(_)
                        | Action::Workshop
                ) || self.ui.settings_open()
                    || (self.screen == Screen::Select && !self.ui.in_selection())
                {
                    self.loader.invalidate();
                    if let Err(e) = self.command(action, audio) {
                        self.load_error(audio, e);
                    }
                }
                return;
            }
        }
        if let Some(since) = self.resuming {
            if ctx.input(|i| !i.focused || Cmd::Pause.binding(&self.settings).pressed(i)) {
                self.resuming = None;
            } else if since.elapsed().as_secs_f32() < 0.35 {
                let _ = self.draw(ctx);
                launch_flow::shade(ctx, 0.75 * (1. - since.elapsed().as_secs_f32() / 0.35));
                return;
            } else {
                self.resuming = None;
                if let Err(e) = self.command(Action::Resume, audio) {
                    self.load_error(audio, e);
                    return;
                }
            }
        }
        if let Some(since) = self.failure {
            let t = since.elapsed().as_secs_f32() / 2.5;
            if t >= 1. || !ctx.input(|i| i.focused) {
                audio.stop();
                self.failure = None;
            } else {
                audio.fail_sweep(t);
            }
        }
        if self.screen == Screen::Paused
            && self.playback.is_none()
            && !self.ui.settings_open()
            && shortcuts::consume(ctx, Cmd::Settings)
        {
            self.ui.open_settings(&self.settings);
        }
        let mut command = Action::None;
        if self.playback.is_some() && matches!(self.screen, Screen::Playing | Screen::Paused) {
            let shift = ctx.input(|i| i.focused && i.modifiers.shift);
            if shift != self.normal_speed.is_some() {
                let rate = if shift {
                    self.normal_speed = Some(self.replay_speed);
                    self.replay_speed * 2.
                } else {
                    self.normal_speed.take().unwrap()
                };
                if let Err(e) = self.speed_replay(audio, rate) {
                    self.load_error(audio, e);
                    return;
                }
            }
            command = ctx.input(|i| self.replay_shortcut(i));
            if self.screen == Screen::Playing
                && matches!(command, Action::None)
                && !self.intro_frame(audio)
            {
                self.advance(ctx, audio);
            }
        } else if self.screen == Screen::Playing {
            if audio.gameplay_input_focus_lost()
                || settings::pause_requested(ctx, &self.settings, &mut self.pause_held_since)
            {
                command = Action::Pause
            } else if Cmd::Retry.once(ctx) {
                command = Action::Retry
            } else if !self.intro_frame(audio) {
                self.advance(ctx, audio)
            }
        } else if self.screen == Screen::Paused && !self.ui.settings_open() && Cmd::Retry.once(ctx)
        {
            command = Action::Retry;
        } else if !self.ui.settings_open()
            && ctx.input(|i| {
                (i.key_pressed(Key::Escape) && i.modifiers.is_none())
                    || (self.screen == Screen::Paused && Cmd::Pause.binding(&self.settings).once(i))
            })
        {
            command = match self.screen {
                Screen::Paused if self.game.health.failed && self.playback.is_none() => {
                    Action::Back
                }
                Screen::Paused => Action::Resume,
                Screen::Results => Action::Back,
                _ => Action::None,
            };
        }
        let action = self.draw(ctx);
        self.first_draw();
        if let Some(t) = self.entered {
            let opacity = 1. - t.elapsed().as_secs_f32() / 0.20;
            launch_flow::shade(ctx, opacity);
            if opacity <= 0. {
                self.entered = None;
            }
        }
        if matches!(command, Action::None) {
            command = action
        }
        if matches!(command, Action::Resume) && !self.synthetic && self.playback.is_none() {
            self.resuming = Some(std::time::Instant::now());
            ctx.request_repaint();
            return;
        }
        if let Err(e) = self.command(command, audio) {
            self.load_error(audio, e);
        }
    }

    fn load_error(&mut self, audio: &mut Audio, e: String) {
        self.failure = None;
        self.launch = None;
        self.entered = None;
        self.resuming = None;
        self.settings.map_offset_ms = 0;
        self.loader.invalidate();
        self.loader.reset_clock();
        audio.stop();
        self.screen = Screen::Select;
        self.replay_options = None;
        self.playback = None;
        self.frames.clear();
        self.chart = None;
        self.game.clear_objects();
        self.error = Some(e);
    }
}
mod select_check;
fn main() -> Result<(), String> {
    let mut launch_args = std::env::args_os().skip(1);
    let mode = launch_args.next();
    let replay_check = mode.as_deref() == Some(std::ffi::OsStr::new("--self-test-replay"));
    if replay_check || mode.is_some_and(|s| s == "--self-test-launch") {
        return launch_check::run(
            launch_args.next().ok_or("missing root")?.into(),
            launch_args.next().ok_or("missing output")?.into(),
            replay_check,
        );
    }
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|s| s == "--self-test-select") {
        return select_check::run(
            args.next().ok_or("missing root")?.into(),
            args.next().ok_or("missing output")?.into(),
        );
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--self-test-workshop")
    {
        return workshop::check::run();
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--capture-replay")
    {
        return benchmark::capture();
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--compare-renderers")
    {
        return comparison::cli();
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--benchmark-worker" || s == "--pacing-worker")
    {
        return benchmark::run();
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--self-test-live")
    {
        return smoke::live_test();
    }
    if std::env::args_os().nth(1).is_some_and(|s| s == "--trace") {
        return trace::run();
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--self-test-lazer")
    {
        return smoke::lazer(
            std::env::args_os()
                .nth(2)
                .ok_or("Pass a lazer data folder")?
                .into(),
        );
    }
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--bench" || arg == "--self-test" || arg == "--self-test-fail")
    {
        return smoke::run();
    }
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("RitsuRust");
    let dir = preferences::current(&dir);
    let mut app = App::new(dir, std::env::args_os().nth(1).map(PathBuf::from))?;
    app.init_profiles();
    if std::env::args_os().nth(1).is_none() {
        app.ui.home();
    }
    let slot = live::Slot::default();
    let mut init = false;
    ritsu_framework::run_shared(settings::options(&app.settings), move |ctx, audio| {
        if !init {
            settings::apply(&app.settings, &mut audio.lock().unwrap());
            live::spawn(&slot, audio);
            init = true
        }
        app.spawn_frame(ctx, audio, &slot);
    })
}
#[cfg(test)]
mod tests;
