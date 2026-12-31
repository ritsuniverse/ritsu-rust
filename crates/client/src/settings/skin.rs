//! The skins of the profile: the list, what can be done with the current one,
//! and the two workshops. These act at once.
use super::{Host, Pane};
use crate::theme::*;
use egui::{Align2, Color32, Id, Rect, Sense, Ui, UiBuilder, pos2, vec2};
use ritsu_contracts::{Action, SkinChoice};
use ritsu_framework::ui::{
    Gradient, Label, Panel, Region,
    drawing::{self, Drawing},
    press_with,
};
use ritsu_lang::{fill, tr};
use std::path::PathBuf;

pub(super) fn active(host: &Host) -> Option<&SkinChoice> {
    host.skins.iter().find(|skin| skin.active)
}

/// Pinned skins first, otherwise in library order.
fn ordered(skins: &[SkinChoice], pinned: bool) -> Vec<&SkinChoice> {
    let mut all: Vec<_> = skins.iter().filter(|s| s.pinned || !pinned).collect();
    all.sort_by_key(|s| !s.pinned);
    all
}

/// Argon, the library, then a skin that is loaded without being in it.
pub(crate) fn names(host: &Host) -> Vec<String> {
    let mut all = vec![tr("set.skin.argon").to_owned()];
    all.extend(ordered(&host.skins, false).into_iter().map(|skin| {
        let lazer = if skin.lazer { " · osu!lazer" } else { "" };
        let pinned = if skin.pinned { " ★" } else { "" };
        format!("{}{lazer}{pinned}", skin.name)
    }));
    if active(host).is_none() && !host.skin.is_empty() {
        all.push(host.skin.clone());
    }
    all
}
pub(crate) fn current(host: &Host) -> usize {
    let mut all = ordered(&host.skins, false).into_iter();
    match all.position(|skin| skin.active) {
        Some(row) => row + 1,
        None if host.skin.is_empty() => 0,
        None => host.skins.len() + 1,
    }
}
/// The file of a row, none for Argon. Nothing for the one that is loaded
/// without being in the library.
pub(crate) fn path(host: &Host, row: usize) -> Option<Option<PathBuf>> {
    let Some(row) = row.checked_sub(1) else {
        return Some(None);
    };
    let all = ordered(&host.skins, false);
    all.get(row).map(|skin| Some(skin.path.clone()))
}
pub(super) fn choose(host: &mut Host, row: usize) {
    if let Some(path) = path(host, row) {
        host.ask(Action::Skin(path));
    }
}
/// Which skin comes after the current one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkinTurn {
    Back,
    Random,
    Next,
}
/// In the order of the settings. None when there is no other one.
pub fn next_skin(skins: &[SkinChoice], pinned: bool, turn: SkinTurn) -> Option<&SkinChoice> {
    let all = ordered(skins, pinned);
    let now = all.iter().position(|skin| skin.active);
    let count = all.len();
    let next = match (turn, now) {
        _ if count == 0 || (count == 1 && now.is_some()) => return None,
        (SkinTurn::Next, now) => now.map_or(0, |at| (at + 1) % count),
        (SkinTurn::Back, now) => now.map_or(count - 1, |at| (at + count - 1) % count),
        (SkinTurn::Random, now) => {
            let time = std::time::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_nanos());
            // The clock moves by hundreds of nanoseconds.
            let any = (time / 100) as usize;
            match now {
                // Any of the others.
                Some(at) => (at + 1 + any % (count - 1)) % count,
                None => any % count,
            }
        }
    };
    Some(all[next])
}
pub(super) fn step(host: &mut Host, forward: bool) {
    let turn = if forward {
        SkinTurn::Next
    } else {
        SkinTurn::Back
    };
    let pinned = host.now.cycle_pinned_skins;
    let next = next_skin(&host.skins, pinned, turn).map(|skin| skin.path.clone());
    if let Some(path) = next {
        host.ask(Action::Skin(Some(path)));
    }
}
pub(super) fn import_file(host: &mut Host) {
    let dialog = rfd::FileDialog::new()
        .set_title(tr("set.skin_import.file"))
        .add_filter("osu! skin", &["osk", "zip"]);
    if let Some(path) = dialog.pick_file() {
        host.ask(Action::Skin(Some(path)));
    }
}
pub(super) fn import_folder(host: &mut Host) {
    let dialog = rfd::FileDialog::new().set_title(tr("set.skin_import.folder"));
    if let Some(path) = dialog.pick_folder() {
        host.ask(Action::Skin(Some(path)));
    }
}
pub(super) fn export(host: &mut Host) {
    let path = active(host).and_then(|skin| export_path(&skin.name));
    if let Some(path) = path {
        host.ask(Action::ExportSkin(path));
    }
}
pub(super) fn question(host: &Host) -> String {
    let name = active(host).map_or("", |skin| &skin.name);
    fill("set.skin_remove.question", &[("name", &name)])
}
/// The removal confirmation follows the current skin.
pub(super) fn follow(host: &mut Host) {
    let now = active(host).map(|skin| (skin.path.clone(), skin.name.clone()));
    if host.skin_of != now {
        host.skin_of = now;
        if host.asking == Some("skin_remove") {
            host.asking = None;
        }
    }
}

