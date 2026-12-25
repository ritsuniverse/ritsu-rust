//! Mod selection dialog shared by the Lazer and Stable screens. Rules, names and
//! multipliers come from the contracts. Behaviour follows Ritsu's C# ModSelectOverlay,
//! ModCustomisationPanel and ModPresetColumn (ppy Pty Ltd, MIT).
use crate::{controls, theme::*};
use egui::{
    Align, Color32, Context, Event, Id, Key, Layout, Modal, Modifiers, RichText, ScrollArea, Ui,
    vec2,
};
use ritsu_contracts::{
    Action,
    advanced::{self, Setting, Spec},
    mods,
    presets::{Edit, Preset},
    profiles::PlayConfig,
};
use ritsu_framework::ui::cue::{self, Cue};

mod cards;
mod keys;
mod parameters;
mod saved;

const GROUPS: [(&str, Color32); 5] = [
    ("Difficulty reduction", LIME),
    ("Difficulty increase", RED),
    ("Automation", BLUE),
    ("Conversion", Color32::from_rgb(178, 148, 255)),
    ("Fun", PINK),
];

const PRACTICE: &str = "Practice only: no score or replay saved.";
const WARNING: Color32 = Color32::from_rgb(255, 204, 102);

fn group(code: &str) -> usize {
    match code {
        "EZ" | "NF" | "HT" | "DC" | "HST" => 0,
        "HR" | "SD" | "PF" | "DT" | "NC" | "HD" | "TC" | "FL" | "BL" | "ST" | "AC" | "MC"
        | "NL" | "HFR" | "DFK" | "DCY" | "RSL" => 1,
        "SO" | "RX" | "AP" | "AT" | "CN" => 2,
        "TP" | "DA" | "CL" | "CG" | "RDV2" | "RD" | "SA" | "SOT" | "MR" | "AL" | "SG" | "PMR"
        | "ECH" | "SWG" => 3,
        _ => 4,
    }
}

/// Fill of a mod's label, by family.
pub(crate) fn color(code: &str) -> Color32 {
    let hex: u32 = match group(code) {
        0 => 0xb2ff66,
        1 => 0xff6666,
        2 => 0x66ccff,
        3 => 0x8c66ff,
        _ => 0xff66ab,
    };
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

#[derive(Clone, Copy)]
struct Entry {
    code: &'static str,
    name: &'static str,
    description: &'static str,
    spec: Option<&'static Spec>,
}

impl Entry {
    fn settings(&self) -> &'static [Setting] {
        self.spec.map_or(&[], |spec| spec.settings)
    }

    fn customisable(&self) -> bool {
        advanced::seeded(self.code) || !self.settings().is_empty()
    }
}

fn is_bit(code: &str) -> bool {
    mods::ALL.iter().any(|&(_, other, _)| other == code)
}

fn description(code: &str) -> &'static str {
    match code {
        "EZ" => "Larger circles, easier timing",
        "NF" => "Keep playing at zero health",
        "HT" => "Play at a lower speed",
        "HR" => "Smaller circles, stricter timing",
        "SD" => "One miss ends the attempt",
        "PF" => "Anything below perfect fails",
        "DT" => "Play at a higher speed",
        "NC" => "Higher speed and pitch",
        "HD" => "Objects fade before you hit them",
        "FL" => "Only the area around the cursor is visible",
        "SO" => "Spinners complete themselves",
        _ => "",
    }
}

fn entries() -> Vec<Entry> {
    let common = mods::ALL.iter().map(|&(_, code, name)| Entry {
        code,
        name,
        description: description(code),
        spec: advanced::spec(code),
    });
    let extra = advanced::all()
        .filter(|spec| !is_bit(spec.code))
        .map(|spec| Entry {
            code: spec.code,
            name: spec.name,
            description: spec.description,
            spec: Some(spec),
        });
    common.chain(extra).collect()
}

