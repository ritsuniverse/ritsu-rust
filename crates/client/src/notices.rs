//! What happened while the player did something else: the list behind the bell
//! and the cards that pass in the corner.
mod draw;
#[cfg(test)]
mod tests;

use ritsu_contracts::{catalogue::Download, profiles::advice::Advice};
use ritsu_framework::ui::cue::Cue;
use std::{collections::VecDeque, time::Instant};

/// Texts are written when they are drawn, so they follow the language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum About {
    Message(String),
    Update(String),
    Reload,
    Problem(String),
    /// A screen was given up, and the details are in a file.
    Crash,
    /// New in the library: mark and title of each set.
    Ready {
        sets: Vec<(String, String)>,
        downloaded: bool,
        /// The collection they were put in.
        into: Option<String>,
    },
    Failed {
        sets: Vec<Download>,
        reason: String,
    },
    /// The volume is too low to hear the music.
    Silence,
    /// The last plays were regularly early or late.
    Offset(Advice),
    /// Viewers of the stream wait: who, and for which beatmap.
    Requests(Vec<(String, String)>),
}

pub(crate) struct Notice {
    pub id: u64,
    pub about: About,
    pub at: Instant,
    pub new: bool,
    pub progress: Option<f32>,
}

impl Notice {
    /// It waits for an answer of the player.
    pub fn todo(&self) -> bool {
        matches!(
            self.about,
            About::Failed { .. }
                | About::Offset(_)
                | About::Requests(_)
                | About::Update(_)
                | About::Reload
                | About::Crash
        )
    }
}

/// What the button of a card does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Follow {
    Play(String),
    Show(String),
    Retry(Vec<Download>),
    Volume,
    Offset(i32),
    Queue,
    Folder,
    RestartUpdate,
    Reload,
}

/// A download on its way. Without a part done, it waits for its turn.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Running {
    pub id: u64,
    pub title: String,
    pub done: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Card {
    Notice(u64),
    /// Gone when it leaves the corner.
    Said(String),
}

struct Toast {
    card: Card,
    age: f32,
    /// Seconds before it leaves.
    left: f32,
    leaving: bool,
}

const SHORT: f32 = 5.;
const LONG: f32 = 12.;
/// How long a card takes to slide away.
const OUT: f32 = 0.3;
const KEPT: usize = 50;
const SHOWN: usize = 3;

#[derive(Default)]
pub(crate) struct Notices {
    list: Vec<Notice>,
    announced_update: Option<String>,
    pub(crate) restart_update: bool,
    pub(crate) reload_requested: bool,
    toasts: Vec<Toast>,
    /// Came during a play.
    late: VecDeque<Card>,
    held: bool,
    /// When the late ones may show, a moment after the play.
    release: Option<f64>,
    last: Option<f64>,
    hovered: Option<Card>,
    next: u64,
    /// What the newest card says, once.
    cue: Option<Cue>,
}

