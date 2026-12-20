mod theme;
pub use theme::field;

use egui::{Align2, Color32, Context, Key, Rect, RichText, Sense, Stroke, Ui, vec2};
use ritsu_contracts::{Action, Kind, MapInfo, Object, Screen, View};
use theme::*;

#[derive(Default)]
pub struct Client {
    search: String,
    themed: bool,
}

impl Client {
    pub fn show(&mut self, ctx: &Context, view: &View<'_>) -> Action {
        if !self.themed {
            configure(ctx);
            self.themed = true;
        }

        let mut action = Action::None;
        match view.screen {
            Screen::Select => self.selection(ctx, view, &mut action),
            Screen::Playing | Screen::Paused => gameplay(ctx, view, &mut action),
            Screen::Results => results(ctx, view, &mut action),
        }
        action
    }

    fn selection(&mut self, ctx: &Context, view: &View<'_>, action: &mut Action) {
        let map = view.maps.get(view.selected);
        let filter = self.search.to_lowercase();
        let indices: Vec<_> = view
            .maps
            .iter()
            .enumerate()
            .filter(|(_, map)| {
                [&map.title, &map.artist, &map.version, &map.creator]
                    .iter()
                    .any(|value| value.to_lowercase().contains(&filter))
            })
            .map(|(index, _)| index)
            .collect();

        egui::TopBottomPanel::top("library_header")
            .frame(egui::Frame::NONE.fill(RAISED).inner_margin(16))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("ritsu.").size(30.0).strong().color(PINK));
                    ui.label(RichText::new("Song select").size(20.0).strong());
                    ui.separator();
                    ui.label(RichText::new("Local profile  ·  Offline").color(SECONDARY));
                });
            });
        egui::TopBottomPanel::bottom("library_actions")
            .frame(egui::Frame::NONE.fill(RAISED).inner_margin(14))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if action_button(ui, "Open folder", false)
                        && let Some(path) = rfd::FileDialog::new()
                            .set_title("Choose a local beatmap folder")
                            .pick_folder()
                    {
                        *action = Action::Folder(path);
                    }
                    if view.can_replay && action_button(ui, "Watch replay", false) {
                        *action = Action::Replay;
                    }
                    if map.is_some() && action_button(ui, "Play  ·  Enter", true) {
                        *action = Action::Play;
                    }
                });
            });
        if let Some(error) = view.error {
            egui::TopBottomPanel::bottom("library_error")
                .frame(egui::Frame::NONE.fill(SURFACE).inner_margin(12))
                .show(ctx, |ui| {
                    ui.colored_label(RED, error);
                });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(14))
            .show(ctx, |ui| {
                backdrop(ui.painter(), ui.max_rect().expand(14.0));
                let wide = ui.available_width() >= 700.0;
                if wide {
                    ui.columns(2, |columns| {
                        columns[0].set_min_height(columns[0].available_height());
                        if let Some(map) = map {
                            map_summary(&mut columns[0], map);
                        } else {
                            empty_library(&mut columns[0]);
                        }
                        self.map_list(&mut columns[1], view, &indices, action);
                    });
                } else {
                    if let Some(map) = map {
                        ui.label(RichText::new(&map.title).size(24.0).strong());
                        ui.label(
                            RichText::new(format!("{}  ·  {}", map.artist, map.version))
                                .color(SECONDARY),
                        );
                    } else {
                        empty_library(ui);
                    }
                    self.map_list(ui, view, &indices, action);
                }
            });

        if matches!(action, Action::None) && !ctx.wants_keyboard_input() {
            if ctx.input(|i| i.key_pressed(Key::Enter)) && map.is_some() {
                *action = Action::Play;
            }
            let direction = ctx.input(|i| {
                if i.key_pressed(Key::ArrowDown) {
                    1
                } else if i.key_pressed(Key::ArrowUp) {
                    -1
                } else {
                    0
                }
            });
            if direction != 0 && !indices.is_empty() {
                let current = indices.iter().position(|&i| i == view.selected);
                let next = current.map_or(0, |i| {
                    (i as isize + direction).clamp(0, indices.len() as isize - 1) as usize
                });
                *action = Action::Select(indices[next]);
            }
        }
    }

    fn map_list(&mut self, ui: &mut Ui, view: &View<'_>, indices: &[usize], action: &mut Action) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Beatmaps").size(21.0).strong());
            ui.label(RichText::new(format!("{} difficulties", view.maps.len())).color(SECONDARY));
        });
        ui.add(
            egui::TextEdit::singleline(&mut self.search)
                .hint_text("Search title, artist, difficulty")
                .desired_width(f32::INFINITY),
        );
        ui.add_space(6.0);
        if indices.is_empty() && !view.maps.is_empty() {
            ui.colored_label(SECONDARY, "No beatmaps match your search.");
        }
        egui::ScrollArea::vertical()
            .id_salt("beatmaps")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Search changes take effect on the following repaint.
                for &index in indices {
                    let map = &view.maps[index];
                    let selected = index == view.selected;
                    let (rect, response) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 60.0), Sense::click());
                    let painter = ui.painter_at(rect);
                    let fill = if selected {
                        CONTROL
                    } else if response.hovered() {
                        RAISED
                    } else {
                        SURFACE
                    };
                    painter.rect_filled(rect, 5, fill);
                    if selected {
                        painter.rect_stroke(
                            rect,
                            5,
                            Stroke::new(1.5_f32, PINK),
                            egui::StrokeKind::Inside,
                        );
                    }
                    painter.rect_filled(
                        Rect::from_min_size(rect.min + vec2(8.0, 9.0), vec2(38.0, 42.0)),
                        4,
                        RAISED,
                    );
                    painter.circle_stroke(
                        rect.min + vec2(27.0, 30.0),
                        11.0,
                        Stroke::new(2.0_f32, PINK),
                    );
                    text(
                        &painter,
                        rect.min + vec2(56.0, 10.0),
                        Align2::LEFT_TOP,
                        &map.title,
                        17.0,
                        TEXT,
                    );
                    text(
                        &painter,
                        rect.min + vec2(56.0, 33.0),
                        Align2::LEFT_TOP,
                        format!(
                            "{} · {} · {}",
                            map.artist,
                            map.version,
                            duration(map.duration_ms)
                        ),
                        13.0,
                        SECONDARY,
                    );
                    if response.double_clicked() {
                        // The preceding click already selected the row.
                        *action = if selected {
                            Action::Play
                        } else {
                            Action::Select(index)
                        };
                    } else if response.clicked() {
                        *action = Action::Select(index);
                    }
                }
            });
    }
}

