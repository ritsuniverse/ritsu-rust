//! Mod shortcuts. The letters follow ClassicModHotkeyHandler and
//! SequentialModHotkeyHandler, and the speed steps ModSpeedHotkeyHandler, from
//! Ritsu's C# client (ppy Pty Ltd, MIT).
use super::about::{COLUMNS, Family};
use egui::{Context, Event, Key, Modifiers};
use ritsu_contracts::{
    picked::Picked, presets::Preset, profiles::PlayConfig, song_select::ModKeys,
};

const LETTERS: [(Key, &[&str]); 11] = [
    (Key::Q, &["EZ"]),
    (Key::W, &["NF"]),
    (Key::E, &["HT", "DC"]),
    (Key::A, &["HR"]),
    (Key::S, &["SD", "PF"]),
    (Key::D, &["DT", "NC"]),
    (Key::F, &["HD", "TC"]),
    (Key::G, &["FL", "BL"]),
    (Key::Z, &["RX"]),
    (Key::X, &["AP"]),
    (Key::V, &["AT", "CN"]),
];
const ROWS: [(Family, &[Key]); 3] = [
    (
        Family::Reduction,
        &[
            Key::Q,
            Key::W,
            Key::E,
            Key::R,
            Key::T,
            Key::Y,
            Key::U,
            Key::I,
            Key::O,
            Key::P,
        ],
    ),
    (
        Family::Increase,
        &[
            Key::A,
            Key::S,
            Key::D,
            Key::F,
            Key::G,
            Key::H,
            Key::J,
            Key::K,
            Key::L,
        ],
    ),
    (
        Family::Automation,
        &[Key::Z, Key::X, Key::C, Key::V, Key::B, Key::N, Key::M],
    ),
];
const DIGITS: [Key; 10] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
    Key::Num8,
    Key::Num9,
    Key::Num0,
];
const SPEED_STEP: f64 = 0.05;

pub(crate) fn speed_step(ctx: &Context) -> Option<f64> {
    use crate::shortcuts::{Command, consume};
    if consume(ctx, Command::IncreaseModSpeed) {
        Some(SPEED_STEP)
    } else if consume(ctx, Command::DecreaseModSpeed) {
        Some(-SPEED_STEP)
    } else {
        None
    }
}

/// The one to write next to a mod.
pub(super) fn of(picked: &Picked, code: &str, style: ModKeys) -> Option<Key> {
    if style == ModKeys::Classic {
        // Only the first of the mods that share it.
        let mut all = LETTERS.iter();
        return all.find(|(_, codes)| codes[0] == code).map(|&(key, _)| key);
    }
    row(picked, code).map(|(key, _)| key)
}

fn listed(picked: &Picked, family: Family) -> Vec<&'static str> {
    let all = picked.all();
    let parts = COLUMNS.iter().copied().flatten();
    let codes = parts.filter(|part| part.0 == family).flat_map(|p| p.2);
    codes.copied().filter(|code| all.contains(code)).collect()
}

fn row(picked: &Picked, code: &str) -> Option<(Key, usize)> {
    ROWS.iter().find_map(|(family, keys)| {
        let place = listed(picked, *family).iter().position(|c| *c == code)?;
        keys.get(place).map(|&key| (key, place))
    })
}

fn taps(ctx: &Context) -> Vec<(Key, Modifiers)> {
    ctx.input(|i| {
        let taps = i.events.iter().filter_map(|event| match event {
            Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } => Some((*key, *modifiers)),
            _ => None,
        });
        taps.collect()
    })
}

/// 1 to 0 use the first ten presets, or remove the one in use.
pub(super) fn presets(ctx: &Context, config: &mut PlayConfig, presets: &[Preset]) {
    for (key, held) in taps(ctx) {
        let place = DIGITS.iter().position(|digit| *digit == key);
        if held.is_none()
            && let Some(preset) = place.and_then(|place| presets.get(place))
        {
            *config = if super::same(config, &preset.config) {
                PlayConfig::standard(0)
            } else {
                preset.config.clone()
            };
        }
    }
}

pub(crate) fn apply(ctx: &Context, picked: &mut Picked, pitched: &mut bool, style: ModKeys) {
    remember_pitch(picked, pitched);
    for (key, held) in taps(ctx) {
        if held.alt || held.ctrl || held.command {
            continue;
        }
        if key == Key::Backspace && !held.shift {
            picked.clear();
        } else if style == ModKeys::Classic {
            if let Some((_, codes)) = LETTERS.iter().find(|(letter, _)| *letter == key) {
                picked.cycle(codes, held.shift);
            }
        } else if let Some((family, keys)) = ROWS.iter().find(|row| row.1.contains(&key)) {
            let place = keys.iter().position(|k| *k == key).unwrap_or_default();
            if let Some(code) = listed(picked, *family).get(place) {
                picked.toggle(code);
            }
        }
        remember_pitch(picked, pitched);
    }
}

pub(super) fn remember_pitch(picked: &Picked, pitched: &mut bool) {
    if picked.active("NC") || picked.active("DC") {
        *pitched = true;
    } else if picked.active("DT") || picked.active("HT") {
        *pitched = false;
    }
}
