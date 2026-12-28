//! The Skin Workshop: the elements of a skin on the left, the skin being
//! played in the middle, what can be changed on the right. Nothing is kept
//! before it is saved, and the files of the skin never change.
mod art;
mod element;
mod gallery;
mod history;
mod paint;
mod picker;
mod samples;
mod settings;
mod song;
mod stage;
#[cfg(test)]
mod tests;
pub use samples::SoundEdits;
pub use song::Heard;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Category {
    #[default]
    Circles,
    Sliders,
    Spinners,
    Cursor,
    Sounds,
    Elements,
    /// The HUD, where the skin puts it.
    Gameplay,
}
use crate::hud_edit::{Edits, Item};
use crate::settings::atelier::Desk;
use crate::{
    Gameplay, SkinOptions,
    fragments::Editor,
    layout::{HudLayout, PieceSkins},
    skin::{Skin, look::Look},
    theme::*,
};
use crate::{
    bench::{self, Answer, HeadDo, History, Question, Room},
    footer::{self, Tile},
    kit::{Menu, Select},
};
use egui::{
    Align2, Area, Color32, Context, Id, Key, Modifiers, Order, Rect, Sense, Stroke, Ui, pos2, vec2,
};
use history::Snapshot;
use ritsu_contracts::interface::SkinHud;
use ritsu_framework::ui::{
    Grid, Label, Panel as Plate, Region,
    drawing::{self, Drawing},
    escape,
    kit::Kind as Tone,
    spot::{self, Form},
};
use ritsu_lang::tr;
use std::path::{Path, PathBuf};

#[derive(Default, Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sources {
    pub components: crate::ComponentEdits,
    pub sounds: SoundEdits,
    pub edits: Edits,
    pub layout: Option<PathBuf>,
    pub prefer_skin: bool,
    pub retouches: Option<PathBuf>,
    pub progress_group: Option<usize>,
    #[serde(skip_serializing_if = "Look::is_empty")]
    pub look: Look,
    /// Kept with the settings, not with the images. Without one the HUD
    /// follows the player.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub play: Option<SkinHud>,
}

impl Gameplay {
    pub fn from_sources(
        source: Option<&Path>,
        sources: &Sources,
        map: Option<&Path>,
    ) -> Result<Self, String> {
        let mut game = Self::default();
        game.skin = Skin::resolve(
            source,
            SkinOptions {
                components: Some(&sources.components),
                beatmap: map,
                beatmap_graphics: map.is_some(),
                retouches: sources.retouches.as_deref(),
                ..Default::default()
            },
        )?;
        sources.sounds.install(&mut game.skin)?;
        game.set_look(&sources.look)?;
        let mut layout = HudLayout::load(sources.layout.as_deref(), source, sources.prefer_skin);
        sources.edits.validate()?;
        layout.edits.clone_from(&sources.edits);
        game.piece_skins = PieceSkins::load(&mut layout);
        game.hud_layout = Some(layout);
        Ok(game)
    }

    /// Colours and sizes change without reading the skin again.
    pub fn set_look(&mut self, look: &Look) -> Result<(), String> {
        look.validate()?;
        self.skin.look.clone_from(look);
        Ok(())
    }
    pub fn set_bpm(&mut self, bpm: f64) {
        self.skin.bpm = bpm;
    }

    pub fn set_hud_edits(&mut self, edits: &Edits) -> Result<(), String> {
        edits.validate()?;
        if let Some(layout) = &mut self.hud_layout {
            layout.edits.clone_from(edits);
        }
        Ok(())
    }

    pub fn set_cover(&mut self, cover: crate::PreparedBackground) {
        self.background.install(cover, None);
    }

    /// Whether these images are the ones of this skin as it is on the disk.
    pub(crate) fn is_of(&self, source: Option<&Path>) -> bool {
        self.skin.is_of(source)
    }
    /// The same images, with a play of its own. What is on the graphics card
    /// is shared, so make them ready first.
    pub fn twin(&self) -> Self {
        let mut twin = Self::default();
        twin.background = self.background.clone();
        twin.skin = self.skin.twin();
        twin.hud_layout.clone_from(&self.hud_layout);
        twin.piece_skins = self.piece_skins.twin();
        twin
    }

