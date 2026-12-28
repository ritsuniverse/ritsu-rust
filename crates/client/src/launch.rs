//! The screen between the choice of a beatmap and the play.
//! PlayerLoader and BeatmapMetadataDisplay (ppy, MIT).
use crate::{
    Client,
    arrange::{self, Stage},
    carousel,
    chips::Chips,
    footer::{self, Tile},
    map_panel::{pill, pill_width},
    quick::{Offset, Quick},
    shortcuts::Command as Cmd,
    song_select::modern::{
        draw::{ARTIST, SOFT, leaning, line, slanted, white},
        graph::Graph,
        stats,
    },
    theme::backdrop,
};
use egui::{Align2, Color32, Context, Id, Key, Painter, Rect, Ui, pos2, vec2};
use ritsu_contracts::{
    MapInfo, Settings,
    interface::Slot,
    profiles::PlayConfig,
    run::{Before, Clicks, Loading},
};
use ritsu_framework::ui::spot::{self, Form};
use ritsu_framework::ui::{
    Grid, Label, Panel, Picture, Region,
    colors::*,
    drawing, kit,
    motion::{self, out_quint},
};
use ritsu_lang::{count, tr};

#[cfg(test)]
mod tests;

/// Text and lengths of the design, in units of the grid.
const REM: f32 = 0.914;
/// Without a move of the pointer, what it lies on no longer holds the start.
const IDLE: f32 = 1.5;

pub struct Launch<'a> {
    pub map: &'a MapInfo,
    pub cover: Option<&'a std::path::Path>,
    pub revision: u64,
    pub config: &'a PlayConfig,
    /// Seconds since the screen opened.
    pub elapsed: f32,
    /// Nothing is open over it.
    pub enabled: bool,
    pub replay: bool,
    pub clicks: Option<&'a Clicks>,
    /// Limit of the offset, on each side.
    pub most: i32,
    /// Of the queue, after this one.
    pub left: Option<usize>,
    /// Until it starts by itself, from 0 to 1.
    pub progress: Option<f32>,
}

#[derive(Default)]
pub struct Response {
    pub back: bool,
    pub start: bool,
    pub mods: bool,
    /// Something is being set or read: the play waits.
    pub paused: bool,
    pub settings: bool,
    pub visual_hover: bool,
}

/// Height of each part of the column in the middle.
struct Column {
    cover: egui::Vec2,
    /// The one it was measured with.
    unit: f32,
    loading: Loading,
    meta: Vec<(String, String)>,
    /// Which pieces of `meta` go on each line.
    lines: Vec<std::ops::Range<usize>>,
    mods: Vec<String>,
    plain: Option<ritsu_contracts::Difficulty>,
    now: Option<ritsu_contracts::Difficulty>,
    /// From 0 to 1 when the start is held.
    hold: f32,
}
impl Column {
    /// Without the mods.
    fn height(&self) -> f32 {
        let lines = 2.6 * self.lines.len() as f32;
        match self.loading {
            Loading::Cover => self.cover.y / self.unit + 5.4 + 12.2 + lines,
            Loading::Logo => 44. + 2.4 * self.meta.len() as f32,
            Loading::Corner => 14.6 + lines,
        }
    }
}

impl Client {
    pub fn launch(
        &mut self,
        ctx: &Context,
        page: &Launch<'_>,
        settings: &mut Settings,
        offset: &mut i32,
    ) -> Response {
        self.heading.update_cover(ctx, page.cover, page.revision);
        self.settings.launching = true;
        let mut lent = None;
        if self.settings.arranging() {
            arrange::watch(ctx);
            lent = Some(self.settings.now().clone());
        }
        let own = &mut *settings;
        let settings = lent.as_mut().unwrap_or(own);
        let mut answer = Response::default();
        crate::page(ctx, |ui| {
            answer = self.launch_screen(ui, page, settings, offset);
        });
        arrange::restack(ctx, &settings.interface);
        if self.settings.arranging() {
            self.settings.arranged(arrange::parts(ctx));
        } else if page.enabled
            && !crate::kit::Select::is_open(ctx)
            && !ctx.wants_keyboard_input()
            && crate::shortcuts::consume(ctx, Cmd::EditInterface)
        {
            self.edit_screen(settings, None);
        }
        // Only the news about the volume can be answered from here.
        self.notices.update(ctx.input(|i| i.time), false, false);
        let unit = crate::topbar::unit(ctx.screen_rect());
        if let Some(crate::notices::Follow::Volume) = self.toasts(ctx, unit, false) {
            self.restore_volume();
        }
        answer.paused |= self.notices.over() || self.guide.holds_launch(settings);
        answer
    }

