//! Main menu: the logo, its buttons side by side or stacked, the last play and
//! the queue. Based on the Ritsu C# ButtonSystem and OsuLogo.
//! See assets/menu/LICENCE.txt for artwork and implementation credits.
mod art;
mod cards;
pub(crate) use cards::ago;
mod draw;
mod layout;
mod leave;
mod music;
mod state;
#[cfg(test)]
mod tests;
mod tips;

use crate::{
    arrange::{self, Stage},
    carousel::thumbnails::Cache,
    song_select::placed,
};
use egui::{
    Align2, Color32, Context, CursorIcon, Event, Key, Modifiers, Pos2, Rect, Sense, Ui, Vec2, pos2,
    vec2,
};
use layout::Frame;
use ritsu_contracts::{
    MapInfo, Settings,
    home::{Beat, LastPlay, Resume},
    interface::Slot,
};
use ritsu_framework::ui::spot::{self, Form};
use ritsu_framework::ui::{
    Panel, Press, Region,
    colors::LILAC,
    cue::{self, Cue},
    drawing, kit,
    motion::{self, animate, out_elastic, out_expo, out_quint},
};
use ritsu_lang::tr;
use state::{Item, View};

/// Bars around the logo.
pub const BARS: usize = 100;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Choice {
    None,
    Settings,
    Play,
    Library,
    Editor,
    Mapperatorinator,
    SkinWorkshop,
    InterfaceWorkshop,
    Catalogue,
    Link,
    Continue(Resume),
    PlayQueue,
    ShowQueue,
    ClearQueue,
}

/// What the client knows and the menu shows.
pub(crate) struct Home<'a> {
    pub settings: &'a Settings,
    pub maps: &'a [MapInfo],
    pub revision: u32,
    pub last: Option<&'a LastPlay>,
    pub queue: &'a [Option<usize>],
    /// Nothing but the bundled beatmaps.
    pub empty: bool,
    /// Playing now: title and artist.
    pub song: (&'a str, &'a str),
    pub beat: Option<Beat>,
    pub levels: &'a [f32; BARS],
    /// Still coming in. Closing Ritsu would stop them.
    pub downloads: Vec<String>,
}

const IDLE: f64 = 6.;
const TRAVEL: f32 = 0.52;
const SONG: f32 = 5.2;

/// The logo as last drawn, here or in Song Select.
#[derive(Clone, Copy)]
struct Logo {
    home: bool,
    at: Pos2,
    side: f32,
    pass: u64,
}

struct Tip {
    text: String,
    start: f64,
}

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MenuMotion {
    parallax_scale: f32,
    response_ms: f32,
    silk_strength: f32,
}

impl Default for MenuMotion {
    fn default() -> Self {
        Self {
            parallax_scale: 1.,
            response_ms: 200.,
            silk_strength: 1.,
        }
    }
}

pub enum MenuUpdate {
    Motion(MenuMotion),
    Silk(egui::ColorImage),
    Circle(egui::ColorImage, egui::ColorImage),
}

impl MenuUpdate {
    pub fn motion(bytes: &[u8]) -> Result<Self, String> {
        let value: MenuMotion = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if !(0.0..=2.0).contains(&value.parallax_scale)
            || !(1.0..=1000.0).contains(&value.response_ms)
            || !(0.0..=1.0).contains(&value.silk_strength)
        {
            return Err(
                "Expected parallax_scale 0–2, response_ms 1–1000 and silk_strength 0–1".into(),
            );
        }
        Ok(Self::Motion(value))
    }
}

impl crate::Client {
    pub fn apply_menu_update(&mut self, ctx: &Context, update: MenuUpdate) {
        let menu = &mut self.menu;

        let upload =
            |name, image| crate::load_texture(ctx, name, image, egui::TextureOptions::LINEAR);
        match update {
            MenuUpdate::Motion(value) => menu.tuning = value,
            MenuUpdate::Silk(image) => menu.art(ctx).silk = upload("menu-silk", image),
            MenuUpdate::Circle(image, small) => {
                let art = menu.art(ctx);
                art.circle = upload("menu-circle", image);
                art.small_circle = upload("launch-circle", small);
            }
        }
        ctx.request_repaint();
    }

    /// Overlap PNG decoding with window creation. Upload on the render thread.
    pub fn prepare_menu(&mut self) {
        if self.menu.artwork.is_none() && self.menu.preparing.is_none() {
            self.menu.preparing = std::thread::Builder::new()
                .name("menu-art".into())
                .spawn(art::Prepared::decode)
                .ok();
        }
    }
}

