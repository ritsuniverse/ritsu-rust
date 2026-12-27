//! The mod screen in Song Select, and the footer while it is there.
use super::{footer::Module, *};
use crate::mods::{Answer, Facts};
use ritsu_contracts::{picked::Picked, presets::Edit};
use ritsu_framework::ui::spot::{self, Form};
use shortcuts::Command as Cmd;

/// The change of mods, for the program.
pub(crate) fn applied(picked: Picked) -> Action {
    match picked {
        Picked::Standard(config) => Action::ApplyMods(config),
        Picked::Flags { bits, rate, .. } => Action::ModeMods(bits, rate),
    }
}

impl Client {
    pub(crate) fn picked(&self, view: &View<'_>) -> Picked {
        self.mods_of(view.config)
    }
    pub(crate) fn mods_of(&self, config: &ritsu_contracts::profiles::PlayConfig) -> Picked {
        if self.mode.ruleset == Ruleset::Osu {
            return Picked::Standard(config.clone());
        }
        Picked::Flags {
            mode: self.mode.ruleset,
            bits: self.mode.mods,
            rate: self.mode.rate,
            all: self.mode.options,
        }
    }

    /// The mods over the cover, for a set whose Song Select is another one.
    pub(in crate::song_select) fn mods_alone(
        &mut self,
        ctx: &Context,
        view: &View<'_>,
        action: &mut Action,
        covered: bool,
    ) {
        let reached = !covered && !topbar::is_open(ctx);
        crate::page(ctx, |ui| {
            let screen = ui.max_rect();
            let settings = &view.settings.interface;
            backdrop(ui.painter(), screen);
            crate::chips::set_badges(ctx, view.settings.song_select.mod_badges);
            let blur = view.settings.select_blur;
            self.heading
                .draw_selection_cover(ui, screen, blur, true, false);
            shade(ui.painter(), screen);
            if covered {
                crate::arrange::rest(ui);
            }
            let u = geometry::unit(screen);
            let top = topbar::selection_height(ctx, settings.placement(Slot::TopBar));
            let bar = screen.with_min_y(screen.bottom() - 6. * u);
            let area = Rect::from_min_max(
                egui::pos2(screen.left(), screen.top() + top),
                bar.right_top(),
            );
            let back = crate::footer::back_place(screen, u);
            let parts = [Some((bar, u)), Some((back, u))];
            self.modern_mods(ui, view, action, area, u, parts, reached);
        });
    }

    /// The mods in `area`, then the footer and Back where they are. `reached`:
    /// nothing else takes the pointer and the keys.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn modern_mods(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        action: &mut Action,
        area: Rect,
        unit: f32,
        [footer, back]: [Option<(Rect, f32)>; 2],
        reached: bool,
    ) {
        if let Some((bar, _)) = footer {
            let fill = Color32::from_rgb(20, 21, 29);
            ui.painter().rect_filled(bar, 0., fill);
        }
        self.choose_mods(ui, view, action, area, unit, reached);
        let footer = footer.map(|footer| footer.1);
        self.mods_footer(ui, view, action, footer, back, reached);
    }

    fn choose_mods(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        action: &mut Action,
        area: Rect,
        u: f32,
        reached: bool,
    ) {
        let ctx = &ui.ctx().clone();
        if reached && !ctx.wants_keyboard_input() && Cmd::Mods.once(ctx) {
            self.song.mods_open = false;
            return;
        }
        let picked = self.picked(view);
        let map = view.maps.get(view.selected);
        let facts = Facts {
            picked,
            presets: &self.presets,
            book: &self.settings.host.local.book,
            look: &view.settings.song_select,
            insight: self.about.song.insight.as_ref(),
            map: map.map(|map| (view.selected, map)),
        };
        let settings = &view.settings.interface;
        let Answer {
            picked,
            edit,
            say,
            close,
        } = self.mods.show(ui, area, u, settings, &facts);
        if let Some(text) = say {
            self.notices.say(text);
        }
        if close {
            self.song.mods_open = false;
        }
        if let Some(edit) = edit {
            debug_assert!(!matches!(edit, Edit::Import(_) | Edit::Export(..)));
            *action = Action::Preset(edit);
        }
        if let Some(picked) = picked {
            if matches!(action, Action::None) {
                *action = applied(picked);
            } else {
                self.mods.hold(picked);
            }
        }
        self.preset_news();
    }

    /// What became of the last change of the presets.
    fn preset_news(&mut self) {
        if let Some(message) = self.preset_status.take() {
            self.notices.say(message);
        }
    }

    fn mods_footer(
        &mut self,
        ui: &Ui,
        view: &View<'_>,
        action: &mut Action,
        footer: Option<f32>,
        back: Option<(Rect, f32)>,
        reached: bool,
    ) {
        let ctx = ui.ctx();
        let some = !self.picked(view).is_empty();
        let keys = reached && !ctx.wants_keyboard_input();
        let edit = keys && Cmd::EditInterface.pressed(ctx);
        let mut clicked = [false; 3];
        if let Some(u) = footer {
            for (i, module) in [Module::Reset, Module::Done, Module::Edit]
                .into_iter()
                .enumerate()
            {
                let key = match module {
                    Module::Reset => egui::Key::Backspace.name().to_owned(),
                    Module::Done => Cmd::Mods.active(ctx).label(),
                    _ => Cmd::EditInterface.active(ctx).label(),
                };
                let rect = geometry::module(ui.max_rect(), i);
                let enabled = module != Module::Reset || some;
                if module == Module::Done {
                    spot::mark(ctx, "mods.done", draw::slanted(rect), Form::Leaning);
                }
                (clicked[i], _) = module.show(ui, rect, u, &key, [0; 2], enabled);
            }
        }
        let [reset, done, opened] = clicked;
        if reset && matches!(action, Action::None) {
            cue::play(ctx, Cue::Off);
            let mut picked = self.picked(view);
            picked.clear();
            *action = applied(picked);
        }
        if done
            || back.is_some_and(|(area, u)| crate::footer::back(ui, Id::new("song-back"), area, u))
        {
            self.song.mods_open = false;
        }
        if edit || opened {
            self.edit_screen(view.settings, None);
        }
    }
}
