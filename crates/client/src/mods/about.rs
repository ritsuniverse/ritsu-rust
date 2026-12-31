//! What each mod is called, says and looks like. The rules are in contracts.
use egui::Color32;
use ritsu_contracts::{
    advanced::{self, Setting},
    mods,
    picked::Picked,
    profiles::Ruleset,
};
use ritsu_lang::{fill, tr};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Family {
    Presets,
    Reduction,
    Automation,
    Increase,
    Challenge,
    Conversion,
    Fun,
}

impl Family {
    pub fn name(self) -> &'static str {
        match self {
            Self::Presets => tr("mods.presets"),
            Self::Reduction => tr("mods.reduction"),
            Self::Automation => tr("mods.automation"),
            Self::Increase => tr("mods.increase"),
            Self::Challenge => tr("mods.challenge"),
            Self::Conversion => tr("mods.conversion"),
            Self::Fun => tr("mods.fun"),
        }
    }
    pub const fn color(self) -> Color32 {
        let hex: u32 = match self {
            Self::Presets => 0xf7c04a,
            Self::Reduction => 0xb2ff66,
            Self::Automation => 0x66ccff,
            Self::Increase => 0xff6666,
            Self::Challenge => 0xff9d4d,
            Self::Conversion => 0x8c66ff,
            Self::Fun => 0xff66ab,
        };
        Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
    }
}

/// Mods listed together, under a title of their own or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Title {
    None,
    /// Another family under the first one of its column.
    Family,
    Fail,
    Training,
}
pub(super) type Part = (Family, Title, &'static [&'static str]);

/// The columns after the presets.
pub(super) const COLUMNS: [&[Part]; 5] = [
    &[
        (
            Family::Reduction,
            Title::None,
            &["EZ", "HST", "NF", "HT", "DC"],
        ),
        (
            Family::Automation,
            Title::Family,
            &["AT", "CN", "RX", "AP", "SO"],
        ),
    ],
    &[(
        Family::Increase,
        Title::None,
        &[
            "HR", "DT", "NC", "HD", "FI", "TC", "FL", "BL", "NL", "HFR", "DFK", "DCY", "RSL",
        ],
    )],
    &[
        (Family::Challenge, Title::Fail, &["SD", "PF", "AC", "MC"]),
        (
            Family::Challenge,
            Title::Training,
            &["ST", "TP", "AL", "SG", "ME", "MU"],
        ),
    ],
    &[(
        Family::Conversion,
        Title::None,
        &[
            "DA", "CL", "CG", "RDV2", "RD", "SA", "SOT", "MR", "SW", "DS", "1K", "2K", "3K", "4K",
            "5K", "6K", "7K", "8K", "9K",
        ],
    )],
    &[(
        Family::Fun,
        Title::None,
        &[
            "HS", "TR", "WG", "SI", "GR", "DF", "BR", "AD", "NS", "MG", "RP", "FR", "BU", "SY",
            "DP", "BM",
        ],
    )],
];

pub(crate) fn family(code: &str) -> Family {
    let parts = COLUMNS.iter().copied().flatten();
    let mut found = parts.filter(|part| part.2.contains(&code));
    found.next().map_or(Family::Fun, |part| part.0)
}

pub(crate) fn name(code: &str) -> &'static str {
    const KEYS: [&str; 9] = [
        "One Key",
        "Two Keys",
        "Three Keys",
        "Four Keys",
        "Five Keys",
        "Six Keys",
        "Seven Keys",
        "Eight Keys",
        "Nine Keys",
    ];
    if let Some(found) = mods::ALL.iter().find(|m| m.1 == code) {
        return found.2;
    }
    if let Some(spec) = advanced::spec(code) {
        return spec.name;
    }
    match code {
        "FI" => "Fade In",
        "SW" => "Swap",
        "DS" => "Dual Stages",
        _ => keys(code).map_or("", |n| KEYS[n - 1]),
    }
}

/// 4 for "4K".
fn keys(code: &str) -> Option<usize> {
    let n = code.strip_suffix('K')?.parse().ok()?;
    (1..=9).contains(&n).then_some(n)
}

