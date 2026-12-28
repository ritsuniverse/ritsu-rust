//! The page of a profile: who it is, what it did, what changed and what is
//! close, and the other profiles of this computer. Follows LocalProfileOverlay
//! and ModMastery (MIT) and the approved preview. It never reads a file:
//! desktop works the numbers out and gives them.
mod achievements;
mod blocks;
mod drawer;
mod flags;
mod head;
mod journal;
mod menus;
mod numbers;
mod ranking;
mod rows;
mod sections;
#[cfg(test)]
mod tests;
mod words;

use crate::{
    arrange::Stage,
    carousel::thumbnails,
    footer::{self, Tile},
    presentation::lazer,
    *,
};
use egui::{Id, Modifiers, Pos2, TextureHandle, UiBuilder, Vec2, pos2};
use ritsu_contracts::ReplayUse;
use ritsu_contracts::{
    LocalAction,
    interface::{InterfaceSettings, Slot},
    profiles::{
        Ruleset,
        page::{Ask, Card, Death, Kind, Layout, Look, Period, Section, Sheet},
        report::{Entry, Metric, Report},
    },
    ranked::Board,
};
use ritsu_framework::ui::{
    Label, Panel, Picture, Region,
    colors::*,
    drawing, escape,
    kit::{Menu, Scroll, Select},
    spot::{self, Form},
};
use ritsu_lang::{fill, tr};
use std::{collections::HashMap, sync::Arc};

/// The picture above the name, and the part of it that shows.
struct Banner {
    texture: TextureHandle,
    /// The middle, from 0 to 1.
    focal: [f32; 2],
    zoom: f32,
}

/// Lists that can show more.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum List {
    Best,
    Recent,
    Mastery,
    Most,
    Changes,
    Days,
    Plays,
    Maps,
    Shared,
}
/// The scores of the page, one list at a time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Scores {
    #[default]
    Best,
    Recent,
}
/// What the profiles of this computer are compared by.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Rivals {
    #[default]
    Plays,
    Maps,
    Versus,
}
/// A tab: a section, or the first one of some layouts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Tab {
    Front,
    Of(Section),
}

/// Colours of the page, mixed with the one of the profile when it has its own.
#[derive(Clone, Copy)]
struct Tone {
    accent: Color32,
    back: Color32,
    bar: Color32,
    surface: Color32,
    raised: Color32,
    control: Color32,
    /// The colour itself.
    own: Option<Color32>,
}
const BACK: Color32 = Color32::from_rgb(20, 19, 28);

impl Tone {
    fn new(own: Option<Color32>) -> Self {
        let mix = |base: Color32, part: f32| own.map_or(base, |own| base.lerp_to_gamma(own, part));
        Self {
            accent: own.map_or(PINK, |own| own.lerp_to_gamma(Color32::WHITE, 0.18)),
            back: mix(BACK, 0.09),
            bar: mix(BACKGROUND, 0.12),
            surface: mix(SURFACE, 0.11),
            raised: mix(RAISED, 0.14),
            control: mix(CONTROL, 0.20),
            own,
        }
    }
    /// White over the page, at this part of 255.
    fn veil(&self, part: u8) -> Color32 {
        veil(self.back, part)
    }
}

