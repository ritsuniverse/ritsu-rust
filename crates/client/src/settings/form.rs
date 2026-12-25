//! Rows, cards and buttons based on Ritsu's C# SettingsWorkshopCard, FormDropdown,
//! FormCheckBox and RoundedButton (MIT).
use super::overlay::{self, ROW, SOFT, font, line, unit};
use crate::controls::{Icon, icon_scaled};
use crate::theme::TEXT;
use egui::{
    Color32, CursorIcon, Id, Pos2, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui,
    WidgetInfo, WidgetType, pos2, vec2,
};
use ritsu_framework::ui::motion::{animate, out_quint};

const CARD: Color32 = Color32::from_rgb(57, 51, 77);
const CARD_HOVER: Color32 = Color32::from_rgb(61, 46, 107);

fn hover(ui: &Ui, response: &Response) -> f32 {
    let lit = ui.is_enabled() && (response.hovered() || response.has_focus());
    animate(
        ui.ctx(),
        response.id.with("lit"),
        if lit { 1. } else { 0. },
        0.,
        0.2,
        out_quint,
    )
}

/// Subsection title, listed in the sidebar.
pub(super) fn heading(ui: &mut Ui, title: &str, ink: Color32) {
    let u = unit(ui.ctx());
    ui.add_space(16. * u);
    overlay::mark(ui, title);
    let font = font(ui, 16.8, false);
    ui.label(RichText::new(title).font(font).color(ink));
    ui.add_space(3. * u);
}

pub(super) fn group(ui: &mut Ui, title: &str) {
    let u = unit(ui.ctx());
    ui.add_space(8. * u);
    let font = font(ui, 10.2, true);
    ui.label(
        RichText::new(title.to_uppercase())
            .font(font)
            .color(overlay::LIGHT),
    );
}

pub(super) struct Card<'a> {
    pub title: &'a str,
    pub text: &'a str,
    pub columns: bool,
    pub enabled: bool,
}

/// Two entries side by side. Returns the one that was clicked.
pub(super) fn cards(ui: &mut Ui, pair: [Card<'_>; 2]) -> Option<usize> {
    let u = unit(ui.ctx());
    let (_, row) = ui.allocate_space(vec2(ui.available_width(), 110. * u));
    let width = (row.width() - 7. * u) / 2.;
    let mut clicked = None;
    for (i, item) in pair.iter().enumerate() {
        let at = row.min + vec2(i as f32 * (width + 7. * u), 0.);
        if card(ui, Rect::from_min_size(at, vec2(width, row.height())), item) {
            clicked = Some(i);
        }
    }
    clicked
}

fn card(ui: &Ui, r: Rect, item: &Card<'_>) -> bool {
    let u = unit(ui.ctx());
    let sense = if item.enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(r, Id::new(("settings-workshop", item.title)), sense);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, item.enabled, item.title));
    let t = if item.enabled {
        hover(ui, &response)
    } else {
        0.
    };
    let fade = |c: Color32| {
        if item.enabled {
            c
        } else {
            c.gamma_multiply(0.5)
        }
    };
    let p = ui.painter();
    p.rect(
        r,
        8. * u,
        CARD.lerp_to_gamma(CARD_HOVER, t),
        Stroke::new(1.6 * u, fade(overlay::VIOLET.lerp_to_gamma(TEXT, t))),
        StrokeKind::Inside,
    );
    let wrap = r.width() - 20. * u;
    let layout = |label: &str, size: f32, strong: bool, ink: Color32| {
        let mut job = egui::text::LayoutJob::simple(
            label.to_owned(),
            font(ui, size, strong),
            fade(ink),
            wrap,
        );
        job.halign = egui::Align::Center;
        p.layout_job(job)
    };
    let title = layout(item.title, 12.6, true, TEXT);
    let text = layout(item.text, 10.1, false, SOFT);
    let (icon, gap) = (20. * u, 6. * u);
    let height = icon + title.size().y + text.size().y + 2. * gap;
    let mut at = pos2(r.center().x, r.center().y - height * 0.5);
    let center = at + vec2(0., icon * 0.5);
    let ink = fade(overlay::LIGHT);
    if item.columns {
        columns(p, center, u, ink);
    } else {
        icon_scaled(p, center, Icon::Brush, ink, 1.2 * u);
    }
    at.y += icon + gap;
    let next = title.size().y + gap;
    p.galley(at, title, ink);
    at.y += next;
    p.galley(at, text, ink);
    if !item.enabled {
        return false;
    }
    response.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn columns(p: &egui::Painter, c: Pos2, u: f32, ink: Color32) {
    let r = Rect::from_center_size(c, vec2(19., 16.) * u);
    let pen = Stroke::new(2. * u, ink);
    p.rect_stroke(r, 2. * u, pen, StrokeKind::Inside);
    p.rect_filled(r.with_max_y(r.top() + 4.5 * u), 2. * u, ink);
    p.vline(c.x, r.y_range(), pen);
}