fn action_button(ui: &mut Ui, title: &str, primary: bool) -> bool {
    theme::action(ui, title, primary).clicked()
}

fn duration(ms: f64) -> String {
    let seconds = (ms.max(0.0) / 1000.0) as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn empty_library(ui: &mut Ui) {
    ui.add_space(24.0);
    ui.label(RichText::new("Your local library").size(28.0).strong());
    ui.colored_label(
        SECONDARY,
        "Open a folder containing extracted .osu beatmaps to begin.",
    );
}

fn map_summary(ui: &mut Ui, map: &MapInfo) {
    let (header, _) = ui.allocate_exact_size(vec2(ui.available_width(), 160.0), Sense::hover());
    sheared(ui.painter(), header, RAISED, 19.0);
    let mut bounds = header.shrink(24.0);
    bounds.set_right(bounds.right() - 12.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(bounds), |ui| {
        ui.label(RichText::new(&map.title).size(28.0).strong());
        ui.label(RichText::new(&map.artist).size(18.0).color(SECONDARY));
        ui.label(
            RichText::new(format!("{}  ·  mapped by {}", map.version, map.creator))
                .size(15.0)
                .color(PINK),
        );
    });
    ui.add_space(10.0);
    egui::Frame::NONE
        .fill(SURFACE)
        .corner_radius(5)
        .inner_margin(18)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("osu!standard  ·  NM")
                    .size(16.0)
                    .strong()
                    .color(PINK),
            );
            ui.horizontal(|ui| {
                ui.label(format!("{} objects", map.count));
                ui.separator();
                ui.label(duration(map.duration_ms));
            });
        });
    ui.add_space(16.0);
    ui.label(
        RichText::new("Aim with the mouse  ·  Hit with Z / X or click")
            .size(15.)
            .color(TEXT),
    );
    ui.label(
        RichText::new(
            "Hold and follow sliders  ·  Spin while holding  ·  Esc to pause  ·  R to retry",
        )
        .color(SECONDARY),
    );
    ui.add_space(18.);
    ui.label(RichText::new("LOCAL BEST").size(13.0).color(SECONDARY));
    ui.label(
        RichText::new(if map.best > 0 {
            format!("{:08}", map.best)
        } else {
            "No recorded score".into()
        })
        .size(32.0)
        .strong(),
    );
}