    pub(crate) fn launch_screen(
        &mut self,
        ui: &mut Ui,
        page: &Launch<'_>,
        settings: &mut Settings,
        offset: &mut i32,
    ) -> Response {
        let ctx = &ui.ctx().clone();
        let screen = ui.max_rect();
        let u = Grid::new(screen).unit;
        let id = Id::new("launch");
        let mut answer = Response::default();
        if !page.enabled {
            ui.disable();
        }

        let visual = id.with("visual");
        let seen = ctx.data(|d| d.get_temp::<bool>(visual)).unwrap_or(false);
        let real = motion::toggle(ctx, id.with("real"), seen, 0.3);
        let mix = |a: f32, b: f32| a + (b - a) * real;
        backdrop(ui.painter(), screen);
        // Stable shows its background as it is, a little darker.
        let corner = settings.loading() == Loading::Corner;
        let blur = mix(if corner { 0. } else { 0.6 }, settings.blur);
        self.heading
            .draw_loading_cover(ui.painter(), screen, blur, 0);
        let dark = (mix(if corner { 0.15 } else { 0.62 }, settings.dim) * 255.) as u8;
        let veil = Color32::from_rgba_unmultiplied(11, 10, 18, dark);
        ui.painter().rect_filled(screen, 0, veil);

        // What the pointer lies on holds the start, unless it is left there.
        let still = id.with("still");
        let moved = ctx.input(|i| {
            i.pointer.delta() != egui::Vec2::ZERO
                || i.pointer.any_down()
                || i.pointer.any_released()
                || i.raw_scroll_delta.y != 0.
        });
        let idle = ctx.data_mut(|d| {
            let last = d.get_temp_mut_or_insert_with(still, || 0f32);
            if *last > page.elapsed || moved {
                *last = page.elapsed;
            }
            page.elapsed - *last >= IDLE
        });

        let sides = out_quint(((page.elapsed - 0.3) / 0.5).clamp(0., 1.));
        let sides = if motion::reduced(ctx) { 1. } else { sides };
        let edge = settings.play.quick_edge;
        let (panel, tucked, open) = quick_place(ui, screen, u, edge, 1. - sides);
        let sets = settings.interface.clone();
        let stage = Stage {
            ctx,
            screen,
            sets: &sets,
        };
        // Tucked at the edge, it stays there.
        let stand = if edge {
            None
        } else {
            stage.stand(Slot::LaunchQuick, panel, u)
        };
        let hidden = !edge && stand.is_none();
        let (panel, inner) = stand.map_or((panel, u), |s| (s.rect, s.u));
        let over = !hidden && (open || ui.rect_contains_pointer(panel));
        if tucked < 1. && !hidden {
            if edge {
                let face = panel.with_min_x(panel.left() - 1.6 * u);
                Panel::new(BACKGROUND).paint(ui.painter(), Region::new(face));
            }
            let mut side = ui.new_child(egui::UiBuilder::new().max_rect(panel));
            side.multiply_opacity(sides);
            let quick = Quick {
                offset: (!page.replay).then_some(Offset {
                    value: offset,
                    clicks: page.clicks,
                    most: page.most,
                    locked: false,
                }),
                input: !page.replay,
                settings,
            };
            let set = arrange::part(&mut side, &sets, Slot::LaunchQuick, |ui| {
                quick.show(ui, id.with("quick"), panel, inner)
            });
            answer.visual_hover = set.visual;
            answer.paused |= set.busy;
        }
        if tucked < 1. && !hidden {
            spot::mark(ctx, "launch.quick", panel, Form::Upright);
        }
        if tucked > 0. {
            let strip = Rect::from_min_max(
                pos2(screen.right() - 6. * u, screen.top()),
                pos2(screen.right(), screen.bottom() - footer::HEIGHT * u),
            );
            if tucked >= 1. {
                spot::mark(ctx, "launch.quick", strip, Form::Upright);
            }
            let p = &mut ui.painter().clone();
            p.multiply_opacity(tucked);
            Panel::new(RAISED).paint(p, Region::new(strip));
            drawing::GEAR.paint(p, strip.center(), 2.6 * u, TEXT, 0.);
        }
        ctx.data_mut(|d| d.insert_temp(visual, answer.visual_hover));
        let focused = page.replay || ctx.input(|i| i.focused);
        answer.paused |= !page.enabled || !focused || (over && !idle);
        if page.enabled && !over && crate::wheel_now(ctx).is_none() {
            crate::let_wheel_set_volume(ctx, crate::Wheel::Volume);
        }

        let side: f32 = if edge { 6. } else { 40. };
        let room = screen
            .shrink2(vec2(side.min(screen.width() / u * 0.3) * u, 0.))
            .with_max_y(screen.bottom() - 9. * u);
        // PlayerLoader.contentIn of osu!lazer.
        let come = motion::come(ctx, id.with("come"), 0, 0., 0.5, 0.65);
        let size = 1. - 0.3 * come.left;
        let hold = motion::toggle(ctx, id.with("held"), answer.paused, 0.3);
        self.middle(ui, page, settings, room, u * size, come.shown, hold);

        footer::bar(ui, screen, u);
        if let Some(progress) = page.progress {
            let y = screen.bottom() - footer::HEIGHT * u;
            let line = Rect::from_min_max(pos2(screen.left(), y - 0.5 * u), {
                pos2(screen.right(), y)
            });
            let p = ui.painter();
            p.rect_filled(line, 0, white(12));
            let done = line.with_max_x(line.left() + line.width() * progress);
            p.rect_filled(done, 0, PINK);
        }
        self.launch_footer(ui, page, settings, screen, u, &mut answer);
        answer
    }

