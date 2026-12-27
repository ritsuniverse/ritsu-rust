//! A short visit of each screen. It opens the first time the player gets there,
//! then with the ? button or its key. Follows the approved 4.0 preview.
//!
//! The screens only say where their parts are, with `ui::spot`. The guide goes
//! around a whole frame: `guide_begin` keeps the pointer and the keys from the
//! screen while a step waits, `guide_end` draws over it.
mod draw;
pub(crate) use draw::tip;
mod place;
mod steps;
#[cfg(test)]
mod tests;

pub use steps::Place;

use crate::{
    Client,
    shortcuts::{Command as Cmd, consume},
    topbar,
};
use egui::{Context, Id, InputState, Rect};
use ritsu_contracts::{Screen, Settings, guide::Style, profiles::PlayConfig};
use ritsu_framework::ui::{
    cue::{self, Cue},
    kit::{Menu, Select},
    spot,
};
use ritsu_lang::tr;
use std::{collections::BTreeSet, time::Duration};
use steps::{Facts, Step, steps};

/// Seconds on a screen before its guide opens: it has settled.
const SETTLE: f64 = 0.7;
/// Seconds a guide waits for the parts of its screen.
const PARTS: f64 = 1.5;
/// Seconds a finished gesture is praised.
const PRAISE: f64 = 0.7;

/// What only the program knows.
pub struct Around<'a> {
    pub screen: Screen,
    pub replay: bool,
    /// The page before a play is on the screen.
    pub launching: bool,
    /// The search over everything is open.
    pub searching: bool,
    /// Another window or a screen without a guide.
    pub elsewhere: bool,
    /// The Skin Workshop is open, on this category.
    pub workshop: Option<usize>,
    /// A library is being read: nothing opens by itself.
    pub busy: bool,
    pub selected: usize,
    pub config: &'a PlayConfig,
    pub settings: &'a Settings,
}

/// What the program has to keep.
#[derive(Debug, Default, PartialEq)]
pub struct News {
    /// The player turned the guides off.
    pub off: bool,
    /// Every guide seen so far, when that changed.
    pub seen: Option<Vec<String>>,
}

struct Open {
    place: Place,
    style: Style,
    steps: Vec<&'static Step>,
    at: usize,
    /// It opened by itself.
    auto: bool,
    /// When the step started, compared with now to see its gesture.
    base: Facts,
    done: Option<f64>,
    /// When the frame and the card started to move, and from where.
    moved: f64,
    from: Option<(Rect, Rect)>,
    last: Option<(Rect, Rect)>,
    /// Chosen with Tab among the buttons of the card.
    chosen: Option<draw::Act>,
}
impl Open {
    fn waits(&self) -> bool {
        self.style != Style::Try
    }
    fn step(&self) -> &'static Step {
        self.steps[self.at]
    }
}

#[derive(Default)]
pub(crate) struct Guide {
    /// The program runs the guides. Not in captures and tests.
    live: bool,
    seen: BTreeSet<String>,
    changed: bool,
    off: bool,
    open: Option<Open>,
    place: Option<Place>,
    since: f64,
    /// Opened or refused since the player is here.
    tried: Option<Place>,
    /// Its parts are not on the screen yet: since when, and if nobody asked.
    wanted: Option<(Place, f64, bool)>,
    /// Hands-on guides that were left on the way, and where.
    left: Vec<(Place, usize)>,
    searching: bool,
    searched: bool,
    /// What the screen did not get, and what had the keyboard.
    held: Option<InputState>,
    focus: Option<Id>,
}

fn asked() -> Id {
    Id::new("guide-asked")
}
/// Shows the guide of this screen, or closes it, at the end of this frame.
pub(crate) fn ask(ctx: &Context) {
    ctx.data_mut(|d| d.insert_temp(asked(), true));
}
fn shown() -> Id {
    Id::new("guide-shown")
}
/// For the button that opens it.
pub(crate) fn is_open(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(shown())) == Some(true)
}

