mod lazer;
mod library;
mod smoke;
use egui::{Context, Event, Key, PointerButton};
use library::*;
use ritsu_core::*;
use ritsu_framework::Audio;
use std::path::PathBuf;

struct App {
    synthetic: bool,
    sounds_dirty: bool,
    ui: ritsu_client::Client,
    lib: Library,
    link: lazer::Link,
    selected: usize,
    screen: Screen,
    chart: Option<Chart>,
    game: Game,
    frames: Vec<Frame>,
    playback: Option<(usize, u64)>,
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
        let config = lib.dir.join("skin.txt");
        if config.exists() {
            match std::fs::read_to_string(config) {
                Ok(s) if !s.trim().is_empty() => {
                    if let Err(e) = ui.set_skin(Some(std::path::Path::new(s.trim()))) {
                        error = Some(format!("Skin unavailable. Using Argon. {e}"))
                    }
                }
                Err(e) => error = Some(format!("Cannot read skin preference. {e}")),
                _ => {}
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
        Ok(Self {
            link,
            synthetic: false,
            sounds_dirty: true,
            ui,
            lib,
            selected: 0,
            screen: Screen::Select,
            chart: None,
            game: Game::default(),
            frames: vec![],
            playback: None,
            error,
        })
    }
    fn start(&mut self, audio: &mut Audio, replay: bool) -> Result<(), String> {
        self.lib.select_linked(self.selected)?;
        if self.sounds_dirty {
            audio.set_skin_sounds(self.ui.skin_sounds());
            self.sounds_dirty = false;
        }
        let chart = self.lib.chart(self.selected, audio)?;
        if chart.id != self.lib.ids[self.selected] {
            return Err("Map changed. Reopen its folder.".into());
        }
        let (frames, playback) = if replay {
            let record = self.lib.read(&chart)?;
            (record.frames, Some((0, record.last)))
        } else {
            (vec![], None)
        };
        self.ui.set_background(chart.background.as_deref());
        audio.play(&chart.audio)?;
        audio.set_gameplay_input(!self.synthetic && !replay);
        self.chart = Some(chart);
        self.game = Game::default();
        self.game.allow_failure_playback = replay;
        self.frames = frames;
        self.playback = playback;
        self.screen = Screen::Playing;
        self.error = None;
        Ok(())
    }
    fn command(&mut self, action: Action, audio: &mut Audio) -> Result<(), String> {
        if self.link.busy() && !matches!(action, Action::Skin(_) | Action::None) {
            return Ok(());
        }
        match action {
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
                self.lib.select_linked(i)?;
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
                self.ui.set_skin(path.as_deref())?;
                self.sounds_dirty = true;
                let value = path
                    .as_deref()
                    .map_or_else(String::new, |p| p.to_string_lossy().into_owned());
                atomic(&self.lib.dir.join("skin.txt"), value.as_bytes())?;
                self.error = None
            }
            Action::Play | Action::Retry => self.start(audio, false)?,
            Action::Replay => self.start(audio, true)?,
            Action::Resume => {
                audio.resume();
                audio.set_gameplay_input(!self.synthetic && self.playback.is_none());
                self.screen = Screen::Playing
            }
            Action::Pause => {
                audio.pause();
                self.screen = Screen::Paused;
                if self.playback.is_none() {
                    self.record(Frame {
                        ms: audio.position_ms(),
                        keys: 0,
                        ..self.game.input
                    })
                }
            }
            Action::Back => {
                audio.stop();
                self.screen = Screen::Select;
                self.playback = None;
                self.chart = None;
                self.frames.clear()
            }
            Action::None => {}
        }
        Ok(())
    }
    fn record(&mut self, f: Frame) {
        self.game.step(self.chart.as_ref().unwrap(), f);
        if self
            .frames
            .last()
            .is_none_or(|last| last.keys != f.keys || last.pos != f.pos)
        {
            self.frames.push(f)
        }
    }
    fn raw_events(
        &mut self,
        events: Vec<ritsu_framework::GameplayInput>,
        rect: egui::Rect,
        now: f64,
    ) {
        let mut f = self.game.input;
        for event in events {
            f.ms = event.ms.clamp(f.ms, now);
            f.pos = [
                (event.pos[0] - rect.left()) * 512. / rect.width().max(1.),
                (event.pos[1] - rect.top()) * 384. / rect.height().max(1.),
            ];
            if let ritsu_framework::GameplayInputKind::Button { mask, pressed } = event.kind {
                if pressed {
                    f.keys |= mask
                } else {
                    f.keys &= !mask
                }
            }
            self.record(f);
            if self.game.health.failed {
                return;
            }
        }
        self.record(Frame { ms: now, ..f });
    }
    fn advance(&mut self, ctx: &Context, audio: &mut Audio) {
        let duration = self.chart.as_ref().unwrap().info.duration_ms;
        let raw = audio.drain_gameplay_input();
        let now = audio.position_ms().min(duration + 1000.);
        self.game.sounds.clear();
        if let Some((index, _)) = &mut self.playback {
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
        } else if let Some(events) = raw {
            self.raw_events(events, ritsu_client::field(ctx.screen_rect()), now);
        } else {
            let rect = ritsu_client::field(ctx.screen_rect());
            let convert = |p: egui::Pos2| {
                [
                    (p.x - rect.left()) * 512. / rect.width().max(1.),
                    (p.y - rect.top()) * 384. / rect.height().max(1.),
                ]
            };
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
                                    PointerButton::Primary => 4,
                                    PointerButton::Secondary => 8,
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
                        } => (
                            match key {
                                Key::Z => 1,
                                Key::X => 2,
                                _ => continue,
                            },
                            pressed,
                        ),
                        _ => continue,
                    };
                    if pressed {
                        f.keys |= mask
                    } else {
                        f.keys &= !mask
                    }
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
        for mask in self.game.sounds.drain(..) {
            audio.hit_sample(mask)
        }
        if self.game.health.failed && self.playback.is_none() {
            audio.stop();
            self.screen = Screen::Results;
            self.frames.clear();
            return;
        }
        if now >= duration + 650. {
            audio.stop();
            self.screen = Screen::Results;
            if let Some((_, score)) = self.playback {
                if score != self.game.stats.score {
                    self.error = Some("Replay score mismatch".into())
                }
            } else if let Err(e) = self.lib.save(
                self.selected,
                self.game.stats.score,
                std::mem::take(&mut self.frames),
            ) {
                self.error = Some(e)
            }
        }
    }
    fn frame(&mut self, ctx: &Context, audio: &mut Audio) {
        if let Some(result) = self.link.poll(&mut self.lib, &mut self.selected) {
            self.error = result.err();
        }
        let mut command = Action::None;
        if self.screen == Screen::Playing {
            if audio.gameplay_input_focus_lost()
                || ctx.input(|i| !i.focused || i.key_pressed(Key::Escape))
            {
                command = Action::Pause
            } else if ctx.input(|i| i.key_pressed(Key::R)) {
                command = Action::Retry
            } else {
                self.advance(ctx, audio)
            }
        } else if ctx.input(|i| i.key_pressed(Key::Escape)) {
            command = match self.screen {
                Screen::Paused => Action::Resume,
                Screen::Results => Action::Back,
                _ => Action::None,
            };
        }
        let now = self.game.input.ms;
        let mut objects = vec![];
        if let Some(chart) = &self.chart {
            objects = self.game.render_objects(chart, now)
        }
        let view = View {
            screen: self.screen,
            maps: &self.lib.maps,
            lazer_linked: self.link.root.as_deref(),
            lazer_detected: &self.link.detected,
            lazer_busy: self.link.busy(),
            library_revision: self.link.revision,
            selected: self.selected,
            stats: &self.game.stats,
            replay: self.playback.is_some(),
            can_replay: (self.screen == Screen::Select
                || (self.screen == Screen::Results && !self.game.health.failed))
                && self.lib.has(self.selected),
            error: self.error.as_deref(),
            time_ms: now,
            preempt_ms: self.chart.as_ref().map_or(1200., |c| c.preempt),
            radius: self.chart.as_ref().map_or(32., |c| c.radius),
            cursor: self.game.input.pos,
            objects: &objects,
            timing: &self.game.timing,
            windows: self
                .chart
                .as_ref()
                .map_or([49.5, 99.5, 149.5], Chart::windows),
            health: self.game.health.value as f32,
            failed: self.game.health.failed && self.playback.is_none(),
            tracking: self.game.tracking,
            pressed: self.game.input.keys != 0,
            spinner_progress: self.game.spinner_progress,
            hits: &self.game.hits,
            last_hit: self.game.last,
        };
        let action = self.ui.show(ctx, &view);
        if matches!(command, Action::None) {
            command = action
        }
        if let Err(e) = self.command(command, audio) {
            audio.stop();
            self.screen = Screen::Select;
            self.error = Some(e)
        }
    }
}
fn main() -> Result<(), String> {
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
        .is_some_and(|arg| arg == "--self-test" || arg == "--self-test-fail")
    {
        return smoke::run();
    }
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("RitsuRust")
        .join("local-001");
    let mut app = App::new(dir, std::env::args_os().nth(1).map(PathBuf::from))?;
    ritsu_framework::run(move |ctx, audio| app.frame(ctx, audio))
}
#[cfg(test)]
mod tests;
