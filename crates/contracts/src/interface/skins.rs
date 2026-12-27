//! The HUD of each skin: where its parts sit and what it shows. A skin that
//! was never changed follows the one of the player, in the interface set.
use super::{Alignment, Group, InterfaceSettings, Placement, Slot};
use crate::{run::HudLook, Settings};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SkinHud {
    /// Absent while only the places were changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    look: Option<HudLook>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) placements: BTreeMap<Slot, Placement>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(super) alignments: BTreeMap<Slot, Alignment>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) order: Vec<Slot>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(super) groups: Vec<Group>,
}
impl SkinHud {
    pub fn valid(&self) -> bool {
        let hud = |slot: &Slot| matches!(slot, Slot::Hud(..));
        self.placements.keys().all(hud)
            && self.placements.values().all(Placement::valid)
            && self
                .alignments
                .iter()
                .all(|(slot, a)| hud(slot) && a.anchor < 9 && a.origin < 9)
            && self.order.len() <= 256
            && self.order.iter().all(hud)
            && self.groups.len() <= 64
            && self
                .groups
                .iter()
                .all(|g| super::valid_name(&g.name) && g.parts.len() <= 64)
    }
    /// How much of it was changed, never zero.
    pub fn changes(&self) -> usize {
        let more = [
            self.look.is_some(),
            !self.order.is_empty(),
            !self.groups.is_empty(),
        ];
        let more = more.into_iter().filter(|on| *on).count();
        (self.placements.len() + more).max(1)
    }
}

impl InterfaceSettings {
    /// The one whose HUD is in use.
    pub fn skin(&self) -> &str {
        &self.skin
    }
    pub(super) fn worn(&self) -> Option<&SkinHud> {
        self.skins.get(&self.skin)
    }
    pub(super) fn worn_for(&self, slot: Slot) -> Option<&SkinHud> {
        self.worn().filter(|_| matches!(slot, Slot::Hud(..)))
    }
    pub(super) fn worn_mut(&mut self, slot: Slot) -> Option<&mut SkinHud> {
        let hud = matches!(slot, Slot::Hud(..));
        self.skins.get_mut(&self.skin).filter(|_| hud)
    }
    /// Before a part is changed: the HUD belongs to the skin, the rest to the
    /// set, copied when it is a protected one.
    pub fn make_part_editable(&mut self, slot: Slot) {
        if !matches!(slot, Slot::Hud(..)) {
            return self.make_editable();
        }
        if self.worn().is_some() {
            return;
        }
        let mut own = SkinHud::default();
        if let Some(set) = self.copies.get(&self.active) {
            let hud = |slot: &Slot| matches!(slot, Slot::Hud(..));
            let placements = set.placements.iter().filter(|(slot, _)| hud(slot));
            own.placements = placements.map(|(slot, place)| (*slot, *place)).collect();
            let alignments = set.alignments.iter().filter(|(slot, _)| hud(slot));
            own.alignments = alignments.map(|(slot, a)| (*slot, *a)).collect();
            own.order = set.order.iter().copied().filter(hud).collect();
            let groups = set.groups.iter().filter(|g| g.parts.iter().any(hud));
            own.groups = groups.cloned().collect();
        }
        self.skins.insert(self.skin.clone(), own);
    }
    /// Whether the parts of the HUD are not in their usual order.
    pub fn orders_hud(&self) -> bool {
        let set = || self.copies.get(&self.active).map(|set| &set.order);
        self.worn()
            .map(|own| &own.order)
            .or_else(set)
            .is_some_and(|order| !order.is_empty())
    }
    /// The groups of the HUD.
    pub fn hud_groups(&self) -> &[Group] {
        self.worn().map_or_else(|| self.groups(), |own| &own.groups)
    }
    pub fn set_hud_groups(&mut self, groups: Vec<Group>) -> bool {
        let Some(groups) = super::tidy(groups) else {
            return false;
        };
        let Some(own) = self.skins.get_mut(&self.skin) else {
            return false;
        };
        own.groups = groups;
        true
    }
}

