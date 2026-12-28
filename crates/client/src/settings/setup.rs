//! The first launch: language, beatmaps, look, skins, then how to play.
//! Adapted from FirstRunSetupOverlay. Shared folders are linked explicitly,
//! skins are indexed by path and scores stay local to each profile.
use super::{Settings, SettingsPanel};
use crate::library::ClientDialog;
use crate::{
    bench::{Answer, Question},
    library::compact_path,
    theme::*,
};
use egui::{
    Align2, Area, Color32, Context, Id, Key, Modifiers, Order, Painter, Rect, Sense, Ui, pos2, vec2,
};
use ritsu_contracts::clients::{Ask, State, Told};
use ritsu_contracts::{Action, LocalAction, Source, View};
use ritsu_framework::ui::{
    Grid, Label, Panel, Region,
    colors::HOVER,
    kit::{Button, Choice, Kind, Scroll, Switch},
    motion, press_with,
};
use ritsu_lang::{count, fill, tr};
use std::path::{Path, PathBuf};

const STEPS: [&str; 6] = [
    "setup.welcome",
    BEATMAPS,
    CLIENTS,
    "setup.look",
    SKINS,
    "setup.play",
];
const BEATMAPS: &str = "setup.beatmaps";
const CLIENTS: &str = "client.title";
const SKINS: &str = "setup.skins";
const MOTIONS: [&str; 4] = [
    "set.motion.none",
    "set.motion.light",
    "set.motion.normal",
    "set.motion.lively",
];
/// Of the card, in units.
const SIZE: egui::Vec2 = vec2(104., 74.);
const MARGIN: f32 = 5.;
/// The list of folders is not higher than this. The rest is scrolled.
const FOLDERS: f32 = 21.;
/// From one folder to the next one.
const ROW: f32 = 7.2;

pub(super) struct Wizard {
    first_run: bool,
    page: usize,
    stable: Option<PathBuf>,
    draft: Settings,
    /// The settings of the game when they were last looked at.
    seen: Settings,
    /// Where it was going, while it asks about the missing folder.
    alone: Option<Way>,
    /// It asked already.
    warned: bool,
    /// The other clients were looked for.
    looked: bool,
}

/// What changed in the game since `seen`, an import, goes over the choices made
/// here. Everything else stays as it was chosen.
fn follow_import(draft: &mut Settings, seen: &Settings, now: &Settings) {
    let value = |s: &Settings| serde_json::to_value(s).ok();
    let (Some(mut to), Some(old), Some(new)) = (value(draft), value(seen), value(now)) else {
        return;
    };
    if let (Some(to), Some(new)) = (to.as_object_mut(), new.as_object()) {
        for (name, value) in new {
            if old.get(name) != Some(value) {
                to.insert(name.clone(), value.clone());
            }
        }
    }
    let Ok(mut to) = serde_json::from_value::<Settings>(to) else {
        return;
    };
    // These are not in the same file.
    to.map_offset_ms = now.map_offset_ms;
    to.native_keys = now.native_keys.clone();
    *draft = to;
}

/// Where osu!stable keeps its skins, when it is installed in its usual place.
pub fn stable_skins() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .map(|dir| dir.join("osu!").join("Skins"))
        .filter(|dir| dir.is_dir())
}

/// Where the buttons at the bottom lead.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Way {
    Leave,
    Back,
    Next,
}

impl SettingsPanel {
    pub(crate) fn begin_setup(&mut self, first_run: bool) {
        if !self.open {
            return;
        }
        self.wizard = Some(Wizard {
            first_run,
            page: 0,
            stable: stable_skins(),
            draft: self.host.now.clone(),
            seen: self.host.now.clone(),
            alone: None,
            warned: false,
            looked: false,
        });
    }

    pub(crate) fn show_setup(
        &mut self,
        ctx: &Context,
        view: &View<'_>,
        others: &ClientDialog,
    ) -> Option<Action> {
        let wizard = self.wizard.as_mut()?;
        if wizard.seen != *view.settings {
            follow_import(&mut wizard.draft, &wizard.seen, view.settings);
            wizard.seen = view.settings.clone();
        }
        // The choices of the first page are seen at once.
        crate::follow(ctx, &wizard.draft);
        let mut command = Action::None;
        let message = match view.error {
            Some(error) => Some((error, RED)),
            None if STEPS[wizard.page] == SKINS => Some((&*self.host.local.message, LIME)),
            None => None,
        };
        let message = message.filter(|(text, _)| !text.is_empty());
        let mut way = wizard.show(ctx, view, others, message, &mut command);
        if wizard.alone.is_some() {
            way = wizard.ask(ctx);
        } else {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                way = Some(Way::Leave);
            }
            if way.is_some_and(|way| wizard.leaves_alone(way, view)) {
                wizard.alone = way.take();
                ctx.request_repaint();
            }
        }
        let last = wizard.page == STEPS.len() - 1;
        match way {
            Some(Way::Back) => wizard.page -= 1,
            Some(Way::Next) if !last => wizard.page += 1,
            Some(way) => {
                let wizard = self.wizard.take()?;
                let kept = way == Way::Next;
                if wizard.first_run {
                    // Leaving early keeps what was already chosen.
                    self.open = false;
                    command = Action::Settings(wizard.draft);
                } else if kept {
                    self.host.now = wizard.draft;
                    self.select_category("appearance");
                }
            }
            None => {}
        }
        if way.is_some() {
            ctx.request_repaint();
        }
        Some(command)
    }
}

