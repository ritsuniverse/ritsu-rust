//! What the page says: names, dates and amounts.
use super::*;
use ritsu_contracts::profiles::{
    calendar, mastery,
    page::Rule,
    report::{Change, News},
};
use ritsu_lang::count;

pub(super) use crate::song_select::modern::stats::thousands;

pub(super) fn section(section: Section) -> &'static str {
    match section {
        Section::Scores => tr("prof.scores"),
        Section::Mastery => tr("prof.mastery"),
        Section::History => tr("prof.history"),
        Section::Changes => tr("prof.changes"),
        Section::Goals => tr("prof.achievements"),
        Section::Ranking => tr("prof.ranking"),
    }
}
pub(super) fn tab(tab: Tab, layout: Layout) -> &'static str {
    match tab {
        Tab::Of(of) => section(of),
        Tab::Front if layout == Layout::Journal => tr("prof.journal"),
        Tab::Front => tr("prof.progress"),
    }
}
pub(super) fn period(period: Period) -> &'static str {
    match period {
        Period::Week => tr("prof.week"),
        Period::Month => tr("prof.month"),
        Period::Quarter => tr("prof.quarter"),
        Period::Year => tr("prof.year"),
        Period::All => tr("prof.all"),
    }
}
/// "in 90 days"
fn within(of: Period) -> String {
    match of {
        Period::All => tr("prof.since_start").into(),
        _ => fill("prof.in", &[("period", &period(of))]),
    }
}
/// "last 90 days"
pub(super) fn last(of: Period) -> String {
    match of {
        Period::All => tr("prof.since_start").into(),
        _ => fill("prof.last", &[("period", &period(of))]),
    }
}
pub(super) fn metric(metric: Metric) -> &'static str {
    match metric {
        Metric::Pp => tr("prof.performance"),
        Metric::Rank => tr("prof.rank"),
        Metric::Accuracy => tr("prof.accuracy"),
        Metric::Plays => tr("prof.plays"),
        Metric::Time => tr("prof.time"),
    }
}

/// A whole amount, never below zero.
pub(super) fn whole(value: f64) -> String {
    thousands(value.max(0.).round() as u64)
}
pub(super) fn large(value: u128) -> String {
    thousands(value.min(u64::MAX.into()) as u64)
}
pub(super) fn hours(seconds: f64) -> String {
    let minutes = (seconds / 60.) as u64;
    format!("{}h {:02}m", thousands(minutes / 60), minutes % 60)
}
pub(super) fn percent(value: f64) -> String {
    format!("{value:.2}%")
}
/// The value of a metric, with its unit apart when it has one.
pub(super) fn value(metric: Metric, value: f64) -> (String, &'static str) {
    match metric {
        Metric::Pp => (whole(value), "pp"),
        Metric::Rank => (format!("#{}", whole(value)), ""),
        Metric::Accuracy => (percent(value), ""),
        Metric::Plays => (whole(value), ""),
        Metric::Time => (hours(value), ""),
    }
}
/// How it changed: in colour, then the rest.
pub(super) fn change(
    metric: Metric,
    change: Change,
    of: Period,
) -> (Option<(String, Color32)>, String) {
    let quiet = matches!(metric, Metric::Plays | Metric::Time);
    let by = match change {
        Change::Unknown => return (None, within(of)),
        Change::None => {
            let text = fill("prof.no_change", &[("within", &within(of))]);
            return (None, text);
        }
        Change::By(by) => by,
    };
    let amount = match metric {
        Metric::Accuracy => fill("prof.points", &[("n", &format!("{:.2}", by.abs()))]),
        Metric::Time => hours(by.abs()),
        _ => whole(by.abs()),
    };
    let ink = match by > 0. {
        _ if quiet => TEXT,
        true => LIME,
        false => Color32::from_rgb(255, 157, 157),
    };
    let arrow = if by > 0. { "▲" } else { "▼" };
    let rest = if quiet || metric == Metric::Accuracy {
        fill("prof.before", &[("period", &period(of))])
    } else {
        within(of)
    };
    (Some((format!("{arrow} {amount}"), ink)), rest)
}

const MONTHS: [&str; 12] = [
    "prof.months.1",
    "prof.months.2",
    "prof.months.3",
    "prof.months.4",
    "prof.months.5",
    "prof.months.6",
    "prof.months.7",
    "prof.months.8",
    "prof.months.9",
    "prof.months.10",
    "prof.months.11",
    "prof.months.12",
];
const SHORT: [&str; 12] = [
    "prof.short.1",
    "prof.short.2",
    "prof.short.3",
    "prof.short.4",
    "prof.short.5",
    "prof.short.6",
    "prof.short.7",
    "prof.short.8",
    "prof.short.9",
    "prof.short.10",
    "prof.short.11",
    "prof.short.12",
];
const DAYS: [&str; 7] = [
    "prof.days.1",
    "prof.days.2",
    "prof.days.3",
    "prof.days.4",
    "prof.days.5",
    "prof.days.6",
    "prof.days.7",
];
/// "Dec"
pub(super) fn short_month(day: u64) -> &'static str {
    tr(SHORT[calendar::date(day).1 as usize - 1])
}
/// "December 2026"
pub(super) fn month(day: u64) -> String {
    let (year, month, _) = calendar::date(day);
    format!("{} {year}", tr(MONTHS[month as usize - 1]))
}
/// "26 Dec"
pub(super) fn short(day: u64) -> String {
    format!("{} {}", calendar::date(day).2, short_month(day))
}
/// "Saturday 26 December", with the year when it is another one.
pub(super) fn long(day: u64, today: u64) -> String {
    match today.saturating_sub(day) {
        0 => return tr("prof.today").into(),
        1 => return tr("prof.yesterday").into(),
        _ => {}
    }
    let (year, month, date) = calendar::date(day);
    let week = tr(DAYS[calendar::weekday(day)]);
    let month = tr(MONTHS[month as usize - 1]);
    let same = calendar::date(today).0 == year;
    if same {
        format!("{week} {date} {month}")
    } else {
        format!("{week} {date} {month} {year}")
    }
}
/// In whole days, then weeks and months.
pub(super) fn since(day: u64, today: u64) -> String {
    match today.saturating_sub(day) as usize {
        0 => tr("prof.ago_today").into(),
        1 => tr("ago.yesterday").into(),
        n @ 2..14 => count("ago.days", n),
        n @ 14..60 => count("prof.weeks_ago", (n + 3) / 7),
        n => count("prof.months_ago", (n * 10 + 152) / 304),
    }
}

