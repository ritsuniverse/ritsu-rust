use super::*;
use std::collections::HashMap;
use std::path::Path;
#[derive(Default)]
pub struct Bank(Vec<Vec<Vec<Layer>>>);
#[derive(Clone)]
struct Layer {
    path: Option<PathBuf>,
    fallback: usize,
    gain: f32,
}

fn safe(name: &str) -> bool {
    !name.is_empty()
        && !name.contains([':', '\\'])
        && Path::new(name)
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)))
}
fn candidates(name: &str) -> Vec<String> {
    if Path::new(name).extension().is_some() {
        vec![name.into()]
    } else {
        ["wav", "ogg", "mp3"]
            .map(|ext| format!("{name}.{ext}"))
            .into()
    }
}

impl Bank {
    pub fn new(
        chart: &Chart,
        lib: &Library,
        index: usize,
        client: &ritsu_client::Client,
        audio: &mut Audio,
    ) -> Self {
        audio.clear_samples();
        let base = lib.files[index]
            .parent()
            .and_then(|d| d.canonicalize().ok());
        let skin: HashMap<_, _> = client
            .skin_sounds()
            .map(|(n, b)| (n.to_lowercase(), b))
            .collect();
        let mut cache = HashMap::<String, Option<PathBuf>>::new();

        let mut resolve = |sample: &Sample| {
            let path = cache
                .entry(sample.name.clone())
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
                        if let Some(path) = path {
                            if audio.prepare_sample(&path).is_ok() {
                                return Some(path);
                            }
                        }
                    }
                    for name in candidates(&sample.base) {
                        let name = name.to_lowercase();
                        let key = PathBuf::from("skin").join(&name);
                        if let Some(data) = skin.get(&name) {
                            if audio.prepare_sample_bytes(&key, data).is_ok() {
                                return Some(key);
                            }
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

    pub fn play(&self, audio: &mut Audio, game: &mut Game) {
        for (i, j) in game.sounds.drain(..) {
            for layer in &self.0[i][j] {
                if !layer
                    .path
                    .as_ref()
                    .is_some_and(|p| audio.hit_file(p, layer.gain))
                {
                    audio.hit_layer(layer.fallback, layer.gain)
                }
            }
        }
    }
}
