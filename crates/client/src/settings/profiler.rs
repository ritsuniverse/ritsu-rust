//! Recordings of the frames, and the comparison of the renderers.
use super::{Host, shortcuts::Command};
use ritsu_contracts::{Action, ProfileAction};
use ritsu_lang::{fill, tr};

pub(super) fn windows(_: &Host) -> bool {
    cfg!(windows)
}
pub(super) fn idle(host: &Host) -> bool {
    host.status.active.is_none() && !host.status.exporting && !host.status.comparing
}

pub(super) fn state(host: &Host) -> String {
    let status = &host.status;
    if status.comparing {
        return tr("set.profiler_state.comparing").into();
    }
    if status.active.is_some() {
        let s = status.seconds;
        let time = format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60);
        return fill("set.profiler_state.active", &[("time", &time)]);
    }
    if status.exporting {
        return tr("set.profiler_state.saving").into();
    }
    if !status.message.is_empty() {
        return status.message.clone();
    }
    let key = Command::Record.binding(&host.now).label();
    fill("set.profiler_state.idle", &[("key", &key)])
}

pub(super) fn compare(host: &mut Host) {
    let selected = host.bench_selected && host.status.map_available;
    host.ask(Action::Profile(ProfileAction::Compare {
        selected,
        recorded: selected && host.bench_recorded && host.status.replay_available,
        repeat: host.bench_repeat,
        gpu: host.gpu,
    }));
}
