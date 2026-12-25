//! The sounds of the interface, made here from nothing: no recording, no file.
//! Their notes all come from the ritsu scale of Japan (D E G A B), so any two
//! of them agree. Loudness follows the C# client, a little lower for the
//! longest ones, which ring more than its samples do.
use super::{balance, *};
use crate::ui::cue::Cue;
use rodio::{ChannelCount, SampleRate};
use std::f32::consts::TAU;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub mod misses;

pub(super) const RATE: u32 = 48_000;

/// A step of the scale: 0 is the D above middle C, 5 the next one.
fn step(n: i32) -> f32 {
    const NOTES: [i32; 5] = [0, 2, 5, 7, 9];
    let semitones = 12 * n.div_euclid(5) + NOTES[n.rem_euclid(5) as usize];
    293.665 * 2_f32.powf(semitones as f32 / 12.)
}

/// Partials: how many times the note, how strong, how much faster they fade.
type Timbre = &'static [(f32, f32, f32)];
/// A bar of wood struck with felt.
const WOOD: Timbre = &[(1., 1., 1.), (3.93, 0.22, 2.6), (9.2, 0.05, 6.)];
/// A small bell.
const BELL: Timbre = &[
    (1., 1., 1.),
    (2., 0.3, 1.4),
    (2.76, 0.22, 1.8),
    (5.4, 0.1, 3.),
];
/// A plucked string.
const STRING: Timbre = &[
    (1., 1., 1.),
    (2., 0.45, 1.5),
    (3., 0.25, 2.),
    (4., 0.13, 2.6),
    (5., 0.07, 3.2),
];
/// Round, with nothing sharp in it.
const ROUND: Timbre = &[(1., 1., 1.), (2., 0.12, 1.5)];

#[derive(Default)]
struct Draft {
    out: Vec<f32>,
    random: u32,
}
/// Quiet after this many times its strength is divided by e: 60 dB.
const FADED: f32 = 6.9;

impl Draft {
    fn at(&mut self, ms: f32, length_ms: f32) -> &mut [f32] {
        let from = (ms * RATE as f32 / 1000.) as usize;
        let to = from + (length_ms * RATE as f32 / 1000.) as usize;
        if self.out.len() < to {
            self.out.resize(to, 0.);
        }
        &mut self.out[from..to]
    }
    /// `ring` is the time it takes to disappear, in milliseconds.
    fn note(mut self, timbre: Timbre, at: f32, hz: f32, loud: f32, ring: f32) -> Self {
        for (n, value) in self.at(at, ring).iter_mut().enumerate() {
            let t = n as f32 / RATE as f32;
            let attack = (t / 0.0015).min(1.);
            for &(times, strength, faster) in timbre {
                let fade = (-t * 1000. / ring * FADED * faster).exp();
                *value += loud * attack * strength * fade * (TAU * hz * times * t).sin();
            }
        }
        self
    }
    /// Slides from one note to another, like a drop or the skin of a drum.
    fn slide(mut self, at: f32, [from, to]: [f32; 2], fall: f32, loud: f32, ring: f32) -> Self {
        let mut phase = 0.;
        for (n, value) in self.at(at, ring).iter_mut().enumerate() {
            let t = n as f32 / RATE as f32;
            phase += (to + (from - to) * (-t * 1000. / fall).exp()) / RATE as f32;
            let fade = (-t * 1000. / ring * FADED).exp() * (t / 0.0015).min(1.);
            *value += loud * fade * (TAU * phase).sin();
        }
        self
    }
    /// Noise around a pitch that moves, shaped by `envelope` from 0 to 1.
    fn noise(
        mut self,
        [at, length]: [f32; 2],
        [from, to]: [f32; 2],
        damp: f32,
        loud: f32,
        envelope: impl Fn(f32) -> f32,
    ) -> Self {
        let mut random = self.random ^ 0x7f4a_7c15 ^ (at + from).to_bits();
        let (mut low, mut band) = (0., 0.);
        for (n, value) in self.at(at, length).iter_mut().enumerate() {
            let t = n as f32 * 1000. / (RATE as f32 * length);
            random ^= random << 13;
            random ^= random >> 17;
            random ^= random << 5;
            let noise = random as f32 / u32::MAX as f32 * 2. - 1.;
            // A state variable filter: only its band is kept.
            let g = 2. * (std::f32::consts::PI * from * (to / from).powf(t) / RATE as f32).sin();
            low += g * band;
            band += g * (noise - low - damp * band);
            *value += loud * envelope(t) * damp * band;
        }
        self
    }
    /// The touch of something small: a finger, a felt.
    fn touch(self, at: f32, hz: f32, loud: f32, length: f32) -> Self {
        let start = 0.8 / length;
        self.noise([at, length], [hz, hz], 0.8, loud, |t| {
            (t / start).min(1.) * (-t * FADED).exp()
        })
    }
    /// Air that passes. `peak` is where it is the strongest.
    fn air(self, at: f32, length: f32, pitch: [f32; 2], peak: f32, loud: f32) -> Self {
        self.noise([at, length], pitch, 0.7, loud, move |t| {
            let rise = (t / peak).min(1.);
            let fall = ((1. - t) / (1. - peak)).clamp(0., 1.);
            (rise * fall).powi(2)
        })
    }

