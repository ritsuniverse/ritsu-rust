//! Presentation clocks are independent of chart and input time.
use super::*;
use std::time::{Duration, Instant};
const WAIT: Duration = Duration::from_millis(2600);
/// Once what held it is let go.
const AGAIN: Duration = Duration::from_millis(900);
const EXIT: Duration = Duration::from_millis(240);

pub(super) struct Launch {
    started: Instant,
    exit: Option<Instant>,
    /// Since when nothing holds it.
    free: Option<Instant>,
    /// The player does not want to wait.
    go: bool,
    draft: Settings,
    offset: i32,
    original: i32,
    /// Limit of the offset, on each side: a wider one than usual is kept.
    most: i32,
    path: PathBuf,
}
impl Launch {
    pub(super) fn draft(&mut self) -> &mut Settings {
        &mut self.draft
    }
    /// The play is about to replace this screen.
    pub(super) fn leaving(&self) -> bool {
        self.exit.is_some()
    }
    pub fn new(app: &App) -> Result<Self, String> {
        let i = app.selected;
        let file = app.lib.files.get(i).ok_or("Select a difficulty")?;
        // Linked files are content addressed. Their local replay id may not be ready yet.
        let key = if app.lib.linked_for(i).is_some() {
            file.file_name()
                .and_then(|n| n.to_str())
                .ok_or("Missing map hash")?
        } else {
            &app.lib.ids[i]
        };
        if key.is_empty() || !key.bytes().all(|c| c.is_ascii_hexdigit()) {
            return Err("Invalid difficulty key".into());
        }
        let path = app.lib.dir.join(format!("offset-{key}.txt"));
        let offset = match std::fs::read_to_string(&path) {
            Ok(raw) => raw
                .trim()
                .parse::<i32>()
                .ok()
                .filter(|v| (-300..=300).contains(v))
                .ok_or("Invalid beatmap offset")?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => 0,
            Err(e) => return Err(e.to_string()),
        };
        Ok(Self {
            started: Instant::now(),
            exit: None,
            free: None,
            go: false,
            draft: app.settings.clone(),
            offset,
            original: offset,
            most: if offset.abs() > 50 { 300 } else { 50 },
            path,
        })
    }
    fn save(&mut self, app: &mut App, audio: &mut Audio) -> Result<(), String> {
        if self.offset != self.original {
            atomic(&self.path, self.offset.to_string().as_bytes())?;
            self.original = self.offset;
        }
        self.draft.map_offset_ms = self.offset;
        app.settings.map_offset_ms = self.offset;
        if self.draft != app.settings {
            settings::validate(&self.draft)?;
            atomic(
                &app.lib.dir.join("settings.json"),
                &serde_json::to_vec_pretty(&self.draft).map_err(|e| e.to_string())?,
            )?;
            app.settings = self.draft.clone();
            // Only gameplay preferences can be edited in this panel. Avoid reapplying fullscreen.
            audio.set_levels((&app.settings).into());
        }
        Ok(())
    }
    #[cfg(test)]
    pub(super) fn leave_now(&mut self) {
        self.exit = Some(Instant::now());
    }
    /// When it starts by itself.
    fn due(&self) -> Instant {
        let free = self.free.map_or(self.started, |free| free + AGAIN);
        (self.started + WAIT).max(free)
    }
    /// How close that is, from 0 to 1.
    fn progress(&self, now: Instant) -> f32 {
        let from = self.free.unwrap_or(self.started);
        let whole = self.due().duration_since(from).as_secs_f32();
        (now.duration_since(from).as_secs_f32() / whole).min(1.)
    }
    fn transition(&mut self, now: Instant, paused: bool, ready: bool) -> f32 {
        let waits = self.draft.play.start_key;
        if paused && !self.go {
            self.free = Some(now);
        }
        if !ready || !self.go && (paused || waits || now < self.due()) {
            self.exit = None;
            return 0.;
        }
        (now.duration_since(*self.exit.get_or_insert(now))
            .as_secs_f32()
            / EXIT.as_secs_f32())
        .min(1.)
    }
}
pub(super) fn shade(ctx: &Context, opacity: f32) {
    if opacity > 0. {
        ctx.debug_painter().rect_filled(
            ctx.screen_rect(),
            0.,
            egui::Color32::from_black_alpha((opacity.clamp(0., 1.) * 255.) as u8),
        );
        ctx.request_repaint();
    }
}
impl App {
    fn launch_page(
        &mut self,
        ctx: &Context,
        page: &mut Launch,
        enabled: bool,
    ) -> ritsu_client::LaunchResponse {
        let now = Instant::now();
        let map = &self.lib.maps[self.selected];
        let playing = self.queue.waiting();
        let waits = page.draft.play.start_key;
        let view = ritsu_client::Launch {
            map,
            cover: self.lib.covers[self.selected].as_deref(),
            revision: self.link.revision,
            config: &self.config,
            elapsed: page.started.elapsed().as_secs_f32(),
            enabled,
            replay: self.loader.pending_replay(),
            clicks: self.track.clicks(&self.lib.ids[self.selected]),
            most: page.most,
            left: playing.map(|(left, _)| left),
            progress: (!waits).then(|| page.progress(now)),
        };
        self.ui
            .launch(ctx, &view, &mut page.draft, &mut page.offset)
    }

