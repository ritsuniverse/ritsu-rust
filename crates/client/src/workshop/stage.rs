//! The middle: how the skin is played, and the skin being played.
use super::*;
use egui::CursorIcon;
use ritsu_framework::ui::{kit, press};
use ritsu_lang::fill;

const SPEEDS: [(&str, f64); 3] = [("0.25×", 0.25), ("0.5×", 0.5), ("1×", 1.)];
pub(super) const FULL: usize = 2;

impl Panel {
    /// Against the speed of the beatmap.
    pub(super) fn slowness(&self) -> f64 {
        // Arranging the HUD does not offer the speeds.
        if self.watches() {
            1.
        } else {
            SPEEDS[self.speed].1
        }
    }

    pub(super) fn bar(&mut self, ui: &Ui, p: &Project<'_>, area: Rect, u: f32) {
        let ctx = ui.ctx();
        let hud = self.watches();
        let shows = !matches!(
            self.category,
            Category::Sounds | Category::Elements | Category::Gameplay
        );
        // The shape of the window matters more there than the speed.
        let speeds = if hud {
            Desk::shapes().to_vec()
        } else {
            SPEEDS.map(|speed| speed.0).to_vec()
        };
        let mut played = vec![];
        if shows {
            played.push((Show::One, self.category.name()));
        }
        played.push((Show::All, tr("skin.everything")));
        if p.has_map {
            played.push((Show::Map, tr("skin.map")));
        }
        let names: Vec<_> = played.iter().map(|show| show.1).collect();
        let mut backs = vec![(Backdrop::Dark, tr("skin.dark"))];
        if p.has_map {
            backs.push((Backdrop::Map, tr("skin.beatmap")));
        }
        backs.push((Backdrop::Light, tr("skin.light")));
        let back_names: Vec<_> = backs.iter().map(|back| back.1).collect();
        let small = Label::new(1.5 * u, SECONDARY);
        let mut titles = [
            tr(if hud { "atelier.window" } else { "skin.speed" }),
            tr("skin.show"),
            tr("skin.background"),
        ];
        let choices = [&speeds[..], &names, &back_names];
        let width = |titles: &[&str; 3]| -> f32 {
            let parts = titles.iter().zip(choices).map(|(title, options)| {
                let name = if title.is_empty() {
                    0.
                } else {
                    small.measure(ctx, title).x + u
                };
                name + bench::segment_width(ctx, u, options) + 2.4 * u
            });
            parts.sum::<f32>() + 4.6 * u
        };
        let snap = tr("atelier.snap");
        let snaps = if hud {
            small.measure(ctx, snap).x + 5.8 * u
        } else {
            0.
        };
        let mut whole = width(&titles) + snaps;
        if whole > area.width() - 2. * u {
            // The choices say enough on a narrow window.
            titles = [""; 3];
            whole = width(&titles) + snaps;
        }
        let mut x = (area.center().x - whole * 0.5).max(area.left() + u);
        let start = x;
        let cell = Rect::from_min_size(pos2(x, area.center().y - 2.3 * u), vec2(4.6, 4.6) * u);
        x += 7. * u;
        let shape = Plate::new(PINK).rounded(2.3 * u);
        let hit = press(ui, Id::new("skin-play"), &shape, cell);
        let painter = ui.painter();
        Plate::new(PINK.lerp_to_gamma(Color32::WHITE, 0.2 * hit.hover))
            .rounded(2.3 * u)
            .paint(painter, Region::new(cell));
        let icon = if self.playing {
            drawing::PAUSE
        } else {
            drawing::PLAY
        };
        icon.paint(painter, cell.center(), 2.2 * u, bench::WINE, 0.);
        hit.ring(painter, shape, cell, u);
        let key = crate::shortcuts::Command::Preview.active(ctx).label();
        let name = tr(if self.playing {
            "skin.pause"
        } else {
            "skin.play"
        });
        kit::tip(ui, &hit, u, &format!("{name}  {key}"));
        if hit.clicked {
            self.playing = !self.playing;
        }
        let mut place = |ui: &Ui, title: &str, options: &[&str], now: &mut usize, key: u8| {
            bench::segment_as(
                ui,
                Id::new(("skin-bar", key)),
                &mut x,
                area,
                u,
                title,
                options,
                now,
            )
        };
        let first = if hud {
            self.desk.shape()
        } else {
            &mut self.speed
        };
        place(ui, titles[0], &speeds, first, if hud { 3 } else { 0 });
        let mut now = played
            .iter()
            .position(|show| show.0 == self.show)
            .unwrap_or(0);
        if place(ui, titles[1], &names, &mut now, 1) {
            self.show = played[now].0;
            self.time = 0.;
        }
        let mut now = backs
            .iter()
            .position(|back| back.0 == self.backdrop)
            .unwrap_or(0);
        if place(ui, titles[2], &back_names, &mut now, 2) {
            self.backdrop = backs[now].0;
        }
        if hud {
            let at = pos2(x, area.center().y);
            let name = small.at(ui.painter(), at, Align2::LEFT_CENTER, snap);
            let at = pos2(name.right() + u, area.center().y - 1.4 * u);
            let cell = Rect::from_min_size(at, vec2(4.8, 2.8) * u);
            let switch = kit::Switch::bare().tip(tr("atelier.snap_tip"));
            switch.show(ui, Id::new("skin-snap"), cell, u, self.desk.snap());
            x = cell.right() + 1.8 * u;
        }
        let all = Rect::from_min_max(
            pos2(start, area.top() + 0.6 * u),
            pos2(x - 1.8 * u, area.bottom() - 0.6 * u),
        );
        spot::mark(ctx, "skin.bar", all, Form::Upright);
    }