/// The three colours of a profile without a picture, from its name.
fn colours(card: &Card) -> [Color32; 3] {
    let rgb = Color32::from_rgb;
    match card.sheet.death {
        Death::Sudden => return [rgb(92, 10, 18), rgb(201, 40, 58), rgb(255, 138, 122)],
        Death::Perfect => return [rgb(106, 74, 0), rgb(217, 154, 18), rgb(255, 233, 160)],
        Death::Never => {}
    }
    if let Some([r, g, b]) = card.sheet.colour {
        let own = rgb(r, g, b);
        let black = own.lerp_to_gamma(Color32::BLACK, 0.35);
        return [black, own, own.lerp_to_gamma(Color32::WHITE, 0.45)];
    }
    let sets = [
        [rgb(95, 143, 232), rgb(165, 140, 240), rgb(243, 156, 203)],
        [rgb(47, 127, 134), rgb(95, 185, 176), rgb(201, 240, 208)],
        [rgb(143, 47, 76), rgb(216, 86, 108), rgb(255, 193, 143)],
        [rgb(138, 108, 240), rgb(205, 176, 251), rgb(143, 192, 251)],
        [rgb(224, 122, 31), rgb(255, 217, 102), rgb(255, 154, 201)],
    ];
    if card.id == "local-001" {
        return sets[0];
    }
    let sum = card
        .id
        .bytes()
        .fold(7usize, |a, c| a * 31 % 9973 + usize::from(c));
    sets[sum % sets.len()]
}
/// Its page always has this colour, or the player chose it.
fn tint(card: &Card, look: &Look) -> Option<Color32> {
    match card.sheet.death {
        Death::Sudden => Some(Color32::from_rgb(255, 77, 77)),
        Death::Perfect => Some(Color32::from_rgb(255, 199, 51)),
        Death::Never => look.coloured.then(|| colours(card)[1]),
    }
}

/// What the page shows without owning it.
#[derive(Clone)]
struct Facts<'a> {
    maps: &'a [MapInfo],
    report: &'a Report,
    /// Still being worked out.
    reading: bool,
    cards: &'a [Card],
    active: &'a str,
    look: Look,
    mode: Ruleset,
    board: Option<&'a Board>,
    speedrun: Option<&'a str>,
    /// Scores that give no pp are listed after the others.
    without_pp: bool,
    /// Its accuracy over every note is shown.
    judged: bool,
    /// Another operation runs: profiles cannot change now.
    busy: bool,
    tone: Tone,
    u: f32,
    sets: &'a InterfaceSettings,
}
impl Facts<'_> {
    fn card(&self) -> Option<&Card> {
        self.cards.iter().find(|card| card.id == self.active)
    }
}

/// What the player asked for.
#[derive(Clone, Debug, PartialEq)]
enum Do {
    Ask(Ask),
    Look(Look),
    /// The results of a play.
    Open(usize),
    /// The same, in short.
    Preview(usize),
    /// A beatmap in Song Select.
    Show(usize),
    Switch(String),
    Country(String),
    ExportTop,
    /// The rules that change the profile with the mods, in the settings.
    Switching,
    Watch(usize),
    Export(usize),
    Say(String),
    Edit,
    Leave,
}

pub(crate) struct Page {
    open: bool,
    report: Arc<Report>,
    /// Asked, and not there yet.
    reading: bool,
    /// What the numbers were asked for.
    asked: Option<(Ruleset, String)>,
    cards: Vec<Card>,
    faces: HashMap<String, TextureHandle>,
    banner: Option<Banner>,
    /// The banner is being moved: its middle and its zoom.
    framing: Option<([f32; 2], f32)>,
    /// Rows of the library, by beatmap.
    rows: HashMap<String, usize>,
    tab: Option<Tab>,
    /// Bring it into view with the next frame.
    lead: Option<Tab>,
    /// The section that was asked for, and where the page went for it. The
    /// last ones may be too short to reach the top.
    held: Option<(Tab, f32)>,
    more: HashMap<List, usize>,
    scores: Scores,
    rivals: Rivals,
    rival: Option<String>,
    metric: Metric,
    /// The news chosen on the curve.
    picked: Option<usize>,
    /// The day the journal starts from.
    day: Option<u64>,
    /// Height of all the page, when it was last drawn, and where its tabs are.
    tall: f32,
    /// Top of each section, from the top of the page.
    tops: Vec<(Tab, f32)>,
    drawer: Option<drawer::Drawer>,
    creating: bool,
    /// Where the button that creates was last drawn.
    plus: Rect,
    dialog: Option<menus::Dialog>,
    naming: Option<menus::Naming>,
    menu: Option<menus::Subject>,
    drag: Option<head::Drag>,
    covers: thumbnails::Cache,
    badges: blocks::Badges,
    done: Vec<Do>,
    typing: bool,
}
impl Default for Page {
    fn default() -> Self {
        Self {
            open: false,
            report: Arc::default(),
            reading: false,
            asked: None,
            cards: vec![],
            faces: HashMap::new(),
            banner: None,
            framing: None,
            rows: HashMap::new(),
            tab: None,
            lead: None,
            held: None,
            more: HashMap::new(),
            scores: Scores::Best,
            rivals: Rivals::Plays,
            rival: None,
            metric: Metric::Pp,
            picked: None,
            day: None,
            tall: 0.,
            tops: vec![],
            drawer: None,
            creating: false,
            plus: Rect::NOTHING,
            dialog: None,
            naming: None,
            menu: None,
            drag: None,
            covers: Default::default(),
            badges: Default::default(),
            done: vec![],
            typing: false,
        }
    }
}