/// A page, filled from the top.
struct Page<'a> {
    ui: &'a Ui,
    area: Rect,
    u: f32,
    y: f32,
}

impl Page<'_> {
    fn next(&mut self, height: f32, gap: f32) -> Rect {
        let size = vec2(self.area.width(), height * self.u);
        let rect = Rect::from_min_size(pos2(self.area.left(), self.y), size);
        self.y = rect.bottom() + gap * self.u;
        rect
    }
    fn text(&mut self, text: &str, color: Color32) {
        let label = Label::new(1.7 * self.u, color);
        for line in label.lines(self.ui.ctx(), text, self.area.width()) {
            let cell = self.next(2.5, 0.);
            self.text_line(cell, &line, color);
        }
        self.y += 1.2 * self.u;
    }
    fn text_line(&self, cell: Rect, text: &str, color: Color32) {
        Label::new(1.7 * self.u, color).paint(
            self.ui.painter(),
            Region::new(cell),
            Align2::LEFT_CENTER,
            text,
        );
    }
    fn head(&mut self, text: &str) {
        let cell = self.next(2.8, 0.4);
        let label = Label::new(1.8 * self.u, TEXT).bold();
        label.paint(
            self.ui.painter(),
            Region::new(cell),
            Align2::LEFT_CENTER,
            text,
        );
    }
    fn switch(&mut self, key: &'static str, name: &'static str, value: &mut bool) {
        let cell = self.next(3.4, 0.5);
        Switch::new(tr(name)).show(self.ui, Id::new(("setup", key)), cell, self.u, value);
    }
    /// Buttons of one line, from the left.
    fn button(&self, line: Rect, x: &mut f32, name: &str, kind: Kind) -> bool {
        self.enabled_button(line, x, name, kind, true)
    }
    fn enabled_button(
        &self,
        line: Rect,
        x: &mut f32,
        name: &str,
        kind: Kind,
        enabled: bool,
    ) -> bool {
        let u = self.u;
        let wide = Label::new(1.7 * u, TEXT)
            .bold()
            .measure(self.ui.ctx(), name);
        let width = wide.x + 4. * u;
        let place = Rect::from_min_size(line.min + vec2(*x, 0.), vec2(width, 3.8 * u));
        *x += width + u;
        let id = Id::new(("setup", name));
        Button::new(name, kind)
            .enabled(enabled)
            .show(self.ui, id, place, u)
            .clicked
    }
}

impl Wizard {
    /// Whether this goes past the folders with none linked.
    fn leaves_alone(&self, way: Way, view: &View<'_>) -> bool {
        let linked = view.lazer_linked.is_some() || !view.sources.is_empty() || view.lazer_busy;
        let past = match way {
            Way::Leave => self.page <= 1,
            Way::Next => STEPS[self.page] == BEATMAPS,
            Way::Back => false,
        };
        self.first_run && !self.warned && !linked && past
    }

    /// Without a folder, the beatmaps of the player are not there.
    fn ask(&mut self, ctx: &Context) -> Option<Way> {
        let enter = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        let question = Question {
            title: tr("setup.alone"),
            note: tr("setup.alone_note"),
            text: None,
            buttons: &[
                (tr("setup.alone_go"), Kind::Normal),
                (tr("setup.alone_link"), Kind::Primary),
            ],
        };
        let answer = question.show(ctx, Grid::new(ctx.screen_rect()).unit);
        // The card comes to the top on every frame, and the question with it.
        let layer = |id| egui::LayerId::new(Order::Foreground, Id::new(id));
        ctx.set_sublayer(layer("setup-wizard"), layer("bench-question"));
        match answer {
            Answer::Chosen(0) => {
                self.warned = true;
                return self.alone.take();
            }
            Answer::Cancel => self.alone = None,
            Answer::Waits if !enter => {}
            Answer::Waits | Answer::Chosen(_) => {
                self.alone = None;
                self.page = 1;
            }
        }
        ctx.request_repaint();
        None
    }

