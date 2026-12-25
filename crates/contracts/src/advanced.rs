//! Shared definition of selectable standard mods, their settings and replay rules.
use crate::{mods, profiles::PlayConfig};
pub static NONE: PlayConfig = PlayConfig::standard(0);
#[derive(Debug, Clone, Copy)]
pub struct Spec {
    pub code: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub settings: &'static [Setting],
    pub conflicts: &'static [&'static str],
}
#[derive(Debug, Clone, Copy)]
pub struct Setting {
    pub key: &'static str,
    pub label: &'static str,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub default: f64,
}
impl Setting {
    pub fn decimals(&self) -> usize {
        (0..6)
            .find(|&count| {
                let scale = 10_f64.powi(count);
                [self.step, self.min]
                    .iter()
                    .all(|value| (value * scale - (value * scale).round()).abs() < 1e-6)
            })
            .unwrap_or(6) as usize
    }

    /// The closest value it can have.
    pub fn snap(&self, value: f64) -> f64 {
        let mut value = value.clamp(self.min, self.max);
        if self.step > 0. && value != self.max {
            value = self.min + ((value - self.min) / self.step).round() * self.step;
        }
        let scale = 10_f64.powi(self.decimals() as i32);
        ((value * scale).round() / scale).clamp(self.min, self.max)
    }
}
const FAST: Setting = Setting {
    key: "speed_change",
    label: "Speed",
    min: 1.01,
    max: 2.,
    step: 0.01,
    default: 1.5,
};
const SLOW: Setting = Setting {
    min: 0.5,
    max: 0.99,
    default: 0.75,
    ..FAST
};
const SPEED: &[Spec] = &[
    Spec {
        code: "HT",
        name: "Half Time",
        description: "Slow down without changing pitch",
        settings: &[SLOW],
        conflicts: &["DC"],
    },
    Spec {
        code: "DT",
        name: "Double Time",
        description: "Speed up without changing pitch",
        settings: &[FAST],
        conflicts: &["DC"],
    },
    Spec {
        code: "NC",
        name: "Nightcore",
        description: "Speed up and raise pitch",
        settings: &[FAST],
        conflicts: &["DC"],
    },
    Spec {
        code: "DC",
        name: "Daycore",
        description: "Slow down and lower pitch",
        settings: &[SLOW],
        conflicts: &["HT", "DT", "NC"],
    },
];
pub fn seeded(code: &str) -> bool {
    matches!(code, "RD" | "RDV2" | "TP")
}
const fn switch(key: &'static str, label: &'static str) -> Setting {
    Setting {
        key,
        label,
        min: 0.,
        max: 1.,
        step: 1.,
        default: 1.,
    }
}
const CLASSIC: Spec = Spec {
    code: "CL",
    name: "Classic",
    description: "Legacy note lock and slider judgements",
    settings: &[
        switch("no_slider_head_accuracy", "Judge sliders by parts hit"),
        switch("classic_note_lock", "Classic note lock"),
        switch("always_play_tail_sample", "Always play tail sample"),
        switch("fade_hit_circle_early", "Early circle fade"),
    ],
    conflicts: &["ST"],
};
pub fn all() -> impl Iterator<Item = &'static Spec> {
    SPEED[3..]
        .iter()
        .chain(crate::variants::ALL)
        .chain(crate::challenges::ALL)
        .chain([&CLASSIC])
        .chain(crate::automation::ALL)
        .chain(crate::visual_mods::ALL)
}
pub fn spec(code: &str) -> Option<&'static Spec> {
    SPEED[..3]
        .iter()
        .chain([&crate::challenges::FLASHLIGHT, &crate::visual_mods::HIDDEN])
        .chain(all())
        .find(|s| s.code == code)
}
fn bit(code: &str) -> Option<u32> {
    mods::ALL.iter().find(|x| x.1 == code).map(|x| x.0)
}
fn conflicts(a: &str, b: &str) -> bool {
    spec(a).is_some_and(|s| s.conflicts.contains(&b))
        || spec(b).is_some_and(|s| s.conflicts.contains(&a))
}
impl PlayConfig {
    pub fn uses_seed(&self) -> bool {
        self.active("RDV2") || self.active("RD") || self.active("TP")
    }
    pub fn practice_only(&self) -> bool {
        ["AT", "CN", "RX", "AP"]
            .iter()
            .any(|code| self.active(code))
    }

