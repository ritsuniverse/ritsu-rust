use egui::{Align2, Rect, pos2, vec2};
use ritsu_contracts::interface::{InterfaceSettings, Placement, Preset, Slot};

// Shared by the composite selection-mode image and its three buttons.
// LegacyFooter.cs uses a 1.6 display factor for the original artwork.
pub(crate) fn mode_x(screen: Rect, unit: f32) -> f32 {
    if screen.width() / unit > 1024.5 {
        224.
    } else {
        192.
    }
}

pub(super) fn stable_button(screen: Rect, footer: Rect, unit: f32, i: usize) -> Rect {
    let pitch = 48. * 1.6;
    let x = mode_x(screen, unit) + 57.6 * 1.6 + i as f32 * pitch;
    let s = footer.height() / 76.;
    Rect::from_min_size(
        footer.left_bottom() + vec2(x, -66.) * s,
        vec2(pitch, 56.) * s,
    )
}

/// Keep the skin's 1366-wide artwork, editor preview and pointer targets in
/// the same space on wide screens. Extra height belongs to the carousel.
pub(super) fn canvas(screen: Rect, preset: Preset) -> Rect {
    if preset == Preset::Stable && screen.width() > screen.height() * (1366. / 768.) {
        Rect::from_center_size(
            screen.center(),
            vec2(screen.height() * (1366. / 768.), screen.height()),
        )
    } else {
        screen
    }
}

/// Legends printed directly into the footer. Coordinates relative to the mode
/// texture, in the same 768-unit frame as its play and profile graphics.
pub(super) fn shortcut_area(cmd: super::shortcuts::Command, two_rows: bool) -> Option<[f32; 4]> {
    use super::shortcuts::Command::*;
    Some(match (two_rows, cmd) {
        (true, RefreshMaps) => [705., 692., 114., 31.],
        (true, Settings) => [819., 692., 116., 31.],
        (true, PreviousRandom) => [730., 723., 119., 31.],
        (true, LimitFrames) => [849., 723., 112., 31.],
        (true, ChatInfo) => [961., 701., 110., 32.],
        (false, RefreshMaps) => [720., 710., 79., 36.],
        (false, LimitFrames) => [799., 710., 111., 36.],
        (false, ChatInfo) => [910., 710., 60., 36.],
        _ => return None,
    })
}

fn transform(screen: Rect, rect: Rect, anchor: Align2, placement: Placement) -> Rect {
    let unit = (screen.width() / 1366.).min(screen.height() / 768.);
    let delta = egui::Vec2::from(placement.offset) * unit;
    if placement.scale == 1. && delta == egui::Vec2::ZERO {
        return rect;
    }
    let origin = anchor.pos_in_rect(&rect) + delta;
    anchor.anchor_size(origin, rect.size() * placement.scale)
}

