//! The mod screen of Ritsu 4.0, over Song Select. A choice applies at once, and
//! what a mod would change shows before it is clicked. Behaviour follows the C#
//! client's ModSelectOverlay (ppy Pty Ltd, MIT) and the approved preview.
mod about;
mod customise;
mod effects;
pub(crate) mod icons;
mod keys;
mod list;

pub(crate) use about::{family, name, score_tip, tooltip};
pub(crate) use keys::speed_step;

use egui::{Id, Key, Modifiers, Rect, Ui, vec2};
use ritsu_contracts::{
    MapInfo,
    interface::{InterfaceSettings, Slot},
    picked::Picked,
    presets::{Edit, Preset},
    profiles::{Book, PlayConfig},
    song_select::{Insight, Look},
};
use ritsu_framework::ui::{
    Panel, Region, SLANT,
    cue::{self, Cue},
    escape, motion,
};
use std::{collections::HashMap, sync::Arc};

/// Codes of the chosen mods, with their speed when it is not the usual one.
pub(crate) fn labels(picked: &Picked) -> Vec<String> {
    about::labels(picked)
}

/// Seconds over a mod before the numbers follow it, then after leaving it.
const REACH: f64 = 0.11;
const LEAVE: f64 = 0.06;

/// What a mod under the pointer would make of the selection.
struct Peek {
    code: &'static str,
    /// It is on: this is without it.
    on: bool,
    next: Picked,
}

/// A name being typed in the presets.
enum Naming {
    New(String),
    Rename(usize, String),
}

#[derive(Default)]
pub(crate) struct Screen {
    /// Whether it was there with the last frame.
    open: bool,
    since: f64,
    search: String,
    /// The search the best mod below answers.
    searched: String,
    best: Option<&'static str>,
    pub(crate) customise: bool,
    naming: Option<Naming>,
    /// The preset whose menu is open, and whether it asks before deleting.
    menu: Option<(usize, bool)>,
    peek: Option<Peek>,
    /// Under the pointer, or nothing, since then.
    reach: (Option<&'static str>, f64),
    /// Just clicked: it says nothing more until the pointer leaves it.
    quiet: Option<&'static str>,
    /// Of what `asked` returns.
    insight: Option<Arc<Insight>>,
    /// A value being dragged applies when it is released.
    draft: Option<Picked>,
    kept: Option<effects::Kept>,
    pitched: bool,
    replaced: Option<(Picked, HashMap<&'static str, Vec<&'static str>>)>,
    /// A mod to bring into view: in the list, then among the settings.
    show: Option<&'static str>,
    lead: Option<&'static str>,
    /// Something had the keyboard at the end of the last frame.
    focused: bool,
    /// Takes the keyboard with the next frame, as egui moves it on Tab.
    focus: Option<Id>,
    /// To say once the presets are saved.
    pub(crate) done: Option<String>,
}

/// What the screen reads. The host owns it.
pub(crate) struct Facts<'a> {
    pub picked: Picked,
    pub presets: &'a [Preset],
    pub book: &'a Book,
    pub look: &'a Look,
    /// Of the selection.
    pub insight: Option<&'a Arc<Insight>>,
    pub map: Option<(usize, &'a MapInfo)>,
}

/// What the player asked for.
#[derive(Debug, Default)]
pub(crate) struct Answer {
    pub picked: Option<Picked>,
    pub edit: Option<Edit>,
    pub say: Option<String>,
    pub close: bool,
}

/// Place of its parts, in the area between the top bar and the footer.
pub(crate) fn frames(area: Rect, u: f32, settings: &InterfaceSettings) -> [(Slot, Rect); 2] {
    let inner = Rect::from_min_max(area.min + vec2(3., 1.8) * u, area.max - vec2(3., 2.8) * u);
    let list = inner.with_max_y(inner.bottom() - 10. * u);
    let effects = inner.with_min_y(inner.bottom() - 8.8 * u);
    // The rest of the window: the bar above, the footer below.
    let screen = Rect::from_min_max(area.min - vec2(0., 4. * u), area.max + vec2(0., 6. * u));
    [
        (Slot::ModList, list, egui::Align2::CENTER_TOP),
        (Slot::ModEffects, effects, egui::Align2::CENTER_BOTTOM),
    ]
    .map(|(slot, rect, anchor)| {
        let rect = crate::song_select::placed(screen, rect, anchor, settings, slot);
        (slot, rect)
    })
}

fn same(a: &PlayConfig, b: &PlayConfig) -> bool {
    let (a, b) = (Picked::Standard(a.clone()), Picked::Standard(b.clone()));
    let codes = a.codes();
    codes == b.codes()
        && codes.iter().all(|code| {
            let mut all = a.settings(code).iter();
            a.seed(code) == b.seed(code)
                && all.all(|s| (a.value(code, s) - b.value(code, s)).abs() < 1e-9)
        })
}

impl Screen {
    /// The mods whose numbers it waits for, besides the chosen ones.
    pub fn asked(&self) -> Option<&Picked> {
        let peek = self.peek.as_ref().map(|peek| &peek.next);
        self.draft.as_ref().or(peek)
    }
    /// It covers what is behind.
    pub fn risen(&self, ctx: &egui::Context) -> bool {
        self.open && (motion::reduced(ctx) || self.past(ctx) >= 1.)
    }
    fn past(&self, ctx: &egui::Context) -> f32 {
        (ctx.input(|i| i.time) - self.since) as f32 / motion::pace(ctx, 0.4).max(0.01)
    }
    pub fn answer(&mut self, insight: Option<Arc<Insight>>) {
        self.insight = insight;
    }

