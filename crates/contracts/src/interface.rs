//! Interface sets: where the parts of every screen sit, and the choices about
//! what they show. Built-ins are resolved from code and only named copies
//! carry changes.
use crate::run::{Element, Hud, HudLook};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod looks;
mod skins;
pub use looks::Looks;
pub use skins::SkinHud;

/// The first version had the screens of Ritsu under the name `Lazer`.
const VERSION: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Preset {
    Ritsu,
    Lazer,
    Stable,
}

impl Preset {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ritsu => "Ritsu",
            Self::Lazer => "Lazer",
            Self::Stable => "Stable",
        }
    }

    fn skin_priority(self) -> bool {
        self == Self::Stable
    }
}

/// A part of a screen that can be moved. Its name is what a set keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(into = "String", try_from = "String")]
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
    ModList,
    ModEffects,
    LaunchMap,
    LaunchGoal,
    LaunchQuick,
    /// Each layout of the HUD has its own places.
    Hud(Hud, Element),
    ResultHeader,
    ResultPlayer,
    ResultScore,
    ResultCompare,
    ResultPerformance,
    ResultJudged,
    ResultAccuracy,
    ResultPlace,
    ResultTimeline,
    ProfileHead,
    ProfileNumbers,
    ProfileGrades,
    ProfileSections,
    /// The logo and its buttons.
    HomeMenu,
    HomeLast,
    HomeQueue,
    HomeSong,
    HomeTip,
}

/// A screen whose parts can be moved.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Select,
    Mods,
    Launch,
    Play,
    Results,
    Profile,
    Home,
}
impl Page {
    pub const ALL: [Self; 7] = [
        Self::Select,
        Self::Mods,
        Self::Launch,
        Self::Play,
        Self::Results,
        Self::Profile,
        Self::Home,
    ];
}

impl Slot {
    /// All but those of the HUD.
    pub const FIXED: [Slot; 32] = [
        Self::Search,
        Self::List,
        Self::Info,
        Self::Ranking,
        Self::Mods,
        Self::Footer,
        Self::Back,
        Self::TopBar,
        Self::Play,
        Self::ModList,
        Self::ModEffects,
        Self::LaunchMap,
        Self::LaunchGoal,
        Self::LaunchQuick,
        Self::ResultHeader,
        Self::ResultPlayer,
        Self::ResultScore,
        Self::ResultCompare,
        Self::ResultPerformance,
        Self::ResultJudged,
        Self::ResultAccuracy,
        Self::ResultPlace,
        Self::ResultTimeline,
        Self::ProfileHead,
        Self::ProfileNumbers,
        Self::ProfileGrades,
        Self::ProfileSections,
        Self::HomeMenu,
        Self::HomeLast,
        Self::HomeQueue,
        Self::HomeSong,
        Self::HomeTip,
    ];

