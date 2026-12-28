//! Standard osu! mod bits shared by simulation, UI, local records and rosu-pp.
//! NC and PF include their base bits. A bare extension bit isn't a valid record.
pub const NF: u32 = 1;
pub const EZ: u32 = 2;
pub const HD: u32 = 8;
pub const HR: u32 = 16;
pub const SD: u32 = 32;
pub const DT: u32 = 64;
pub const FL: u32 = 1024;
pub const SO: u32 = 4096;
pub const HT: u32 = 256;
pub const NC: u32 = 512 | DT;
pub const PF: u32 = 16384 | SD;

pub const ALL: &[(u32, &str, &str)] = &[
    (EZ, "EZ", "Easy"),
    (NF, "NF", "No Fail"),
    (HT, "HT", "Half Time"),
    (HR, "HR", "Hard Rock"),
    (SD, "SD", "Sudden Death"),
    (PF, "PF", "Perfect"),
    (DT, "DT", "Double Time"),
    (NC, "NC", "Nightcore"),
    (HD, "HD", "Hidden"),
    (FL, "FL", "Flashlight"),
    (SO, "SO", "Spun Out"),
];

const STATS: u32 = EZ | HR;
const SPEED: u32 = HT | NC;
const FAILURE: u32 = NF | PF;

pub fn valid(bits: u32) -> bool {
    bits & !(STATS | SPEED | FAILURE | HD | FL | SO) == 0
        && matches!(bits & STATS, 0 | EZ | HR)
        && matches!(bits & SPEED, 0 | HT | DT | NC)
        && matches!(bits & FAILURE, 0 | NF | SD | PF)
}

fn group(choice: u32) -> u32 {
    match choice {
        EZ | HR => STATS,
        HT | DT | NC => SPEED,
        SD | PF | NF => FAILURE,
        _ => choice,
    }
}

pub fn selected(bits: u32, choice: u32) -> bool {
    bits & group(choice) == choice
}

pub fn toggle(bits: u32, choice: u32) -> u32 {
    let cleared = bits & !group(choice);
    if selected(bits, choice) {
        cleared
    } else {
        cleared | choice
    }
}

pub fn label(bits: u32) -> String {
    if bits == 0 {
        return "No mods".into();
    }
    ALL.iter()
        .filter(|&&(choice, _, _)| selected(bits, choice))
        .map(|&(_, name, _)| name)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Older native recordings may store the Nightcore extension on its own.
pub fn native_rate(bits: u32) -> f64 {
    if bits & NC != 0 {
        1.5
    } else {
        rate(bits)
    }
}

pub fn validate_native_rate(bits: u32, speed: f64) -> Result<(), String> {
    let matches_mod = if bits & HT != 0 {
        speed < 1. && bits & NC == 0
    } else if bits & NC != 0 {
        speed > 1.
    } else {
        speed == 1.
    };
    if !(0.5..=2.).contains(&speed)
        || !matches_mod
        || (speed * 100. - (speed * 100.).round()).abs() > 1e-8
    {
        return Err("Choose a speed from 0.50x to 2.00x matching the selected mods.".into());
    }
    Ok(())
}

pub fn rate(bits: u32) -> f64 {
    match bits & SPEED {
        HT => 0.75,
        DT | NC => 1.5,
        _ => 1.,
    }
}

/// Default settings from OsuScoreMultiplierCalculatorV2 (ppy Pty Ltd, MIT).
pub fn multiplier(bits: u32) -> f64 {
    [
        (EZ, 0.8),
        (NF, 0.5),
        (HT, 0.55),
        (HR, 1.09),
        (DT, 1.23),
        (HD, 1.04),
        (FL, 1.2),
        (SO, 0.95),
    ]
    .into_iter()
    .filter(|(flag, _)| bits & flag != 0)
    .map(|(_, factor)| factor)
    .product()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_canonical_combinations_round_trip() {
        let mut count = 0;
        for bits in (0..=32767).filter(|&b| valid(b)) {
            count += 1;
            let mut parsed = 0;
            for &(choice, _, _) in ALL {
                assert!(valid(toggle(bits, choice)));
                if selected(bits, choice) {
                    parsed |= choice;
                }
            }
            assert_eq!(parsed, bits);
        }
        assert_eq!(count, 3 * 4 * 4 * 2 * 4);
        assert!(!valid(u32::MAX));
        assert_eq!(toggle(NC | HD, DT), DT | HD);
        assert_eq!(toggle(SD | HR, PF), PF | HR);
        assert_eq!(label(NC | PF), "PF NC");
        assert_eq!(multiplier(NC | PF), 1.23);
        assert_eq!(rate(NC | HD), 1.5);
        assert_eq!(rate(HT | NF), 0.75);
    }
}