    fn launch_footer(
        &self,
        ui: &Ui,
        page: &Launch<'_>,
        settings: &Settings,
        screen: Rect,
        u: f32,
        answer: &mut Response,
    ) {
        let ctx = ui.ctx();
        let id = Id::new("launch");
        answer.back = footer::back(ui, id.with("back"), footer::back_place(screen, u), u);
        let start = Tile {
            key: Key::Enter.name(),
            strong: settings.play.start_key,
            ..Tile::new(id.with("start"), tr("launch.start"), drawing::PLAY, PINK)
        };
        let place = footer::place(screen, u, 0, 2);
        spot::mark(ctx, "launch.start", slanted(place), Form::Leaning);
        answer.start = start.show(ui, place, u).0;
        if !page.replay {
            let key = Cmd::Mods.active(ctx).label();
            let green = Color32::from_rgb(178, 255, 102);
            let mods = Tile {
                key: &key,
                hint: tr("launch.mods_tip"),
                badge: page.config.codes().len(),
                ..Tile::new(id.with("mods"), tr("select.mods"), drawing::MODS, green)
            };
            answer.mods = mods.show(ui, footer::place(screen, u, 1, 2), u).0;
        }
        if !page.enabled {
            return;
        }
        answer.back |= ritsu_framework::ui::escape(ctx, id);
        answer.settings = Cmd::Settings.pressed(ctx);
        answer.mods |= !page.replay && Cmd::Mods.pressed(ctx);
        if ctx.memory(|m| m.focused()).is_none() {
            answer.start |= ctx.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Space));
        }
    }

    /// The beatmap, then what there is to beat.
    #[allow(clippy::too_many_arguments)]
    fn middle(
        &mut self,
        ui: &mut Ui,
        page: &Launch<'_>,
        settings: &Settings,
        room: Rect,
        unit: f32,
        opacity: f32,
        hold: f32,
    ) {
        let ctx = &ui.ctx().clone();
        let r = REM * unit;
        let map = page.map;
        let (song, look) = (self.about.song.clone(), settings.play);
        let rate = page.config.rate();
        let insight = song.insight.as_deref();
        let now = insight.map(|i| i.now).or(map.difficulty);
        let plain = insight.map(|i| i.plain);
        let mut meta = vec![];
        let source = insight.map_or(map.source.as_str(), |i| &i.source);
        for (name, value) in [
            (tr("select.source"), source),
            (tr("select.mapper"), &map.creator),
        ] {
            if !value.is_empty() {
                meta.push((name.to_owned(), value.to_owned()));
            }
        }
        let length = stats::time(map.duration_ms / rate);
        meta.push((tr("select.length").to_owned(), length));
        if let Some(bpm) = now.map(|d| d.bpm).filter(|bpm| *bpm > 0.) {
            meta.push(("BPM".into(), format!("{bpm:.0}")));
        }
        let mut column = Column {
            loading: settings.loading(),
            lines: vec![],
            plain,
            now,
            hold,
            unit: r,
            cover: vec2(64. * r, 24. * r).min(vec2(room.width() - 5. * r, 24. * r)),
            meta,
            mods: page.config.codes().into_iter().map(Into::into).collect(),
        };
        let corner = column.loading == Loading::Corner;
        let wide = if corner {
            (62. * r).min(room.width() - 9. * r)
        } else {
            room.width()
        };
        column.lines = meta_lines(ctx, &column.meta, r, wide);
        let own = song.scores.iter().filter(|s| s.own);
        let best = own.max_by_key(|s| s.points);
        let goal = matches!(look.before, Before::Score | Before::Both) && !page.replay;
        let graph = matches!(look.before, Before::Graph | Before::Both);
        let graph = insight.filter(|_| graph);
        let block = if goal || graph.is_some() {
            2.4 + if graph.is_some() { 11.4 } else { 7.4 }
        } else {
            0.
        };
        let mods = if column.mods.is_empty() { 0. } else { 4. };
        let queue = if page.left.is_some() { 4. } else { 0. };
        let height = column.height() + mods + block + queue;
        // On a low window everything shrinks together.
        let scale = (room.height() / (height * r)).min(1.);
        if scale < 0.999 {
            return self.middle(
                ui,
                page,
                settings,
                room,
                unit * scale * 0.999,
                opacity,
                hold,
            );
        }

        let screen = ui.max_rect();
        let sets = &settings.interface;
        let stage = Stage { ctx, screen, sets };
        let top = if corner {
            room.bottom() - (height + 2.) * r
        } else {
            room.center().y - height * r * 0.5
        };
        let place = |top: f32, high: f32, wide: f32| {
            let left = if corner {
                screen.left() + 4. * r
            } else {
                room.center().x - wide * 0.5
            };
            Rect::from_min_size(pos2(left, top), vec2(wide, high * r))
        };
        let under = if block > 0. { block } else { 0. } + queue;
        let whole = place(top, height - under, room.width().min(72. * r));
        let goals = place(top + (height - under) * r, under.max(1.), 62. * r);
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(room));
        ui.multiply_opacity(opacity);
        if let Some(stand) = stage.stand(Slot::LaunchMap, whole, r) {
            let room = Rect::from_center_size(stand.rect.center(), room.size() * stand.u / r);
            let (top, r) = (stand.rect.top(), stand.u);
            stand.show(&mut ui, |ui| match column.loading {
                Loading::Cover => self.launch_map(ui, page, &column, room, top, r),
                Loading::Logo => self.launch_logo(ui, page, &column, room, top, r),
                Loading::Corner => self.launch_corner(ui, page, &column, stand.rect, r),
            });
        }
        if under <= 0. {
            return;
        }
        let Some(stand) = stage.stand(Slot::LaunchGoal, goals, r) else {
            return;
        };
        let (r, mut y) = (stand.u, stand.rect.top());
        // Where a line of this width starts.
        let start = |width: f32| {
            if corner {
                stand.rect.left()
            } else {
                stand.rect.center().x - width * 0.5
            }
        };
        stand.show(&mut ui, |ui| {
            let p = ui.painter();

            if block > 0. {
                y += 2.4 * r;
                let high = (block - 2.4) * r;
                let goal = goal.then(|| Goal::new(ctx, r, best.map(|s| s.points)));
                let wide = graph.map_or(0., |_| 46. * r);
                let gap = if goal.is_some() && graph.is_some() {
                    2.4 * r
                } else {
                    0.
                };
                let all = goal.as_ref().map_or(0., |g| g.width) + gap + wide;
                let mut left = start(all);
                if let Some(goal) = goal {
                    let area = Rect::from_min_size(pos2(left, y), vec2(goal.width, high));
                    goal.paint(p, area, r);
                    left += goal.width + gap;
                }
                if let Some(insight) = graph {
                    let area = Rect::from_min_size(pos2(left, y), vec2(wide, high));
                    card(p, area, r);
                    Graph {
                        insight,
                        seconds: map.duration_ms / 1000. / rate,
                        position: None,
                        compared: true,
                    }
                    .paint(p, area.shrink2(vec2(3., 1.2) * r), r);
                }
                y += high;
            }
            if let Some(left) = page.left {
                let text = if left == 0 {
                    tr("launch.queue_last").to_owned()
                } else {
                    count("launch.queue", left)
                };
                let shade = vec2(0., 0.12 * r);
                let label = Label::new(1.6 * r, GOLD).shadow(shade, Color32::from_black_alpha(110));
                let width = label.measure(ctx, &text).x;
                let y = y + 2.8 * r;
                let start = start(width + 2.6 * r);
                drawing::QUEUE.paint(p, pos2(start + 0.9 * r, y), 1.8 * r, GOLD, 0.);
                label.at(p, pos2(start + 2.6 * r, y), Align2::LEFT_CENTER, &text);
            }
        });
    }

    fn launch_map(
        &mut self,
        ui: &mut Ui,
        page: &Launch<'_>,
        column: &Column,
        room: Rect,
        top: f32,
        r: f32,
    ) {
        let ctx = &ui.ctx().clone();
        let map = page.map;
        let x = room.center().x;
        let size = column.cover * r / column.unit;
        let mut y = top;
        let cover = Rect::from_min_size(pos2(x - size.x * 0.5, y), size);
        let all = cover.with_max_y(cover.bottom() + 17.6 * r);
        spot::mark(ctx, "launch.map", all, Form::Upright);
        self.launch_cover(ui, cover, r, column.hold);
        y = cover.bottom();
        let side = 13. * r;
        let logo = Rect::from_center_size(pos2(x, y - 1.5 * r), egui::Vec2::splat(side));
        self.menu.select_logo(ui, logo, false);
        y += 5.4 * r;

        let p = ui.painter();
        let shade = |label: Label| label.shadow(vec2(0., 0.12 * r), Color32::from_black_alpha(110));
        let cell = |y: f32, height: f32| {
            Region::new(Rect::from_center_size(
                pos2(x, y + height * r * 0.5),
                vec2(room.width(), height * r),
            ))
        };
        let title = shade(Label::new(4. * r, TEXT).bold());
        title.paint(p, cell(y, 4.8), Align2::CENTER_CENTER, &map.title);
        y += 4.8 * r;
        let artist = shade(Label::new(2.4 * r, ARTIST).bold());
        artist.paint(p, cell(y, 3.4), Align2::CENTER_CENTER, &map.artist);
        y += 4. * r;
        let stars = Stars::new(ctx, column, r);
        let words = Label::new(2. * r, TEXT).bold();
        let gap = if stars.width > 0. { 1.1 * r } else { 0. };
        let width = words.measure(ctx, &map.version).x;
        let width = width.min(room.width() - stars.width - gap);
        let from = pos2(x - (stars.width + gap + width) * 0.5, y + 1.6 * r);
        stars.paint(p, from, r);
        let from = from + vec2(stars.width + gap, 0.);
        line(p, from, from.x + width + 1., shade(words), &map.version);
        y += 3.4 * r;
        for line in &column.lines {
            let pieces = &column.meta[line.clone()];
            let left = x - line_width(ctx, pieces, r) * 0.5;
            meta_line(p, left, y + 1. * r, r, pieces);
            y += 2.6 * r;
        }
        if !column.mods.is_empty() {
            let chips = Chips::new(ctx, 1.15 * r, &column.mods, room.width(), 12);
            let left = x - chips.width(ctx) * 0.5;
            chips.paint(p, left, y + 2.2 * r);
        }
    }

    /// As osu!lazer: the logo first, then a narrow strip of the cover.
    fn launch_logo(
        &mut self,
        ui: &mut Ui,
        page: &Launch<'_>,
        column: &Column,
        room: Rect,
        top: f32,
        r: f32,
    ) {
        let ctx = &ui.ctx().clone();
        let map = page.map;
        let x = room.center().x;
        let y = |y: f32| top + y * r;
        let side = egui::Vec2::splat(16. * r);
        let logo = Rect::from_center_size(pos2(x, y(8.)), side);
        self.menu.select_logo(ui, logo, false);
        let strip = vec2(42. * r, 8.4 * r).min(vec2(room.width(), 8.4 * r));
        let cover = Rect::from_center_size(pos2(x, y(31.2)), strip);
        let all = Rect::from_center_size(cover.center(), vec2(56., 32.) * r);
        spot::mark(ctx, "launch.map", all, Form::Upright);
        self.launch_strip(ui, cover, r, column.hold);

        let p = ui.painter();
        let shade = |label: Label| label.shadow(vec2(0., 0.12 * r), Color32::from_black_alpha(110));
        let text = |at: f32, label: Label, text: &str| {
            let cell = Rect::from_center_size(pos2(x, y(at)), vec2(room.width(), 4.8 * r));
            shade(label).paint(p, Region::new(cell), Align2::CENTER_CENTER, text);
        };
        text(19.6, Label::new(4. * r, TEXT).bold(), &map.title);
        text(24.4, Label::new(2.4 * r, ARTIST).bold(), &map.artist);
        text(38.4, Label::new(2. * r, TEXT).bold(), &map.version);
        let stars = Stars::new(ctx, column, r);
        stars.paint(p, pos2(x - 0.5 * stars.width, y(41.6)), r);
        // Names on the left of the middle, values on the right.
        let name = shade(Label::new(META * r, SOFT));
        for (i, (key, value)) in column.meta.iter().enumerate() {
            let at = y(45. + 2.4 * i as f32);
            name.at(p, pos2(x - 0.8 * r, at), Align2::RIGHT_CENTER, key);
            let right = room.right();
            line(
                p,
                pos2(x + 0.8 * r, at),
                right,
                name.ink(TEXT).bold(),
                value,
            );
        }
        if !column.mods.is_empty() {
            let chips = Chips::new(ctx, 1.15 * r, &column.mods, room.width(), 12);
            let left = x - chips.width(ctx) * 0.5;
            chips.paint(p, left, y(column.height() + 1.4));
        }
    }

    /// As osu!stable: the background in full, the beatmap in a corner.
    fn launch_corner(
        &mut self,
        ui: &mut Ui,
        page: &Launch<'_>,
        column: &Column,
        area: Rect,
        r: f32,
    ) {
        let ctx = &ui.ctx().clone();
        let map = page.map;
        let at = |x: f32, y: f32| area.min + vec2(x, y) * r;
        let stars = Stars::new(ctx, column, r);
        let title = Label::new(4. * r, TEXT).bold();
        let artist = Label::new(2.4 * r, ARTIST).bold();
        let words = Label::new(2. * r, TEXT).bold();
        let gap = if stars.width > 0. { 1.1 * r } else { 0. };
        let most = area.width() - 5. * r;
        // The plate follows the longest line.
        let mut width = [
            title.measure(ctx, &map.title).x,
            artist.measure(ctx, &map.artist).x,
            stars.width + gap + words.measure(ctx, &map.version).x,
        ]
        .into_iter()
        .fold(0., f32::max)
            + 13.4 * r;
        for line in &column.lines {
            width = width.max(line_width(ctx, &column.meta[line.clone()], r));
        }
        let width = width.min(most);
        let plate = Rect::from_min_max(
            pos2(ui.max_rect().left().min(area.left()) - 20. * r, area.top()),
            pos2(area.left() + width + 3. * r, area.bottom()),
        );
        Panel::new(Color32::from_rgba_unmultiplied(25, 24, 34, 230))
            .rounded(1.4 * r)
            .slanted()
            .paint(ui.painter(), Region::new(leaning(plate)));
        let all = Rect::from_min_max(area.min, plate.max);
        spot::mark(ctx, "launch.map", all, Form::Upright);
        let logo = Rect::from_min_size(at(0., 2.), egui::Vec2::splat(11. * r));
        self.menu.select_logo(ui, logo, false);

        let p = ui.painter();
        let right = area.left() + width + 1.;
        line(p, at(13.4, 4.4), right, title, &map.title);
        line(p, at(13.4, 8.4), right, artist, &map.artist);
        let from = at(13.4, 11.8);
        stars.paint(p, from, r);
        let from = from + vec2(stars.width + gap, 0.);
        line(p, from, right, words, &map.version);
        let mut y = 15.;
        for line in &column.lines {
            meta_line(p, area.left(), at(0., y).y, r, &column.meta[line.clone()]);
            y += 2.6;
        }
        if !column.mods.is_empty() {
            let chips = Chips::new(ctx, 1.15 * r, &column.mods, width, 12);
            chips.paint(p, area.left(), at(0., y + 0.8).y);
        }
        if column.hold > 0. {
            let label = Label::new(1.7 * r, TEXT).bold();
            let text = tr("launch.paused");
            let size = vec2(label.measure(ctx, text).x + 3.2 * r, 3.2 * r);
            let from = pos2(right - size.x, plate.top() - 1.6 * r);
            let cell = Rect::from_min_size(from, size);
            let mut p = p.clone();
            p.multiply_opacity(column.hold);
            Panel::new(Color32::from_rgb(168, 48, 92))
                .rounded(0.8 * r)
                .paint(&p, Region::new(cell));
            label.at(&p, cell.center(), Align2::CENTER_CENTER, text);
        }
    }

    /// Upright, and with a line of text only.
    fn launch_strip(&self, ui: &Ui, area: Rect, r: f32, hold: f32) {
        let p = ui.painter();
        self.art(1.4 * r, r).paint(p, Region::new(area));
        if hold > 0. {
            let mut p = p.clone();
            p.multiply_opacity(hold * breath(ui));
            Panel::new(PAUSED)
                .rounded(1.4 * r)
                .paint(&p, Region::new(area));
            let label = Label::new(2.2 * r, TEXT).bold();
            let text = tr("launch.paused");
            label.at(&p, area.center(), Align2::CENTER_CENTER, text);
        }
    }

    fn art(&self, corner: f32, r: f32) -> Panel {
        let art = Panel::new(SURFACE).rounded(corner).shadow(
            vec2(0., 1.6 * r),
            4. * r,
            Color32::from_black_alpha(150),
        );
        let Some((_, texture)) = self.heading.cover(0.) else {
            return art;
        };
        let white = ritsu_framework::ui::Gradient::horizontal(Color32::WHITE, Color32::WHITE);
        art.picture(Picture {
            texture: texture.id(),
            size: texture.size_vec2(),
            tint: white,
        })
    }

    fn launch_cover(&self, ui: &Ui, cover: Rect, r: f32, hold: f32) {
        let p = ui.painter();
        let art = self.art(1.6 * r, r).slanted();
        art.paint(p, Region::new(slanted(cover)));
        if hold > 0. {
            let mut p = p.clone();
            p.multiply_opacity(hold * breath(ui));
            Panel::new(PAUSED)
                .rounded(1.6 * r)
                .slanted()
                .paint(&p, Region::new(slanted(cover)));
            let at = cover.center() - vec2(0., 3. * r);
            let label = Label::new(2.4 * r, TEXT).bold();
            label.at(&p, at, Align2::CENTER_CENTER, tr("launch.paused"));
        }
    }
}

