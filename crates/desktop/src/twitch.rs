//! Twitch inbox for this session. No chat messages, viewer list or pending
//! requests are stored on disk. A request never starts a download or a play.
mod irc;
mod resolver;
use crate::{queue, App, Audio, Library};
use ritsu_contracts::{
    twitch::{self, Command, Link, Request, Settings, Status},
    QueueAction,
};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

struct Pending {
    id: u64,
    viewer: String,
    link: Link,
    row: Option<usize>,
    resolving: bool,
    sent: bool,
}

#[derive(Default)]
pub(super) struct State {
    chat: Option<irc::Chat>,
    status: &'static str,
    inbox: Vec<Pending>,
    serial: u64,
    recent: HashMap<String, Instant>,
    resolver: Option<resolver::Resolver>,
    revision: Option<u64>,
    rules: Settings,
    dirty: bool,
    /// In the captures: what is on screen is made up, no chat is joined.
    pub(super) staged: bool,
}

impl State {
    fn receive(&mut self, user: String, links: Vec<Link>, now: Instant) {
        let rules = &self.rules;
        if !rules.open || rules.blocks(&user) {
            return;
        }
        self.recent
            .retain(|_, t| now.saturating_duration_since(*t) < Duration::from_secs(1));
        if self.recent.len() >= 256 || self.recent.contains_key(&user) {
            return;
        }
        self.recent.insert(user.clone(), now);
        for link in links {
            if self.inbox.len() >= rules.limit
                || self.inbox.iter().filter(|p| p.viewer == user).count() >= rules.per_viewer
            {
                break;
            }
            if self
                .inbox
                .iter()
                .any(|p| p.link == link || (link.map.is_some() && p.link.map == link.map))
            {
                continue;
            }
            self.serial = self.serial.wrapping_add(1);
            self.inbox.push(Pending {
                id: self.serial,
                viewer: user.clone(),
                link,
                row: None,
                resolving: true,
                sent: false,
            });
            self.dirty = true;
        }
    }

    fn poll(&mut self, rules: &Settings, lib: &Library, revision: u64, queue: &queue::Store) {
        if self.rules != *rules || self.chat.is_none() {
            let enabled = rules.enabled && rules.validate().is_ok();
            let channel = enabled.then(|| rules.login()).flatten();
            if self.chat.as_ref().map(|c| &c.channel) != channel.as_ref() {
                *self = Self {
                    chat: channel.map(irc::Chat::start),
                    serial: self.serial,
                    status: "Connecting",
                    dirty: true,
                    ..Self::default()
                };
            }
            if !enabled {
                return;
            }
        }
        if self.rules != *rules || self.revision != Some(revision) {
            if self.revision != Some(revision) {
                self.resolver = None;
            }
            self.revision = Some(revision);
            self.rules = rules.clone();
            self.inbox.retain(|p| !rules.blocks(&p.viewer));
            for p in &mut self.inbox {
                p.row = None;
                p.resolving = true;
                p.sent = false;
            }
            self.dirty = true;
        }
        while let Some(event) = self.chat.as_ref().and_then(|c| c.events.try_recv().ok()) {
            match event {
                irc::Event::Status(text) => {
                    self.status = text;
                    self.dirty = true;
                }
                irc::Event::Links(user, links, when) => self.receive(user, links, when),
            }
        }
        if self.inbox.is_empty() {
            return;
        }
        let resolver = self
            .resolver
            .get_or_insert_with(|| resolver::Resolver::start(lib));
        for p in &mut self.inbox {
            if !p.sent {
                p.sent = resolver.jobs.try_send((p.id, p.link)).is_ok();
            }
        }
        while let Ok((id, rows)) = resolver.results.try_recv() {
            let Some(i) = self.inbox.iter().position(|p| p.id == id) else {
                continue;
            };
            self.dirty = true;
            if !self.inbox[i].resolving {
                continue;
            }
            if rows.is_empty() {
                self.inbox[i].resolving = false;
            } else if let Some((row, _)) = rows.into_iter().find(|&(row, stars)| {
                rules.allows(stars)
                    && !self.inbox.iter().any(|p| p.row == Some(row))
                    && !queue.contains_row(lib, row)
            }) {
                let p = &mut self.inbox[i];
                p.row = Some(row);
                p.resolving = false;
            } else {
                self.inbox.remove(i);
            }
        }
    }

    fn snapshot(&self, lib: &Library) -> Status {
        let Some(chat) = &self.chat else {
            return Status::default();
        };
        Status {
            state: match self.status {
                "Connected" => twitch::State::Connected,
                "Retrying" => twitch::State::Retrying,
                _ => twitch::State::Connecting,
            },
            connection: format!("{} · #{}", self.status, chat.channel),
            requests: self
                .inbox
                .iter()
                .map(|p| {
                    let (title, link) = match (p.link.map, p.link.set) {
                        (Some(id), _) => (format!("Beatmap #{id}"), format!("b/{id}")),
                        (_, set) => {
                            let id = set.unwrap_or_default();
                            (format!("Set #{id}"), format!("beatmapsets/{id}"))
                        }
                    };
                    Request {
                        id: p.id,
                        viewer: p.viewer.clone(),
                        title,
                        row: p.row.filter(|&row| row < lib.maps.len()),
                        link: format!("https://osu.ppy.sh/{link}"),
                        resolving: p.resolving,
                    }
                })
                .collect(),
        }
    }
}

