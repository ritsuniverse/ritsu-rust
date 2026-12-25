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
}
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
                self.scores.open.is_some(),
                self.result_collections.open,
                topbar::shows_panel(ctx),
            ]),
            pages: bits([
                self.catalogue_open(),
                self.ranked_open(),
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
                | Action::Queue(QueueAction::Start)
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
