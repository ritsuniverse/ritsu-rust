//! The pen area: a drawing to drag, then its numbers.
use super::Host;
use crate::theme::*;
use egui::{Align2, Color32, CursorIcon, Id, Rect, Sense, Ui, vec2};
use ritsu_contracts::TabletSettings;
use ritsu_framework::ui::{Label, Panel, Region};
use ritsu_lang::{fill, tr};

/// Of a pen display or a common tablet, until a pen says its own.
const RATIO: f32 = 1.6;
const WIDTH: f32 = 34.;
const SURFACE_INK: Color32 = Color32::from_rgb(15, 14, 22);

pub(super) fn on(host: &Host) -> bool {
    cfg!(windows) && host.now.tablet.enabled
}

pub(super) fn state(_: &Host) -> String {
    if !cfg!(windows) {
        return tr("set.tablet_state.windows").into();
    }
    match ritsu_framework::tablet_status() {
        Some((_, Some(pressure))) => {
            let pressure = format!("{pressure:.1}");
            fill("set.tablet_state.pressure", &[("n", &pressure)])
        }
        Some((_, None)) => tr("set.tablet_state.contact").into(),
        None => tr("set.tablet_state.none").into(),
    }
}

pub(super) fn resize(t: &mut TabletSettings, axis: usize, value: f32) {
    if t.lock_ratio {
        let factor = (value / t.size[axis]).clamp(
            1. / t.size[0].min(t.size[1]),
            100. / t.size[0].max(t.size[1]),
        );
        t.size = t.size.map(|v| (v * factor).clamp(1., 100.));
    } else {
        t.size[axis] = value;
    }
}

pub(super) fn fit(t: &mut TabletSettings, ratio: f32) {
    t.size = [
        (100. * ratio).clamp(1., 100.),
        (100. / ratio).clamp(1., 100.),
    ];
    t.centre = [50.; 2];
}
pub(super) fn full(host: &mut Host) {
    let t = &mut host.now.tablet;
    fit(t, 1.);
    t.rotation = 0;
}
pub(super) fn match_game(host: &mut Host) {
    let ratio = ritsu_framework::tablet_status().map_or(RATIO, |(ratio, _)| ratio);
    let window = host.ctx.screen_rect().aspect_ratio();
    fit(&mut host.now.tablet, window / ratio);
}

fn ratio() -> f32 {
    let known = ritsu_framework::tablet_status().map(|(ratio, _)| ratio);
    known.filter(|r| (0.3..5.).contains(r)).unwrap_or(RATIO)
}
pub(super) fn height(_: &Host, width: f32) -> f32 {
    WIDTH.min(width) / ratio()
}

/// The whole surface, with the part in use. Dragging moves its centre.
pub(super) fn area(host: &mut Host, ui: &mut Ui, rect: Rect, u: f32) {
    let size = vec2(rect.height() * ratio(), rect.height());
    let whole = Rect::from_center_size(rect.center(), size);
    let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(whole));
    Panel::new(SURFACE_INK)
        .rounded(0.8 * u)
        .border(0.15 * u, CONTROL)
        .paint(ui.painter(), Region::new(whole));
    let hit = ui
        .interact(whole, Id::new("set-tablet"), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::Grab);
    let t = &mut host.now.tablet;
    if hit.dragged() {
        let by = hit.drag_delta() / whole.size() * 100.;
        t.centre = [
            (t.centre[0] + by.x).clamp(0., 100.),
            (t.centre[1] + by.y).clamp(0., 100.),
        ];
    }
    let part = vec2(t.size[0], t.size[1]) / 100. * whole.size();
    let middle = whole.min + vec2(t.centre[0], t.centre[1]) / 100. * whole.size();
    let turn = egui::emath::Rot2::from_angle(f32::from(t.rotation).to_radians());
    let corners = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
        .map(|(x, y)| middle + turn * (vec2(x, y) * part))
        .to_vec();
    let light = if hit.hovered() || hit.dragged() {
        72
    } else {
        51
    };
    let fill = LILAC.gamma_multiply_u8(light);
    let line = egui::Stroke::new(0.2 * u, LILAC);
    p.add(egui::Shape::convex_polygon(corners, fill, line));
    let text = format!(
        "{:.0} × {:.0} % · {:.2}",
        t.size[0],
        t.size[1],
        ratio() * t.size[0] / t.size[1].max(1.)
    );
    let label = Label::new(1.4 * u, TEXT).bold().tabular();
    label.paint(&p, Region::new(whole), Align2::CENTER_CENTER, &text);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tablet_locked_resizing_respects_both_limits() {
        let mut t = TabletSettings {
            lock_ratio: true,
            ..Default::default()
        };
        fit(&mut t, 2.);
        assert_eq!(t.size, [100., 50.]);
        resize(&mut t, 1, 80.);
        assert_eq!(t.size, [100., 50.]);
        resize(&mut t, 0, 1.);
        assert_eq!(t.size, [2., 1.]);
        assert!(t.valid());
        t.size[1] = 0.;
        assert!(!t.valid());
    }
}
