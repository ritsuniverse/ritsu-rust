//! Loudness per band of a song at one instant, for visualisers.
use super::{SamplesBuffer, Source};
use std::{f32::consts::TAU, time::Duration};

/// About 46 ms at 44.1 kHz: enough for bass notes, short enough to follow a beat.
const SIZE: usize = 2048;
const LOW: f32 = 45.;
const HIGH: f32 = 11000.;

/// From low to high notes, each between 0 and 1.
pub(crate) fn levels(music: &SamplesBuffer, seconds: f64, out: &mut [f32]) {
    out.fill(0.);
    let Ok(offset) = Duration::try_from_secs_f64(seconds) else {
        return;
    };
    let channels = usize::from(music.channels().get());
    let rate = music.sample_rate().get() as f32;
    let mut samples = music.clone();
    if out.is_empty() || samples.try_seek(offset).is_err() {
        return;
    }
    let mut wave = [(0f32, 0f32); SIZE];
    for (i, value) in wave.iter_mut().enumerate() {
        let sum: f32 = samples.by_ref().take(channels).sum();
        let window = 0.5 - 0.5 * (TAU * i as f32 / SIZE as f32).cos();
        value.0 = sum / channels as f32 * window;
    }
    fft(&mut wave);
    let bin = |hz: f32| ((hz * SIZE as f32 / rate) as usize).min(SIZE / 2 - 1);
    let count = out.len() as f32;
    let edge = |i: usize| LOW * (HIGH / LOW).powf(i as f32 / count);
    for (i, level) in out.iter_mut().enumerate() {
        let (from, to) = (bin(edge(i)), bin(edge(i + 1)));
        let peak = wave[from..=to.max(from)]
            .iter()
            .fold(0f32, |max, (re, im)| max.max(re.hypot(*im)));
        // A full-scale tone gives 1. High notes are naturally quieter.
        let gain = peak * 4. / SIZE as f32 * (edge(i) / 200.).max(1.).powf(0.4);
        let decibels = 20. * gain.max(1e-6).log10();
        *level = ((decibels + 48.) / 48.).clamp(0., 1.).powi(2);
    }
}

/// In place, radix 2.
fn fft(wave: &mut [(f32, f32); SIZE]) {
    let bits = SIZE.trailing_zeros();
    for i in 0..SIZE {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if i < j {
            wave.swap(i, j);
        }
    }
    let mut half = 1;
    while half < SIZE {
        for k in 0..half {
            let (sin, cos) = (-TAU * k as f32 / (2 * half) as f32).sin_cos();
            for i in (k..SIZE).step_by(2 * half) {
                let (re, im) = wave[i + half];
                let odd = (re * cos - im * sin, re * sin + im * cos);
                let even = wave[i];
                wave[i] = (even.0 + odd.0, even.1 + odd.1);
                wave[i + half] = (even.0 - odd.0, even.1 - odd.1);
            }
        }
        half *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 44100;

    fn tone(hz: f32, gain: f32) -> SamplesBuffer {
        let samples = (0..RATE).flat_map(|i| {
            let v = (i as f32 * hz * std::f32::consts::TAU / RATE as f32).sin() * gain;
            [v, v]
        });
        SamplesBuffer::new(
            2.try_into().unwrap(),
            RATE.try_into().unwrap(),
            samples.collect::<Vec<_>>(),
        )
    }

    fn loudest(music: &SamplesBuffer) -> usize {
        let mut out = [0.; 40];
        levels(music, 0.3, &mut out);
        (0..40).max_by(|&a, &b| out[a].total_cmp(&out[b])).unwrap()
    }

    #[test]
    fn higher_notes_fill_higher_bands() {
        let [low, middle, high] = [80., 900., 7000.].map(|hz| loudest(&tone(hz, 0.5)));
        assert!(low < middle && middle < high, "{low} {middle} {high}");
        let mut out = [0.; 40];
        levels(&tone(900., 0.5), 0.3, &mut out);
        assert!(out[middle] > 0.5, "{out:?}");
        assert!(out[low] < 0.1 && out[high] < 0.1, "{out:?}");
    }

    #[test]
    fn louder_music_rises_and_stays_within_bounds() {
        let read = |gain| {
            let mut out = [0.; 40];
            levels(&tone(900., gain), 0.3, &mut out);
            out.into_iter().fold(0., f32::max)
        };
        assert!(read(0.05) > 0.);
        assert!(read(0.5) > read(0.05));
        assert!(read(1.) <= 1.);
    }

    #[test]
    fn silence_and_the_end_of_the_song_are_flat() {
        let mut out = [1.; 40];
        levels(&tone(900., 0.), 0.3, &mut out);
        assert_eq!(out, [0.; 40]);
        for seconds in [0.999, 5., -1., f64::NAN] {
            levels(&tone(900., 0.5), seconds, &mut out);
            assert!(out.iter().all(|v| (0. ..=1.).contains(v)));
        }
    }
}
