//! What happens to the samples of a song on their way out: filters that follow
//! the mixer, and the fades of a song that comes or leaves.
//! Runs on the audio thread, without locks or allocations once started.
use super::mixer::{Bus, OPEN, out_quint};
use rodio::{ChannelCount, SampleRate, Source};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::Relaxed},
};
use std::time::Duration;

/// Samples of one channel between two looks at the mixer.
const LOOK: u32 = 64;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Low,
    High,
}

/// Second order filter with a Q of 0.7, from the Audio EQ Cookbook (Robert
/// Bristow-Johnson), like the one of BASS_FX in osu!.
struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    /// Two past inputs and two past outputs of each channel.
    past: Vec<[f32; 4]>,
}
impl Biquad {
    fn new(channels: usize) -> Self {
        Self {
            b: [1., 0., 0.],
            a: [0.; 2],
            past: vec![[0.; 4]; channels],
        }
    }
    fn tune(&mut self, kind: Kind, cutoff: f32, rate: f32) {
        let w = std::f32::consts::TAU * (cutoff / rate).clamp(0.0001, 0.499);
        let (sin, cos) = w.sin_cos();
        let alpha = sin / 1.4;
        let a0 = 1. + alpha;
        let edge = match kind {
            Kind::Low => (1. - cos) / 2.,
            Kind::High => (1. + cos) / 2.,
        };
        let middle = match kind {
            Kind::Low => 2. * edge,
            Kind::High => -2. * edge,
        };
        self.b = [edge / a0, middle / a0, edge / a0];
        self.a = [-2. * cos / a0, (1. - alpha) / a0];
    }
    fn run(&mut self, channel: usize, x: f32) -> f32 {
        let [x1, x2, y1, y2] = self.past[channel];
        let y = self.b[0] * x + self.b[1] * x1 + self.b[2] * x2 - self.a[0] * y1 - self.a[1] * y2;
        self.past[channel] = [x, x1, y, y1];
        y
    }
    fn rest(&mut self) {
        self.past.fill([0.; 4]);
    }
}

pub(super) struct Filtered<S> {
    inner: S,
    bus: Arc<Bus>,
    low: Biquad,
    high: Biquad,
    /// Cutoffs in use now. None: the samples go through untouched.
    tuned: [Option<f32>; 2],
    channel: usize,
    channels: usize,
    countdown: u32,
}
impl<S: Source> Filtered<S> {
    pub fn new(inner: S, bus: &Arc<Bus>) -> Self {
        let channels = usize::from(inner.channels().get());
        Self {
            inner,
            bus: bus.clone(),
            low: Biquad::new(channels),
            high: Biquad::new(channels),
            tuned: [None; 2],
            channel: 0,
            channels,
            countdown: 0,
        }
    }
    fn look(&mut self) {
        let rate = self.inner.sample_rate().get() as f32;
        let low = self.bus.low.get();
        let high = self.bus.high.get();
        let wanted = [
            (low < OPEN.min(rate / 2.)).then_some(low),
            (high > 1.).then_some(high),
        ];
        let filters = [(&mut self.low, Kind::Low), (&mut self.high, Kind::High)];
        for (((filter, kind), wanted), tuned) in
            filters.into_iter().zip(wanted).zip(&mut self.tuned)
        {
            if *tuned == wanted {
                continue;
            }
            match wanted {
                Some(cutoff) => filter.tune(kind, cutoff, rate),
                None => filter.rest(),
            }
            *tuned = wanted;
        }
    }
}
impl<S: Source> Iterator for Filtered<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.channel == 0 {
            if self.countdown == 0 {
                self.look();
                self.countdown = LOOK;
            }
            self.countdown -= 1;
        }
        let mut value = self.inner.next()?;
        if self.tuned[0].is_some() {
            value = self.low.run(self.channel, value);
        }
        if self.tuned[1].is_some() {
            value = self.high.run(self.channel, value);
        }
        self.channel += 1;
        if self.channel == self.channels {
            self.channel = 0;
        }
        Some(value)
    }
}

/// How a song comes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entrance {
    /// After silence, slowly.
    Arrive,
    /// In the place of another one, which leaves meanwhile.
    Change,
    /// The same song, from another place.
    Seek,
}
impl Entrance {
    fn time(self) -> Duration {
        Duration::from_millis(match self {
            Self::Arrive => 800,
            Self::Change => 220,
            Self::Seek => 100,
        })
    }
    fn curve(self, t: f32) -> f32 {
        if self == Self::Arrive {
            out_quint(t)
        } else {
            t
        }
    }
}
pub(super) const EXIT: Duration = Duration::from_millis(150);