/// The tabs of a layout. One has its own first page, which already shows what
/// changed.
fn tabs(look: &Look) -> Vec<Tab> {
    let shown = look.shown().into_iter();
    let hidden: &[Section] = match look.layout {
        Layout::Progress => &[Section::Changes],
        Layout::Page | Layout::Card | Layout::Journal => &[],
    };
    let sections = shown.filter(|s| !hidden.contains(s)).map(Tab::Of);
    let front = matches!(look.layout, Layout::Progress | Layout::Journal);
    front
        .then_some(Tab::Front)
        .into_iter()
        .chain(sections)
        .collect()
}

impl Client {
    pub fn profile_open(&self) -> bool {
        self.page.open
    }
    /// The page, on one of its sections.
    pub fn open_profile(&mut self, section: Option<Section>) {
        let page = &mut self.page;
        page.open = true;
        page.asked = None;
        page.lead = section.map(Tab::Of);
        if section.is_none() {
            page.tab = None;
        }
        self.close_queue();
        self.close_library();
    }
    /// The page, asking for the kind of a new one.
    pub(crate) fn create_profile(&mut self) {
        self.open_profile(None);
        self.page.creating = true;
    }
    /// Another profile is in use, and its page takes the place of this one: the
    /// profiles, the pictures and the section stay on the screen.
    pub fn follow_profile_page(&mut self, old: &mut Self) {
        self.open_profile(None);
        let (page, old) = (&mut self.page, &mut old.page);
        page.cards = std::mem::take(&mut old.cards);
        page.faces = std::mem::take(&mut old.faces);
        page.covers = std::mem::take(&mut old.covers);
        page.badges = std::mem::take(&mut old.badges);
        page.rivals = old.rivals;
        let first = old.tops.first().map(|(tab, _)| *tab);
        page.lead = old.tab.filter(|tab| Some(*tab) != first);
    }
    pub(crate) fn close_profile(&mut self) {
        self.page.shut();
    }
    /// The numbers of the profile in use.
    pub fn set_profile_report(&mut self, report: Arc<Report>, rows: HashMap<String, usize>) {
        let page = &mut self.page;
        page.reading = false;
        page.report = report;
        page.rows = rows;
        page.picked = None;
    }
    pub fn set_profile_rows(&mut self, rows: HashMap<String, usize>) {
        self.page.rows = rows;
    }
    pub fn profile_report(&self) -> &Arc<Report> {
        &self.page.report
    }
    /// In the order of the player.
    pub fn set_profile_cards(&mut self, cards: Vec<Card>) {
        self.page.cards = cards;
    }
    pub fn profile_cards(&self) -> &[Card] {
        &self.page.cards
    }
    /// The page with the settings of the profile, on its mod rules.
    pub fn open_profile_rules(&mut self) {
        self.open_profile(None);
        self.page.toggle_drawer(Some(true));
    }
    /// The page, asking for the goal of a new speedrun.
    pub fn open_speedrun(&mut self) {
        self.open_profile(None);
        self.page.dialog = Some(menus::Dialog::Speedrun(String::new()));
    }
    pub fn clear_profile_picture(&mut self, id: &str) {
        self.page.faces.remove(id);
        let local = &mut self.settings.host.local;
        (local.picture, local.texture) = (None, None);
    }
    pub fn set_profile_face(&mut self, ctx: &Context, id: String, face: egui::ColorImage) {
        let name = format!("face-{id}");
        let texture = ctx.load_texture(name, face, egui::TextureOptions::LINEAR);
        if self.settings.host.local.active != id {
            crate::faces::keep(ctx, &id, Some(texture.clone()));
        }
        self.page.faces.insert(id, texture);
    }
    pub fn set_profile_banner(
        &mut self,
        ctx: &Context,
        banner: Option<(egui::ColorImage, [f32; 2], f32)>,
        fresh: bool,
    ) {
        self.page.banner = banner.map(|(image, focal, zoom)| {
            let options = egui::TextureOptions::LINEAR;
            let texture = ctx.load_texture("profile-banner", image, options);
            Banner {
                texture,
                focal,
                zoom,
            }
        });
        // A new picture is placed at once.
        self.page.framing = self.page.banner.as_ref().map(|b| (b.focal, b.zoom));
        self.page.framing = self.page.framing.filter(|_| fresh);
    }

