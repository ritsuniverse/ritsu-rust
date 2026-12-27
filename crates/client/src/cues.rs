//! What changed on the screens since the last frame, said aloud. One place
//! sees everything that opens and closes, whatever opened it: a click, a
//! shortcut or the search.
use crate::{Client, topbar};
use egui::Context;
use ritsu_contracts::{
    Action, MapInfo, QueueAction, Screen, View, home::Resume, profiles::Ruleset,
};
use ritsu_framework::ui::cue::{self, Cue};

#[derive(Clone, Copy, PartialEq)]
struct Seen {
    screen: Screen,
    home: bool,
    mode: Ruleset,
    /// One bit for each one that is open.
    panels: u8,
    pages: u8,
}

#[derive(Default)]
pub(crate) struct Watch {
    seen: Option<Seen>,
    /// When the mode last changed. Its list then selects a beatmap by itself.
    mode: Option<f64>,
    ended: Option<Ended>,
}
/// Results on the screen.
struct Ended {
    /// Last frame that showed them, and when they came.
    pass: u64,
    since: f64,
    /// The new record was said.
    record: bool,
}
/// Seconds before a new record: what the play was worth is heard first.
const RECORD: f64 = 1.1;
/// Seconds a mode takes, at most, to show its own beatmaps.
const SETTLES: f64 = 1.5;

fn bits<const N: usize>(open: [bool; N]) -> u8 {
    open.iter()
        .rev()
        .fold(0, |all, &one| all << 1 | u8::from(one))
}
/// `[in, out]`, for what opened and closed between two frames.
pub fn moved(ctx: &Context, was: u8, now: u8, cues: [Cue; 2]) {
    if now & !was != 0 {
        cue::play(ctx, cues[0]);
    } else if was & !now != 0 {
        cue::play(ctx, cues[1]);
    }
}

impl Watch {
    /// Call at each frame that shows results.
    pub(crate) fn results(&mut self, ctx: &Context, grade: &str, best: bool) {
        let (pass, now) = (ctx.cumulative_pass_nr(), ctx.input(|i| i.time));
        let shown = self.ended.take().filter(|e| pass <= e.pass + 1);
        let mut ended = shown.unwrap_or_else(|| {
            cue::play(ctx, worth(grade));
            Ended {
                pass,
                since: now,
                record: false,
            }
        });
        ended.pass = pass;
        if best && !ended.record {
            let left = ended.since + RECORD - now;
            if left <= 0. {
                cue::play(ctx, Cue::Record);
                ended.record = true;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
            }
        }
        self.ended = Some(ended);
    }
}
fn worth(grade: &str) -> Cue {
    match grade {
        "SS" | "X" => Cue::Perfect,
        "S" | "A" => Cue::Great,
        "B" | "C" => Cue::Fair,
        _ => Cue::Poor,
    }
}

fn same_set(a: &MapInfo, b: &MapInfo) -> bool {
    match (&a.catalogue.set_id, &b.catalogue.set_id) {
        (Some(a), Some(b)) => a == b,
        (None, None) => (&a.artist, &a.title, &a.creator) == (&b.artist, &b.title, &b.creator),
        _ => false,
    }
}

impl Client {
    pub(crate) fn hear(&mut self, ctx: &Context, view: &View<'_>, action: &Action) {
        let now = Seen {
            screen: view.screen,
            home: self.home,
            mode: self.mode.ruleset,
            panels: bits([
                self.settings_open(),
                self.data_source.open,
                self.queue.open,
                self.song.modal(),
                self.scores.open.is_some() || self.skills.is_some(),
                self.result_collections.open,
                topbar::shows_panel(ctx),
            ]),
            pages: bits([
                self.catalogue_open(),
                self.profile_open(),
                self.collections_open(),
            ]),
        };
        let Some(was) = self.watch.seen.replace(now) else {
            return;
        };
        let (time, by_hand) = ctx.input(|i| {
            let hand = i.pointer.any_click() || !i.keys_down.is_empty();
            (i.time, hand)
        });
        if now.mode != was.mode {
            self.watch.mode = Some(time);
            cue::play(ctx, mode(now.mode));
        }
        moved(ctx, was.panels, now.panels, [Cue::PanelIn, Cue::PanelOut]);
        moved(ctx, was.pages, now.pages, [Cue::ScreenIn, Cue::Back]);
        let select = now.screen == Screen::Select;
        if select && (was.screen != now.screen || now.home && !was.home) {
            cue::play(ctx, Cue::Back);
        }
        let start = matches!(
            action,
            Action::Play
                | Action::PlayRow(_)
                | Action::Continue(Resume::Play)
                | Action::Queue(QueueAction::Start | QueueAction::Play(_))
                | Action::Replay
                | Action::ReplayScore(_)
        );
        if select && start {
            cue::play(ctx, Cue::Start);
        }
        if select && let Some(cue) = changed(view, action) {
            cue::play(ctx, cue);
        }
        if let Action::Select(next) = *action
            && select
            && !now.home
            // Not what a filter or the end of a song selects.
            && by_hand
            && !ctx.wants_keyboard_input()
            && self.watch.mode.is_none_or(|at| time - at > SETTLES)
            && next != view.selected
            // A wheel that turned or a group that opened already said it.
            && !cue::answered(ctx)
            && let (Some(old), Some(new)) = (view.maps.get(view.selected), view.maps.get(next))
        {
            let near = same_set(old, new);
            cue::play(ctx, if near { Cue::Difficulty } else { Cue::Set });
        }
    }
}

