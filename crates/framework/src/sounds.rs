use std::fs::File;
use std::io::Cursor;
use std::path::Path;

use rodio::{Source, buffer::SamplesBuffer};

const SAMPLE_NAMES: [&str; 4] = [
    "normal-hitnormal",
    "normal-hitwhistle",
    "normal-hitfinish",
    "normal-hitclap",
];

pub(super) fn decode(path: &Path, max_samples: usize) -> Result<SamplesBuffer, String> {
    decode_checked(path, max_samples, || Ok(()))
}

pub(super) fn decode_checked(
    path: &Path,
    max_samples: usize,
    check: impl Fn() -> Result<(), String>,
) -> Result<SamplesBuffer, String> {
    let file = File::open(path)
        .map_err(|error| format!("Cannot open audio {}: {error}", path.display()))?;
    let decoder = rodio::Decoder::try_from(file)
        .map_err(|error| format!("Cannot decode audio {}: {error}", path.display()))?;
    collect_checked(decoder, max_samples, &path.display().to_string(), check)
}

pub(super) fn decode_bytes(
    bytes: &[u8],
    name: &Path,
    max_samples: usize,
) -> Result<SamplesBuffer, String> {
    if bytes.len() > 2 * 1024 * 1024 {
        return Err(format!("Sample file too large: {}", name.display()));
    }
    let decoder = rodio::Decoder::new(Cursor::new(bytes.to_vec()))
        .map_err(|error| format!("Cannot decode audio {}: {error}", name.display()))?;
    collect_samples(decoder, max_samples, &name.display().to_string())
}

fn collect_samples(
    decoder: impl Source,
    max_samples: usize,
    name: &str,
) -> Result<SamplesBuffer, String> {
    collect_checked(decoder, max_samples, name, || Ok(()))
}

fn collect_checked(
    mut decoder: impl Source,
    max_samples: usize,
    name: &str,
    check: impl Fn() -> Result<(), String>,
) -> Result<SamplesBuffer, String> {
    let channels = decoder.channels();
    let sample_rate = decoder.sample_rate();
    let mut samples = Vec::new();
    while samples.len() <= max_samples {
        check()?;
        let chunk = (max_samples + 1 - samples.len()).min(16384);
        let end = samples.len() + chunk;
        samples.extend(decoder.by_ref().take(chunk));
        if samples.len() < end {
            break;
        }
    }
    if samples.len() > max_samples {
        return Err(format!("Audio exceeds the decoded sample limit: {name}"));
    }
    if samples.is_empty() {
        return Err(format!("Audio contains no samples: {name}"));
    }
    Ok(SamplesBuffer::new(channels, sample_rate, samples))
}

pub(super) fn prepare(dir: &Path, fallback: &[SamplesBuffer; 4]) -> [SamplesBuffer; 4] {
    let Ok(dir) = dir.canonicalize() else {
        return fallback.clone();
    };
    std::array::from_fn(|index| {
        for extension in ["wav", "ogg", "mp3"] {
            let path = dir.join(format!("{}.{extension}", SAMPLE_NAMES[index]));
            if let Ok(path) = path.canonicalize()
                && path.starts_with(&dir)
                && path.is_file()
            {
                // Individual effects are short. Cap custom samples at 2 MiB.
                match decode(&path, 512 * 1024) {
                    Ok(sample) => return sample,
                    Err(error) => eprintln!("{error}; using skin or stock hitsound"),
                }
            }
        }
        fallback[index].clone()
    })
}

