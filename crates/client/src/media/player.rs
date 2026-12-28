//! The music player that the top bar opens.
use super::{Transport, Volume, playlist};
use crate::theme::*;
use egui::{Align2, Area, Color32, Context, Id, Pos2, Rect, Sense, Ui, pos2, vec2};
use ritsu_contracts::{Action, MapInfo, View};
use ritsu_framework::ui::{
    Gradient, Label, Panel, Picture, Region,
    drawing::{self, Drawing},
    kit::{self, Button, Field, Kind, List, Select, Slider},
    press_with,
};
use ritsu_lang::tr;

/// Heights and places in units, from the top of the panel.
const WIDTH: f32 = 46.;
const ART: f32 = 15.;
const LINE: f32 = 29.8;
const ROWS: f32 = 36.;
const ROW: f32 = 3.8;
/// Tallest list.
const MOST: f32 = 34.;

/// Where the panel ends for a number of songs, inside the window.
pub(super) fn height(rows: Option<usize>, room: f32, u: f32) -> f32 {
    let Some(rows) = rows else { return LINE * u };
    let list = (rows.max(2) as f32 * ROW).min(MOST);
    // Without room for three songs, the end of the window cuts the rest.
    ((ROWS + list + 0.8) * u).min(room.max((ROWS + 3. * ROW) * u))
}

fn clock(seconds: f64) -> String {
    crate::duration(seconds * 1000.)
}

impl crate::Client {
    /// `corner` is its top right. True when the player asks for the song in
    /// Song Select.
    pub(crate) fn music_panel(
        &mut self,
        ctx: &Context,
        view: &View<'_>,
        corner: Pos2,
        u: f32,
        in_select: bool,
        action: &mut Action,
    ) -> bool {
        self.follow_songs(view);
        self.heading
            .update_cover(ctx, view.cover, view.library_revision & 0xffff_ffff);
        let open = view.settings.bar.playlist;
        let found = if open {
            self.media.playlist.found(view.maps)
        } else {
            vec![]
        };
        let room = ctx.screen_rect().bottom() - u - corner.y;
        let size = vec2(WIDTH * u, height(open.then_some(found.len()), room, u));
        let rect = Rect::from_min_size(corner - vec2(size.x, 0.), size);
        let mut show = false;
        let order = crate::topbar::order(ctx);
        Area::new(Id::new("ritsu-music"))
            .order(order)
            .fixed_pos(rect.min)
            .constrain(false)
            .default_size(size)
            .fade_in(false)
            .sense(Sense::click())
            .show(ctx, |ui| {
                ui.set_min_size(size);
                panel(ui, rect, u);
                show = self.song(ui, view, rect, u, in_select, action);
                self.volume_row(ui, view, rect, u);
                if open {
                    self.songs(ui, view, rect, u, &found, action);
                }
            });
        ctx.move_to_top(egui::LayerId::new(order, Id::new("ritsu-music")));
        show
    }

