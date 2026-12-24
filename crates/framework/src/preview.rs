//! Song selection has its own cursor on the shared, immutable music buffer.
use super::{Audio, Player, PreparedAudio, SamplesBuffer, Source};
use std::sync::Arc;
use std::time::Duration;

/// Dropping this handle stops only the preview. The device holds a weak
/// reference so volume changes also apply while a settings panel is open.
pub struct PreviewPlayer {
    player: Arc<Player>,
    device: std::sync::Weak<()>,
    start: f64,
    duration: f64,
    /// Shares the samples with the mixer.
    music: SamplesBuffer,
}
impl PreviewPlayer {
    /// Loudness of each band right now, from low to high notes, between 0 and 1.
    pub fn levels(&self, out: &mut [f32]) {
        let (seconds, _, paused) = self.position();
        if paused {
            out.fill(0.);
        } else {
            crate::spectrum::levels(&self.music, seconds, out);
        }
    }
    pub fn position(&self) -> (f64, f64, bool) {
        (
            (self.start + self.player.get_pos().as_secs_f64()) % self.duration,
            self.duration,
            self.player.is_paused(),
        )
    }
    pub fn toggle(&self) {
        if self.player.is_paused() {
            self.player.play()
        } else {
            self.player.pause()
        }
    }
}

impl PreviewPlayer {
    pub fn finished(&self) -> bool {
        self.device.upgrade().is_none() || self.player.empty()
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
        if prepared.music.len() == 0 {
            return Err("Cannot preview an empty track".into());
        }
        let player = self.open_player()?;
        Ok(self.start_preview(player, &prepared.music, preview_ms))
    }

    fn start_preview(
        &mut self,
        player: Player,
        music: &SamplesBuffer,
        preview_ms: f64,
    ) -> PreviewPlayer {
        let first = cue(music, preview_ms);
        let samples_per_second =
            f64::from(music.channels().get()) * f64::from(music.sample_rate().get());
        let duration = music.len() as f64 / samples_per_second;
        let start = (music.len() - first.len()) as f64 / samples_per_second;
        if let Some(previous) = self.preview.upgrade() {
            previous.stop();
        }
        let player = Arc::new(player);
        self.preview = Arc::downgrade(&player);
        player.set_volume(self.music_volume * self.mix.preview);
        // Only the first pass uses the map's preview time or the user's seek.
        // Clone PCM cursors, not samples. The mixer wraps even if the UI is asleep.
        let source = rodio::source::from_iter(
            std::iter::once(first).chain(std::iter::repeat(music.clone())),
        );
        player.append(source.fade_in(Duration::from_millis(100)));
        PreviewPlayer {
            player,
            device: Arc::downgrade(&self.output.generation),
            start,
            duration,
            music: music.clone(),
        }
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
    fn preview_loops_the_whole_track_after_the_initial_cue_without_another_tick() {
        let mut audio = Audio::default();
        audio.set_volumes(1., 1.);
        let (player, mut output) = Player::new();
        let music = SamplesBuffer::new(
            1.try_into().unwrap(),
            1000.try_into().unwrap(),
            (0..2000)
                .map(|i| if i < 500 { -1. } else { 1. })
                .collect::<Vec<_>>(),
        );
        let preview = audio.start_preview(player, &music, 1500.);
        assert_eq!(preview.position().0, 1.5);
        let pcm: Vec<_> = output.by_ref().take(4700).collect();
        for end in [500, 2500, 4500] {
            assert!(pcm[end - 1] > 0. && pcm[end] < 0.);
        }
        assert!(!preview.finished());
        assert!(
            (preview.position().0 - 0.2).abs() < 0.05,
            "{:?}",
            preview.position()
        );
        drop(preview);
        assert!(output.take(100).count() < 100);
    }

    #[test]
    fn music_gain_mute_and_drop_are_independent_of_gameplay_transport() {
        let mut audio = Audio::default();
        audio.set_volumes(0.5, 0.);
        let (game, _) = Player::new();
        audio.start_player(game, track(), true);
        let (player, mut output) = Player::new();
        let preview = audio.start_preview(player, &track(), 0.);
        assert!(!preview.finished());
        preview.toggle();
        assert!(preview.position().2);
        preview.toggle();
        assert!(!preview.position().2);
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
