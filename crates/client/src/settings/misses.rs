//! Temporary: every sound a miss could have. A click plays it and keeps it.
use super::Host;
use egui::{Id, Rect, Ui, vec2};
use ritsu_framework::{
    ui::{
        cue::{self, Cue, Voice},
        kit::{Button, Kind},
    },
    voices::misses,
};

const COLUMNS: usize = 3;
const LINE: f32 = 4.;
const GAP: f32 = 0.6;

pub(super) fn height(_: &Host, _: f32) -> f32 {
    misses::NAMES.len().div_ceil(COLUMNS) as f32 * (LINE + GAP) - GAP
}

pub(super) fn draw(host: &mut Host, ui: &mut Ui, rect: Rect, u: f32) {
    let width = (rect.width() - GAP * u * (COLUMNS - 1) as f32) / COLUMNS as f32;
    for (n, name) in (0_u8..).zip(misses::NAMES) {
        let (row, column) = (usize::from(n) / COLUMNS, usize::from(n) % COLUMNS);
        let at = vec2(
            column as f32 * (width + GAP * u),
            row as f32 * (LINE + GAP) * u,
        );
        let kind = if host.now.miss_sound == n {
            Kind::Primary
        } else {
            Kind::Normal
        };
        let id = Id::new(("set-miss", n));
        let place = Rect::from_min_size(rect.min + at, vec2(width, LINE * u));
        let hit = Button::new(name, kind).show(ui, id, place, u);
        // Only the miss is heard.
        cue::voice(ui.ctx(), id, Voice(Some(Cue::HoverButton), None));
        if hit.clicked {
            host.now.miss_sound = n;
            cue::play(ui.ctx(), Cue::Miss(n));
        }
    }
}
