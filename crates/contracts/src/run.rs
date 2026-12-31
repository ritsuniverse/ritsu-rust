//! What is known about a play beyond its counters: what it is compared with,
//! where it went wrong, and how the player wants to see that.
use crate::interface::Preset;
use crate::song_select::{Skill, Song};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// Shown before a play.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Before {
    #[default]
    Score,
    Graph,
    Both,
    Nothing,
}
/// The scores listed during a play.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Board {
    /// Folded while playing, open in breaks.
    #[default]
    #[serde(alias = "All", alias = "Next")]
    Compact,
    /// Always open.
    Full,
    Hidden,
}
/// How the active row passes a score on the in-game leaderboard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Overtake {
    #[default]
    Ritsu,
    Stable,
}
/// When the distance to the best score shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pace {
    #[default]
    Breaks,
    Always,
    Never,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Resume {
    /// Once the cursor is back where it was.
    #[default]
    Cursor,
    Countdown,
}
/// Under the score, in the results.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Under {
    #[default]
    Timeline,
    Timing,
    Nothing,
}

/// Where the parts of the results sit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Results {
    #[default]
    Modern,
    /// One card, with the scores around it.
    Lazer,
    /// The panel and the grade of the skin.
    Stable,
}
/// How the beatmap shows while it loads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Loading {
    #[default]
    Cover,
    /// Under the logo.
    Logo,
    /// At the bottom left.
    Corner,
}

/// Where the counters of a play sit.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub enum Hud {
    #[default]
    Lazer,
    Stable,
    Centred,
    /// Only what matters, close to the notes.
    Focus,
    /// The counters that the skin draws.
    Skin,
}
impl Hud {
    pub const ALL: [Self; 5] = [
        Self::Lazer,
        Self::Stable,
        Self::Centred,
        Self::Focus,
        Self::Skin,
    ];
    fn usual(self) -> Elements {
        use Element::*;
        let list: &[Element] = match self {
            Self::Lazer | Self::Centred => {
                &[Score, Accuracy, Combo, Health, Progress, Timing, Mods, Pp]
            }
            Self::Stable => &[Score, Accuracy, Combo, Health, Progress, Timing, Mods],
            Self::Focus | Self::Skin => &[Score, Accuracy, Combo, Health, Progress, Timing],
        };
        list.iter()
            .fold(Elements(0), |all, one| all.with(*one, true))
    }
}

/// What the HUD can show. The numbers are saved: new ones go at the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Element {
    Score,
    Accuracy,
    Combo,
    Health,
    Progress,
    Board,
    Timing,
    Mods,
    Keys,
    Pp,
    /// The pp of the beatmap at some accuracies.
    PpTable,
    Grade,
    UnstableRate,
    Judgements,
    /// Difficulty of what was played.
    Stars,
    Bpm,
    Clicks,
    /// Points above the best score. `Look::pace` says when it shows.
    Pace,
}
impl Element {
    /// Those that a layout shows or not.
    pub const ALL: [Self; 17] = [
        Self::Score,
        Self::Accuracy,
        Self::Combo,
        Self::Health,
        Self::Progress,
        Self::Board,
        Self::Timing,
        Self::Mods,
        Self::Keys,
        Self::Pp,
        Self::PpTable,
        Self::Grade,
        Self::UnstableRate,
        Self::Judgements,
        Self::Stars,
        Self::Bpm,
        Self::Clicks,
    ];
}

/// One bit for each element.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Elements(u32);
impl Elements {
    pub fn has(self, element: Element) -> bool {
        self.0 & (1 << element as u32) != 0
    }
    #[must_use]
    pub fn with(self, element: Element, shown: bool) -> Self {
        let bit = 1 << element as u32;
        Self(if shown { self.0 | bit } else { self.0 & !bit })
    }
}

