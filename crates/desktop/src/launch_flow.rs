//! Presentation clocks are independent of chart and input time.
use super::*;
use std::time::{Duration, Instant};
const WAIT: Duration = Duration::from_millis(1800);
const EXIT: Duration = Duration::from_millis(240);

pub(super) struct Launch {
    started: Instant,
    exit: Option<Instant>,
    draft: Settings,
    offset: i32,
    original: i32,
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
            draft: app.settings.clone(),
            offset,
            original: offset,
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
    fn transition(&mut self, now: Instant, paused: bool, ready: bool) -> f32 {
        if paused || !ready || now.duration_since(self.started) < WAIT {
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
    // true while the loader owns this frame, including cancellation.
    pub(super) fn show_launch(&mut self, ctx: &Context, audio: &mut Audio) -> Result<bool, String> {
        let Some(mut page) = self.launch.take() else {
            return Ok(false);
        };
        ctx.request_repaint();
        if self.ui.settings_open() {
            // The general settings screen can change the skin or library, invalidating a pending job.
            ritsu_client::underlay(ctx, || {
                self.ui.launch(
                    ctx,
                    &self.lib.maps[self.selected],
                    &mut page.draft,
                    &mut page.offset,
                    page.started.elapsed().as_secs_f32(),
                    false,
                    self.lib.covers[self.selected].as_deref(),
                    self.link.revision,
                    self.loader.pending_replay(),
                )
            });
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
            self.launch = Some(page);
            return Ok(true);
        }
        let elapsed = page.started.elapsed().as_secs_f32();
        let response = self.ui.launch(
            ctx,
            &self.lib.maps[self.selected],
            &mut page.draft,
            &mut page.offset,
            elapsed,
            true,
            self.lib.covers[self.selected].as_deref(),
            self.link.revision,
            self.loader.pending_replay(),
        );
        self.ui.settings_transition(ctx);
        if response.home || response.back || response.settings {
            page.save(self, audio)?;
            if response.settings {
                self.ui.open_settings(&self.settings);
                self.launch = Some(page);
            } else {
                self.command(Action::Back, audio)?;
                if response.home {
                    self.ui.home();
                }
            }
            return Ok(true);
        }
        let fade = page.transition(Instant::now(), response.paused, self.loader.upload_complete);
        if fade >= 1. {
            page.save(self, audio)?;
            self.entered = Some(Instant::now());
            return Ok(false);
        }
        shade(ctx, fade.max(1. - elapsed / 0.18));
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
        assert_eq!(launch.transition(t + 2 * EXIT, true, true), 0.);
        assert_eq!(launch.transition(t + 3 * EXIT, false, true), 0.);
        assert_eq!(launch.transition(t + 4 * EXIT, false, true), 1.);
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