fn empty(config: &PlayConfig) -> bool {
    config.mods == 0 && config.parameters.is_empty()
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Page {
    #[default]
    Mods,
    Settings,
    Presets,
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Filter {
    #[default]
    All,
    Selected,
    Group(usize),
}

/// A preset row waiting for a name or a confirmation.
#[derive(Default)]
enum Pending {
    #[default]
    None,
    Rename(usize, String),
    Replace(usize),
    Delete(usize),
}

#[derive(Default)]
pub(super) struct Picker {
    draft: Option<PlayConfig>,
    last_pass: u64,
    page: Page,
    filter: Filter,
    search: String,
    name: String,
    pending: Pending,
    compare: Option<usize>,
    /// Height used around the body, measured on the previous pass.
    chrome: f32,
    /// A text or number field had the keyboard at the end of the previous pass.
    typing: bool,
    /// The last speed mod changed the pitch. Speed shortcuts keep that choice.
    pitched: bool,
}

impl Picker {
    /// None while editing, `Action::None` when cancelled. The host keeps the dialog
    /// open after `Action::Preset` and closes it after any other action.
    pub(super) fn show(
        &mut self,
        ctx: &Context,
        current: &PlayConfig,
        presets: &[Preset],
        message: Option<&str>,
    ) -> Option<Action> {
        let pass = ctx.cumulative_pass_nr();
        // A gap means the host closed the dialog itself. Do not revive that draft.
        if pass > self.last_pass.saturating_add(1) {
            *self = Self::default();
        }
        self.last_pass = pass;
        // The key that opened the dialog must not close it in the same pass.
        let opening = self.draft.is_none();
        let mut draft = self.draft.take().unwrap_or_else(|| current.clone());
        let before = draft.clone();
        let escape = !opening && ctx.input(|i| i.key_pressed(Key::Escape));
        let toggle = !opening && pressed(ctx, Key::F1);
        if !opening && !self.typing && matches!(self.pending, Pending::None) {
            preset_keys(ctx, &mut draft, presets);
            keys::apply(ctx, &mut draft, &mut self.pitched);
        }
        // A focused button handles Enter itself, and a search uses it to pick a mod.
        let confirm = !opening
            && !self.typing
            && matches!(self.pending, Pending::None)
            && self.search.trim().is_empty()
            && ctx.memory(|m| m.focused()).is_none()
            && pressed(ctx, Key::Enter);

        let screen = ctx.screen_rect().size();
        let modal = Modal::new(Id::new("mod-picker"))
            .frame(
                egui::Frame::NONE
                    .fill(SURFACE)
                    .corner_radius(12.)
                    .inner_margin(14),
            )
            .show(ctx, |ui| {
                // Smaller text than the design size would be hard to read.
                let s = controls::scale(ui).max(1.);
                for font in ui.style_mut().text_styles.values_mut() {
                    font.size *= s;
                }
                ui.set_width((screen.x - 52.).clamp(220., 1180. * s));
                let limit = (screen.y - 52.).max(160.);
                // Only scrolls when the window is too short for the fixed parts.
                ScrollArea::vertical()
                    .id_salt("mod-picker-page")
                    .max_height(limit)
                    .min_scrolled_height(limit)
                    .show(ui, |ui| {
                        self.contents(ui, &mut draft, presets, message, s, limit)
                    })
                    .inner
            });
        let backdrop = modal.backdrop_response.clicked();
        let mut result = modal.inner;
        ctx.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::Escape);
            i.consume_key(Modifiers::NONE, Key::F1);
        });
        if result.is_none() && !opening {
            if escape {
                // Escape first leaves a field or a confirmation, then the dialog.
                if !matches!(self.pending, Pending::None) {
                    self.pending = Pending::None;
                } else if !self.typing {
                    result = Some(Action::None);
                }
            } else if backdrop || toggle {
                result = Some(Action::None);
            } else if confirm && draft.validate().is_ok() {
                // The host must not also start the map with this key.
                ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
                result = Some(Action::ApplyMods(draft.clone()));
            }
        }
        match &result {
            Some(Action::Preset(edit)) => {
                self.pending = Pending::None;
                // Positions may change once the host has stored the edit.
                if !matches!(edit, Edit::Export(..)) {
                    self.compare = None;
                }
            }
            Some(_) => {
                *self = Self::default();
                return result;
            }
            None => {}
        }
        let count = |c: &PlayConfig| c.mods.count_ones() as usize + c.parameters.len();
        let (was, now) = (count(&before), count(&draft));
        if was != now || before.mods != draft.mods {
            cue::play(ctx, if now < was { Cue::Off } else { Cue::On });
        }
        self.draft = Some(draft);
        self.typing = ctx
            .memory(|m| m.focused())
            .is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some());
        result
    }

    fn contents(
        &mut self,
        ui: &mut Ui,
        draft: &mut PlayConfig,
        presets: &[Preset],
        message: Option<&str>,
        s: f32,
        limit: f32,
    ) -> Option<Action> {
        let width = ui.available_width();
        let wide = width >= 780. * s;
        // Kept at the top, where it stays visible when a small window has to scroll.
        let practice = draft.practice_only();
        let warning = RichText::new(PRACTICE)
            .size(13. * s)
            .strong()
            .color(WARNING);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Mods").size(24. * s).strong());
            if practice && !wide {
                ui.label(warning.clone());
            }
        });
        if wide {
            ui.label(if practice {
                warning
            } else {
                RichText::new(
                    "Incompatible mods replace each other. Enter applies, Backspace resets.",
                )
                .size(13. * s)
                .color(SECONDARY)
            });
        } else {
            self.tabs(ui, draft, presets, true);
        }

        let chrome = if self.chrome > 0. {
            self.chrome
        } else {
            190. * s
        };
        let body = (limit - chrome).max(180.).floor();
        let mut action = None;
        if wide {
            let gap = 14. * s;
            let side = (width * 0.36).clamp(300. * s, 430. * s);
            ui.allocate_ui_with_layout(
                vec2(width, body),
                Layout::left_to_right(Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    column(ui, width - side - gap, body, |ui| {
                        self.cards(ui, draft, s, true)
                    });
                    column(ui, side, body, |ui| {
                        self.tabs(ui, draft, presets, false);
                        if self.page == Page::Presets {
                            action = self.presets(ui, draft, presets, s);
                        } else {
                            parameters::show(ui, draft, s);
                        }
                    });
                },
            );
        } else {
            column(ui, width, body, |ui| match self.page {
                Page::Mods => self.cards(ui, draft, s, false),
                Page::Settings => parameters::show(ui, draft, s),
                Page::Presets => action = self.presets(ui, draft, presets, s),
            });
        }
        let footer = footer(ui, draft, message, s);

        let used = ui.min_rect().height() - body;
        if (used - self.chrome).abs() > 0.5 {
            self.chrome = used;
            ui.ctx().request_repaint();
        }
        footer.or(action)
    }

    fn tabs(&mut self, ui: &mut Ui, draft: &PlayConfig, presets: &[Preset], with_mods: bool) {
        let custom = entries()
            .iter()
            .filter(|entry| entry.customisable() && draft.active(entry.code))
            .count();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.;
            if with_mods && controls::tab(ui, "Mods", self.page == Page::Mods).clicked() {
                self.page = Page::Mods;
            }
            // The side panel has no Mods tab and shows the settings in its place.
            let settings = self.page == Page::Settings || !with_mods && self.page == Page::Mods;
            if controls::tab(ui, &format!("Settings ({custom})"), settings).clicked() {
                self.page = Page::Settings;
            }
            let label = format!("Presets ({})", presets.len());
            if controls::tab(ui, &label, self.page == Page::Presets).clicked() {
                self.page = Page::Presets;
            }
        });
    }
}