/// What a button or a key switched in Song Select.
fn changed(view: &View<'_>, action: &Action) -> Option<Cue> {
    let either = |on, yes, no| Some(if on { yes } else { no });
    match action {
        Action::Favorite(row) => {
            let on = !view.maps.get(*row)?.favorite;
            either(on, Cue::On, Cue::Off)
        }
        Action::SongSelect(new) => {
            let old = &view.settings.song_select;
            if new.open != old.open {
                either(new.open, Cue::Open, Cue::Close)
            } else if new.same_mods != old.same_mods {
                either(new.same_mods, Cue::On, Cue::Off)
            } else {
                None
            }
        }
        _ => None,
    }
}

fn mode(mode: Ruleset) -> Cue {
    match mode {
        Ruleset::Osu => Cue::Osu,
        Ruleset::Taiko => Cue::Taiko,
        Ruleset::Catch => Cue::Catch,
        Ruleset::Mania => Cue::Mania,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_wins_over_closing_and_the_rest_is_silent() {
        let ctx = Context::default();
        let heard = |was, now| {
            moved(&ctx, was, now, [Cue::PanelIn, Cue::PanelOut]);
            let mut cues = vec![];
            let _ = ctx.run(Default::default(), |ctx| {
                cues = cue::take(ctx).iter().map(|said| said.cue).collect();
            });
            cues
        };
        let [first, second] = [bits([true, false]), bits([false, true])];
        assert_eq!(heard(0, first), [Cue::PanelIn]);
        assert_eq!(heard(first, second), [Cue::PanelIn]);
        assert_eq!(heard(first, first), []);
        assert_eq!(heard(first | second, second), [Cue::PanelOut]);
    }

    #[test]
    fn results_say_what_the_play_was_worth_then_the_record() {
        let ctx = Context::default();
        let mut watch = Watch::default();
        let mut time = 0.;
        // A frame with these results, or with another screen.
        let mut frame = |wait: f64, shown: Option<(&str, bool)>| {
            time += wait;
            let input = egui::RawInput {
                time: Some(time),
                ..Default::default()
            };
            let mut cues = vec![];
            let _ = ctx.run(input, |ctx| {
                if let Some((grade, best)) = shown {
                    watch.results(ctx, grade, best);
                }
                cues = cue::take(ctx).iter().map(|said| said.cue).collect();
            });
            cues
        };
        for (grade, cue) in [
            ("SS", Cue::Perfect),
            ("S", Cue::Great),
            ("A", Cue::Great),
            ("B", Cue::Fair),
            ("C", Cue::Fair),
            ("D", Cue::Poor),
            ("F", Cue::Poor),
        ] {
            assert_eq!(frame(0.1, Some((grade, false))), [cue], "{grade}");
            assert_eq!(frame(5., Some((grade, false))), []);
            assert_eq!(frame(0.1, None), []);
        }
        assert_eq!(frame(0.1, Some(("A", true))), [Cue::Great]);
        assert_eq!(frame(0.5, Some(("A", true))), []);
        assert_eq!(frame(0.7, Some(("A", true))), [Cue::Record]);
        assert_eq!(frame(5., Some(("A", true))), []);
        // Left before the record: it is not heard on another screen.
        assert_eq!(frame(0.1, None), []);
        assert_eq!(frame(0.1, Some(("S", true))), [Cue::Great]);
        assert_eq!(frame(5., None), []);
    }

    #[test]
    fn difficulties_of_one_set_are_told_from_other_sets() {
        let map = |set: Option<&str>, title: &str| MapInfo {
            catalogue: ritsu_contracts::Catalogue {
                set_id: set.map(Into::into),
                ..Default::default()
            },
            source: String::new(),
            difficulty: None,
            favorite: false,
            title: title.into(),
            artist: String::new(),
            version: String::new(),
            creator: String::new(),
            duration_ms: 1.,
            count: 1,
            best: 0,
        };
        assert!(same_set(&map(Some("1"), "a"), &map(Some("1"), "b")));
        assert!(!same_set(&map(Some("1"), "a"), &map(Some("2"), "a")));
        assert!(same_set(&map(None, "a"), &map(None, "a")));
        assert!(!same_set(&map(None, "a"), &map(Some("1"), "a")));
    }
}