    pub fn page(self) -> Page {
        match self {
            Self::ModList | Self::ModEffects => Page::Mods,
            Self::LaunchMap | Self::LaunchGoal | Self::LaunchQuick => Page::Launch,
            Self::Hud(..) => Page::Play,
            Self::ResultHeader
            | Self::ResultPlayer
            | Self::ResultScore
            | Self::ResultCompare
            | Self::ResultPerformance
            | Self::ResultJudged
            | Self::ResultAccuracy
            | Self::ResultPlace
            | Self::ResultTimeline => Page::Results,
            Self::ProfileHead
            | Self::ProfileNumbers
            | Self::ProfileGrades
            | Self::ProfileSections => Page::Profile,
            Self::HomeMenu | Self::HomeLast | Self::HomeQueue | Self::HomeSong | Self::HomeTip => {
                Page::Home
            }
            _ => Page::Select,
        }
    }
    /// Stays at the edge of the window: only its size and what it shows change.
    pub fn pinned(self) -> bool {
        matches!(self, Self::TopBar | Self::Footer)
    }
}
impl From<Slot> for String {
    fn from(slot: Slot) -> Self {
        match slot {
            Slot::Hud(layout, element) => format!("Hud:{layout:?}:{element:?}"),
            _ => format!("{slot:?}"),
        }
    }
}
impl TryFrom<String> for Slot {
    type Error = String;
    fn try_from(name: String) -> Result<Self, String> {
        let known = if let Some(rest) = name.strip_prefix("Hud:") {
            let (layout, element) = rest.split_once(':').unwrap_or_default();
            let layout = Hud::ALL.into_iter().find(|v| format!("{v:?}") == layout);
            let mut all = Element::ALL.into_iter().chain([Element::Pace]);
            let element = all.find(|v| format!("{v:?}") == element);
            layout.zip(element).map(|(a, b)| Self::Hud(a, b))
        } else {
            let mut all = Self::FIXED.into_iter();
            all.find(|slot| format!("{slot:?}") == name)
        };
        known.ok_or_else(|| format!("unknown part {name}"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Placement {
    /// Translation in the reference 1366 × 768 canvas.
    pub offset: [f32; 2],
    pub scale: f32,
    pub visible: bool,
    /// In degrees. Only the HUD turns.
    #[serde(skip_serializing_if = "is_zero")]
    pub rotation: f32,
    #[serde(skip_serializing_if = "is_one")]
    pub opacity: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tint: Option<[u8; 3]>,
    /// The mouse no longer takes it in the workshop.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
}
fn is_zero(value: &f32) -> bool {
    *value == 0.
}
fn is_one(value: &f32) -> bool {
    *value == 1.
}

impl Default for Placement {
    fn default() -> Self {
        Self {
            offset: [0.; 2],
            scale: 1.,
            visible: true,
            rotation: 0.,
            opacity: 1.,
            tint: None,
            locked: false,
        }
    }
}

impl Placement {
    pub const SCALES: std::ops::RangeInclusive<f32> = 0.25..=3.;
    pub fn valid(&self) -> bool {
        self.offset.iter().all(|v| v.abs() <= 3000.)
            && Self::SCALES.contains(&self.scale)
            && self.rotation.abs() <= 180.
            && (0. ..=1.).contains(&self.opacity)
    }
}

/// Parts that are selected and moved together.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Group {
    pub name: String,
    pub parts: Vec<Slot>,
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
    /// From the back to the front, once the player changed it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    order: Vec<Slot>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    groups: Vec<Group>,
    /// As they were when the player left the set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    looks: Option<Box<Looks>>,
}

impl Layout {
    fn new(preset: Preset) -> Self {
        Self {
            preset,
            skin_priority: preset.skin_priority(),
            placements: BTreeMap::new(),
            alignments: BTreeMap::new(),
            bar: BarPart::USUAL,
            order: vec![],
            groups: vec![],
            looks: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Stored")]
pub struct InterfaceSettings {
    version: u32,
    active: String,
    copies: BTreeMap<String, Layout>,
    /// The skin in use, by the name its changes are saved under.
    #[serde(skip_serializing_if = "String::is_empty")]
    skin: String,
    /// The HUD of each skin that has its own.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    skins: BTreeMap<String, SkinHud>,
    /// What the HUD shows for the other skins, while the one in use has its
    /// own look. The settings then hold that one.
    #[serde(skip_serializing_if = "Option::is_none")]
    common: Option<HudLook>,
}

#[derive(Deserialize)]
struct Stored {
    version: u32,
    active: String,
    copies: BTreeMap<String, Layout>,
    #[serde(default)]
    skin: String,
    #[serde(default)]
    skins: BTreeMap<String, SkinHud>,
    #[serde(default)]
    common: Option<HudLook>,
}
impl From<Stored> for InterfaceSettings {
    fn from(old: Stored) -> Self {
        let mut sets = Self {
            version: old.version,
            active: old.active,
            copies: old.copies,
            skin: old.skin,
            skins: old.skins,
            common: old.common,
        };
        if sets.version == 1 {
            sets.version = VERSION;
            let ritsu = Preset::Ritsu.label();
            for layout in sets.copies.values_mut() {
                layout.renamed();
            }
            // The name is taken now.
            let taken = sets.copies.keys().find(|n| n.eq_ignore_ascii_case(ritsu));
            if let Some(name) = taken.cloned() {
                let layout = sets.copies.remove(&name).unwrap();
                let next = sets.unique_name(ritsu);
                if sets.active == name {
                    sets.active.clone_from(&next);
                }
                sets.copies.insert(next, layout);
            }
            if sets.active == Preset::Lazer.label() {
                ritsu.clone_into(&mut sets.active);
            }
        }
        sets
    }
}
impl Layout {
    /// From the first version.
    fn renamed(&mut self) {
        if self.preset == Preset::Lazer {
            self.preset = Preset::Ritsu;
        }
    }
}

impl Default for InterfaceSettings {
    fn default() -> Self {
        Self {
            version: VERSION,
            active: Preset::Ritsu.label().into(),
            copies: BTreeMap::new(),
            skin: String::new(),
            skins: BTreeMap::new(),
            common: None,
        }
    }
}

const BUILT_INS: [Preset; 3] = [Preset::Ritsu, Preset::Lazer, Preset::Stable];

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= 40
        && !name.chars().any(char::is_control)
}

fn tidy(mut groups: Vec<Group>) -> Option<Vec<Group>> {
    let mut seen = BTreeSet::new();
    for group in &mut groups {
        group.parts.retain(|slot| seen.insert(*slot));
    }
    groups.retain(|group| !group.parts.is_empty());
    (groups.len() <= 64 && groups.iter().all(|g| valid_name(&g.name))).then_some(groups)
}

impl InterfaceSettings {
    pub fn valid(&self) -> bool {
        let mut names: BTreeSet<_> = BUILT_INS.map(|p| p.label().to_lowercase()).into();
        self.version == VERSION
            && self.names().any(|name| name == self.active)
            && self.skins.len() <= 4096
            && self.skins.values().all(SkinHud::valid)
            && self.copies.iter().all(|(name, layout)| {
                valid_name(name)
                    && BarPart::whole(&layout.bar)
                    && names.insert(name.to_lowercase())
                    && layout.placements.values().all(Placement::valid)
                    && layout.order.len() <= 256
                    && layout.groups.len() <= 64
                    && layout
                        .groups
                        .iter()
                        .all(|g| valid_name(&g.name) && g.parts.len() <= 64)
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
        } else {
            let mut all = BUILT_INS.into_iter();
            all.find(|p| p.label() == self.active)
                .unwrap_or(Preset::Ritsu)
        }
    }

    pub fn placement(&self, slot: Slot) -> Placement {
        if let Some(own) = self.worn_for(slot) {
            return own.placements.get(&slot).copied().unwrap_or_default();
        }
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

    /// This name, or the first free one after it.
    pub fn free_name(&self, base: &str) -> String {
        self.unique_name(base)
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
        let mut set: Export =
            serde_json::from_slice(data).map_err(|_| "Invalid Ritsu interface file.")?;
        if set.version == 1 {
            set.layout.renamed();
            set.version = VERSION;
        }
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
        if let Some(own) = self.worn_for(slot) {
            return own.alignments.get(&slot).copied();
        }
        self.copies
            .get(&self.active)?
            .alignments
            .get(&slot)
            .copied()
    }

    pub fn set_alignment(&mut self, slot: Slot, value: Option<Alignment>) -> bool {
        let own = self.skins.get_mut(&self.skin);
        let alignments = match own.filter(|_| matches!(slot, Slot::Hud(..))) {
            Some(own) => &mut own.alignments,
            None => match self.copies.get_mut(&self.active) {
                Some(layout) => &mut layout.alignments,
                None => return false,
            },
        };
        if let Some(a) = value {
            if slot == Slot::TopBar || a.anchor >= 9 || a.origin >= 9 {
                return false;
            }
            alignments.insert(slot, a);
        } else {
            alignments.remove(&slot);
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
        let own = self.skins.get_mut(&self.skin);
        let placements = match own.filter(|_| matches!(slot, Slot::Hud(..))) {
            Some(own) => &mut own.placements,
            None => match self.copies.get_mut(&self.active) {
                Some(layout) => &mut layout.placements,
                None => return false,
            },
        };
        if !placement.valid() {
            return false;
        }
        if placement == default {
            placements.remove(&slot);
        } else {
            placements.insert(slot, placement);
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

    /// Puts one screen back, with its order and its groups.
    pub fn reset_page(&mut self, on: impl Fn(Slot) -> bool) -> bool {
        let Some(layout) = self.copies.get_mut(&self.active) else {
            return false;
        };
        layout.placements.retain(|slot, _| !on(*slot));
        layout.alignments.retain(|slot, _| !on(*slot));
        layout.order.retain(|slot| !on(*slot));
        layout
            .groups
            .retain(|g| !g.parts.iter().any(|slot| on(*slot)));
        if on(Slot::TopBar) {
            layout.bar = BarPart::USUAL;
        }
        true
    }

    /// Those parts from the back to the front. The ones that were never moved
    /// keep the place they have on the screen.
    pub fn order(&self, usual: &[Slot]) -> Vec<Slot> {
        let own = usual.first().and_then(|slot| self.worn_for(*slot));
        let set = || self.copies.get(&self.active).map(|l| &l.order);
        let known = own.map(|own| &own.order).or_else(set);
        let known = known.map_or(&[][..], |order| order);
        if !known.iter().any(|slot| usual.contains(slot)) {
            return usual.to_vec();
        }
        let mut all: Vec<_> = known
            .iter()
            .copied()
            .filter(|slot| usual.contains(slot))
            .collect();
        // One that appeared since comes right after the one it follows.
        for (i, slot) in usual.iter().enumerate() {
            if !all.contains(slot) {
                let before = usual[..i].iter().rev();
                let mut before = before.filter_map(|s| all.iter().position(|known| known == s));
                let at = before.next().map_or(0, |at| at + 1);
                all.insert(at, *slot);
            }
        }
        all
    }
    /// The order of the parts of one screen, from the back to the front.
    pub fn set_order(&mut self, order: &[Slot]) -> bool {
        let hud = matches!(order.first(), Some(Slot::Hud(..)));
        let own = self.skins.get_mut(&self.skin).filter(|_| hud);
        let known = match own {
            Some(own) => &mut own.order,
            None => match self.copies.get_mut(&self.active) {
                Some(layout) => &mut layout.order,
                None => return false,
            },
        };
        known.retain(|slot| !order.contains(slot));
        known.extend(order);
        true
    }
    pub fn groups(&self) -> &[Group] {
        self.copies.get(&self.active).map_or(&[][..], |l| &l.groups)
    }
    /// A part is in one group at most, and an empty group goes away.
    pub fn set_groups(&mut self, groups: Vec<Group>) -> bool {
        let Some(groups) = tidy(groups) else {
            return false;
        };
        let Some(layout) = self.copies.get_mut(&self.active) else {
            return false;
        };
        layout.groups = groups;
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
        rotation: 0.,
        opacity: 1.,
        tint: None,
        locked: false,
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
    fn old_profiles_start_with_ritsu() {
        let old = MapDeserializer::<_, Error>::new([("offset_ms", 37)].into_iter());
        let profile = crate::Settings::deserialize(old).unwrap();
        assert_eq!(profile.offset_ms, -37);
        assert_eq!(profile.interface, InterfaceSettings::default());
        assert_eq!(profile.interface.preset(), Preset::Ritsu);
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
        for scale in [0.24, 3.01, f32::NAN] {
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
                offset: [0., 3001.],
                ..CUSTOM
            },
        );
        assert!(!settings.valid());
    }

    #[test]
    fn the_first_version_called_ritsu_lazer() {
        let old = r#"{"version":1,"active":"Lazer","copies":{
            "Mine":{"preset":"Lazer","skin_priority":false,"placements":{"List":{"offset":[4,5],"scale":1.0,"visible":true}}},
            "Ritsu":{"preset":"Stable","skin_priority":true,"placements":{}}}}"#;
        let mut sets: InterfaceSettings = serde_json::from_str(old).unwrap();
        assert!(sets.valid());
        assert_eq!((sets.name(), sets.preset()), ("Ritsu", Preset::Ritsu));
        assert!(!sets.editable());
        assert!(sets.select("Mine"));
        assert_eq!(sets.preset(), Preset::Ritsu);
        assert_eq!(sets.placement(Slot::List).offset, [4., 5.]);
        assert!(sets.select("Ritsu (1)"));
        assert_eq!(sets.preset(), Preset::Stable);
        // Read again, the new Lazer stays what it is.
        assert!(sets.select("Lazer"));
        let again = serde_json::to_string(&sets).unwrap();
        let again: InterfaceSettings = serde_json::from_str(&again).unwrap();
        assert_eq!(again, sets);
    }

    #[test]
    fn the_name_of_every_part_can_be_read_back() {
        let hud = Hud::ALL.into_iter().flat_map(|layout| {
            let all = Element::ALL.into_iter().chain([Element::Pace]);
            all.map(move |element| Slot::Hud(layout, element))
        });
        for slot in Slot::FIXED.into_iter().chain(hud) {
            assert_eq!(Slot::try_from(String::from(slot)), Ok(slot));
        }
        assert!(Slot::try_from("Hud:Lazer".to_owned()).is_err());
    }

    #[test]
    fn a_screen_keeps_its_order_when_a_part_appears() {
        use Slot::{Info, List, Play, Ranking, Search};
        let mut sets = InterfaceSettings::default();
        let usual = [Search, List, Info, Ranking];
        assert!(!sets.set_order(&usual));
        assert_eq!(sets.order(&usual), usual);
        sets.make_editable();
        assert!(sets.set_order(&[Info, Search, List, Ranking]));
        assert_eq!(sets.order(&usual), [Info, Search, List, Ranking]);
        let more = [Search, List, Play, Info, Ranking];
        assert_eq!(sets.order(&more), [Info, Search, List, Play, Ranking]);
        // Another screen is not concerned.
        assert_eq!(sets.order(&[Slot::ModList]), [Slot::ModList]);
        let group = |name: &str, parts: &[Slot]| Group {
            name: name.into(),
            parts: parts.to_vec(),
        };
        assert!(sets.set_groups(vec![group("A", &[Info, List]), group("B", &[List])]));
        assert_eq!(sets.groups(), [group("A", &[Info, List])]);
        sets.set_placement(Info, CUSTOM);
        sets.set_placement(Slot::ModList, CUSTOM);
        assert!(sets.reset_page(|slot| slot.page() == Page::Select));
        assert_eq!(sets.order(&usual), usual);
        assert!(sets.groups().is_empty() && sets.placement(Info).visible);
        assert_eq!(sets.placement(Slot::ModList), CUSTOM);
    }
}

/// How much what appears on the screen moves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Motion {
    Light,
    #[default]
    Normal,
    Lively,
}
impl crate::Settings {
    /// None, light, normal or lively, for a list of four.
    pub fn motion_level(&self) -> usize {
        if self.reduce_motion {
            0
        } else {
            1 + self.motion as usize
        }
    }
    pub fn set_motion_level(&mut self, level: usize) {
        self.reduce_motion = level == 0;
        self.motion = match level {
            0 => self.motion,
            1 => Motion::Light,
            2 => Motion::Normal,
            _ => Motion::Lively,
        };
    }
}