    pub fn apply_bar(&mut self, editor: &Editor) -> Result<(), String> {
        self.skin
            .replace_scorebar(editor.preview(false), editor.density())
    }

    pub fn bind_progress(&mut self, editor: &Editor, group: Option<usize>) {
        if let Some(layout) = &mut self.hud_layout {
            let offset = group.and_then(|i| editor.part_offset(i));
            layout.progress_linked = offset.is_some();
            layout.progress_offset = offset.unwrap_or_default();
        }
    }

    pub fn default_bar_visible(&self) -> bool {
        self.skin.active
            && self
                .hud_layout
                .as_ref()
                .is_none_or(|l| l.inherits(crate::layout::HudZone::Shared))
            && self
                .skin
                .report()
                .assets
                .get("scorebar-bg")
                .is_some_and(|asset| {
                    matches!(
                        asset.provider,
                        crate::Provider::Legacy | crate::Provider::Draft
                    )
                })
    }

    pub fn diagnostic(&self) -> String {
        let layout = self
            .hud_layout
            .as_ref()
            .map(HudLayout::report)
            .unwrap_or_default();
        let report = serde_json::to_string_pretty(self.skin.report()).unwrap_or_default();
        format!("{layout}\n\n{report}")
    }
}

#[derive(Debug, Default, PartialEq)]
pub enum Intent {
    #[default]
    None,
    Refresh,
    Save,
    SaveAndClose,
    Close,
}

/// What is played in the middle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Show {
    /// Made to see the elements of the category.
    #[default]
    One,
    All,
    /// The selected beatmap, with the HUD.
    Map,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Backdrop {
    #[default]
    Dark,
    Map,
    Light,
}

/// Where the skin is played, and which part of it has the changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    pub rect: Rect,
    pub mine: Option<Rect>,
    /// The skin without the changes.
    pub skin: Option<Rect>,
}

/// What is asked over the workshop.
enum Ask {
    /// Changes would be lost.
    Leave(Way),
    Skin(String),
    Version(String),
    Files(Vec<picker::Dropped>),
}
/// Where the player goes next.
#[derive(Clone, Debug, PartialEq)]
enum Way {
    Out,
    Interface,
    Skin(PathBuf),
    /// Where the bar leads.
    Bar,
}

pub struct Panel {
    pub versions: std::collections::BTreeMap<String, (Sources, Option<String>)>,
    pub save_version: Option<String>,
    /// Said for a moment above the buttons.
    pub message: String,
    said: Option<(String, f64)>,
    pub report: String,
    pub time: f64,
    pub show: Show,
    pub backdrop: Backdrop,
    speed: usize,
    pub playing: bool,
    /// Play the last replay of the beatmap.
    pub recorded: bool,
    /// The skin without the changes is shown too, or alone.
    pub original: bool,
    alone: bool,
    cut: f32,
    pub full: bool,
    pub library: bool,
    pub category: Category,
    /// The pieces of the scorebar are being moved.
    pub art_mode: bool,
    pub export_name: String,
    pub(crate) export_revision: Option<String>,
    history: History<Snapshot>,
    pub switch_skin: Option<PathBuf>,
    pub browse_skin: Option<PathBuf>,
    /// Drop what was saved for a skin that is not open.
    pub forget: Option<PathBuf>,
    /// Write the skin and its changes in a new file, with this name.
    pub new_skin: Option<String>,
    /// The other workshop was asked for.
    pub interface: bool,
    /// Where the bar leads once this is closed.
    pub errand: Option<crate::Errand>,
    pub audition: Option<ritsu_framework::Audition>,
    gallery: gallery::Gallery,
    samples: samples::Library,
    element: element::Element,
    picker: Option<picker::List>,
    ask: Option<Ask>,
    /// The colour being changed, and its stop.
    open: Option<(paint::Spot, usize)>,
    desk: Desk,
    selected: usize,
    multi: Vec<usize>,
    detail: Option<(usize, egui::TextureHandle)>,
    live_drag: Option<(usize, [i32; 2])>,
    song: song::Song,
}
impl Default for Panel {
    fn default() -> Self {
        Self {
            versions: Default::default(),
            save_version: None,
            message: String::new(),
            said: None,
            report: String::new(),
            time: 0.,
            show: Show::One,
            backdrop: Backdrop::Dark,
            speed: 2,
            playing: true,
            recorded: false,
            original: false,
            alone: false,
            cut: 0.5,
            full: false,
            library: false,
            category: Category::Circles,
            art_mode: false,
            export_name: String::new(),
            export_revision: None,
            history: History::default(),
            switch_skin: None,
            browse_skin: None,
            forget: None,
            new_skin: None,
            interface: false,
            errand: None,
            audition: None,
            gallery: Default::default(),
            samples: Default::default(),
            element: Default::default(),
            picker: None,
            ask: None,
            open: None,
            desk: Default::default(),
            selected: 0,
            multi: vec![],
            detail: None,
            live_drag: None,
            song: Default::default(),
        }
    }
}