    /// Leaves a hole for the skin, which is played under this.
    pub(super) fn scene(
        &mut self,
        ui: &mut Ui,
        p: &mut Project<'_>,
        area: Rect,
        u: f32,
        intent: &mut Intent,
    ) -> Stage {
        let seeks = self.show == Show::Map && !self.full;
        if seeks && !(self.watches() && self.library) {
            self.seek(ui, p, area, u);
        }
        let area = if self.watches() {
            self.desk.place(ui, area, self.full, u)
        } else {
            area
        };
        let mut stage = Stage {
            rect: area,
            mine: Some(area),
            skin: None,
        };
        if self.art_mode {
            let health = p.items.iter().find(|i| i.id == "hud.health");
            if p.can_drag
                && health.is_none_or(|item| item.edit.visible)
                && let Some(editor) = p.editor.as_deref_mut()
            {
                self.interact_art(ui, area, u, editor, intent, health);
            }
            return stage;
        }
        if !self.original {
            if self.watches() {
                self.desk.stage(ui, area, u);
            }
            return stage;
        }
        let painter = ui.painter();
        let label = Label::new(1.6 * u, TEXT).bold();
        let tag = |at: egui::Pos2, align: Align2, text: &str, fill: Color32, ink: Color32| {
            let width = label.measure(ui.ctx(), text).x + 2.4 * u;
            let cell = align.anchor_size(at, vec2(width, 3. * u));
            Plate::new(fill)
                .rounded(0.6 * u)
                .paint(painter, Region::new(cell));
            label
                .ink(ink)
                .paint(painter, Region::new(cell), Align2::CENTER_CENTER, text);
            cell
        };
        let gold = Color32::from_rgb(35, 28, 4);
        if self.alone {
            stage.mine = None;
            stage.skin = Some(area);
            let at = pos2(area.center().x, area.top() + 1.4 * u);
            tag(at, Align2::CENTER_TOP, tr("skin.without"), GOLD, gold);
        } else {
            let x = area.left() + self.cut * area.width();
            stage.skin = Some(area.with_max_x(x));
            stage.mine = Some(area.with_min_x(x));
            let line =
                Rect::from_center_size(pos2(x, area.center().y), vec2(4. * u, area.height()));
            let hit = ui.interact(line, Id::new("skin-cut"), Sense::drag());
            if hit.hovered() || hit.dragged() {
                ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
            }
            if hit.dragged()
                && let Some(at) = hit.interact_pointer_pos()
            {
                self.cut = ((at.x - area.left()) / area.width()).clamp(0.04, 0.96);
            }
            painter.vline(x, area.y_range(), Stroke::new(0.3 * u, Color32::WHITE));
            painter.circle_filled(line.center(), 1.6 * u, Color32::WHITE);
            for (side, icon) in [(-0.7, drawing::PREVIOUS), (0.7, drawing::NEXT)] {
                let at = line.center() + vec2(side * u, 0.);
                icon.paint(painter, at, 1. * u, BACKGROUND, 0.);
            }
            let top = area.top() + 1.6 * u;
            tag(
                pos2(x - 1.4 * u, top),
                Align2::RIGHT_TOP,
                tr("skin.of_skin"),
                RAISED,
                TEXT,
            );
            tag(
                pos2(x + 1.4 * u, top),
                Align2::LEFT_TOP,
                tr("skin.yours"),
                PINK,
                bench::WINE,
            );
        }
        // Both ways to compare, where the eye already is.
        let ways = [tr("skin.split"), tr("skin.one")];
        let width = bench::segment_width(ui.ctx(), u, &ways);
        let mut x = area.center().x - width * 0.5;
        let bar = Rect::from_min_size(pos2(x, area.bottom() - 6. * u), vec2(width, 5. * u));
        let mut way = usize::from(self.alone);
        let id = Id::new("skin-compare-way");
        if bench::segment_as(ui, id, &mut x, bar, u, "", &ways, &mut way) {
            self.alone = way == 1;
        }
        stage
    }

    /// Where the beatmap is, under it.
    fn seek(&mut self, ui: &Ui, p: &Project<'_>, area: Rect, u: f32) {
        let line = Rect::from_min_max(
            pos2(area.left() + 8. * u, area.bottom()),
            pos2(area.right() - 2. * u, area.bottom() + 3. * u),
        );
        let hit = ui.interact(line, Id::new("skin-seek"), Sense::click_and_drag());
        if hit.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        self.song.held = hit.is_pointer_button_down_on();
        if self.song.held
            && let Some(at) = hit.interact_pointer_pos()
        {
            let at = ((at.x - line.left()) / line.width()).clamp(0., 1.);
            self.time = f64::from(at) * p.until * 0.9999;
        }
        let painter = ui.painter();
        let seconds = (self.time / 1000.) as u32;
        let text = fill(
            "skin.time",
            &[
                ("m", &(seconds / 60)),
                ("s", &format!("{:02}", seconds % 60)),
            ],
        );
        let at = pos2(area.left() + 2. * u, line.center().y);
        Label::new(1.5 * u, SECONDARY)
            .tabular()
            .at(painter, at, Align2::LEFT_CENTER, &text);
        let track = Rect::from_center_size(line.center(), vec2(line.width(), 0.5 * u));
        painter.rect_filled(track, 0.25 * u, CONTROL);
        let x = track.left() + track.width() * (self.time / p.until.max(1.)) as f32;
        painter.rect_filled(track.with_max_x(x), 0.25 * u, PINK);
        let radius = if hit.hovered() { 0.9 } else { 0.7 } * u;
        painter.circle_filled(pos2(x, track.center().y), radius, Color32::WHITE);
    }
}