    // true while the loader owns this frame, including cancellation.
    pub(super) fn show_launch(&mut self, ctx: &Context, audio: &mut Audio) -> Result<bool, String> {
        let Some(mut page) = self.launch.take() else {
            return Ok(false);
        };
        ctx.request_repaint();
        // The scores and the numbers of this difficulty, from wherever it starts.
        self.launch = Some(page);
        self.song_frame(ctx);
        page = self.launch.take().unwrap();
        let replay = self.loader.pending_replay();
        if self.ui.settings_open() {
            ritsu_client::underlay(ctx, || self.launch_page(ctx, &mut page, false));
            let action = self.draw_layer(ctx, true);
            if !matches!(
                action,
                Action::None | Action::Settings(_) | Action::Profile(_) | Action::Local(_)
            ) {
                self.loader.invalidate();
                self.settings.map_offset_ms = 0;
                self.command(action, audio)?;
                return Ok(true);
            }
            self.command(action, audio)?;
            page.draft = self.settings.clone();
            page.exit = None;
            page.free = Some(Instant::now());
            self.launch = Some(page);
            return Ok(true);
        }
        let mut response = self.launch_page(ctx, &mut page, true);
        self.ui.settings_transition(ctx);
        if response.back || response.mods || response.settings {
            page.save(self, audio)?;
            if response.settings {
                self.ui.open_settings(&self.settings);
                self.launch = Some(page);
            } else {
                self.command(Action::Back, audio)?;
                if response.mods {
                    self.ui.open_mods();
                }
            }
            return Ok(true);
        }
        let action = std::mem::replace(&mut response.action, Action::None);
        if !matches!(action, Action::None) {
            // Another skin: what was loaded for the play is loaded again.
            page.save(self, audio)?;
            page.free = Some(Instant::now());
            self.launch = Some(page);
            self.command(action, audio)?;
            if !self.loader.pending() {
                self.start(audio, replay)?;
            }
            return Ok(true);
        }
        page.go |= response.start;
        let ready = self.loader.upload_complete;
        let fade = page.transition(Instant::now(), response.paused, ready);
        if fade >= 1. {
            page.save(self, audio)?;
            self.entered = Some(Instant::now());
            return Ok(false);
        }
        shade(ctx, fade);
        self.launch = Some(page);
        Ok(true)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn launch_waits_for_upload_and_focus_then_restarts_fade() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::new(dir.path().into(), None).unwrap();
        let mut launch = Launch::new(&app).unwrap();
        let start = launch.started;
        assert_eq!(launch.transition(start, false, true), 0.);
        let t = start + WAIT;
        assert_eq!(launch.transition(t, false, false), 0.);
        assert_eq!(launch.transition(t + EXIT, false, true), 0.);
        // Held, then let go: it starts again after a shorter time.
        let held = t + 2 * EXIT;
        assert_eq!(launch.transition(held, true, true), 0.);
        assert_eq!(launch.progress(held), 0.);
        assert_eq!(launch.transition(held + AGAIN / 2, false, true), 0.);
        assert!((launch.progress(held + AGAIN / 2) - 0.5).abs() < 0.01);
        assert_eq!(launch.transition(held + AGAIN, false, true), 0.);
        assert_eq!(launch.transition(held + AGAIN + EXIT, false, true), 1.);
    }
    #[test]
    fn a_short_hold_does_not_make_it_start_earlier() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::new(dir.path().into(), None).unwrap();
        let mut launch = Launch::new(&app).unwrap();
        let start = launch.started;
        launch.transition(start + Duration::from_millis(300), true, true);
        assert_eq!(launch.due(), start + WAIT);
    }
    #[test]
    fn it_starts_when_asked_or_only_then() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::new(dir.path().into(), None).unwrap();
        let mut launch = Launch::new(&app).unwrap();
        launch.draft.play.start_key = true;
        let start = launch.started;
        assert_eq!(launch.transition(start + 9 * WAIT, false, true), 0.);
        assert_eq!(launch.transition(start + 9 * WAIT + EXIT, false, true), 0.);
        launch.go = true;
        let t = start + 10 * WAIT;
        assert_eq!(launch.transition(t, false, false), 0.);
        assert_eq!(launch.transition(t, true, true), 0.);
        assert_eq!(launch.transition(t + EXIT, true, true), 1.);
    }
    #[test]
    fn offset_is_local_to_difficulty_and_not_added_twice() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let mut page = Launch::new(&app).unwrap();
        page.offset = -34;
        page.draft.offset_ms = 12;
        page.draft.blur = 0.4;
        page.save(&mut app, &mut Audio::default()).unwrap();
        assert_eq!(
            live::time(&app.settings, 100., &app.lib.load_chart(0).unwrap(), 1.),
            122.
        );
        assert_eq!(settings::load(dir.path()).unwrap().map_offset_ms, 0);
        assert_eq!(Launch::new(&app).unwrap().offset, -34);
        app.selected = 1;
        assert_eq!(Launch::new(&app).unwrap().offset, 0);
    }
}
