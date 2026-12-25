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
    ResultHeader,
    ResultScore,
    ResultAccuracy,
    ResultPerformance,
    ModList,
    ModEffects,
}

impl Slot {
    /// Parts of the mod screen.
    pub const MODS: [Slot; 2] = [Self::ModList, Self::ModEffects];
    pub const RESULTS: [Slot; 4] = [
        Self::ResultHeader,
        Self::ResultScore,
        Self::ResultAccuracy,
        Self::ResultPerformance,
    ];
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
            Self::ResultHeader => "Map & mods",
            Self::ResultScore => "Score & judgements",
            Self::ResultAccuracy => "Accuracy",
            Self::ResultPerformance => "Performance",
            Self::ModList => "Mod list",
            Self::ModEffects => "Mod changes",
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

/// Row-major points on the screen and component 3 × 3 grids.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Alignment {
    pub anchor: u8,
    pub origin: u8,
}

/// What sits on the right of the top bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BarPart {
    Music,
    Clock,
    Profile,
    Notices,
}

impl BarPart {
    /// From left to right.
    pub const USUAL: [Self; 4] = [Self::Music, Self::Clock, Self::Profile, Self::Notices];

    pub fn label(self) -> &'static str {
        match self {
            Self::Music => "Music",
            Self::Clock => "Clock",
            Self::Profile => "Profile",
            Self::Notices => "Notifications",
        }
    }

    fn usual() -> [Self; 4] {
        Self::USUAL
    }

    fn is_usual(order: &[Self; 4]) -> bool {
        *order == Self::USUAL
    }

    /// Each part once.
    fn whole(order: &[Self; 4]) -> bool {
        Self::USUAL.iter().all(|part| order.contains(part))
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Export {
    version: u32,
    name: String,
    layout: Layout,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Layout {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    alignments: BTreeMap<Slot, Alignment>,
    preset: Preset,
    skin_priority: bool,
    placements: BTreeMap<Slot, Placement>,
    #[serde(default = "BarPart::usual", skip_serializing_if = "BarPart::is_usual")]
    bar: [BarPart; 4],
}

impl Layout {
    fn new(preset: Preset) -> Self {
        Self {
            preset,
            skin_priority: preset.skin_priority(),
            placements: BTreeMap::new(),
            alignments: BTreeMap::new(),
            bar: BarPart::USUAL,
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
                    && BarPart::whole(&layout.bar)
                    && names.insert(name.to_lowercase())
                    && layout.placements.values().all(Placement::valid)
                    && layout
                        .alignments
                        .iter()
                        .all(|(slot, a)| *slot != Slot::TopBar && a.anchor < 9 && a.origin < 9)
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
            .unwrap_or_else(|| self.initial(slot))
    }

    /// The right of the top bar, from left to right.
    pub fn bar(&self) -> [BarPart; 4] {
        let copy = self.copies.get(&self.active);
        copy.map_or(BarPart::USUAL, |layout| layout.bar)
    }

    pub fn set_bar(&mut self, order: [BarPart; 4]) -> bool {
        let Some(layout) = self.copies.get_mut(&self.active) else {
            return false;
        };
        if !BarPart::whole(&order) {
            return false;
        }
        layout.bar = order;
        true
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

    /// Editing a locked set always forks it. Import follows the same collision policy.
    pub fn make_editable(&mut self) {
        if !self.editable() {
            let name = self.unique_name(self.name());
            self.create(&name);
        }
    }

    fn unique_name(&self, base: &str) -> String {
        if self.available(base, false) {
            return base.to_owned();
        }
        let used: BTreeSet<_> = self.names().map(str::to_lowercase).collect();
        for n in 1.. {
            let suffix = format!(" ({n})");
            let mut candidate: String = base.chars().take(40 - suffix.len()).collect();
            candidate.push_str(&suffix);
            if !used.contains(&candidate.to_lowercase()) {
                return candidate;
            }
        }
        unreachable!()
    }

    pub fn export_set(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec_pretty(&Export {
            version: VERSION,
            name: self.active.clone(),
            layout: self
                .copies
                .get(&self.active)
                .cloned()
                .unwrap_or_else(|| Layout::new(self.preset())),
        })
    }

    pub fn import_set(&mut self, data: &[u8]) -> Result<(), &'static str> {
        let set: Export =
            serde_json::from_slice(data).map_err(|_| "Invalid Ritsu interface file.")?;
        if set.version != VERSION || !valid_name(&set.name) {
            return Err("Unsupported interface version or invalid name.");
        }
        let mut next = self.clone();
        next.active = self.unique_name(&set.name);
        next.copies.insert(next.active.clone(), set.layout);
        if !next.valid() {
            return Err("Invalid component placement.");
        }
        *self = next;
        Ok(())
    }

    pub fn alignment(&self, slot: Slot) -> Option<Alignment> {
        self.copies
            .get(&self.active)?
            .alignments
            .get(&slot)
            .copied()
    }

    pub fn set_alignment(&mut self, slot: Slot, value: Option<Alignment>) -> bool {
        let Some(layout) = self.copies.get_mut(&self.active) else {
            return false;
        };
        if let Some(a) = value {
            if slot == Slot::TopBar || a.anchor >= 9 || a.origin >= 9 {
                return false;
            }
            layout.alignments.insert(slot, a);
        } else {
            layout.alignments.remove(&slot);
        }
        true
    }

    pub fn reset_component(&mut self, slot: Slot) -> bool {
        self.set_alignment(slot, None)
            && self.set_placement(slot, self.initial(slot))
            && (slot != Slot::TopBar || self.set_bar(BarPart::USUAL))
    }

    fn initial(&self, slot: Slot) -> Placement {
        Placement {
            visible: slot != Slot::TopBar || self.preset() != Preset::Stable,
            ..Default::default()
        }
    }
    pub fn set_placement(&mut self, slot: Slot, placement: Placement) -> bool {
        let default = self.initial(slot);
        let Some(layout) = self.copies.get_mut(&self.active) else {
            return false;
        };
        if !placement.valid() {
            return false;
        }
        if placement == default {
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
    fn the_right_of_the_bar_has_an_order_of_its_own_in_a_copy() {
        use BarPart::{Clock, Music, Notices, Profile};
        let mut sets = InterfaceSettings::default();
        assert_eq!(sets.bar(), [Music, Clock, Profile, Notices]);
        let moved = [Clock, Notices, Music, Profile];
        assert!(!sets.set_bar(moved), "a preset is protected");
        sets.make_editable();
        assert!(!serde_json::to_string(&sets).unwrap().contains("bar"));
        assert!(sets.set_bar(moved));
        assert!(!sets.set_bar([Clock, Clock, Music, Profile]));
        let saved = serde_json::to_string(&sets).unwrap();
        let mut back: InterfaceSettings = serde_json::from_str(&saved).unwrap();
        assert!(back.valid());
        assert_eq!(back.bar(), moved);
        let mut other = InterfaceSettings::default();
        other.import_set(&back.export_set().unwrap()).unwrap();
        assert_eq!(other.bar(), moved);
        assert!(back.reset_component(Slot::TopBar));
        assert_eq!(back.bar(), BarPart::USUAL);
        let twice = saved.replace("Notices", "Clock");
        let twice: InterfaceSettings = serde_json::from_str(&twice).unwrap();
        assert!(!twice.valid());
    }

    #[test]
    fn transfer_is_single_set_atomic_and_collision_safe() {
        let mut source = InterfaceSettings::default();
        source.create("Private");
        source.select("Stable");
        source.make_editable();
        assert_eq!(source.name(), "Stable (1)");
        source.set_placement(Slot::TopBar, Placement::default());
        assert!(source.reset_component(Slot::TopBar));
        assert!(!source.placement(Slot::TopBar).visible);
        let align = Alignment {
            anchor: 4,
            origin: 2,
        };
        assert!(source.set_alignment(Slot::List, Some(align)));
        source.set_placement(Slot::List, CUSTOM);
        let data = source.export_set().unwrap();
        let mut target = InterfaceSettings::default();
        target.create("Stable (1)");
        target.import_set(&data).unwrap();
        assert_eq!(target.name(), "Stable (1) (1)");
        assert_eq!(target.alignment(Slot::List), Some(align));
        assert_eq!(target.placement(Slot::List), CUSTOM);
        assert!(!target.select("Private"));
        let before = target.clone();
        let mut bad: serde_json::Value = serde_json::from_slice(&data).unwrap();
        bad["layout"]["alignments"]["List"]["anchor"] = 9.into();
        assert!(target
            .import_set(&serde_json::to_vec(&bad).unwrap())
            .is_err());
        assert!(target.import_set(&data[..15]).is_err());
        assert_eq!(target, before);
        target.reset_component(Slot::List);
        assert_eq!(target.alignment(Slot::List), None);
        assert_eq!(target.placement(Slot::List), Placement::default());
    }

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