impl Notices {
    pub(crate) fn update_ready(&mut self, version: &str, remind: bool) {
        if remind || self.announced_update.as_deref() != Some(version) {
            self.announced_update = Some(version.into());
            self.add(About::Update(version.into()), false);
        }
    }
    fn trim_history(&mut self) {
        if self.list.len() >= KEPT
            && let Some(i) = self.list.iter().rposition(|n| n.progress.is_none())
        {
            self.remove(self.list[i].id);
        }
    }
    fn begin(&mut self, title: String) -> u64 {
        self.next += 1;
        let id = self.next;
        self.trim_history();
        self.list.insert(
            0,
            Notice {
                id,
                about: About::Message(title),
                at: Instant::now(),
                new: true,
                progress: Some(0.),
            },
        );
        self.show(Card::Notice(id));
        id
    }
    fn progress(&mut self, id: u64, title: String, fraction: f32) {
        if let Some(n) = self
            .list
            .iter_mut()
            .find(|n| n.id == id && n.progress.is_some())
        {
            n.about = About::Message(title);
            n.progress = Some(fraction.clamp(0., 1.));
        }
    }
    fn finish(&mut self, id: u64, result: Result<String, String>) {
        let Some(i) = self
            .list
            .iter()
            .position(|n| n.id == id && n.progress.is_some())
        else {
            return;
        };
        let mut n = self.list.remove(i);
        n.progress = None;
        n.at = Instant::now();
        n.about = match result {
            Ok(title) => About::Message(title),
            Err(error) => About::Problem(ritsu_lang::said(&error)),
        };
        self.list.insert(0, n);
        // Keep the existing toast, including its dismissal state and animation.
        if let Some(t) = self
            .toasts
            .iter_mut()
            .find(|t| t.card == Card::Notice(id) && !t.leaving)
        {
            t.left = SHORT;
        }
    }
    pub fn add(&mut self, mut about: About, quiet: bool) {
        if matches!(&about, About::Message(text) | About::Problem(text) if text.trim().is_empty()) {
            return;
        }
        if let About::Message(text) | About::Problem(text) = &mut about {
            *text = ritsu_lang::said(text);
        }
        // The same news again takes the place of the old one.
        if let Some(at) = self.list.iter().position(|old| replaces(&about, old)) {
            let old = self.list.remove(at);
            about = join(old.about, about);
            self.forget(old.id);
        }
        self.next += 1;
        let id = self.next;
        self.trim_history();
        let notice = Notice {
            id,
            about,
            at: Instant::now(),
            new: !quiet,
            progress: None,
        };
        self.list.insert(0, notice);
        if !quiet {
            self.show(Card::Notice(id));
        }
    }
    /// Only passes in the corner.
    pub fn say(&mut self, text: String) {
        let text = ritsu_lang::said(&text);
        self.toasts.retain(|t| !matches!(t.card, Card::Said(_)));
        self.show(Card::Said(text));
    }
    fn show(&mut self, card: Card) {
        if self.held {
            self.late.push_back(card);
            if self.late.len() > SHOWN {
                self.late.pop_front();
            }
            return;
        }
        let about = match card {
            Card::Notice(id) => self.list.iter().find(|n| n.id == id),
            Card::Said(_) => None,
        };
        self.cue = Some(match about.map(|n| &n.about) {
            None => Cue::Toast,
            Some(About::Message(_) | About::Silence | About::Offset(_) | About::Requests(_)) => {
                Cue::Notice
            }
            Some(About::Ready { .. } | About::Update(_) | About::Reload) => Cue::Done,
            Some(About::Problem(_) | About::Failed { .. } | About::Crash) => Cue::Problem,
        });
        let todo = about.is_some_and(Notice::todo);
        self.toasts.insert(
            0,
            Toast {
                card,
                age: 0.,
                left: if todo { LONG } else { SHORT },
                leaving: false,
            },
        );
        for toast in self.toasts.iter_mut().skip(SHOWN) {
            toast.leave();
        }
    }
    fn forget(&mut self, id: u64) {
        let gone = Card::Notice(id);
        self.toasts.retain(|t| t.card != gone);
        self.late.retain(|card| *card != gone);
    }
    pub fn list(&self) -> &[Notice] {
        &self.list
    }
    pub fn unread(&self) -> usize {
        self.list.iter().filter(|n| n.new).count()
    }
    pub fn read(&mut self) {
        for notice in &mut self.list {
            notice.new = false;
        }
    }
    /// What waits for an answer stays.
    pub fn clear(&mut self) {
        let gone: Vec<_> = self
            .list
            .iter()
            .filter(|n| !n.todo() && n.progress.is_none())
            .map(|n| n.id)
            .collect();
        for id in gone {
            self.remove(id);
        }
    }
    /// Out of the corner, and seen.
    fn put_away(&mut self, card: &Card) {
        if let Card::Notice(id) = card
            && let Some(notice) = self.list.iter_mut().find(|n| n.id == *id)
        {
            notice.new = false;
        }
        for toast in self.toasts.iter_mut().filter(|t| t.card == *card) {
            toast.leave();
        }
    }
    /// Removes it and says what its button asked for.
    pub fn follow(&mut self, id: u64) -> Option<Follow> {
        let follow = follow(&self.list.iter().find(|n| n.id == id)?.about);
        self.remove(id);
        follow
    }
    pub fn remove(&mut self, id: u64) {
        self.forget(id);
        self.list.retain(|n| n.id != id);
    }
    /// Once a frame. `held` during a play, `open` while the list is shown.
    pub fn update(&mut self, now: f64, held: bool, open: bool) {
        // Another screen may have hidden the corner for a while.
        let step = (now - self.last.replace(now).unwrap_or(now)).clamp(0., 1.5) as f32;
        if held {
            if !self.held {
                // Those on screen come back after the play.
                let shown = self.toasts.drain(..).rev().filter(|t| !t.leaving);
                self.late.extend(shown.map(|t| t.card));
            }
            self.held = true;
            self.release = None;
            return;
        }
        if self.held {
            let due = *self.release.get_or_insert(now + 0.6);
            if now < due && !open {
                return;
            }
            self.held = false;
            self.release = None;
            for card in std::mem::take(&mut self.late) {
                self.show(card);
            }
        }
        if open {
            self.toasts.clear();
            return;
        }
        for toast in &mut self.toasts {
            let hovered = self.hovered.as_ref() == Some(&toast.card);
            toast.age += step;
            let active = matches!(toast.card,Card::Notice(id) if self.list.iter().any(|n|n.id==id && n.progress.is_some()));
            if toast.leaving || (!hovered && !active) {
                toast.left -= step;
            }
            if toast.left <= 0. && !toast.leaving {
                toast.leave();
            }
        }
        self.toasts.retain(|t| !t.leaving || t.left > 0.);
    }
    /// The offset in use. The advice leaves once it is followed, here or in
    /// the settings.
    pub fn offset_is(&mut self, now: i32) {
        let done = |n: &&Notice| matches!(n.about, About::Offset(a) if a.offset == now);
        if let Some(id) = self.list.iter().find(done).map(|n| n.id) {
            self.remove(id);
        }
    }
    /// The requests that wait now. `new` when one just came, `quiet` when the
    /// player already sees them.
    pub fn requests(&mut self, all: Vec<(String, String)>, new: bool, quiet: bool) {
        let old = |n: &Notice| matches!(n.about, About::Requests(_));
        if new && !all.is_empty() {
            self.add(About::Requests(all), quiet);
            return;
        }
        let Some(at) = self.list.iter().position(old) else {
            return;
        };
        if all.is_empty() {
            self.remove(self.list[at].id);
        } else {
            // One was answered, or its title is known now.
            self.list[at].about = About::Requests(all);
            self.list[at].new &= !quiet;
        }
    }
    /// The pointer is on a card of the corner.
    pub fn over(&self) -> bool {
        self.hovered.is_some()
    }
    /// Seconds before something changes by itself in the corner.
    pub fn pause(&self, now: f64) -> Option<f32> {
        let release = self.release.map(|due| (due - now) as f32);
        let leave = self.toasts.iter().map(|t| t.left);
        leave.chain(release).reduce(f32::min).map(|t| t.max(0.))
    }
}