/// A fixed region, so the dialog keeps its size when the contents change.
fn column(ui: &mut Ui, width: f32, height: f32, contents: impl FnOnce(&mut Ui)) {
    let size = vec2(width, height);
    ui.allocate_ui_with_layout(size, Layout::top_down(Align::Min), |ui| {
        ui.set_min_size(size);
        contents(ui);
    });
}

fn press(ui: &mut Ui, s: f32, label: &str, primary: bool, enabled: bool) -> bool {
    let text = RichText::new(label)
        .size(16. * s)
        .strong()
        .color(if primary { BACKGROUND } else { TEXT });
    let button = egui::Button::new(text)
        .fill(if primary { PINK } else { CONTROL })
        .min_size(vec2(90., 38.) * s);
    ui.add_enabled(enabled, button).clicked()
}

fn footer(ui: &mut Ui, draft: &mut PlayConfig, message: Option<&str>, s: f32) -> Option<Action> {
    ui.separator();
    let valid = draft.validate();
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(draft.label())
                .size(17. * s)
                .strong()
                .color(if empty(draft) { SECONDARY } else { PINK }),
        );
        ui.label(
            RichText::new(format!("Score ×{:.2}", draft.multiplier()))
                .size(15. * s)
                .color(CYAN),
        );
        ui.label(
            RichText::new(format!("Speed ×{:.2}", draft.rate()))
                .size(15. * s)
                .color(SECONDARY),
        );
        let changed: usize = draft.parameters.values().map(|values| values.len()).sum();
        if changed > 0 {
            let plural = if changed == 1 { "" } else { "s" };
            ui.label(
                RichText::new(format!("{changed} custom setting{plural}"))
                    .size(15. * s)
                    .color(SECONDARY),
            );
        }
    });
    if let Err(error) = &valid {
        ui.colored_label(RED, error);
    }
    if let Some(message) = message.filter(|message| !message.is_empty()) {
        ui.label(RichText::new(message).size(13. * s));
    }
    let mut result = None;
    ui.horizontal_wrapped(|ui| {
        if press(ui, s, "Cancel", false, true) {
            result = Some(Action::None);
        }
        if press(ui, s, "Reset", false, !empty(draft)) {
            *draft = PlayConfig::standard(0);
        }
        if press(ui, s, "Apply", true, valid.is_ok()) {
            result = Some(Action::ApplyMods(draft.clone()));
        }
    });
    result
}

/// A fresh key press without modifiers. Holding the key does not repeat it.
fn pressed(ctx: &Context, wanted: Key) -> bool {
    ctx.input(|i| {
        i.events.iter().any(|event| {
            matches!(event, Event::Key { key, pressed: true, repeat: false, modifiers, .. }
                if *key == wanted && modifiers.is_none())
        })
    })
}