    fn show(
        &mut self,
        ctx: &Context,
        view: &View<'_>,
        others: &ClientDialog,
        message: Option<(&str, Color32)>,
        command: &mut Action,
    ) -> Option<Way> {
        let way = card(ctx, STEPS[self.page], |page, inner| {
            self.progress(page.ui.painter(), inner, page.u);
            match self.page {
                0 => self.welcome(page),
                1 => beatmaps(page, view, command),
                2 if !self.looked => {
                    self.looked = true;
                    *command = Action::Client(Ask::Look);
                }
                2 => {
                    let ready = !others.state.reading && !view.lazer_busy;
                    import(page, &others.state, ready, others.pick, true, command);
                }
                3 => self.look(page),
                4 => self.skins(page, command),
                _ => self.play(page),
            }
            if let Some((text, color)) = message {
                page.text(text, color);
            }
            let ready = !view.lazer_busy && !(self.page == 2 && others.state.reading);
            self.buttons(page.ui, inner, page.u, ready)
        });
        way.filter(|_| matches!(command, Action::None))
    }

    fn progress(&self, p: &Painter, inner: Rect, u: f32) {
        let gap = 0.8 * u;
        let step = (inner.width() + gap) / STEPS.len() as f32;
        for i in 0..STEPS.len() {
            let min = inner.min + vec2(i as f32 * step, 0.);
            let bar = Rect::from_min_size(min, vec2(step - gap, 0.6 * u));
            p.rect_filled(bar, 0.3 * u, if i <= self.page { PINK } else { CONTROL });
        }
    }