impl App {
    pub(super) fn poll_twitch(&mut self) {
        if self.twitch.staged || !self.settings.twitch.enabled && self.twitch.chat.is_none() {
            return;
        }
        let revision = self.browser_revision();
        let lib = self.modes.projection.as_ref().unwrap_or(&self.lib);
        self.twitch
            .poll(&self.settings.twitch, lib, revision, &self.queue);
        if std::mem::take(&mut self.twitch.dirty) {
            self.ui.twitch_status(self.twitch.snapshot(lib));
        }
    }
    pub(super) fn twitch_command(&mut self, cmd: Command, audio: &mut Audio) -> Result<(), String> {
        let id = match cmd {
            Command::Accept(i) | Command::Dismiss(i) | Command::Search(i) => i,
            Command::Open(_) | Command::Enable(_) => {
                let mut settings = self.settings.clone();
                match cmd {
                    Command::Enable(on) => settings.twitch.enabled = on,
                    Command::Open(open) => settings.twitch.open = open,
                    _ => {}
                }
                settings.twitch.validate()?;
                crate::settings::save(&self.lib.dir, &self.settings, &settings)?;
                self.settings = settings;
                return Ok(());
            }
        };
        let Some(i) = self.twitch.inbox.iter().position(|p| p.id == id) else {
            return Ok(());
        };
        let p = &self.twitch.inbox[i];
        match cmd {
            Command::Accept(_) => {
                if self.twitch.revision != Some(self.browser_revision()) || self.link.busy() {
                    return Ok(());
                }
                let row = p.row.ok_or("Request not installed")?;
                if !self.queue.contains_row(self.browser_library(), row) {
                    let viewer = p.viewer.clone();
                    self.queue_command(QueueAction::AddMany(vec![row]), audio)?;
                    let lib = self.modes.projection.as_ref().unwrap_or(&self.lib);
                    self.queue.credit(lib, row, viewer);
                }
            }
            Command::Search(_) => {
                if let Some(id) = p.link.set.or(p.link.map) {
                    self.ui.open_catalogue_search(id.to_string());
                }
                return Ok(());
            }
            Command::Dismiss(_) | Command::Open(_) | Command::Enable(_) => {}
        }
        self.twitch.inbox.remove(i);
        self.twitch.dirty = true;
        Ok(())
    }
}

#[test]
fn a_click_closes_the_queue_to_the_chat_and_is_remembered() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(dir.path().to_owned(), None).unwrap();
    let mut audio = Audio::default();
    assert!(app.settings.twitch.open);
    app.twitch_command(Command::Open(false), &mut audio)
        .unwrap();
    assert!(!app.settings.twitch.open);
    let again = App::new(dir.path().to_owned(), None).unwrap();
    assert!(!again.settings.twitch.open);
}

#[test]
fn the_chat_is_switched_on_only_with_a_channel() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App::new(dir.path().to_owned(), None).unwrap();
    let mut audio = Audio::default();
    let enable = Command::Enable;
    assert!(app.twitch_command(enable(true), &mut audio).is_err());
    assert!(!app.settings.twitch.enabled);
    app.settings.twitch.channel = "some_channel".into();
    app.twitch_command(enable(true), &mut audio).unwrap();
    assert!(app.settings.twitch.enabled);
    let again = App::new(dir.path().to_owned(), None).unwrap();
    assert!(again.settings.twitch.enabled);
    app.twitch_command(enable(false), &mut audio).unwrap();
    assert!(!app.settings.twitch.enabled);
}

#[test]
fn limits_and_blocks_are_applied_before_local_resolution() {
    let mut state = State::default();
    state.rules.per_viewer = 2;
    state.rules.limit = 3;
    state.rules.blocked = "Alice".into();
    let t = Instant::now();
    let map = |i| Link {
        map: Some(i),
        set: None,
    };
    state.receive("alice".into(), vec![map(1)], t);
    state.receive("b".into(), vec![map(2), map(2)], t);
    state.receive("b".into(), vec![map(3)], t);
    assert_eq!(state.inbox.len(), 1);
    state.receive("b".into(), vec![map(3), map(4)], t + Duration::from_secs(2));
    state.receive(
        "c".into(),
        vec![map(2), map(5), map(6)],
        t + Duration::from_secs(2),
    );
    assert_eq!(
        state.inbox.iter().map(|p| p.link).collect::<Vec<_>>(),
        [map(2), map(3), map(5)]
    );
}