    /// Ends without a click, at the wanted loudness.
    fn finish(mut self, decibels: f32) -> Vec<f32> {
        let end = (RATE / 125) as usize;
        let count = self.out.len();
        for (i, value) in self.out.iter_mut().enumerate() {
            *value *= ((count - 1 - i) as f32 / end as f32).min(1.);
        }
        let peak = self.out.iter().fold(0_f32, |a, v| a.max(v.abs()));
        let wanted = 10_f32.powf(decibels / 20.) / loudness(&self.out);
        let gain = wanted.min(PEAK / peak);
        self.out.iter_mut().for_each(|v| *v *= gain);
        self.out
    }
}

/// Leaves room for the music under it.
const PEAK: f32 = 0.7;

/// The loudest thirty milliseconds, the way the C# samples were measured.
fn loudness(samples: &[f32]) -> f32 {
    let mean = |part: &[f32]| part.iter().map(|v| v * v).sum::<f32>() / part.len() as f32;
    let window = (RATE * 30 / 1000) as usize;
    let parts = samples.chunks(window).map(|part| {
        // The end of a short sound counts as if silence followed it.
        mean(part) * part.len() as f32 / window as f32
    });
    parts.fold(1e-12, f32::max).sqrt()
}

/// `chord` is strummed on the drum, `bells` climb after it.
fn end(chord: &[i32], bells: &[i32], strength: f32) -> Draft {
    const DRUM: f32 = 150.;
    let mut draft = Draft::default()
        .air(0., 230., [350., 2200.], 0.62, 0.9 * strength)
        .slide(DRUM, [210., 73.4], 24., 1.1 * strength, 460.)
        .touch(DRUM, 1200., 1.4 * strength, 40.);
    for (i, &n) in chord.iter().enumerate() {
        draft = draft.note(STRING, DRUM + 28. * i as f32, step(n), 0.6, 1400.);
    }
    for (i, &n) in bells.iter().enumerate() {
        draft = draft.note(BELL, DRUM + 130. + 75. * i as f32, step(n), 0.42, 1200.);
    }
    draft
}

