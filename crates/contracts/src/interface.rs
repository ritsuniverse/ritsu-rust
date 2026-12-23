//! Profile-local song selection layouts. Built-ins are resolved from code and
//! only named copies carry editable component overrides.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Preset {
    Lazer,
    Stable,
}

impl Preset {
    pub fn label(self) -> &'static str {
        match self {
            Self::Lazer => "Lazer",
            Self::Stable => "Stable",
        }
    }

    fn skin_priority(self) -> bool {
        self == Self::Stable
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Slot {
    Search,
    List,
    Info,
    Ranking,
    Mods,
    Footer,
    Back,
    TopBar,
    Play,
}

impl Slot {
    pub const ALL: [Slot; 9] = [
        Self::Search,
        Self::List,
        Self::Info,
        Self::Ranking,
        Self::Mods,
        Self::Footer,
        Self::Back,
        Self::TopBar,
        Self::Play,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Search => "Search",
            Self::List => "Beatmap list",
            Self::Info => "Beatmap info",
            Self::Ranking => "Ranking",
            Self::Mods => "Active mods",
            Self::Footer => "Footer",
            Self::Back => "Back",
            Self::TopBar => "Top bar",
            Self::Play => "Play",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Placement {
    /// Translation in the reference 1366 × 768 canvas.
    pub offset: [f32; 2],
    pub scale: f32,
    pub visible: bool,
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            offset: [0.; 2],
            scale: 1.,
            visible: true,
        }
    }
}

impl Placement {
    pub fn valid(&self) -> bool {
        self.offset[0].abs() <= 1366.
            && self.offset[1].abs() <= 768.
            && (0.5..=2.).contains(&self.scale)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Layout {
    preset: Preset,
    skin_priority: bool,
    placements: BTreeMap<Slot, Placement>,
}

impl Layout {
    fn new(preset: Preset) -> Self {
        Self {
            preset,
            skin_priority: preset.skin_priority(),
            placements: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InterfaceSettings {
    version: u32,
    active: String,
    copies: BTreeMap<String, Layout>,
}

impl Default for InterfaceSettings {
    fn default() -> Self {
        Self {
            version: VERSION,
            active: Preset::Lazer.label().into(),
            copies: BTreeMap::new(),
        }
    }
}

const BUILT_INS: [Preset; 2] = [Preset::Lazer, Preset::Stable];

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= 40
        && !name.chars().any(char::is_control)
}

impl InterfaceSettings {
    pub fn valid(&self) -> bool {
        let mut names: BTreeSet<_> = BUILT_INS.map(|p| p.label().to_lowercase()).into();
        self.version == VERSION
            && self.names().any(|name| name == self.active)
            && self.copies.iter().all(|(name, layout)| {
                valid_name(name)
                    && names.insert(name.to_lowercase())
                    && layout.placements.values().all(Placement::valid)
            })
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        BUILT_INS
            .map(Preset::label)
            .into_iter()
            .chain(self.copies.keys().map(String::as_str))
    }

    pub fn name(&self) -> &str {
        &self.active
    }

    pub fn editable(&self) -> bool {
        self.copies.contains_key(&self.active)
    }

    pub fn preset(&self) -> Preset {
        if let Some(layout) = self.copies.get(&self.active) {
            layout.preset
        } else if self.active == Preset::Stable.label() {
            Preset::Stable
        } else {
            Preset::Lazer
        }
    }

    pub fn placement(&self, slot: Slot) -> Placement {
        self.copies
            .get(&self.active)
            .and_then(|l| l.placements.get(&slot))
            .copied()
            .unwrap_or_default()
    }

    pub fn skin_priority(&self) -> bool {
        self.copies
            .get(&self.active)
            .map_or_else(|| self.preset().skin_priority(), |l| l.skin_priority)
    }

    pub fn select(&mut self, name: &str) -> bool {
        if !self.names().any(|n| n == name) {
            return false;
        }
        name.clone_into(&mut self.active);
        true
    }

    fn available(&self, name: &str, renaming: bool) -> bool {
        let key = name.to_lowercase();
        valid_name(name)
            && !self
                .names()
                .any(|n| (!renaming || n != self.active) && n.to_lowercase() == key)
    }

    /// Duplicate the current selection and switch to the new independent copy.
    pub fn create(&mut self, name: &str) -> bool {
        let name = name.trim();
        if !self.available(name, false) {
            return false;
        }
        let layout = self
            .copies
            .get(&self.active)
            .cloned()
            .unwrap_or_else(|| Layout::new(self.preset()));
        self.copies.insert(name.into(), layout);
        name.clone_into(&mut self.active);
        true
    }

    pub fn rename(&mut self, name: &str) -> bool {
        let name = name.trim();
        if !self.available(name, true) {
            return false;
        }
        let Some(layout) = self.copies.remove(&self.active) else {
            return false;
        };
        self.copies.insert(name.into(), layout);
        name.clone_into(&mut self.active);
        true
    }

    pub fn set_placement(&mut self, slot: Slot, placement: Placement) -> bool {
        let Some(layout) = self.copies.get_mut(&self.active) else {
            return false;
        };
        if !placement.valid() {
            return false;
        }
        if placement == Placement::default() {
            layout.placements.remove(&slot);
        } else {
            layout.placements.insert(slot, placement);
        }
        true
    }

    pub fn set_skin_priority(&mut self, enabled: bool) -> bool {
        let Some(layout) = self.copies.get_mut(&self.active) else {
            return false;
        };
        layout.skin_priority = enabled;
        true
    }

    pub fn reset(&mut self) -> bool {
        let Some(layout) = self.copies.get_mut(&self.active) else {
            return false;
        };
        *layout = Layout::new(layout.preset);
        true
    }

    pub fn delete(&mut self) -> bool {
        let Some(layout) = self.copies.remove(&self.active) else {
            return false;
        };
        layout.preset.label().clone_into(&mut self.active);
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde::de::value::{Error, MapDeserializer};

    const CUSTOM: Placement = Placement {
        offset: [-42., 100.],
        scale: 1.5,
        visible: false,
    };

    #[test]
    fn old_profiles_start_with_lazer() {
        let old = MapDeserializer::<_, Error>::new([("offset_ms", 37)].into_iter());
        let profile = crate::Settings::deserialize(old).unwrap();
        assert_eq!(profile.offset_ms, 37);
        assert_eq!(profile.interface, InterfaceSettings::default());
        assert_eq!(profile.interface.preset(), Preset::Lazer);
        assert!(!profile.interface.skin_priority());
    }

    #[test]
    fn presets_are_protected() {
        let mut settings = InterfaceSettings::default();
        for preset in BUILT_INS {
            assert!(settings.select(preset.label()));
            let original = settings.clone();
            assert!(!settings.editable());
            assert!(!settings.set_placement(Slot::Play, CUSTOM));
            assert!(!settings.set_skin_priority(!settings.skin_priority()));
            assert!(!settings.rename("New name"));
            assert!(!settings.reset());
            assert!(!settings.delete());
            assert_eq!(settings, original);
        }
    }

    #[test]
    fn copies_are_independent_and_return_to_their_base() {
        let mut settings = InterfaceSettings::default();
        assert!(settings.select("Stable"));
        assert!(settings.create(" One "));
        assert_eq!(settings.name(), "One");
        assert!(settings.skin_priority());
        assert!(settings.set_placement(Slot::Search, CUSTOM));
        assert!(settings.set_skin_priority(false));
        assert!(settings.create("Two"));
        assert!(settings.rename("Three"));
        assert_eq!(settings.placement(Slot::Search), CUSTOM);
        assert!(!settings.skin_priority());
        assert!(settings.reset());
        assert_eq!(settings.placement(Slot::Search), Placement::default());
        assert!(settings.skin_priority());
        assert!(settings.delete());
        assert_eq!(settings.name(), "Stable");
        assert!(settings.select("One"));
        assert_eq!(settings.placement(Slot::Search), CUSTOM);
        assert!(!settings.skin_priority());
        assert!(settings.valid());
    }

    #[test]
    fn invalid_changes_leave_selection_and_copies_intact() {
        let mut settings = InterfaceSettings::default();
        assert!(settings.create("My copy"));
        assert!(settings.create("Other"));
        let before = settings.clone();
        assert!(!settings.select("Unknown"));
        for bad in [" ", "stable", "Lazer", "MY COPY", "A\nB", &"a".repeat(41)] {
            assert!(!settings.rename(bad));
            assert!(!settings.create(bad));
        }
        for scale in [0.49, 2.01, f32::NAN] {
            assert!(!settings.set_placement(Slot::TopBar, Placement { scale, ..CUSTOM }));
        }
        assert_eq!(settings, before);
    }

    #[test]
    fn malformed_profiles_are_detected_even_in_inactive_copies() {
        let mut settings = InterfaceSettings::default();
        assert!(settings.create("Test"));
        assert!(settings.select("Lazer"));
        let mut malformed = settings.clone();
        malformed.version += 1;
        assert!(!malformed.valid());
        malformed = settings.clone();
        malformed.active = "Unknown".into();
        assert!(!malformed.valid());
        malformed = settings.clone();
        malformed
            .copies
            .insert("LAZER".into(), Layout::new(Preset::Stable));
        assert!(!malformed.valid());
        settings.copies.get_mut("Test").unwrap().placements.insert(
            Slot::Play,
            Placement {
                offset: [0., 769.],
                ..CUSTOM
            },
        );
        assert!(!settings.valid());
    }
}