    fn buttons(&self, ui: &Ui, inner: Rect, u: f32, ready: bool) -> Option<Way> {
        let mut way = None;
        let place = |x: f32, width: f32| {
            Rect::from_min_size(
                pos2(inner.left() + x * u, inner.bottom() - 4.2 * u),
                vec2(width, 4.2) * u,
            )
        };
        let last = self.page == STEPS.len() - 1;
        let wide = inner.width() / u;
        let (leave, next) = match (self.first_run, last) {
            (true, true) => ("setup.skip", "setup.start"),
            (false, true) => ("set.cancel", "setup.keep"),
            (true, false) => ("setup.skip", "setup.next"),
            (false, false) => ("set.cancel", "setup.next"),
        };
        let button = |name: &'static str, kind, rect, enabled| {
            let id = Id::new(("setup-way", name));
            let button = Button::new(tr(name), kind).enabled(enabled);
            button.show(ui, id, rect, u).clicked
        };
        if button(leave, Kind::Normal, place(0., 16.), true) {
            way = Some(Way::Leave);
        }
        if self.page > 0 && button("select.back", Kind::Normal, place(wide - 37., 14.), true) {
            way = Some(Way::Back);
        }
        // Enter goes on, unless it is for the control that has the focus.
        let free = self.alone.is_none() && ui.memory(|m| m.focused().is_none());
        let enter = free && ready && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        if button(next, Kind::Primary, place(wide - 22., 22.), ready) || enter {
            way = Some(Way::Next);
        }
        way
    }

    fn welcome(&mut self, page: &mut Page<'_>) {
        page.text(tr("setup.hello"), SECONDARY);
        page.head(tr("setup.language"));
        self.languages(page);
        page.head(tr("set.part.reading.name"));
        let draft = &mut self.draft;
        page.switch("larger", "set.larger_text.name", &mut draft.larger_text);
        page.switch("clearer", "set.clearer_text.name", &mut draft.clearer_text);
        page.y += 1.2 * page.u;
        page.head(tr("set.motion.name"));
        let names = MOTIONS.map(tr);
        let line = page.next(3.6, 0.);
        let mut level = draft.motion_level();
        let choice = Choice::new(&names);
        if choice.show(page.ui, Id::new("setup-motion"), line, page.u, &mut level) {
            draft.set_motion_level(level);
        }
    }

    /// Every language under its own name, so that no one has to read another one.
    fn languages(&mut self, page: &mut Page<'_>) {
        const COLUMNS: usize = 4;
        const STEP: egui::Vec2 = vec2(0.8, 4.2);
        let u = page.u;
        let rows = ritsu_lang::all().count().div_ceil(COLUMNS) as f32;
        let area = page.next(rows * STEP.y - STEP.x, 2.2);
        let width = (area.width() + STEP.x * u) / COLUMNS as f32;
        for (i, (code, name)) in ritsu_lang::all().enumerate() {
            let at = vec2(
                (i % COLUMNS) as f32 * width,
                (i / COLUMNS) as f32 * STEP.y * u,
            );
            let size = vec2(width - STEP.x * u, (STEP.y - STEP.x) * u);
            let cell = Rect::from_min_size(area.min + at, size);
            let shape = Panel::new(SURFACE).rounded(0.8 * u);
            let id = Id::new(("setup-language", code));
            let hit = press_with(page.ui, id, &shape, cell, Sense::CLICK);
            let chosen = self.draft.language == code;
            let fill = SURFACE.lerp_to_gamma(HOVER, 0.5 * hit.hover);
            let mut shape = Panel::new(fill).rounded(0.8 * u);
            if chosen || hit.response.has_focus() {
                shape = shape.ring(0.25 * u, if chosen { PINK } else { LILAC });
            }
            let p = page.ui.painter();
            shape.paint(p, Region::new(cell));
            let ink = if chosen { PINK } else { TEXT };
            let label = Label::new(1.6 * u, ink).bold();
            let room = Region::new(cell.shrink2(vec2(0.6 * u, 0.)));
            label.paint(p, room, Align2::CENTER_CENTER, name);
            if hit.clicked {
                self.draft.language = code.into();
            }
        }
    }

    fn look(&mut self, page: &mut Page<'_>) {
        page.text(tr("setup.look_about"), SECONDARY);
        let u = page.u;
        let row = page.next(30., 1.6);
        let width = (row.width() - 4. * u) / 3.;
        let current = self.draft.interface.name().to_owned();
        for (i, name) in ["Ritsu", "Lazer", "Stable"].into_iter().enumerate() {
            let min = row.min + vec2(i as f32 * (width + 2. * u), 0.);
            let card = Rect::from_min_size(min, vec2(width, row.height()));
            let shape = Panel::new(SURFACE).rounded(u);
            let id = Id::new(("setup-look", i));
            let hit = press_with(page.ui, id, &shape, card, Sense::CLICK);
            let p = page.ui.painter();
            let chosen = current == name;
            let fill = SURFACE.lerp_to_gamma(HOVER, 0.5 * hit.hover);
            let shape = Panel::new(fill).rounded(u);
            if chosen || hit.response.has_focus() {
                let ink = if chosen { PINK } else { LILAC };
                shape.ring(0.3 * u, ink).paint(p, Region::new(card));
            } else {
                shape.paint(p, Region::new(card));
            }
            let picture = Rect::from_min_size(
                card.min + vec2(u, u),
                vec2(width - 2. * u, (width - 2. * u) * 0.5625),
            );
            sketch(p, picture, i);
            let left = card.left() + 1.2 * u;
            let title = pos2(left, picture.bottom() + 2.4 * u);
            Label::new(2. * u, if chosen { PINK } else { TEXT })
                .bold()
                .at(p, title, Align2::LEFT_CENTER, name);
            let about = Label::new(1.5 * u, SECONDARY);
            let text = tr(["setup.ritsu", "setup.lazer", "setup.stable"][i]);
            for (n, line) in about
                .lines(page.ui.ctx(), text, width - 2.4 * u)
                .iter()
                .enumerate()
            {
                let at = pos2(left, title.y + (2.4 + 2.1 * n as f32) * u);
                about.at(p, at, Align2::LEFT_CENTER, line);
            }
            if hit.clicked {
                self.draft.choose_interface(name);
            }
        }
        page.text(tr("setup.look_later"), SECONDARY);
    }

    fn skins(&mut self, page: &mut Page<'_>, command: &mut Action) {
        page.text(tr("setup.skins_about"), SECONDARY);
        if let Some(path) = &self.stable {
            page.head(tr("source.chosen"));
            folder(page, path);
        } else {
            page.text(tr("setup.skins_choose"), TEXT);
        }
        let line = page.next(3.8, 2.);
        let mut x = 0.;
        if let Some(path) = &self.stable
            && page.button(line, &mut x, tr("setup.skins_add"), Kind::Primary)
        {
            *command = Action::Local(LocalAction::IndexSkins(path.clone()));
        }
        if page.button(line, &mut x, tr("source.choose"), Kind::Normal)
            && let Some(path) = rfd::FileDialog::new()
                .set_title(tr("setup.skins_pick"))
                .pick_folder()
        {
            self.stable = Some(path);
        }
    }

    fn play(&mut self, page: &mut Page<'_>) {
        let label = |key: u16| ritsu_framework::keyboard::label(key);
        let [a, b] = self.draft.keys.map(label);
        page.text(&fill("setup.keys", &[("a", &a), ("b", &b)]), TEXT);
        let draft = &mut self.draft;
        page.switch("mouse", "setup.mouse", &mut draft.mouse_buttons);
        page.switch("fullscreen", "set.fullscreen.name", &mut draft.fullscreen);
        page.y += 1.6 * page.u;
        page.head(tr("setup.ready"));
        let key = |command: crate::shortcuts::Command| command.binding(draft).label();
        let find = key(crate::shortcuts::Command::Find);
        let settings = key(crate::shortcuts::Command::Settings);
        let text = fill("setup.after", &[("find", &find), ("settings", &settings)]);
        page.text(&text, SECONDARY);
    }
}