impl Guide {
    /// The start of a play waits for the guide of its page, even one that is
    /// about to open.
    pub(crate) fn holds_launch(&self, settings: &Settings) -> bool {
        let open = self.open.as_ref();
        self.live
            && (open.is_some_and(|open| open.place == Place::Launch)
                || self.wants(Place::Launch)
                || self.tried != Some(Place::Launch)
                    && settings.guides.open
                    && !self.off
                    && !self.knows(Place::Launch))
    }
    fn wants(&self, place: Place) -> bool {
        self.wanted.is_some_and(|(wanted, ..)| wanted == place)
    }
    /// A replay waits while a step is read. It also shows its bar again.
    fn holds_replay(&self) -> bool {
        let open = self.open.as_ref();
        let read = open.is_some_and(|open| open.place == Place::Replay && open.waits());
        read || self.wants(Place::Replay)
    }
    fn knows(&self, place: Place) -> bool {
        self.seen.contains(place.id())
    }

    fn remember(&mut self, place: Place) {
        self.left.retain(|(other, _)| *other != place);
        self.changed |= self.seen.insert(place.id().into());
        // Who can edit a screen can also change its options.
        if place == Place::Edit {
            self.seen.insert(Place::EditOptions.id().into());
        }
    }

    fn start(&mut self, ctx: &Context, place: Place, auto: bool, style: Style, facts: &Facts) {
        self.tried = Some(place);
        let now = ctx.input(|i| i.time);
        let there = |step: &&Step| {
            step.at.is_empty() || step.at.iter().any(|name| spot::find(ctx, name).is_some())
        };
        // The logo of the menu is there before its buttons.
        let first = if place == Place::Home { 2 } else { 1 };
        let since = self.wanted.map_or(now, |(_, since, _)| since);
        if now - since < PARTS && !steps(place).iter().take(first).all(|step| there(&step)) {
            self.wanted = Some((place, since, auto));
            return ctx.request_repaint();
        }
        self.wanted = None;
        let mut list: Vec<_> = steps(place).iter().filter(there).collect();
        let hands = list.iter().any(|step| step.gesture().is_some());
        let style = match style {
            Style::Try if !hands => Style::Steps,
            other => other,
        };
        if style == Style::Try {
            list.retain(|step| step.gesture().is_some());
            list.sort_by_key(|step| step.last);
        }
        if list.is_empty() {
            return;
        }
        let left = self.left.iter().find(|(other, _)| *other == place);
        let at = left.filter(|_| auto && style == Style::Try);
        let at = at.map_or(0, |(_, at)| (*at).min(list.len() - 1));
        self.searched = false;
        self.focus = ctx.memory(|m| m.focused());
        self.open = Some(Open {
            place,
            style,
            steps: list,
            at,
            auto,
            base: facts.clone(),
            done: None,
            moved: now,
            from: None,
            last: None,
            chosen: None,
        });
        cue::play(ctx, Cue::PanelIn);
        ctx.request_repaint();
    }

    /// Passed or finished, it counts as seen.
    fn finish(&mut self, ctx: &Context) {
        if let Some(open) = self.open.take() {
            self.remember(open.place);
            cue::play(ctx, Cue::PanelOut);
            ctx.request_repaint();
        }
    }

    fn go(&mut self, ctx: &Context, by: isize, facts: &Facts) {
        let now = ctx.input(|i| i.time);
        let Some(open) = &mut self.open else { return };
        let next = open.at.saturating_add_signed(by);
        if next >= open.steps.len() {
            return self.finish(ctx);
        }
        open.at = next;
        open.base = facts.clone();
        open.done = None;
        open.moved = now;
        open.from = open.last;
        open.chosen = None;
        if open.style == Style::Try {
            let place = open.place;
            self.left.retain(|(other, _)| *other != place);
            self.left.push((place, next));
        }
        self.searched = false;
        cue::play(ctx, Cue::Tab);
        ctx.request_repaint();
    }