/// What the HUD shows, and how. A skin may have its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HudLook {
    pub hud: Hud,
    skin_hud: bool,
    hud_rests: bool,
    board: Board,
    pace: Pace,
    keys: bool,
    shown: [Option<Elements>; 5],
}
impl Default for HudLook {
    fn default() -> Self {
        crate::Settings::default().hud_look()
    }
}
impl crate::Settings {
    pub fn hud_look(&self) -> HudLook {
        HudLook {
            hud: self.play.hud,
            skin_hud: self.play.skin_hud,
            hud_rests: self.play.hud_rests,
            board: self.play.board,
            pace: self.play.pace,
            keys: self.show_keys,
            shown: self.play.shown,
        }
    }
    pub fn set_hud_look(&mut self, look: HudLook) {
        look.put(&mut self.play, &mut self.show_keys);
    }
}
impl HudLook {
    pub fn put(self, play: &mut Look, keys: &mut bool) {
        play.hud = self.hud;
        play.skin_hud = self.skin_hud;
        play.hud_rests = self.hud_rests;
        play.board = self.board;
        play.pace = self.pace;
        play.shown = self.shown;
        *keys = self.keys;
    }
}

/// Remembered per profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub before: Before,
    /// The quick settings wait at the edge of the window.
    pub quick_edge: bool,
    /// The play waits for a key.
    pub start_key: bool,
    pub board: Board,
    pub overtake: Overtake,
    pub pace: Pace,
    pub break_details: bool,
    pub pause_details: bool,
    pub resume: Resume,
    /// Pauses take a part of the pp shown.
    pub pause_penalty: bool,
    /// Compare with the attempt before instead of the best score.
    pub last_attempt: bool,
    pub under: Under,
    /// Nothing: as the set in use says.
    results: Option<Results>,
    loading: Option<Loading>,
    /// The results offer the next beatmap of the queue.
    pub next_up: bool,
    pub hud: Hud,
    /// A skin with its own counters shows them instead of the layout above.
    pub skin_hud: bool,
    /// The HUD leaves while there are notes.
    pub hud_rests: bool,
    /// What each layout shows, once the player changed it.
    shown: [Option<Elements>; 5],
}
impl Default for Look {
    fn default() -> Self {
        Self {
            before: Before::Score,
            quick_edge: false,
            start_key: false,
            board: Board::Compact,
            overtake: Overtake::default(),
            pace: Pace::Breaks,
            break_details: true,
            pause_details: true,
            resume: Resume::Cursor,
            pause_penalty: false,
            last_attempt: false,
            under: Under::Timeline,
            results: None,
            loading: None,
            next_up: true,
            hud: Hud::Lazer,
            skin_hud: true,
            hud_rests: false,
            shown: [None; 5],
        }
    }
}
impl Look {
    /// The same look, with what another one says of how a play starts, resumes
    /// and is compared.
    #[must_use]
    pub fn rules_of(self, other: &Self) -> Self {
        Self {
            start_key: other.start_key,
            resume: other.resume,
            pause_penalty: other.pause_penalty,
            last_attempt: other.last_attempt,
            next_up: other.next_up,
            ..self
        }
    }
    /// The layout in use. `skinned`: the skin has counters of its own.
    pub fn layout(&self, skinned: bool) -> Hud {
        if skinned && self.skin_hud {
            Hud::Skin
        } else if self.hud == Hud::Skin {
            Hud::Lazer
        } else {
            self.hud
        }
    }
    fn elements(&self, layout: Hud) -> Elements {
        self.shown[layout as usize].unwrap_or(layout.usual())
    }
    fn show(&mut self, layout: Hud, element: Element, shown: bool) {
        let next = self.elements(layout).with(element, shown);
        self.shown[layout as usize] = (next != layout.usual()).then_some(next);
    }
    /// Back to what the layout shows at first.
    pub fn usual_elements(&mut self, layout: Hud) {
        self.shown[layout as usize] = None;
    }
}

impl Results {
    fn of(preset: Preset) -> Self {
        match preset {
            Preset::Ritsu => Self::Modern,
            Preset::Lazer => Self::Lazer,
            Preset::Stable => Self::Stable,
        }
    }
}
impl Loading {
    fn of(preset: Preset) -> Self {
        match preset {
            Preset::Ritsu => Self::Cover,
            Preset::Lazer => Self::Logo,
            Preset::Stable => Self::Corner,
        }
    }
}
impl crate::Settings {
    pub fn results(&self) -> Results {
        let usual = Results::of(self.interface.preset());
        self.play.results.unwrap_or(usual)
    }
    pub fn set_results(&mut self, results: Results) {
        let usual = Results::of(self.interface.preset());
        self.play.results = (results != usual).then_some(results);
    }
    pub fn loading(&self) -> Loading {
        let usual = Loading::of(self.interface.preset());
        self.play.loading.unwrap_or(usual)
    }
    pub fn set_loading(&mut self, loading: Loading) {
        let usual = Loading::of(self.interface.preset());
        self.play.loading = (loading != usual).then_some(loading);
    }
}

