use std::fs::File;
use std::path::Path;

use rodio::{Source, buffer::SamplesBuffer};

const SAMPLE_NAMES: [&str; 4] = [
    "normal-hitnormal",
    "normal-hitwhistle",
    "normal-hitfinish",
    "normal-hitclap",
];

pub(super) fn decode(path: &Path, max_samples: usize) -> Result<SamplesBuffer, String> {
    let file = File::open(path)
        .map_err(|error| format!("Cannot open audio {}: {error}", path.display()))?;
    let decoder = rodio::Decoder::try_from(file)
        .map_err(|error| format!("Cannot decode audio {}: {error}", path.display()))?;
    let channels = decoder.channels();
    let sample_rate = decoder.sample_rate();
    let samples: Vec<_> = decoder.take(max_samples + 1).collect();
    if samples.len() > max_samples {
        return Err(format!(
            "Audio exceeds the decoded sample limit: {}",
            path.display()
        ));
    }
    if samples.is_empty() {
        return Err(format!("Audio contains no samples: {}", path.display()));
    }
    Ok(SamplesBuffer::new(channels, sample_rate, samples))
}

pub(super) fn prepare(dir: &Path) -> [SamplesBuffer; 4] {
    std::array::from_fn(|index| {
        for extension in ["wav", "ogg", "mp3"] {
            let path = dir.join(format!("{}.{extension}", SAMPLE_NAMES[index]));
            if path.is_file() {
                // Individual effects are short. Cap custom samples at 2 MiB.
                match decode(&path, 512 * 1024) {
                    Ok(sample) => return sample,
                    Err(error) => eprintln!("{error}; using stock hitsound"),
                }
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
    fn valid_custom_wav_replaces_only_the_named_effect() {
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
        std::fs::write(&file, wav).unwrap();

        let samples = prepare(&path);
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(path).unwrap();

        for (index, sample) in samples.into_iter().enumerate() {
            if index == 1 {
                assert_eq!(sample.sample_rate().get(), 8000);
                assert_eq!(sample.collect::<Vec<_>>(), [0.0, 0.25, -0.25, 0.0]);
            } else {
                assert_eq!(sample.collect::<Vec<_>>(), stock(index).collect::<Vec<_>>());
            }
        }
    }

    #[test]
    fn invalid_sample_directory_uses_complete_stock_set() {
        let actual = prepare(Path::new("nonexistent-ritsu-hitsounds-test"));
        for (index, sample) in actual.into_iter().enumerate() {
            assert_eq!(sample.collect::<Vec<_>>(), stock(index).collect::<Vec<_>>());
        }
    }
}
