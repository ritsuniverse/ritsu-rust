//! Song Select menu preferences, adapted from RitsuMenuOrdering (MIT).
use super::*;
use crate::theme::*;
use egui::{Align2, Rect, Sense, Ui, pos2, vec2};
use ritsu_framework::ui::{
    Grid, Label, Panel, Region, drawing,
    kit::{self, Choice, Scroll},
    press_with,
};
use std::collections::{BTreeMap, BTreeSet};

impl Client {
    pub fn mode_preset_file(export: bool) -> Option<std::path::PathBuf> {
        let dialog = rfd::FileDialog::new().add_filter("Ritsu mode presets", &["json"]);
        if export {
            dialog.set_file_name("ritsu-mode-presets.json").save_file()
        } else {
            dialog.pick_file()
        }
    }
    pub fn mode_replay_folder() -> Option<std::path::PathBuf> {
        rfd::FileDialog::new()
            .set_title(ritsu_lang::tr("other.pick_replays"))
            .pick_folder()
    }

    pub fn session_mode_label(
        ruleset: ritsu_contracts::profiles::Ruleset,
        mods: u32,
        options: &'static [(u32, &'static str)],
    ) -> String {
        let mode = mode_select::ModeSelect {
            ruleset,
            mods,
            rate: 1.,
            options,
        };
        let label = if mods == 0 {
            ritsu_lang::tr("results.no_mods").into()
        } else {
            mode.label()
        };
        format!("{} · {label}", mode.name())
    }

    pub fn session_mode_filters(&self) -> (Option<bool>, Option<u8>) {
        let mut filter = self.search_index.mode_filter;
        filter.sync(&self.mode);
        (filter.converted, filter.keys)
    }

    pub fn prepare_mode_filters(
        ruleset: ritsu_contracts::profiles::Ruleset,
        mods: u32,
        converted: Option<bool>,
        keys: Option<u8>,
    ) -> Result<impl FnOnce(&mut Self), String> {
        use ritsu_contracts::profiles::Ruleset;
        let mut filter = mode_select::ModeFilter::default();
        filter.sync(&mode_select::ModeSelect {
            ruleset,
            mods,
            rate: 1.,
            options: &[],
        });
        if (converted.is_some() && (ruleset == Ruleset::Osu || filter.conversions_only))
            || keys.is_some_and(|k| ruleset != Ruleset::Mania || !(1..=18).contains(&k))
        {
            return Err("Invalid difficulty filters for this mode.".into());
        }
        filter.converted = converted;
        filter.keys = keys;
        Ok(move |client: &mut Self| client.search_index.mode_filter = filter)
    }

    pub fn commands_available(&self, ctx: &Context) -> bool {
        !self.settings_open()
            && !self.profile_open()
            && self.scores.open.is_none()
            && self.skills.is_none()
            && !self.song.modal()
            && !self.data_source.open
            && !self.menu.confirming_exit()
            && !topbar::is_open(ctx)
    }
    pub fn command_book(&self) -> &ritsu_contracts::profiles::Book {
        &self.settings.host.local.book
    }

    pub fn command_import(&self) -> Option<Action> {
        rfd::FileDialog::new()
            .set_title(ritsu_lang::tr("other.import_json"))
            .pick_folder()
            .map(|path| Action::Local(ritsu_contracts::LocalAction::ImportReplays(path)))
    }
}

#[derive(Default, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
enum Mode {
    #[default]
    Manual,
    Alphabetical,
    MostUsed,
}

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(crate) struct MenuOrder {
    mode: Mode,
    pinned: BTreeSet<String>,
    uses: BTreeMap<String, u64>,
    manual: Vec<String>,
}

