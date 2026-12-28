//! Another skin from the keyboard, even in the middle of a play. A thread reads
//! it, its images go to the graphics card a few at a time, and only then does it
//! take the place of the other one: the play never waits.
use super::{bank::Bank, workshop, App, Audio, Context, Screen};
use ritsu_client::{next_skin, shortcuts, Gameplay, SkinTurn};
use ritsu_framework::Effects;
use std::{path::PathBuf, thread::JoinHandle};

struct Ready {
    /// None for the skin of Ritsu.
    path: Option<PathBuf>,
    name: String,
    visuals: Gameplay,
    /// The sounds of the beatmap that is played, with this skin.
    sounds: Option<(Effects, Bank)>,
}

enum Wish {
    Turn(SkinTurn),
    /// Chosen in the settings.
    This(Option<PathBuf>),
}

#[derive(Default)]
pub(super) struct Switch {
    /// Asked while another one is still being read.
    wanted: Option<Wish>,
    job: Option<JoinHandle<Result<Option<Ready>, String>>>,
    ready: Option<Ready>,
}

impl App {
    pub(super) fn skin_frame(&mut self, ctx: &Context, audio: &mut Audio) {
        use shortcuts::Command as Cmd;
        if self.workshop.is_some() || self.synthetic {
            return;
        }
        if !self.ui.keys_open() {
            let playing = self.in_play();
            for (command, other, turn) in [
                (Cmd::PreviousSkin, Cmd::PreviousSkinAlt, SkinTurn::Back),
                (Cmd::RandomSkin, Cmd::RandomSkinAlt, SkinTurn::Random),
                (Cmd::NextSkin, Cmd::NextSkinAlt, SkinTurn::Next),
            ] {
                if shortcuts::consume(ctx, command) || playing && shortcuts::consume(ctx, other) {
                    self.skins.wanted = Some(Wish::Turn(turn));
                }
            }
        }
        let busy = self.skins.job.is_some() || self.skins.ready.is_some();
        if let Some(wish) = self.skins.wanted.take_if(|_| !busy) {
            self.skins.job = Some(self.read_skin(wish));
        }
        if self.skins.job.as_ref().is_some_and(|job| job.is_finished()) {
            let result = self.skins.job.take().unwrap().join();
            match result.unwrap_or_else(|_| Err("The skin could not be read".into())) {
                Ok(ready) => self.skins.ready = ready,
                Err(e) => self.ui.warn(e),
            }
        }
        if let Some(ready) = &mut self.skins.ready {
            if ready.visuals.warm(ctx) {
                let ready = self.skins.ready.take().unwrap();
                if let Err(e) = self.put_on(ready, audio) {
                    self.ui.warn(e);
                }
            }
        }
        if self.skins.job.is_some() || self.skins.ready.is_some() || self.skins.wanted.is_some() {
            ctx.request_repaint();
        }
    }

    pub(super) fn in_play(&self) -> bool {
        matches!(self.screen, Screen::Playing | Screen::Paused)
    }
    /// Chosen in the settings during a play, which goes on with it.
    pub(super) fn skin_in_play(&mut self, path: Option<PathBuf>) {
        self.skins.wanted = Some(Wish::This(path));
    }

    fn read_skin(&self, wish: Wish) -> JoinHandle<Result<Option<Ready>, String>> {
        let (root, active) = (self.lib.dir.clone(), self.skin_source.clone());
        let pinned = self.settings.cycle_pinned_skins;
        let chart = self.chart.clone().filter(|_| self.in_play());
        let library = self.lib.selection(self.selected);
        std::thread::spawn(move || {
            let (path, name) = match wish {
                Wish::This(path) => {
                    let name = path.as_deref().map(ritsu_client::skin_name);
                    let name = name.unwrap_or_else(|| ritsu_lang::tr("set.skin.argon").into());
                    (path, name)
                }
                Wish::Turn(turn) => {
                    let all = workshop::choices(&root, active.as_deref());
                    let Some(next) = next_skin(&all, pinned, turn) else {
                        return Ok(None);
                    };
                    (Some(next.path.clone()), next.name.clone())
                }
            };
            let visuals = workshop::saved_visuals(&root, path.as_deref())
                .map_err(|e| super::skin_error(path.as_deref(), &e))?;
            let sounds = match (chart, library) {
                (Some(chart), Ok(library)) => {
                    let mut audio = Audio::default();
                    audio.set_skin_sounds(visuals.sounds());
                    library.prepare_hits(0, &mut audio)?;
                    let bank = Bank::new(&chart, &library, 0, visuals.sounds(), &mut audio);
                    Some((audio.into_effects(), bank))
                }
                _ => None,
            };
            Ok(Some(Ready {
                path,
                name,
                visuals,
                sounds,
            }))
        })
    }

