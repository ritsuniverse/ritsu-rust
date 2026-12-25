//! What the chat is doing.
use super::Host;
use ritsu_contracts::twitch::Status;
use ritsu_lang::{count, tr};

impl crate::Client {
    pub fn twitch_status(&mut self, status: Status) {
        self.settings.host.twitch = status;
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
