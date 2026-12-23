//! Song selection has its own cursor on the shared, immutable music buffer.
use super::{Audio, Player, PreparedAudio, SamplesBuffer, Source};
use std::sync::Arc;
use std::time::Duration;

/// Dropping this handle stops only the preview. The device holds a weak
/// reference so volume changes also apply while a settings panel is open.
pub struct PreviewPlayer(Arc<Player>, std::sync::Weak<()>);

impl PreviewPlayer {
    pub fn finished(&self) -> bool {
        self.1.upgrade().is_none() || self.0.empty()
    }
}

fn cue(music: &SamplesBuffer, preview_ms: f64) -> SamplesBuffer {
    let mut samples = music.clone();
    let duration = samples.total_duration().unwrap_or_default();
    let offset = Duration::try_from_secs_f64(preview_ms / 1000.)
        .ok()
        .filter(|&t| t < duration)
        .unwrap_or_else(|| duration.mul_f64(0.4));
    // SamplesBuffer seeks in constant time without touching the mixer or disk.
    if samples.try_seek(offset).is_err() || samples.len() == 0 {
        return music.clone();
    }
    samples
}

impl Audio {
    pub fn preview_music(
        &mut self,
        prepared: &PreparedAudio,
        preview_ms: f64,
    ) -> Result<PreviewPlayer, String> {
        let player = self.open_player()?;
        Ok(self.start_preview(player, cue(&prepared.music, preview_ms)))
    }

    fn start_preview(&mut self, player: Player, samples: SamplesBuffer) -> PreviewPlayer {
        if let Some(previous) = self.preview.upgrade() {
            previous.stop();
        }
        let player = Arc::new(player);
        self.preview = Arc::downgrade(&player);
        player.set_volume(self.music_volume * self.mix.preview);
        player.append(samples.fade_in(Duration::from_millis(100)));
        PreviewPlayer(player, Arc::downgrade(&self.output.generation))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track() -> SamplesBuffer {
        SamplesBuffer::new(
            1.try_into().unwrap(),
            1000.try_into().unwrap(),
            vec![1.; 2000],
        )
    }

    #[test]
    fn seek_uses_preview_time_or_forty_percent_without_consuming_the_original() {
        let original = track();
        for bad in [-1., 2000., f64::NAN, f64::INFINITY, f64::MAX] {
            assert_eq!(cue(&original, bad).len(), 1200);
        }
        assert_eq!(cue(&original, 0.).len(), 2000);
        assert_eq!(cue(&original, 500.).len(), 1500);
        assert_eq!(original.len(), 2000);
    }

    #[test]
    fn music_gain_mute_and_drop_are_independent_of_gameplay_transport() {
        let mut audio = Audio::default();
        audio.set_volumes(0.5, 0.);
        let (game, _) = Player::new();
        audio.start_player(game, track(), true);
        let (player, mut output) = Player::new();
        let preview = audio.start_preview(player, track());
        assert!(!preview.finished());
        assert!(output.by_ref().take(200).any(|s| s == 0.5));
        audio.set_volumes(0., 1.);
        assert!(output.by_ref().skip(100).take(100).all(|s| s == 0.));
        audio.set_volumes(0.25, 0.);
        assert!(output.by_ref().take(200).any(|s| s == 0.25));
        drop(preview);
        assert!(output.take(100).count() < 100);
        assert!(audio.music.as_ref().unwrap().is_paused());
        assert_eq!(audio.position_ms(), 0.);
    }
}