fn make(cue: Cue) -> Vec<f32> {
    let new = Draft::default;
    let (draft, decibels) = match cue {
        Cue::Miss(_) => unreachable!("made in misses"),
        // Under the pointer: barely there, they come by the dozen.
        Cue::Hover => (
            new()
                .note(ROUND, 0., step(5), 1., 55.)
                .touch(0., 1800., 0.4, 12.),
            -25.,
        ),
        Cue::HoverButton => (
            new()
                .note(WOOD, 0., step(8), 1., 110.)
                .touch(0., 2600., 0.3, 14.),
            -21.,
        ),
        Cue::Tap => (new().touch(0., 1500., 1., 30.), -27.),

        // Clicks.
        Cue::Click => (
            new()
                .note(WOOD, 0., step(10), 1., 90.)
                .touch(0., 3200., 0.9, 18.),
            -15.,
        ),
        Cue::Press => (
            new()
                .note(WOOD, 0., step(5), 1., 180.)
                .note(BELL, 12., step(8), 0.5, 420.)
                .touch(0., 2600., 0.9, 20.),
            -13.,
        ),
        Cue::Tab => (
            new()
                .note(WOOD, 0., step(7), 1., 150.)
                .touch(0., 2200., 0.7, 18.),
            -15.,
        ),
        Cue::Refused => (
            new()
                .note(STRING, 0., step(-3), 1., 80.)
                .note(STRING, 70., step(-3), 0.7, 90.)
                .touch(0., 900., 1., 25.),
            -18.,
        ),
        Cue::On => (
            new()
                .note(WOOD, 0., step(6), 0.7, 90.)
                .note(WOOD, 55., step(8), 1., 170.)
                .touch(0., 3000., 0.5, 14.),
            -17.,
        ),
        Cue::Off => (
            new()
                .note(WOOD, 0., step(8), 0.7, 90.)
                .note(WOOD, 55., step(6), 1., 150.)
                .touch(0., 2000., 0.5, 14.),
            -17.,
        ),
        Cue::Tick => (
            new()
                .note(WOOD, 0., step(13), 1., 45.)
                .touch(0., 4000., 0.4, 8.),
            -24.,
        ),
        Cue::Hold => (
            new()
                .note(ROUND, 0., step(3), 1., 70.)
                .touch(0., 1200., 0.5, 16.),
            -14.,
        ),

        // Things that open and close.
        Cue::Open => (
            new()
                .note(WOOD, 0., step(7), 0.7, 100.)
                .note(WOOD, 40., step(9), 1., 170.)
                .air(0., 130., [900., 2600.], 0.6, 0.6),
            -19.,
        ),
        Cue::Close => (
            new()
                .note(WOOD, 0., step(9), 0.6, 90.)
                .note(WOOD, 40., step(7), 1., 130.),
            -24.,
        ),
        Cue::PanelIn => (
            new()
                .air(0., 240., [350., 1900.], 0.45, 1.6)
                .note(ROUND, 30., step(0), 0.8, 260.)
                .note(WOOD, 60., step(5), 0.7, 260.),
            -15.,
        ),
        Cue::PanelOut => (
            new()
                .air(0., 260., [1700., 300.], 0.25, 1.4)
                .note(ROUND, 0., step(0), 0.3, 180.),
            -23.,
        ),
        Cue::ScreenIn => (
            new()
                .air(0., 380., [250., 2300.], 0.5, 1.8)
                .note(STRING, 40., step(-2), 0.7, 500.)
                .note(STRING, 80., step(3), 0.7, 520.)
                .note(BELL, 130., step(5), 0.45, 620.),
            -14.,
        ),
        Cue::Back => (
            new()
                .air(0., 300., [1900., 260.], 0.2, 1.2)
                .note(WOOD, 0., step(3), 0.8, 220.)
                .note(WOOD, 65., step(0), 1., 320.),
            -14.,
        ),
        Cue::DialogIn => (
            new()
                .air(0., 260., [300., 1200.], 0.4, 1.)
                .note(STRING, 0., step(-5), 0.9, 650.)
                .note(STRING, 25., step(-2), 0.7, 650.)
                .note(BELL, 60., step(3), 0.4, 600.),
            -14.,
        ),
        Cue::DialogOut => (
            new()
                .air(0., 240., [1000., 260.], 0.2, 1.)
                .note(ROUND, 0., step(-2), 0.6, 240.),
            -21.,
        ),
        Cue::Confirm => (
            new()
                .note(WOOD, 0., step(5), 0.8, 200.)
                .note(WOOD, 60., step(8), 0.9, 260.)
                .note(BELL, 120., step(10), 0.8, 480.),
            -15.,
        ),
        Cue::Cancel => (
            new()
                .note(WOOD, 0., step(6), 0.8, 180.)
                .note(WOOD, 70., step(3), 1., 280.),
            -17.,
        ),

        // The keyboard.
        Cue::Letter => (
            new()
                .touch(0., 2100., 1., 26.)
                .note(ROUND, 0., step(3), 0.35, 40.),
            -22.,
        ),
        Cue::Erase => (
            new()
                .touch(0., 1200., 1., 30.)
                .note(ROUND, 0., step(0), 0.35, 45.),
            -22.,
        ),
        Cue::Caret => (new().touch(0., 2800., 1., 16.), -28.),
        Cue::Submit => (
            new()
                .touch(0., 1600., 1., 34.)
                .note(WOOD, 0., step(5), 0.6, 130.),
            -18.,
        ),

        // News.
        Cue::Toast => (
            new()
                .note(BELL, 0., step(8), 1., 260.)
                .touch(0., 3000., 0.2, 12.),
            -20.,
        ),
        Cue::Notice => (
            new()
                .note(BELL, 0., step(8), 0.8, 380.)
                .note(BELL, 90., step(10), 1., 520.),
            -15.,
        ),
        Cue::Done => (
            new()
                .note(BELL, 0., step(6), 0.8, 320.)
                .note(BELL, 80., step(8), 0.9, 360.)
                .note(BELL, 160., step(11), 1., 620.),
            -14.,
        ),
        Cue::Problem => (
            new()
                .note(STRING, 0., step(1), 1., 260.)
                .note(STRING, 130., step(-2), 1., 420.)
                .touch(0., 600., 0.5, 30.),
            -14.,
        ),

        // Song Select.
        Cue::Set => (
            new()
                .touch(0., 1500., 1., 24.)
                .note(WOOD, 0., step(2), 0.9, 170.)
                .note(WOOD, 18., step(5), 0.8, 210.),
            -15.,
        ),
        Cue::Difficulty => (
            new()
                .touch(0., 3000., 0.6, 14.)
                .note(BELL, 0., step(9), 1., 230.),
            -19.,
        ),
        Cue::Group => (
            new()
                .note(WOOD, 0., step(2), 0.8, 160.)
                .note(WOOD, 45., step(4), 0.8, 180.)
                .note(WOOD, 90., step(7), 0.8, 240.),
            -17.,
        ),
        Cue::Random => (0..9).fold((new(), -17.), |(draft, db), i| {
            // A wheel that slows down until it stops on a beatmap.
            let at = 4.2 * (i * i + 3 * i) as f32;
            let hz = step(5 + [0, 3, 1, 4, 2, 5, 3, 1, 4][i as usize]);
            (draft.note(WOOD, at, hz, 0.35 + 0.05 * i as f32, 70.), db)
        }),
        Cue::Start => (
            new()
                .air(0., 420., [300., 3200.], 0.7, 1.1)
                .note(STRING, 0., step(-5), 1., 1100.)
                .note(STRING, 45., step(0), 0.8, 1100.)
                .note(STRING, 90., step(3), 0.7, 1150.)
                .note(BELL, 140., step(5), 0.6, 1200.)
                .note(BELL, 200., step(8), 0.5, 1250.),
            -13.,
        ),

        // The main menu.
        Cue::Logo => (
            new()
                .slide(0., [190., 73.4], 28., 1.1, 420.)
                .touch(0., 1100., 0.7, 30.)
                .note(STRING, 0., step(-5), 0.6, 1100.)
                .note(STRING, 30., step(-2), 0.5, 1100.)
                .note(BELL, 60., step(5), 0.45, 1200.)
                .note(BELL, 90., step(7), 0.35, 1200.),
            -12.,
        ),
        Cue::Menu => (
            new()
                .touch(0., 1800., 0.7, 24.)
                .note(STRING, 0., step(0), 0.9, 700.)
                .note(BELL, 35., step(5), 0.5, 800.)
                .note(BELL, 70., step(7), 0.35, 800.),
            -14.,
        ),
        Cue::Fold => (
            new()
                .air(0., 300., [1600., 240.], 0.25, 1.)
                .note(WOOD, 0., step(5), 0.7, 200.)
                .note(WOOD, 55., step(2), 0.8, 220.)
                .note(WOOD, 110., step(-2), 0.9, 320.),
            -16.,
        ),
        Cue::Beat => (
            new()
                .slide(0., [150., 73.4], 18., 1., 170.)
                .touch(0., 1700., 1.5, 26.),
            -19.,
        ),
        Cue::Downbeat => (
            new()
                .slide(0., [180., 73.4], 24., 1., 240.)
                .note(BELL, 0., step(10), 0.12, 300.)
                .touch(0., 2600., 1.6, 34.),
            -17.,
        ),

        // The four modes, each with what is hit in it.
        Cue::Osu => (
            [0, 3, 5, 8]
                .into_iter()
                .enumerate()
                .fold(new(), |draft, (i, n)| {
                    let ring = 700. + 200. * i as f32;
                    draft.note(BELL, 65. * i as f32, step(n), 0.7, ring)
                })
                .touch(0., 3000., 0.5, 16.),
            -13.,
        ),
        Cue::Taiko => [(0., 1.), (190., 0.6), (285., 1.1)].into_iter().fold(
            (new(), -11.),
            |(draft, db), (at, loud)| {
                let drum = draft.slide(at, [230., 98.], 22., loud, 480.).slide(
                    at,
                    [360., 196.],
                    16.,
                    0.35 * loud,
                    200.,
                );
                (drum.touch(at, 1300., 2. * loud, 40.), db)
            },
        ),
        Cue::Catch => [(0., 7), (85., 5), (170., 9), (270., 10)].into_iter().fold(
            (new(), -14.),
            |(draft, db), (at, n)| {
                // A drop of water: the note jumps up as it closes.
                let drop = draft.slide(at, [step(n) * 0.55, step(n)], 9., 0.9, 230.);
                (drop.note(BELL, at + 18., step(n), 0.25, 420.), db)
            },
        ),
        Cue::Mania => {
            [5, 6, 7, 8]
                .into_iter()
                .enumerate()
                .fold((new(), -14.), |(draft, db), (i, n)| {
                    let at = 72. * i as f32;
                    let key = draft
                        .note(STRING, at, step(n), 0.8, 260.)
                        .touch(at, 2400., 0.5, 16.);
                    (key, db)
                })
        }

        // Ritsu opens and closes: the same strings, up then down.
        Cue::Welcome => (
            new()
                .air(0., 700., [220., 1800.], 0.55, 0.9)
                .note(STRING, 60., step(-5), 0.9, 1500.)
                .note(STRING, 230., step(0), 0.8, 1500.)
                .note(STRING, 400., step(3), 0.8, 1500.)
                .note(STRING, 570., step(5), 0.7, 1500.)
                .note(BELL, 740., step(8), 0.5, 1500.)
                .note(BELL, 830., step(10), 0.4, 1500.),
            -14.,
        ),
        // Over before the window is.
        Cue::Goodbye => (
            new()
                .note(BELL, 0., step(8), 0.4, 900.)
                .note(STRING, 0., step(5), 0.8, 900.)
                .note(STRING, 140., step(3), 0.8, 950.)
                .note(STRING, 290., step(0), 0.8, 1000.)
                .note(STRING, 460., step(-5), 0.9, 920.)
                .air(80., 900., [1200., 200.], 0.3, 0.5),
            -15.,
        ),

        // The end of a play: a breath, the drum, then what it was worth.
        Cue::Perfect => (
            end(&[-5, 0, 2, 5], &[5, 7, 8, 10, 12, 13], 1.).note(BELL, 740., step(15), 0.4, 1300.),
            -11.,
        ),
        Cue::Great => (end(&[-5, 0, 3, 5], &[5, 8, 10], 1.), -12.),
        Cue::Fair => (end(&[-5, -2, 0], &[3], 0.7), -14.),
        Cue::Poor => (end(&[-8, -5], &[], 0.5), -16.),
        Cue::Record => (
            [8, 10, 11, 13, 15]
                .into_iter()
                .enumerate()
                .fold(new(), |draft, (i, n)| {
                    let ring = 420. + 130. * i as f32;
                    draft.note(BELL, 62. * i as f32, step(n), 0.7, ring)
                })
                .touch(0., 4200., 0.4, 14.),
            -15.,
        ),
        // Two blades that pass.
        Cue::Shutter => (
            new()
                .touch(0., 3600., 1.4, 20.)
                .note(WOOD, 0., step(11), 0.3, 40.)
                .touch(72., 2100., 1.6, 34.)
                .note(WOOD, 72., step(6), 0.35, 70.),
            -17.,
        ),
    };
    draft.finish(decibels)
}

