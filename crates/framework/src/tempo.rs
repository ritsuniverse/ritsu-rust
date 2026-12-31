//! Waveform-similarity overlap-add for speed mods.
//! Keep the same duration in chart milliseconds by tagging the stretched PCM
//! with a reciprocally scaled sample rate. The normal playback clock, seeking
//! and replay controls then operate unchanged. NC/DC use a fixed pitch factor.
use super::{PreparedAudio, SamplesBuffer, Source};
use ritsu_contracts::mods;
use rodio::{ChannelCount, SampleRate};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MusicRate {
    pub(crate) speed: f32,
    pitch: f32,
}

impl MusicRate {
    pub const NORMAL: Self = Self {
        speed: 1.,
        pitch: 1.,
    };
    pub fn standard(config: &ritsu_contracts::profiles::PlayConfig) -> Self {
        let pitch = if config.active("DC") {
            0.75
        } else if config.active("NC") {
            1.5
        } else {
            1.
        };
        Self {
            speed: config.rate() as f32,
            pitch,
        }
    }
    pub fn native(bits: u32, speed: f64) -> Self {
        Self {
            speed: speed as f32,
            pitch: if mods::selected(bits, mods::NC) {
                1.5
            } else {
                1.
            },
        }
    }
    pub(crate) fn tempo(self) -> f64 {
        f64::from(self.speed) / f64::from(self.pitch)
    }
}
use std::time::Duration;

impl PreparedAudio {
    /// Called only on the loader, after publishing the unmodified preview.
    pub fn prepare_tempo(
        &mut self,
        config: &ritsu_contracts::profiles::PlayConfig,
        check: impl Fn() -> Result<(), String>,
    ) -> Result<(), String> {
        let tempo = MusicRate::standard(config).tempo();
        self.tempo_music = if tempo != 1. {
            Some(stretch(&self.music, tempo, check)?)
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
        blend(dest, &window, channels, hz, at == 0);
    }
    Ok(SamplesBuffer::new(
        source.channels(),
        tagged.try_into().unwrap(),
        pcm,
    ))
}

fn blend(dest: &mut [f32], window: &[f32], channels: usize, hz: usize, first: bool) {
    let (hop, overlap, search) = (hz / 40, hz / 125, hz / 200);
    let count = (dest.len() / channels).min(overlap);
    let offset = if first {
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
    let mixed = if first { 0 } else { count * channels };
    for i in 0..mixed {
        let weight = (i / channels) as f32 / overlap as f32;
        dest[i] += (input[i] - dest[i]) * weight;
    }
    dest[mixed..end].copy_from_slice(&input[mixed..end]);
}

/// Streaming variant for previews and native play. Allocate the two scratch
/// buffers once, then retain only the overlap and the next search window.
pub(super) struct Stream<S> {
    input: S,
    hz: usize,
    tagged: SampleRate,
    channels: ChannelCount,
    window: Vec<f32>,
    grain: Vec<f32>,
    start: usize,
    at: usize,
    pos: usize,
    left: usize,
}

impl<S: Source> Stream<S> {
    pub(super) fn new(input: S, tempo: f64, samples: Option<usize>) -> Self {
        let hz = input.sample_rate().get() as usize;
        let channels = input.channels();
        let c = channels.get() as usize;
        let tagged = (hz as f64 / tempo).round().max(1.) as u32;
        let left = samples.map_or(usize::MAX, |n| {
            ((n / c) as f64 * tagged as f64 / hz as f64).round() as usize * c
        });
        let size = if tagged as usize == hz || hz < 200 {
            0
        } else {
            (hz / 40 + hz / 125) * c
        };
        Self {
            input,
            hz,
            tagged: tagged.try_into().unwrap(),
            channels,
            window: Vec::with_capacity(size + if size == 0 { 0 } else { 2 * (hz / 200) * c }),
            grain: vec![0.; size],
            start: 0,
            at: 0,
            pos: hz / 40 * c,
            left,
        }
    }
    fn refill(&mut self) {
        let c = self.channels.get() as usize;
        let hop = self.hz / 40;
        let search = self.hz / 200;
        let expected =
            (self.at as f64 * self.hz as f64 / self.tagged.get() as f64).round() as usize;
        let start = expected.saturating_sub(search);
        let advance = (start - self.start) * c;
        let used = advance.min(self.window.len());
        self.window.drain(..used);
        if advance > used {
            self.input.by_ref().nth(advance - used - 1);
        }
        let size = self.grain.len() + 2 * search * c;
        self.window
            .extend(self.input.by_ref().take(size - self.window.len()));
        self.window.resize(size, 0.);
        self.grain.copy_within(hop * c.., 0);
        blend(&mut self.grain, &self.window, c, self.hz, self.at == 0);
        self.start = start;
        self.at += hop;
        self.pos = 0;
    }
    pub(super) fn remaining(&self) -> usize {
        self.left
    }
}
impl<S: Source> Iterator for Stream<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.left == 0 {
            return None;
        }
        self.left -= 1;
        if self.grain.is_empty() {
            return self.input.next();
        }
        if self.pos == self.hz / 40 * self.channels.get() as usize {
            self.refill();
        }
        self.pos += 1;
        Some(self.grain[self.pos - 1])
    }
}
impl<S: Source> Source for Stream<S> {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        self.channels
    }
    fn sample_rate(&self) -> SampleRate {
        self.tagged
    }
    fn total_duration(&self) -> Option<Duration> {
        self.input.total_duration()
    }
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

#[test]
fn preview_and_gameplay_keep_the_mod_pitch_at_custom_speeds() {
    use ritsu_contracts::profiles::PlayConfig;
    let hz = 48000u32;
    let original = SamplesBuffer::new(
        2.try_into().unwrap(),
        hz.try_into().unwrap(),
        (0..hz)
            .flat_map(|i| {
                let v = (std::f32::consts::TAU * 440. * i as f32 / hz as f32).sin();
                [v, -v]
            })
            .collect::<Vec<_>>(),
    );
    for (code, speed, expected) in [
        ("DT", 1.05, 440.),
        ("DT", 1.5, 440.),
        ("HT", 0.95, 440.),
        ("HT", 0.5, 440.),
        ("NC", 1.05, 660.),
        ("NC", 1.5, 660.),
        ("DC", 0.95, 330.),
        ("DC", 0.75, 330.),
    ] {
        let mut config = PlayConfig::standard(0);
        config.toggle(code);
        config.set_value(code, "speed_change", speed);
        let rate = MusicRate::standard(&config);
        assert_eq!(rate.speed, speed as f32);
        if code != "DC" {
            assert_eq!(rate, MusicRate::native(config.mods, speed));
        }
        let mut stream =
            Stream::new(original.clone(), rate.tempo(), Some(original.len())).speed(rate.speed);
        let mut offline = stretch(&original, rate.tempo(), || Ok(()))
            .unwrap()
            .speed(rate.speed);
        for source in [&mut stream as &mut dyn Source, &mut offline] {
            let freq = source.sample_rate().get() as f64;
            let data: Vec<_> = source.collect();
            let seconds = data.len() as f64 / (2. * freq);
            assert!((seconds - 1. / speed).abs() < 0.0001);
            assert!(data.as_chunks::<2>().0.iter().all(|p| p[0] == -p[1]));
            let cycles = data
                .windows(3)
                .step_by(2)
                .filter(|p| p[0] < 0. && p[2] >= 0.)
                .count();
            let measured = cycles as f64 / seconds;
            assert!(
                (measured - expected).abs() < 5.,
                "{code} {speed}: {measured} Hz"
            );
        }
    }
}