    /// Cover, title, position and the main buttons.
    fn song(
        &mut self,
        ui: &Ui,
        view: &View<'_>,
        rect: Rect,
        u: f32,
        in_select: bool,
        action: &mut Action,
    ) -> bool {
        let id = ui.id();
        let p = ui.painter();
        let now = view.maps.get(view.selected);
        let art = rect.with_max_y(rect.top() + ART * u);
        let round = Panel::new(FIELD).corners([1.2 * u, 1.2 * u, 0., 0.]);
        match self.heading.cover(0.) {
            Some((_, cover)) => round.picture(Picture {
                texture: cover.id(),
                size: cover.size_vec2(),
                tint: Gradient::vertical(Color32::WHITE, Color32::WHITE),
            }),
            None => round,
        }
        .paint(p, Region::new(art));
        let shade = art.with_min_y(art.bottom() - 10. * u);
        let dark = Color32::from_rgba_unmultiplied(18, 16, 26, 230);
        Panel::new(dark)
            .gradient(Gradient::vertical(Color32::TRANSPARENT, dark))
            .paint(p, Region::new(shade));
        let line = |y: f32, h: f32| {
            Region::new(Rect::from_min_max(
                pos2(rect.left() + 1.8 * u, rect.top() + (y - 0.5 * h) * u),
                pos2(rect.right() - 1.8 * u, rect.top() + (y + 0.5 * h) * u),
            ))
        };
        let (title, artist) = now.map_or((tr("music.nothing"), ""), |m| (&m.title, &m.artist));
        let start = Align2::LEFT_CENTER;
        Label::new(2.1 * u, TEXT)
            .weight(800)
            .paint(p, line(10.5, 3.), start, title);
        Label::new(1.6 * u, Color32::from_rgb(220, 216, 236)).paint(
            p,
            line(12.8, 2.4),
            start,
            artist,
        );
        let mut show = false;
        if !in_select && now.is_some() {
            let text = tr("music.show");
            let label = Label::new(1.5 * u, TEXT).bold();
            let size = vec2(label.measure(ui.ctx(), text).x + 2.6 * u, 3.2 * u);
            let place = Rect::from_min_size(pos2(rect.right() - u - size.x, rect.top() + u), size);
            let fill = Color32::from_rgba_unmultiplied(42, 40, 56, 230);
            let shape = Panel::new(fill).rounded(0.8 * u);
            let hit = press_with(ui, id.with("show"), &shape, place, Sense::click());
            Panel::new(fill.lerp_to_gamma(HOVER, hit.hover))
                .rounded(0.8 * u)
                .paint(p, Region::new(place));
            label.at(p, place.center(), Align2::CENTER_CENTER, text);
            hit.ring(p, shape, place, u);
            show = hit.clicked;
        }

        let status = self.media.status;
        let (seconds, length, paused) = status.unwrap_or((0., 0., true));
        let y = 17.4;
        let grab = id.with("grab");
        let held = ui.data(|d| d.get_temp::<f64>(grab));
        let mut at = held.unwrap_or(seconds).clamp(0., length.max(0.01));
        let track = Rect::from_center_size(
            pos2(rect.left() + 23. * u, rect.top() + y * u),
            vec2(33.2, 2.) * u,
        );
        let time = Label::new(1.5 * u, SECONDARY).tabular();
        if status.is_some() {
            let slider = Slider::new("", 0., length.max(0.01), 1.);
            let moved = slider.bare(ui, id.with("position"), track, u, &mut at);
            let down = ui.input(|i| i.pointer.primary_down());
            if moved {
                self.media.request(Transport::Seek(at));
            }
            // The sound follows a moment later: the handle waits with the pointer.
            ui.data_mut(|d| {
                if down && (moved || held.is_some()) {
                    d.insert_temp(grab, at);
                } else {
                    d.remove::<f64>(grab);
                }
            });
            time.paint(p, line(y, 2.), Align2::RIGHT_CENTER, &clock(length));
        }
        time.paint(p, line(y, 2.), start, &clock(at));

        let bar = &view.settings.bar;
        let y = rect.top() + 21.7 * u;
        let at = |x: f32| pos2(rect.left() + x * u, y);
        let key = |name: &str, key: crate::shortcuts::Command| {
            format!("{name}  {}", key.active(ui.ctx()).label())
        };
        use crate::shortcuts::Command as Cmd;
        let shuffle = Tool {
            drawing: drawing::SHUFFLE,
            lit: bar.shuffle,
            ..Tool::new(at(3.3), true)
        };
        if shuffle.show(ui, "shuffle", u, tr("music.shuffle")) {
            let mut bar = bar.clone();
            bar.shuffle = !bar.shuffle;
            *action = Action::Bar(bar);
        }
        let several = self.has_other_songs(view);
        let previous = Tool {
            drawing: drawing::PREVIOUS,
            ..Tool::new(at(17.9), several || status.is_some())
        };
        if previous.show(
            ui,
            "previous",
            u,
            &key(tr("music.previous"), Cmd::PreviousTrack),
        ) {
            self.change_song(view, true, action);
        }
        let (play, name) = if paused {
            (drawing::PLAY, tr("music.play"))
        } else {
            (drawing::PAUSE, tr("music.pause"))
        };
        let play = Tool {
            drawing: play,
            size: 3.2,
            ..Tool::new(at(23.), status.is_some())
        };
        if play.show(ui, "play", u, &key(name, Cmd::PauseTrack)) {
            self.media.request(Transport::Toggle);
        }
        let next = Tool {
            drawing: drawing::NEXT,
            ..Tool::new(at(28.1), several)
        };
        if next.show(ui, "next", u, &key(tr("music.next"), Cmd::NextTrack)) {
            self.change_song(view, false, action);
        }
        let list = Tool {
            drawing: drawing::LIST,
            lit: bar.playlist,
            ..Tool::new(at(42.7), true)
        };
        if list.show(ui, "list", u, tr("music.playlist")) {
            let mut bar = bar.clone();
            bar.playlist = !bar.playlist;
            *action = Action::Bar(bar);
        }
        if !paused {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        show
    }

    fn volume_row(&mut self, ui: &mut Ui, view: &View<'_>, rect: Rect, u: f32) {
        let id = ui.id();
        let y = rect.top() + 26.6 * u;
        let muted = self.media.muted;
        let (drawing, name) = if muted {
            (drawing::MUTE, tr("music.unmute"))
        } else {
            (drawing::SOUND, tr("music.mute"))
        };
        let tool = Tool {
            drawing,
            ..Tool::new(pos2(rect.left() + 3.3 * u, y), true)
        };
        let key = crate::shortcuts::Command::Mute.active(ui.ctx()).label();
        if tool.show(ui, "mute", u, &format!("{name}  {key}")) {
            self.media.volume = Some(Volume::Mute);
        }
        let track = Rect::from_min_max(
            pos2(rect.left() + 6.5 * u, y - u),
            pos2(rect.left() + 37.6 * u, y + u),
        );
        let mut volume = f64::from(view.settings.master);
        let slider = Slider::new("", 0., 1., 0.01).percent();
        let mut inner = ui.new_child(egui::UiBuilder::new().id_salt("volume"));
        if muted {
            inner.set_opacity(0.5);
        }
        if slider.bare(&inner, id.with("level"), track, u, &mut volume) {
            self.media.volume = Some(Volume::Set(volume as f32));
        }
        let cell = Rect::from_min_max(
            pos2(rect.right() - 7.2 * u, y - u),
            pos2(rect.right() - 1.8 * u, y + u),
        );
        let text = format!("{:.0}%", volume * 100.);
        Label::new(1.7 * u, TEXT).bold().tabular().paint(
            ui.painter(),
            Region::new(cell),
            Align2::RIGHT_CENTER,
            &text,
        );
    }

    fn songs(
        &mut self,
        ui: &mut Ui,
        view: &View<'_>,
        rect: Rect,
        u: f32,
        found: &[usize],
        action: &mut Action,
    ) {
        let id = ui.id();
        let line = Rect::from_min_size(
            pos2(rect.left(), rect.top() + LINE * u),
            vec2(rect.width(), 0.1 * u),
        );
        ui.painter()
            .rect_filled(line, 0., Color32::from_rgba_premultiplied(31, 31, 31, 31));
        let cell =
            |x: f32, w: f32| Rect::from_min_size(rect.min + vec2(x, 31.) * u, vec2(w, 4.1) * u);
        let list = &mut self.media.playlist;
        let field = Field::new(tr("music.search"));
        field.show(ui, id.with("find"), cell(1.4, 24.4), u, &mut list.find);
        let sources: Vec<_> = playlist::sources(&self.search_index.named).collect();
        let mut names = vec![tr("music.all")];
        names.extend(sources.iter().map(|row| row.name.as_str()));
        let place = |id| sources.iter().position(|row| Some(row.id) == id);
        let mut chosen = place(list.source).map_or(0, |i| i + 1);
        if Select::new(&names).show(ui, id.with("source"), cell(26.6, 18.), u, &mut chosen) {
            list.source = chosen.checked_sub(1).map(|i| sources[i].id);
        }

        let area = Rect::from_min_max(
            rect.min + vec2(0.8, ROWS) * u,
            rect.max - vec2(0.4, 0.8) * u,
        );
        if found.is_empty() {
            let text = if list.is_empty() {
                tr("music.empty")
            } else {
                tr("music.no_match")
            };
            Label::new(1.65 * u, SECONDARY).paint(
                ui.painter(),
                Region::new(area),
                Align2::CENTER_CENTER,
                text,
            );
            return;
        }
        let now = view.maps.get(view.selected);
        let current = |i: usize| now.is_some_and(|now| super::same(now, &view.maps[i]));
        let place = found.iter().position(|&i| current(i));
        // Opening the list, or another song: what plays is in view.
        let seen = id.with("seen");
        let key = (view.selected, ui.ctx().cumulative_pass_nr());
        let before = ui.data_mut(|d| {
            let old = d.get_temp::<(usize, u64)>(seen);
            d.insert_temp(seen, key);
            old
        });
        let fresh = before.is_none_or(|(row, pass)| row != key.0 || pass + 1 < key.1);
        let row = id.with("row");
        let mut selected = ui
            .data(|d| d.get_temp::<usize>(row))
            .or(place)
            .unwrap_or(0)
            .min(found.len() - 1);
        let picked = List::new(found.len(), ROW * u, 0.)
            .reveal(place.filter(|_| fresh))
            .show(
                ui,
                id.with("songs"),
                area,
                u,
                &mut selected,
                |ui, r, item| {
                    let map: &MapInfo = &view.maps[found[item.index]];
                    let p = ui.painter();
                    let by_key = ui.memory(|m| m.has_focus(id.with("songs")));
                    if item.hovered || by_key && item.selected {
                        Panel::new(CONTROL)
                            .rounded(0.6 * u)
                            .paint(p, Region::new(r));
                    }
                    let ink = if current(found[item.index]) {
                        PINK
                    } else {
                        TEXT
                    };
                    let time = Label::new(1.45 * u, SECONDARY).tabular();
                    let length = crate::duration(map.duration_ms);
                    let width = time.measure(ui.ctx(), &length).x;
                    let inner = r.shrink2(vec2(u, 0.));
                    time.paint(p, Region::new(inner), Align2::RIGHT_CENTER, &length);
                    let cell = inner.with_max_x(inner.right() - width - 1.2 * u);
                    let title = Label::new(1.65 * u, ink).bold();
                    let done = title.paint(p, Region::new(cell), Align2::LEFT_CENTER, &map.title);
                    let cell = cell.with_min_x(done.right() + u);
                    if cell.width() > 4. * u {
                        Label::new(1.45 * u, SECONDARY).paint(
                            p,
                            Region::new(cell),
                            Align2::LEFT_CENTER,
                            &map.artist,
                        );
                    }
                },
            );
        ui.data_mut(|d| d.insert_temp(row, selected));
        if let Some(i) = picked.clicked.or(picked.opened) {
            self.media.start(found[i], view.selected, action);
        }
    }
}

/// A button of the player that is only a drawing.
#[derive(Clone, Copy)]
struct Tool {
    drawing: Drawing,
    center: Pos2,
    size: f32,
    on: bool,
    lit: bool,
}
impl Tool {
    fn new(center: Pos2, on: bool) -> Self {
        Self {
            drawing: drawing::PLAY,
            center,
            size: 1.9,
            on,
            lit: false,
        }
    }
    fn show(self, ui: &Ui, name: &str, u: f32, tip: &str) -> bool {
        let rect = Rect::from_center_size(self.center, vec2(1., 1.) * (self.size + 2.2) * u);
        let shape = Panel::new(CONTROL).rounded(0.8 * u);
        let sense = if self.on {
            Sense::click()
        } else {
            Sense::hover()
        };
        let hit = press_with(ui, ui.id().with(name), &shape, rect, sense);
        let p = ui.painter();
        if self.on && hit.hover > 0. {
            Panel::new(CONTROL.gamma_multiply(hit.hover))
                .rounded(0.8 * u)
                .paint(p, Region::new(rect));
        }
        hit.ring(p, shape, rect, u);
        let ink = if self.lit { PINK } else { TEXT };
        let ink = if self.on {
            ink
        } else {
            ink.gamma_multiply(0.35)
        };
        self.drawing.paint(p, self.center, self.size * u, ink, 0.);
        if self.on {
            kit::tip(ui, &hit, u, tip);
        }
        hit.clicked && self.on
    }
}

/// Background of a panel that the bar opens.
pub(crate) fn panel(ui: &Ui, rect: Rect, u: f32) {
    let p = ui.ctx().layer_painter(ui.layer_id());
    Panel::new(BACKGROUND)
        .rounded(1.2 * u)
        .shadow(vec2(0., 1.6 * u), 5. * u, Color32::from_black_alpha(170))
        .paint(&p, Region::new(rect));
}

/// A button as wide as its text. Returns its width when `paint` is false.
pub(crate) fn wide(text: &str, ctx: &Context, u: f32) -> f32 {
    Label::new(1.7 * u, TEXT).bold().measure(ctx, text).x + 3. * u
}
pub(crate) fn action<'a>(text: &'a str, first: bool) -> Button<'a> {
    Button::new(text, if first { Kind::Primary } else { Kind::Normal })
}