    /// The player went somewhere else, maybe because the guide asked for it.
    fn elsewhere(&mut self, facts: &Facts) {
        let Some(open) = self.open.take() else { return };
        self.tried = None;
        if open.style != Style::Try {
            return;
        }
        let goal = open.steps[open.steps.len() - 1];
        let reached = if goal.last {
            goal.done(&open.base, facts)
        } else {
            open.done.is_some() && open.at + 1 == open.steps.len()
        };
        if reached {
            return self.remember(open.place);
        }
        self.left.retain(|(other, _)| *other != open.place);
        self.left
            .push((open.place, open.at + usize::from(open.done.is_some())));
    }

    /// The gestures, and what opens by itself.
    fn follow(&mut self, ctx: &Context, facts: &Facts, may_open: bool, style: Style) {
        let now = ctx.input(|i| i.time);
        if let Some(open) = &mut self.open {
            if open.style == Style::Try && open.done.is_none() {
                let done = open.step().done(&open.base, facts);
                if done {
                    open.done = Some(now);
                    cue::play(ctx, Cue::On);
                }
            }
            if Some(open.place) != facts.place {
                return self.elsewhere(facts);
            }
            if let Some(since) = open.done {
                ctx.request_repaint();
                if now - since > PRAISE {
                    self.go(ctx, 1, facts);
                }
            }
            return;
        }
        if let Some((place, _, auto)) = self.wanted {
            if facts.place == Some(place) {
                return self.start(ctx, place, auto, style, facts);
            }
            self.wanted = None;
        }
        let Some(place) = facts.place.filter(|place| self.tried != Some(*place)) else {
            return;
        };
        if !may_open || self.off || self.knows(place) {
            return;
        }
        let left = SETTLE - (now - self.since);
        if left <= 0. {
            self.start(ctx, place, true, style, facts);
        } else {
            ctx.request_repaint_after(Duration::from_secs_f64(left));
        }
    }
}

impl Client {
    /// The guides already seen. Without this call none ever opens.
    pub fn start_guides(&mut self, seen: impl IntoIterator<Item = String>) {
        self.guide.live = true;
        self.guide.seen = seen.into_iter().collect();
    }
    /// Each one opens again on the next visit.
    pub fn forget_guides(&mut self) {
        self.guide.seen.clear();
        self.guide.left.clear();
        self.guide.changed = true;
        self.guide.off = false;
        // Not over the settings, where this is asked.
        self.guide.tried = self.guide.place;
        self.notices.say(tr("guide.again").into());
    }
    /// A replay waits while a step is read.
    pub fn guide_holds_replay(&self) -> bool {
        self.guide.holds_replay()
    }

    /// Nothing during a play or its pause.
    fn guide_place(&self, now: &Around<'_>) -> Option<Place> {
        if let Some(place) = self.settings.guide_place()
            && !now.elsewhere
        {
            return Some(place);
        }
        let playing = matches!(now.screen, Screen::Playing | Screen::Paused);
        let playing = playing && !now.launching && !now.replay;
        if now.elsewhere || playing || self.data_source.open {
            return None;
        }
        if now.workshop.is_some() {
            return Some(Place::Skin);
        }
        if self.settings_open() {
            return self.settings.on_page().then_some(Place::Settings);
        }
        if now.launching {
            return Some(Place::Launch);
        }
        match now.screen {
            Screen::Select => {
                if self.scores.open.is_some()
                    || self.skills.is_some()
                    || self.menu.confirming_exit()
                {
                    None
                } else if self.profile_open() {
                    self.page.at_rest().then_some(Place::Profile)
                } else if !self.home && !self.library_open() && self.song.mods_shown() {
                    Some(Place::Mods)
                } else if self.queue.open {
                    Some(Place::Queue)
                } else if self.catalogue_open() {
                    Some(Place::Get)
                } else if self.library_open() {
                    Some(Place::Library)
                } else if self.home {
                    Some(Place::Home)
                } else {
                    Some(Place::Select)
                }
            }
            Screen::Playing | Screen::Paused => Some(Place::Replay),
            Screen::Results if self.result_collections.open => None,
            Screen::Results => self.results.guide_place(),
        }
    }

