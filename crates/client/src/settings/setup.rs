//! The first launch: language, beatmaps, look, skins, then how to play.
//! Adapted from FirstRunSetupOverlay. Shared folders are linked explicitly,
//! skins are indexed by path and scores stay local to each profile.
use super::{Settings, SettingsPanel};
use crate::{library::compact_path, theme::*};
use egui::{
    Align2, Area, Color32, Context, Id, Key, Modifiers, Order, Painter, Rect, Sense, Ui, pos2, vec2,
};
use ritsu_contracts::{Action, LocalAction, View};
use ritsu_framework::ui::{
    Grid, Label, Panel, Region,
    colors::HOVER,
    drawing,
    kit::{Button, Kind, Switch},
    press_with,
};
use ritsu_lang::{fill, tr};
use std::path::{Path, PathBuf};

const STEPS: [&str; 5] = [
    "setup.welcome",
    "setup.beatmaps",
    "setup.look",
    "setup.skins",
    "setup.play",
];
/// Of the card, in units.
const SIZE: egui::Vec2 = vec2(104., 74.);
const MARGIN: f32 = 5.;
/// Folders of osu!lazer that fit on the page.
const FOLDERS: usize = 4;

pub(super) struct Wizard {
    first_run: bool,
    page: usize,
    stable: Option<PathBuf>,
    draft: Settings,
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
enum Way {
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
        });
    }

    pub(crate) fn show_setup(&mut self, ctx: &Context, view: &View<'_>) -> Option<Action> {
        let wizard = self.wizard.as_mut()?;
        // The choices of the first page are seen at once.
        crate::follow(ctx, &wizard.draft);
        let mut command = Action::None;
        let message = match view.error {
            Some(error) => Some((error, RED)),
            None if wizard.page == 3 => Some((&*self.host.local.message, LIME)),
            None => None,
        };
        let message = message.filter(|(text, _)| !text.is_empty());
        let mut way = wizard.show(ctx, view, message, &mut command);
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            way = Some(Way::Leave);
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
            label.paint(
                self.ui.painter(),
                Region::new(cell),
                Align2::LEFT_CENTER,
                &line,
            );
        }
        self.y += 1.2 * self.u;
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
        let u = self.u;
        let wide = Label::new(1.7 * u, TEXT)
            .bold()
            .measure(self.ui.ctx(), name);
        let width = wide.x + 4. * u;
        let place = Rect::from_min_size(line.min + vec2(*x, 0.), vec2(width, 3.8 * u));
        *x += width + u;
        let id = Id::new(("setup", name));
        Button::new(name, kind).show(self.ui, id, place, u).clicked
    }
}

