//! Sound outputs. They are listed by a thread, as a driver may be slow.
use super::Host;
use ritsu_contracts::AudioOutput;
use ritsu_framework::output;
use ritsu_lang::{fill, tr};
use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

#[derive(Default)]
struct Found {
    scanned: Option<Instant>,
    scanning: bool,
    items: Vec<AudioOutput>,
    error: Option<String>,
}

#[derive(Default)]
pub(super) struct Devices(Arc<Mutex<Found>>);

impl Devices {
    fn found(&self) -> MutexGuard<'_, Found> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Called while the list shows.
    pub fn poll(&self) {
        let old = |at: Instant| at.elapsed() >= Duration::from_secs(5);
        if self.found().scanned.is_none_or(old) {
            self.scan();
        }
    }
    pub fn scan(&self) {
        if std::mem::replace(&mut self.found().scanning, true) {
            return;
        }
        let shared = self.0.clone();
        std::thread::spawn(move || {
            let list = output::devices();
            let mut found = shared.lock().unwrap_or_else(PoisonError::into_inner);
            *found = Found {
                scanned: Some(Instant::now()),
                scanning: false,
                error: list.as_ref().err().cloned(),
                items: list.unwrap_or_default(),
            };
        });
    }
}

impl Found {
    fn label(&self, item: &AudioOutput) -> String {
        if !self.items.iter().any(|other| other.id == item.id) {
            return if self.scanned.is_some() && self.error.is_none() {
                fill("set.output.gone", &[("name", &item.name)])
            } else {
                item.name.clone()
            };
        }
        let mut peers = self.items.iter().filter(|other| other.name == item.name);
        let at = peers.position(|other| other.id == item.id).unwrap_or(0);
        if at > 0 || peers.next().is_some() {
            format!("{} ({})", item.name, at + 1)
        } else {
            item.name.clone()
        }
    }
    /// The chosen one stays in the list once it is unplugged.
    fn all(&self, chosen: Option<&AudioOutput>) -> Vec<AudioOutput> {
        let mut all = self.items.clone();
        all.extend(
            chosen
                .filter(|chosen| !self.items.iter().any(|item| item.id == chosen.id))
                .cloned(),
        );
        all
    }
}

pub(super) fn names(host: &Host) -> Vec<String> {
    let found = host.devices.found();
    let mut all = vec![tr("set.output.system").to_owned()];
    let items = found.all(host.now.audio_output.as_ref());
    all.extend(items.iter().map(|item| found.label(item)));
    all
}
pub(super) fn current(host: &Host) -> usize {
    let Some(chosen) = &host.now.audio_output else {
        return 0;
    };
    let items = host.devices.found().all(Some(chosen));
    let at = items.iter().position(|item| item.id == chosen.id);
    at.map_or(0, |at| at + 1)
}
pub(super) fn choose(host: &mut Host, row: usize) {
    let items = host.devices.found().all(host.now.audio_output.as_ref());
    host.now.audio_output = row.checked_sub(1).and_then(|row| items.get(row).cloned());
}
pub(super) fn state(host: &Host) -> String {
    let found = host.devices.found();
    let lost = |chosen: &AudioOutput| !found.items.iter().any(|item| item.id == chosen.id);
    if let Some(error) = &found.error {
        fill("set.output_state.error", &[("error", error)])
    } else if found.scanned.is_some() && found.items.is_empty() {
        tr("set.output_state.empty").into()
    } else if found.scanned.is_some() && host.now.audio_output.as_ref().is_some_and(lost) {
        tr("set.output_state.gone").into()
    } else {
        output::status(&host.ctx).unwrap_or_default()
    }
}
pub(super) fn buffer(frames: u32) -> String {
    match frames {
        0 => tr("set.buffer.driver").into(),
        512 => fill("set.buffer.usual", &[("n", &frames)]),
        frames => fill("set.buffer.frames", &[("n", &frames)]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duplicate_names_and_missing_preference_remain_distinguishable() {
        let device = |id: &str| AudioOutput {
            id: id.into(),
            name: "USB DAC".into(),
        };
        let mut host = Host::default();
        host.now.audio_output = Some(device("c"));
        *host.devices.found() = Found {
            scanned: Some(Instant::now()),
            items: vec![device("a"), device("b")],
            ..Default::default()
        };
        let names = names(&host);
        assert_eq!(names[1..3], ["USB DAC (1)", "USB DAC (2)"]);
        assert!(names[3].starts_with("USB DAC (") && names[3] != "USB DAC (3)");
        assert_eq!(current(&host), 3);
        choose(&mut host, 2);
        assert_eq!(host.now.audio_output, Some(device("b")));
        choose(&mut host, 0);
        assert_eq!(host.now.audio_output, None);
    }
}