impl Toast {
    fn leave(&mut self) {
        if !self.leaving {
            self.leaving = true;
            self.left = OUT;
        }
    }
}

impl crate::Client {
    /// Keep a single card for a background operation, even when titles coincide.
    pub fn begin_progress(&mut self, title: String) -> u64 {
        self.notices.begin(title)
    }
    pub fn update_progress(&mut self, id: u64, title: String, fraction: f32) {
        self.notices.progress(id, title, fraction)
    }
    pub fn finish_progress(&mut self, id: u64, result: Result<String, String>) {
        self.notices.finish(id, result)
    }
}
fn replaces(new: &About, old: &Notice) -> bool {
    if old.progress.is_some() {
        return false;
    }
    match (new, &old.about) {
        (About::Ready { downloaded: a, .. }, About::Ready { downloaded: b, .. }) => {
            a == b && old.new
        }
        (About::Failed { .. }, About::Failed { .. }) => true,
        (About::Update(_), About::Update(_)) => true,
        (About::Offset(_), About::Offset(_)) => true,
        (About::Requests(_), About::Requests(_)) => true,
        (new, old) => new == old,
    }
}
/// Both lists in one notice, the older first.
fn join(old: About, new: About) -> About {
    match (old, new) {
        (
            About::Ready {
                mut sets,
                into: before,
                ..
            },
            About::Ready {
                sets: more,
                downloaded,
                into,
            },
        ) => {
            sets.retain(|set| !more.contains(set));
            sets.extend(more);
            About::Ready {
                sets,
                downloaded,
                into: into.filter(|name| before.as_ref() == Some(name)),
            }
        }
        (About::Failed { mut sets, .. }, About::Failed { sets: more, reason }) => {
            sets.retain(|set| more.iter().all(|new| new.id != set.id));
            sets.extend(more);
            About::Failed { sets, reason }
        }
        (_, new) => new,
    }
}

/// With its sign, and a true minus.
pub(crate) fn signed(ms: i32) -> String {
    match ms {
        ..0 => format!("\u{2212}{}", ms.unsigned_abs()),
        0 => "0".into(),
        _ => format!("+{ms}"),
    }
}

pub(crate) fn follow(about: &About) -> Option<Follow> {
    match about {
        About::Message(_) | About::Problem(_) => None,
        About::Ready { sets, .. } => {
            let (first, _) = sets.first()?;
            Some(if sets.len() == 1 {
                Follow::Play(first.clone())
            } else {
                Follow::Show(first.clone())
            })
        }
        About::Failed { sets, .. } => Some(Follow::Retry(sets.clone())),
        About::Update(_) => Some(Follow::RestartUpdate),
        About::Reload => Some(Follow::Reload),
        About::Silence => Some(Follow::Volume),
        About::Crash => Some(Follow::Folder),
        About::Requests(_) => Some(Follow::Queue),
        About::Offset(advice) => Some(Follow::Offset(advice.offset)),
    }
}
