use super::*;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

#[derive(Default, Clone)]
pub struct Bank(Arc<[Vec<Vec<Layer>>]>);
struct Layer {
    path: Option<Arc<Path>>,
    fallback: usize,
    gain: f32,
}

pub(crate) fn safe(name: &str) -> bool {
    !name.is_empty()
        && !name.contains([':', '\\'])
        && Path::new(name)
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
}
pub(crate) fn candidates(name: &str) -> Vec<String> {
    if Path::new(name).extension().is_some() {
        vec![name.into()]
    } else {
        ["wav", "ogg", "mp3"]
            .map(|ext| format!("{name}.{ext}"))
            .into()
    }
}

impl Bank {
    pub fn new<'a>(
        chart: &Chart,
        lib: &Library,
        index: usize,
        skin_sounds: impl Iterator<Item = (&'a str, &'a [u8])>,
        audio: &mut Audio,
    ) -> Self {
        audio.clear_samples();
        let base = lib.files[index]
            .parent()
            .and_then(|d| d.canonicalize().ok());
        let skin: HashMap<_, _> = skin_sounds.map(|(n, b)| (n.to_lowercase(), b)).collect();
        let mut cache = HashMap::<(String, String), Option<Arc<Path>>>::new();

        let mut resolve = |sample: &Sample| {
            let path = cache
                .entry((sample.name.clone(), sample.base.clone()))
                .or_insert_with(|| {
                    if !safe(&sample.name) {
                        return None;
                    }
                    for name in candidates(&sample.name) {
                        let path = if let Some(store) = &lib.linked {
                            store.sample(index, &name)
                        } else {
                            base.as_ref().and_then(|b| {
                                b.join(&name)
                                    .canonicalize()
                                    .ok()
                                    .filter(|p| p.starts_with(b) && p.is_file())
                            })
                        };
                        if let Some(path) = path.filter(|path| audio.prepare_sample(path).is_ok()) {
                            return Some(path.into());
                        }
                    }
                    for name in candidates(&sample.base) {
                        let name = name.to_lowercase();
                        let key = PathBuf::from("skin").join(&name);
                        if skin
                            .get(&name)
                            .is_some_and(|data| audio.prepare_sample_bytes(&key, data).is_ok())
                        {
                            return Some(key.into());
                        }
                    }
                    None
                })
                .clone();
            Layer {
                path,
                fallback: sample.layer,
                gain: sample.volume,
            }
        };
        Self(
            chart
                .samples
                .iter()
                .map(|list| {
                    list.iter()
                        .map(|node| node.iter().map(&mut resolve).collect())
                        .collect()
                })
                .collect(),
        )
    }

    pub fn play(&self, audio: &mut Audio, game: &mut Game, settings: &Settings) {
        for (i, j) in game.sounds.drain(..) {
            for layer in &self.0[i][j] {
                let gain = if settings.constant_hitsounds {
                    1.
                } else {
                    layer.gain
                } * settings.hitsound_volume;
                if !settings.beatmap_hitsounds
                    && !layer.path.as_ref().is_some_and(|p| p.starts_with("skin"))
                {
                    audio.hit_skin(layer.fallback, gain);
                    continue;
                }
                if !layer.path.as_ref().is_some_and(|p| audio.hit_file(p, gain)) {
                    audio.hit_layer(layer.fallback, gain)
                }
            }
        }
    }
}
