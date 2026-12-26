//! Ritsu ModMastery (MIT): plays graded A or better, for each mod or exact
//! combination of difficulty mods.

/// Plays that a tier asks for. The first one is no tier at all.
pub const STEPS: [u32; 8] = [0, 10, 25, 50, 100, 250, 500, 1000];
pub const LAST: usize = STEPS.len() - 1;
/// In the order of the badge pictures.
pub const KEYS: [&str; 30] = [
    "NM", "EZ", "HR", "DT", "HT", "HD", "FL", "DTHD", "DTHR", "HRHD", "DTHDHR", "HDFL", "HTHD",
    "EZHD", "NF", "SD", "PF", "RX", "AP", "SO", "CG", "DCY", "DFK", "HST", "MC", "NL", "HFR",
    "RSL", "SA", "SOT",
];
/// Where each group starts and ends in `KEYS`: difficulty, combinations,
/// safety, variants, then Ritsu's own mods.
pub const GROUPS: [(usize, usize); 5] = [(0, 7), (7, 14), (14, 17), (17, 20), (20, 30)];

pub fn tier(plays: u32) -> usize {
    STEPS.partition_point(|&step| step <= plays) - 1
}
/// Plays asked by the next tier.
pub fn next(plays: u32) -> Option<u32> {
    STEPS.get(tier(plays) + 1).copied()
}
/// Part of the way to the next tier, 1 for the last one.
pub fn progress(plays: u32) -> f32 {
    let from = STEPS[tier(plays)];
    next(plays).map_or(1., |to| (plays - from) as f32 / (to - from) as f32)
}
/// "DTHDHR" as the mods it stands for.
pub fn codes(key: &str) -> Vec<&str> {
    let pair = key.len() > 3 && key.len().is_multiple_of(2);
    if pair {
        (0..key.len()).step_by(2).map(|i| &key[i..i + 2]).collect()
    } else {
        vec![key]
    }
}

/// What a play counts for, as places in `KEYS`.
pub fn badges<'a>(mods: impl IntoIterator<Item = &'a str>) -> Vec<usize> {
    let mods: Vec<_> = mods
        .into_iter()
        .map(|code| match code {
            "NC" => "DT",
            "DC" => "HT",
            code => code,
        })
        .collect();
    let has = |code: &str| mods.contains(&code);
    let at = |key: &str| KEYS.iter().position(|k| *k == key);
    let assists: Vec<_> = ["RX", "AP"].into_iter().filter(|c| has(c)).collect();
    if !assists.is_empty() {
        return assists.into_iter().filter_map(at).collect();
    }
    let exact: String = ["DT", "HT", "EZ", "HR", "HD", "FL"]
        .into_iter()
        .filter(|code| has(code))
        .collect();
    let mut found: Vec<_> = match exact.as_str() {
        "" => at("NM"),
        "DTHRHD" => at("DTHDHR"),
        key => at(key),
    }
    .into_iter()
    .collect();
    let others = ["NF", "SO"].iter().chain(&KEYS[GROUPS[4].0..GROUPS[4].1]);
    found.extend(others.filter(|code| has(code)).filter_map(|code| at(code)));
    let strict = ["PF", "SD"].into_iter().find(|code| has(code));
    found.extend(strict.and_then(at));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(label: &str) -> Vec<&'static str> {
        badges(label.split(' ')).iter().map(|&i| KEYS[i]).collect()
    }
    #[test]
    fn combinations_are_exact_and_assists_stand_alone() {
        assert_eq!(named("HR HD NC PF SD NF"), ["DTHDHR", "NF", "PF"]);
        assert_eq!(named("RX HD PF"), ["RX"]);
        assert_eq!(named("DC HD SO"), ["HTHD", "SO"]);
        assert_eq!(named("HST"), ["NM", "HST"]);
        assert!(named("EZ FL").is_empty());
    }
    #[test]
    fn a_tier_starts_with_its_own_step() {
        assert_eq!([0, 9, 10, 999, 1000].map(tier), [0, 0, 1, 6, 7]);
        assert_eq!((next(10), next(1000)), (Some(25), None));
        assert_eq!((progress(5), progress(5000)), (0.5, 1.));
    }
    #[test]
    fn a_badge_says_its_mods() {
        assert_eq!(codes("DTHDHR"), ["DT", "HD", "HR"]);
        assert_eq!((codes("NM"), codes("HFR")), (vec!["NM"], vec!["HFR"]));
        let groups: Vec<_> = GROUPS.iter().map(|&(a, b)| b - a).collect();
        assert_eq!(groups.iter().sum::<usize>(), KEYS.len());
    }
}