#[derive(Default)]
pub(crate) struct Menu {
    tuning: MenuMotion,
    artwork: Option<art::Artwork>,
    preparing: Option<std::thread::JoinHandle<art::Prepared>>,
    covers: Cache,
    view: View,
    /// Reached with the keyboard.
    focus: Option<Item>,
    /// Under the pointer.
    over: Option<Item>,
    leave: leave::Leave,
    music: music::Music,
    /// Last frame shown: its number and time.
    seen: Option<(u64, f64)>,
    /// Last sign of the player, and where the pointer was.
    touched: f64,
    pointer: Option<Pos2>,
    /// When the buttons last came out.
    opened: Option<f64>,
    tip: Option<Tip>,
    last_tip: Option<usize>,
    song: (String, String),
    song_start: Option<f64>,
    /// Smoothed position of the pointer, from -1 to 1.
    lean: Vec2,
    /// Where the logo is held, how far it follows, and when it was let go.
    grab: Option<Pos2>,
    pull: Vec2,
    released: Option<f64>,
    logo: Option<Logo>,
    travel: Option<(Logo, f64)>,
    /// The beat of the last frame.
    beat: Option<i64>,
}

impl Menu {
    fn art(&mut self, ctx: &Context) -> &mut art::Artwork {
        self.artwork
            .get_or_insert_with(|| art::Artwork::load(ctx, self.preparing.take()))
    }

    /// The caller supplies the full square, including the part beyond the footer.
    pub(super) fn select_logo(&mut self, ui: &mut Ui, rect: Rect, enabled: bool) -> bool {
        let ctx = ui.ctx();
        let id = ui.id().with("select-logo");
        let side = rect.size().min_elem();
        let response = ui.interact(rect, id, Sense::click());
        let over = enabled
            && response
                .hover_pos()
                .is_some_and(|p| p.distance(rect.center()) <= side * 0.488);
        let zoom = animate(ctx, id, f32::from(over), 0., 0.2, out_quint);
        let (at, side) = self.travel(ctx, false, rect.center(), side * (1. + 0.1 * zoom));
        let art = self
            .artwork
            .get_or_insert_with(|| art::Artwork::load(ctx, self.preparing.take()));
        let image = if side * ctx.pixels_per_point() <= 130. {
            &art.small_circle
        } else {
            &art.circle
        };
        let mut p = ui.painter().clone();
        if self.travel.is_some() {
            p.set_clip_rect(ctx.screen_rect());
        }
        art::sprite(&p, image, at, side, 0., Color32::WHITE);
        if over {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        over && response.clicked()
    }

    /// Between the menu and Song Select, the logo flies from one place to the other.
    fn travel(&mut self, ctx: &Context, home: bool, at: Pos2, side: f32) -> (Pos2, f32) {
        let now = ctx.input(|i| i.time);
        let pass = ctx.cumulative_pass_nr();
        if let Some(old) = self.logo
            && old.home != home
            && old.pass + 3 >= pass
            && motion::moves(ctx)
        {
            self.travel = Some((old, now));
        }
        let mut place = (at, side);
        if let Some((from, start)) = self.travel {
            let t = (now - start) as f32 / TRAVEL;
            if t >= 1. || !motion::moves(ctx) {
                self.travel = None;
            } else {
                let t = out_expo(t.max(0.));
                place = (from.at.lerp(at, t), from.side + (side - from.side) * t);
                ctx.request_repaint();
            }
        }
        self.logo = Some(Logo {
            home,
            at: place.0,
            side: place.1,
            pass,
        });
        place
    }

    /// The question or the closing itself: nothing else may open.
    pub(crate) fn confirming_exit(&self) -> bool {
        self.leave.busy()
    }
    pub(crate) fn ask_exit(&mut self) {
        self.leave.ask();
    }
    /// The top bar makes room for the logo.
    pub(crate) fn alone(&self) -> bool {
        self.view == View::Closed
    }
    /// Its first buttons are out.
    pub(crate) fn at_top(&self) -> bool {
        self.view == View::Top
    }
    /// Shows the buttons, whatever was there before.
    pub(crate) fn open(&mut self) {
        self.view = View::Top;
        self.focus = None;
    }

    pub(crate) fn show(&mut self, ctx: &Context, enabled: bool, home: &Home<'_>) -> Choice {
        let now = ctx.input(|i| i.time);
        let pass = ctx.cumulative_pass_nr();
        let first = self.seen.is_none();
        if self.seen.is_none_or(|(seen, _)| seen + 1 < pass) {
            self.arrive(ctx, now, first, home);
        }
        let elapsed = self.seen.map_or(0., |(_, then)| (now - then) as f32);
        self.seen = Some((pass, now));
        self.covers.poll(ctx, home.revision);
        self.follow(ctx, now, elapsed, home);
        let settings = home.settings;
        self.leave
            .update(ctx, now, enabled, settings.exit_hold_ms, &home.downloads);

        let active = enabled && !self.leave.busy() && !kit::Menu::is_open(ctx);
        self.rest(ctx, now, active);
        let mut item = if active && !ctx.wants_keyboard_input() {
            self.keys(ctx, now, home)
        } else {
            None
        };
        let mut choice = Choice::None;
        crate::page(ctx, |ui| {
            if ui.max_rect().is_positive() {
                let (click, chosen) = self.draw(ui, now, active, home);
                item = item.or(click);
                choice = chosen;
            }
        });
        if let Some(art) = &self.artwork {
            let u = Frame::new(ctx.screen_rect(), false).u;
            self.leave.show(ctx, now, u, art, &home.downloads);
        }
        if let Some(item) = item {
            if let Some(cue) = item.cue() {
                cue::play(ctx, cue);
            }
            choice = self.activate(now, item, home);
            ctx.request_repaint();
        }
        choice
    }

    /// The menu appears: at launch, or back from another screen.
    fn arrive(&mut self, ctx: &Context, now: f64, first: bool, home: &Home<'_>) {
        if first {
            self.opened = Some(now - 0.2);
            cue::play(ctx, Cue::Welcome);
            self.song_start = self.title_visible(home).then_some(now);
        } else {
            self.view = View::Top;
        }
        self.song = (home.song.0.into(), home.song.1.into());
        self.focus = None;
        self.over = None;
        self.grab = None;
        self.pull = Vec2::ZERO;
        self.touched = now;
        self.seen = None;
        self.music = music::Music::default();
        self.tip = home.settings.menu_tips.then(|| {
            let mut tips = tips::all(ctx);
            let random = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |t| u64::from(t.subsec_nanos()) / 100);
            let index = tips::pick(tips.len(), self.last_tip, random);
            self.last_tip = Some(index);
            Tip {
                text: tips.swap_remove(index),
                start: now,
            }
        });
    }