#[derive(Clone, Copy)]
pub(super) enum Tone {
    Main,
    Plain,
    Danger,
}

/// A row of equal buttons. The last field draws a heart, filled when true.
pub(super) fn buttons(ui: &mut Ui, items: &[(&str, Tone, Option<bool>)]) -> Option<usize> {
    let u = unit(ui.ctx());
    let gap = 5. * u;
    let (_, row) = ui.allocate_space(vec2(ui.available_width(), 38. * u));
    let count = items.len().max(1) as f32;
    let width = (row.width() - gap * (count - 1.)) / count;
    let mut clicked = None;
    for (i, &(label, tone, heart)) in items.iter().enumerate() {
        let r = Rect::from_min_size(
            row.min + vec2(i as f32 * (width + gap), 0.),
            vec2(width, row.height()),
        );
        let response = ui
            .interact(r, Id::new(("settings-button", label)), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
        let (fill, lit) = match tone {
            Tone::Main => (overlay::BUTTON, Color32::from_rgb(116, 80, 230)),
            Tone::Plain => (Color32::from_rgb(52, 49, 63), Color32::from_rgb(72, 66, 95)),
            Tone::Danger => (
                Color32::from_rgb(204, 51, 120),
                Color32::from_rgb(230, 85, 150),
            ),
        };
        let fill = fill.lerp_to_gamma(lit, hover(ui, &response));
        let p = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
        p.rect_filled(r, 5. * u, fill);
        let shift = if heart.is_some() { 8. * u } else { 0. };
        let text = p.layout_no_wrap(label.to_owned(), font(ui, 13., true), TEXT);
        let at = r.center() + vec2(shift, 0.) - text.size() * 0.5;
        if let Some(filled) = heart {
            draw_heart(&p, pos2(at.x - 15. * u, r.center().y), 8. * u, filled);
        }
        p.galley(at, text, TEXT);
        if response.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

fn draw_heart(p: &egui::Painter, c: Pos2, radius: f32, filled: bool) {
    let point = |i: usize| {
        let t = i as f32 / 32. * std::f32::consts::TAU;
        let y = 13. * t.cos() - 5. * (2. * t).cos() - 2. * (3. * t).cos() - (4. * t).cos();
        c + vec2(16. * t.sin().powi(3), -y - 2.5) * (radius / 16.)
    };
    if filled {
        // Each half is close to convex, unlike the whole shape.
        for half in [0..=16, 16..=32] {
            p.add(egui::Shape::convex_polygon(
                half.map(point).collect(),
                TEXT,
                Stroke::NONE,
            ));
        }
    }
    p.add(egui::Shape::closed_line(
        (0..32).map(point).collect(),
        Stroke::new(radius * 0.2, TEXT),
    ));
}

fn field(ui: &Ui, r: Rect, caption: &str, value: &str, fill: Color32, end: f32) {
    let u = unit(ui.ctx());
    ui.painter().rect_filled(r, 5. * u, fill);
    let inner = r
        .with_min_x(r.left() + 8.5 * u)
        .with_max_x(r.right() - end * u);
    let top = inner.with_max_y(r.top() + 24. * u);
    let bottom = inner.with_min_y(r.top() + 20. * u);
    line(ui, top, caption, font(ui, 10.8, false), SOFT);
    line(ui, bottom, value, font(ui, 12.8, false), TEXT);
}

/// The row of the setting just opened from the search.
const LIT_ROW: Color32 = Color32::from_rgb(78, 63, 128);

/// The same row as a dropdown, where the value cannot be changed.
pub(super) fn value(ui: &mut Ui, caption: &str, current: &str) {
    let lit = overlay::reached(ui, caption, 47.);
    let u = unit(ui.ctx());
    let (_, r) = ui.allocate_space(vec2(ui.available_width(), 47. * u));
    let fill = ROW.lerp_to_gamma(LIT_ROW, lit);
    field(ui, r, caption, current, fill, 8.5);
}

/// Returns the row, for a revert button beside it.
pub(super) fn dropdown(
    ui: &mut Ui,
    caption: &str,
    current: &str,
    contents: impl FnOnce(&mut Ui),
) -> Rect {
    let lit = overlay::reached(ui, caption, 47.);
    let u = unit(ui.ctx());
    let (_, r) = ui.allocate_space(vec2(ui.available_width(), 47. * u));
    let id = Id::new(("settings-dropdown", caption));
    let response = ui
        .interact(r, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| {
        let mut info = WidgetInfo::labeled(WidgetType::ComboBox, ui.is_enabled(), caption);
        info.current_text_value = Some(current.to_owned());
        info
    });
    let popup = id.with("popup");
    if response.clicked() {
        ui.memory_mut(|m| m.toggle_popup(popup));
    }
    let open = ui.memory(|m| m.is_popup_open(popup));
    let t = hover(ui, &response).max(if open { 1. } else { 0. });
    let fill = ROW.lerp_to_gamma(Color32::from_rgb(58, 53, 77), t);
    let fill = fill.lerp_to_gamma(LIT_ROW, lit);
    field(ui, r, caption, current, fill, 40.);
    let c = pos2(r.right() - 21. * u, r.top() + 31. * u);
    ui.painter().add(egui::Shape::line(
        [(-6., -3.), (0., 3.), (6., -3.)]
            .map(|(x, y)| c + vec2(x, y) * u)
            .to_vec(),
        Stroke::new(3. * u, TEXT),
    ));
    egui::popup_below_widget(
        ui,
        popup,
        &response,
        egui::PopupCloseBehavior::CloseOnClickOutside,
        |ui| {
            // The popup starts at the width of the row. Keep long names inside it.
            let width = ui.min_rect().width();
            ui.set_max_width(width);
            overlay::style(ui, width);
            contents(ui);
        },
    );
    r
}

pub(super) const OPTION: f32 = 27.;

/// A choice inside a dropdown, with a short note on the right. Clicking it
/// closes the list.
pub(super) fn option(ui: &mut Ui, label: &str, note: &str, active: bool, heart: bool) -> bool {
    let u = unit(ui.ctx());
    let size = vec2(ui.available_width(), OPTION * u);
    let (r, response) = ui.allocate_exact_size(size, Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::SelectableLabel, ui.is_enabled(), active, label)
    });
    let fill = if active {
        overlay::BUTTON
    } else if response.hovered() || response.has_focus() {
        CARD_HOVER
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(r, 4. * u, fill);
    let mut left = r.left() + 8. * u;
    if heart {
        draw_heart(
            ui.painter(),
            pos2(left + 6. * u, r.center().y),
            5.5 * u,
            true,
        );
        left += 18. * u;
    }
    let mut right = r.right() - 8. * u;
    if !note.is_empty() {
        let at = pos2(right, r.center().y);
        let font = font(ui, 10.5, false);
        let note = ui
            .painter()
            .text(at, egui::Align2::RIGHT_CENTER, note, font, overlay::MUTED);
        right = note.left() - 8. * u;
    }
    let text = r.with_min_x(left).with_max_x(right);
    line(ui, text, label, font(ui, 11.8, false), TEXT);
    if response.clicked() {
        ui.memory_mut(|m| m.close_popup());
    }
    response.clicked()
}

/// The arrow in the right margin, shown only beside a changed value.
pub(super) fn revert(ui: &Ui, row: Rect, label: &str) -> bool {
    let u = unit(ui.ctx());
    let r = Rect::from_min_max(row.right_top(), row.right_bottom() + vec2(17. * u, 0.));
    let response = ui
        .interact(r, Id::new(("settings-revert", label)), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(format!("Restore default for {label}"));
    let t = hover(ui, &response);
    let fill = Color32::from_rgb(35, 33, 48).lerp_to_gamma(overlay::BUTTON, t);
    let corner = (5. * u) as u8;
    ui.painter().rect_filled(
        r,
        egui::CornerRadius {
            ne: corner,
            se: corner,
            ..Default::default()
        },
        fill,
    );
    let ink = overlay::LIGHT.lerp_to_gamma(TEXT, t);
    icon_scaled(ui.painter(), r.center(), Icon::Reset, ink, 0.65 * u);
    response.clicked()
}

pub(super) fn switch(ui: &mut Ui, current: &mut bool, default: bool, label: &str, hint: &str) {
    let u = unit(ui.ctx());
    let row = egui::Frame::NONE
        .fill(ROW)
        .corner_radius(5. * u)
        .inner_margin(vec2(8.5, 3.) * u)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let response = super::toggle(ui, current, label);
            if !hint.is_empty() {
                response.on_hover_text(hint);
            }
        })
        .response
        .rect;
    if *current != default && revert(ui, row, label) {
        *current = default;
    }
}
