//! The mods chosen in one of the four modes, behind the same questions. The mod
//! screen, its shortcuts and the numbers it asks for all use this.
use crate::{
    advanced::{self, Setting},
    mods,
    profiles::{PlayConfig, Ruleset},
};

/// Added by osu!mania to the shared flags.
const FADE_IN: u32 = 1 << 20;
pub const KEY_MODS: u32 = (7 << 26) | (31 << 15) | (1 << 24);

/// The rules of the modes whose mods are only flags.
pub fn toggle_flag(mode: Ruleset, bits: u32, flag: u32) -> u32 {
    let group = match flag {
        mods::NF | mods::SD | mods::PF => mods::NF | mods::PF,
        mods::EZ | mods::HR => mods::EZ | mods::HR,
        mods::HT | mods::DT | mods::NC => mods::HT | mods::NC,
        mods::HD | FADE_IN if mode == Ruleset::Mania => mods::HD | FADE_IN,
        key if mode == Ruleset::Mania && key & KEY_MODS != 0 => KEY_MODS,
        _ => flag,
    };
    (bits & !group) | if bits & group == flag { 0 } else { flag }
}

const SPEEDS: [&str; 4] = ["HT", "DC", "DT", "NC"];

#[derive(Clone, Debug, PartialEq)]
pub enum Picked {
    Standard(PlayConfig),
    Flags {
        mode: Ruleset,
        bits: u32,
        rate: f64,
        /// What this mode offers, with their flags.
        all: &'static [(u32, &'static str)],
    },
}

impl Picked {
    pub fn mode(&self) -> Ruleset {
        match self {
            Self::Standard(_) => Ruleset::Osu,
            Self::Flags { mode, .. } => *mode,
        }
    }