/// Two cards: what opens over the game.
pub(super) fn workshops(host: &mut Host, ui: &mut Ui, rect: Rect, u: f32) {
    let ready = host.can_manage && host.status.map_available;
    let said = if ready {
        "set.workshops.skin_note"
    } else if host.can_manage {
        "set.workshops.skin_map"
    } else {
        "set.workshops.skin_menu"
    };
    let half = (rect.width() - 1.2 * u) * 0.5;
    let left = rect.with_max_x(rect.left() + half);
    let right = rect.with_min_x(rect.right() - half);
    // The same icons as in the top bar.
    if card(
        ui,
        ("skin", drawing::BRUSH),
        tr("set.workshops.skin"),
        tr(said),
        left,
        u,
        ready,
    ) {
        host.leave(Action::Workshop);
    }
    let note = tr("set.workshops.interface_note");
    if card(
        ui,
        ("interface", drawing::LAYOUT),
        tr("set.workshops.interface"),
        note,
        right,
        u,
        true,
    ) {
        host.pane = Pane::Interface;
    }
}

fn card(
    ui: &mut Ui,
    (id, icon): (&str, Drawing),
    name: &str,
    note: &str,
    rect: Rect,
    u: f32,
    ready: bool,
) -> bool {
    let id = Id::new(("set-workshop", id));
    let mut place = UiBuilder::new().max_rect(rect);
    if !ready {
        place = place.disabled();
    }
    let ui = &ui.new_child(place);
    let shape = Panel::new(CONTROL).rounded(u);
    let hit = press_with(ui, id, &shape, rect, Sense::click());
    let (from, to) = (
        Color32::from_rgb(68, 58, 120),
        Color32::from_rgb(106, 79, 147),
    );
    let light = |color: Color32| color.lerp_to_gamma(Color32::WHITE, 0.13 * hit.hover);
    let p = ui.painter();
    let shown = rect.shrink2(rect.size() * 0.01 * hit.held);
    shape
        .gradient(Gradient::horizontal(light(from), light(to)))
        .paint(p, Region::new(shown));
    hit.ring(p, shape, shown, u);
    let inner = shown.shrink2(vec2(1.8 * u, 0.));
    let small = Label::new(1.4 * u, TEXT.gamma_multiply(0.85));
    let lines = small.lines(ui.ctx(), note, inner.width());
    let height = 2.9 + lines.len() as f32 * 1.9;
    let mut y = rect.center().y - height * 0.5 * u;
    let line = |y: f32, h: f32| Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), h));
    let title = line(y, 2.7 * u);
    let at = pos2(title.left() + u, title.center().y);
    icon.paint(p, at, 2. * u, TEXT, 0.);
    // The longest names take some of the margin, then get a little smaller.
    let title = title.with_min_x(title.left() + 2.7 * u);
    let title = title.with_max_x(shown.right() - 0.8 * u);
    let wide = Label::new(2. * u, TEXT).bold().measure(ui.ctx(), name).x;
    let fit = ((title.width() - 1.) / wide.max(1.)).min(1.);
    let title = Region::new(title);
    Label::new(2. * u * fit, TEXT)
        .bold()
        .paint(p, title, Align2::LEFT_CENTER, name);
    y += 2.9 * u;
    for text in &lines {
        small.paint(p, Region::new(line(y, 1.9 * u)), Align2::LEFT_CENTER, text);
        y += 1.9 * u;
    }
    hit.clicked
}