// Rendering, input and the editor preview all use these frames. Hidden slots
// retain their geometry so restoring them doesn't displace their neighbours.
pub(crate) fn frames(
    screen: Rect,
    top_height: f32,
    settings: &InterfaceSettings,
) -> [(Slot, Rect); 8] {
    let screen = canvas(screen, settings.preset());
    let narrow = screen.width() < screen.height() * 1.14;
    let stable = settings.preset() == Preset::Stable;
    let (width, height) = match (stable, narrow) {
        (true, false) => (1366., 768.),
        (false, false) => (1280., 720.),
        (_, true) => (650., 900.),
    };
    let s = (screen.width() / width).min(screen.height() / height);
    let top = screen.top() + top_height + 2. * s;
    let f = if narrow { s * 0.72 } else { s };
    let bottom = screen.bottom() - if stable { 76. } else { 56. } * f;
    let list_width = if stable { 640. } else { 605. } * s;
    let info_height = if stable { 100. } else { 178. } * s;
    let start = top + if narrow { info_height + 78. * s } else { 0. };
    let search = Rect::from_min_size(
        pos2(screen.right() - list_width, start),
        // LegacyListTop is 108 units below the toolbar, including the 2-unit inset.
        vec2(
            list_width,
            if stable && !narrow {
                106. * s
            } else {
                115. * list_width / 605.
            },
        ),
    );
    let list = Rect::from_min_max(search.left_bottom(), pos2(screen.right(), bottom));
    let info = Rect::from_min_size(
        pos2(screen.left() + if stable { 5. * s } else { 0. }, top),
        vec2(if stable { 640. } else { 625. } * s, info_height),
    );
    let rank_top = info.bottom() + if stable && !narrow { 17. } else { 4. } * s;
    let rank_width = if stable && !narrow { 410. } else { 625. } * s;
    let rank_height = if narrow {
        68. * s
    } else if stable {
        // Personal Best follows the footer, including on 4:3 and 16:10.
        bottom - rank_top - 35. * s
    } else {
        (bottom - rank_top - 4. * s).min(530. * s)
    };
    let ranking = Rect::from_min_size(
        pos2(screen.left() + 2. * s, rank_top),
        vec2(rank_width, rank_height),
    );
    let footer = Rect::from_min_max(pos2(screen.left(), bottom), screen.max);
    let back = Rect::from_min_size(
        footer.min + vec2(14., if stable { 16. } else { 6. }) * f,
        vec2(if stable { 155. } else { 218. }, 44.) * f,
    );
    let mods = if stable && !narrow {
        stable_button(screen, footer, s, 0)
    } else {
        Rect::from_min_size(
            footer.min
                + vec2(
                    if stable { 186. } else { 268. },
                    if stable { 10. } else { 0. },
                ) * f,
            vec2(108., 56.) * f,
        )
    };
    let play = if stable {
        Rect::from_min_size(screen.max - vec2(142., 142.) * f, vec2(136., 136.) * f)
    } else {
        Rect::from_center_size(screen.max - vec2(67., 31.) * f, vec2(180., 180.) * f)
    };
    [
        (Slot::Search, search, Align2::RIGHT_TOP),
        (Slot::List, list, Align2::RIGHT_TOP),
        (Slot::Info, info, Align2::LEFT_TOP),
        (Slot::Ranking, ranking, Align2::LEFT_TOP),
        (Slot::Mods, mods, Align2::LEFT_BOTTOM),
        (Slot::Footer, footer, Align2::LEFT_BOTTOM),
        (Slot::Back, back, Align2::LEFT_BOTTOM),
        (Slot::Play, play, Align2::RIGHT_BOTTOM),
    ]
    .map(|(slot, rect, anchor)| {
        (
            slot,
            if let Some(alignment) = settings.alignment(slot) {
                let grid = |index: u8| {
                    let axis = [egui::Align::Min, egui::Align::Center, egui::Align::Max];
                    Align2([axis[index as usize % 3], axis[index as usize / 3]])
                };
                let point = grid(alignment.anchor).pos_in_rect(&screen);
                let origin = grid(alignment.origin);
                transform(
                    screen,
                    origin.anchor_size(point, rect.size()),
                    origin,
                    settings.placement(slot),
                )
            } else {
                transform(screen, rect, anchor, settings.placement(slot))
            },
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_header_and_footer_share_the_same_canvas_at_every_aspect() {
        let mut settings = InterfaceSettings::default();
        settings.select("Stable");
        for size in [
            vec2(1280., 800.),
            vec2(1024., 768.),
            vec2(1600., 720.),
            vec2(1920., 1080.),
        ] {
            let outer = Rect::from_min_size(pos2(19., 41.), size);
            let area = canvas(outer, Preset::Stable);
            let s = area.width() / 1366.;
            let slots = frames(outer, 0., &settings);
            let search = slots[0].1;
            let footer = slots[5].1;
            assert!(search.contains(area.min + vec2(1230., 95.) * s));
            assert!((slots[1].1.top() - area.top() - 108. * s).abs() < 0.001);
            assert!(
                slots[4]
                    .1
                    .contains(area.left_bottom() + vec2(354., -37.) * s)
            );
            assert!((search.left() - area.left() - 726. * s).abs() < 0.001);
            assert!((footer.bottom() - outer.bottom()).abs() < 0.001);
            assert!((footer.top() - slots[3].1.bottom() - 35. * s).abs() < 0.001);
            assert_eq!(canvas(outer, Preset::Lazer), outer);
        }
    }

    #[test]
    fn composite_buttons_share_the_artwork_origin() {
        let screen = Rect::from_min_size(pos2(0., 0.), vec2(1366., 768.));
        let mut settings = InterfaceSettings::default();
        settings.select("Stable");
        let slots = frames(screen, 0., &settings);
        let footer = slots[5].1;
        for (i, x) in [316.16, 392.96, 469.76].into_iter().enumerate() {
            let button = stable_button(screen, footer, 1., i);
            assert!((button.left() - x).abs() < 0.01);
            assert!(footer.contains_rect(button));
            if i == 0 {
                assert_eq!(button, slots[4].1);
            }
        }
    }

    #[test]
    fn builtins_leave_space_for_filters_and_rows_at_each_aspect_ratio() {
        let mut settings = InterfaceSettings::default();
        for preset in [Preset::Lazer, Preset::Stable] {
            assert!(settings.select(preset.label()));
            for size in [
                vec2(1366., 768.),
                vec2(1024., 768.),
                vec2(2520., 1080.),
                vec2(420., 720.),
                vec2(800., 700.),
            ] {
                let screen = Rect::from_min_size(pos2(40., 32.), size);
                let [
                    (_, search),
                    (_, list),
                    (_, info),
                    (_, ranking),
                    (_, mods),
                    (_, footer),
                    (_, back),
                    (_, play),
                ] = frames(screen, 38. * (size.y / 720.).min(size.x / 580.), &settings);
                for rect in [search, list, info, ranking, mods, footer, back] {
                    assert!(
                        rect.is_positive() && screen.expand(0.01).contains_rect(rect),
                        "{preset:?} {size:?} {rect:?}"
                    );
                }
                assert!(screen.contains(play.center()));
                assert!(info.bottom() <= ranking.top());
                assert!(search.bottom() <= list.top() && list.bottom() <= footer.top());
                assert!(!info.intersects(search) && !ranking.intersects(list));
                assert!(!mods.intersects(back) && !ranking.intersects(mods));
                assert!(list.height() > search.height());
            }
        }
    }

    #[test]
    fn custom_origin_scales_around_screen_anchor() {
        let mut settings = InterfaceSettings::default();
        settings.make_editable();
        settings.set_alignment(
            Slot::List,
            Some(ritsu_contracts::interface::Alignment {
                anchor: 4,
                origin: 8,
            }),
        );
        settings.set_placement(
            Slot::List,
            Placement {
                scale: 0.6,
                offset: [20., -10.],
                ..Default::default()
            },
        );
        for size in [vec2(1366., 768.), vec2(900., 1300.)] {
            let screen = Rect::from_min_size(pos2(31., 14.), size);
            let unit = (size.x / 1366.).min(size.y / 768.);
            let rect = frames(screen, 0., &settings)[1].1;
            assert!((rect.max - screen.center() - vec2(20., -10.) * unit).length() < 0.001);
        }
    }

    #[test]
    fn copies_keep_right_anchor_and_apply_offsets_once_at_preview_scale() {
        let screen = Rect::from_min_size(pos2(31., 14.), vec2(683., 384.));
        let mut settings = InterfaceSettings::default();
        assert!(settings.select("Stable"));
        let original = frames(screen, 0., &settings);
        assert_eq!(original[1].1.left(), 394.);
        assert_eq!(original[2].1.size(), vec2(320., 50.));
        assert_eq!(original[3].1.width(), 205.);
        assert!(settings.create("Test"));
        assert!(settings.set_placement(
            Slot::List,
            Placement {
                scale: 0.75,
                offset: [-100., 20.],
                visible: false
            }
        ));
        let changed = frames(screen, 0., &settings);
        for ((slot, before), (_, after)) in original.into_iter().zip(changed) {
            if slot == Slot::List {
                assert_eq!(after.right_top(), before.right_top() + vec2(-50., 10.));
                assert!((after.size() - before.size() * 0.75).length() < 0.001);
            } else {
                assert_eq!(before, after);
            }
        }
        assert!(settings.select("Stable"));
        assert_eq!(frames(screen, 0., &settings), original);
    }
}