pub(super) fn about(mode: Ruleset, code: &str) -> String {
    if let Some(n) = keys(code) {
        return if code == "1K" {
            tr("mods.one_key").into()
        } else {
            fill("mods.keys", &[("n", &n)])
        };
    }
    match (mode, code) {
        (Ruleset::Taiko, "EZ") => tr("mods.about.ez_taiko"),
        (Ruleset::Catch, "EZ") => tr("mods.about.ez_catch"),
        (Ruleset::Mania, "EZ") => tr("mods.about.ez_mania"),
        (Ruleset::Taiko, "HD") => tr("mods.about.hd_taiko"),
        (Ruleset::Catch, "HD") => tr("mods.about.hd_catch"),
        (Ruleset::Mania, "HD") => tr("mods.about.hd_mania"),
        (Ruleset::Catch, "MR") => tr("mods.about.mr_catch"),
        (Ruleset::Taiko | Ruleset::Mania, "MR") => tr("mods.about.mr_mania"),
        _ => everywhere(code),
    }
    .into()
}

fn everywhere(code: &str) -> &'static str {
    match code {
        "EZ" => tr("mods.about.ez"),
        "HST" => tr("mods.about.hst"),
        "NF" => tr("mods.about.nf"),
        "HT" => tr("mods.about.ht"),
        "DC" => tr("mods.about.dc"),
        "AT" => tr("mods.about.at"),
        "CN" => tr("mods.about.cn"),
        "RX" => tr("mods.about.rx"),
        "AP" => tr("mods.about.ap"),
        "SO" => tr("mods.about.so"),
        "HR" => tr("mods.about.hr"),
        "DT" => tr("mods.about.dt"),
        "NC" => tr("mods.about.nc"),
        "HD" => tr("mods.about.hd"),
        "TC" => tr("mods.about.tc"),
        "FL" => tr("mods.about.fl"),
        "BL" => tr("mods.about.bl"),
        "NL" => tr("mods.about.nl"),
        "HFR" => tr("mods.about.hfr"),
        "DFK" => tr("mods.about.dfk"),
        "DCY" => tr("mods.about.dcy"),
        "RSL" => tr("mods.about.rsl"),
        "SD" => tr("mods.about.sd"),
        "PF" => tr("mods.about.pf"),
        "AC" => tr("mods.about.ac"),
        "MC" => tr("mods.about.mc"),
        "ST" => tr("mods.about.st"),
        "TP" => tr("mods.about.tp"),
        "AL" => tr("mods.about.al"),
        "SG" => tr("mods.about.sg"),
        "ME" => tr("mods.about.me"),
        "MU" => tr("mods.about.mu"),
        "DA" => tr("mods.about.da"),
        "CL" => tr("mods.about.cl"),
        "CG" => tr("mods.about.cg"),
        "RDV2" => tr("mods.about.rdv2"),
        "RD" => tr("mods.about.rd"),
        "SA" => tr("mods.about.sa"),
        "SOT" => tr("mods.about.sot"),
        "MR" => tr("mods.about.mr"),
        "HS" => tr("mods.about.hs"),
        "TR" => tr("mods.about.tr"),
        "WG" => tr("mods.about.wg"),
        "SI" => tr("mods.about.si"),
        "GR" => tr("mods.about.gr"),
        "DF" => tr("mods.about.df"),
        "BR" => tr("mods.about.br"),
        "AD" => tr("mods.about.ad"),
        "NS" => tr("mods.about.ns"),
        "MG" => tr("mods.about.mg"),
        "RP" => tr("mods.about.rp"),
        "FR" => tr("mods.about.fr"),
        "BU" => tr("mods.about.bu"),
        "SY" => tr("mods.about.sy"),
        "DP" => tr("mods.about.dp"),
        "BM" => tr("mods.about.bm"),
        "FI" => tr("mods.about.fi"),
        "SW" => tr("mods.about.sw"),
        "DS" => tr("mods.about.ds"),
        _ => "",
    }
}

/// What else happens, besides what the mod does.
pub(super) fn note(code: &str) -> Option<&'static str> {
    (keys(code).is_some() || code == "DS").then(|| tr("mods.key_mods"))
}

/// Whose idea a mod was, when it does not come from osu!.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Origin {
    Ritsu,
    Modosu,
    Torii,
    Unfinished,
}

pub(super) fn origin(code: &str) -> Option<Origin> {
    Some(match code {
        "CG" | "MC" | "NL" | "RDV2" | "SA" | "ME" => Origin::Modosu,
        "HS" => Origin::Torii,
        "HST" | "DCY" | "RSL" | "HFR" | "SOT" => Origin::Ritsu,
        "DFK" => Origin::Unfinished,
        _ => return None,
    })
}