    fn guide_facts(&self, now: &Around<'_>) -> Facts {
        Facts {
            place: self.guide_place(now),
            selected: now.selected,
            filter: (self.search.clone(), self.search_index.star_range()),
            mods: self
                .mods_of(now.config)
                .codes()
                .iter()
                .map(|code| (*code).into())
                .collect(),
            queued: self.queue.items.len(),
            details: self.song.details,
            searched: self.guide.searched,
            asked: self.settings.looked_for().into(),
            node: self.shelf.node(),
            chosen: self.shelf.marked(),
            period: now.settings.profile.period as usize,
            sets: self.settings.edited().map(Box::new),
            part: self.settings.edited_part(),
            category: now.workshop.unwrap_or(0),
        }
    }

    /// Before anything reads the pointer or the keys.
    pub fn guide_begin(&mut self, ctx: &Context, now: &Around<'_>) {
        if !self.guide.live {
            return;
        }
        let place = self.guide_place(now);
        let waits = self.guide.open.as_ref().is_some_and(Open::waits);
        let listed = now.screen == Screen::Select && !self.settings_open();
        if (place.is_some() || listed) && !now.searching && consume(ctx, Cmd::Guide) {
            if place.is_some() || self.guide.open.is_some() {
                ask(ctx);
            } else {
                self.notices.say(tr("guide.none").into());
            }
        }
        if self.guide.open.is_some() {
            self.menu.stay(ctx);
        }
        if waits {
            let deaf = crate::without_input(ctx);
            self.guide.held = Some(ctx.input_mut(|input| std::mem::replace(input, deaf)));
        }
    }

    /// Once the screen is drawn.
    pub fn guide_end(&mut self, ctx: &Context, now: &Around<'_>) -> News {
        if !self.guide.live {
            return News::default();
        }
        if let Some(input) = self.guide.held.take() {
            ctx.input_mut(|now| *now = input);
        }
        let time = ctx.input(|i| i.time);
        // The search was opened, then closed, since the step started.
        self.guide.searched |= self.guide.searching && !now.searching;
        self.guide.searching = now.searching;
        let facts = self.guide_facts(now);
        if self.guide.place != facts.place {
            self.guide.place = facts.place;
            self.guide.since = time;
            if self.guide.open.is_none() {
                self.guide.tried = None;
            }
        }
        let toggled = ctx.data_mut(|d| d.remove_temp::<bool>(asked())).is_some();
        let style = now.settings.guides.style;
        let idle = Menu::is_open(ctx)
            || Select::is_open(ctx)
            || topbar::is_open(ctx)
            || now.searching
            || now.busy
            || facts.place == Some(Place::Home) && !self.menu.at_top();
        let may_open = now.settings.guides.open && !idle;
        let mut guide = std::mem::take(&mut self.guide);
        if toggled && guide.open.is_some() {
            guide.finish(ctx);
        } else if let Some(place) = facts.place.filter(|_| toggled) {
            if place == Place::Home {
                self.menu.open();
            }
            guide.start(ctx, place, false, style, &facts);
        } else {
            guide.follow(ctx, &facts, may_open, style);
        }
        if let Some(place) = facts.place
            && !now.searching
            && draw::button(ctx, place, guide.open.is_some())
        {
            ask(ctx);
        }
        guide.show(ctx, &facts);
        ctx.data_mut(|d| d.insert_temp(shown(), guide.open.is_some()));
        let news = News {
            off: std::mem::take(&mut guide.off),
            seen: std::mem::take(&mut guide.changed).then(|| guide.seen.iter().cloned().collect()),
        };
        self.guide = guide;
        if news.off {
            self.settings.host_guides_off();
            self.notices.say(tr("guide.off").into());
        }
        news
    }
}