fn buffer(samples: Vec<f32>) -> SamplesBuffer {
    SamplesBuffer::new(
        ChannelCount::new(1).unwrap(),
        SampleRate::new(RATE).unwrap(),
        samples,
    )
}
/// Empty until `prepare` is done: nothing is heard before, nor in a test.
static ALL: OnceLock<Vec<SamplesBuffer>> = OnceLock::new();
static MISSES: OnceLock<Vec<SamplesBuffer>> = OnceLock::new();

/// Makes them all away from the frame, which takes a fraction of a second.
pub(super) fn prepare() {
    std::thread::spawn(|| {
        // Before the others, which say that everything is ready.
        let _ = MISSES.set(misses::all());
        let _ = ALL.set(Cue::ALL.map(|cue| buffer(make(cue))).to_vec());
    });
}

/// Fades out quickly once `stop` is set.
struct Stopped<S> {
    inner: S,
    stop: Arc<AtomicBool>,
    left: Option<u32>,
}
const STOP: u32 = RATE * 2 / 50;
impl<S: Source> Iterator for Stopped<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let value = self.inner.next()?;
        if self.left.is_none() && self.stop.load(Relaxed) {
            self.left = Some(STOP);
        }
        let Some(left) = &mut self.left else {
            return Some(value);
        };
        *left = left.checked_sub(1)?;
        Some(value * *left as f32 / STOP as f32)
    }
}
impl<S: Source> Source for Stopped<S> {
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

/// Choosing a mode makes room for its sound. A little longer for the last one.
fn room(cue: Cue) -> Option<Duration> {
    match cue {
        Cue::Osu | Cue::Taiko | Cue::Catch => Some(Duration::from_millis(500)),
        Cue::Mania => Some(Duration::from_millis(750)),
        _ => None,
    }
}

fn voiced(sound: &SamplesBuffer, said: ui::cue::Said, mix: &Mix) -> impl Source + use<> {
    let sound = sound.clone().speed(said.pitch.clamp(0.25, 4.));
    let gain = balance::Gain::effects(&mix.bus);
    balance::Balanced::new(sound, said.volume, 0., gain)
}

impl Audio {
    /// The combo is lost, and the skin has no sound for it.
    pub fn miss(&mut self, chosen: u8) -> bool {
        let made = MISSES.get().and_then(|all| all.get(usize::from(chosen)));
        let (Some(device), Some(made)) = (&self.device, made) else {
            return false;
        };
        let gain = balance::Gain::hitsounds(&self.mix.bus);
        let sound = balance::Balanced::new(made.clone(), 1., 0., gain);
        device.mixer().add(sound);
        true
    }
    /// False for the first moments, while the sounds are being made.
    pub fn can_say() -> bool {
        ALL.get().is_some()
    }
    /// A sound of the interface, at the volume of the effects.
    pub fn say(&mut self, said: ui::cue::Said) {
        let Some(all) = ALL.get() else { return };
        // Looking for an output takes a while: not at each move of the pointer.
        let lately = |at: Instant| at.elapsed() < Duration::from_secs(5);
        if self.device.is_none() {
            if self.deaf.is_some_and(lately) {
                return;
            }
            self.deaf = self.open_player().err().map(|_| Instant::now());
        }
        let Some(device) = &self.device else { return };
        if said.cue.alone()
            && let Some(stop) = self.ringing.replace(Arc::default())
        {
            stop.store(true, Relaxed);
        }
        let made = match said.cue {
            Cue::Miss(n) => MISSES.get().and_then(|misses| misses.get(usize::from(n))),
            cue => Cue::ALL.iter().position(|c| *c == cue).map(|i| &all[i]),
        };
        let Some(made) = made else { return };
        let sound = voiced(made, said, &self.mix);
        match &self.ringing {
            Some(stop) if said.cue.alone() => device.mixer().add(Stopped {
                inner: sound,
                stop: stop.clone(),
                left: None,
            }),
            _ => device.mixer().add(sound),
        }
        if let Some(time) = room(said.cue) {
            self.duck_for("mode", Duck::MODE, time);
        }
    }
}

#[cfg(test)]
mod tests;