fn gameplay(ctx: &Context, view: &View<'_>, action: &mut Action) {
    let screen = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    let field = field(screen);
    let scale = field.width() / 512.0;
    let radius = view.radius * scale;
    painter.rect_filled(screen, 0, Color32::from_rgb(12, 12, 19));

    for object in view.objects.iter().rev() {
        draw_object(
            &painter,
            object,
            view.time_ms,
            view.preempt_ms,
            field,
            radius,
        );
    }

    if let Some((pos, result, when)) = view.last_hit {
        let elapsed = view.time_ms - when;
        if (0.0..450.0).contains(&elapsed) && result != 300 {
            let color = match result {
                100 => LIME,
                50 => BLUE,
                _ => RED,
            };
            let label = if result == 0 {
                "MISS".into()
            } else {
                result.to_string()
            };
            text(
                &painter,
                point(field, pos[0], pos[1]) - vec2(0.0, 12.0 + elapsed as f32 * 0.045),
                Align2::CENTER_CENTER,
                label,
                23.0 * scale,
                color.gamma_multiply(1.0 - elapsed as f32 / 450.0),
            );
        }
    }

    let stats = view.stats;
    text(
        &painter,
        screen.right_top() + vec2(-22.0, 16.0),
        Align2::RIGHT_TOP,
        format!("{:08}", stats.score),
        30.0,
        TEXT,
    );
    text(
        &painter,
        screen.right_top() + vec2(-22.0, 50.0),
        Align2::RIGHT_TOP,
        format!("{:.2}%", stats.accuracy()),
        18.0,
        SECONDARY,
    );
    text(
        &painter,
        screen.left_bottom() + vec2(22.0, -20.0),
        Align2::LEFT_BOTTOM,
        format!("{}x", stats.combo),
        34.0,
        TEXT,
    );
    if let Some(map) = view.maps.get(view.selected) {
        let progress = (view.time_ms / map.duration_ms.max(1.0)).clamp(0.0, 1.0) as f32;
        let bar = Rect::from_min_size(
            screen.left_bottom() + vec2(0.0, -5.0),
            vec2(screen.width(), 5.0),
        );
        painter.rect_filled(bar, 0, CONTROL);
        painter.rect_filled(
            Rect::from_min_size(bar.min, vec2(bar.width() * progress, 5.0)),
            0,
            PINK,
        );
        text(
            &painter,
            screen.left_top() + vec2(18.0, 16.0),
            Align2::LEFT_TOP,
            &map.title,
            17.0,
            SECONDARY,
        );
    }
    if view.replay {
        text(
            &painter,
            screen.center_top() + vec2(0.0, 20.0),
            Align2::CENTER_TOP,
            "WATCHING REPLAY",
            13.0,
            PINK,
        );
    }

    if view.screen == Screen::Playing {
        ctx.set_cursor_icon(egui::CursorIcon::None);
        let cursor = point(field, view.cursor[0], view.cursor[1]);
        painter.circle_stroke(cursor, 10.0 * scale, Stroke::new(2.0 * scale, PINK));
        painter.circle_filled(cursor, 2.0 * scale, TEXT);
    } else {
        pause_overlay(ctx, view, action);
    }
}

