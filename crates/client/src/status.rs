//! Same offline presentation as RitsuLocalBeatmapStatus without profile PP exclusions.
use egui::{Align2, Color32, Painter, Pos2, Rect, vec2};
use ritsu_contracts::Catalogue;
fn original(status: Option<i32>) -> Option<&'static str> {
    Some(match status? {
        -5 => "UNRANKED",
        -4 => "MODIFIED",
        -3 => "UNKNOWN",
        -2 => "GRAVEYARD",
        -1 => "WIP",
        0 => "PENDING",
        1 => "RANKED",
        2 => "APPROVED",
        3 => "QUALIFIED",
        4 => "LOVED",
        5 => "BLACKLISTED",
        _ => return None,
    })
}
pub(super) fn label(status: Option<i32>) -> Option<&'static str> {
    match status {
        Some(-5 | -3 | 5) => Some("APPROVED"),
        other => original(other),
    }
}
pub(super) fn description(c: &Catalogue) -> String {
    format!(
        "Ritsu local · {}\nStored difficulty · {}\nStored set · {}",
        label(c.status).unwrap_or("—"),
        original(c.status).unwrap_or("—"),
        original(c.set_status).unwrap_or("—")
    )
}
/// Background and text.
pub(super) fn colors(status: Option<i32>) -> (Color32, Color32) {
    let (r, g, b) = match status {
        Some(-4) => (255, 69, 0),
        Some(-2) => return (Color32::BLACK, Color32::WHITE),
        Some(-1) => (255, 153, 102),
        Some(0) => (255, 217, 102),
        Some(3) => (102, 204, 255),
        Some(4) => (255, 102, 171),
        _ => (179, 255, 102),
    };
    (Color32::from_rgb(r, g, b), Color32::BLACK)
}
pub(super) fn badge(p: &Painter, at: Pos2, status: Option<i32>, s: f32) -> f32 {
    let Some(name) = label(status) else { return 0. };
    let (fill, ink) = colors(status);
    let width = (name.len() as f32 * 6. + 11.) * s;
    let rect = Rect::from_center_size(at + vec2(width / 2., 0.), vec2(width, 12. * s));
    p.rect_filled(rect, 6. * s, fill);
    crate::theme::text(p, rect.center(), Align2::CENTER_CENTER, name, 9.5 * s, ink);
    width + 5. * s
}
#[test]
fn offline_status_does_not_invent_missing_data() {
    assert_eq!(label(None), None);
    assert_eq!(label(Some(7)), None);
    assert_eq!(label(Some(4)), Some("LOVED"));
    for raw in [-5, -3, 5] {
        assert_eq!(label(Some(raw)), Some("APPROVED"));
        assert_ne!(original(Some(raw)), label(Some(raw)));
    }
}