/// One folder, by its path.
fn folder(page: &mut Page<'_>, path: &Path) {
    let u = page.u;
    let row = page.next(4.4, 0.8);
    let p = page.ui.painter();
    Panel::new(SURFACE)
        .rounded(0.8 * u)
        .paint(p, Region::new(row));
    let full = path.display().to_string();
    let at = pos2(row.left() + 1.6 * u, row.center().y);
    Label::new(1.7 * u, TEXT).at(p, at, Align2::LEFT_CENTER, &compact_path(&full));
}

/// What is said of a folder that is in use.
pub fn source_state(source: &Source) -> String {
    if source.reading {
        return tr("source.reading").into();
    }
    if let Some(error) = source.error {
        return tr(error).into();
    }
    let mut text = count("source.maps", source.maps);
    if source.twins > 0 {
        text += " · ";
        text += &count("source.twins", source.twins);
    }
    text
}

/// A folder of the list, what is said of it, and what its button does.
struct Place<'a> {
    path: &'a Path,
    state: String,
    ink: Color32,
    button: &'static str,
    action: Action,
}

fn places<'a>(view: &View<'a>) -> Vec<Place<'a>> {
    let mut all = vec![];
    if let Some(path) = view.lazer_linked {
        all.push(Place {
            path,
            state: tr("source.main").into(),
            ink: LIME,
            button: "source.remove",
            action: Action::UnlinkLazer,
        });
    }
    for source in view.sources {
        all.push(Place {
            path: &source.path,
            state: source_state(source),
            ink: if source.error.is_some() { RED } else { LIME },
            button: "source.remove",
            action: Action::RemoveSource(source.path.clone()),
        });
    }
    for path in view.lazer_detected {
        if all.iter().any(|place| place.path == path) {
            continue;
        }
        all.push(Place {
            path,
            state: tr("source.unused").into(),
            ink: SECONDARY,
            button: "setup.link",
            action: Action::AddSource(path.clone()),
        });
    }
    all
}

fn beatmaps(page: &mut Page<'_>, view: &View<'_>, command: &mut Action) {
    page.text(tr("source.about"), SECONDARY);
    if view.lazer_busy {
        page.text(tr("source.reading"), TEXT);
        return;
    }
    let places = places(view);
    if places.is_empty() {
        page.text(tr("source.none"), TEXT);
    } else {
        page.head(tr("source.folders"));
        // Once one is linked, going on is the next step.
        let unused = places.iter().all(|place| place.ink == SECONDARY);
        let kind = if unused { Kind::Primary } else { Kind::Normal };
        let rows = places.into_iter().map(|place| FolderRow {
            title: compact_path(&place.path.display().to_string()),
            detail: place.state,
            ink: place.ink,
            buttons: [(
                Id::new(("setup-link", place.path)),
                place.button,
                place.action,
            )],
        });
        if let Some(action) = folders(page, Id::new("setup-folders"), rows, kind, true) {
            *command = action;
        }
    }
    let line = page.next(3.8, 1.8);
    if page.button(line, &mut 0., tr("source.add"), Kind::Normal)
        && let Some(path) = rfd::FileDialog::new()
            .set_title(tr("source.pick"))
            .pick_folder()
    {
        *command = Action::AddSource(path);
    }
    if view.lazer_linked.is_none() && view.sources.is_empty() {
        page.text(tr("setup.or_download"), SECONDARY);
    }
}