    fn enter(&mut self, ui: &Ui, facts: &Facts<'_>) {
        *self = Self {
            open: true,
            since: ui.input(|i| i.time),
            pitched: self.pitched,
            kept: self.kept.take(),
            ..Self::default()
        };
        if facts.look.mod_search {
            ui.memory_mut(|m| m.request_focus(list::search()));
        }
    }

    /// For later: something else was asked for in the same frame.
    pub fn hold(&mut self, picked: Picked) {
        self.draft = Some(picked);
    }

    /// Forgets what only made sense while it was open.
    pub fn leave(&mut self) {
        if std::mem::take(&mut self.open) {
            self.peek = None;
            self.draft = None;
            self.naming = None;
            self.menu = None;
            self.customise = false;
        }
    }

    fn peek_at(&mut self, code: Option<&'static str>, now: &Picked) {
        if self.peek.as_ref().map(|peek| peek.code) == code {
            return;
        }
        self.insight = None;
        self.peek = code.map(|code| {
            let mut next = now.clone();
            next.toggle(code);
            let on = now.active(code);
            Peek { code, on, next }
        });
    }

    /// What was shown for this mod is what a click gives, seeds included.
    fn toggle(&mut self, ui: &Ui, code: &'static str, now: &mut Picked) {
        let shown = self.peek.take().filter(|peek| peek.code == code);
        let on = now.active(code);
        match shown {
            Some(peek) => *now = peek.next,
            None => now.toggle(code),
        }
        cue::play(ui.ctx(), if on { Cue::Off } else { Cue::On });
        self.quiet = Some(code);
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        u: f32,
        settings: &InterfaceSettings,
        facts: &Facts<'_>,
    ) -> Answer {
        let ctx = &ui.ctx().clone();
        let fresh = !self.open;
        if fresh {
            self.enter(ui, facts);
        }
        // It comes from below each time, and leaves at once.
        let past = self.past(ctx);
        let rise = if past < 1. && !motion::reduced(ctx) {
            ctx.request_repaint();
            motion::out_quint(past.max(0.))
        } else {
            1.
        };
        // Everything behind stays out of reach.
        ui.interact(area, Id::new("mods-behind"), egui::Sense::click());
        let p = ui.painter();
        let slides = motion::level(ctx) != Some(motion::Level::Light);
        let from = if slides { 6. * u } else { 0. };
        let area = area.translate(vec2(0., from * (1. - rise)));
        let dark = egui::Color32::from_rgba_unmultiplied(20, 19, 28, 242);
        Panel::new(dark.gamma_multiply(rise)).paint(p, Region::new(area));
        ui.multiply_opacity(rise);

        if let Some(id) = self.focus.take() {
            ui.memory_mut(|m| m.request_focus(id));
        }

        let mut answer = Answer::default();
        let mut now = self.draft.take().unwrap_or_else(|| facts.picked.clone());
        let before = now.clone();
        if self.replaced.as_ref().is_none_or(|known| known.0 != now) {
            let all = now.all().into_iter();
            let replaced = all.map(|code| (code, now.replaced(code))).collect();
            self.replaced = Some((now.clone(), replaced));
        }
        // Everything that lists something closes before the screen does.
        let leaves = escape(ctx, Id::new("mods"));
        let typing = ctx.wants_keyboard_input();
        let tab = ctx.input(|i| i.key_pressed(Key::Tab) && !i.modifiers.any());
        if tab && !self.focused && !fresh {
            self.focus = Some(list::search());
        }
        if !fresh && !typing && self.menu.is_none() {
            self.keys(ctx, facts, &mut now, &mut answer);
        }

        let frames = frames(area, u, settings);
        crate::arrange::note_all(ctx, settings, &frames);
        let mut over = None;
        for (slot, rect) in frames {
            let placement = settings.placement(slot);
            if !placement.visible {
                continue;
            }
            let u = u * placement.scale;
            crate::arrange::part(ui, settings, slot, |ui| {
                if slot == Slot::ModList {
                    over = self.list(ui, rect, u, facts, &mut now, &mut answer);
                } else {
                    self.effects(ui, rect, u, facts, &mut now);
                }
            });
        }
        self.follow(ui, over, &now);
        self.preset_menu(ui, u, facts, &mut now, &mut answer);

        if leaves {
            self.step_back(ctx, &mut answer);
        }
        if now != before {
            self.after(&before, &now);
        }
        self.focused = ctx.wants_keyboard_input();
        if now != facts.picked {
            let held = ctx.input(|i| i.pointer.primary_down());
            if held || answer.edit.is_some() {
                if self.draft.as_ref() != Some(&now) && now != before {
                    self.insight = None;
                }
                self.draft = Some(now);
            } else {
                answer.picked = Some(now);
            }
        }
        answer
    }