impl MenuOrder {
    /// The entries as the player ordered them.
    pub(crate) fn arrange<T: Copy + serde::Serialize>(&self, options: &mut Vec<(T, String)>) {
        let mut rows: Vec<_> = options
            .iter()
            .enumerate()
            .map(|(i, (v, name))| {
                let key = serde_json::to_string(v).unwrap_or_default();
                (key, name.as_str(), i)
            })
            .collect();
        self.sorted(&mut rows);
        let order: Vec<_> = rows.into_iter().map(|row| row.2).collect();
        *options = order.into_iter().map(|i| options[i].clone()).collect();
    }
    pub(crate) fn used<T: serde::Serialize>(&mut self, value: &T) {
        let key = serde_json::to_string(value).unwrap_or_default();
        let count = self.uses.entry(key).or_default();
        *count = count.saturating_add(1);
    }
    fn sorted(&self, rows: &mut [(String, &str, usize)]) {
        let ranks: BTreeMap<_, _> = self
            .manual
            .iter()
            .enumerate()
            .map(|(i, k)| (k, i))
            .collect();
        rows.sort_by(|(a, label, _), (b, other, _)| {
            self.pinned
                .contains(b)
                .cmp(&self.pinned.contains(a))
                .then_with(|| match self.mode {
                    Mode::Manual => ranks
                        .get(a)
                        .copied()
                        .unwrap_or(usize::MAX)
                        .cmp(&ranks.get(b).copied().unwrap_or(usize::MAX)),
                    Mode::Alphabetical => label.to_lowercase().cmp(&other.to_lowercase()),
                    Mode::MostUsed => self.uses.get(b).cmp(&self.uses.get(a)),
                })
        });
    }
    /// The entries, to choose one and to put them in order. Takes its place in
    /// `ui`, as wide as it is.
    pub(crate) fn show<T: Copy + PartialEq + serde::Serialize>(
        &mut self,
        ui: &mut Ui,
        value: &mut T,
        options: &[(T, &str)],
    ) -> bool {
        let u = Grid::new(ui.ctx().screen_rect()).unit;
        let mut changed = false;
        let mut rows: Vec<_> = options
            .iter()
            .enumerate()
            .map(|(i, (v, name))| (serde_json::to_string(v).unwrap_or_default(), *name, i))
            .collect();
        self.sorted(&mut rows);

        let width = ui.available_width().max(MENU * u);
        let list = (rows.len() as f32 * ROW).min(12.5 * ROW) * u;
        let small = Label::new(1.25 * u, SECONDARY);
        let note = if self.mode == Mode::Manual {
            ritsu_lang::tr("classic.order_drag")
        } else {
            ritsu_lang::tr("classic.order_star")
        };
        let notes = small.lines(ui.ctx(), note, width - 0.8 * u);
        let head = (HEAD + NOTE * notes.len() as f32) * u;
        let (_, all) = ui.allocate_space(vec2(width, list + head));
        let id = ui.id().with("order");
        let modes = [Mode::Manual, Mode::Alphabetical, Mode::MostUsed];
        let names = [
            ritsu_lang::tr("classic.manual"),
            "A–Z",
            ritsu_lang::tr("classic.most_used"),
        ];
        let mut at = modes.iter().position(|m| *m == self.mode).unwrap_or(0);
        let head = all.with_max_y(all.top() + 3.4 * u);
        if Choice::new(&names).show(ui, id, head, u, &mut at) {
            self.mode = modes[at];
            changed = true;
        }
        for (n, line) in notes.iter().enumerate() {
            let y = head.bottom() + (1.5 + NOTE * n as f32) * u;
            let at = pos2(head.left() + 0.4 * u, y);
            small.at(ui.painter(), at, Align2::LEFT_CENTER, line);
        }

        let view = all.with_min_y(all.bottom() - list);
        let content = rows.len() as f32 * ROW * u;
        let bar = if content > view.height() + 0.5 {
            1.2 * u
        } else {
            0.
        };
        let place = id.with("scroll");
        let mut scroll = Scroll::load(ui, place);
        scroll.update(ui, place, view, content, u);
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(view));
        inside.set_clip_rect(view.intersect(ui.clip_rect()));
        let mut moved = None;
        for (n, (key, name, i)) in rows.iter().enumerate() {
            let top = view.top() + n as f32 * ROW * u - scroll.offset();
            let rect = Rect::from_min_size(
                pos2(view.left(), top),
                vec2(view.width() - bar, (ROW - 0.3) * u),
            );
            let row = Row {
                id: id.with(key),
                name,
                pinned: self.pinned.contains(key),
                chosen: options[*i].0 == *value,
                moves: self.mode == Mode::Manual,
            };
            match row.show(&inside, rect, u) {
                Some(Did::Star) => {
                    if !self.pinned.remove(key) {
                        self.pinned.insert(key.clone());
                    }
                    changed = true;
                }
                Some(Did::Choose) => {
                    *value = options[*i].0;
                    self.used(value);
                    changed = true;
                    ui.memory_mut(|m| m.close_popup());
                }
                // How many rows away the pointer is now.
                Some(Did::Move(by)) => {
                    let last = rows.len() as i32 - 1;
                    moved = Some((n, (n as i32 + by).clamp(0, last) as usize));
                }
                None => {}
            }
        }
        scroll.save(ui, place);
        if let Some((from, to)) = moved
            && from != to
            && self.pinned.contains(&rows[from].0) == self.pinned.contains(&rows[to].0)
        {
            self.manual = rows.iter().map(|row| row.0.clone()).collect();
            let key = self.manual.remove(from);
            self.manual.insert(to, key);
            changed = true;
            ui.ctx().request_repaint();
        }
        changed
    }
}

