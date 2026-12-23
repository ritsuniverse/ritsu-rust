//! Consume the existing selection worker's debounced, validated music cache.
use crate::loading::Loader;
use ritsu_framework::{preview::PreviewPlayer, Audio};

#[derive(Default)]
pub(super) struct Preview {
    key: Option<(u64, usize, f64)>,
    player: Option<PreviewPlayer>,
}

impl Preview {
    pub(super) fn tick(
        &mut self,
        audio: &mut Audio,
        loader: &Loader,
        revision: u64,
        selected: usize,
        enabled: bool,
        preview_ms: f64,
    ) {
        let Some(prepared) = loader.preview(revision, selected).filter(|_| enabled) else {
            self.stop();
            return;
        };
        let offset = if preview_ms.is_finite() {
            preview_ms.max(-1.)
        } else {
            -1.
        };
        let key = (revision, selected, offset);
        // Retry device failures only on a fresh selection or re-entry.
        if self.key == Some(key) && !self.player.as_ref().is_some_and(PreviewPlayer::finished) {
            return;
        }
        self.stop();
        self.key = Some(key);
        self.player = audio.preview_music(prepared, offset).ok();
    }

    pub(super) fn stop(&mut self) {
        self.player = None;
        self.key = None;
    }
}