    /// The top bar would cover the title of the song.
    fn title_visible(&self, home: &Home<'_>) -> bool {
        self.alone() || home.settings.hide_toolbar
    }

    /// Music, pointer and song title, once a frame.
    fn follow(&mut self, ctx: &Context, now: f64, elapsed: f32, home: &Home<'_>) {
        let still = motion::reduced(ctx);
        if still {
            self.music = music::Music::default();
        } else {
            self.music.update(elapsed, home.beat, home.levels);
        }
        // Under the pointer, the logo is heard to beat with the song.
        let beat = home.beat.map(|beat| beat.index);
        if let (Some(new), Some(old)) = (beat, std::mem::replace(&mut self.beat, beat))
            && new != old
            && self.over == Some(Item::Logo)
        {
            let first = new.rem_euclid(4) == 0;
            cue::play(ctx, if first { Cue::Downbeat } else { Cue::Beat });
        }
        if home.beat.is_some() && !still || self.music.moving() {
            ctx.request_repaint();
        }
        if (self.song.0.as_str(), self.song.1.as_str()) != home.song {
            self.song = (home.song.0.into(), home.song.1.into());
            self.song_start = self.title_visible(home).then_some(now);
        }
        let screen = ctx.screen_rect();
        let target = if home.settings.menu_parallax && !still && screen.is_positive() {
            let pointer = ctx.input(|i| i.pointer.latest_pos());
            let away = pointer.map_or(Vec2::ZERO, |p| (p - screen.center()) * 2. / screen.size());
            away.clamp(Vec2::splat(-1.), Vec2::splat(1.))
        } else {
            Vec2::ZERO
        };
        let near = crate::live_visuals::menu_response(elapsed, self.tuning.response_ms);
        self.lean += (target - self.lean) * near;
        if (target - self.lean).length() > 0.002 {
            ctx.request_repaint();
        } else {
            self.lean = target;
        }
    }

    /// The player is there, even without a gesture.
    pub(crate) fn stay(&mut self, ctx: &Context) {
        self.touched = ctx.input(|i| i.time);
    }