    fn put_on(&mut self, ready: Ready, audio: &mut Audio) -> Result<(), String> {
        if let Some(path) = &ready.path {
            workshop::edit_label(&self.lib.dir, path, &super::Action::Skin(None))?;
        }
        workshop::select_skin(&self.lib.dir, ready.path.as_deref())?;
        self.skin_source = ready.path;
        self.skins_ready = false;
        self.ui.change_visuals(ready.visuals);
        self.wear_skin();
        if let Some((effects, bank)) = ready.sounds {
            // The play may have ended in the meantime.
            if self.in_play() {
                audio.set_effects(effects);
                self.bank = bank;
            }
        }
        // The next play prepares its own again.
        self.sounds_dirty = true;
        self.ui.say(ready.name);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, Modifiers};

    fn skin(root: &std::path::Path, name: &str, colour: &str) {
        let dir = root.join("skins").join(name);
        std::fs::create_dir_all(&dir).unwrap();
        let ini = format!("[General]\nName: {name}\n[Colours]\nCombo1: {colour}\n");
        std::fs::write(dir.join("skin.ini"), ini).unwrap();
    }

    fn press(app: &mut App, ctx: &Context, key: Key) {
        press_with(app, ctx, key, Modifiers::CTRL | Modifiers::SHIFT);
    }
    fn press_with(app: &mut App, ctx: &Context, key: Key, modifiers: Modifiers) {
        let event = |pressed| Event::Key {
            key,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers,
        };
        let mut audio = Audio::default();
        let mut events = vec![event(true), event(false)];
        for _ in 0..2000 {
            let input = egui::RawInput {
                events: std::mem::take(&mut events),
                modifiers,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.skin_frame(ctx, &mut audio));
            if app.skins.job.is_none() && app.skins.ready.is_none() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("the skin never came");
    }

    #[test]
    fn the_keys_change_the_skin_in_the_middle_of_a_play() {
        let tmp = tempfile::tempdir().unwrap();
        let mut app = App::new(tmp.path().to_owned(), None).unwrap();
        for (name, colour) in [("a", "1,2,3"), ("b", "4,5,6"), ("c", "7,8,9")] {
            skin(&app.lib.dir, name, colour);
        }
        let dir = app.lib.dir.clone();
        workshop::index_skins(&dir, &dir.join("skins")).unwrap();
        let ctx = Context::default();
        let worn = |app: &App| {
            let path = app.skin_source.as_ref().unwrap();
            path.file_name().unwrap().to_string_lossy().into_owned()
        };
        app.screen = Screen::Playing;
        app.chart = Some(app.lib.load_chart(0).unwrap().into());
        let score = app.game.stats.clone();
        press(&mut app, &ctx, Key::T);
        let first = worn(&app);
        press(&mut app, &ctx, Key::T);
        let second = worn(&app);
        assert_ne!(first, second);
        press(&mut app, &ctx, Key::E);
        assert_eq!(worn(&app), first);
        for _ in 0..5 {
            let before = worn(&app);
            press(&mut app, &ctx, Key::R);
            assert_ne!(worn(&app), before);
        }
        // Without Shift too, as long as it is played.
        let before = worn(&app);
        press_with(&mut app, &ctx, Key::T, Modifiers::CTRL);
        assert_ne!(worn(&app), before);
        press_with(&mut app, &ctx, Key::E, Modifiers::CTRL);
        assert_eq!(worn(&app), before);
        app.screen = Screen::Select;
        press_with(&mut app, &ctx, Key::T, Modifiers::CTRL);
        assert_eq!(worn(&app), before, "Ctrl+T is the top bar there");
        app.screen = Screen::Playing;
        // From the settings, over the pause.
        app.screen = Screen::Paused;
        app.sounds_dirty = false;
        let c = dir.join("skins").join("c");
        for path in [Some(c), None] {
            app.command(crate::Action::Skin(path.clone()), &mut Audio::default())
                .unwrap();
            assert!(app.skins.wanted.is_some(), "read beside the play");
            press_with(&mut app, &ctx, Key::F20, Modifiers::NONE);
            assert_eq!(app.skin_source, path);
        }
        assert_eq!(app.screen, Screen::Paused);
        app.screen = Screen::Playing;
        // The play goes on as it was.
        assert_eq!(app.screen, Screen::Playing);
        assert_eq!(app.game.stats, score);
    }
}