    /// Everything the mode offers, in the order of the mod screen.
    pub fn all(&self) -> Vec<&'static str> {
        match self {
            Self::Standard(_) => {
                let bits = mods::ALL.iter().map(|m| m.1);
                let others = advanced::all().map(|spec| spec.code);
                let others = others.filter(|code| !mods::ALL.iter().any(|m| m.1 == *code));
                bits.chain(others).collect()
            }
            Self::Flags { all, .. } => all.iter().map(|m| m.1).collect(),
        }
    }

    pub fn active(&self, code: &str) -> bool {
        match self {
            Self::Standard(config) => config.active(code),
            Self::Flags { bits, all, .. } => {
                let Some(&(flag, _)) = all.iter().find(|m| m.1 == code) else {
                    return false;
                };
                // NC includes DT and PF includes SD: only the full choice counts.
                let wider = |other: u32| other != flag && other & flag == flag;
                bits & flag == flag && !all.iter().any(|m| wider(m.0) && bits & m.0 == m.0)
            }
        }
    }

    pub fn codes(&self) -> Vec<&'static str> {
        let mut codes = self.all();
        codes.retain(|code| self.active(code));
        codes
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Self::Standard(config) => config.mods == 0 && config.parameters.is_empty(),
            Self::Flags { bits, .. } => *bits == 0,
        }
    }

    pub fn clear(&mut self) {
        match self {
            Self::Standard(config) => *config = PlayConfig::standard(0),
            Self::Flags { bits, rate, .. } => (*bits, *rate) = (0, 1.),
        }
    }

    pub fn toggle(&mut self, code: &str) {
        match self {
            Self::Standard(config) => config.toggle(code),
            Self::Flags {
                mode,
                bits,
                rate,
                all,
            } => {
                if let Some(&(flag, _)) = all.iter().find(|m| m.1 == code) {
                    *bits = toggle_flag(*mode, *bits, flag);
                    if SPEEDS.contains(&code) {
                        *rate = mods::native_rate(*bits);
                    }
                }
            }
        }
    }

    /// Active mods that enabling this one would switch off.
    pub fn replaced(&self, code: &str) -> Vec<&'static str> {
        if self.is_empty() || self.active(code) {
            return Vec::new();
        }
        let mut next = self.clone();
        next.toggle(code);
        let mut codes = self.codes();
        codes.retain(|code| !next.active(code));
        codes
    }

    pub fn settings(&self, code: &str) -> &'static [Setting] {
        // The other modes only have their speed to set.
        if matches!(self, Self::Flags { .. }) && !SPEEDS.contains(&code) {
            return &[];
        }
        advanced::spec(code).map_or(&[], |spec| spec.settings)
    }

    /// With settings, or a seed.
    pub fn customisable(&self, code: &str) -> bool {
        !self.settings(code).is_empty() || self.seed(code).is_some() || {
            matches!(self, Self::Standard(_)) && advanced::seeded(code)
        }
    }

    pub fn seed(&self, code: &str) -> Option<u64> {
        match self {
            Self::Standard(config) if advanced::seeded(code) && config.active(code) => config.seed,
            _ => None,
        }
    }

    pub fn set_seed(&mut self, seed: u64) {
        if let Self::Standard(config) = self {
            if config.uses_seed() {
                config.seed = Some(seed.min(SEED_MAX));
            }
        }
    }

    pub fn value(&self, code: &str, setting: &Setting) -> f64 {
        match self {
            Self::Standard(config) => config.value(code, setting.key),
            Self::Flags { rate, .. } if self.active(code) => *rate,
            Self::Flags { .. } => setting.default,
        }
    }

    pub fn store(&mut self, code: &str, setting: &Setting, value: f64) {
        match self {
            Self::Standard(config) => config.store(code, setting, value),
            Self::Flags { .. } if !self.active(code) => {}
            Self::Flags { rate, .. } => *rate = setting.snap(value),
        }
    }

    pub fn changed(&self, code: &str) -> bool {
        self.active(code)
            && self
                .settings(code)
                .iter()
                .any(|s| (self.value(code, s) - s.default).abs() > 1e-9)
    }

    pub fn rate(&self) -> f64 {
        match self {
            Self::Standard(config) => config.rate(),
            Self::Flags { rate, .. } => *rate,
        }
    }

    /// The speed, when it is not the usual one of its mod.
    pub fn odd_rate(&self) -> Option<f64> {
        let speed = SPEEDS.into_iter().find(|code| self.active(code))?;
        self.changed(speed).then(|| self.rate())
    }

    /// Moves the speed: takes the slow or the fast mod it needs, and none at
    /// normal speed. `pitched` prefers the ones that also change the pitch.
    pub fn change_speed(&mut self, by: f64, pitched: bool) {
        let target = ((self.rate() + by) * 100.).round() / 100.;
        if (target - 1.).abs() < 0.005 {
            for code in SPEEDS {
                if self.active(code) {
                    self.toggle(code);
                }
            }
            return;
        }
        let wanted = match (target < 1., pitched) {
            (true, false) => ["HT", "DC"],
            (true, true) => ["DC", "HT"],
            (false, false) => ["DT", "NC"],
            (false, true) => ["NC", "DT"],
        };
        let all = self.all();
        let Some(code) = wanted.into_iter().find(|code| all.contains(code)) else {
            return;
        };
        if !self.active(code) {
            self.toggle(code);
        }
        if let Some(setting) = self.settings(code).first() {
            self.store(code, setting, target);
        }
    }

    /// Each time the next of these mods, then none. Backwards on demand.
    pub fn cycle(&mut self, codes: &[&str], backwards: bool) {
        let all = self.all();
        let codes: Vec<&str> = codes.iter().copied().filter(|c| all.contains(c)).collect();
        let current = codes.iter().position(|code| self.active(code));
        let next = match (current, backwards) {
            (None, false) => Some(0),
            (None, true) => codes.len().checked_sub(1),
            (Some(index), false) => Some(index + 1),
            (Some(index), true) => index.checked_sub(1),
        };
        if let Some(index) = current {
            self.toggle(codes[index]);
        }
        if let Some(code) = next.and_then(|index| codes.get(index)) {
            if !self.active(code) {
                self.toggle(code);
            }
        }
    }
}