/// Where the quick settings are, how much of them waits at the edge, and
/// whether the pointer opens them.
fn quick_place(ui: &Ui, screen: Rect, u: f32, edge: bool, away: f32) -> (Rect, f32, bool) {
    let (width, inset) = if edge { (32.6, 1.6) } else { (34.4, 2.3) };
    let area = Rect::from_min_max(
        pos2(
            screen.right() - (width + inset) * u,
            screen.top() + inset * u,
        ),
        pos2(
            screen.right() - inset * u,
            screen.bottom() - (footer::HEIGHT + 2.4) * u,
        ),
    );
    if !edge {
        return (area.translate(vec2(4. * u * away, 0.)), 0., false);
    }
    let id = Id::new("launch-edge");
    let ctx = ui.ctx();
    let was = ctx.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    let strip = screen.with_min_x(screen.right() - if was { width + 3.2 } else { 6. } * u);
    let strip = strip.with_max_y(screen.bottom() - footer::HEIGHT * u);
    let held = was && (ctx.input(|i| i.pointer.any_down()) || kit::Select::is_open(ctx));
    let open = held || ui.rect_contains_pointer(strip);
    ctx.data_mut(|d| d.insert_temp(id, open));
    let tucked = 1. - motion::toggle(ctx, id.with("open"), open, 0.3);
    let place = area.translate(vec2((width + 1.6) * u * tucked, 0.));
    (place, tucked, open)
}

