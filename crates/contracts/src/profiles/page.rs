//! How the profile page is arranged, and what a profile keeps about itself.
use super::{PlayConfig, Ruleset};
use crate::{mods, picked::Picked};
use serde::{Deserialize, Serialize};

macro_rules! choices {
    ($($(#[$doc:meta])* $name:ident { $($(#[$inner:meta])* $value:ident),+ $(,)? })+) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum $name { $($(#[$inner])* $value),+ }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$value),+];
        }
    )+};
}

choices! {
    Layout { #[default] Page, Progress, Card, Journal }
    /// The badges next to the name.
    Showcase { #[default] Highest, Closest, Hidden }
    GradesView { #[default] Badges, Bars }
    ScoreRows { #[default] Detailed, Compact }
    Section { #[default] Scores, Mastery, History, Changes, Goals, Ranking }
    /// How far back the curve and the differences go.
    Period { Week, Month, #[default] Quarter, Year, All }
}
impl Period {
    /// None for everything.
    pub fn days(self) -> Option<u64> {
        match self {
            Self::Week => Some(7),
            Self::Month => Some(30),
            Self::Quarter => Some(90),
            Self::Year => Some(365),
            Self::All => None,
        }
    }
}

/// Remembered per profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub layout: Layout,
    /// The pp come before the estimated rank.
    pub performance_first: bool,
    pub showcase: Showcase,
    pub grades: GradesView,
    pub rows: ScoreRows,
    /// The page takes the colour of the profile.
    pub coloured: bool,
    pub period: Period,
    pub weekly: bool,
    /// Every section once, and whether it is shown.
    pub sections: [(Section, bool); 6],
}
impl Default for Look {
    fn default() -> Self {
        Self {
            layout: Layout::Page,
            performance_first: false,
            showcase: Showcase::Highest,
            grades: GradesView::Badges,
            rows: ScoreRows::Detailed,
            coloured: false,
            period: Period::Quarter,
            weekly: false,
            sections: std::array::from_fn(|i| (Section::ALL[i], true)),
        }
    }
}
impl Look {
    /// The sections to show. A file changed by hand may miss some.
    pub fn shown(&self) -> Vec<Section> {
        let mut shown: Vec<Section> = vec![];
        for (section, on) in self.sections {
            if on && !shown.contains(&section) {
                shown.push(section);
            }
        }
        shown
    }
    fn place(&self, section: Section) -> usize {
        let at = self.sections.iter().position(|s| s.0 == section);
        at.unwrap_or(0)
    }
    /// Whether a section is shown.
    pub fn section(&self, section: Section) -> &bool {
        &self.sections[self.place(section)].1
    }
    pub fn section_mut(&mut self, section: Section) -> &mut bool {
        &mut self.sections[self.place(section)].1
    }
    /// Puts a section before another one, or last.
    pub fn move_section(&mut self, section: Section, before: Option<Section>) {
        let mut order = self.sections.to_vec();
        let Some(from) = order.iter().position(|s| s.0 == section) else {
            return;
        };
        if before == Some(section) {
            return;
        }
        let moved = order.remove(from);
        let to = before.and_then(|b| order.iter().position(|s| s.0 == b));
        order.insert(to.unwrap_or(order.len()), moved);
        self.sections.copy_from_slice(&order);
    }
}

/// What happens to a profile when a play fails.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Death {
    #[default]
    Never,
    /// Its plays have Sudden Death.
    Sudden,
    /// Its plays have Perfect.
    Perfect,
}
impl Death {
    pub fn code(self) -> Option<&'static str> {
        match self {
            Self::Never => None,
            Self::Sudden => Some("SD"),
            Self::Perfect => Some("PF"),
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Rule {
    #[default]
    Free,
    /// Only these mods.
    Only,
    /// Every mod but these.
    Block,
    /// Chosen when the profile starts, free after that.
    Select,
}
impl Rule {
    pub const ALL: [Self; 4] = [Self::Free, Self::Only, Self::Block, Self::Select];
}

/// Kept in the folder of the profile, for the other profiles to read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sheet {
    /// Seconds since 1970, 0 when it is not known.
    pub created: u64,
    pub colour: Option<[u8; 3]>,
    pub death: Death,
    pub rule: Rule,
    /// Of the rule, as the flags of the standard mods.
    pub mods: u32,
}
impl Sheet {
    /// With mods chosen for its rule.
    pub fn ruled(&self) -> bool {
        self.rule != Rule::Free && self.mods != 0
    }
    pub fn allows(&self, code: &str) -> bool {
        if ["AT", "CN"].contains(&code) || !self.ruled() {
            return true;
        }
        let twin = match code {
            "NC" => "DT",
            "DC" => "HT",
            code => code,
        };
        let listed = mods::ALL
            .iter()
            .any(|&(bit, name, _)| [code, twin].contains(&name) && mods::selected(self.mods, bit));
        match self.rule {
            Rule::Only => listed,
            Rule::Block => !listed,
            Rule::Free | Rule::Select => true,
        }
    }
    /// Takes the mods it does not allow away and puts the one it plays with.
    /// Returns the codes that went away.
    pub fn enforce(&self, config: &mut Picked) -> Vec<&'static str> {
        let mut gone: Vec<_> = config.codes();
        gone.retain(|code| !self.allows(code));
        for code in &gone {
            config.toggle(code);
        }
        // Autoplay cannot fail, nothing is at stake.
        let watched = config.active("AT") || config.active("CN");
        if let Some(code) = self.death.code().filter(|_| !watched) {
            if !config.active(code) {
                let before = config.codes();
                config.toggle(code);
                let now = config.codes();
                gone.extend(before.into_iter().filter(|code| !now.contains(code)));
            }
        }
        gone
    }
    /// The mods of the rule, for the start of the profile.
    pub fn start(&self) -> Option<PlayConfig> {
        (self.rule == Rule::Select && self.ruled()).then(|| PlayConfig::standard(self.mods))
    }
}

/// A profile of this computer, for the page and the ranking.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub id: String,
    pub name: String,
    pub country: String,
    pub sheet: Sheet,
    /// It has a goal and a timer.
    pub speedrun: bool,
    pub pp: f64,
    pub accuracy: f64,
    pub plays: usize,
    /// The other profiles are read later than the page.
    pub known: bool,
}

/// What the page asks desktop to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    /// The numbers again, for this mode.
    Read(Ruleset),
    Create(Kind, String),
    /// Name of any profile.
    Rename(String, String),
    /// The page then shows the first of the others.
    Archive(String),
    /// Every profile, in their new order.
    Order(Vec<String>),
    Sheet(Sheet),
    Picture(Option<std::path::PathBuf>),
    Banner(Banner),
    /// Counts or not: the play, its beatmap or its whole set.
    Count(usize, Reach, bool),
    /// To this profile, with its replay.
    Transfer(usize, String),
    /// Work the pp out again.
    Estimate,
    Rules(Counting),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Normal,
    Ruled,
    Sudden,
    Perfect,
    Speedrun,
}
impl Kind {
    pub const ALL: [Self; 5] = [
        Self::Normal,
        Self::Ruled,
        Self::Sudden,
        Self::Perfect,
        Self::Speedrun,
    ];
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Play,
    Map,
    Set,
}
/// What counts for the pp of a profile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counting {
    pub assist: bool,
    pub unranked_mods: bool,
    pub every_map: bool,
    /// With every beatmap: not those changed on this computer.
    pub skip_modified: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Banner {
    Choose(std::path::PathBuf),
    /// The middle of what is seen, from 0 to 1, and the zoom from 1 to 4.
    Frame([f32; 2], f32),
    Remove,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rule_only_lets_its_mods_through() {
        let mut sheet = Sheet {
            rule: Rule::Only,
            mods: mods::HR,
            ..Default::default()
        };
        let mut config = Picked::Standard(PlayConfig::standard(mods::HR | mods::HD));
        assert_eq!(sheet.enforce(&mut config), ["HD"]);
        assert_eq!(config.codes(), ["HR"]);
        sheet.rule = Rule::Block;
        assert_eq!(sheet.enforce(&mut config), ["HR"]);
        assert!(config.codes().is_empty());
        // Without a mod, a rule does not forbid them all.
        sheet = Sheet {
            rule: Rule::Only,
            ..Default::default()
        };
        assert!(sheet.allows("HD"));
    }
    #[test]
    fn a_speed_mod_follows_the_rule_of_its_twin() {
        let sheet = Sheet {
            rule: Rule::Block,
            mods: mods::DT,
            ..Default::default()
        };
        assert!(!sheet.allows("NC") && !sheet.allows("DT") && sheet.allows("AT"));
    }
    #[test]
    fn a_deadly_profile_always_plays_with_its_mod() {
        let sheet = Sheet {
            death: Death::Sudden,
            ..Default::default()
        };
        let mut config = Picked::Standard(PlayConfig::standard(mods::HD));
        config.toggle("NF");
        assert_eq!(sheet.enforce(&mut config), ["NF"]);
        assert!(config.active("SD") && config.active("HD"));
        assert!(sheet.enforce(&mut config).is_empty());
        let mut watched = Picked::Standard(PlayConfig::standard(0));
        watched.toggle("AT");
        sheet.enforce(&mut watched);
        assert!(!watched.active("SD"));
    }
    #[test]
    fn sections_move_without_getting_lost() {
        let mut look = Look::default();
        look.move_section(Section::Ranking, Some(Section::Scores));
        look.sections[2].1 = false;
        assert_eq!(look.shown()[..2], [Section::Ranking, Section::Scores]);
        assert!(!look.shown().contains(&Section::Mastery));
        look.move_section(Section::Ranking, None);
        assert_eq!(look.shown().last(), Some(&Section::Ranking));
        let text = serde_json::to_string(&look).unwrap();
        assert_eq!(serde_json::from_str::<Look>(&text).unwrap(), look);
    }
}