    /// Six seconds without the player leave the logo alone.
    fn rest(&mut self, ctx: &Context, now: f64, active: bool) {
        let (pointer, input) = ctx.input(|i| {
            let input = i.events.iter().any(|event| {
                matches!(
                    event,
                    Event::Key { .. }
                        | Event::Text(_)
                        | Event::PointerButton { .. }
                        | Event::MouseWheel { .. }
                        | Event::Touch { .. }
                )
            });
            (i.pointer.latest_pos(), input)
        });
        if input || !active || pointer != self.pointer {
            self.touched = now;
        }
        self.pointer = pointer;
        if self.view == View::Closed {
            return;
        }
        let left = IDLE - (now - self.touched);
        if left <= 0. {
            self.view = View::Closed;
            self.focus = None;
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(left));
        }
    }

    fn reopen(&mut self, now: f64) {
        self.open();
        self.opened = Some(now);
        self.song_start = None;
    }

    fn cards(&self, home: &Home<'_>) -> Vec<Item> {
        if self.view != View::Top {
            vec![]
        } else if home.empty {
            vec![Item::Catalogue, Item::Link]
        } else {
            let last = home.last.map(|_| Item::Resume);
            let queue = (!home.queue.is_empty()).then_some(Item::Queue);
            last.into_iter().chain(queue).collect()
        }
    }

    fn keys(&mut self, ctx: &Context, now: f64, home: &Home<'_>) -> Option<Item> {
        use crate::shortcuts::{Command as Cmd, consume};
        let escape = once(ctx, Key::Escape);
        if self.view == View::Closed {
            if escape {
                self.leave.hold(now);
                ctx.request_repaint();
            } else if any_key(ctx) {
                cue::play(ctx, Cue::Logo);
                self.reopen(now);
            }
            return None;
        }
        if escape {
            cue::play(ctx, Cue::Fold);
            self.focus = None;
            self.view = match self.view {
                View::Create => View::Top,
                _ => View::Closed,
            };
            return None;
        }
        let stacked = home.settings.menu_stacked;
        let buttons = self.view.buttons(stacked);
        let cards = self.cards(home);
        let mut moved = false;
        for key in [
            Key::ArrowLeft,
            Key::ArrowRight,
            Key::ArrowUp,
            Key::ArrowDown,
        ] {
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                self.focus = state::walk(self.focus, key, buttons, &cards, stacked);
                moved = true;
            }
        }
        for (modifiers, back) in [(Modifiers::SHIFT, true), (Modifiers::NONE, false)] {
            if ctx.input_mut(|i| i.consume_key(modifiers, Key::Tab)) {
                self.focus = state::tab(self.focus, back, buttons, &cards);
                moved = true;
            }
        }
        if moved {
            cue::play(ctx, Cue::HoverButton);
        }
        let other = ctx.memory(|m| m.focused());
        if let Some(id) = other.filter(|_| moved) {
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
        // Enter belongs to whatever else has the keyboard.
        if (moved || other.is_none())
            && (consume(ctx, Cmd::Primary) || consume(ctx, Cmd::PrimaryAlt))
        {
            return Some(self.focus.unwrap_or(Item::Logo));
        }
        if self.view == View::Create {
            return if consume(ctx, Cmd::EditBeatmap) || once(ctx, Key::E) || once(ctx, Key::B) {
                Some(Item::Editor)
            } else if once(ctx, Key::S) || once(ctx, Key::W) {
                Some(Item::SkinWorkshop)
            } else if once(ctx, Key::I) {
                Some(Item::InterfaceWorkshop)
            } else if once(ctx, Key::M) {
                Some(Item::Mapperatorinator)
            } else {
                None
            };
        }
        let command = [
            (Cmd::Options, Item::Settings),
            (Cmd::OptionsAlt, Item::Settings),
            (Cmd::Play, Item::Play),
            (Cmd::OpenLibrary, Item::Library),
            (Cmd::Create, Item::Create),
            (Cmd::EditBeatmap, Item::Editor),
            (Cmd::Continue, Item::Resume),
        ]
        .into_iter()
        .find_map(|(command, item)| consume(ctx, command).then_some(item));
        if command.is_some() {
            return command;
        }
        if consume(ctx, Cmd::Exit) {
            self.leave.ask();
            return None;
        }
        [(Key::W, Item::Create), (Key::B, Item::Editor)]
            .into_iter()
            .find_map(|(key, item)| once(ctx, key).then_some(item))
    }

    fn activate(&mut self, now: f64, item: Item, home: &Home<'_>) -> Choice {
        let view = self.view;
        self.focus = None;
        self.over = None;
        match item {
            Item::Logo if view == View::Closed => self.reopen(now),
            Item::Create => self.view = View::Create,
            Item::Exit => self.leave.close(now, &home.downloads),
            _ => self.view = View::Top,
        }
        match item {
            Item::Logo if view == View::Top => Choice::Play,
            Item::Logo if view == View::Create => Choice::Editor,
            Item::Logo | Item::Create | Item::Exit | Item::Back => Choice::None,
            Item::Settings => Choice::Settings,
            Item::Play => Choice::Play,
            Item::Library => Choice::Library,
            Item::Editor => Choice::Editor,
            Item::SkinWorkshop => Choice::SkinWorkshop,
            Item::InterfaceWorkshop => Choice::InterfaceWorkshop,
            Item::Mapperatorinator => Choice::Mapperatorinator,
            Item::Resume if home.last.is_some() => Choice::Continue(Resume::Play),
            Item::Resume => Choice::Play,
            Item::Queue => Choice::PlayQueue,
            Item::Catalogue => Choice::Catalogue,
            Item::Link => Choice::Link,
        }
    }

    /// The logo follows the pointer that holds it, less and less, then springs back.
    fn drag(&mut self, ctx: &Context, now: f64, over: bool, u: f32) -> Vec2 {
        let (pressed, down, pointer) = ctx.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_down(),
                i.pointer.latest_pos(),
            )
        });
        if pressed && over {
            self.grab = pointer;
        }
        if let (Some(from), Some(to), true) = (self.grab, pointer, down) {
            // The curve was tuned in pixels at 1080p.
            let far = (to - from) * 10. / u;
            self.pull = if far.length() > 3. {
                far * far.length().powf(-0.4) * u * 0.1
            } else {
                Vec2::ZERO
            };
            self.released = Some(now);
            return self.pull;
        }
        self.grab = None;
        let age = self.released.map_or(1., |at| (now - at) as f32 / 0.8);
        if self.pull == Vec2::ZERO || age >= 1. || motion::reduced(ctx) {
            self.pull = Vec2::ZERO;
            return Vec2::ZERO;
        }
        ctx.request_repaint();
        self.pull * (1. - out_elastic(age))
    }

    fn draw(
        &mut self,
        ui: &mut Ui,
        now: f64,
        active: bool,
        home: &Home<'_>,
    ) -> (Option<Item>, Choice) {
        let ctx = ui.ctx().clone();
        let ctx = &ctx;
        let screen = ui.max_rect();
        let settings = home.settings;
        let usual = Frame::new(screen, settings.menu_stacked);
        let u = usual.u;
        // Its parts are being arranged: all of them show.
        let arranged = arrange::watched(ctx);
        let sets = &settings.interface;
        let stage = Stage { ctx, screen, sets };
        let base = usual.extent();
        let placement = sets.placement(Slot::HomeMenu);
        let there = placed(screen, base, Align2::CENTER_CENTER, sets, Slot::HomeMenu);
        arrange::note_all(ctx, sets, &[(Slot::HomeMenu, there)]);
        let frame = usual.scaled(placement.scale);
        let hidden = !placement.visible;
        let id = ui.id().with("menu");
        let still = motion::reduced(ctx);
        if self.view == View::Closed && ctx.data(|d| d.get_temp(id.with("arranged"))) == Some(true)
        {
            self.view = View::Top;
        }
        ctx.data_mut(|d| d.insert_temp(id.with("arranged"), arranged));
        let response = ui.interact(screen, id, Sense::CLICK);
        let pointer = response.hover_pos().filter(|_| active);

        // One number carries the logo from the middle to its place by the buttons.
        let unfolded = self.view != View::Closed;
        let time = match (motion::moves(ctx), unfolded) {
            (false, _) => 0.,
            (_, true) => 0.5,
            (_, false) => 0.8,
        };
        let open = animate(
            ctx,
            id.with("open"),
            f32::from(unfolded),
            0.,
            time,
            out_expo,
        );
        let ((lone, large), (near, _)) = (usual.logo(false), usual.logo(true));
        let small = frame.logo(true).1;
        let near = there.center() + (near - base.center()) * placement.scale;
        let shift = crate::live_visuals::logo_offset(self.lean) * u;
        let center = lone.lerp(near, open) + shift;
        let rest = large + (small - large) * open;

        // Without the logo, the keys and the bar still lead everywhere.
        let gone = hidden && unfolded;
        let on_logo = !gone && pointer.is_some_and(|q| q.distance(center) <= rest * 0.488);
        let pull = self.drag(ctx, now, on_logo, u);
        let held = self.grab.is_some();

        let widths = |view: View, item: Item| {
            let shown = view == self.view;
            let over = shown && self.lit(item);
            let target = if shown {
                frame.width(view, item, over) / frame.u
            } else {
                0.
            };
            let place = view.buttons(true).iter().position(|&i| i == item);
            let delay = if shown && !over && frame.stacked {
                place.unwrap_or(0) as f32 * 0.025
            } else {
                0.
            };
            let wide = if motion::moves(ctx) { 0.45 } else { 0. };
            frame.u * animate(ctx, id.with((view, item)), target, delay, wide, out_expo)
        };
        let boxes = frame.buttons(center, widths);
        let cards = self.cards(home);
        let show_cards = motion::toggle(ctx, id.with("cards"), self.view == View::Top, 0.3);
        let from = if motion::moves(ctx) { -2. * u } else { 0. };
        let slide = vec2(from * (1. - out_quint(show_cards)), 0.);
        let [resume, queue] = frame.cards(
            center + slide,
            !home.empty && home.last.is_some(),
            !home.empty && !home.queue.is_empty(),
        );
        let part = |slot, rect: Option<Rect>| {
            let shown = self.view == View::Top;
            let rect = rect.filter(|_| shown || !arranged)?;
            stage.place(slot, rect, frame.u, Align2::LEFT_TOP)
        };
        let [resume, queue] = [part(Slot::HomeLast, resume), part(Slot::HomeQueue, queue)];
        let units = [resume, queue].map(|stand| stand.map_or(u, |stand| stand.u));
        let [resume, queue] = [resume, queue].map(|stand| stand.map(|stand| stand.rect));
        let places = [(Item::Resume, resume), (Item::Queue, queue)];

        // What is under the pointer, now that everything has its place.
        let shape = draw::button_shape(&frame);
        let inside = |rect: Rect| {
            pointer.is_some_and(|q| shape.contains(Region::new(layout::slanted(rect)), q))
        };
        let over = if on_logo {
            Some(Item::Logo)
        } else if let Some(found) = boxes.iter().rev().find(|(view, _, rect)| {
            !gone && *view == self.view && rect.width() > 8. * frame.u && inside(*rect)
        }) {
            Some(found.1)
        } else {
            places
                .iter()
                .find(|(item, rect)| cards.contains(item) && rect.is_some_and(inside))
                .map(|(item, _)| *item)
        };
        if over != self.over {
            ctx.request_repaint();
            if over.is_some() {
                self.focus = None;
                cue::play(ctx, Cue::HoverButton);
            }
        }
        self.over = over;
        if over.is_some() {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }

        let p = ui.painter().clone();
        let art = self
            .artwork
            .get_or_insert_with(|| art::Artwork::load(ctx, self.preparing.take()));
        let back = if settings.menu_parallax {
            let offset = crate::live_visuals::menu_offset(self.lean);
            let scale = u * self.tuning.parallax_scale;
            screen
                .expand(2.5_f32.max(offset.abs().max_elem()) * scale)
                .translate(offset * scale)
        } else {
            screen
        };
        art.background(
            &p,
            back,
            open,
            settings.menu_moves(),
            self.tuning.silk_strength,
        );
        self.music.edges(&p, screen, u);
        let opened = self.opened.map_or(9., |at| (now - at) as f32);
        if !still {
            if opened < 0.6 {
                ctx.request_repaint();
            }
            self.music.around(&p, center + pull, rest, now, opened);
        }
        let mut click = None;
        if show_cards > 0. {
            for (i, (item, rect)) in places.into_iter().enumerate() {
                let Some(rect) = rect else { continue };
                let lit = self.over == Some(item) || self.focus == Some(item);
                let light = motion::toggle(ctx, id.with((item, "light")), lit, 0.15);
                let slot = [Slot::HomeLast, Slot::HomeQueue][i];
                arrange::part(ui, sets, slot, |ui| {
                    let mut p = ui.painter().clone();
                    p.multiply_opacity(show_cards);
                    if item == Item::Resume {
                        spot::mark(ctx, "home.resume", layout::slanted(rect), Form::Leaning);
                        let frame = Frame {
                            u: units[i],
                            ..frame
                        };
                        draw::resume(&p, &frame, rect, light, home, &mut self.covers);
                    } else {
                        draw::queue(&p, units[i], rect, light, home);
                    }
                });
            }
            let mut p = p.clone();
            p.set_opacity(show_cards);
            if home.empty {
                let rects = draw::nothing(&p, frame.u, frame.empty(center + slide));
                for (item, name, kind, rect) in [
                    (
                        Item::Catalogue,
                        tr("empty.get"),
                        kit::Kind::Primary,
                        rects[0],
                    ),
                    (Item::Link, tr("empty.link"), kit::Kind::Normal, rects[1]),
                ] {
                    let usable = active && self.view == View::Top;
                    let hit = kit::Button::new(name, kind)
                        .enabled(usable || show_cards < 1.)
                        .show(ui, id.with(item), rect, frame.u);
                    if hit.clicked && usable {
                        click = Some(item);
                    }
                    if self.focus == Some(item) {
                        Panel::new(Color32::WHITE)
                            .rounded(0.8 * u)
                            .ring(0.25 * u, LILAC)
                            .paint(&p, Region::new(rect));
                    }
                }
            }
        }

        // The logo is over everything it touches.
        let draw = |ui: &mut Ui| {
            let p = ui.painter().clone();
            if !frame.stacked && open > 0. {
                let band = Rect::from_center_size(
                    pos2(screen.center().x, center.y),
                    vec2(screen.width(), layout::BAND * frame.u * open),
                );
                let gray = Color32::from_gray(50);
                p.rect_filled(band, 0., gray.gamma_multiply((open * 1.6).min(1.)));
            }
            let (turn, hop) = match home.beat.filter(|_| !still) {
                Some(beat) => {
                    let t = ((beat.index.rem_euclid(2)) as f32 + beat.phase) * std::f32::consts::PI;
                    (t.cos() * 6_f32.to_radians(), t.sin().abs() * 1.1)
                }
                None => (0., 0.),
            };
            for &(view, item, rect) in &boxes {
                let shown = view == self.view;
                let opacity = motion::toggle(ctx, id.with((view, item, "fade")), shown, 0.25);
                if opacity <= 0. || rect.width() < 1. {
                    continue;
                }
                let lit = shown && (self.over == Some(item) || self.focus == Some(item));
                let light = motion::toggle(ctx, id.with((view, item, "light")), lit, 0.15);
                let name = match item {
                    Item::Library => "home.library",
                    Item::Create => "home.create",
                    _ => "",
                };
                if shown && !name.is_empty() {
                    let seen = draw::visible(&frame, item, rect);
                    spot::mark(ctx, name, layout::slanted(seen), Form::Leaning);
                }
                let mut p = p.clone();
                p.multiply_opacity(opacity);
                draw::Button {
                    view,
                    item,
                    rect,
                    light,
                    dance: if lit { (turn, hop) } else { (0., 0.) },
                }
                .paint(&p, &frame);
            }
            // The logo, over everything it touches.
            let swell = if held {
                animate(ctx, id.with("swell"), 0.93, 0., 1., out_quint)
            } else {
                let target = if on_logo { 1.07 } else { 1. };
                animate(ctx, id.with("swell"), target, 0., 0.6, out_elastic)
            };
            let pulse = match home.beat.filter(|_| !still) {
                Some(beat) => 1. + 0.022 * (1. - beat.phase.clamp(0., 1.)).powi(2),
                None => 1.,
            };
            let swell = if still { 1. } else { swell * pulse };
            let glow = motion::toggle(ctx, id.with("glow"), on_logo, 0.2);
            let (at, side) = self.travel(ctx, true, center + pull, rest * swell);
            let art = self.artwork.as_ref().expect("loaded above");
            let disc = Rect::from_center_size(at, Vec2::splat(side * 0.97));
            spot::mark(ctx, "home.logo", disc, Form::Round);
            let shadow = Color32::from_black_alpha(119)
                .lerp_to_gamma(Color32::from_rgba_unmultiplied(205, 176, 251, 136), glow);
            Panel::new(Color32::from_rgb(33, 28, 48))
                .rounded(disc.width() * 0.5)
                .shadow(vec2(0., 0.6 * u * (1. - glow)), 2.4 * u, shadow)
                .paint(&p, Region::new(disc));
            art::sprite(&p, &art.circle, at, side, 0., Color32::WHITE);
            let light = (self.music.glow * 0.16 + glow * 0.04) * 255.;
            if light >= 1. {
                let light = light as u8;
                let tint = Color32::from_rgba_premultiplied(light, light, light, 0);
                art::sprite(&p, &art.circle, at, side, 0., tint);
            }
        };
        if !gone {
            arrange::part(ui, sets, Slot::HomeMenu, draw);
        }

        self.words(ui, now, &stage, u, home);
        if !still {
            self.music.fountains(&p, screen);
        }
        let dark = self.leave.darkness(ctx, now, settings.exit_hold_ms);
        if dark > 0. {
            let cover = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("ritsu-leaving"),
            ));
            cover.rect_filled(ctx.screen_rect(), 0., Color32::BLACK.gamma_multiply(dark));
        }

        if let Some(item) = self.over.filter(|i| *i != Item::Logo) {
            let rect = boxes
                .iter()
                .find(|b| b.0 == self.view && b.1 == item)
                .map(|b| b.2)
                .or_else(|| places.iter().find(|p| p.0 == item).and_then(|p| p.1));
            if let Some(rect) = rect {
                self.hint(ui, id.with((item, "hint")), rect, u, item);
            }
        }
        let secondary = response.secondary_clicked();
        if let Some(q) = pointer.filter(|_| secondary)
            && let Some(item @ (Item::Resume | Item::Queue)) = self.over
        {
            kit::Menu::open(ctx, id.with((item, "menu")), q);
            self.focus = None;
        }
        if response.clicked() && active {
            click = click.or(match self.over {
                None if self.view == View::Closed => Some(Item::Logo),
                over => over,
            });
        }
        (click, self.actions(ui, id, u))
    }

    fn lit(&self, item: Item) -> bool {
        self.over == Some(item) || self.focus == Some(item)
    }

    /// The tip, and the title of a new song.
    fn words(&mut self, ui: &mut Ui, now: f64, stage: &Stage<'_>, u: f32, home: &Home<'_>) {
        let ctx = stage.ctx;
        let arranged = arrange::watched(ctx);
        if !home.settings.menu_tips {
            self.tip = None;
        }
        let place = draw::tip_place(stage.screen, u);
        let place = stage.place(Slot::HomeTip, place, u, Align2::CENTER_BOTTOM);
        let mut tip = None;
        if let Some(now_shown) = &self.tip {
            let age = (now - now_shown.start) as f32;
            let letters = now_shown.text.chars().filter(|c| *c != '*').count();
            let opacity = tips::opacity(age, letters);
            if opacity > 0. {
                let scale = if motion::reduced(ctx) {
                    1.
                } else {
                    0.9 + 0.1 * tips::rise(age)
                };
                tip = Some((opacity, scale, now_shown.text.clone()));
            }
            if tips::over(age, letters) {
                self.tip = None;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(
                    if opacity > 0. && opacity < 1. { 0 } else { 100 },
                ));
            }
        }
        if arranged && home.settings.menu_tips {
            let text = tip.map(|tip| tip.2);
            let text = text.or_else(|| tips::all(ctx).into_iter().next());
            tip = text.map(|text| (1., 1., text));
        }
        if let (Some(place), Some((opacity, scale, text))) = (place, tip) {
            place.show(ui, |ui| {
                let mut p = ui.painter().clone();
                p.multiply_opacity(opacity);
                draw::tip(&p, place.rect, place.u, scale, &text);
            });
        }

        let place = draw::song_place(stage.screen, u);
        let place = stage.place(Slot::HomeSong, place, u, Align2::RIGHT_TOP);
        let mut opacity = f32::from(arranged);
        if let Some(start) = self.song_start {
            let t = (now - start) as f32 / SONG;
            if t >= 1. {
                self.song_start = None;
            } else {
                opacity = opacity.max((t / 0.08).min((1. - t) / 0.16).clamp(0., 1.));
                ctx.request_repaint();
            }
        }
        if let Some(place) = place.filter(|_| opacity > 0.) {
            place.show(ui, |ui| {
                let mut p = ui.painter().clone();
                p.multiply_opacity(opacity);
                draw::song(&p, place.rect, place.u, home.song);
            });
        }
    }

    fn hint(&self, ui: &Ui, id: egui::Id, rect: Rect, u: f32, item: Item) {
        let text = draw::hint(ui.ctx(), item);
        let hit = Press {
            response: ui.interact(rect, id, Sense::hover()),
            hover: 0.,
            held: 0.,
            clicked: false,
            secondary: false,
            focused: false,
        };
        kit::tip(ui, &hit, u, &text);
    }

    /// What a right click on a card offers.
    fn actions(&self, ui: &Ui, id: egui::Id, u: f32) -> Choice {
        use kit::Entry;
        let owner = |item: Item| id.with((item, "menu"));
        let resume = [
            Entry::new(tr("continue.play"), drawing::PLAY),
            Entry::new(tr("continue.show"), drawing::NOTE),
            Entry::new(tr("continue.add"), drawing::QUEUE),
        ];
        match kit::Menu::show(ui, owner(Item::Resume), u, &resume) {
            Some(0) => return Choice::Continue(Resume::Play),
            Some(1) => return Choice::Continue(Resume::Reveal),
            Some(_) => return Choice::Continue(Resume::Queue),
            None => {}
        }
        let queue = [
            Entry::new(tr("queue.play_next"), drawing::PLAY),
            Entry::new(tr("queue.show"), drawing::QUEUE),
            Entry::new(tr("queue.clear"), drawing::TRASH).danger(),
        ];
        match kit::Menu::show(ui, owner(Item::Queue), u, &queue) {
            Some(0) => Choice::PlayQueue,
            Some(1) => Choice::ShowQueue,
            Some(_) => Choice::ClearQueue,
            None => Choice::None,
        }
    }
}

/// A key pressed once, not held, without modifiers.
fn once(ctx: &Context, key: Key) -> bool {
    ctx.input_mut(|i| {
        let pressed = i.events.iter().any(|event| {
            matches!(event, Event::Key { key: k, pressed: true, repeat: false, modifiers, .. }
                if *k == key && modifiers.is_none())
        });
        pressed && i.consume_key(Modifiers::NONE, key)
    })
}

/// Any key but the ones that already do something everywhere. It is used up.
fn any_key(ctx: &Context) -> bool {
    ctx.input_mut(|i| {
        let mut found = false;
        i.events.retain(|event| match event {
            Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } if !modifiers.alt && !modifiers.ctrl && !modifiers.command => {
                let name = key.name();
                let function = name.len() > 1
                    && name.starts_with('F')
                    && name[1..].chars().all(|c| c.is_ascii_digit());
                let plain = !function && *key != Key::Escape;
                found |= plain;
                !plain
            }
            _ => true,
        });
        found
    })
}
