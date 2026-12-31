//! A private sample bank for the active beatmap and the current draft.
use super::*;
use crate::{bank::Bank, library::Library};
use ritsu_framework::Effects;

type Prepared = (Effects, Bank);

#[derive(Default)]
pub(super) enum Preview {
    #[default]
    Idle,
    Loading(JoinHandle<Result<Prepared, String>>),
    Ready(Box<Prepared>),
    Failed,
}

impl Session {
    fn load_hits(&self, lib: &Library, selected: usize) -> Result<Preview, String> {
        let map = self.map.clone().ok_or("Missing beatmap")?;
        let row = lib.selection(selected)?;
        let sounds: Vec<_> = self
            .visuals
            .sounds()
            .map(|(n, b)| (n.to_owned(), b.to_vec()))
            .collect();
        let job = std::thread::Builder::new()
            .name("workshop-hits".into())
            .spawn(move || {
                let files = || sounds.iter().map(|(n, b)| (n.as_str(), b.as_slice()));
                let mut audio = Audio::default();
                audio.set_skin_sounds(files());
                row.prepare_hits(0, &mut audio)?;
                let bank = Bank::new(&map.chart, &row, 0, files(), &mut audio);
                Ok((audio.into_effects(), bank))
            })
            .map_err(|e| e.to_string())?;
        Ok(Preview::Loading(job))
    }

    pub(super) fn preview_hits(&mut self, lib: &Library, selected: usize, audio: &mut Audio) {
        if self.played().scene.is_some() {
            return;
        }
        if let Err(why) = self.try_hits(lib, selected, audio) {
            self.hits = Preview::Failed;
            self.panel.message = why;
        }
    }

    fn try_hits(
        &mut self,
        lib: &Library,
        selected: usize,
        audio: &mut Audio,
    ) -> Result<(), String> {
        if matches!(self.hits, Preview::Idle) {
            self.hits = self.load_hits(lib, selected)?;
        }
        if matches!(&self.hits,Preview::Loading(j) if j.is_finished()) {
            let Preview::Loading(job) = std::mem::take(&mut self.hits) else {
                unreachable!()
            };
            self.hits = Preview::Ready(Box::new(
                job.join().map_err(|_| "Could not prepare hit sounds")??,
            ));
        }
        // Both views share the same timeline. Only the edited side drives audio.
        if self.panel.playing_map() {
            if let Preview::Ready(prepared) = &mut self.hits {
                let (effects, bank) = prepared.as_mut();
                let game = &mut self.heads[0].game;
                audio.preview_effects(effects, |audio| bank.play(audio, game, &self.settings))?;
            }
        }
        Ok(())
    }
}