    pub fn active(&self, code: &str) -> bool {
        bit(code).map_or_else(
            || self.parameters.contains_key(code),
            |b| mods::selected(self.mods, b),
        )
    }
    pub fn value(&self, code: &str, key: &str) -> f64 {
        self.parameters
            .get(code)
            .and_then(|s| s.get(key))
            .and_then(|s| s.parse().ok())
            .unwrap_or_else(|| {
                spec(code)
                    .and_then(|s| s.settings.iter().find(|p| p.key == key))
                    .map_or(0., |p| p.default)
            })
    }
    pub fn set_value(&mut self, code: &str, key: &str, value: f64) {
        if self.active(code) {
            self.parameters
                .entry(code.into())
                .or_default()
                .insert(key.into(), value.to_string());
        }
    }
    /// Snaps to a step. Defaults are not stored, so equal choices compare equal.
    pub fn store(&mut self, code: &str, setting: &Setting, value: f64) {
        let value = setting.snap(value);
        if (value - setting.default).abs() > 1e-9 {
            self.set_value(code, setting.key, value);
            return;
        }
        if let Some(values) = self.parameters.get_mut(code) {
            values.remove(setting.key);
            // For the other mods, the empty entry is what keeps them active.
            if values.is_empty() && bit(code).is_some() {
                self.parameters.remove(code);
            }
        }
    }
    /// Short names, in the order of the mod screen.
    pub fn codes(&self) -> Vec<&'static str> {
        let bits = mods::ALL
            .iter()
            .map(|m| m.1)
            .filter(|code| self.active(code));
        let others = all()
            .map(|spec| spec.code)
            .filter(|code| !mods::ALL.iter().any(|m| m.1 == *code) && self.active(code));
        bits.chain(others).collect()
    }
    pub fn label(&self) -> String {
        if self.parameters.is_empty() {
            return mods::label(self.mods);
        }
        let mut list = Vec::new();
        if self.mods != 0 {
            list.push(mods::label(self.mods))
        }
        list.extend(
            self.parameters
                .keys()
                .filter(|code| bit(code).is_none())
                .cloned(),
        );
        list.join(" ")
    }
    fn remove(&mut self, code: &str) {
        if let Some(b) = bit(code) {
            if self.active(code) {
                self.mods = mods::toggle(self.mods, b);
            }
        }
        self.parameters.remove(code);
        if seeded(code) {
            self.seed = None;
        }
    }
    pub fn toggle(&mut self, code: &str) {
        if self.active(code) {
            self.remove(code);
            return;
        }
        if bit(code).is_none() && spec(code).is_none() {
            return;
        }
        for other in mods::ALL.iter().map(|x| x.1).chain(all().map(|s| s.code)) {
            if self.active(other) && conflicts(code, other) {
                self.remove(other);
            }
        }
        if let Some(b) = bit(code) {
            self.mods = mods::toggle(self.mods, b);
            self.parameters
                .retain(|name, _| bit(name).is_none_or(|b| mods::selected(self.mods, b)));
        } else {
            self.parameters.entry(code.into()).or_default();
            if seeded(code) {
                self.seed = Some(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos() as u64
                        & 0x7fff_ffff,
                );
            }
        }
    }
    pub fn supports_pp(&self) -> bool {
        self.without_pp().next().is_none()
    }
    /// The mods, or their settings, that pp cannot be worked out with.
    pub fn without_pp(&self) -> impl Iterator<Item = &str> {
        let known = ["DT", "HT", "NC", "DC", "DA", "MR"];
        let codes = self.parameters.keys().map(String::as_str);
        codes.filter(move |code| !known.contains(code))
    }
    pub fn rate(&self) -> f64 {
        for name in ["DT", "NC", "HT", "DC"] {
            if self.active(name) {
                return self.value(name, "speed_change");
            }
        }
        1.
    }
    pub fn multiplier(&self) -> f64 {
        let mut value = mods::multiplier(self.mods & !(mods::HT | mods::NC));
        let rate = self.rate();
        if rate == mods::rate(self.mods) {
            value = mods::multiplier(self.mods);
        } else if rate < 1. {
            value *= (rate * 20. + 1e-8).floor() / 20. * 1.4 - 0.5;
        } else if rate > 1. {
            let v = (rate * 10. + 1e-8).floor() / 10.;
            value *= (v - 1.) * 0.46 + 1. - if v == 1.5 || v == 1. { 0. } else { 0.01 };
        }
        if self.active("BL") {
            value *= 1.24;
            if self.active("HD") {
                value /= 1.04;
            }
        } else if self.active("TC") {
            value *= 1.02;
        }
        if self.active("RD") {
            value *= 0.7;
        }
        if self.active("CL") {
            value *= if self.value("CL", "classic_note_lock") > 0. {
                0.985
            } else {
                0.96
            };
        }
        if self.active("RX") || self.active("AP") {
            value *= 0.1;
        }
        if self.active("DF") {
            let base = spec("DF").and_then(|s| s.settings.first());
            if let Some(p) = base {
                value *= 1. - 0.02 * (self.value("DF", p.key) - p.default).max(0.);
            }
        }
        value
    }
    pub(crate) fn validate_settings(&self) -> Result<(), String> {
        if !mods::valid(self.mods) {
            return Err("Incompatible mods".into());
        }

        if self.seed.is_some() && (!self.uses_seed() || self.seed.unwrap_or_default() > 2147483647)
        {
            return Err("Invalid random seed".into());
        }
        for (name, settings) in &self.parameters {
            let rule = spec(name).ok_or_else(|| format!("Unsupported mod {name}"))?;
            if !self.active(name) {
                return Err(format!("Inactive mod {name} has settings"));
            }
            for other in rule.conflicts {
                if self.active(other) {
                    return Err(format!("{name} cannot be used with {other}"));
                }
            }
            for (key, raw) in settings {
                let setting = rule
                    .settings
                    .iter()
                    .find(|p| p.key == key)
                    .ok_or_else(|| format!("Unknown setting {name}.{key}"))?;
                let value = raw
                    .parse::<f64>()
                    .map_err(|_| format!("Invalid value for {name}.{key}"))?;
                if !(setting.min..=setting.max).contains(&value)
                    || (setting.step >= 1. && value.fract() != 0.)
                {
                    return Err(format!("Out of range: {name}.{key}"));
                }
            }
        }
        crate::variants::validate(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_pair_can_be_toggled_in_either_order() {
        let codes: Vec<_> = mods::ALL
            .iter()
            .map(|m| m.1)
            .chain(all().map(|s| s.code))
            .collect();
        for &a in &codes {
            for &b in &codes {
                let mut cfg = NONE.clone();
                cfg.toggle(a);
                cfg.validate().unwrap();
                cfg.toggle(b);
                cfg.validate()
                    .unwrap_or_else(|e| panic!("{a} then {b}: {e}"));
                assert_eq!(cfg.active(b), a != b, "{a} then {b}");
            }
        }
    }
    #[test]
    fn settings_and_seed_round_trip() {
        let mut cfg = NONE.clone();
        cfg.toggle("RDV2");
        cfg.toggle("DT");
        cfg.set_value("DT", "speed_change", 1.25);
        assert_eq!(cfg.rate(), 1.25);
        assert!(!cfg.supports_pp());
        cfg.validate().unwrap();
        let mut restored: PlayConfig =
            serde_json::from_slice(&serde_json::to_vec(&cfg).unwrap()).unwrap();
        assert_eq!(restored, cfg);
        restored.seed = None;
        assert!(restored.validate().is_err());
        cfg.set_value("DT", "speed_change", f64::NAN);
        assert!(cfg.validate().is_err());
    }
}