impl crate::Settings {
    /// Whether this layout shows an element. The keys and the scores to pass
    /// have one setting for all of them.
    pub fn hud_shows(&self, layout: Hud, element: Element) -> bool {
        match element {
            Element::Keys => self.show_keys,
            Element::Board => self.play.board != Board::Hidden,
            Element::Pace => self.play.pace != Pace::Never,
            _ => self.play.elements(layout).has(element),
        }
    }
    pub fn show_in_hud(&mut self, layout: Hud, element: Element, shown: bool) {
        if self.hud_shows(layout, element) == shown {
            return;
        }
        match element {
            Element::Keys => self.show_keys = shown,
            Element::Board if shown => self.play.board = Board::Compact,
            Element::Board => self.play.board = Board::Hidden,
            Element::Pace if shown => self.play.pace = Pace::Always,
            Element::Pace => self.play.pace = Pace::Never,
            _ => self.play.show(layout, element, shown),
        }
    }
}

/// An object once it was judged, at its own time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub ms: f64,
    pub grade: u32,
}

/// An earlier play of the same difficulty since the game was opened.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Past {
    /// Where it stopped, from 0 to 1.
    pub at: f32,
    pub score: u64,
    pub accuracy: f64,
    pub combo: u32,
    pub misses: u32,
    pub pp: Option<f64>,
}

/// What ended a play.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cause {
    #[default]
    Health,
    /// One miss with Sudden Death.
    Miss,
    /// Anything but the best judgement with Perfect.
    Perfect,
    /// The limit of another mod.
    Rule,
}

/// Clicks of the last finished play, to set the offset of the beatmap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clicks {
    /// Below zero is early, in real time.
    pub mean_ms: f64,
    /// The offset of the beatmap during that play.
    pub offset: i32,
    /// From -30 to +30 ms, two and a half each. The highest is 1.
    pub bars: [f32; Self::BARS],
}
impl Clicks {
    pub const BARS: usize = 25;
    const STEP: f64 = 2.5;
    pub fn new(events: &[(f64, f64)], rate: f64) -> Option<Self> {
        let timing = crate::profiles::Timing::from_hits(events, rate)?;
        let mut bars = [0f32; Self::BARS];
        for &(_, ms) in events {
            let at = (ms / rate / Self::STEP).round() + (Self::BARS / 2) as f64;
            if (0. ..Self::BARS as f64).contains(&at) {
                bars[at as usize] += 1.;
            }
        }
        let most = bars.iter().copied().fold(1., f32::max);
        Some(Self {
            mean_ms: timing.mean_ms,
            offset: 0,
            bars: bars.map(|n| n / most),
        })
    }
}

/// Everything about the play that does not change at each frame.
#[derive(Clone, Debug, Default)]
pub struct Run {
    pub player: Arc<str>,
    /// Its identifier.
    pub profile: Arc<str>,
    /// Curve and scores as they were before it.
    pub song: Song,
    /// Oldest first.
    pub past: Vec<Past>,
    pub pauses: u32,
    /// Its own replay is being watched: what is known about the play stays.
    pub again: bool,
    pub marks: Vec<Mark>,
    pub cause: Cause,
    pub breaks: Vec<(f64, f64)>,
    /// How many beatmaps wait in the queue, and the name of the next one.
    /// Absent when the queue is not being played.
    pub queue: Option<(usize, String)>,
    /// It ended its profile too: there is no other try.
    pub over: bool,
}
impl Look {
    /// The part of the pp left after those pauses: each one takes seven per
    /// cent, only if the player asked for it.
    pub fn kept(&self, pauses: u32) -> f64 {
        if self.pause_penalty {
            0.93f64.powi(pauses.min(1000) as i32)
        } else {
            1.
        }
    }
}
impl Run {
    pub fn best(&self) -> Option<&crate::song_select::Score> {
        let own = self.song.scores.iter().filter(|s| s.own);
        own.max_by_key(|s| s.points)
    }
    pub fn furthest(&self) -> f32 {
        self.past.iter().map(|p| p.at).fold(0., f32::max)
    }
}

