use super::*;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

#[derive(Default, Clone)]
pub struct Bank {
    nodes: Arc<[Vec<Vec<Layer>>]>,
    positions: Arc<[f32]>,
    presses: Option<Arc<HitSounder>>,
    /// The skin has a sound for a lost combo.
    own_break: bool,
}

// Hit Sounder adapted from Torii / osu! (ppy Pty Ltd, MIT).
struct HitSounder {
    starts: Vec<f64>,
    sections: Vec<(f64, usize)>,
    fixed: Option<usize>,
    fallback: [Layer; 3],
}

impl HitSounder {
    fn nearest(&self, ms: f64) -> Option<usize> {
        let i = self.starts.partition_point(|&start| start < ms);
        (i.saturating_sub(1)..(i + 1).min(self.starts.len()))
            .min_by(|&a, &b| {
                (self.starts[a] - ms)
                    .abs()
                    .total_cmp(&(self.starts[b] - ms).abs())
            })
            .filter(|&j| (self.starts[j] - ms).abs() <= 200.)
    }

    fn bank(&self, ms: f64) -> usize {
        self.fixed.unwrap_or_else(|| {
            let i = self.sections.partition_point(|&(time, _)| time <= ms);
            self.sections[..i].last().map_or(0, |&(_, bank)| bank)
        })
    }

    fn samples<'a>(&'a self, bank: &'a Bank, ms: f64) -> &'a [Layer] {
        self.nearest(ms)
            .and_then(|i| bank.nodes[i].first())
            .filter(|layers| !layers.is_empty())
            .map_or_else(
                || std::slice::from_ref(&self.fallback[self.bank(ms)]),
                Vec::as_slice,
            )
    }
}
const BREAK: &str = "skin/combobreak";
pub(crate) const FAIL: &str = "skin/failsound";
struct Layer {
    tick: bool,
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
        let break_key = Path::new(BREAK);
        let own_break = candidates("combobreak").iter().any(|name| {
            skin.get(name)
                .is_some_and(|bytes| audio.prepare_sample_bytes(break_key, bytes).is_ok())
        });
        // Only skins have one.
        for name in candidates("failsound") {
            if skin
                .get(&name)
                .is_some_and(|bytes| audio.prepare_sample_bytes(Path::new(FAIL), bytes).is_ok())
            {
                break;
            }
        }
        let mut cache = HashMap::<(String, String), Option<Arc<Path>>>::new();