pub struct Project<'a> {
    pub game: &'a Gameplay,
    pub settings: &'a ritsu_contracts::Settings,
    pub skins: &'a [PathBuf],
    /// The ones whose changes are saved.
    pub kept: &'a [PathBuf],
    pub active_skin: Option<&'a Path>,
    pub items: &'a [Item],
    pub skin: &'a str,
    /// Length of what is played.
    pub until: f64,
    pub sources: &'a mut Sources,
    pub editor: Option<&'a mut Editor>,
    pub editor_error: &'a str,
    pub dirty: bool,
    pub has_map: bool,
    pub has_recording: bool,
    pub can_drag: bool,
}
impl Project<'_> {
    /// Images of it can be replaced.
    fn classic(&self) -> bool {
        self.active_skin.is_some()
    }
}

/// The switch of the colour editor, on the second combo colour.
pub fn first_colour() -> Id {
    Id::new(("skin-paint", paint::Spot::Combo(1))).with("kind")
}

impl Category {
    pub const ALL: [Self; 7] = [
        Self::Circles,
        Self::Sliders,
        Self::Spinners,
        Self::Cursor,
        Self::Sounds,
        Self::Elements,
        Self::Gameplay,
    ];
    fn icon(self) -> Drawing {
        match self {
            Self::Circles => drawing::CIRCLE,
            Self::Sliders => drawing::SLIDER,
            Self::Spinners => drawing::SPINNER,
            Self::Cursor => drawing::CURSOR,
            Self::Sounds => drawing::SOUND,
            Self::Elements => drawing::STAR,
            Self::Gameplay => drawing::GAMEPAD,
        }
    }
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Circles => tr("skin.circles"),
            Self::Sliders => tr("skin.sliders"),
            Self::Spinners => tr("skin.spinners"),
            Self::Cursor => tr("skin.cursor"),
            Self::Sounds => tr("skin.sounds"),
            Self::Elements => tr("skin.elements"),
            Self::Gameplay => tr("skin.hud"),
        }
    }
    /// What was changed in it.
    fn count(self, p: &Project<'_>) -> usize {
        let files = gallery::components(self).iter();
        let files = files.filter(|c| p.sources.components.contains(**c)).count();
        let more = match self {
            Self::Sounds => p.sources.sounds.len(),
            Self::Gameplay => p.sources.play.as_ref().map_or(0, SkinHud::changes),
            Self::Elements => {
                usize::from(p.editor.as_deref().is_some_and(|e| e.is_modified()))
                    + usize::from(!p.sources.edits.is_empty())
            }
            _ => 0,
        };
        settings::count(self, &p.sources.look) + files + more
    }
}