/// What changes at each frame, when it is known.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Live {
    pub pp: Option<f64>,
    /// Difficulty of what was played.
    pub stars: Option<f64>,
    /// Points above the best score at the same moment.
    pub ahead: Option<i64>,
}

/// What a replay shows about a mistake. It does not say why.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Outside,
    Early,
    Late,
    NoClick,
    Locked,
    Released,
    Left,
    /// A spinner that was not turned enough.
    Spinner,
    /// 100 and 50.
    HitEarly,
    HitLate,
}
impl Kind {
    /// A 100 or a 50 keeps the combo.
    pub fn hit(self) -> bool {
        matches!(self, Self::HitEarly | Self::HitLate)
    }
    pub fn slider(self) -> bool {
        matches!(self, Self::Released | Self::Left)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub ms: f64,
    pub kind: Kind,
    /// 100, 50 or 0. A slider that was not followed also has 0.
    pub grade: u32,
    pub object: usize,
    /// Where the cursor was.
    pub cursor: [f32; 2],
    /// From the time of the note, below zero is early. For a slider, to its end.
    pub offset_ms: f64,
    /// Lost with it.
    pub combo: u32,
}

/// The counters after a judgement.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moment {
    pub ms: f64,
    pub score: u64,
    pub combo: u32,
    pub accuracy: f32,
    pub health: f32,
    pub pp: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub start: f64,
    pub end: f64,
    pub pos: [f32; 2],
    pub path: Arc<[[f32; 2]]>,
    pub number: usize,
    pub spinner: bool,
}

/// A click that counted, from the centre of its circle: 1 is the edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Click {
    pub at: [f32; 2],
    pub grade: u32,
}

/// Where the pp of a play come from, next to a perfect play.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Share {
    pub skill: Skill,
    pub got: f64,
    pub most: f64,
}

