use crate::loading::Loader;
use ritsu_client::Transport;
use ritsu_framework::{preview::PreviewPlayer, Audio, Entrance};
#[derive(Default)]
pub(super) struct Preview {
    path: Option<std::path::PathBuf>,
    player: Option<PreviewPlayer>,
    revision: u64,
    preview_ms: f64,
    full: bool,
    /// The last song left to make room for another one.
    changing: bool,
    /// Paused by the player, for the next song that is loaded for them.
    held: bool,
}
impl Preview {
    fn same_preview(&self, path: &std::path::Path, offset: f64) -> bool {
        self.path.as_deref() == Some(path) && self.preview_ms == offset
    }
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
        rate: ritsu_framework::MusicRate,
    ) -> Result<(), String> {
        if self.revision != key.0 {
            self.rest();
            self.revision = key.0;
        }
        if matches!(cmd, Some(Transport::Start)) {
            self.full = true;
        }
        let Some((path, music, offset)) = loader.preview(key.0, key.1) else {
            // Wait for the difficulty cue before changing a shared track.
            if loader
                .upcoming(key)
                .zip(self.path.as_deref())
                .is_some_and(|(next, old)| next != old)
            {
                self.held = self.paused();
                self.player = None;
                self.path = None;
                self.changing = true;
            }
            return Ok(());
        };
        self.track(audio, path, music, offset, cmd, rate)
    }
    pub(super) fn track(
        &mut self,
        audio: &mut Audio,
        path: &std::path::Path,
        music: &ritsu_framework::PreparedAudio,
        offset: f64,
        cmd: Option<Transport>,
        rate: ritsu_framework::MusicRate,
    ) -> Result<(), String> {
        if matches!(cmd, Some(Transport::Start)) {
            self.full = true;
        }
        let same = self.same_preview(path, offset);
        let held = self.paused();
        self.held = false;
        if let (true, Some(p)) = (same && !self.full, &self.player) {
            if p.finished() {
                // The device was replaced. Natural track ends loop inside the mixer.
                let next = audio.preview_music_at_rate(music, offset, Entrance::Change, rate)?;
                if held != matches!(cmd, Some(Transport::Toggle)) {
                    next.toggle();
                }
                self.player = Some(next);
                return Ok(());
            }
            if matches!(cmd, Some(Transport::Toggle)) {
                p.toggle();
            }
            // Re-cue from the existing PCM buffer, keeping the cursor and pause
            // state. Changing the running player's clock would move the cursor.
            if matches!(cmd, Some(Transport::Seek(_))) || p.rate() != rate {
                let (at, len, paused) = p.position();
                let to = match cmd {
                    Some(Transport::Seek(sec)) => sec.clamp(0., (len - 0.01).max(0.)),
                    _ => at,
                };
                let next = audio.preview_music_at_rate(music, to * 1000., Entrance::Seek, rate)?;
                if paused {
                    next.toggle()
                }
                if let Some(before) = self.player.replace(next) {
                    before.cut();
                }
            }
            return Ok(());
        }
        // Slowly after silence, such as the end of a play.
        let entrance = if self.path.is_some() || std::mem::take(&mut self.changing) {
            Entrance::Change
        } else {
            Entrance::Arrive
        };

        let full = std::mem::take(&mut self.full);
        let cue = if full { 0. } else { offset };
        let player = audio.preview_music_at_rate(music, cue, entrance, rate)?;
        if held && !full && !matches!(cmd, Some(Transport::Toggle)) {
            player.toggle();
        }
        self.path = Some(path.to_owned());
        self.preview_ms = offset;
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

#[test]
fn preview_identity_uses_both_the_difficulty_audio_and_its_cue() {
    use std::path::Path;
    let a = Path::new("set/a.mp3");
    let preview = Preview {
        path: Some(a.to_owned()),
        preview_ms: 12000.,
        ..Default::default()
    };
    assert!(preview.same_preview(a, 12000.));
    assert!(!preview.same_preview(a, 30000.));
    assert!(!preview.same_preview(Path::new("set/b.mp3"), 12000.));
}