pub const SEED_MAX: u64 = 2_147_483_647;

#[cfg(test)]
mod tests {
    use super::*;

    const TAIKO: &[(u32, &str)] = &[
        (mods::NF, "NF"),
        (mods::SD, "SD"),
        (mods::PF, "PF"),
        (mods::HT, "HT"),
        (mods::DT, "DT"),
        (mods::NC, "NC"),
        (mods::HD, "HD"),
    ];
    fn taiko() -> Picked {
        Picked::Flags {
            mode: Ruleset::Taiko,
            bits: 0,
            rate: 1.,
            all: TAIKO,
        }
    }

    #[test]
    fn every_mode_answers_the_same_questions() {
        for mut picked in [Picked::Standard(PlayConfig::standard(0)), taiko()] {
            assert!(picked.is_empty() && picked.codes().is_empty());
            picked.toggle("PF");
            picked.toggle("NC");
            assert_eq!(picked.codes(), ["PF", "NC"]);
            assert_eq!(picked.replaced("DT"), ["NC"]);
            assert!(picked.replaced("HD").is_empty());
            assert_eq!(picked.rate(), 1.5);
            assert_eq!(picked.odd_rate(), None);
            let speed = &picked.settings("NC")[0];
            picked.store("NC", speed, 1.304);
            assert_eq!(picked.odd_rate(), Some(1.3));
            assert!(picked.changed("NC") && !picked.changed("PF"));
            picked.toggle("HD");
            assert_eq!(picked.rate(), 1.3, "another mod keeps the speed");
            picked.toggle("DT");
            assert_eq!((picked.rate(), picked.active("NC")), (1.5, false));
            picked.clear();
            assert!(picked.is_empty() && picked.rate() == 1.);
            picked.toggle("unknown");
            assert!(picked.is_empty());
        }
    }

    #[test]
    fn the_speed_takes_the_mod_it_needs() {
        for mut picked in [Picked::Standard(PlayConfig::standard(0)), taiko()] {
            picked.change_speed(0.05, false);
            assert_eq!((picked.codes(), picked.rate()), (vec!["DT"], 1.05));
            picked.change_speed(-0.05, false);
            assert!(picked.is_empty());
            picked.change_speed(-0.05, true);
            assert_eq!(picked.rate(), 0.95);
            // Only osu! has Daycore.
            let slow = if picked.mode() == Ruleset::Osu {
                "DC"
            } else {
                "HT"
            };
            assert_eq!(picked.codes(), [slow]);
        }
    }

    #[test]
    fn a_key_goes_through_its_mods() {
        let mut picked = taiko();
        let mut seen = vec![];
        for _ in 0..3 {
            picked.cycle(&["DT", "NC"], false);
            seen.push(picked.codes());
        }
        assert_eq!(seen, [vec!["DT"], vec!["NC"], vec![]]);
        picked.cycle(&["HT", "DC"], true);
        assert_eq!(picked.codes(), ["HT"]);
    }

    #[test]
    fn mania_has_one_number_of_keys() {
        let (four, seven) = (1 << 15, 1 << 18);
        let bits = toggle_flag(Ruleset::Mania, four | mods::HD, seven);
        assert_eq!(bits, seven | mods::HD);
        assert_eq!(toggle_flag(Ruleset::Mania, bits, FADE_IN), seven | FADE_IN);
        assert_eq!(toggle_flag(Ruleset::Mania, bits, seven), mods::HD);
    }

    #[test]
    fn a_seed_stays_within_its_limits() {
        let mut picked = Picked::Standard(PlayConfig::standard(0));
        picked.set_seed(4);
        assert_eq!(picked.seed("RD"), None);
        assert!(picked.customisable("RD") && !picked.customisable("EZ"));
        assert!(!taiko().customisable("RD") && taiko().customisable("DT"));
        picked.toggle("RD");
        picked.set_seed(u64::MAX);
        assert_eq!(picked.seed("RD"), Some(SEED_MAX));
    }
}
