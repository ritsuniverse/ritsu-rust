//! What a set says about the look of every screen, besides where things sit.
//! These choices live in the settings: a set gives them when it is chosen and
//! takes them back when it is left.
use super::Preset;
use crate::{
    profiles::page,
    run::{self, Hud},
    shelf,
    song_select::{Changes, ModBadges, ModList, Panels, StatsView, Titles},
    Settings,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Looks {
    stats: StatsView,
    changes: Changes,
    panels: Panels,
    titles: Titles,
    mod_list: ModList,
    mod_badges: ModBadges,
    library: shelf::Look,
    profile: page::Look,
    /// Only what is seen: how a play starts or resumes stays the player's.
    play: run::Look,
    keys: bool,
    menu_stacked: bool,
}
impl Default for Looks {
    fn default() -> Self {
        Self::of(&Settings::default())
    }
}
impl Looks {
    pub fn of(settings: &Settings) -> Self {
        let select = &settings.song_select;
        let usual = run::Look::default();
        let (mut play, mut keys) = (settings.play, settings.show_keys);
        // The one of the skin in use is not the choice of the set.
        if let Some(common) = settings.interface.common {
            common.put(&mut play, &mut keys);
        }
        Self {
            stats: select.stats,
            changes: select.changes,
            panels: select.panels,
            titles: select.titles,
            mod_list: select.mod_list,
            mod_badges: select.mod_badges,
            library: settings.library,
            profile: settings.profile,
            play: play.rules_of(&usual),
            keys,
            menu_stacked: settings.menu_stacked,
        }
    }
    pub fn apply(&self, settings: &mut Settings) {
        let own = settings.interface.common.map(|_| settings.hud_look());
        let select = &mut settings.song_select;
        select.stats = self.stats;
        select.changes = self.changes;
        select.panels = self.panels;
        select.titles = self.titles;
        select.mod_list = self.mod_list;
        select.mod_badges = self.mod_badges;
        settings.library = self.library;
        settings.profile = self.profile;
        settings.play = self.play.rules_of(&settings.play);
        settings.show_keys = self.keys;
        settings.menu_stacked = self.menu_stacked;
        if let Some(own) = own {
            settings.interface.common = Some(settings.hud_look());
            settings.set_hud_look(own);
        }
    }
    pub fn preset(preset: Preset) -> Self {
        let mut looks = Self::default();
        let play = &mut looks.play;
        if preset != Preset::Ritsu {
            play.break_details = false;
            play.pause_details = false;
            play.before = run::Before::Nothing;
        }
        if preset == Preset::Stable {
            play.hud = Hud::Stable;
            play.quick_edge = true;
        }
        looks
    }
}

impl Settings {
    /// Uses another set, with its choices. Those of the set that is left stay
    /// with it, in a copy of their own when it is a protected one.
    pub fn choose_interface(&mut self, name: &str) -> bool {
        if name == self.interface.name() || !self.interface.names().any(|n| n == name) {
            return false;
        }
        if Looks::of(self) != self.interface.looks() {
            self.interface.make_editable();
        }
        self.keep_looks();
        self.interface.select(name);
        self.interface.looks().apply(self);
        true
    }
    /// The set in use takes the choices as they are now.
    pub fn keep_looks(&mut self) {
        let looks = Looks::of(self);
        self.interface.set_looks(looks);
    }
}
impl super::InterfaceSettings {
    pub fn looks(&self) -> Looks {
        let copy = self.copies.get(&self.active);
        let known = copy.and_then(|layout| layout.looks.as_deref());
        known
            .cloned()
            .unwrap_or_else(|| Looks::preset(self.preset()))
    }
    fn set_looks(&mut self, looks: Looks) {
        if let Some(layout) = self.copies.get_mut(&self.active) {
            layout.looks = Some(Box::new(looks));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::{Element, Loading, Results};

    #[test]
    fn each_set_has_its_own_loading_and_results() {
        let mut settings = Settings::default();
        let seen = |s: &Settings| (s.loading(), s.results());
        assert_eq!(seen(&settings), (Loading::Cover, Results::Modern));
        assert!(settings.choose_interface("Lazer"));
        assert_eq!(seen(&settings), (Loading::Logo, Results::Lazer));
        assert!(settings.choose_interface("Stable"));
        assert_eq!(seen(&settings), (Loading::Corner, Results::Stable));
        // Written before these choices existed: as the set, and no copy of it.
        let mut old = serde_json::to_value(&settings).unwrap();
        let play = old["play"].as_object_mut().unwrap();
        assert!(play.remove("results").is_some() && play.remove("loading").is_some());
        let mut old: Settings = serde_json::from_value(old).unwrap();
        assert_eq!(seen(&old), (Loading::Corner, Results::Stable));
        assert!(old.choose_interface("Lazer"));
        assert_eq!(old.interface.names().count(), 3);
        // Another choice makes a copy, which keeps it.
        old.set_results(Results::Modern);
        assert!(old.choose_interface("Ritsu"));
        assert_eq!(old.results(), Results::Modern);
        assert!(old.choose_interface("Lazer"));
        assert_eq!(old.results(), Results::Lazer);
        assert!(old.choose_interface("Lazer (1)"));
        assert_eq!(seen(&old), (Loading::Logo, Results::Modern));
    }

    #[test]
    fn a_set_brings_its_choices_and_keeps_those_of_the_player() {
        let mut settings = Settings::default();
        settings.play.start_key = true;
        assert!(settings.choose_interface("Stable"));
        assert_eq!(settings.play.hud, Hud::Stable);
        assert!(settings.play.quick_edge && settings.play.start_key);
        assert!(settings.choose_interface("Ritsu"));
        assert_eq!(settings.interface.names().count(), 3, "nothing was changed");
        assert_eq!(settings.play.hud, Hud::Lazer);
        // Changed on a protected set: nothing is lost.
        settings.play.hud = Hud::Focus;
        settings.show_in_hud(Hud::Focus, Element::Bpm, true);
        assert!(settings.choose_interface("Lazer"));
        assert_eq!(settings.play.hud, Hud::Lazer);
        assert!(settings.choose_interface("Ritsu (1)"));
        assert_eq!(settings.play.hud, Hud::Focus);
        assert!(settings.hud_shows(Hud::Focus, Element::Bpm));
        assert!(!settings.choose_interface("Gone"));
        let saved = serde_json::to_string(&settings.interface).unwrap();
        let back: super::super::InterfaceSettings = serde_json::from_str(&saved).unwrap();
        assert!(back.valid());
        assert_eq!(back, settings.interface);
    }
}
