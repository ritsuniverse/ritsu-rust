//! Ritsu workshop controls. Geometry and palette follow WorkshopCategoryList,
//! WorkshopListRow and RitsuLayersSection in the C# client (Ritsu, MIT).
use super::*;
use egui::{Align2, FontId, Pos2, Response, StrokeKind};
mod inspector;
#[cfg(test)]
mod tests;

pub(super) struct FooterActions {
    pub(super) close: bool,
    pub(super) undo: bool,
    pub(super) redo: bool,
    pub(super) reset: bool,
    pub(super) compare: bool,
    pub(super) full: bool,
    pub(super) save: bool,
    pub(super) export: bool,
}

#[derive(Clone, Copy)]
enum Icon {
    List,
    Game,
    Bar,
    Layers,
    Pointer,
    Eye(bool),
    Lock(bool),
    Back,
    Undo,
    Redo,
    Reset,
    Compare,
    Full,
    Save,
    Export,
}

// Use small line drawings so icons render identically without a system symbol font.
fn icon(p: &egui::Painter, c: Pos2, kind: Icon, color: Color32) {
    let pt = |x: f32, y: f32| c + vec2(x, y);
    let pen = Stroke::new(1.6_f32, color);
    let line = |a, b| {
        p.line_segment([a, b], pen);
    };
    let path = |points: Vec<Pos2>| {
        p.add(egui::Shape::line(points, pen));
    };
    let outline = |a, b, r| {
        p.rect_stroke(Rect::from_two_pos(a, b), r, pen, StrokeKind::Middle);
    };
    match kind {
        Icon::List => {
            for y in [-5., 0., 5.] {
                p.circle_filled(pt(-6., y), 1.4, color);
                line(pt(-2., y), pt(7., y));
            }
        }
        Icon::Game => {
            outline(pt(-8., -5.), pt(8., 5.), 4);
            line(pt(-6., 0.), pt(-1., 0.));
            line(pt(-3.5, -2.5), pt(-3.5, 2.5));
            p.circle_filled(pt(3., 1.), 1.2, color);
            p.circle_filled(pt(5., -1.), 1.2, color);
        }
        Icon::Bar => {
            outline(pt(-8., -4.), pt(8., 4.), 2);
            p.rect_filled(Rect::from_two_pos(pt(-6., -2.), pt(2., 2.)), 1, color);
        }
        Icon::Layers => {
            path(vec![
                pt(-8., -3.),
                pt(0., -7.),
                pt(8., -3.),
                pt(0., 1.),
                pt(-8., -3.),
            ]);
            for y in [0., 3.] {
                path(vec![pt(-8., y), pt(0., y + 4.), pt(8., y)]);
            }
        }
        Icon::Pointer => {
            p.add(egui::Shape::convex_polygon(
                vec![pt(-5., -8.), pt(7., 1.), pt(-5., 5.)],
                color,
                Stroke::NONE,
            ));
            line(c, pt(4., 8.));
        }
        Icon::Eye(open) => {
            path(vec![
                pt(-8., 0.),
                pt(-4., -4.),
                pt(0., -5.),
                pt(4., -4.),
                pt(8., 0.),
                pt(4., 4.),
                pt(0., 5.),
                pt(-4., 4.),
                pt(-8., 0.),
            ]);
            p.circle_filled(c, 2.4, color);
            if !open {
                line(pt(-7., -7.), pt(7., 7.));
            }
        }
        Icon::Lock(locked) => {
            outline(pt(-5., -1.), pt(5., 7.), 2);
            let dx = if locked { 0. } else { 5. };
            path(vec![
                pt(dx - 3., -1.),
                pt(dx - 3., -5.),
                pt(dx - 1., -7.),
                pt(dx + 1., -7.),
                pt(dx + 3., -5.),
                pt(dx + 3., -1.),
            ]);
            p.circle_filled(pt(0., 3.), 1.2, color);
        }
        Icon::Back => {
            path(vec![pt(0., -6.), pt(-6., 0.), pt(0., 6.)]);
            line(pt(-6., 0.), pt(7., 0.));
        }
        Icon::Undo | Icon::Redo | Icon::Reset => {
            let s = if matches!(kind, Icon::Redo) { -1. } else { 1. };
            path(vec![pt(-2. * s, -7.), pt(-7. * s, -2.), pt(-2. * s, 3.)]);
            path(vec![
                pt(-7. * s, -2.),
                pt(3. * s, -2.),
                pt(6. * s, 0.),
                pt(6. * s, 4.),
                pt(3. * s, 6.),
                pt(-s, 6.),
            ]);
        }
        Icon::Compare => {
            p.circle_stroke(c, 7., pen);
            p.add(egui::Shape::convex_polygon(
                (0..=12)
                    .map(|i| {
                        c + egui::Vec2::angled((i as f32 / 12. - 0.5) * std::f32::consts::PI) * 7.
                    })
                    .collect(),
                color,
                Stroke::NONE,
            ));
        }
        Icon::Full => {
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    path(vec![
                        pt(2. * x, 7. * y),
                        pt(7. * x, 7. * y),
                        pt(7. * x, 2. * y),
                    ]);
                }
            }
        }
        Icon::Save => {
            outline(pt(-7., -7.), pt(7., 7.), 2);
            outline(pt(-3., 1.), pt(3., 7.), 1);
            line(pt(-3., -4.), pt(2., -4.));
        }
        Icon::Export => {
            path(vec![pt(-7., 2.), pt(-7., 7.), pt(7., 7.), pt(7., 2.)]);
            line(pt(0., 3.), pt(0., -7.));
            path(vec![pt(-5., -2.), pt(0., -7.), pt(5., -2.)]);
        }
    }
}