    pub(super) fn profile_page(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) {
        use topbar::Destination;
        let blocked = self.settings_open() || self.data_source.open;
        topbar::tuck(ctx, false);
        self.observe_error(view.error);
        self.observe_music(view);
        let mut bar_action = Action::None;
        let current = Destination::Profiles;
        let next = self.top_bar(ctx, view, current, !blocked, &mut bar_action);
        let covered = blocked || topbar::is_open(ctx);
        if covered {
            underlay(ctx, || self.profile_body(ctx, view, action, true));
        } else {
            self.profile_body(ctx, view, action, false);
        }
        if !matches!(bar_action, Action::None) {
            *action = bar_action;
        }
        match next {
            Destination::None => {}
            // The same button leaves it.
            Destination::Profiles => self.close_profile(),
            Destination::Ranked => self.page.go(Tab::Of(Section::Ranking)),
            Destination::NewProfile => self.page.creating = true,
            _ => {
                if !matches!(
                    next,
                    Destination::Mode(_) | Destination::Settings | Destination::Palette
                ) {
                    self.close_profile();
                }
                self.go(next, view, action);
            }
        }
    }

    fn profile_body(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action, covered: bool) {
        let mut page = std::mem::take(&mut self.page);
        let mode = self.mode.ruleset;
        let local = &self.settings.host.local;
        let wanted = (mode, local.active.clone());
        if page.asked.as_ref() != Some(&wanted) {
            page.asked = Some(wanted);
            page.reading = true;
            page.done.push(Do::Ask(Ask::Read(mode)));
        }
        page.covers.poll(ctx, view.library_revision as u32);
        page.badges.load(ctx);
        let screen = ctx.screen_rect();
        let u = song_select::unit(screen);
        let report = page.report.clone();
        let cards = page.cards.clone();
        let look = view.settings.profile;
        let own = cards.iter().find(|card| card.id == local.active);
        let facts = Facts {
            maps: view.maps,
            report: &report,
            reading: page.reading,
            cards: &cards,
            active: &local.active,
            look,
            mode,
            board: self.ranked.board(),
            speedrun: local.speedrun.as_deref(),
            without_pp: view.settings.gray_excluded,
            judged: view.settings.show_hit_accuracy,
            busy: view.lazer_busy,
            tone: Tone::new(own.and_then(|card| tint(card, &look))),
            u,
            sets: &view.settings.interface,
        };
        crate::page(ctx, |ui| {
            if covered {
                crate::arrange::rest(ui);
            }
            page.show(ui, &facts, covered);
        });
        page.leaving(ctx, covered);
        // The first one now, the others with the next frames.
        let first = (!page.done.is_empty()).then(|| page.done.remove(0));
        if !page.done.is_empty() {
            ctx.request_repaint();
        }
        self.page = page;
        if let Some(ask) = first {
            self.follow_profile(ctx, view, ask, action);
        }
    }