pub(super) fn news(entry: &Entry, facts: &Facts<'_>, page: &Page, news: News) -> (String, String) {
    let map = || page.named(facts, entry);
    match news {
        News::Top { place: 1, .. } => (tr("prof.new_best").into(), map()),
        News::Top { place, .. } => (fill("prof.new_top", &[("n", &place)]), map()),
        News::Milestone(pp) => {
            let title = fill("prof.reached", &[("pp", &thousands(pp.into()))]);
            (title, fill("prof.reached_with", &[("map", &map())]))
        }
        News::Mastery { key, tier } => {
            let step = thousands(mastery::STEPS[tier].into());
            (badge(key, tier), fill("prof.tier_plays", &[("n", &step)]))
        }
        News::Hardest(_) => (tr("prof.hardest").into(), map()),
    }
}
/// "HD HR tier 3"
pub(super) fn badge(key: usize, tier: usize) -> String {
    let mods = mastery::codes(mastery::KEYS[key]).join(" ");
    fill("prof.tier", &[("mods", &mods), ("n", &tier)])
}
/// Everything about a badge, for its tip.
pub(super) fn mastery_tip(key: usize, plays: u32) -> String {
    let codes = mastery::codes(mastery::KEYS[key]);
    let names: Vec<_> = codes
        .iter()
        .map(|code| match *code {
            "NM" => tr("prof.nomod"),
            code => crate::mods::name(code),
        })
        .collect();
    let tier = mastery::tier(plays);
    let title = format!(
        "{} · {}",
        names.join(" + "),
        fill("prof.tier_of", &[("n", &tier), ("most", &mastery::LAST)])
    );
    let next = match mastery::next(plays) {
        Some(to) => count("prof.until_next", (to - plays) as usize),
        None => tr("prof.last_tier").into(),
    };
    let done = count("prof.graded", plays as usize);
    format!("{title}\n{done}\n{next}")
}

pub(super) fn kind(kind: Kind) -> (&'static str, &'static str) {
    match kind {
        Kind::Normal => (tr("prof.kind.normal"), tr("prof.kind.normal_more")),
        Kind::Ruled => (tr("prof.kind.ruled"), tr("prof.kind.ruled_more")),
        Kind::Sudden => (tr("prof.kind.sudden"), tr("prof.kind.sudden_more")),
        Kind::Perfect => (tr("prof.kind.perfect"), tr("prof.kind.perfect_more")),
        Kind::Speedrun => (tr("prof.kind.speedrun"), tr("prof.kind.speedrun_more")),
    }
}
pub(super) fn rule(rule: Rule) -> &'static str {
    match rule {
        Rule::Free => tr("prof.rule.free"),
        Rule::Only => tr("prof.rule.only"),
        Rule::Block => tr("prof.rule.block"),
        Rule::Select => tr("prof.rule.select"),
    }
}
/// The rule of a profile in a few words, when it has one.
pub(super) fn ruled(sheet: &Sheet) -> Option<(&'static str, String)> {
    let text = match sheet.rule {
        _ if !sheet.ruled() => return None,
        Rule::Free => return None,
        Rule::Only => tr("prof.rule.only_short"),
        Rule::Block => tr("prof.rule.block_short"),
        Rule::Select => tr("prof.rule.select_short"),
    };
    let all = ritsu_contracts::mods::ALL.iter();
    let on = all.filter(|m| ritsu_contracts::mods::selected(sheet.mods, m.0));
    Some((text, on.map(|m| m.1).collect::<Vec<_>>().join(", ")))
}
/// Why a play gives no pp.
pub(super) fn reason(reason: &str) -> &'static str {
    match reason {
        "Failed" => tr("prof.failed"),
        "Play excluded" => tr("prof.why.play"),
        "Difficulty excluded" => tr("prof.why.map"),
        "Set excluded" => tr("prof.why.set"),
        "Practice play" => tr("prof.why.practice"),
        "Relax / Autopilot disabled" => tr("prof.why.assist"),
        "Locally modified map" => tr("prof.why.modified"),
        "Unknown map status" => tr("prof.why.unknown"),
        "Unranked map" => tr("prof.why.unranked"),
        "Unranked mods" => tr("prof.why.mods"),
        "No PP estimate" => tr("prof.why.unavailable"),
        _ => tr("prof.why.unclear"),
    }
}
pub(super) fn mode(mode: Ruleset) -> &'static str {
    match mode {
        Ruleset::Osu => "osu!",
        Ruleset::Taiko => "osu!taiko",
        Ruleset::Catch => "osu!catch",
        Ruleset::Mania => "osu!mania",
    }
}