pub(super) fn load_skin<'a>(
    files: impl Iterator<Item = (&'a str, &'a [u8])>,
) -> [SamplesBuffer; 4] {
    const EXTENSIONS: [&str; 3] = ["wav", "ogg", "mp3"];
    const MAX_FILE_BYTES: usize = 2 * 1024 * 1024;
    let mut candidates = [[None; 3]; 4];
    for (name, bytes) in files {
        if bytes.len() > MAX_FILE_BYTES {
            continue;
        }
        let name = name
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(name)
            .to_ascii_lowercase();
        let Some((stem, extension)) = name.rsplit_once('.') else {
            continue;
        };
        if let Some(index) = SAMPLE_NAMES.iter().position(|sample| *sample == stem)
            && let Some(format) = EXTENSIONS
                .iter()
                .position(|candidate| *candidate == extension)
        {
            candidates[index][format].get_or_insert(bytes);
        }
    }

    std::array::from_fn(|index| {
        for bytes in candidates[index].into_iter().flatten() {
            if let Ok(decoder) = rodio::Decoder::new(Cursor::new(bytes.to_vec()))
                && let Ok(samples) = collect_samples(decoder, 512 * 1024, SAMPLE_NAMES[index])
            {
                return samples;
            }
        }
        stock(index)
    })
}