    fn follow_profile(&mut self, ctx: &Context, view: &View<'_>, ask: Do, action: &mut Action) {
        ctx.request_repaint();
        match ask {
            Do::Ask(ask) => *action = Action::Page(ask),
            Do::Look(look) => *action = Action::ProfileLook(look),
            Do::Open(play) => {
                *action = if self.page.report.mode == Ruleset::Osu {
                    self.open_score(play)
                } else {
                    let file = self.native_replay(play, ReplayUse::Results);
                    file.unwrap_or(Action::None)
                };
            }
            Do::Preview(play) => self.score_details(play),
            Do::Watch(play) => {
                *action = self
                    .native_replay(play, ReplayUse::Watch)
                    .unwrap_or(Action::ReplayScore(play));
            }
            Do::Export(play) => {
                *action = self
                    .native_replay(play, ReplayUse::Export)
                    .unwrap_or(Action::ExportReplay(Some(play)));
            }
            Do::Show(row) => {
                self.close_profile();
                self.reveal_difficulty(row);
                *action = Action::Select(row);
            }
            Do::Switch(id) => *action = Action::Local(LocalAction::Switch(id)),
            Do::ExportTop => *action = Action::Local(LocalAction::ExportTop),
            Do::Switching => self.open_setting(ctx, view.settings, "profiles", "switching"),
            Do::Country(code) => {
                let edit = ritsu_contracts::profiles::Edit::Country(code);
                *action = Action::Local(LocalAction::ProfileEdit(edit));
            }
            Do::Say(text) => self.say(text),
            Do::Edit => self.edit_screen(view.settings, None),
            Do::Leave => self.close_profile(),
        }
    }
    /// A play of the other modes is a file, not a line of the book.
    fn native_replay(&self, play: usize, what: ReplayUse) -> Option<Action> {
        let report = &self.page.report;
        if report.mode == Ruleset::Osu {
            return None;
        }
        let entry = report.entries.iter().find(|entry| entry.play == play)?;
        let file = entry.replay.clone()?;
        Some(Action::NativeReplay(
            report.mode,
            entry.map.clone(),
            file,
            what,
        ))
    }
}

/// One of the page, where the player put it.
struct Part<'a> {
    area: Rect,
    top: f32,
    facts: Facts<'a>,
    stand: arrange::Stand,
}
impl Part<'_> {
    /// The window, as this part sees it.
    fn view(&self, view: Rect) -> Rect {
        self.stand.area(view)
    }
}

