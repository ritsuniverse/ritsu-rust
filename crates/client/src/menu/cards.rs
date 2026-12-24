//! The last play and the queue, one click away.
use ritsu_contracts::{advanced, home::Outcome, mods, profiles::PlayConfig};

pub(super) fn outcome(outcome: Outcome) -> String {
    match outcome {
        Outcome::Finished(accuracy) => format!("{accuracy:.2}%"),
        Outcome::Failed(0) => "Failed".into(),
        Outcome::Failed(percent) => format!("Failed at {percent}%"),
        Outcome::Left => "Not finished".into(),
    }
}

pub(super) fn ago(seconds: u64) -> String {
    match seconds {
        0..60 => "just now".into(),
        60..3600 => format!("{} min ago", seconds / 60),
        3600..86400 => format!("{} h ago", seconds / 3600),
        86400..172_800 => "yesterday".into(),
        _ => format!("{} days ago", seconds / 86400),
    }
}

/// Short names, in the order of the mod screen.
pub(super) fn codes(config: &PlayConfig) -> Vec<&'static str> {
    let bits = mods::ALL
        .iter()
        .map(|m| m.1)
        .filter(|code| config.active(code));
    let others = advanced::all()
        .map(|spec| spec.code)
        .filter(|code| !mods::ALL.iter().any(|m| m.1 == *code) && config.active(code));
    bits.chain(others).collect()
}