impl Panel {
    pub fn select_group(&mut self, index: usize) {
        self.selected = index;
        self.multi.clear();
        self.multi.push(index);
    }
    pub fn changed(&mut self) {
        self.detail = None;
        self.live_drag = None;
    }
    /// The next skin opens as this one was left.
    pub fn keep_view(&mut self, old: &Self) {
        self.time = old.time;
        self.show = old.show;
        self.backdrop = old.backdrop;
        self.speed = old.speed;
        self.playing = old.playing;
        self.keep_song(old);
        self.recorded = old.recorded;
        self.alone = old.alone;
        self.cut = old.cut;
        self.library = old.library;
        self.category = old.category;
    }
    pub fn open_versions(&mut self) {
        self.picker = Some(picker::List::Versions);
    }
    /// Nothing is in front of it: the bar above reacts.
    pub fn at_rest(&self, ctx: &Context) -> bool {
        !self.busy(ctx) && !self.desk.typing() && !ctx.wants_keyboard_input()
    }
    /// The bar leads somewhere else: what is not saved is asked about first.
    pub fn leave_for(&mut self, errand: crate::Errand, dirty: bool) {
        let way = if errand.interface() {
            Way::Interface
        } else {
            self.errand = Some(errand);
            Way::Bar
        };
        if dirty {
            self.ask = Some(Ask::Leave(way));
        } else {
            self.follow(way);
        }
    }
    /// The skin without the changes, on its own.
    pub fn compare_alone(&mut self) {
        self.original = true;
        self.alone = true;
    }
    /// Of the category that is open, for its guide.
    pub fn place(&self) -> usize {
        self.category as usize
    }
    /// Its parts are noted while they are drawn, for `drawn`.
    pub fn watches(&self) -> bool {
        self.category == Category::Gameplay
    }
    pub fn watch(ctx: &Context) {
        crate::arrange::watch(ctx);
    }
    pub fn drawn(&mut self, ctx: &Context) {
        self.desk.found(crate::arrange::parts(ctx));
    }
    /// The HUD of the choice under the pointer.
    pub fn tried_hud(&self) -> Option<Option<SkinHud>> {
        self.watches().then(|| self.desk.tried()).flatten()
    }