fn caption(ui: &Ui, r: Rect, label: &str, size: f32, color: Color32) {
    if r.width() <= 1. {
        return;
    }
    let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
    let mut job = egui::text::LayoutJob::simple_singleline(
        label.to_owned(),
        FontId::proportional(size),
        color,
    );
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width());
    let galley = p.layout_job(job);
    p.galley(
        pos2(r.left(), r.center().y - galley.size().y * 0.5),
        galley,
        color,
    );
}

fn heading(ui: &mut Ui, title: &str, summary: &str, symbol: Icon, accent: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
    sheared(ui.painter(), r, RAISED, 6.);
    icon(
        ui.painter(),
        r.left_center() + vec2(21., 0.),
        symbol,
        accent,
    );
    let label = ui.painter().text(
        r.left_center() + vec2(39., 0.),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(16.),
        TEXT,
    );
    caption(
        ui,
        Rect::from_min_max(pos2(label.right() + 9., r.top()), r.max - vec2(12., 0.)),
        summary,
        13.,
        SECONDARY,
    );
}

pub(super) fn section(ui: &mut Ui, s: &str) {
    ui.add_space(6.);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 24.), Sense::hover());
    ui.painter()
        .hline(r.x_range(), r.top(), Stroke::new(1_f32, CONTROL));
    caption(
        ui,
        r.translate(vec2(5., 3.)).shrink2(vec2(5., 0.)),
        s,
        13.,
        SECONDARY,
    );
}

pub(super) fn button(ui: &mut Ui, label: &str, active: bool) -> Response {
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        FontId::proportional(13.),
        if active { PINK } else { TEXT },
    );
    let (r, response) = ui.allocate_exact_size(vec2(galley.size().x + 20., 28.), Sense::click());
    ui.painter().rect_filled(
        r,
        5,
        if active || response.hovered() {
            CONTROL
        } else {
            RAISED
        },
    );
    if active {
        ui.painter()
            .rect_stroke(r, 5, Stroke::new(1.5_f32, PINK), StrokeKind::Inside);
    }
    ui.painter()
        .galley(r.center() - galley.size() * 0.5, galley, TEXT);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