/// A recorded play, looked at note by note.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Review {
    pub length_ms: f64,
    pub rate: f64,
    pub radius: f32,
    /// Great, ok and meh.
    pub windows: [f64; 3],
    pub events: Vec<Event>,
    pub moments: Vec<Moment>,
    /// Time and offset of each hit.
    pub hits: Vec<(f64, f64)>,
    pub clicks: Vec<Click>,
    pub shapes: Vec<Shape>,
    pub cursor: Vec<(f64, [f32; 2])>,
    pub breaks: Vec<(f64, f64)>,
    pub shares: Vec<Share>,
    /// The same accuracy without a miss.
    pub full_combo_pp: Option<f64>,
}
impl Review {
    /// Misses and sliders, without the 100s and 50s.
    pub fn mistakes(&self) -> impl Iterator<Item = &Event> {
        self.events.iter().filter(|e| !e.kind.hit())
    }
    pub fn at(&self, ms: f64) -> Option<&Moment> {
        let after = self.moments.partition_point(|m| m.ms <= ms);
        self.moments.get(after.checked_sub(1)?)
    }
    /// Combos with nothing but 300s, then those with 100s too: the geki and
    /// the katu of osu!stable. Only the combos that were played to their end.
    pub fn whole_combos(&self) -> (u32, u32) {
        let end = self.moments.last().map_or(0., |m| m.ms);
        let mut worst = vec![300; self.shapes.len()];
        for event in self.events.iter().filter(|e| !e.kind.slider()) {
            if let Some(grade) = worst.get_mut(event.object) {
                *grade = event.grade.min(*grade);
            }
        }
        let (mut geki, mut katu) = (0, 0);
        let mut from = 0;
        for i in 1..=self.shapes.len() {
            if self.shapes.get(i).is_some_and(|next| next.number > 1) {
                continue;
            }
            if self.shapes[i - 1].start <= end {
                match worst[from..i].iter().min() {
                    Some(300) => geki += 1,
                    Some(100) => katu += 1,
                    _ => {}
                }
            }
            from = i;
        }
        (geki, katu)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_combo_counts_when_nothing_in_it_was_lost() {
        let shape = |i: usize| Shape {
            start: i as f64,
            end: i as f64,
            pos: [0.; 2],
            path: [].into(),
            number: 1 + i % 3,
            spinner: false,
        };
        let event = |object, grade, kind| Event {
            ms: 0.,
            kind,
            grade,
            object,
            cursor: [0.; 2],
            offset_ms: 0.,
            combo: 0,
        };
        let mut review = Review {
            shapes: (0..15).map(shape).collect(),
            events: vec![
                event(4, 100, Kind::HitLate),
                event(7, 0, Kind::NoClick),
                event(10, 50, Kind::HitLate),
                event(13, 0, Kind::Left),
            ],
            moments: vec![Moment {
                ms: 14.,
                ..Default::default()
            }],
            ..Default::default()
        };
        assert_eq!(review.whole_combos(), (2, 1));
        // Stopped before the end of the last one.
        review.moments[0].ms = 13.;
        assert_eq!(review.whole_combos(), (1, 1));
        assert_eq!(Review::default().whole_combos(), (0, 0));
    }

    #[test]
    fn a_profile_without_these_choices_gets_the_approved_ones() {
        let old: crate::Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(old.play, Look::default());
        assert!(old.play.break_details && old.play.pause_details && old.play.next_up);
        assert!(!old.play.quick_edge && !old.play.start_key && !old.play.last_attempt);
    }

    #[test]
    fn the_board_reads_the_modes_it_had_before() {
        for old in ["All", "Next"] {
            let look: Look = serde_json::from_str(&format!("{{\"board\":\"{old}\"}}")).unwrap();
            assert_eq!(look.board, Board::Compact);
        }
    }

    #[test]
    fn each_layout_of_the_hud_keeps_its_own_elements() {
        let mut settings = crate::Settings::default();
        assert_eq!(settings.play.layout(false), Hud::Lazer);
        assert!(settings.hud_shows(Hud::Lazer, Element::Pp));
        assert!(!settings.hud_shows(Hud::Focus, Element::Pp));
        settings.show_in_hud(Hud::Focus, Element::Pp, true);
        settings.show_in_hud(Hud::Lazer, Element::Combo, false);
        assert!(settings.hud_shows(Hud::Focus, Element::Pp));
        assert!(!settings.hud_shows(Hud::Lazer, Element::Combo));
        assert!(settings.hud_shows(Hud::Stable, Element::Combo));
        let saved = serde_json::to_string(&settings.play).unwrap();
        assert_eq!(serde_json::from_str::<Look>(&saved).unwrap(), settings.play);
        // Put back by hand, nothing is kept.
        settings.show_in_hud(Hud::Lazer, Element::Combo, true);
        settings.show_in_hud(Hud::Focus, Element::Pp, false);
        assert_eq!(settings.play, Look::default());
    }

    #[test]
    fn a_skin_brings_its_counters_unless_the_player_refuses() {
        let mut look = Look {
            hud: Hud::Focus,
            ..Default::default()
        };
        assert_eq!(
            [true, false].map(|s| look.layout(s)),
            [Hud::Skin, Hud::Focus]
        );
        look.skin_hud = false;
        assert_eq!(look.layout(true), Hud::Focus);
        look.hud = Hud::Skin;
        assert_eq!(look.layout(false), Hud::Lazer);
    }

    #[test]
    fn pauses_cost_nothing_unless_the_player_asks() {
        let mut look = Look::default();
        assert_eq!(look.kept(3), 1.);
        look.pause_penalty = true;
        assert_eq!(look.kept(0), 1.);
        assert!((look.kept(1) - 0.93).abs() < 1e-9);
        assert!((look.kept(2) - 0.8649).abs() < 1e-9);
    }

    #[test]
    fn clicks_are_counted_in_real_time() {
        assert_eq!(Clicks::new(&[], 1.), None);
        let clicks = Clicks::new(&[(0., 15.), (1., 15.), (2., -300.)], 1.5).unwrap();
        assert!((clicks.mean_ms + 60.).abs() < 1e-9);
        // 15 ms of the beatmap are 10 ms for the player.
        assert_eq!(clicks.bars[12 + 4], 1.);
        assert_eq!(clicks.bars.iter().sum::<f32>(), 1.);
    }

    #[test]
    fn counters_are_those_of_the_last_judgement() {
        let moment = |ms, combo| Moment {
            ms,
            combo,
            ..Default::default()
        };
        let review = Review {
            moments: vec![moment(100., 1), moment(200., 2)],
            ..Default::default()
        };
        assert_eq!(review.at(99.), None);
        assert_eq!(review.at(199.).unwrap().combo, 1);
        assert_eq!(review.at(900.).unwrap().combo, 2);
    }
}