fn export_path(name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(ritsu_lang::tr("other.export_skin"))
        .add_filter("osu! skin", &["osk"])
        .set_file_name(file_name(name))
        .save_file()
        .map(with_osk)
}

fn file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let clean = clean.trim().trim_end_matches('.');
    format!("{}.osk", if clean.is_empty() { "skin" } else { clean })
}

fn with_osk(path: PathBuf) -> PathBuf {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("osk"))
    {
        return path;
    }
    // Names such as "skin 1.0" keep their last part.
    let mut path = path.into_os_string();
    path.push(".osk");
    path.into()
}

/// Two compact arrows in the title strip, above the searchable list.
pub(super) fn arrows(host: &mut Host, ui: &Ui, id: Id, strip: Rect, u: f32) {
    use ritsu_framework::ui::kit::{self, Button, Kind};
    let eligible = host
        .skins
        .iter()
        .filter(|s| !host.now.cycle_pinned_skins || s.pinned)
        .any(|s| !s.active);
    for (forward, label, offset, sign) in [
        (false, tr("set.skin_step.back"), 6.6, -1.),
        (true, tr("set.skin_step.next"), 2., 1.),
    ] {
        let center = strip.right_center() - vec2(offset * u, 0.);
        let cell = Rect::from_center_size(center, vec2(4., 3.2) * u);
        let hit = Button::new("", Kind::Normal).enabled(eligible).show(
            ui,
            id.with(("step", forward)),
            cell,
            u,
        );
        let ink = if eligible {
            TEXT
        } else {
            SECONDARY.gamma_multiply(0.5)
        };
        let tip = center + vec2(0.26 * sign, 0.) * u;
        for dy in [-0.56, 0.56] {
            ui.painter()
                .line_segment([tip, center + vec2(-0.3 * sign, dy) * u], (0.2 * u, ink));
        }
        kit::tip(ui, &hit, u, label);
        if hit.clicked {
            step(host, forward);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host() -> Host {
        let skin = |name: &str, pinned, active| SkinChoice {
            path: name.into(),
            name: name.into(),
            active,
            pinned,
            lazer: name == "Bravo",
        };
        Host {
            skin: "Bravo".into(),
            skins: vec![
                skin("Alpha", false, false),
                skin("Beta", true, false),
                skin("Bravo", false, true),
            ],
            ..Default::default()
        }
    }
    fn chosen(host: &mut Host) -> Option<PathBuf> {
        match host.asked.pop_front() {
            Some(Action::Skin(path)) => path,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_list_starts_with_argon_then_the_pinned_skins() {
        let mut host = host();
        let names = names(&host);
        assert_eq!(names[1..], ["Beta ★", "Alpha", "Bravo · osu!lazer"]);
        assert_eq!(current(&host), 3);
        choose(&mut host, 1);
        assert_eq!(chosen(&mut host), Some("Beta".into()));
        choose(&mut host, 0);
        assert_eq!(chosen(&mut host), None);
    }

    #[test]
    fn the_steps_go_round_and_can_keep_to_the_pinned_skins() {
        let mut host = host();
        step(&mut host, true);
        assert_eq!(chosen(&mut host), Some("Beta".into()));
        step(&mut host, false);
        assert_eq!(chosen(&mut host), Some("Alpha".into()));
        host.now.cycle_pinned_skins = true;
        step(&mut host, false);
        assert_eq!(chosen(&mut host), Some("Beta".into()));
    }

    #[test]
    fn a_skin_outside_the_library_is_still_named() {
        let mut host = host();
        host.skins[2].active = false;
        host.skin = "Elsewhere".into();
        assert_eq!(names(&host)[current(&host)], "Elsewhere");
        // Choosing it again changes nothing.
        choose(&mut host, 4);
        assert!(host.asked.is_empty());
    }

    #[test]
    fn exports_use_a_valid_osk_name() {
        assert_eq!(file_name("- a/b: (1.0)"), "- a_b_ (1.0).osk");
        assert_eq!(file_name(" ... "), "skin.osk");
        assert_eq!(with_osk("a 1.0".into()), PathBuf::from("a 1.0.osk"));
        assert_eq!(with_osk("a.OSK".into()), PathBuf::from("a.OSK"));
    }
}
