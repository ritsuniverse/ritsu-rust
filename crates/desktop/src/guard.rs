//! An error in the middle of a frame ends the screen, not the game. The hook
//! writes what happened in the folder of the profile, and nothing is sent.
use super::{live, App, Audio, Context, Screen};
use std::{
    backtrace::Backtrace,
    io::Write,
    panic::{catch_unwind, resume_unwind, AssertUnwindSafe},
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

pub(super) const FILE: &str = "crash.txt";
/// Beyond this size the file starts again.
const FULL: u64 = 512 * 1024;
/// So many errors in so little time: going on is pointless.
const MOST: usize = 5;
const SPAN: Duration = Duration::from_secs(10);

/// Where the game is, for the file.
#[derive(Clone, Default, PartialEq)]
struct Place {
    folder: PathBuf,
    text: String,
}
static PLACE: Mutex<Option<Place>> = Mutex::new(None);

fn place() -> MutexGuard<'static, Option<Place>> {
    PLACE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Every error leaves a trace, also in the threads that work beside the game.
pub(super) fn install() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let at = std::thread::current();
        let what = format!("{info}\n{}", Backtrace::force_capture());
        // The frame may be holding it.
        if let Some(place) = PLACE.try_lock().ok().and_then(|p| p.clone()) {
            let _ = write(&place, at.name().unwrap_or("unnamed"), &what);
        }
        usual(info);
    }));
}

fn write(place: &Place, thread: &str, what: &str) -> std::io::Result<()> {
    let path = place.folder.join(FILE);
    let full = path.metadata().is_ok_and(|m| m.len() > FULL);
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .append(!full)
        .truncate(full)
        .open(path)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let now = now.unwrap_or_default().as_secs();
    let version = env!("CARGO_PKG_VERSION");
    let text = &place.text;
    writeln!(
        file,
        "Ritsu {version} · {now} · thread {thread}\n{text}\n{what}\n"
    )
}

#[derive(Default)]
pub(super) struct Guard {
    recent: Vec<Instant>,
}

impl Guard {
    pub fn frame(
        &mut self,
        app: &mut App,
        ctx: &Context,
        audio: &Arc<Mutex<Audio>>,
        slot: &live::Slot,
        draw: impl FnOnce(&mut App),
    ) {
        app.say_place();
        let Err(error) = catch_unwind(AssertUnwindSafe(|| draw(app))) else {
            return;
        };
        self.recent.retain(|at| at.elapsed() < SPAN);
        self.recent.push(Instant::now());
        if self.recent.len() >= MOST {
            resume_unwind(error);
        }
        // The one who held them is gone.
        audio.clear_poison();
        slot.clear_poison();
        *slot.lock().unwrap() = None;
        let again = self.recent.len() > 1;
        app.recover(ctx, &mut audio.lock().unwrap(), again);
    }
}

impl App {
    fn say_place(&self) {
        let (maps, row, revision) = {
            let library = self.browser_library();
            (
                library.maps.len(),
                self.browser_selected(),
                self.browser_revision(),
            )
        };
        let text = format!(
            "screen {:?} · mode {:?} · preparing {} · library {maps} rows, row {row}, revision {revision:x}, \
             reading {} · {}",
            self.screen,
            self.modes.mode,
            self.modes.preparing(),
            self.link.busy(),
            self.ui.place(),
        );
        let mut last = place();
        if last
            .as_ref()
            .is_none_or(|last| last.text != text || last.folder != self.lib.dir)
        {
            let folder = self.lib.dir.clone();
            *last = Some(Place { folder, text });
        }
    }

    /// Back to the main menu, in osu!. What was being edited is only given up
    /// when it goes wrong again.
    fn recover(&mut self, ctx: &Context, audio: &mut Audio, again: bool) {
        self.load_error(audio, String::new());
        self.error = None;
        audio.end_jingle();
        ritsu_framework::keyboard::arm(false);
        self.practice = None;
        self.catch = None;
        self.mania = None;
        self.playtest = None;
        self.analysis = None;
        self.sessions = Default::default();
        self.commands = Default::default();
        self.skins = Default::default();
        self.modes.leave(&self.lib.dir);
        self.page = Default::default();
        if again {
            self.editor = None;
            self.workshop = None;
        }
        self.screen = Screen::Select;
        self.ui
            .select_ruleset(ritsu_contracts::profiles::Ruleset::Osu, 0, &[]);
        self.ui.recover();
        self.init_profiles();
        self.skins_ready = false;
        ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritsu_contracts::profiles::Ruleset;

    #[test]
    fn an_error_in_a_frame_leads_back_to_the_menu_and_leaves_a_trace() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = App::new(tmp.path().join("local-001"), None).unwrap();
        app.init_profiles();
        let audio = Arc::new(Mutex::new(Audio::default()));
        let (ctx, slot) = (Context::default(), live::Slot::default());
        let mut guard = Guard::default();
        app.switch_mode(Ruleset::Taiko).unwrap();
        app.ui.open_profile(None);
        let mut time = 0.;
        let mut frame = |app: &mut App, guard: &mut Guard, fails: bool| {
            time += 0.1;
            let input = egui::RawInput {
                time: Some(time),
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1920., 1080.),
                )),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                guard.frame(app, ctx, &audio, &slot, |app| {
                    let held = audio.lock().unwrap();
                    ritsu_client::underlay(ctx, || assert!(!fails, "a row that is gone"));
                    drop(held);
                    app.spawn_frame(ctx, &audio, &slot);
                });
            });
        };
        frame(&mut app, &mut guard, false);
        assert!(app.ui.profile_open());
        install();
        frame(&mut app, &mut guard, true);
        assert!(app.ui.is_home() && !app.ui.profile_open());
        assert_eq!((app.screen, app.modes.mode), (Screen::Select, None));
        assert_eq!(app.ui.unread(), 1);
        let said = std::fs::read_to_string(app.lib.dir.join(FILE)).unwrap();
        for part in [
            "a row that is gone",
            "mode Some(Taiko)",
            "profile",
            "guard.rs",
        ] {
            assert!(said.contains(part), "{part}: {said}");
        }
        // The game goes on.
        for _ in 0..5 {
            frame(&mut app, &mut guard, false);
        }
        app.switch_mode(Ruleset::Mania).unwrap();
        app.ui.open_profile(None);
        frame(&mut app, &mut guard, false);
        assert!(app.ui.profile_open());
        // Again and again, it gives up.
        let more = catch_unwind(AssertUnwindSafe(|| {
            for _ in 0..MOST {
                frame(&mut app, &mut guard, true);
            }
        }));
        assert!(more.is_err());
    }
}
