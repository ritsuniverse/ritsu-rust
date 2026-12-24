//! Mod shortcuts. The letters follow ClassicModHotkeyHandler and the speed steps
//! follow ModSpeedHotkeyHandler from Ritsu's C# client (ppy Pty Ltd, MIT).
use super::*;

const LETTERS: [(Key, &[&str]); 10] = [
    (Key::Q, &["EZ"]),
    (Key::W, &["NF"]),
    (Key::E, &["HT", "DC"]),
    (Key::A, &["HR"]),
    (Key::S, &["SD", "PF"]),
    (Key::D, &["DT", "NC"]),
    (Key::F, &["HD", "TC"]),
    (Key::G, &["FL", "BL"]),
    (Key::Z, &["RX"]),
    (Key::V, &["AT", "CN"]),
];
const SPEED_STEP: f64 = 0.05;

pub(super) fn shortcut(code: &str) -> Option<Key> {
    LETTERS
        .iter()
        .find(|(_, codes)| codes.contains(&code))
        .map(|&(key, _)| key)
}

pub(super) fn apply(ctx: &Context, draft: &mut PlayConfig, pitched: &mut bool) {
    let taps: Vec<(Key, Modifiers)> = ctx.input(|i| {
        i.events
            .iter()
            .filter_map(|event| match event {
                Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    modifiers,
                    ..
                } => Some((*key, *modifiers)),
                _ => None,
            })
            .collect()
    });
    remember_pitch(draft, pitched);
    for (key, held) in taps {
        if held.alt {
            continue;
        }
        if held.ctrl || held.command {
            match key {
                Key::ArrowUp if !held.shift => change_speed(draft, SPEED_STEP, *pitched),
                Key::ArrowDown if !held.shift => change_speed(draft, -SPEED_STEP, *pitched),
                _ => {}
            }
        } else if key == Key::Backspace && !held.shift {
            *draft = PlayConfig::standard(0);
        } else if let Some((_, codes)) = LETTERS.iter().find(|(letter, _)| *letter == key) {
            cycle(draft, codes, held.shift);
        }
        remember_pitch(draft, pitched);
    }
}

fn remember_pitch(draft: &PlayConfig, pitched: &mut bool) {
    if draft.active("NC") || draft.active("DC") {
        *pitched = true;
    } else if draft.active("DT") || draft.active("HT") {
        *pitched = false;
    }
}

/// Each press moves to the next mod of the key, then to none. Shift goes backwards.
fn cycle(draft: &mut PlayConfig, codes: &[&str], backwards: bool) {
    let codes: Vec<&str> = codes
        .iter()
        .copied()
        .filter(|code| is_bit(code) || advanced::spec(code).is_some())
        .collect();
    let current = codes.iter().position(|code| draft.active(code));
    let next = match (current, backwards) {
        (None, false) => Some(0),
        (None, true) => codes.len().checked_sub(1),
        (Some(index), false) => Some(index + 1),
        (Some(index), true) => index.checked_sub(1),
    };
    if let Some(index) = current {
        draft.toggle(codes[index]);
    }
    if let Some(code) = next.and_then(|index| codes.get(index))
        && !draft.active(code)
    {
        draft.toggle(code);
    }
}

/// Switches between the slow and fast mods, and removes them at normal speed.
fn change_speed(draft: &mut PlayConfig, delta: f64, pitched: bool) {
    let target = ((draft.rate() + delta) * 100.).round() / 100.;
    if (target - 1.).abs() < 0.005 {
        for code in ["DT", "NC", "HT", "DC"] {
            if draft.active(code) {
                draft.toggle(code);
            }
        }
        return;
    }
    let code = match (target < 1., pitched) {
        (true, false) => "HT",
        (true, true) => "DC",
        (false, false) => "DT",
        (false, true) => "NC",
    };
    if !draft.active(code) {
        draft.toggle(code);
    }
    let setting = advanced::spec(code)
        .and_then(|spec| spec.settings.iter().find(|s| s.key == "speed_change"));
    if let Some(setting) = setting {
        parameters::store(draft, code, setting, target);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tap(draft: &mut PlayConfig, pitched: &mut bool, key: Key, modifiers: Modifiers) {
        let ctx = Context::default();
        let input = egui::RawInput {
            events: vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        };
        let mut done = false;
        let _ = ctx.run(input, |ctx| {
            if !std::mem::replace(&mut done, true) {
                apply(ctx, draft, pitched);
            }
        });
    }

    #[test]
    fn letters_cycle_in_both_directions() {
        let mut draft = PlayConfig::standard(0);
        let mut pitched = false;
        for expected in [Some("DT"), Some("NC"), None] {
            tap(&mut draft, &mut pitched, Key::D, Modifiers::NONE);
            for code in ["DT", "NC"] {
                assert_eq!(draft.active(code), expected == Some(code), "{expected:?}");
            }
        }
        for expected in [Some("PF"), Some("SD"), None] {
            tap(&mut draft, &mut pitched, Key::S, Modifiers::SHIFT);
            for code in ["SD", "PF"] {
                assert_eq!(draft.active(code), expected == Some(code), "{expected:?}");
            }
        }
        tap(&mut draft, &mut pitched, Key::A, Modifiers::CTRL);
        assert!(empty(&draft));
        tap(&mut draft, &mut pitched, Key::A, Modifiers::NONE);
        assert!(draft.active("HR"));
        tap(&mut draft, &mut pitched, Key::Backspace, Modifiers::NONE);
        assert!(empty(&draft));
    }

    #[test]
    fn speed_steps_cross_normal_speed_and_keep_the_pitch_choice() {
        let mut draft = PlayConfig::standard(mods::HD);
        let mut pitched = false;
        tap(&mut draft, &mut pitched, Key::ArrowUp, Modifiers::CTRL);
        assert!(draft.active("DT"));
        assert_eq!(draft.rate(), 1.05);
        tap(&mut draft, &mut pitched, Key::ArrowDown, Modifiers::CTRL);
        assert_eq!(draft, PlayConfig::standard(mods::HD));
        draft.toggle("NC");
        draft.set_value("NC", "speed_change", 1.05);
        for _ in 0..2 {
            tap(&mut draft, &mut pitched, Key::ArrowDown, Modifiers::CTRL);
        }
        assert!(draft.active("DC") && draft.active("HD"));
        assert_eq!(draft.rate(), 0.95);
        draft.validate().unwrap();
    }
}