impl Page {
    fn shut(&mut self) {
        self.open = false;
        self.drawer = None;
        self.dialog = None;
        self.naming = None;
        self.framing = None;
        self.creating = false;
        self.drag = None;
        self.menu = None;
        self.more.clear();
        self.day = None;
        self.picked = None;
    }
    fn go(&mut self, tab: Tab) {
        self.tab = Some(tab);
        self.lead = Some(tab);
    }
    /// Nothing over it: the guide may explain it.
    pub(crate) fn at_rest(&self) -> bool {
        self.drawer.is_none() && self.dialog.is_none() && self.framing.is_none() && !self.creating
    }
    fn push(&mut self, what: Do) {
        self.done.push(what);
    }
    fn count(&self, list: List, first: usize) -> usize {
        self.more.get(&list).copied().unwrap_or(first)
    }
    /// The tab on the screen, always one of the layout.
    fn current(&self, look: &Look) -> Option<Tab> {
        let tabs = tabs(look);
        let known = self.tab.filter(|tab| tabs.contains(tab));
        known.or_else(|| tabs.first().copied())
    }
    fn info<'a>(&self, facts: &Facts<'a>, map: &str) -> Option<(usize, &'a MapInfo)> {
        let row = *self.rows.get(map)?;
        facts.maps.get(row).map(|info| (row, info))
    }
    fn cover(&mut self, ctx: &Context, facts: &Facts<'_>, map: &str) -> Option<lazer::Cover> {
        let info = self.info(facts, map)?.1;
        self.covers.get(ctx, &info.catalogue)
    }

    /// Escape and Back, once nothing smaller is open.
    fn leaving(&mut self, ctx: &Context, covered: bool) {
        let typing = std::mem::replace(&mut self.typing, ctx.wants_keyboard_input());
        let busy = covered || typing || self.typing || Menu::is_open(ctx) || Select::is_open(ctx);
        let inner = self.dialog.is_some() || self.creating || self.drawer.is_some();
        let leaves = !busy && !inner && escape(ctx, Id::new("profile-page"));
        if leaves && self.framing.take().is_none() {
            self.push(Do::Leave);
        }
    }

    fn show(&mut self, ui: &mut Ui, facts: &Facts<'_>, covered: bool) {
        let ctx = ui.ctx().clone();
        let screen = ui.max_rect();
        backdrop(ui.painter(), screen);
        let bar = topbar::selection_height(&ctx, Default::default());
        let body = screen.with_min_y(screen.top() + bar);
        ui.painter()
            .rect_filled(body, 0., facts.tone.back.gamma_multiply(0.95));
        let asked = self.dialog.is_some();
        let modal = asked || self.creating;
        {
            let under = &mut ui.new_child(UiBuilder::new().max_rect(body));
            under.set_clip_rect(body.intersect(ui.clip_rect()));
            if modal {
                under.disable();
            }
            match facts.look.layout {
                Layout::Card => self.card(under, body, facts),
                _ => self.whole(under, body, facts),
            }
            self.foot(under, screen, facts);
        }
        self.drawer(ui, body, facts, modal);
        self.create(&ctx, facts);
        self.dialogs(ui, screen, facts, asked);
        self.menus(ui, facts);
        let free = !covered && !modal && !Menu::is_open(&ctx) && !Select::is_open(&ctx);
        if free && !self.typing && !ctx.wants_keyboard_input() {
            self.keys(&ctx, facts);
        }
    }

    /// One column that scrolls: every layout but the card.
    /// Draws one that can be moved, and says where the next one starts. Its
    /// height is the one it had the last time.
    fn part(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        top: f32,
        facts: &Facts<'_>,
        slot: Slot,
        draw: impl FnOnce(&mut Self, &mut Ui, &Part<'_>) -> f32,
    ) -> f32 {
        let ctx = ui.ctx().clone();
        let id = Id::new(("profile-part", slot));
        let tall = ctx.data(|d| d.get_temp::<f32>(id)).unwrap_or(20. * facts.u);
        let base = area.with_min_y(top).with_max_y(top + tall);
        let stage = Stage {
            ctx: &ctx,
            screen: ui.max_rect(),
            sets: facts.sets,
        };
        let Some(stand) = stage.stand(slot, base, facts.u) else {
            // The bar at the top still needs its place.
            return top
                + if slot == Slot::ProfileHead {
                    2. * facts.u
                } else {
                    0.
                };
        };
        let part = Part {
            area: stand.rect,
            top: stand.rect.top(),
            facts: Facts {
                u: stand.u,
                ..facts.clone()
            },
            stand,
        };
        let end = stand.show(ui, |ui| draw(self, ui, &part));
        let tall = (end - part.top) * facts.u / stand.u;
        ctx.data_mut(|d| d.insert_temp(id, tall));
        top + tall
    }

    fn whole(&mut self, ui: &mut Ui, view: Rect, facts: &Facts<'_>) {
        let u = facts.u;
        let id = Id::new("profile-scroll").with(facts.look.layout);
        let mut scroll = Scroll::load(ui, id);
        let foot = footer::HEIGHT * u + 4. * u;
        let head = 5. * u;
        let mut led = None;
        // The sections have their place once the numbers are there.
        if let Some(tab) = self.lead.take_if(|_| !facts.reading) {
            if facts.look.layout == Layout::Page {
                match self.tops.iter().find(|(known, _)| *known == tab) {
                    Some((_, top)) => {
                        scroll.lead((top - head).max(0.));
                        led = Some(tab);
                    }
                    // The sections are placed with the first frame.
                    None if self.tops.is_empty() => self.lead = Some(tab),
                    None => {}
                }
            } else {
                self.tab = Some(tab);
                scroll.set(0.);
            }
        }
        scroll.update(ui, id, view, self.tall + foot, u);
        if let Some(tab) = led {
            self.held = Some((tab, scroll.target()));
        }
        let still = |held: &(Tab, f32)| (held.1 - scroll.target()).abs() < 1.;
        self.held = self.held.filter(still);
        let margin = self::margin(view, u);
        let area = view.shrink2(vec2(margin, 0.));
        let top = view.top() - scroll.offset();
        let mut y = self.part(ui, area, top, facts, Slot::ProfileHead, |page, ui, at| {
            page.head(ui, at.view(view), at.area, at.top, &at.facts)
        });
        let page = facts.look.layout == Layout::Page;
        if page {
            y = self.part(ui, area, y, facts, Slot::ProfileNumbers, |page, ui, at| {
                page.summary(ui, at.area, at.top, &at.facts)
            });
            y = self.part(ui, area, y, facts, Slot::ProfileGrades, |page, ui, at| {
                page.grades(ui, at.view(view), at.area, at.top, &at.facts)
            });
        }
        // The tabs stay at the top once the page has passed them.
        let strip = Rect::from_min_size(pos2(view.left(), y), vec2(view.width(), head));
        y = strip.bottom();
        let list = tabs(&facts.look);
        let mut tops = vec![];
        if page {
            for &tab in &list {
                tops.push((tab, y - top));
                if tab != list[0] {
                    let line = facts.tone.veil(12);
                    let across = area.x_range();
                    ui.painter().hline(across, y, egui::Stroke::new(1f32, line));
                }
                let title = Label::new(2.5 * u, TEXT).bold();
                let name = words::tab(tab, facts.look.layout);
                title.at(
                    ui.painter(),
                    pos2(area.left(), y + 4.3 * u),
                    Align2::LEFT_CENTER,
                    name,
                );
                y = self.section_body(ui, area, y + 7.2 * u, facts, tab) + 1.4 * u;
            }
        } else if let Some(tab) = self.current(&facts.look) {
            y = self.section_body(ui, area, y + 2. * u, facts, tab) + 2. * u;
        }
        self.tall = y - top;
        self.tops = tops;
        if page && self.lead.is_none() {
            let read = self.under(scroll.offset() + head + 4. * u, view.height() - foot);
            self.tab = self.held.map(|held| held.0).or(read);
        }
        let stuck = strip.translate(vec2(0., (view.top() - strip.top()).max(0.)));
        self.tabs(ui, stuck, area, facts, &list);
        scroll.save(ui, id);
        let marked = area.with_min_y(view.top()).with_max_y(view.bottom());
        let bar = stuck.with_min_x(marked.left()).with_max_x(marked.right());
        if view.intersects(bar) {
            spot::mark(ui.ctx(), "profile.tabs", bar, Form::Upright);
        }
    }
    /// The section that is read at this height.
    fn under(&self, offset: f32, height: f32) -> Option<Tab> {
        let last = self.tops.last()?;
        // The last ones may be too short to reach the top.
        if offset + height >= self.tall && offset > 0. && self.tall > height {
            return Some(last.0);
        }
        let passed = self.tops.iter().rev().find(|(_, top)| *top <= offset);
        passed.or(self.tops.first()).map(|(tab, _)| *tab)
    }

    fn foot(&mut self, ui: &Ui, screen: Rect, facts: &Facts<'_>) {
        let u = facts.u;
        footer::bar(ui, screen, u);
        let place = |index| footer::place(screen, u, index, 3);
        let settings = Tile {
            open: self.drawer.is_some(),
            ..Tile::new(
                Id::new("profile-settings"),
                tr("prof.settings"),
                drawing::GEAR,
                GOLD,
            )
        };
        if settings.show(ui, place(0), u).0 {
            self.toggle_drawer(None);
        }
        let new = Tile {
            open: self.creating,
            enabled: !facts.busy,
            ..Tile::new(Id::new("profile-new"), tr("prof.new"), drawing::PLUS, LIME)
        };
        if new.show(ui, place(1), u).0 {
            self.plus = place(1);
            self.creating = true;
        }
        let edit = Tile::new(
            Id::new("profile-edit"),
            tr("select.edit"),
            drawing::LAYOUT,
            LILAC,
        );
        if edit.show(ui, place(2), u).0 {
            self.push(Do::Edit);
        }
        let back = footer::back_place(screen, u);
        if footer::back(ui, Id::new("profile-back"), back, u) {
            self.push(Do::Leave);
        }
    }

    fn keys(&mut self, ctx: &Context, facts: &Facts<'_>) {
        if ctx.memory(|m| m.focused()).is_some() {
            return;
        }
        let once = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
        let step = i32::from(once(Key::ArrowRight)) - i32::from(once(Key::ArrowLeft));
        if step != 0 && self.drawer.is_none() {
            let list = tabs(&facts.look);
            let at = self.current(&facts.look);
            let at = list.iter().position(|tab| Some(*tab) == at).unwrap_or(0);
            let to = at.saturating_add_signed(step as isize);
            if let Some(tab) = list.get(to).filter(|_| to != at) {
                self.go(*tab);
            }
        }
        let view = ctx.screen_rect().height();
        let moves = [
            (Key::ArrowDown, 9. * facts.u),
            (Key::ArrowUp, -9. * facts.u),
            (Key::PageDown, 0.7 * view),
            (Key::PageUp, -0.7 * view),
            (Key::Home, -1e6),
            (Key::End, 1e6),
        ];
        let by: f32 = moves.iter().filter(|m| once(m.0)).map(|m| m.1).sum();
        if by != 0. {
            let name = if self.drawer.is_some() {
                Id::new("profile-drawer")
            } else {
                Id::new("profile-scroll").with(facts.look.layout)
            };
            ctx.data_mut(|d| {
                let scroll = d.get_temp_mut_or_default::<Scroll>(name);
                let to = (scroll.target() + by).clamp(0., 1e6);
                scroll.lead(to);
            });
            ctx.request_repaint();
        }
    }
}

/// White at this part of 255, as a browser mixes it: egui makes it brighter.
fn veil(under: Color32, part: u8) -> Color32 {
    under.lerp_to_gamma(Color32::WHITE, f32::from(part) / 255.)
}
fn margin(view: Rect, u: f32) -> f32 {
    if narrow(view) {
        3.6 * u
    } else {
        (6. * u).max((view.width() - 200. * u) * 0.5)
    }
}
/// Less than two columns side by side.
fn narrow(view: Rect) -> bool {
    view.width() < view.height() * 1.6
}
/// A part of the page that is on the screen, or almost.
fn near(ui: &Ui, rect: Rect) -> bool {
    let clip = ui.clip_rect();
    rect.bottom() > clip.top() - 400. && rect.top() < clip.bottom() + 400.
}