const PAUSED: Color32 = Color32::from_rgba_premultiplied(116, 33, 63, 176);
/// Its opacity goes up and down while the play waits.
fn breath(ui: &Ui) -> f32 {
    if motion::reduced(ui.ctx()) {
        return 1.;
    }
    let t = ui.input(|i| i.time) / 1.3 * std::f64::consts::PI;
    1. - 0.4 * (0.5 - 0.5 * t.cos()) as f32
}

fn card(p: &Painter, area: Rect, r: f32) {
    let fill = Color32::from_rgba_unmultiplied(25, 24, 34, 230);
    Panel::new(fill).rounded(r).paint(p, Region::new(area));
}

struct Goal {
    name: &'static str,
    value: String,
    width: f32,
}
impl Goal {
    fn new(ctx: &Context, r: f32, best: Option<u64>) -> Self {
        let (name, value) = match best {
            Some(points) => (tr("launch.best"), stats::thousands(points)),
            None => (tr("launch.first"), tr("launch.record").to_owned()),
        };
        let a = Label::new(1.5 * r, SECONDARY).measure(ctx, name).x;
        let b = Label::new(2.4 * r, TEXT).bold().measure(ctx, &value).x;
        Self {
            name,
            width: a.max(b) + 6. * r,
            value,
        }
    }
    fn paint(&self, p: &Painter, area: Rect, r: f32) {
        card(p, area, r);
        let at = area.center();
        let small = Label::new(1.5 * r, SECONDARY);
        small.at(p, at - vec2(0., 1.5 * r), Align2::CENTER_CENTER, self.name);
        let big = Label::new(2.4 * r, TEXT).bold().tabular();
        big.at(
            p,
            at + vec2(0., 1.1 * r),
            Align2::CENTER_CENTER,
            &self.value,
        );
    }
}

