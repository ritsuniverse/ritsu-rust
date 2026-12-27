//! Runs the guides around each frame, and remembers which ones were seen. They
//! are the same for every profile of this computer.
use super::{library, App, Screen};
use egui::Context;
use ritsu_client::Around;
use ritsu_contracts::Action;
use ritsu_framework::Audio;
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Guides {
    /// Without a file there are no guides: captures and tests.
    file: Option<PathBuf>,
    /// The replay was paused for a guide, not by the player.
    held: bool,
}

impl App {
    pub(super) fn start_guides(&mut self, file: PathBuf) {
        let seen = std::fs::read(&file).ok();
        let seen = seen.and_then(|bytes| serde_json::from_slice::<Vec<String>>(&bytes).ok());
        self.ui.start_guides(seen.unwrap_or_default());
        self.guides.file = Some(file);
    }

    #[cfg(test)]
    pub(super) fn has_guides(&self) -> bool {
        self.guides.file.is_some()
    }
    /// Another profile was opened: the guides go on.
    pub(super) fn keep_guides(&mut self, old: &mut Self) {
        if let Some(file) = old.guides.file.take() {
            self.start_guides(file);
        }
    }

    fn around(&self) -> Around<'_> {
        let sessions = self.catch.is_some() || self.mania.is_some() || self.practice.is_some();
        let windows = self.sessions.open() || self.analysis.is_some();
        Around {
            screen: self.screen,
            replay: self.playback.is_some(),
            launching: self.launch.is_some(),
            searching: self.commands.is_open(),
            elsewhere: sessions
                || windows
                || self.editor.is_some()
                || self.loader.pending() && self.launch.is_none(),
            workshop: self.workshop.as_ref().map(|session| session.panel.place()),
            busy: self.link.busy() || self.bot.is_some(),
            selected: self.selected,
            config: &self.config,
            settings: &self.settings,
        }
    }

    pub(super) fn guided_frame(&mut self, ctx: &Context, audio: &mut Audio) {
        let Some(file) = self.guides.file.clone() else {
            return self.frame(ctx, audio);
        };
        // The guide does not own the program: it is lent for each call.
        let mut ui = std::mem::take(&mut self.ui);
        ui.guide_begin(ctx, &self.around());
        self.ui = ui;
        self.frame(ctx, audio);
        let mut ui = std::mem::take(&mut self.ui);
        let news = ui.guide_end(ctx, &self.around());
        self.ui = ui;
        if news.off {
            self.settings.guides.open = false;
            self.unsaved = true;
        }
        if let Some(seen) = news.seen {
            let bytes = serde_json::to_vec(&seen).unwrap_or_default();
            if let Err(error) = library::atomic(&file, &bytes) {
                self.ui.warn(format!("Guides not saved · {error}"));
            }
        }
        self.hold_replay(audio);
    }

    fn hold_replay(&mut self, audio: &mut Audio) {
        let wanted = self.playback.is_some() && self.ui.guide_holds_replay();
        let command = if wanted && !self.guides.held && self.screen == Screen::Playing {
            Action::Pause
        } else if !wanted && self.guides.held {
            self.guides.held = false;
            if self.playback.is_none() || self.screen != Screen::Paused {
                return;
            }
            Action::Resume
        } else {
            return;
        };
        self.guides.held = wanted;
        if let Err(error) = self.command(command, audio) {
            self.ui.warn(error);
        }
    }
}
