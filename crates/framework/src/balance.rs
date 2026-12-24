//! Balance short effect samples without mixing left and right together.
use super::*;
use rodio::{ChannelCount, SampleRate, source::UniformSourceIterator};

pub(super) struct Balanced {
    stream: UniformSourceIterator<SamplesBuffer>,
    levels: [f32; 2],
    channel: usize,
}
impl Balanced {
    pub fn new(source: SamplesBuffer, volume: f32, pan: f32) -> Self {
        let rate = source.sample_rate();
        let pan = pan.clamp(-1., 1.);
        Self {
            stream: UniformSourceIterator::new(source, ChannelCount::new(2).unwrap(), rate),
            levels: [volume * (1. - pan.max(0.)), volume * (1. + pan.min(0.))],
            channel: 0,
        }
    }
}
impl Iterator for Balanced {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let value = self.stream.next()? * self.levels[self.channel];
        self.channel ^= 1;
        Some(value)
    }
}
impl Source for Balanced {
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
        )
        .collect::<Vec<_>>()
    };
    assert_eq!(test(2, 0.), [1., 0.5]);
    assert_eq!(test(2, -1.), [1., 0.]);
    assert_eq!(test(1, 1.), [0., 1., 0., 0.5]);
}