pub(super) struct Faded<S> {
    inner: S,
    entrance: Entrance,
    /// Samples since the start, until the song is all in.
    age: Option<u32>,
    coming: u32,
    leave: Arc<AtomicBool>,
    left: Option<u32>,
    leaving: u32,
}
impl<S: Source> Faded<S> {
    /// Once `leave` is set, the song fades out and ends.
    pub fn new(inner: S, entrance: Entrance, leave: Arc<AtomicBool>) -> Self {
        let rate = inner.sample_rate().get() * u32::from(inner.channels().get());
        let samples = |time: Duration| ((time.as_secs_f32() * rate as f32) as u32).max(1);
        Self {
            entrance,
            age: Some(0),
            coming: samples(entrance.time()),
            leave,
            left: None,
            leaving: samples(EXIT),
            inner,
        }
    }
}
impl<S: Source> Iterator for Faded<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.left.is_none() && self.leave.load(Relaxed) {
            self.left = Some(self.leaving);
        }
        let mut value = self.inner.next()?;
        if let Some(age) = &mut self.age {
            value *= self.entrance.curve(*age as f32 / self.coming as f32);
            *age += 1;
            if *age >= self.coming {
                self.age = None;
            }
        }
        if let Some(left) = &mut self.left {
            if *left == 0 {
                return None;
            }
            let t = *left as f32 / self.leaving as f32;
            value *= t * t;
            *left -= 1;
        }
        Some(value)
    }
}

macro_rules! same_format {
    ($($name:ident),*) => {$(
        impl<S: Source> Source for $name<S> {
            fn current_span_len(&self) -> Option<usize> {
                self.inner.current_span_len()
            }
            fn channels(&self) -> ChannelCount {
                self.inner.channels()
            }
            fn sample_rate(&self) -> SampleRate {
                self.inner.sample_rate()
            }
            fn total_duration(&self) -> Option<Duration> {
                self.inner.total_duration()
            }
        }
    )*};
}
same_format!(Filtered, Faded);

#[cfg(test)]
mod tests {
    use super::super::mixer::{Mix, Scene};
    use super::*;
    use rodio::buffer::SamplesBuffer;
    use std::time::Instant;

    const RATE: u32 = 48_000;
    fn tone(hz: f32, channels: u16) -> SamplesBuffer {
        let samples = (0..RATE)
            .flat_map(|i| {
                let value = (std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin();
                (0..channels).map(move |c| if c == 0 { value } else { 0. })
            })
            .collect::<Vec<_>>();
        SamplesBuffer::new(
            channels.try_into().unwrap(),
            RATE.try_into().unwrap(),
            samples,
        )
    }
    /// Loudness against the untouched tone, once the filter is settled.
    fn heard(mix: &Mix, hz: f32) -> f32 {
        let out: Vec<_> = Filtered::new(tone(hz, 1), &mix.bus).skip(24_000).collect();
        let square: f32 = out.iter().map(|v| v * v).sum();
        (2. * square / out.len() as f32).sqrt()
    }
    fn loading(after: u64) -> Mix {
        let mut mix = Mix::default();
        let start = Instant::now();
        mix.set_scene(Scene::Loading, start);
        mix.tick(start + Duration::from_millis(after));
        mix
    }

    #[test]
    fn nothing_changes_without_a_filter() {
        let source = tone(440., 2);
        let out: Vec<_> = Filtered::new(source.clone(), &Mix::default().bus).collect();
        assert!(out.iter().copied().eq(source));
    }

    #[test]
    fn a_loading_map_keeps_low_notes_and_loses_high_ones() {
        let mix = loading(1250);
        assert!((heard(&mix, 100.) - 1.).abs() < 0.03);
        // Second order: 40 dB for ten times the cutoff, of 1000 Hz.
        assert!(heard(&mix, 8000.) < 0.03);
        assert!((heard(&mix, 1000.) - 0.7).abs() < 0.03);
        // The basses are away too for a moment.
        assert!(heard(&loading(0), 40.) < 0.05);
    }

    #[test]
    fn channels_do_not_mix() {
        let out: Vec<_> = Filtered::new(tone(200., 2), &loading(1250).bus).collect();
        assert!(out.iter().skip(1).step_by(2).all(|v| *v == 0.));
        assert!(out.iter().step_by(2).any(|v| *v > 0.9));
    }

    #[test]
    fn a_song_comes_in_then_leaves_and_ends() {
        let flat = SamplesBuffer::new(
            1.try_into().unwrap(),
            1000.try_into().unwrap(),
            vec![1.; 2000],
        );
        let leave = Arc::new(AtomicBool::new(false));
        let mut song = Faded::new(flat, Entrance::Change, leave.clone());
        let first: Vec<_> = song.by_ref().take(300).collect();
        assert_eq!((first[0], first[110], first[220]), (0., 0.5, 1.));
        leave.store(true, Relaxed);
        let last: Vec<_> = song.collect();
        assert_eq!(last.len(), 150);
        assert_eq!((last[0], last[75]), (1., 0.25));
        assert!(last[149] < 0.001);
    }
}