struct FolderRow<const N: usize> {
    title: String,
    detail: String,
    ink: Color32,
    buttons: [(Id, &'static str, Action); N],
}

fn folders<const N: usize>(
    page: &mut Page<'_>,
    id: Id,
    rows: impl ExactSizeIterator<Item = FolderRow<N>>,
    kind: Kind,
    enabled: bool,
) -> Option<Action> {
    let u = page.u;
    let content = (rows.len() as f32 * ROW - 0.8) * u;
    let area = page.next((content / u).min(FOLDERS), 1.4);
    let ui = page.ui;
    let mut scroll = Scroll::load(ui, id);
    scroll.update(ui, id, area, content, u);
    scroll.save(ui, id);
    // The same controls, cut at the edges of the list.
    let clip = area.intersect(ui.clip_rect());
    let mut child = Ui::new(
        ui.ctx().clone(),
        id.with("rows"),
        egui::UiBuilder::new()
            .layer_id(ui.layer_id())
            .max_rect(area),
    );
    child.set_clip_rect(clip);
    let ui = &child;
    let wide = area.width()
        - if content > area.height() + 0.5 {
            1.4 * u
        } else {
            0.
        };
    let mut asked = None;
    let first = (scroll.offset() / (ROW * u)) as usize;
    for (i, place) in rows.enumerate().skip(first) {
        let top = area.top() + i as f32 * ROW * u - scroll.offset();
        let row = Rect::from_min_size(pos2(area.left(), top), vec2(wide, (ROW - 0.8) * u));
        if top >= area.bottom() {
            break;
        }
        if !row.intersects(area) {
            continue;
        }
        let p = ui.painter();
        Panel::new(SURFACE)
            .rounded(0.8 * u)
            .paint(p, Region::new(row));
        let label = Label::new(1.7 * u, TEXT).bold();
        let widths = place
            .buttons
            .each_ref()
            .map(|(_, key, _)| label.measure(ui.ctx(), tr(key)).x + 4. * u);
        let mut x = row.right() - widths.iter().sum::<f32>() - N as f32 * u;
        let line = |y: f32| {
            Region::new(Rect::from_min_max(
                pos2(row.left() + 1.6 * u, row.top() + (y - 1.2) * u),
                pos2(x - u, row.top() + (y + 1.2) * u),
            ))
        };
        Label::new(1.7 * u, TEXT).paint(p, line(2.1), Align2::LEFT_CENTER, &place.title);
        Label::new(1.45 * u, place.ink).paint(p, line(4.5), Align2::LEFT_CENTER, &place.detail);
        for ((id, key, action), width) in place.buttons.into_iter().zip(widths) {
            let center = pos2(x + 0.5 * width, row.center().y);
            let cell = Rect::from_center_size(center, vec2(width, 3.4 * u));
            if Button::new(tr(key), kind)
                .enabled(enabled)
                .show(ui, id, cell, u)
                .clicked
            {
                asked = Some(action);
            }
            x += width + u;
        }
    }
    asked
}

fn client_result(told: &Told) -> (String, Color32) {
    let text = match told {
        Told::Settings(0) => tr("client.same").into(),
        Told::Settings(n) => count("client.taken", *n),
        Told::Collections { made: 0, .. } => tr("client.no_collections").into(),
        Told::Collections {
            made,
            maps,
            missing,
        } => {
            let mut line = count("client.made", *made);
            line += " · ";
            line += &count("client.maps", *maps);
            if *missing > 0 {
                line += " · ";
                line += &count("client.missing", *missing);
            }
            line
        }
        Told::NoClient => return (tr("client.empty").into(), SECONDARY),
        Told::Undone => tr("client.undone").into(),
        Told::Failed(why) => return (ritsu_lang::said(why), RED),
    };
    (text, LIME)
}

/// The other clients, what can be taken from them and how it went.
fn import(
    page: &mut Page<'_>,
    state: &State,
    ready: bool,
    pick: fn(&'static str) -> Option<PathBuf>,
    undo: bool,
    command: &mut Action,
) {
    page.text(tr("client.about"), SECONDARY);
    if state.clients.is_empty() {
        page.text(tr("client.none"), TEXT);
    } else {
        let rows = state.clients.iter().enumerate().map(|(i, found)| {
            let button = |key, ask| (Id::new((key, i)), key, Action::Client(ask));
            FolderRow {
                title: found.name.clone(),
                detail: compact_path(&found.path.display().to_string()),
                ink: SECONDARY,
                buttons: [
                    button("client.settings", Ask::Settings(i)),
                    button("client.collections", Ask::Collections(i)),
                ],
            }
        });
        if let Some(action) = folders(page, Id::new("client-folders"), rows, Kind::Normal, ready) {
            *command = action;
        }
    }
    let line = page.next(3.8, 1.8);
    let mut x = 0.;
    if page.enabled_button(line, &mut x, tr("client.folder"), Kind::Normal, ready)
        && let Some(path) = pick("client.pick")
    {
        *command = Action::Client(Ask::Folder(path));
    }
    if undo
        && state.can_undo
        && page.enabled_button(line, &mut x, tr("client.undo"), Kind::Normal, ready)
    {
        *command = Action::Client(Ask::Undo);
    }
    let message = page.next(2.5, 0.);
    if !ready {
        page.text_line(message, tr("client.reading"), TEXT);
    } else if let Some(told) = &state.told {
        let (text, ink) = client_result(told);
        page.text_line(message, &text, ink);
    }
}

pub(crate) fn clients(
    ctx: &Context,
    state: &State,
    busy: bool,
    pick: fn(&'static str) -> Option<PathBuf>,
    command: &mut Action,
) -> bool {
    let mut open = true;
    let ready = !state.reading && !busy;
    card(ctx, "client.title", |page, inner| {
        import(page, state, ready, pick, false, command);
        let u = page.u;
        let line = Rect::from_min_size(
            pos2(inner.left(), inner.bottom() - 3.8 * u),
            vec2(inner.width(), 3.8 * u),
        );
        let mut x = 0.;
        if page.button(line, &mut x, tr("prof.close"), Kind::Primary) {
            open = false;
        }
        if state.can_undo
            && page.enabled_button(line, &mut x, tr("client.undo"), Kind::Normal, ready)
        {
            *command = Action::Client(Ask::Undo);
        }
    });
    open && !ritsu_framework::ui::escape(ctx, Id::new("setup-clients"))
}

/// The folders of the beatmaps, on a card of their own. Returns whether it
/// stays open.
pub(crate) fn sources(ctx: &Context, view: &View<'_>, command: &mut Action) -> bool {
    let mut open = true;
    card(ctx, "source.title", |page, inner| {
        beatmaps(page, view, command);
        if let Some(error) = view.error {
            page.text(error, RED);
        }
        let u = page.u;
        let line = Rect::from_min_size(
            pos2(inner.left(), inner.bottom() - 3.8 * u),
            vec2(inner.width(), 3.8 * u),
        );
        let used = view.lazer_linked.is_some() || !view.sources.is_empty();
        let mut x = 0.;
        if page.button(line, &mut x, tr("prof.close"), Kind::Primary) {
            open = false;
        }
        if used && !view.lazer_busy && page.button(line, &mut x, tr("source.refresh"), Kind::Normal)
        {
            *command = Action::RefreshLazer;
        }
    });
    open && !ritsu_framework::ui::escape(ctx, Id::new("setup-sources"))
}

/// A card in the middle of the screen, over a veil.
fn card<T>(ctx: &Context, title: &'static str, draw: impl FnOnce(&mut Page<'_>, Rect) -> T) -> T {
    let screen = ctx.screen_rect();
    let u = Grid::new(screen).unit;
    let come = motion::pop(ctx, Id::new("setup-come"), 0);
    let layer = egui::LayerId::new(Order::Foreground, Id::new("setup-wizard"));
    let mut start = None;
    // The settings under it are drawn just before.
    ctx.move_to_top(egui::LayerId::new(
        Order::Foreground,
        Id::new("setup-wizard"),
    ));
    let card = Rect::from_center_size(screen.center(), SIZE * u);
    let out = Area::new(Id::new("setup-wizard"))
        .order(Order::Foreground)
        .fixed_pos(screen.min)
        .constrain(false)
        .fade_in(false)
        .show(ctx, |ui| {
            ui.allocate_rect(screen, Sense::CLICK);
            ui.multiply_opacity(come.shown);
            let p = ui.painter();
            p.rect_filled(screen, 0., Color32::from_rgba_unmultiplied(11, 10, 18, 176));
            start = Some(motion::mark(ctx, layer));
            Panel::new(BACKGROUND)
                .rounded(1.4 * u)
                .shadow(vec2(0., u), 4. * u, Color32::from_black_alpha(170))
                .paint(p, Region::new(card));
            let inner = card.shrink(MARGIN * u);
            let place =
                Rect::from_min_size(inner.min + vec2(0., 2.4 * u), vec2(inner.width(), 4.4 * u));
            Label::new(3.2 * u, TEXT).bold().paint(
                p,
                Region::new(place),
                Align2::LEFT_CENTER,
                tr(title),
            );
            // Each page comes in from the side.
            let page = motion::come(ctx, Id::new("setup-page"), title, 0., 0.3, 0.5);
            let mut page = Page {
                ui,
                area: inner.translate(vec2(6. * u * page.left, 0.)),
                u,
                y: place.bottom() + 1.6 * u,
            };
            draw(&mut page, inner)
        })
        .inner;
    if let Some(start) = start {
        motion::place(ctx, layer, start, come.zoom(0.7, card.center()));
    }
    out
}

/// The results of each look in a few shapes.
fn sketch(p: &Painter, area: Rect, look: usize) {
    let s = area.width() / 160.;
    let at = |x: f32, y: f32, w: f32, h: f32| {
        Rect::from_min_size(area.min + vec2(x, y) * s, vec2(w, h) * s)
    };
    let sky = Color32::from_rgb(62, 66, 98);
    p.rect_filled(area, 4. * s, sky);
    let dot = |x: f32, y: f32, r: f32| {
        let center = area.min + vec2(x, y) * s;
        p.circle_filled(center, r * s, BACKGROUND);
        p.circle_stroke(center, r * s, (3. * s, LIME));
    };
    let bar = |x, y, w, color| p.rect_filled(at(x, y, w, 3.), 1.5 * s, color);
    match look {
        0 => {
            p.rect_filled(at(0., 6., 82., 50.), 3. * s, BACKGROUND);
            bar(6., 13., 34., TEXT);
            bar(6., 24., 52., PINK);
            for i in 0..4 {
                bar(6. + 18. * i as f32, 42., 13., [CYAN, LIME, BLUE, RED][i]);
            }
            dot(122., 31., 19.);
            p.rect_filled(at(0., 62., 160., 22.), 0., BACKGROUND);
            bar(6., 72., 148., GOLD);
        }
        1 => {
            p.rect_filled(at(52., 6., 56., 54.), 3. * s, BACKGROUND);
            dot(80., 25., 13.);
            bar(62., 43., 36., TEXT);
            for i in 0..4 {
                bar(57. + 12. * i as f32, 52., 9., [CYAN, LIME, BLUE, RED][i]);
            }
            for x in [22., 114.] {
                p.rect_filled(at(x, 18., 24., 34.), 3. * s, SURFACE);
            }
            p.rect_filled(at(6., 65., 148., 19.), 3. * s, BACKGROUND);
        }
        _ => {
            p.rect_filled(at(0., 0., 160., 12.), 0., Color32::BLACK);
            bar(4., 4.5, 50., TEXT);
            p.rect_filled(at(3., 16., 88., 48.), 0., BACKGROUND);
            for i in 0..3 {
                let y = 24. + 13. * i as f32;
                bar(9., y, 11., [CYAN, LIME, BLUE][i]);
                bar(24., y, 16., TEXT);
                bar(52., y, 11., [CYAN, LIME, RED][i]);
                bar(67., y, 16., TEXT);
            }
            p.rect_filled(at(36., 68., 54., 17.), 0., BACKGROUND);
            bar(40., 73., 46., LIME);
            let center = area.min + vec2(126., 42.) * s;
            Label::new(50. * s, LIME)
                .bold()
                .at(p, center, Align2::CENTER_CENTER, "A");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song_select::tests::select_view;
    use ritsu_contracts::Stats;
    use ritsu_framework::ui::painted;

    /// Every page, in every language, with usual and larger texts.
    #[test]
    fn every_page_fits_its_card() {
        let folders = ["C:/Users/someone/AppData/Roaming/osu", "D:/Games/osu"].map(PathBuf::from);
        for (code, _) in ritsu_lang::all() {
            for size in [vec2(1920., 1080.), vec2(1024., 768.)] {
                for (page, larger) in (0..STEPS.len()).flat_map(|p| [(p, false), (p, true)]) {
                    let mut settings = Settings {
                        language: code.into(),
                        larger_text: larger,
                        reduce_motion: true,
                        ..Default::default()
                    };
                    settings.menu_motion = false;
                    let stats = Stats::default();
                    let mut view = select_view(&[], &settings, &stats);
                    view.lazer_detected = &folders;
                    view.lazer_linked = Some(&folders[1]);
                    let sources = [
                        Source {
                            path: "E:/osu!/Songs".into(),
                            maps: 12_345,
                            twins: 678,
                            ..Default::default()
                        },
                        Source {
                            path: "F:/Old".into(),
                            error: Some("source.unreadable"),
                            ..Default::default()
                        },
                    ];
                    view.sources = &sources;
                    let mut wizard = Wizard {
                        first_run: true,
                        page,
                        stable: Some(folders[0].join("Skins")),
                        draft: settings.clone(),
                        seen: settings.clone(),
                        alone: (page == 1).then_some(Way::Next),
                        warned: false,
                        looked: true,
                    };
                    let found = |name: &str| ritsu_contracts::clients::Found {
                        name: name.into(),
                        path: folders[0].clone(),
                    };
                    let others = ClientDialog {
                        state: State {
                            clients: ["osu!lazer", "Torii", "Ritsu C#", "osu!stable"]
                                .map(found)
                                .into(),
                            told: Some(Told::Collections {
                                made: 128,
                                maps: 12_345,
                                missing: 1_234,
                            }),
                            can_undo: true,
                            ..Default::default()
                        },
                        ..Default::default()
                    };
                    let ctx = Context::default();
                    painted(&ctx);
                    ritsu_lang::with(code, || {
                        for _ in 0..2 {
                            painted(&ctx);
                            let screen = Rect::from_min_size(egui::Pos2::ZERO, size);
                            let input = egui::RawInput {
                                screen_rect: Some(screen),
                                ..Default::default()
                            };
                            let _ = ctx.run(input, |ctx| {
                                crate::follow(ctx, &settings);
                                if page == 1 && larger {
                                    super::sources(ctx, &view, &mut Action::None);
                                } else {
                                    wizard.show(ctx, &view, &others, None, &mut Action::None);
                                }
                            });
                        }
                    });
                    crate::follow(&ctx, &Settings::default());
                    let texts = painted(&ctx);
                    assert!(texts.len() > 6);
                    let card = Rect::from_center_size(
                        (size * 0.5).to_pos2(),
                        SIZE * Grid::new(Rect::from_min_size(egui::Pos2::ZERO, size)).unit,
                    );
                    for (i, a) in texts.iter().enumerate() {
                        let at = (code, page, larger, size, &a.text);
                        assert!(!a.cut && card.contains_rect(a.rect), "{at:?}");
                        for b in &texts[i + 1..] {
                            let shared = a.rect.shrink(1.5).intersect(b.rect.shrink(1.5));
                            assert!(!shared.is_positive(), "{at:?} over {:?}", b.text);
                        }
                    }
                }
            }
        }
    }
}