/// Number keys toggle the first ten presets, as in the C# client.
fn preset_keys(ctx: &Context, draft: &mut PlayConfig, presets: &[Preset]) {
    const KEYS: [Key; 10] = [
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
        Key::Num8,
        Key::Num9,
        Key::Num0,
    ];
    for (preset, key) in presets.iter().zip(KEYS) {
        if pressed(ctx, key) {
            if saved::differences(draft, &preset.config).is_empty() {
                *draft = PlayConfig::standard(0);
            } else if preset.config.validate().is_ok() {
                *draft = preset.config.clone();
            }
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(
        picker: &mut Picker,
        ctx: &Context,
        size: [f32; 2],
        key: Option<Key>,
    ) -> Option<Action> {
        let mut input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size.into())),
            ..Default::default()
        };
        if let Some(key) = key {
            input.events.push(Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            });
            // A tap releases the key. Holding F1 must not toggle on OS repeat.
            input.events.push(Event::Key {
                key,
                physical_key: None,
                pressed: false,
                repeat: false,
                modifiers: Modifiers::NONE,
            });
        }
        let current = PlayConfig::standard(mods::HD);
        let mut result = None;
        let _ = ctx.run(input, |ctx| {
            if result.is_none() {
                result = picker.show(ctx, &current, &[], None);
            }
        });
        result
    }

    #[test]
    fn codes_are_unique() {
        let mut codes: Vec<_> = entries().iter().map(|entry| entry.code).collect();
        let count = codes.len();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), count);
    }

    #[test]
    fn opening_key_does_not_close_and_cancel_drops_the_draft() {
        for size in [[1280., 720.], [420., 360.]] {
            for key in [Key::F1, Key::Escape] {
                let ctx = Context::default();
                let mut picker = Picker::default();
                assert!(frame(&mut picker, &ctx, size, Some(key)).is_none());
                assert!(frame(&mut picker, &ctx, size, None).is_none());
                picker.draft.as_mut().unwrap().toggle("HR");
                assert!(frame(&mut picker, &ctx, size, None).is_none());
                assert!(picker.draft.as_ref().unwrap().active("HR"));
                assert!(matches!(
                    frame(&mut picker, &ctx, size, Some(key)),
                    Some(Action::None)
                ));
                assert!(picker.draft.is_none());
            }
        }
    }

    #[test]
    fn enter_applies_the_draft_but_not_while_searching() {
        for size in [[1280., 720.], [420., 360.]] {
            let ctx = Context::default();
            let mut picker = Picker::default();
            assert!(frame(&mut picker, &ctx, size, Some(Key::Enter)).is_none());
            assert!(frame(&mut picker, &ctx, size, Some(Key::A)).is_none());
            picker.search = "easy".into();
            assert!(frame(&mut picker, &ctx, size, Some(Key::Enter)).is_none());
            picker.search.clear();
            let Some(Action::ApplyMods(config)) = frame(&mut picker, &ctx, size, Some(Key::Enter))
            else {
                panic!("Enter did not apply the mods at {size:?}");
            };
            assert!(config.active("HR") && config.active("HD"));
        }
    }

    #[test]
    fn practice_warning_is_visible_in_small_and_normal_windows() {
        for size in [[1280., 720.], [420., 360.]] {
            for code in ["RX", "AP", "AT", "CN"] {
                let ctx = Context::default();
                let mut picker = Picker::default();
                let mut config = PlayConfig::standard(0);
                config.toggle(code);
                let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, size.into());
                let mut seen = false;
                // The first passes only measure the dialog.
                for _ in 0..4 {
                    let input = egui::RawInput {
                        screen_rect: Some(screen),
                        ..Default::default()
                    };
                    let output = ctx.run(input, |ctx| {
                        let _ = picker.show(ctx, &config, &[], None);
                    });
                    seen = output.shapes.iter().any(|clipped| {
                        matches!(&clipped.shape, egui::Shape::Text(text)
                            if text.galley.text() == PRACTICE
                                && clipped.clip_rect.intersect(screen).contains(text.pos))
                    });
                }
                assert!(seen, "{code} at {size:?}");
            }
        }
    }

    #[test]
    fn escape_leaves_a_pending_rename_before_the_dialog() {
        let ctx = Context::default();
        let mut picker = Picker::default();
        let size = [1280., 720.];
        assert!(frame(&mut picker, &ctx, size, None).is_none());
        picker.pending = Pending::Rename(0, "Jumps".into());
        assert!(frame(&mut picker, &ctx, size, Some(Key::Escape)).is_none());
        assert!(matches!(picker.pending, Pending::None));
        assert!(frame(&mut picker, &ctx, size, Some(Key::Escape)).is_some());
    }
}
