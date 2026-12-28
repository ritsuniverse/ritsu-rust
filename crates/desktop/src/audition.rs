use crate::loading::Loader;
use ritsu_client::Transport;
use ritsu_framework::{preview::PreviewPlayer, Audio, Entrance};
#[derive(Default)]
pub(super) struct Preview {
    path: Option<std::path::PathBuf>,
    player: Option<PreviewPlayer>,
    revision: u64,
    full: bool,
    /// The last song left to make room for another one.
    changing: bool,
    /// Paused by the player, for the next song that is loaded for them.
    held: bool,
}
impl Preview {
    fn paused(&self) -> bool {
        self.held || self.status().is_some_and(|(_, _, paused)| paused)
    }
    /// The library is read again: what was paused comes back paused.
    pub(super) fn rest(&mut self) {
        *self = Self {
            held: self.paused(),
            ..Self::default()
        };
    }
    /// Another profile is in use. The same song goes on where it is.
    pub(super) fn follow(&mut self, revision: u64) {
        self.held = self.paused();
        self.revision = revision;
    }
    pub(super) fn tick(
        &mut self,
        audio: &mut Audio,
        loader: &Loader,
        key: (u64, usize),
        cmd: Option<Transport>,
    ) -> Result<(), String> {
        if self.revision != key.0 {
            self.rest();
            self.revision = key.0;
        }
        if matches!(cmd, Some(Transport::Start)) {
            self.full = true;
        }
        let Some((path, music, offset)) = loader.preview(key.0, key.1) else {
            // Different difficulties sharing one audio file must never interrupt it.
            if loader
                .upcoming(key)
                .zip(self.path.as_deref())
                .is_some_and(|(next, old)| next != old)
            {
                self.player = None;
                self.path = None;
                self.changing = true;
            }
            return Ok(());
        };
        self.track(audio, path, music, offset, cmd)
    }
    pub(super) fn track(
        &mut self,
        audio: &mut Audio,
        path: &std::path::Path,
        music: &ritsu_framework::PreparedAudio,
        offset: f64,
        cmd: Option<Transport>,
    ) -> Result<(), String> {
        if matches!(cmd, Some(Transport::Start)) {
            self.full = true;
        }
        let same = self.path.as_deref() == Some(path);
        let held = std::mem::take(&mut self.held);
        if let (true, Some(p)) = (same && !self.full, &self.player) {
            if p.finished() {
                // The device was replaced. Natural track ends loop inside the mixer.
                self.player = Some(audio.preview_music(music, offset, Entrance::Change)?);
                return Ok(());
            }
            match cmd {
                Some(Transport::Toggle) => p.toggle(),
                Some(Transport::Seek(sec)) => {
                    let (_, len, paused) = p.position();
                    let to = sec.clamp(0., (len - 0.01).max(0.)) * 1000.;
                    let next = audio.preview_music(music, to, Entrance::Seek)?;
                    if paused {
                        next.toggle()
                    }
                    if let Some(before) = self.player.replace(next) {
                        before.cut();
                    }
                }
                _ => {}
            }
            return Ok(());
        }
        if same && !self.full {
            return Ok(());
        }
        // Slowly after silence, such as the end of a play.
        let entrance = if self.path.is_some() || std::mem::take(&mut self.changing) {
            Entrance::Change
        } else {
            Entrance::Arrive
        };
        self.path = Some(path.to_owned());
        self.player = None;
        let full = std::mem::take(&mut self.full);
        let cue = if full { 0. } else { offset };
        let player = audio.preview_music(music, cue, entrance)?;
        if held && !full && !matches!(cmd, Some(Transport::Toggle)) {
            player.toggle();
        }
        self.player = Some(player);
        Ok(())
    }
    /// The next song starts from its beginning.
    pub(super) fn play_from_start(&mut self) {
        self.full = true;
    }
    pub(super) fn levels(&self, out: &mut [f32]) {
        match &self.player {
            Some(player) => player.levels(out),
            None => out.fill(0.),
        }
    }
    pub fn status(&self) -> Option<(f64, f64, bool)> {
        self.player.as_ref().map(PreviewPlayer::position)
    }
    pub(super) fn stop(&mut self) {
        *self = Self::default();
    }
}