/// How a setting is changed.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Kind {
    Switch,
    Number { unit: &'static str },
    List(Vec<String>),
}

pub(super) fn setting(code: &str, setting: &Setting) -> (&'static str, Kind) {
    let list = |names: &[&'static str]| Kind::List(names.iter().map(|n| (*n).into()).collect());
    let name = match (code, setting.key) {
        (_, "speed_change") => tr("mods.set.speed"),
        ("HD", _) => tr("mods.set.only_fade"),
        ("FL", "follow_delay") => tr("mods.set.follow_delay"),
        ("FL", "size_multiplier") => tr("mods.set.light_size"),
        ("FL", _) => tr("mods.set.combo_size"),
        ("TP", _) => tr("mods.set.metronome"),
        (_, "Divisor" | "BeatDivisor") => tr("mods.set.divisor"),
        ("CG", "Distance") => tr("mods.set.square"),
        ("CG", "BreakDistance") => tr("mods.set.break_shift"),
        ("CG", "Break") => tr("mods.set.breaks"),
        ("CG", "BreakInterval") => tr("mods.set.run"),
        ("CG", "BreakObjects") => tr("mods.set.break_length"),
        ("CG", "FullMap") => tr("mods.set.full_map"),
        ("CG", "Offset") => tr("mods.set.skip"),
        ("CG", "Count") => tr("mods.set.circle_count"),
        ("CG", "Increasing") => tr("mods.set.growing"),
        ("CG", _) => tr("mods.set.kicksliders"),
        ("RD", _) => tr("mods.set.angles"),
        ("DA", "CS") => tr("select.circle_size"),
        ("DA", "AR") => tr("select.approach_rate"),
        ("DA", "OD") => tr("select.accuracy"),
        ("DA", _) => tr("select.drain"),
        ("MR", _) => tr("mods.set.axes"),
        ("HST", _) => tr("mods.set.stream_length"),
        ("NL", "Target") => tr("mods.set.to_convert"),
        ("NL", "Conversion") => tr("mods.set.replace"),
        ("NL", "ShortSliderThreshold") => tr("mods.set.short_limit"),
        ("NL", "DeathstreamsSlowingDown") => tr("mods.set.slow_streams"),
        ("NL", _) => tr("mods.set.slow_fast"),
        ("SA", "ObjectSpacing") => tr("mods.set.spacing"),
        ("SA", _) => tr("mods.set.longest_jump"),
        ("SOT", "StartSpacing") => tr("mods.set.first_spacing"),
        ("SOT", _) => tr("mods.set.last_spacing"),
        ("RDV2", "AimDistanceMultiplier") => tr("mods.set.jump_spacing"),
        ("RDV2", "StreamDistanceMultiplier") => tr("mods.set.stream_spacing"),
        ("RDV2", "RemoveStacks") => tr("mods.set.stacks"),
        ("RDV2", "AngleSharpness") => tr("mods.set.jump_angles"),
        ("RDV2", _) => tr("mods.set.stream_angles"),
        ("GR" | "DF", _) | ("AD", "scale") => tr("mods.set.first_size"),
        ("MC", _) => tr("mods.set.max_misses"),
        ("AC", "minimum_accuracy") => tr("mods.set.min_accuracy"),
        ("AC", _) => tr("mods.set.current_accuracy"),
        ("CL", "no_slider_head_accuracy") => tr("mods.set.by_parts"),
        ("CL", "classic_note_lock") => tr("mods.set.note_lock"),
        ("CL", "always_play_tail_sample") => tr("mods.set.tail_sample"),
        ("CL", _) => tr("mods.set.early_fade"),
        ("HS", "bank") => tr("mods.set.samples"),
        ("HS", _) => tr("mods.set.note_samples"),
        ("AP", _) => tr("mods.set.linear"),
        ("BR", "spin_speed") => tr("mods.set.roll"),
        ("BR", _) => tr("mods.set.direction"),
        ("ME", _) => tr("mods.set.tempo"),
        ("MU", "inverse_muting") => tr("mods.set.start_muted"),
        ("MU", "enable_metronome") => tr("mods.set.with_metronome"),
        ("MU", "mute_combo_count") => tr("mods.set.final_volume"),
        ("MU", _) => tr("mods.set.mute_hits"),
        ("AD" | "DCY", "style") => tr("mods.set.style"),
        ("WG" | "MG" | "RP", _) => tr("mods.set.strength"),
        ("BM", "max_size_combo_count") => tr("mods.set.max_size_combo"),
        ("BM", _) => tr("mods.set.last_size"),
        ("DP", "max_depth") => tr("mods.set.depth"),
        ("DP", _) => tr("mods.set.approach"),
        ("DCY", "interval_beats") => tr("mods.set.interval"),
        ("DCY", "minimum_note_spacing") => tr("mods.set.note_spacing"),
        ("DCY", _) => tr("mods.set.decoy_number"),
        ("NS", _) => tr("mods.set.hidden_combo"),
        _ => setting.label,
    };
    let numbered = |key: &dyn Fn(usize) -> String, n: usize| (1..=n).map(key).collect::<Vec<_>>();
    let kind = match (code, setting.key) {
        ("MR", _) => list(&[
            tr("mods.set.horizontal"),
            tr("mods.set.vertical"),
            tr("mods.set.both_axes"),
        ]),
        ("NL", "Target") => list(&[
            tr("mods.set.all_sliders"),
            tr("mods.set.short"),
            tr("mods.set.long"),
            tr("mods.set.repeats"),
        ]),
        ("NL", "Conversion") => list(&[
            tr("mods.set.streams"),
            tr("mods.set.head"),
            tr("mods.set.head_tail"),
        ]),
        ("HS", "bank") => list(&[
            tr("mods.set.map_samples"),
            tr("mods.set.normal"),
            tr("mods.set.soft"),
            tr("mods.set.drum"),
        ]),
        ("BR", "direction") => list(&[tr("mods.set.clockwise"), tr("mods.set.counterclockwise")]),
        ("DCY", "style") => list(&[tr("mods.set.colour"), tr("mods.set.greyscale")]),
        ("AD", "style") => {
            let mut names = vec![
                tr("mods.set.linear_style").to_owned(),
                tr("mods.set.gravity").to_owned(),
            ];
            names.extend(numbered(&|n| fill("mods.set.in_out", &[("n", &n)]), 2));
            names.extend(numbered(&|n| fill("mods.set.accelerate", &[("n", &n)]), 3));
            names.extend(numbered(&|n| fill("mods.set.decelerate", &[("n", &n)]), 3));
            Kind::List(names)
        }
        _ if (setting.min, setting.max, setting.step) == (0., 1., 1.) => Kind::Switch,
        _ => Kind::Number {
            unit: match (code, setting.key) {
                ("FL", "follow_delay") | ("NL", "ShortSliderThreshold") => " ms",
                ("AC", _) => "%",
                ("BR", _) => " rpm",
                (_, "speed_change" | "start_scale" | "scale" | "size_multiplier")
                | ("SA", "ObjectSpacing")
                | ("SOT" | "WG", _)
                | ("RDV2", "AimDistanceMultiplier" | "StreamDistanceMultiplier")
                | ("BM", "max_cursor_size") => "×",
                _ => "",
            },
        },
    };
    (name, kind)
}

/// Circle Generation hides these until what they refine is chosen, as in C#.
pub(super) fn applies(picked: &Picked, code: &str, setting: &Setting) -> bool {
    let is = |key: &str| {
        let all = picked.settings(code).iter();
        all.into_iter()
            .find(|s| s.key == key)
            .is_some_and(|s| picked.value(code, s) != 0.)
    };
    match (code, setting.key) {
        ("CG", "BreakInterval") => is("Break"),
        ("CG", "Offset" | "Count") => !is("FullMap"),
        _ => true,
    }
}

pub(crate) fn score_tip(code: &str, rate: Option<f64>) -> String {
    let title = name(code);
    let mut text = if title.is_empty() { code } else { title }.to_owned();
    if matches!(code, "DT" | "HT" | "NC" | "DC") {
        let rate = rate.unwrap_or(if matches!(code, "HT" | "DC") {
            0.75
        } else {
            1.5
        });
        text.push_str(&format!("\n{} · {rate:.2}×", tr("mods.set.speed")));
    }
    text
}

pub(crate) fn tooltip(picked: &Picked, code: &str) -> String {
    let mut text = score_tip(code, Some(picked.rate()));
    text.push_str(&format!("\n{}", about(picked.mode(), code)));
    for item in picked.settings(code) {
        let value = picked.value(code, item);
        if item.key == "speed_change" || value == item.default || !applies(picked, code, item) {
            continue;
        }
        let (label, kind) = setting(code, item);
        let shown = match kind {
            Kind::Switch => if value != 0. {
                tr("find.on")
            } else {
                tr("find.off")
            }
            .to_owned(),
            Kind::List(names) => names.get(value as usize).cloned().unwrap_or_default(),
            Kind::Number { unit } => format!("{value:.prec$}{unit}", prec = item.decimals()),
        };
        text.push_str(&format!("\n{label} · {shown}"));
    }
    if let Some(seed) = picked.seed(code) {
        text.push_str(&format!("\n{} · {seed}", tr("mods.seed")));
    }
    text
}

/// The code, and the speed when it is not the usual one.
pub(crate) fn label(picked: &Picked, code: &str) -> String {
    match picked.odd_rate() {
        Some(rate) if ["HT", "DC", "DT", "NC"].contains(&code) => format!("{code} {rate:.2}×"),
        _ => code.into(),
    }
}

pub(super) fn labels(picked: &Picked) -> Vec<String> {
    let codes = picked.codes().into_iter();
    codes.map(|code| label(picked, code)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ritsu_contracts::profiles::PlayConfig;

    fn listed() -> Vec<&'static str> {
        let parts = COLUMNS.iter().copied().flatten();
        parts.flat_map(|part| part.2.iter().copied()).collect()
    }

    #[test]
    fn a_mod_says_what_it_does_in_its_own_mode() {
        for (code, circles) in [("EZ", "ircles"), ("HD", "ircles"), ("MR", "objects")] {
            assert!(about(Ruleset::Osu, code).contains(circles), "{code}");
            for mode in [Ruleset::Taiko, Ruleset::Catch, Ruleset::Mania] {
                let text = about(mode, code);
                assert!(
                    !text.is_empty() && !text.contains(circles),
                    "{mode:?} {text}"
                );
            }
        }
        assert_eq!(about(Ruleset::Catch, "HD"), "Play with fading fruits.");
        assert_eq!(about(Ruleset::Mania, "HR"), about(Ruleset::Osu, "HR"));
    }

    #[test]
    fn every_mod_has_one_place_and_its_words() {
        let all = Picked::Standard(PlayConfig::standard(0)).all();
        let listed = listed();
        for code in &all {
            let places = listed.iter().filter(|c| *c == code).count();
            assert_eq!(places, 1, "{code}");
        }
        for code in listed {
            assert!(!name(code).is_empty(), "{code}");
            for (lang, _) in ritsu_lang::all() {
                let text = ritsu_lang::with(lang, || about(Ruleset::Osu, code));
                assert!(
                    !text.is_empty() && !text.contains("mods."),
                    "{code}: {text}"
                );
            }
        }
        assert_eq!(
            (name("4K"), about(Ruleset::Mania, "4K")),
            ("Four Keys", "Play with 4 keys.".into())
        );
        assert_eq!(about(Ruleset::Mania, "1K"), "Play with one key.");
    }

    #[test]
    fn every_setting_has_a_name_and_as_many_choices_as_values() {
        for spec in advanced::all().chain(["DT", "HD", "FL"].map(|c| advanced::spec(c).unwrap())) {
            for entry in spec.settings {
                let (name, kind) = setting(spec.code, entry);
                assert!(!name.is_empty() && !name.contains("mods.set"));
                // The contract's own label is only for what nothing names here.
                assert!(!entry.label.contains("0 ") || name != entry.label);
                match kind {
                    Kind::List(names) => {
                        assert_eq!((entry.min, entry.step), (0., 1.));
                        assert_eq!(names.len(), entry.max as usize + 1, "{}", spec.code);
                    }
                    Kind::Switch => assert_eq!((entry.min, entry.max), (0., 1.)),
                    Kind::Number { .. } => assert!(entry.max > entry.min),
                }
            }
        }
    }

    #[test]
    fn a_label_only_gives_an_unusual_speed() {
        let mut picked = Picked::Standard(PlayConfig::standard(mods::DT | mods::HD));
        assert_eq!(labels(&picked), ["DT", "HD"]);
        picked.change_speed(-0.2, false);
        assert_eq!(labels(&picked), ["DT 1.30×", "HD"]);
    }
}