impl Settings {
    fn put_hud_away(&mut self) {
        let now = self.hud_look();
        let Some(common) = self.interface.common.take() else {
            return;
        };
        let sets = &mut self.interface;
        if let Some(own) = sets.skins.get_mut(&sets.skin) {
            own.look = Some(now);
        }
        self.set_hud_look(common);
    }
    fn take_hud_out(&mut self) {
        if let Some(look) = self.interface.worn().and_then(|own| own.look) {
            self.interface.common = Some(self.hud_look());
            self.set_hud_look(look);
        }
    }
    /// Another skin is in use, with its HUD. True when that changes something.
    pub fn wear(&mut self, skin: &str) -> bool {
        if self.interface.skin == skin {
            return false;
        }
        self.put_hud_away();
        skin.clone_into(&mut self.interface.skin);
        self.take_hud_out();
        true
    }
    /// The HUD that the skin in use has for itself.
    pub fn skin_hud(&self) -> Option<SkinHud> {
        let mut own = self.interface.worn()?.clone();
        own.look = self.interface.common.map(|_| self.hud_look());
        Some(own)
    }
    /// Without one, it follows the player again.
    pub fn set_skin_hud(&mut self, own: Option<SkinHud>) {
        self.put_hud_away();
        let skin = self.interface.skin.clone();
        self.give_hud(&skin, own);
        self.take_hud_out();
    }
    pub fn hud_of(&self, skin: &str) -> Option<SkinHud> {
        if skin == self.interface.skin {
            self.skin_hud()
        } else {
            self.interface.skins.get(skin).cloned()
        }
    }
    /// To a skin that is not in use.
    pub fn give_hud(&mut self, skin: &str, own: Option<SkinHud>) {
        match own {
            Some(own) => {
                self.interface.skins.insert(skin.to_owned(), own);
            }
            None => {
                self.interface.skins.remove(skin);
            }
        }
    }
    /// What the HUD shows was changed for this skin. `before` stays for the
    /// others.
    pub fn own_hud_look(&mut self, before: HudLook) {
        let now = self.hud_look();
        if now == before || self.interface.common.is_some() {
            return;
        }
        let any = Slot::Hud(now.hud, crate::run::Element::Score);
        self.interface.make_part_editable(any);
        if let Some(own) = self.interface.worn_mut(any) {
            own.look = Some(now);
        }
        self.interface.common = Some(before);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::{Element, Hud};

    const COMBO: Slot = Slot::Hud(Hud::Lazer, Element::Combo);

    fn moved(settings: &mut Settings, x: f32) {
        settings.interface.make_part_editable(COMBO);
        let mut place = settings.interface.placement(COMBO);
        place.offset = [x, 0.];
        assert!(settings.interface.set_placement(COMBO, place));
    }
    fn x(settings: &Settings) -> f32 {
        settings.interface.placement(COMBO).offset[0]
    }

    #[test]
    fn each_skin_keeps_the_places_of_its_hud() {
        let mut s = Settings::default();
        s.wear("a");
        moved(&mut s, 40.);
        assert!(!s.interface.editable(), "the set did not change");
        s.wear("b");
        assert_eq!(x(&s), 0.);
        moved(&mut s, -10.);
        s.wear("a");
        assert_eq!(x(&s), 40.);
        let saved = serde_json::to_string(&s.interface).unwrap();
        let back: InterfaceSettings = serde_json::from_str(&saved).unwrap();
        assert!(back.valid());
        assert_eq!(back, s.interface);
        s.set_skin_hud(None);
        assert_eq!(x(&s), 0.);
    }

    #[test]
    fn what_the_player_had_stays_until_a_skin_changes_it() {
        let mut s = Settings::default();
        s.interface.make_editable();
        let old = Placement {
            offset: [7., 0.],
            ..Default::default()
        };
        assert!(s.interface.set_placement(COMBO, old));
        s.wear("a");
        assert_eq!(x(&s), 7.);
        moved(&mut s, 40.);
        s.wear("b");
        assert_eq!(x(&s), 7.);
    }

    #[test]
    fn a_skin_shows_its_own_counters_and_gives_the_others_back() {
        let mut s = Settings::default();
        s.wear("a");
        let before = s.hud_look();
        s.play.hud = Hud::Focus;
        s.show_in_hud(Hud::Focus, Element::Bpm, true);
        s.own_hud_look(before);
        let own = s.skin_hud();
        s.wear("b");
        assert_eq!(s.hud_look(), before);
        assert_eq!(s.skin_hud(), None);
        s.wear("a");
        assert_eq!(s.play.hud, Hud::Focus);
        assert!(s.hud_shows(Hud::Focus, Element::Bpm));
        assert_eq!(s.skin_hud(), own);
        // A set of the interface leaves the HUD of the skin alone.
        assert!(s.choose_interface("Stable"));
        assert_eq!(s.play.hud, Hud::Focus);
        assert_eq!(s.interface.names().count(), 3, "nothing to keep");
        s.wear("b");
        assert_eq!(s.play.hud, Hud::Stable);
    }

    #[test]
    fn reading_the_hud_of_a_skin_and_giving_it_back_changes_nothing() {
        let mut s = Settings::default();
        s.wear("a");
        moved(&mut s, 40.);
        let before = s.hud_look();
        s.show_keys = !s.show_keys;
        s.own_hud_look(before);
        let same = s.clone();
        s.set_skin_hud(s.skin_hud());
        assert_eq!(s, same);
        let mut bad = s.skin_hud().unwrap();
        assert!(bad.valid());
        bad.placements.get_mut(&COMBO).unwrap().scale = 90.;
        assert!(!bad.valid());
    }
}
