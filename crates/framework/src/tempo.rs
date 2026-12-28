//! Offline waveform-similarity overlap-add for default Double Time and Half Time.
//! Keep the same duration in chart milliseconds by tagging the stretched PCM
//! with a reciprocally scaled sample rate. The normal playback clock, seeking
//! and replay controls then operate unchanged. Nightcore keeps the pitch shift.
use super::{PreparedAudio, SamplesBuffer, Source};
use ritsu_contracts::mods;
use std::time::Duration;

impl PreparedAudio {
    /// Called only on the loader, after publishing the unmodified preview.
    pub fn prepare_tempo(
        &mut self,
        config: &ritsu_contracts::profiles::PlayConfig,
        check: impl Fn() -> Result<(), String>,
    ) -> Result<(), String> {
        let bits = config.mods;
        self.tempo_music = if mods::selected(bits, mods::DT) || mods::selected(bits, mods::HT) {
            Some(stretch(&self.music, config.rate(), check)?)
        } else {
            None
        };
        Ok(())
    }
}

fn stretch(
    source: &SamplesBuffer,
    rate: f64,
    check: impl Fn() -> Result<(), String>,
) -> Result<SamplesBuffer, String> {
    let channels = usize::from(source.channels().get());
    let hz = source.sample_rate().get() as usize;
    let tagged = (hz as f64 / rate).round() as u32;
    if !(8000..=192000).contains(&hz) || channels > 8 {
        return Err("Unsupported audio format for tempo adjustment".into());
    }
    let frames = source.len() / channels;
    let length = (frames as f64 * tagged as f64 / hz as f64).round() as usize;
    if length == 0 || length * channels > 64 * 1024 * 1024 {
        return Err("Tempo-adjusted track exceeds PCM limits or is empty".into());
    }
    let hop = hz / 40;
    let overlap = hz / 125;
    let search = hz / 200;
    let mut pcm = vec![0f32; length * channels];
    let mut window = Vec::new();
    for at in (0..length).step_by(hop) {
        check()?;
        // Anchor every grain independently, so matching never accumulates drift.
        let expected = (at as f64 * hz as f64 / tagged as f64).round() as usize;
        let start = expected.saturating_sub(search);
        let mut cursor = source.clone();
        cursor
            .try_seek(Duration::from_secs_f64(start as f64 / hz as f64))
            .map_err(|e| e.to_string())?;
        let size = (hop + overlap + 2 * search) * channels;
        window.clear();
        window.extend(cursor.take(size));
        window.resize(size, 0.);
        let dest = &mut pcm[at * channels..];
        let count = (dest.len() / channels).min(overlap);
        let offset = if at == 0 {
            0
        } else {
            // Search on one channel, but slide all channels together.
            let error = |offset: usize| {
                let mut sum = 0.;
                for i in (0..count).step_by((overlap / 40).max(1)) {
                    let d = window[(offset + i) * channels] - dest[i * channels];
                    sum += d * d;
                }
                sum
            };
            let mut best = search;
            let mut min = error(best);
            let stride = (search / 40).max(1);
            for offset in (0..=2 * search).step_by(stride) {
                let cost = error(offset);
                if cost < min {
                    best = offset;
                    min = cost;
                }
            }
            for offset in best.saturating_sub(stride)..=(best + stride).min(2 * search) {
                let cost = error(offset);
                if cost < min {
                    best = offset;
                    min = cost;
                }
            }
            best
        };
        let input = &window[offset * channels..];
        let end = dest.len().min((hop + overlap) * channels);
        let mixed = if at == 0 { 0 } else { count * channels };
        for i in 0..mixed {
            let weight = (i / channels) as f32 / overlap as f32;
            dest[i] += (input[i] - dest[i]) * weight;
        }
        dest[mixed..end].copy_from_slice(&input[mixed..end]);
    }
    Ok(SamplesBuffer::new(
        source.channels(),
        tagged.try_into().unwrap(),
        pcm,
    ))
}

#[test]
fn tempo_preserves_pitch_and_map_seek_duration() {
    let hz = 48000u32;
    let original = SamplesBuffer::new(
        1u16.try_into().unwrap(),
        hz.try_into().unwrap(),
        (0..hz)
            .map(|i| (std::f32::consts::TAU * 440. * i as f32 / hz as f32).sin())
            .collect::<Vec<_>>(),
    );
    for rate in [1.5, 0.75] {
        let adjusted = stretch(&original, rate, || Ok(())).unwrap();
        assert_eq!(adjusted.total_duration(), original.total_duration());
        let output = adjusted.speed(rate as f32);
        let seconds = output.len() as f64 / f64::from(output.sample_rate().get());
        let data = output.collect::<Vec<_>>();
        let cycles = data.windows(2).filter(|p| p[0] < 0. && p[1] >= 0.).count();
        assert!((cycles as f64 / seconds - 440.).abs() < 4.);
        assert!((seconds - 1. / rate).abs() < 0.0001);
    }
}