        let mut resolve = |sample: &Sample| {
            let path = cache
                .entry((sample.name.clone(), sample.base.clone()))
                .or_insert_with(|| {
                    if !safe(&sample.name) {
                        return None;
                    }
                    for name in candidates(&sample.name) {
                        let path = if let Some(store) = lib.linked_for(index) {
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
                tick: sample.base.ends_with("-slidertick"),
                fallback: sample.layer,
                gain: sample.volume,
            }
        };
        let nodes = chart
            .samples
            .iter()
            .map(|list| {
                list.iter()
                    .map(|node| node.iter().map(&mut resolve).collect())
                    .collect()
            })
            .collect();
        let presses = chart.config.active("HS").then(|| {
            let fixed = (chart.config.value("HS", "bank") as usize)
                .checked_sub(1)
                .filter(|&n| n < 3);
            Arc::new(HitSounder {
                starts: if chart.config.value("HS", "use_note_samples") != 0. {
                    chart.objects.iter().map(|o| o.start).collect()
                } else {
                    Vec::new()
                },
                sections: chart
                    .sound_banks
                    .iter()
                    .map(|(ms, name)| {
                        (
                            *ms,
                            match name.as_str() {
                                "soft" => 1,
                                "drum" => 2,
                                _ => 0,
                            },
                        )
                    })
                    .collect(),
                fixed,
                fallback: ["normal", "soft", "drum"].map(|set| {
                    let name = format!("{set}-hitnormal");
                    resolve(&Sample {
                        base: name.clone(),
                        name,
                        volume: 1.,
                        layer: 0,
                    })
                }),
            })
        });
        Self {
            nodes,
            own_break,
            presses,
            positions: chart
                .objects
                .iter()
                .map(|o| (o.pos[0] / 256. - 1.).clamp(-1., 1.))
                .collect(),
        }
    }
    fn layers(&self, i: usize, j: usize, settings: &Settings) -> impl Iterator<Item = &Layer> {
        let ticks = settings.slider_tick_sounds;
        self.nodes[i][j]
            .iter()
            .filter(move |layer| (j != 0 || self.presses.is_none()) && (ticks || !layer.tick))
    }

    pub fn play(&self, audio: &mut Audio, game: &mut Game, settings: &Settings) {
        if game.take_combo_break(settings.first_combo_break) {
            if self.own_break {
                audio.hit_file(Path::new(BREAK), 1.);
            } else {
                audio.miss(settings.miss_sound);
            }
        }
        let mut play = |layer: &Layer, pan: f32| {
            let gain = if settings.constant_hitsounds {
                1.
            } else {
                layer.gain
            };
            if !settings.beatmap_hitsounds
                && !layer.path.as_ref().is_some_and(|p| p.starts_with("skin"))
            {
                audio.hit_skin_at(layer.fallback, gain, pan);
            } else if !layer
                .path
                .as_ref()
                .is_some_and(|p| audio.hit_file_at(p, gain, pan))
            {
                audio.hit_layer_at(layer.fallback, gain, pan)
            }
        };
        if let Some(hs) = &self.presses {
            for ms in game.sound_presses.drain(..) {
                for sample in hs.samples(self, ms) {
                    play(
                        sample,
                        hs.nearest(ms)
                            .and_then(|i| self.positions.get(i))
                            .copied()
                            .unwrap_or_default(),
                    );
                }
            }
        }
        for (i, j) in game.sounds.drain(..) {
            for layer in self.layers(i, j, settings) {
                play(layer, self.positions[i]);
            }
        }
    }
}

#[test]
fn hit_sounder_borrows_heads_and_preserves_nested_samples() {
    let dir = tempfile::tempdir().unwrap();
    let app = App::new(dir.path().to_owned(), None).unwrap();
    let mut config = ritsu_contracts::profiles::PlayConfig::standard(0);
    config.toggle("HS");
    let mut chart = Chart::load_with_config(&app.lib.files[0], None, &config).unwrap();
    chart.sound_banks = vec![(1000., "soft".into()), (1500., "drum".into())];
    let mut audio = Audio::default();
    let bank = Bank::new(&chart, &app.lib, 0, std::iter::empty(), &mut audio);
    let hs = bank.presses.as_ref().unwrap();
    assert_eq!(hs.bank(999.), 0);
    assert_eq!(hs.bank(1100.), 1);
    assert_eq!(hs.bank(1500.), 2);
    let start = chart.objects[0].start;
    assert_eq!(hs.nearest(start - 200.), Some(0));
    assert_eq!(hs.nearest(start - 201.), None);
    let settings = Settings {
        slider_tick_sounds: true,
        ..Default::default()
    };
    let i = chart
        .samples
        .iter()
        .position(|nodes| nodes.len() > 2)
        .unwrap();
    assert_eq!(bank.layers(i, 0, &settings).count(), 0);
    assert_eq!(
        hs.samples(&bank, chart.objects[i].start).len(),
        chart.samples[i][0].len()
    );
    assert_eq!(
        bank.layers(i, 1, &settings).count(),
        chart.samples[i][1].len()
    );
    let mut game = Game::prepared(&chart);
    for keys in [1, 1, 0, 2] {
        game.step(
            &chart,
            Frame {
                ms: 10.,
                keys,
                ..Default::default()
            },
        );
    }
    assert_eq!(game.sound_presses, vec![10., 10.]);
    bank.play(&mut audio, &mut game, &settings);
    assert!(game.sound_presses.is_empty());
    assert_eq!(game.stats.score, 0);
}
#[test]
fn slider_ticks_are_opt_in_without_muting_edges() {
    let dir = tempfile::tempdir().unwrap();
    let app = App::new(dir.path().to_owned(), None).unwrap();
    let chart = Chart::load(&app.lib.files[0]).unwrap();
    let bank = Bank::new(
        &chart,
        &app.lib,
        0,
        std::iter::empty(),
        &mut Audio::default(),
    );
    let mut settings = Settings::default();
    let mut ticks = 0;
    let mut edges = 0;
    for (i, nodes) in chart.samples.iter().enumerate() {
        if nodes.len() < 3 {
            continue;
        }
        for (j, node) in nodes.iter().enumerate() {
            let count = bank.layers(i, j, &settings).count();
            if j == 0 || j + 1 == nodes.len() {
                assert_eq!(count, node.len());
                edges += count;
            }
            ticks += node.len() - count;
            settings.slider_tick_sounds = true;
            assert_eq!(bank.layers(i, j, &settings).count(), node.len());
            settings.slider_tick_sounds = false;
        }
    }
    assert!(edges >= 2 && ticks > 0);
}

#[test]
fn a_skin_keeps_its_own_miss_and_ritsu_has_one_for_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let app = App::new(dir.path().to_owned(), None).unwrap();
    let chart = Chart::load(&app.lib.files[0]).unwrap();
    let own = |files: &[(&str, &[u8])]| {
        let mut audio = Audio::default();
        Bank::new(&chart, &app.lib, 0, files.iter().copied(), &mut audio).own_break
    };
    // One millisecond of silence.
    let mut wav = b"RIFF\x54\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\x30\0\0\0".to_vec();
    wav.extend([0; 48]);
    assert!(!own(&[]));
    assert!(own(&[("ComboBreak.wav", &wav)]));
    assert!(!own(&[("combobreak.wav", b"nothing")]), "a broken file");
}
