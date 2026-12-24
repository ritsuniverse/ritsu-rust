//! One piece of advice each time the player comes back to the menu.
use crate::shortcuts::Command as Cmd;
use egui::Context;
use ritsu_lang::{fill, tr};

/// Text between asterisks is a key, drawn in white.
pub(super) fn all(ctx: &Context) -> Vec<String> {
    let key = |command: Cmd| command.active(ctx).label();
    vec![
        fill("tip.settings", &[("key", &key(Cmd::Settings))]),
        fill("tip.music", &[("key", &key(Cmd::Music))]),
        fill("tip.continue", &[("key", &key(Cmd::Continue))]),
        fill("tip.random", &[("key", &key(Cmd::Random))]),
        fill("tip.previous_random", &[("key", &key(Cmd::PreviousRandom))]),
        fill("tip.pause", &[("key", &key(Cmd::Toggle))]),
        fill("tip.stats", &[("key", &key(Cmd::Stats))]),
        fill("tip.search", &[("key", &key(Cmd::Find))]),
        tr("tip.volume").into(),
        tr("tip.last_play").into(),
        tr("tip.presets").into(),
        tr("tip.drop").into(),
        tr("tip.shortcuts").into(),
        tr("tip.scaling").into(),
        tr("tip.stacked").into(),
    ]
}

/// Any tip but the last one.
pub(super) fn pick(count: usize, last: Option<usize>, random: u64) -> usize {
    match last.filter(|&last| last < count) {
        Some(last) if count > 1 => {
            let next = (random % (count as u64 - 1)) as usize;
            next + usize::from(next >= last)
        }
        _ => (random % count.max(1) as u64) as usize,
    }
}

const DELAY: f32 = 0.6;
const RISE: f32 = 0.8;
const FALL: f32 = 2.;

/// How long a text of this length stays before it fades.
fn read(letters: usize) -> f32 {
    DELAY + 1.8 + 0.08 * letters as f32
}
pub(super) fn over(seconds: f32, letters: usize) -> bool {
    seconds >= read(letters) + FALL
}
/// From 0 to 1 while the tip appears.
pub(super) fn rise(seconds: f32) -> f32 {
    let t = ((seconds - DELAY) / RISE).clamp(0., 1.);
    if t >= 1. {
        1.
    } else {
        ritsu_framework::ui::motion::out_expo(t)
    }
}
/// Opacity after a number of seconds, for a text of a given length.
pub(super) fn opacity(seconds: f32, letters: usize) -> f32 {
    if seconds <= DELAY {
        return 0.;
    }
    rise(seconds) * (1. - (seconds - read(letters)) / FALL).clamp(0., 1.)
}
