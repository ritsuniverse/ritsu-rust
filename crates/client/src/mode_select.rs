//! Mode-specific controls for the shared Song Select.
use crate::{controls, theme::*};
use egui::{Context, Rect, RichText, Ui, vec2};
use ritsu_contracts::{Action, MapInfo, profiles::Ruleset};

pub(crate) struct ModeSelect {
    pub(crate) ruleset: Ruleset,
    pub(crate) mods: u32,
    /// Speed of these mods.
    pub(crate) rate: f64,
    pub(crate) options: &'static [(u32, &'static str)],
}
impl Default for ModeSelect {
    fn default() -> Self {
        Self {
            ruleset: Ruleset::Osu,
            mods: 0,
            rate: 1.,
            options: &[],
        }
    }
}

// Kept outside saved searches. A projected map index only belongs to one mode.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ModeFilter {
    mode: Option<Ruleset>,
    pub(crate) converted: Option<bool>,
    pub(crate) keys: Option<u8>,
    pub(crate) conversions_only: bool,
    hide_by_default: bool,
}
impl ModeFilter {
    pub(crate) fn sync(&mut self, mode: &ModeSelect) {
        let next = (mode.ruleset != Ruleset::Osu).then_some(mode.ruleset);
        if self.mode != next {
            *self = Self {
                mode: next,
                ..Self::default()
            };
        }
        let restricted = mode.conversions_only();
        if self.conversions_only != restricted {
            self.clear();
            self.conversions_only = restricted;
        }
    }
    pub(crate) fn apply_default(&mut self, show: bool) {
        let hide = !show && self.mode.is_some() && !self.conversions_only;
        if self.hide_by_default != hide {
            self.hide_by_default = hide;
            self.converted = hide.then_some(false);
        }
    }
    pub(crate) fn ruleset(self) -> Ruleset {
        self.mode.unwrap_or(Ruleset::Osu)
    }
    pub(crate) fn clear(&mut self) {
        self.converted = None;
        self.keys = None;
    }
    pub(crate) fn accepts(self, m: &MapInfo) -> bool {
        (!self.conversions_only || m.catalogue.converted)
            && self.converted.is_none_or(|v| m.catalogue.converted == v)
            && self.keys.is_none_or(|v| m.catalogue.keys == Some(v))
    }
}
impl ModeSelect {
    pub(crate) fn name(&self) -> &'static str {
        match self.ruleset {
            Ruleset::Osu => "osu!",
            Ruleset::Taiko => "osu!taiko",
            Ruleset::Catch => "osu!catch",
            Ruleset::Mania => "osu!mania",
        }
    }
    fn conversions_only(&self) -> bool {
        // Legacy mania KEY_MODS and Dual Stages flags.
        self.ruleset == Ruleset::Mania && self.mods & ((31 << 15) | (31 << 24)) != 0
    }
    fn selected(&self, flag: u32) -> bool {
        // NC includes DT, PF includes SD. Only light up the full choice.
        self.mods & flag == flag
            && !self.options.iter().any(|&(other, _)| {
                other != flag && other & flag == flag && self.mods & other == other
            })
    }
    pub(crate) fn label(&self) -> String {
        if self.mods == 0 {
            return "Mods".into();
        }
        self.options
            .iter()
            .filter_map(|&(flag, name)| self.selected(flag).then_some(name))
            .collect::<Vec<_>>()
            .join(" ")
    }
    pub(crate) fn picker(&self, ctx: &Context, action: &mut Action) -> bool {
        let response = egui::Modal::new(egui::Id::new("ruleset-mods")).show(ctx, |ui| {
            ui.set_width((ctx.screen_rect().width() - 60.).clamp(150., 470.));
            ui.heading(format!("{} · Mods", self.name()));
            egui::ScrollArea::vertical()
                .max_height(ctx.screen_rect().height() * 0.55)
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for &(flag, name) in self.options {
                            let on = self.selected(flag);
                            if ui
                                .selectable_label(
                                    on,
                                    RichText::new(name).color(if on { LIME } else { TEXT }),
                                )
                                .clicked()
                            {
                                *action = Action::ModeMod(flag);
                            }
                        }
                    });
                    if self.ruleset == Ruleset::Mania {
                        ui.colored_label(SECONDARY, "Key mods and Dual Stages hide native maps.");
                    }
                });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(self.mods != 0, egui::Button::new("Reset"))
                    .clicked()
                {
                    *action = Action::ModeMod(0);
                }
                ui.button("Done").clicked()
            })
            .inner
        });
        !response.inner && !response.should_close()
    }
    pub(crate) fn strip(
        &self,
        ui: &mut Ui,
        filter: &mut ModeFilter,
        map: Option<&MapInfo>,
        action: &mut Action,
    ) -> bool {
        let panel = ui.max_rect();
        let s = panel.width() / 625.;
        let rect = |x, y, w| Rect::from_min_size(panel.min + vec2(x, y) * s, vec2(w, 30.) * s);
        let choose = controls::tab_at(ui, rect(5., 0., 120.), self.name(), true)
            .on_hover_text("Change mode")
            .clicked();
        if filter.conversions_only {
            controls::caption(
                ui,
                rect(135., 0., 315.),
                "Key mods · Converted only",
                16. * s,
                LIME,
            );
        } else {
            for (i, (value, label)) in [
                (None, "All"),
                (Some(false), "Native"),
                (Some(true), "Converted"),
            ]
            .into_iter()
            .enumerate()
            {
                if controls::tab_at(
                    ui,
                    rect(127. + i as f32 * 104., 0., 102.),
                    label,
                    filter.converted == value,
                )
                .clicked()
                {
                    filter.converted = value;
                }
            }
        }
        if self.ruleset == Ruleset::Mania {
            let label = filter
                .keys
                .map_or_else(|| "All keys".into(), |k| format!("{k}K"));
            let button = controls::tab_at(ui, rect(443., 0., 113.), &label, filter.keys.is_some());
            let id = ui.id().with("mania-keys");
            if button.clicked() {
                ui.memory_mut(|m| m.toggle_popup(id));
            }
            egui::popup_below_widget(
                ui,
                id,
                &button,
                egui::PopupCloseBehavior::CloseOnClick,
                |ui| {
                    ui.set_width(220.);
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut filter.keys, None, "All keys");
                        for k in 1..=18 {
                            ui.selectable_value(&mut filter.keys, Some(k), format!("{k}K"));
                        }
                    });
                },
            );
        }
        if let Some(map) = map {
            let mut badge = if map.catalogue.converted {
                "Converted"
            } else {
                "Native"
            }
            .to_owned();
            if let Some(k) = map.catalogue.keys {
                badge.push_str(&format!(" · {k}K"));
            }
            if map.best > 0 {
                badge.push_str(&format!("   Best {}", map.best));
            }
            let area = rect(5., 34., 265.);
            controls::plate(ui.painter(), area, SURFACE, SURFACE);
            controls::caption(ui, area.shrink2(vec2(12. * s, 0.)), &badge, 15. * s, LIME);
            if controls::tab_at(ui, rect(272., 34., 182.), "Keys & replays", false).clicked() {
                *action = Action::ModeAdvanced;
            }
            if controls::tab_at(ui, rect(456., 34., 100.), "Play", true).clicked() {
                *action = Action::Play;
            }
        }
        choose
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::SearchIndex;

    #[test]
    fn default_filter_keeps_manual_overrides_and_respects_key_mods() {
        let mut f = ModeFilter::default();
        let mut m = ModeSelect {
            ruleset: Ruleset::Mania,
            ..Default::default()
        };
        f.sync(&m);
        f.apply_default(false);
        assert_eq!(f.converted, Some(false));
        f.converted = Some(true);
        f.sync(&m);
        f.apply_default(false);
        assert_eq!(f.converted, Some(true));
        m.mods = 1 << 15;
        f.sync(&m);
        f.apply_default(false);
        assert_eq!(f.converted, None);
        m.mods = 0;
        f.sync(&m);
        f.apply_default(false);
        assert_eq!(f.converted, Some(false));
        f.apply_default(true);
        assert_eq!(f.converted, None);
    }
    #[test]
    fn composite_mods_only_light_up_one_option() {
        let mut mode = ModeSelect {
            ruleset: Ruleset::Taiko,
            mods: 64 | 32,
            rate: 1.,
            options: &[(64, "DT"), (576, "NC"), (32, "SD"), (16416, "PF")],
        };
        assert_eq!(mode.label(), "DT SD");
        mode.mods = 576 | 16416;
        assert_eq!(mode.label(), "NC PF");
    }

    #[test]
    fn filters_rebuild_the_shared_index_without_changing_map_ids() {
        let maps =
            [("A", true, 4), ("B", false, 4), ("C", true, 7)].map(|(name, converted, k)| MapInfo {
                title: name.into(),
                artist: String::new(),
                source: String::new(),
                creator: String::new(),
                version: String::new(),
                catalogue: ritsu_contracts::Catalogue {
                    converted,
                    keys: Some(k),
                    ..Default::default()
                },
                duration_ms: 0.,
                best: 0,
                count: 0,
                favorite: false,
                difficulty: None,
            });
        let mut index = SearchIndex::default();
        let mut mode = ModeSelect {
            ruleset: Ruleset::Mania,
            ..Default::default()
        };
        index.mode_filter.sync(&mode);
        index.set_named(
            vec![ritsu_contracts::collections::Row {
                id: 8,
                query: Some("mode=mania keys=4 converted=yes".into()),
                ..Default::default()
            }],
            true,
        );
        index.filter(Some(8));
        index.update(&maps, 1, "");
        assert_eq!(index.matches, [0]);
        index.mode_filter.sync(&ModeSelect::default());
        index.update(&maps, 1, "");
        assert!(index.matches.is_empty());
        assert_eq!(index.current(), Some(8));
        index.mode_filter.sync(&mode);
        index.filter(None);
        index.update(&maps, 1, "ruleset:mania keys<=4 native=true");
        assert_eq!(index.matches, [1]);
        index.update(&maps, 1, "mode!=taiko keys>4 converted!=no");
        assert_eq!(index.matches, [2]);
        index.mode_filter.converted = Some(true);
        assert!(index.update(&maps, 1, ""));
        assert_eq!(index.matches, [0, 2]);
        index.mode_filter.keys = Some(7);
        assert!(index.update(&maps, 1, ""));
        assert_eq!(index.matches, [2]);
        assert_eq!(index.position(2), Some(0));
        index.mode_filter.converted = Some(false);
        assert!(index.update(&maps, 1, ""));
        assert!(index.matches.is_empty());
        mode.mods = 1 << 25;
        index.mode_filter.sync(&mode);
        assert!(index.update(&maps, 1, ""));
        assert_eq!(index.matches, [0, 2]);
        index.mode_filter.sync(&ModeSelect::default());
        assert!(index.update(&maps, 1, ""));
        assert_eq!(index.matches, [0, 1, 2]);
    }
}