/// Four original, synthesized stock effects. The normal sound has a short
/// percussive transient, with separate tonal/noise layers for whistle,
/// finish and clap additions. All samples fade in and out at the boundaries.
pub(super) fn stock(index: usize) -> SamplesBuffer {
    const RATE: u32 = 44_100;
    let length = [0.075, 0.095, 0.13, 0.09][index];
    let mut random = 0x7f4a_7c15u32;
    let mut previous_noise = 0.0;
    let samples = (0..(RATE as f32 * length) as u32)
        .map(|n| {
            let t = n as f32 / RATE as f32;
            random ^= random << 13;
            random ^= random >> 17;
            random ^= random << 5;
            let noise = random as f32 / u32::MAX as f32 * 2.0 - 1.0;
            let high_noise = noise - previous_noise * 0.7;
            previous_noise = noise;
            let sine = |frequency: f32| (t * frequency * std::f32::consts::TAU).sin();
            let envelope = |decay: f32| (-t * decay).exp();
            let attack = (t / 0.001).min(1.0);
            let release = ((length - t) / 0.006).clamp(0.0, 1.0);
            let value = match index {
                0 => 0.17 * sine(510.0) * envelope(95.0) + 0.12 * high_noise * envelope(140.0),
                1 => 0.10 * sine(2000.0) * envelope(50.0) + 0.05 * sine(2800.0) * envelope(55.0),
                2 => 0.14 * sine(210.0) * envelope(24.0) + 0.08 * sine(610.0) * envelope(35.0),
                _ => {
                    0.12 * high_noise * (envelope(80.0) + (-(t - 0.014).abs() * 200.0).exp() * 0.6)
                }
            };
            attack * release * value
        })
        .collect::<Vec<_>>();
    SamplesBuffer::new(1.try_into().unwrap(), RATE.try_into().unwrap(), samples)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_hits_are_finite_distinct_and_fade_at_boundaries() {
        let samples: Vec<Vec<f32>> = (0..4).map(|index| stock(index).collect()).collect();
        for sample in &samples {
            assert_eq!(sample[0], 0.0);
            assert!(sample.last().unwrap().abs() < 0.01);
            assert!(
                sample
                    .iter()
                    .all(|value| value.is_finite() && value.abs() < 0.5)
            );
            assert!(sample.iter().any(|value| value.abs() > 0.03));
        }
        for index in 1..samples.len() {
            assert_ne!(samples[index], samples[0]);
        }
    }

    #[test]
    fn map_wav_overrides_skin_and_missing_layers_fall_back_to_stock() {
        let path = std::env::temp_dir().join(format!(
            "ritsu-sample-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&path).unwrap();
        let file = path.join("normal-hitwhistle.wav");

        // Four signed 16-bit mono samples at 8 kHz in a PCM RIFF/WAV.
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend(44_u32.to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16_u32.to_le_bytes());
        wav.extend(1_u16.to_le_bytes());
        wav.extend(1_u16.to_le_bytes());
        wav.extend(8000_u32.to_le_bytes());
        wav.extend(16000_u32.to_le_bytes());
        wav.extend(2_u16.to_le_bytes());
        wav.extend(16_u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend(8_u32.to_le_bytes());
        for sample in [0_i16, 8192, -8192, 0] {
            wav.extend(sample.to_le_bytes());
        }
        std::fs::write(&file, &wav).unwrap();

        let mut loader = crate::Audio::default();
        loader.prepare_music(&file).unwrap();
        let original = loader.into_prepared().unwrap();
        assert!(original.decoded_bytes() >= 4 * size_of::<f32>());

        let mut skin_wav = wav;
        skin_wav[46..48].copy_from_slice(&4096_i16.to_le_bytes());
        let fallback = load_skin(
            [
                ("NORMAL-HITNORMAL.WAV", skin_wav.as_slice()),
                ("normal-hitwhistle.wav", skin_wav.as_slice()),
                ("normal-hitfinish.wav", b"invalid".as_slice()),
            ]
            .into_iter(),
        );
        assert_eq!(
            fallback[1].clone().collect::<Vec<_>>(),
            [0.0, 0.125, -0.25, 0.0]
        );
        let samples = prepare(&path, &fallback);
        // A replacement may have the same path and size as its predecessor.
        std::fs::write(&file, &skin_wav).unwrap();
        let mut loader = crate::Audio::default();
        loader.prepare_music(&file).unwrap();
        assert_eq!(loader.prepared_music.clone().unwrap().nth(1), Some(0.125));
        assert_eq!(original.music.clone().nth(1), Some(0.25));
        std::fs::remove_file(&file).unwrap();
        assert!(loader.prepare_music(&file).is_err());
        assert!(loader.into_prepared().is_err());
        std::fs::remove_dir(path).unwrap();

        for (index, sample) in samples.into_iter().enumerate() {
            if index == 0 {
                assert_eq!(sample.sample_rate().get(), 8000);
                assert_eq!(sample.collect::<Vec<_>>(), [0.0, 0.125, -0.25, 0.0]);
            } else if index == 1 {
                assert_eq!(sample.sample_rate().get(), 8000);
                assert_eq!(sample.collect::<Vec<_>>(), [0.0, 0.25, -0.25, 0.0]);
            } else {
                assert_eq!(sample.collect::<Vec<_>>(), stock(index).collect::<Vec<_>>());
            }
        }
    }

    #[test]
    fn invalid_sample_directory_uses_complete_stock_set() {
        let fallback = std::array::from_fn(stock);
        let actual = prepare(Path::new("nonexistent-ritsu-hitsounds-test"), &fallback);
        for (index, sample) in actual.into_iter().enumerate() {
            assert_eq!(sample.collect::<Vec<_>>(), stock(index).collect::<Vec<_>>());
        }
    }
}

#[test]
fn fragmented_library_audio() {
    let Some(file) = std::env::var_os("RITSU_TEST_FRAGMENTED_MP4") else {
        return;
    };
    let samples = decode(Path::new(&file), 60_000_000).unwrap();
    let seconds = samples.total_duration().unwrap().as_secs_f64();
    eprintln!("Decoded {seconds:.2} seconds");
    assert!((186.0..190.0).contains(&seconds));
}

#[test]
fn superseded_music_decode_stops_between_chunks() {
    let calls = std::cell::Cell::new(0);
    let wave = SamplesBuffer::new(
        1.try_into().unwrap(),
        44100.try_into().unwrap(),
        vec![0.; 65536],
    );
    let result = collect_checked(wave, 65536, "test", || {
        calls.set(calls.get() + 1);
        if calls.get() == 2 {
            Err("cancelled".into())
        } else {
            Ok(())
        }
    });
    assert_eq!(result.err().as_deref(), Some("cancelled"));
    assert_eq!(calls.get(), 2);
}