    /// The pointer stays a moment over a mod before the numbers follow it.
    fn follow(&mut self, ui: &Ui, over: Option<&'static str>, now: &Picked) {
        let time = ui.input(|i| i.time);
        if over.is_none() || over != self.quiet {
            self.quiet = None;
        }
        let over = over.filter(|_| self.quiet.is_none()).or(self.best);
        if self.reach.0 != over {
            self.reach = (over, time);
        }
        if self.peek.as_ref().map(|peek| peek.code) == over {
            return;
        }
        let wait = if over.is_some() { REACH } else { LEAVE };
        let left = self.reach.1 + wait - time;
        if left <= 0. || motion::reduced(ui.ctx()) {
            self.peek_at(over, now);
            ui.ctx().request_repaint();
        } else {
            let left = std::time::Duration::from_secs_f64(left);
            ui.ctx().request_repaint_after(left);
        }
    }

    /// One thing at a time: a name, the settings, the search, the screen.
    fn step_back(&mut self, ctx: &egui::Context, answer: &mut Answer) {
        if self.naming.take().is_some() {
            cue::play(ctx, Cue::Close);
        } else if self.customise {
            self.customise = false;
            cue::play(ctx, Cue::PanelOut);
        } else if !self.search.is_empty() {
            self.search.clear();
            cue::play(ctx, Cue::Erase);
        } else {
            answer.close = true;
        }
    }

    /// Follows a new selection.
    fn after(&mut self, before: &Picked, now: &Picked) {
        self.peek = None;
        let codes = now.codes();
        let mut added = codes.iter().filter(|code| !before.active(code));
        if let (Some(&code), None) = (added.next(), added.next()) {
            // Alone, Difficulty Adjust changes nothing yet.
            self.customise |= code == "DA";
            if self.customise {
                self.lead = Some(code);
                self.show = Some(code);
            }
        }
        if !codes.iter().any(|code| now.customisable(code)) {
            self.customise = false;
        }
    }

    fn open_settings(&mut self, ctx: &egui::Context, code: Option<&'static str>) {
        if !self.customise {
            cue::play(ctx, Cue::PanelIn);
        }
        self.customise = true;
        self.lead = code;
        self.show = code;
    }

    /// Share the pitch preference across Song Select and the mod panel, even
    /// when a step back to 1× has just removed the last rate mod.
    pub(crate) fn step_speed(&mut self, now: &mut Picked, step: f64) -> Option<String> {
        keys::remember_pitch(now, &mut self.pitched);
        let before = now.rate();
        now.change_speed(step, self.pitched);
        let rate = now.rate();
        if rate == before {
            return None;
        }
        let code = ["DT", "HT", "NC", "DC"]
            .into_iter()
            .find(|code| now.active(code));
        Some(match code {
            Some(code) => format!("{code} {rate:.2}×"),
            None => format!("{rate:.2}×"),
        })
    }

    fn keys(
        &mut self,
        ctx: &egui::Context,
        facts: &Facts<'_>,
        now: &mut Picked,
        answer: &mut Answer,
    ) {
        let before = now.clone();
        if let Some(step) = speed_step(ctx) {
            answer.say = self.step_speed(now, step);
        }
        if let Picked::Standard(config) = &mut *now {
            keys::presets(ctx, config, facts.presets);
        }
        keys::apply(ctx, now, &mut self.pitched, facts.look.mod_keys);
        if *now != before {
            let more = now.codes().len() >= before.codes().len();
            cue::play(ctx, if more { Cue::On } else { Cue::Off });
        }
        if ctx.memory(|m| m.focused()).is_none() {
            answer.close |= ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        }
    }
}

/// Where a leaning row is, from its upright place at the foot of its column.
fn leaned(bottom: f32, rect: Rect) -> Rect {
    rect.translate(vec2(SLANT * (bottom - rect.center().y), 0.))
}

/// Room of a panel that leans around its middle.
fn slanted(rect: Rect) -> Rect {
    rect.expand2(vec2(0.5 * SLANT * rect.height(), 0.))
}

/// A page's colour over another.
fn mix(part: egui::Color32, share: f32, rest: egui::Color32) -> egui::Color32 {
    let one = |a: u8, b: u8| (f32::from(a) * share + f32::from(b) * (1. - share)).round() as u8;
    egui::Color32::from_rgb(
        one(part.r(), rest.r()),
        one(part.g(), rest.g()),
        one(part.b(), rest.b()),
    )
}