fn draw_object(
    painter: &egui::Painter,
    object: &Object,
    time: f64,
    preempt: f64,
    field: Rect,
    radius: f32,
) {
    let center = point(field, object.pos[0], object.pos[1]);
    let approach = ((object.start - time) / preempt.max(1.0)).clamp(0.0, 1.0) as f32;
    let opacity = ((1.0 - approach) * 4.0).clamp(0.0, 1.0);
    let color =
        [PINK, CYAN, BLUE, Color32::from_rgb(193, 157, 255)][object.number.saturating_sub(1) % 4];
    let color = color.gamma_multiply(opacity);
    if let Kind::Slider {
        path,
        repeats,
        tick_positions,
    } = &object.kind
    {
        let points: Vec<_> = path
            .iter()
            .map(|pos| point(field, pos[0], pos[1]))
            .collect();
        if points.len() >= 2 {
            painter.add(egui::Shape::line(
                points.clone(),
                Stroke::new(radius * 1.95, TEXT.gamma_multiply(opacity * 0.85)),
            ));
            painter.add(egui::Shape::line(
                points.clone(),
                Stroke::new(radius * 1.68, SURFACE.gamma_multiply(opacity)),
            ));
            painter.add(egui::Shape::line(
                points.clone(),
                Stroke::new(radius * 0.18, color.gamma_multiply(0.8)),
            ));
            for tick in tick_positions {
                painter.circle_filled(
                    point(field, tick[0], tick[1]),
                    radius * 0.13,
                    TEXT.gamma_multiply(opacity),
                );
            }
            let end = *points.last().unwrap();
            for cap in [points[0], end] {
                painter.circle_filled(cap, radius * 0.975, TEXT.gamma_multiply(opacity * 0.85));
                painter.circle_filled(cap, radius * 0.84, SURFACE.gamma_multiply(opacity));
            }
            painter.circle_stroke(end, radius * 0.92, Stroke::new(radius * 0.08, color));
            if *repeats > 1 {
                let axis = (points[points.len() - 2] - end).normalized();
                let side = vec2(-axis.y, axis.x);
                let tip = end + axis * radius * 0.32;
                for sign in [-1., 1.] {
                    painter.line_segment(
                        [tip, end - axis * radius * 0.22 + side * radius * sign * 0.4],
                        Stroke::new(radius * 0.15, TEXT.gamma_multiply(opacity)),
                    );
                }
            }
            if time >= object.start && object.end > object.start {
                let traversal = ((time - object.start) / (object.end - object.start)
                    * *repeats as f64)
                    .clamp(0.0, *repeats as f64);
                let phase = traversal.fract();
                let phase = if (traversal.floor() as u32).is_multiple_of(2) {
                    phase
                } else {
                    1.0 - phase
                };
                let index = phase * (points.len() - 1) as f64;
                let left = index.floor() as usize;
                let right = (left + 1).min(points.len() - 1);
                let ball = points[left].lerp(points[right], index.fract() as f32);
                painter.circle_stroke(ball, radius * 1.6, Stroke::new(radius * 0.08, color));
                painter.circle_filled(ball, radius * 0.45, color);
            }
        }
        if time >= object.start {
            return;
        }
    }

    if matches!(object.kind, Kind::Spinner) {
        let center = field.center();
        let spin_radius = field.height() * 0.34;
        painter.circle_filled(center, spin_radius * 0.82, SURFACE.gamma_multiply(opacity));
        painter.circle_stroke(center, spin_radius, Stroke::new(4.0_f32, CONTROL));
        let remaining = (object.end - time) / (object.end - object.start).max(1.0);
        arc(
            painter,
            center,
            spin_radius,
            remaining as f32,
            Stroke::new(5.0_f32, color),
        );
        text(painter, center, Align2::CENTER_CENTER, "SPIN!", 30.0, color);
        return;
    }

    painter.circle_filled(center, radius, color.gamma_multiply(0.34));
    painter.circle_stroke(
        center,
        radius * 0.94,
        Stroke::new(radius * 0.10, TEXT.gamma_multiply(opacity)),
    );
    if object.start > time {
        painter.circle_stroke(
            center,
            radius * (1.0 + 2.5 * approach),
            Stroke::new(radius * 0.07, color),
        );
    }
    text(
        painter,
        center,
        Align2::CENTER_CENTER,
        object.number,
        radius * 0.90,
        TEXT.gamma_multiply(opacity),
    );
}

