//! What the chat is doing.
use super::Host;
use ritsu_contracts::twitch::{Request, Status};
use ritsu_lang::{count, tr};

impl crate::Client {
    pub fn twitch_status(&mut self, status: Status) {
        let seen = &self.settings.host.twitch.requests;
        let new = |r: &Request| !seen.iter().any(|old| old.id == r.id);
        let new = self.settings.host.now.twitch.notify && status.requests.iter().any(new);
        let all = status.requests.iter();
        let all = all.map(|r| (r.viewer.clone(), r.title.clone())).collect();
        self.notices.requests(all, new, self.queue_is_open());
        self.settings.host.twitch = status;
    }
    /// Viewers who wait for an answer.
    pub(crate) fn asked(&self) -> usize {
        self.settings.host.twitch.requests.len()
    }
}

pub(super) fn state(host: &Host) -> String {
    let settings = &host.now.twitch;
    if settings.channel.trim().is_empty() {
        return tr("set.twitch_state.channel").into();
    }
    if settings.validate().is_err() {
        return tr("set.twitch_state.wrong").into();
    }
    let waiting = count("set.twitch_state.waiting", host.twitch.requests.len());
    if host.twitch.connection.is_empty() {
        waiting
    } else {
        format!("{} · {waiting}", host.twitch.connection)
    }
}