    pub fn show(&mut self, ctx: &Context, mut p: Project<'_>) -> (Intent, Option<Stage>) {
        use crate::shortcuts::Command as Cmd;
        let screen = ctx.screen_rect();
        let u = Grid::new(screen).unit;
        let under = screen.with_min_y(screen.top() + crate::topbar::taken(ctx));
        let id = Id::new("skin-workshop");
        if !p.classic() && self.category == Category::Elements {
            self.category = Category::Circles;
        }
        self.art_mode &= self.category == Category::Elements && p.editor.is_some();
        let before = Snapshot::take(&p);
        let hud = self.category == Category::Gameplay;
        if hud {
            let skin = &p.game.skin();
            let skin = if skin.active { &skin.name } else { "" };
            let own = p.sources.play.as_ref();
            self.desk.enter(ctx, p.settings, own, skin);
        }
        let mut intent = Intent::None;
        // Asked before what opens over it, which then closes first.
        let back = escape(ctx, id.with("escape"));
        let free = !self.busy(ctx) && !ctx.wants_keyboard_input();
        let tab = free && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
        if !self.message.is_empty() {
            let until = ctx.input(|i| i.time) + 6.;
            self.said = Some((std::mem::take(&mut self.message), until));
        }
        self.dropped(ctx, &p);
        let heard = self.advance(ctx, &mut p.until);
        // Said again by the time line while it is held.
        let grabbed = std::mem::take(&mut self.song.held);
        let mut stage = None;
        Area::new(id)
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .constrain(false)
            .default_size(screen.size())
            .fade_in(false)
            .sense(Sense::hover())
            .show(ctx, |ui| {
                ui.set_min_size(screen.size());
                ui.set_clip_rect(screen);
                if self.full {
                    stage = Some(self.scene(ui, &mut p, screen, u, &mut intent));
                    return;
                }
                let room = Room::new(under, u);
                let p2 = ui.painter();
                for rect in [
                    room.head,
                    room.left,
                    room.right,
                    room.bar,
                    screen.with_min_y(room.stage.bottom()),
                ] {
                    p2.rect_filled(rect, 0., BACKGROUND);
                }
                self.categories(ui, &p, room.left, u);
                if hud {
                    self.bar(ui, &p, room.bar, u);
                    let mut view = room.stage;
                    if self.library {
                        view.max.y -= Desk::share(room.stage);
                        let rest = room.stage.with_min_y(view.bottom());
                        self.desk.choices(ui, rest, u);
                    }
                    stage = Some(self.scene(ui, &mut p, view, u, &mut intent));
                    self.desk.inspector(ui, room.right, u);
                    spot::mark(ctx, "skin.settings", room.right, Form::Upright);
                } else if self.library && !self.art_mode {
                    let whole = room.bar.union(room.stage);
                    self.choices(ui, &mut p, whole, u);
                } else {
                    self.bar(ui, &p, room.bar, u);
                    stage = Some(self.scene(ui, &mut p, room.stage, u, &mut intent));
                }
                if !hud {
                    self.column(ui, &mut p, room.right, u, &mut intent);
                }
                self.header(ui, &mut p, room.head, u, &mut intent);
                self.foot(ui, &mut p, screen, u, &mut intent);
            });
        if hud {
            self.desk.over(ctx, u);
            if let Some(own) = self.desk.leave() {
                p.sources.play = own;
            }
        }
        self.lists(ctx, &mut p, under, u);
        self.question(ctx, &mut p, u, &mut intent);
        if back {
            self.step_back(&p, &mut intent);
        }
        if tab {
            // egui also moved the keyboard to a control.
            if let Some(id) = ctx.memory(|m| m.focused()) {
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
            self.act(3, &mut p, &mut intent);
        }
        if free {
            if Cmd::Reset.once(ctx) {
                self.act(0, &mut p, &mut intent);
            }
            if Cmd::Compare.once(ctx) {
                self.act(1, &mut p, &mut intent);
            }
            if Cmd::Save.once(ctx) && p.dirty {
                self.act(2, &mut p, &mut intent);
            }
            if Cmd::Full.once(ctx) {
                self.act(4, &mut p, &mut intent);
            }
            if Cmd::Preview.once(ctx) && !self.library {
                self.playing = !self.playing;
            }
            let [undo, redo] = bench::history_keys(ctx);
            if undo || redo {
                self.turn(&mut p, redo);
            }
        }
        self.answer(heard, grabbed && !self.song.held);
        self.notice(ctx, screen, u);
        let after = Snapshot::take(&p);
        let held = ctx.input(|i| i.pointer.any_down()) || self.desk.typing();
        self.history.follow(&after, held);
        let files = before.recipe != after.recipe || before.reads(&after);
        if matches!(intent, Intent::None) && files {
            intent = Intent::Refresh;
        }
        if before != after || self.playing {
            ctx.request_repaint();
        }
        (intent, stage)
    }

    fn busy(&self, ctx: &Context) -> bool {
        self.ask.is_some()
            || self.desk.asks()
            || self.picker.is_some()
            || Menu::is_open(ctx)
            || Select::is_open(ctx)
    }

    fn turn(&mut self, p: &mut Project<'_>, redo: bool) {
        let mut now = Snapshot::take(p);
        let done = if redo {
            self.history.redo(&mut now)
        } else {
            self.history.undo(&mut now)
        };
        if done {
            match now.apply(p) {
                Ok(()) => self.changed(),
                Err(why) => self.message = why,
            }
        }
    }

    fn categories(&mut self, ui: &Ui, p: &Project<'_>, area: Rect, u: f32) {
        let inner = area.shrink2(vec2(1.2 * u, u));
        let mut y = inner.top();
        for category in Category::ALL {
            if category == Category::Elements && !p.classic() {
                continue;
            }
            let cell = Rect::from_min_size(pos2(inner.left(), y), vec2(inner.width(), 5. * u));
            y += 5.4 * u;
            let on = self.category == category;
            let count = category.count(p);
            if bench::category(ui, cell, u, category.icon(), category.name(), count, on) && !on {
                self.category = category;
                self.open = None;
                self.art_mode = false;
                self.element.reset();
                if self.show != Show::Map {
                    self.time = 0.;
                }
            }
        }
        let all = inner.with_max_y(y - 0.4 * u);
        spot::mark(ui.ctx(), "skin.categories", all, Form::Upright);
    }

    fn header(&mut self, ui: &Ui, p: &mut Project<'_>, area: Rect, u: f32, intent: &mut Intent) {
        let changes: usize = Category::ALL.into_iter().map(|c| c.count(p)).sum();
        let note = picker::note(p.active_skin, changes);
        let head = bench::Head {
            skin: true,
            icon: drawing::BRUSH,
            name: p.skin,
            note: &note,
            open: self.picker.is_some(),
            changed: p.dirty,
            undo: self.history.can_undo(),
            redo: self.history.can_redo(),
            other: None,
        };
        match head.show(ui, area, u) {
            Some(HeadDo::Other) => {
                self.leave(p, Way::Interface);
                self.gone(intent);
            }
            Some(HeadDo::Picker) => {
                self.picker = self.picker.is_none().then_some(picker::List::Skins);
            }
            Some(HeadDo::Undo) => self.turn(p, false),
            Some(HeadDo::Redo) => self.turn(p, true),
            None => {}
        }
    }

    fn foot(&mut self, ui: &Ui, p: &mut Project<'_>, screen: Rect, u: f32, intent: &mut Intent) {
        footer::bar(ui, screen, u);
        let id = Id::new("skin-foot");
        let rgb = Color32::from_rgb;
        let library = if self.library {
            ("atelier.hide_library", drawing::WINDOW)
        } else {
            ("atelier.library", drawing::BOOK)
        };
        let tiles = [
            (
                "bench.reset",
                drawing::RETRY,
                rgb(102, 204, 255),
                "F2",
                self.category.count(p) > 0,
            ),
            (
                "bench.compare",
                drawing::EYE,
                rgb(140, 102, 255),
                "F3",
                !self.library,
            ),
            (
                "bench.save",
                drawing::CHECK,
                rgb(255, 102, 171),
                "Ctrl+S",
                p.dirty,
            ),
            (
                library.0,
                library.1,
                rgb(178, 255, 102),
                "Tab",
                !self.art_mode,
            ),
            (
                "bench.full",
                drawing::MONITOR,
                rgb(255, 153, 102),
                "F4",
                !self.library,
            ),
        ];
        for (i, (name, icon, color, key, enabled)) in tiles.into_iter().enumerate() {
            let area = footer::place(screen, u, i, tiles.len());
            if i == 1 {
                spot::mark(ui.ctx(), "skin.compare", area, Form::Leaning);
            }
            let tile = Tile {
                key,
                enabled,
                strong: i == 2 && p.dirty,
                open: i == 1 && self.original || i == 3 && self.library,
                ..Tile::new(id.with(i), tr(name), icon, color)
            };
            if tile.show(ui, area, u).0 {
                self.act(i, p, intent);
            }
        }
        if footer::back(ui, id.with("back"), footer::back_place(screen, u), u) {
            self.leave(p, Way::Out);
            self.gone(intent);
        }
    }

    fn act(&mut self, what: usize, p: &mut Project<'_>, intent: &mut Intent) {
        match what {
            0 => self.reset(p),
            1 if !self.library => {
                self.original = !self.original;
                self.cut = 0.5;
            }
            2 => *intent = Intent::Save,
            3 if !self.art_mode => {
                self.library = !self.library;
                self.original = false;
            }
            4 if !self.library => self.full = !self.full,
            _ => {}
        }
    }
    /// Everything of the category goes back to the skin.
    fn reset(&mut self, p: &mut Project<'_>) {
        settings::clear(self.category, &mut p.sources.look);
        for component in gallery::components(self.category) {
            p.sources.components.reset(*component);
        }
        self.open = None;
        if self.category == Category::Sounds {
            p.sources.sounds = SoundEdits::default();
        }
        if self.category == Category::Gameplay {
            p.sources.play = None;
            self.desk.let_go();
        }
        if self.category == Category::Elements {
            p.sources.edits = Edits::default();
            p.sources.progress_group = None;
            if let Some(editor) = &mut p.editor {
                editor.reset();
            }
            self.select_group(0);
            self.changed();
        }
    }

    /// Asks first when something would be lost.
    fn leave(&mut self, p: &Project<'_>, way: Way) {
        if p.dirty {
            self.ask = Some(Ask::Leave(way));
        } else {
            self.follow(way);
        }
    }
    fn follow(&mut self, way: Way) {
        match way {
            Way::Out | Way::Bar => self.ask = None,
            Way::Interface => self.interface = true,
            Way::Skin(path) => self.switch_skin = Some(path),
        }
        self.picker = None;
    }
    /// Nothing holds the player here.
    fn gone(&self, intent: &mut Intent) {
        if self.ask.is_none() {
            *intent = Intent::Close;
        }
    }

    fn question(&mut self, ctx: &Context, p: &mut Project<'_>, u: f32, intent: &mut Intent) {
        // Asked from the column on the left, which has no intent to give.
        let leaves = self.interface || self.errand.is_some();
        if leaves && self.ask.is_none() && *intent == Intent::None {
            *intent = Intent::Close;
        }
        let Some(mut ask) = self.ask.take() else {
            return;
        };
        if let Ask::Files(files) = &mut ask {
            match picker::files(ctx, u, files, p.classic()) {
                Answer::Waits => self.ask = Some(ask),
                Answer::Chosen(0) => {
                    let Ask::Files(files) = ask else { return };
                    self.import(p, files);
                }
                _ => {}
            }
            return;
        }
        let cancel = (tr("bench.cancel"), Tone::Normal);
        let question = match &mut ask {
            Ask::Leave(_) => Question {
                title: tr("bench.leave"),
                note: tr("bench.leave_note"),
                text: None,
                buttons: &[
                    (tr("bench.save"), Tone::Primary),
                    (tr("bench.discard"), Tone::Danger),
                    cancel,
                ],
            },
            Ask::Skin(name) => Question {
                title: tr("skin.new"),
                note: tr("skin.new_note"),
                text: Some(name),
                buttons: &[(tr("bench.save"), Tone::Primary), cancel],
            },
            Ask::Version(name) => Question {
                title: tr("skin.version"),
                note: tr("skin.version_note"),
                text: Some(name),
                buttons: &[(tr("bench.save"), Tone::Primary), cancel],
            },
            Ask::Files(_) => return,
        };
        let last = question.buttons.len() - 1;
        let chosen = match question.show(ctx, u) {
            Answer::Waits => {
                self.ask = Some(ask);
                return;
            }
            Answer::Chosen(i) if i < last => i,
            _ => {
                self.errand = None;
                return;
            }
        };
        match ask {
            Ask::Leave(way) => {
                let stays = matches!(way, Way::Skin(_));
                self.follow(way);
                *intent = match (chosen, stays) {
                    (0, true) => Intent::Save,
                    (0, false) => Intent::SaveAndClose,
                    (_, true) => Intent::None,
                    _ => Intent::Close,
                };
            }
            Ask::Skin(name) => self.new_skin = Some(name.trim().to_owned()),
            Ask::Version(name) => self.save_version = Some(name.trim().to_owned()),
            Ask::Files(_) => {}
        }
    }

    /// One press closes one thing.
    fn step_back(&mut self, p: &Project<'_>, intent: &mut Intent) {
        if self.live_drag.take().is_some() {
        } else if self.full {
            self.full = false;
        } else if self.library {
            self.library = false;
        } else if self.open.take().is_some() {
        } else if self.art_mode {
            self.art_mode = false;
        } else if self.watches() && self.desk.let_go() {
        } else {
            self.leave(p, Way::Out);
            self.gone(intent);
        }
    }

    fn notice(&mut self, ctx: &Context, screen: Rect, u: f32) {
        let now = ctx.input(|i| i.time);
        if self.said.as_ref().is_some_and(|said| now >= said.1) {
            self.said = None;
        }
        let Some((text, until)) = &self.said else {
            return;
        };
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(until - now));
        bench::notice(ctx, screen, u, text);
    }
}