/// In units: the narrowest menu, a row, what is above the rows, and each line of
/// the note there.
const MENU: f32 = 30.;
const ROW: f32 = 3.5;
const HEAD: f32 = 4.9;
const NOTE: f32 = 1.7;

enum Did {
    Choose,
    Star,
    Move(i32),
}

/// One entry of the menu that orders a list.
struct Row<'a> {
    id: egui::Id,
    name: &'a str,
    pinned: bool,
    chosen: bool,
    moves: bool,
}

impl Row<'_> {
    fn show(self, ui: &Ui, rect: Rect, u: f32) -> Option<Did> {
        let p = ui.painter();
        let shape = Panel::new(CONTROL).rounded(0.7 * u);
        let hit = press_with(ui, self.id, &shape, rect, Sense::click());
        let fill = if self.chosen {
            PINK.gamma_multiply(0.16)
        } else {
            CONTROL.gamma_multiply(hit.hover)
        };
        Panel::new(fill)
            .rounded(0.7 * u)
            .paint(p, Region::new(rect));
        hit.ring(p, shape, rect, u);
        // A right click keeps it at the top too, like its star.
        let mut did = if hit.clicked {
            Some(Did::Choose)
        } else {
            hit.secondary.then_some(Did::Star)
        };

        let part = |x: f32| Rect::from_center_size(pos2(x, rect.center().y), vec2(3., 3.) * u);
        let round = Panel::new(HOVER).rounded(0.7 * u);
        let star = part(rect.left() + 2. * u);
        let on = press_with(ui, self.id.with("star"), &round, star, Sense::click());
        let ink = if self.pinned {
            GOLD
        } else {
            SECONDARY.gamma_multiply(0.45 + 0.55 * on.hover)
        };
        drawing::STAR.paint(p, star.center(), 1.7 * u, ink, 0.);
        on.ring(p, round, star, u);
        let tip = if self.pinned {
            ritsu_lang::tr("classic.unpin")
        } else {
            ritsu_lang::tr("classic.pin")
        };
        kit::tip(ui, &on, u, tip);
        if on.clicked {
            did = Some(Did::Star);
        }

        let mut right = rect.right() - u;
        if self.moves {
            let grip = part(rect.right() - 2. * u);
            right = grip.left();
            did = self.grip(ui, grip, rect, u).or(did);
        }
        let ink = if self.chosen { PINK } else { TEXT };
        let label = Label::new(1.65 * u, ink);
        let label = if self.chosen { label.bold() } else { label };
        let cell = rect.with_min_x(rect.left() + 4.2 * u).with_max_x(right);
        label.paint(p, Region::new(cell), Align2::LEFT_CENTER, self.name);
        did
    }

    /// Pulled with the pointer, or moved with the arrows once it has the focus.
    fn grip(&self, ui: &Ui, grip: Rect, rect: Rect, u: f32) -> Option<Did> {
        let id = self.id.with("grip");
        let sense = Sense::click_and_drag();
        let round = Panel::new(HOVER).rounded(0.7 * u);
        let hit = press_with(ui, id, &round, grip, sense);
        let held = hit.response.dragged();
        let ink = if held {
            PINK
        } else {
            SECONDARY.lerp_to_gamma(TEXT, hit.hover)
        };
        let p = ui.painter();
        drawing::GRIP.paint(p, grip.center(), 1.7 * u, ink, 0.);
        hit.ring(p, round, grip, u);
        kit::tip(ui, &hit, u, ritsu_lang::tr("classic.move"));
        if held {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
            let y = hit.response.interact_pointer_pos()?.y;
            let by = ((y - rect.center().y) / (ROW * u)).round() as i32;
            return (by != 0).then_some(Did::Move(by));
        }
        if hit.response.has_focus() {
            let arrows = egui::EventFilter {
                vertical_arrows: true,
                ..Default::default()
            };
            ui.memory_mut(|m| m.set_focus_lock_filter(id, arrows));
            let pressed = |key| ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
            if pressed(egui::Key::ArrowUp) {
                return Some(Did::Move(-1));
            }
            if pressed(egui::Key::ArrowDown) {
                return Some(Did::Move(1));
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing of the menu is cut, as wide as the narrowest list opens it.
    #[test]
    fn the_menu_that_orders_a_list_says_everything_in_every_language() {
        let mut cut = vec![];
        for (code, _) in ritsu_lang::all() {
            for mode in [Mode::Manual, Mode::MostUsed] {
                ritsu_lang::with(code, || {
                    let ctx = Context::default();
                    let input = egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(1920., 1080.))),
                        ..Default::default()
                    };
                    let mut menu = MenuOrder {
                        mode,
                        ..Default::default()
                    };
                    ritsu_framework::ui::painted(&ctx);
                    let _ = ctx.run(input, |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            let rect = Rect::from_min_size(pos2(0., 0.), vec2(300., 400.));
                            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect));
                            menu.show(&mut ui, &mut 1, &[(1, "BPM"), (2, "Score")]);
                        });
                    });
                    for text in ritsu_framework::ui::painted(&ctx) {
                        if text.cut {
                            cut.push(format!("{code} {}", text.text));
                        }
                    }
                });
            }
        }
        cut.sort();
        cut.dedup();
        assert!(cut.is_empty(), "{cut:#?}");
    }

    #[test]
    fn pins_override_manual_alpha_and_frequency() {
        let mut menu = MenuOrder::default();
        menu.pinned.insert("b".into());
        menu.manual = vec!["c".into(), "a".into()];
        menu.uses.insert("c".into(), 3);
        let mut rows = [
            ("a".into(), "A", 0),
            ("b".into(), "B", 1),
            ("c".into(), "C", 2),
        ];
        for (mode, order) in [
            (Mode::Manual, [1, 2, 0]),
            (Mode::Alphabetical, [1, 0, 2]),
            (Mode::MostUsed, [1, 2, 0]),
        ] {
            menu.mode = mode;
            menu.sorted(&mut rows);
            assert_eq!(rows.each_ref().map(|r| r.2), order);
        }
    }
}