impl Wizard {
    fn show(
        &mut self,
        ctx: &Context,
        view: &View<'_>,
        message: Option<(&str, Color32)>,
        command: &mut Action,
    ) -> Option<Way> {
        let screen = ctx.screen_rect();
        let u = Grid::new(screen).unit;
        let card = Rect::from_center_size(screen.center(), SIZE * u);
        let mut way = None;
        Area::new(Id::new("setup-wizard"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .constrain(false)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.allocate_rect(screen, Sense::CLICK);
                let p = ui.painter();
                p.rect_filled(screen, 0., Color32::from_rgba_unmultiplied(11, 10, 18, 176));
                Panel::new(BACKGROUND)
                    .rounded(1.4 * u)
                    .shadow(vec2(0., u), 4. * u, Color32::from_black_alpha(170))
                    .paint(p, Region::new(card));
                let inner = card.shrink(MARGIN * u);
                self.progress(p, inner, u);
                let title = Rect::from_min_size(
                    inner.min + vec2(0., 2.4 * u),
                    vec2(inner.width(), 4.4 * u),
                );
                Label::new(3.2 * u, TEXT).bold().paint(
                    p,
                    Region::new(title),
                    Align2::LEFT_CENTER,
                    tr(STEPS[self.page]),
                );
                let mut page = Page {
                    ui,
                    area: inner,
                    u,
                    y: title.bottom() + 1.6 * u,
                };
                match self.page {
                    0 => self.welcome(&mut page),
                    1 => beatmaps(&mut page, view, command),
                    2 => self.look(&mut page),
                    3 => self.skins(&mut page, command),
                    _ => self.play(&mut page),
                }
                if let Some((text, color)) = message {
                    page.text(text, color);
                }
                way = self.buttons(ui, inner, u, !view.lazer_busy);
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
        let free = ui.memory(|m| m.focused().is_none());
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
        page.switch("reduce", "set.reduce.name", &mut draft.reduce_motion);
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
            folder(page, path, false);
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

/// One folder, with a mark when it is the one in use. Returns its button.
fn folder(page: &mut Page<'_>, path: &Path, linked: bool) -> bool {
    let u = page.u;
    let row = page.next(4.4, 0.8);
    let p = page.ui.painter();
    Panel::new(SURFACE)
        .rounded(0.8 * u)
        .paint(p, Region::new(row));
    let full = path.display().to_string();
    let at = pos2(row.left() + 1.6 * u, row.center().y);
    Label::new(1.7 * u, if linked { LIME } else { TEXT }).at(
        p,
        at,
        Align2::LEFT_CENTER,
        &compact_path(&full),
    );
    if linked {
        let mark = pos2(row.right() - 2.4 * u, row.center().y);
        drawing::CHECK.paint(p, mark, 2.2 * u, LIME, 0.);
        return false;
    }
    true
}

fn beatmaps(page: &mut Page<'_>, view: &View<'_>, command: &mut Action) {
    page.text(tr("source.about"), SECONDARY);
    if view.lazer_busy {
        page.text(tr("source.reading"), TEXT);
        return;
    }
    let u = page.u;
    if view.lazer_detected.is_empty() && view.lazer_linked.is_none() {
        page.text(tr("source.none"), TEXT);
    } else {
        page.head(tr("source.found"));
    }
    let linked = view.lazer_linked;
    // One that was chosen by hand is shown too.
    let other = linked.filter(|path| !view.lazer_detected.iter().any(|p| p == path));
    let found = view.lazer_detected.iter().map(PathBuf::as_path);
    for path in other.into_iter().chain(found).take(FOLDERS) {
        if !folder(page, path, linked == Some(path)) {
            continue;
        }
        let name = tr("setup.link");
        let width = Label::new(1.7 * u, TEXT)
            .bold()
            .measure(page.ui.ctx(), name)
            .x
            + 4. * u;
        let right = pos2(page.area.right() - 0.6 * u, page.y - 4.6 * u);
        let place = Rect::from_min_size(right - vec2(width, 0.), vec2(width, 3.2 * u));
        let id = Id::new(("setup-link", path));
        // Once one is linked, going on is the next step.
        let kind = if linked.is_none() {
            Kind::Primary
        } else {
            Kind::Normal
        };
        let button = Button::new(name, kind);
        if button.show(page.ui, id, place, u).clicked {
            *command = Action::LinkLazer(path.to_owned());
        }
    }
    page.y += 0.8 * u;
    let line = page.next(3.8, 1.8);
    let mut x = 0.;
    if linked.is_some() {
        if page.button(line, &mut x, tr("source.unlink"), Kind::Normal) {
            *command = Action::UnlinkLazer;
        }
    } else if page.button(line, &mut x, tr("setup.own_folder"), Kind::Normal)
        && let Some(path) = rfd::FileDialog::new()
            .set_title(tr("classic.pick_folder"))
            .pick_folder()
    {
        *command = Action::Folder(path);
    }
    if page.button(line, &mut x, tr("setup.other_lazer"), Kind::Normal)
        && let Some(path) = rfd::FileDialog::new()
            .set_title(tr("source.pick"))
            .pick_folder()
    {
        *command = Action::LinkLazer(path);
    }
    if linked.is_none() {
        page.text(tr("setup.or_download"), SECONDARY);
    }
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
                        ..Default::default()
                    };
                    settings.menu_motion = false;
                    let stats = Stats::default();
                    let mut view = select_view(&[], &settings, &stats);
                    view.lazer_detected = &folders;
                    view.lazer_linked = Some(&folders[1]);
                    let mut wizard = Wizard {
                        first_run: true,
                        page,
                        stable: Some(folders[0].join("Skins")),
                        draft: settings.clone(),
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
                                wizard.show(ctx, &view, None, &mut Action::None);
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
