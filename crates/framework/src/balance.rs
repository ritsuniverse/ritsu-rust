//! Balance short effect samples without mixing left and right together.
use super::{mixer::Bus, *};
use rodio::{ChannelCount, SampleRate, source::UniformSourceIterator};

/// Which volume a sound follows, also while it plays.
pub(super) struct Gain {
    bus: Arc<Bus>,
    of: fn(&Bus) -> f32,
}
impl Gain {
    pub fn effects(bus: &Arc<Bus>) -> Self {
        Self {
            bus: bus.clone(),
            of: |bus| bus.effects.get(),
        }
    }
    pub fn hitsounds(bus: &Arc<Bus>) -> Self {
        Self {
            bus: bus.clone(),
            of: |bus| bus.hitsounds.get(),
        }
    }
    pub fn metronome(bus: &Arc<Bus>) -> Self {
        Self {
            bus: bus.clone(),
            of: |bus| bus.metronome.get(),
        }
    }
    fn get(&self) -> f32 {
        (self.of)(&self.bus)
    }
}

pub(super) struct Balanced<S: Source> {
    stream: UniformSourceIterator<S>,
    levels: [f32; 2],
    channel: usize,
    gain: Gain,
}
impl<S: Source> Balanced<S> {
    pub fn new(source: S, volume: f32, pan: f32, gain: Gain) -> Self {
        let volume = mixer::gain(volume);
        let rate = source.sample_rate();
        let pan = pan.clamp(-1., 1.);
        Self {
            stream: UniformSourceIterator::new(source, ChannelCount::new(2).unwrap(), rate),
            levels: [volume * (1. - pan.max(0.)), volume * (1. + pan.min(0.))],
            channel: 0,
            gain,
        }
    }
}
impl<S: Source> Iterator for Balanced<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let value = self.stream.next()? * self.levels[self.channel] * self.gain.get();
        self.channel ^= 1;
        Some(value)
    }
}
impl<S: Source> Source for Balanced<S> {
    fn channels(&self) -> ChannelCount {
        self.stream.channels()
    }
    fn sample_rate(&self) -> SampleRate {
        self.stream.sample_rate()
    }
    fn current_span_len(&self) -> Option<usize> {
        self.stream.current_span_len()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.stream.total_duration()
    }
}
#[test]
fn balance_keeps_stereo_and_expands_mono() {
    let test = |n, pan| {
        Balanced::new(
            SamplesBuffer::new(
                ChannelCount::new(n).unwrap(),
                SampleRate::new(48000).unwrap(),
                vec![1., 0.5],
            ),
            1.,
            pan,
            Gain::hitsounds(&mixer::Mix::default().bus),
        )
        .collect::<Vec<_>>()
    };
    assert_eq!(test(2, 0.), [1., 0.5]);
    assert_eq!(test(2, -1.), [1., 0.]);
    assert_eq!(test(1, 1.), [0., 1., 0., 0.5]);
}
#[test]
fn a_sound_follows_its_volume_while_it_plays() {
    let mut mix = mixer::Mix::default();
    let flat = SamplesBuffer::new(
        ChannelCount::new(2).unwrap(),
        SampleRate::new(48000).unwrap(),
        vec![1.; 8],
    );
    let mut hit = Balanced::new(flat.clone(), 1., 0., Gain::hitsounds(&mix.bus));
    let mut tick = Balanced::new(flat, 1., 0., Gain::effects(&mix.bus));
    assert_eq!((hit.next(), tick.next()), (Some(1.), Some(1.)));
    mix.set_levels(Levels {
        hitsounds: 0.5,
        ..Default::default()
    });
    assert_eq!((hit.next(), tick.next()), (Some(0.5), Some(1.)));
    mix.set_mutes([false, false, true, false]);
    assert_eq!((hit.next(), tick.next()), (Some(0.), Some(0.)));
}