/// Stars without the mods, then with them.
struct Stars {
    stars: Vec<f64>,
    between: f32,
    width: f32,
}
impl Stars {
    const SIZE: f32 = 1.45;
    fn text(stars: f64) -> String {
        format!("★ {stars:.2}")
    }
    fn arrow(r: f32) -> Label {
        Label::new(1.8 * r, SECONDARY)
    }
    fn new(ctx: &Context, column: &Column, r: f32) -> Self {
        let (plain, now) = (column.plain, column.now);
        let changed = plain
            .zip(now)
            .filter(|(a, b)| Self::text(a.stars) != Self::text(b.stars));
        let stars: Vec<f64> = match changed {
            Some((a, b)) => vec![a.stars, b.stars],
            None => now.map(|d| d.stars).into_iter().collect(),
        };
        let between = Self::arrow(r).measure(ctx, "→").x + 1.6 * r;
        let pills = stars.iter();
        let pills: f32 = pills
            .map(|s| pill_width(ctx, r, &Self::text(*s), Self::SIZE))
            .sum();
        Self {
            width: pills + between * (stars.len().max(1) - 1) as f32,
            between,
            stars,
        }
    }
    fn paint(&self, p: &Painter, from: egui::Pos2, r: f32) {
        let (mut left, y) = (from.x, from.y);
        for (i, &stars) in self.stars.iter().enumerate() {
            if i > 0 {
                let at = pos2(left + self.between * 0.5, y);
                Self::arrow(r).at(p, at, Align2::CENTER_CENTER, "→");
                left += self.between;
            }
            let ink = crate::presentation::lazer::star_ink(stars);
            let fill = carousel::star_color(stars);
            let text = Self::text(stars);
            left = pill(p, pos2(left, y), r, &text, Self::SIZE, fill, ink);
        }
    }
}

