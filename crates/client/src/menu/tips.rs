//! One piece of advice each time the player comes back to the menu.
use crate::shortcuts::Command as Cmd;
use egui::Context;

/// Text between asterisks is a key, drawn in white.
pub(super) fn all(ctx: &Context) -> Vec<String> {
    let key = |command: Cmd| command.active(ctx).label();
    let mut tips: Vec<String> = [
        (Cmd::Settings, "opens the settings from most screens."),
        (Cmd::Music, "opens the music player."),
        (
            Cmd::Continue,
            "starts your last play again, with the same mods.",
        ),
        (Cmd::Random, "picks a random beatmap in Song Select."),
        (
            Cmd::PreviousRandom,
            "goes back to the beatmap you had before a random one.",
        ),
        (
            Cmd::Toggle,
            "pauses a replay. Drag its progress bar to move through it.",
        ),
        (Cmd::Stats, "shows how smoothly Ritsu is running."),
    ]
    .into_iter()
    .map(|(command, text)| format!("*{}* {text}", key(command)))
    .collect();
    tips.extend(
        [
            "*Ctrl+Shift+P* finds any beatmap, screen or command.",
            "Scroll over the main menu to change the volume.",
            "Right-click your last play for more actions.",
            "Save the mods you often use together as a preset.",
            "Drop beatmaps, skins or replays on the window to import them.",
            "Nearly every shortcut can be changed in the settings.",
            "Interface too large or too small? Change the UI scaling in the settings.",
            "The main menu buttons can also be stacked. Look for Menus in the settings.",
        ]
        .map(String::from),
    );
    tips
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
