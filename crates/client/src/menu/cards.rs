//! The last play and the queue, one click away.
use ritsu_contracts::home::Outcome;
use ritsu_lang::{count, fill, tr};

pub(super) fn outcome(outcome: Outcome) -> String {
    match outcome {
        Outcome::Finished(accuracy) => format!("{accuracy:.2}%"),
        Outcome::Failed(0) => tr("continue.failed").into(),
        Outcome::Failed(percent) => fill("continue.failed_at", &[("percent", &percent)]),
        Outcome::Left => tr("continue.left").into(),
    }
}

pub(crate) fn ago(seconds: u64) -> String {
    let whole = |unit: u64| (seconds / unit) as usize;
    match seconds {
        0..60 => tr("ago.now").into(),
        60..3600 => count("ago.minutes", whole(60)),
        3600..86400 => count("ago.hours", whole(3600)),
        86400..172_800 => tr("ago.yesterday").into(),
        _ => count("ago.days", whole(86400)),
    }
}
