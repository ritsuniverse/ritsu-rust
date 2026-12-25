//! Same offline presentation as RitsuLocalBeatmapStatus without profile PP exclusions.
use egui::Color32;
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