fn pause_overlay(ctx: &Context, view: &View<'_>, action: &mut Action) {
    let screen = ctx.screen_rect();
    ctx.layer_painter(egui::LayerId::new(
        egui::Order::Middle,
        egui::Id::new("pause_shade"),
    ))
    .rect_filled(screen, 0, Color32::from_black_alpha(185));
    egui::Area::new(egui::Id::new("pause_menu"))
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            egui::Frame::NONE
                .fill(SURFACE)
                .corner_radius(8)
                .inner_margin(24)
                .show(ui, |ui| {
                    ui.set_width(280.0_f32.min(screen.width() * 0.78));
                    ui.vertical_centered(|ui| {
                        ui.label(RichText::new("Paused").size(36.0).strong());
                        if let Some(map) = view.maps.get(view.selected) {
                            ui.label(RichText::new(&map.title).color(SECONDARY));
                        }
                        ui.add_space(16.0);
                        if action_button(ui, "Resume", true) {
                            *action = Action::Resume;
                        }
                        if action_button(ui, "Retry", false) {
                            *action = Action::Retry;
                        }
                        if action_button(ui, "Back to song select", false) {
                            *action = Action::Back;
                        }
                    });
                });
        });
}

fn results(ctx: &Context, view: &View<'_>, action: &mut Action) {
    egui::TopBottomPanel::bottom("results_actions")
        .frame(egui::Frame::NONE.fill(RAISED).inner_margin(14))
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if action_button(ui, "Back", false) {
                    *action = Action::Back;
                }
                if view.can_replay && action_button(ui, "Watch replay", false) {
                    *action = Action::Replay;
                }
                if action_button(ui, "Retry", true) {
                    *action = Action::Retry;
                }
            });
        });
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.inner_margin(18))
        .show(ctx, |ui| {
            backdrop(ui.painter(), ui.max_rect().expand(18.0));
            let stats = view.stats;
            let w = ui.available_width();
            let h = ui.available_height();
            let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
            let scale = (w / 900.0).min(h / 480.0).max(0.05);
            let canvas = Rect::from_center_size(rect.center(), vec2(900.0, 480.0) * scale);
            let at = |x, y| canvas.min + vec2(x, y) * scale;
            let painter = ui.painter_at(rect);
            text(
                &painter,
                at(20.0, 0.0),
                Align2::LEFT_TOP,
                if view.replay {
                    "Replay results"
                } else {
                    "Results"
                },
                22.0 * scale,
                PINK,
            );

            let header = Rect::from_min_max(at(0.0, 40.0), at(565.0, 169.0));
            sheared(&painter, header, RAISED, 22.0 * scale);
            if let Some(map) = view.maps.get(view.selected) {
                let clip = Rect::from_min_max(at(28.0, 45.0), at(530.0, 159.0));
                let header_painter = painter.with_clip_rect(clip);
                text(
                    &header_painter,
                    at(37.0, 55.0),
                    Align2::LEFT_TOP,
                    &map.title,
                    31.0 * scale,
                    TEXT,
                );
                text(
                    &header_painter,
                    at(37.0, 96.0),
                    Align2::LEFT_TOP,
                    &map.artist,
                    18.0 * scale,
                    SECONDARY,
                );
                text(
                    &header_painter,
                    at(37.0, 128.0),
                    Align2::LEFT_TOP,
                    format!("{}  ·  osu!standard  ·  NM", map.version),
                    16.0 * scale,
                    PINK,
                );
            }

            sheared(
                &painter,
                Rect::from_min_max(at(0.0, 177.0), at(565.0, 466.0)),
                SURFACE,
                22.0 * scale,
            );
            text(
                &painter,
                at(37.0, 199.0),
                Align2::LEFT_TOP,
                "TOTAL SCORE",
                14.0 * scale,
                SECONDARY,
            );
            text(
                &painter,
                at(37.0, 223.0),
                Align2::LEFT_TOP,
                format!("{:08}", stats.score),
                58.0 * scale,
                TEXT,
            );
            text(
                &painter,
                at(37.0, 301.0),
                Align2::LEFT_TOP,
                "MAX COMBO",
                14.0 * scale,
                SECONDARY,
            );
            text(
                &painter,
                at(37.0, 320.0),
                Align2::LEFT_TOP,
                format!("{}x", stats.max_combo),
                34.0 * scale,
                TEXT,
            );

            for (index, (label, value, color)) in [
                ("300", stats.n300, CYAN),
                ("100", stats.n100, LIME),
                ("50", stats.n50, BLUE),
                ("Miss", stats.misses, RED),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 37.0 + index as f32 * 122.0;
                text(
                    &painter,
                    at(x, 387.0),
                    Align2::LEFT_TOP,
                    label,
                    16.0 * scale,
                    color,
                );
                text(
                    &painter,
                    at(x, 412.0),
                    Align2::LEFT_TOP,
                    format!("{value}x"),
                    24.0 * scale,
                    TEXT,
                );
            }

            let center = at(724.0, 252.0);
            let radius = 130.0 * scale;
            painter.circle_filled(center, radius, SURFACE);
            painter.circle_stroke(center, radius, Stroke::new(10.0 * scale, CONTROL));
            arc(
                &painter,
                center,
                radius,
                stats.accuracy() / 100.0,
                Stroke::new(10.0 * scale, CYAN),
            );
            text(
                &painter,
                center - vec2(0.0, 24.0 * scale),
                Align2::CENTER_CENTER,
                "ACCURACY",
                16.0 * scale,
                SECONDARY,
            );
            text(
                &painter,
                center + vec2(0.0, 15.0 * scale),
                Align2::CENTER_CENTER,
                format!("{:.2}%", stats.accuracy()),
                40.0 * scale,
                TEXT,
            );
            if let Some(error) = view.error {
                text(
                    &painter,
                    at(20.0, 472.0),
                    Align2::LEFT_CENTER,
                    error,
                    14.0 * scale,
                    RED,
                );
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn field_preserves_logical_coordinates_in_wide_and_narrow_windows() {
        for size in [vec2(1280.0, 720.0), vec2(420.0, 720.0), vec2(1024.0, 768.0)] {
            let screen = Rect::from_min_size(egui::Pos2::ZERO, size);
            let area = field(screen);
            assert!(screen.contains_rect(area));
            assert!((area.width() / area.height() - 4.0 / 3.0).abs() < 0.001);
            assert!(point(area, 256.0, 192.0).distance(screen.center()) < 0.001);
        }
    }

    #[test]
    fn screens_render_fixture_in_wide_and_narrow_windows() {
        let map = MapInfo {
            title: "Test map".into(),
            artist: "Ritsu".into(),
            version: "Mixed".into(),
            creator: "Fixture".into(),
            duration_ms: 5000.0,
            count: 3,
            best: 1234,
        };
        let objects = [
            Object {
                pos: [100.0, 100.0],
                start: 1000.0,
                end: 1000.0,
                number: 1,
                kind: Kind::Circle,
            },
            Object {
                pos: [200.0, 200.0],
                start: 2000.0,
                end: 3000.0,
                number: 2,
                kind: Kind::Slider {
                    path: vec![[200.0, 200.0], [300.0, 250.0]],
                    repeats: 2,
                    tick_positions: vec![[250.0, 225.0]],
                },
            },
            Object {
                pos: [256.0, 192.0],
                start: 4000.0,
                end: 5000.0,
                number: 3,
                kind: Kind::Spinner,
            },
        ];
        let stats = ritsu_contracts::Stats::default();
        for size in [vec2(1280.0, 720.0), vec2(420.0, 720.0)] {
            let ctx = Context::default();
            let mut client = Client::default();
            for screen in [
                Screen::Select,
                Screen::Playing,
                Screen::Paused,
                Screen::Results,
            ] {
                let view = View {
                    screen,
                    maps: std::slice::from_ref(&map),
                    selected: 0,
                    stats: &stats,
                    replay: false,
                    can_replay: true,
                    error: None,
                    time_ms: 800.0,
                    preempt_ms: 1200.0,
                    radius: 34.0,
                    cursor: [256.0, 192.0],
                    objects: &objects,
                    last_hit: None,
                };
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                };
                let output = ctx.run(input, |ctx| {
                    assert!(matches!(client.show(ctx, &view), Action::None));
                });
                assert!(!output.shapes.is_empty(), "screen {screen:?} is blank");
            }
        }
    }
}