const META: f32 = 1.6;
const APART: f32 = 2.4;

fn meta_width(ctx: &Context, (name, value): &(String, String), r: f32) -> f32 {
    let label = Label::new(META * r, SOFT);
    label.measure(ctx, name).x + 0.8 * r + label.bold().measure(ctx, value).x
}

/// Which pieces go on each line.
fn meta_lines(
    ctx: &Context,
    meta: &[(String, String)],
    r: f32,
    room: f32,
) -> Vec<std::ops::Range<usize>> {
    let mut lines: Vec<std::ops::Range<usize>> = vec![];
    let mut used = 0.;
    for (i, piece) in meta.iter().enumerate() {
        let width = meta_width(ctx, piece, r);
        match lines.last_mut() {
            Some(line) if used + APART * r + width <= room => {
                line.end = i + 1;
                used += APART * r + width;
            }
            _ => {
                lines.push(i..i + 1);
                used = width;
            }
        }
    }
    lines
}

fn line_width(ctx: &Context, pieces: &[(String, String)], r: f32) -> f32 {
    let all: f32 = pieces.iter().map(|m| meta_width(ctx, m, r)).sum();
    all + APART * r * pieces.len().saturating_sub(1) as f32
}

fn meta_line(p: &Painter, mut left: f32, y: f32, r: f32, pieces: &[(String, String)]) {
    let ctx = p.ctx();
    let label = Label::new(META * r, SOFT).shadow(vec2(0., 0.1 * r), Color32::from_black_alpha(90));
    for piece in pieces {
        let (name, value) = piece;
        let end = label
            .at(p, pos2(left, y), Align2::LEFT_CENTER, name)
            .right();
        let at = pos2(end + 0.8 * r, y);
        label.ink(TEXT).bold().at(p, at, Align2::LEFT_CENTER, value);
        left += meta_width(ctx, piece, r) + APART * r;
    }
}