impl Panel {
    pub(super) fn header(&mut self, ui: &mut Ui, p: &Project<'_>) {
        let accent = self.accent();
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 42.), Sense::hover());
        let compact = r.width() < 670.;
        let title = if compact {
            "Workshop"
        } else if self.alternate {
            "Ritsu Studio"
        } else {
            "Skin Workshop"
        };
        let wedge = Rect::from_min_size(r.min, vec2(if compact { 126. } else { 173. }, 42.));
        sheared(ui.painter(), wedge, CONTROL, 8.);
        icon(
            ui.painter(),
            wedge.left_center() + vec2(22., 0.),
            Icon::Layers,
            accent,
        );
        text(
            ui.painter(),
            wedge.left_center() + vec2(40., 0.),
            Align2::LEFT_CENTER,
            title,
            17.,
            TEXT,
        );
        let mut tools = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(r)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        if button(&mut tools, "Sources", self.show_report)
            .on_hover_text("Inspect layout and asset sources")
            .clicked()
        {
            self.show_report = true;
        }
        if button(
            &mut tools,
            if self.alternate { "Studio" } else { "Classic" },
            self.alternate,
        )
        .on_hover_text("Switch workshop appearance")
        .clicked()
        {
            self.alternate = !self.alternate;
        }
        let end = tools.available_rect_before_wrap().right();
        if p.dirty && end - wedge.right() > 218. {
            text(
                ui.painter(),
                pos2(end - 5., r.center().y),
                Align2::RIGHT_CENTER,
                "Unsaved changes",
                13.,
                accent,
            );
        }
        let edge = if p.dirty && end - wedge.right() > 218. {
            end - 124.
        } else {
            end
        };
        let info = Rect::from_min_max(wedge.right_top() + vec2(10., 0.), pos2(edge, r.bottom()));
        caption(ui, info.with_max_y(r.center().y), p.title, 15., TEXT);
        let display = p
            .skin
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .replace('《', "«")
            .replace('》', "»");
        caption(
            ui,
            info.with_min_y(r.center().y),
            display.trim_start_matches(['-', ' ']),
            13.,
            SECONDARY,
        );
    }

    pub(super) fn categories(&mut self, ui: &mut Ui, p: &Project<'_>) {
        let accent = self.accent();
        heading(ui, "Categories", "", Icon::List, accent);
        let artwork_changed = p.editor.as_deref().is_some_and(|e| e.is_modified())
            || p.sources.progress_group.is_some();
        let gameplay_changed = !p.sources.edits.is_empty();
        for (art, label, symbol, changed) in [
            (false, "Gameplay", Icon::Game, gameplay_changed),
            (true, "Scorebar artwork", Icon::Bar, artwork_changed),
        ] {
            let selected = self.art_mode == art;
            let (r, response) =
                ui.allocate_exact_size(vec2(ui.available_width(), 40.), Sense::click());
            let hovered = response.hovered();
            if response
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .on_hover_text(if changed {
                    "Edited in this project"
                } else if art {
                    "Edit the Legacy scorebar image"
                } else {
                    "Arrange the gameplay HUD"
                })
                .clicked()
            {
                self.art_mode = art;
            }
            ui.painter()
                .rect_filled(r, 6, if selected || hovered { CONTROL } else { RAISED });
            if selected {
                ui.painter()
                    .rect_stroke(r, 6, Stroke::new(2_f32, accent), StrokeKind::Inside);
            }
            icon(
                ui.painter(),
                r.left_center() + vec2(20., 0.),
                symbol,
                if selected { accent } else { SECONDARY },
            );
            caption(
                ui,
                Rect::from_min_max(r.min + vec2(37., 0.), r.max - vec2(20., 0.)),
                label,
                if r.width() < 184. { 13. } else { 15. },
                TEXT,
            );
            if changed {
                ui.painter()
                    .circle_filled(r.right_center() - vec2(12., 0.), 4., accent);
            }
        }
    }

    pub(super) fn footer(&mut self, ui: &mut Ui, p: &Project<'_>) -> FooterActions {
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.), Sense::hover());
        let export = self.art_mode && p.editor.is_some();
        let count = if export { 8. } else { 7. };
        let room = r.width() / count;
        let width = room.min(138.);
        let enabled = !self.original;
        let mut x = r.left();
        let mut module =
            |kind: Icon, label: &str, key: &str, color: Color32, active: bool, available: bool| {
                let rect = Rect::from_min_size(pos2(x, r.top()), vec2(width - 2., r.height()));
                x += width;
                let response = ui.interact(
                    rect,
                    ui.id().with(label),
                    if available {
                        Sense::click()
                    } else {
                        Sense::hover()
                    },
                );
                let tint = if available {
                    color
                } else {
                    SECONDARY.gamma_multiply(0.55)
                };
                let fg = if available { TEXT } else { SECONDARY };
                let hover = available && response.hovered();
                sheared(
                    ui.painter(),
                    rect,
                    if active {
                        tint.gamma_multiply(0.42)
                    } else if hover {
                        CONTROL
                    } else {
                        RAISED
                    },
                    8.,
                );
                sheared(
                    ui.painter(),
                    rect.with_max_y(rect.top() + 3.)
                        .with_min_x(rect.left() + 7.),
                    tint,
                    1.,
                );
                if room >= 102. {
                    icon(ui.painter(), rect.left_center() + vec2(21., 0.), kind, tint);
                    let name = if label == "Full preview" && room < 127. {
                        "Preview"
                    } else {
                        label
                    };
                    let offset = if key.is_empty() { 0. } else { -6. };
                    text(
                        ui.painter(),
                        rect.left_center() + vec2(36., offset),
                        Align2::LEFT_CENTER,
                        name,
                        14.,
                        fg,
                    );
                    if !key.is_empty() {
                        text(
                            ui.painter(),
                            rect.left_center() + vec2(36., 11.),
                            Align2::LEFT_CENTER,
                            key,
                            11.,
                            tint,
                        );
                    }
                } else {
                    icon(
                        ui.painter(),
                        rect.center() - vec2(0., if room > 61. { 7. } else { 0. }),
                        kind,
                        tint,
                    );
                    if room > 61. {
                        text(
                            ui.painter(),
                            rect.center() + vec2(0., 11.),
                            Align2::CENTER_CENTER,
                            match label {
                                "Full preview" => "Preview",
                                "Export .osk" => "Export",
                                other => other,
                            },
                            12.,
                            fg,
                        );
                    }
                }
                let response = response.on_hover_text(format!("{label}  {key}"));
                available
                    && response
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
            };
        let actions = FooterActions {
            close: module(Icon::Back, "Back", "Esc", PINK, false, true),
            undo: module(
                Icon::Undo,
                "Undo",
                "Ctrl+Z",
                BLUE,
                false,
                enabled && self.can_undo(),
            ),
            redo: module(
                Icon::Redo,
                "Redo",
                "Ctrl+Y",
                BLUE,
                false,
                enabled && self.can_redo(),
            ),
            reset: module(Icon::Reset, "Reset", "F2", BLUE, false, enabled),
            compare: module(
                Icon::Compare,
                "Compare",
                "F3",
                Color32::from_rgb(196, 158, 255),
                self.original,
                true,
            ),
            full: module(
                Icon::Full,
                "Full preview",
                "F4",
                Color32::from_rgb(255, 182, 117),
                false,
                true,
            ),
            save: module(
                Icon::Save,
                "Save",
                "Ctrl+S",
                self.accent(),
                p.dirty,
                enabled,
            ),
            export: export && module(Icon::Export, "Export .osk", "", LIME, false, enabled),
        };
        if !self.message.is_empty() {
            ui.add(egui::Label::new(RichText::new(&self.message).size(13.)).truncate())
                .on_hover_text(&self.message);
        }
        actions
    }
}
