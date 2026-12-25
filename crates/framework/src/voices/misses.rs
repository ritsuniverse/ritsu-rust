//! Temporary: the sounds a miss could have, to try them in a play. Once one is
//! chosen it goes back to `voices`, and this leaves with `Settings::miss_sound`
//! and the part of the Debug page.
use super::*;

/// Shown in the settings, in the order of `Settings::miss_sound`.
pub const NAMES: [&str; 9] = [
    "Corde étouffée",
    "Feutre",
    "Bois",
    "Tambour",
    "Goutte",
    "Cloche fêlée",
    "Souffle",
    "Verre",
    "Ancien son",
];

pub(super) fn all() -> Vec<SamplesBuffer> {
    let new = Draft::default;
    let mut all: Vec<_> = [
        // Une corde pincée puis étouffée par la main.
        new()
            .note(STRING, 0., step(-5), 1., 190.)
            .note(STRING, 4., step(-5) * 1.059, 0.55, 120.)
            .touch(0., 2400., 0.9, 16.)
            .touch(95., 500., 0.8, 40.)
            .finish(-14.),
        // Un coup sourd et court, comme un tampon de feutre.
        new()
            .slide(0., [330., 165.], 14., 1., 150.)
            .note(ROUND, 0., step(1), 0.35, 110.)
            .touch(0., 900., 1.6, 40.)
            .finish(-14.),
        // Deux morceaux de bois, le second plus grave.
        new()
            .note(WOOD, 0., step(1), 1., 80.)
            .note(WOOD, 62., step(-2), 1.1, 150.)
            .touch(0., 1500., 1., 18.)
            .touch(62., 1000., 1., 24.)
            .finish(-14.5),
        // Un tambour profond, le plus présent.
        new()
            .slide(0., [260., 82.], 26., 1.2, 300.)
            .slide(0., [620., 247.], 14., 0.8, 150.)
            .touch(0., 900., 2., 46.)
            .finish(-13.),
        // Une goutte à l'envers : très courte, ronde.
        new()
            .slide(0., [620., 235.], 16., 1., 130.)
            .slide(70., [430., 176.], 14., 0.55, 120.)
            .touch(0., 1800., 0.4, 12.)
            .finish(-14.),
        // Une cloche fêlée : deux notes qui se gênent.
        new()
            .note(BELL, 0., step(-1), 1., 330.)
            .note(BELL, 0., step(-1) * 1.045, 0.8, 300.)
            .touch(0., 1700., 0.9, 22.)
            .finish(-15.),
        // De l'air qui s'arrête net, sans note.
        new()
            .air(0., 210., [2600., 420.], 0.12, 1.6)
            .touch(0., 1100., 0.9, 30.)
            .finish(-15.),
        // Un petit verre qui se casse.
        [
            (0., 3130.),
            (11., 4270.),
            (26., 3650.),
            (47., 5230.),
            (74., 4480.),
            (112., 5870.),
        ]
        .into_iter()
        .enumerate()
        .fold(new(), |draft, (i, (at, hz))| {
            draft.note(BELL, at, hz, 0.8 - 0.1 * i as f32, 150.)
        })
        .touch(0., 3200., 2.2, 34.)
        .slide(0., [210., 120.], 12., 0.8, 90.)
        .finish(-18.),
    ]
    .map(buffer)
    .to_vec();
    all.push(old());
    all
}

/// The one before: a note that falls.
fn old() -> SamplesBuffer {
    let mut random = 0x7f4a_7c15u32;
    let mut before = 0.;
    let length = 0.32;
    let samples = (0..(RATE as f32 * length) as u32).map(|n| {
        let t = n as f32 / RATE as f32;
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        let noise = random as f32 / u32::MAX as f32 * 2. - 1.;
        let high = noise - before * 0.7;
        before = noise;
        let note = 0.22 * (TAU * t * (470. - 690. * t)).sin() * (-t * 11.).exp();
        let edges = (t / 0.001).min(1.) * ((length - t) / 0.006).clamp(0., 1.);
        edges * (note + 0.08 * high * (-t * 45.).exp())
    });
    buffer(samples.collect())
}
