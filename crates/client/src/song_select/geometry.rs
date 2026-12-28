use egui::{Align2, Rangef, Rect, pos2, vec2};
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

/// Where the player moved a part.
pub(crate) fn placed(
    screen: Rect,
    rect: Rect,
    anchor: Align2,
    settings: &InterfaceSettings,
    slot: Slot,
) -> Rect {
    let placement = settings.placement(slot);
    let Some(alignment) = settings.alignment(slot) else {
        return transform(screen, rect, anchor, placement);
    };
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
        placement,
    )
}

/// Unit of the 4.0 screen: ten pixels at 1080p.
pub(crate) fn unit(screen: Rect) -> f32 {
    if narrow(screen) {
        (screen.width() / 96.).min(screen.height() / 140.)
    } else {
        super::topbar::unit(screen)
    }
}

/// Everything under everything, instead of two columns.
pub(crate) fn narrow(screen: Rect) -> bool {
    screen.width() < screen.height() * 1.14
}

/// The 4.0 screen, before the player moves anything.
fn modern(screen: Rect, top_height: f32, heights: Heights) -> [Rect; 8] {
    let u = unit(screen);
    let narrow = narrow(screen);
    let width = |units: f32, part: f32| {
        let part = if narrow { 1. } else { part };
        (units * u).min(screen.width() * part)
    };
    let top = screen.top() + top_height + u;
    let info = Rect::from_min_size(
        pos2(screen.left(), top),
        vec2(width(92., 0.495), heights.info * u),
    );
    let ranking = Rect::from_min_max(
        pos2(screen.left(), info.bottom() + 0.9 * u),
        pos2(
            screen.left() + width(82., 0.435),
            if narrow {
                info.bottom() + 17. * u
            } else {
                screen.bottom() - 10. * u
            },
        ),
    );
    let start = if narrow {
        ranking.bottom() + 0.9 * u
    } else {
        top
    };
    let search = Rect::from_min_size(
        pos2(screen.right() - width(86., 0.46), start),
        vec2(width(86., 0.46), (15.7 + heights.filters) * u),
    );
    let list = Rect::from_min_max(
        pos2(
            screen.right() - width(84., 0.46),
            start + (17.4 + heights.filters) * u,
        ),
        screen.max,
    );
    let footer = Rect::from_min_max(pos2(screen.left(), screen.bottom() - 6. * u), screen.max);
    let back = crate::footer::back_place(screen, u);
    let mods = module(screen, 0);
    let play = Rect::from_min_size(screen.max - vec2(25., 23.) * u, vec2(31., 31.) * u);
    [search, list, info, ranking, mods, footer, back, play]
}

/// Room for the scroll bar of the list: the longest piece of its right side
/// that no part covers, wherever the player put them. `wide` is the bar's.
pub(super) fn bar_room(list: Rect, wide: f32, over: impl IntoIterator<Item = Rect>) -> Rangef {
    let side = list.with_min_x(list.right() - wide);
    over.into_iter()
        .filter(|part| part.left() < side.right() && part.right() > side.left())
        .fold(list.y_range(), |room, part| {
            let above = Rangef::new(room.min, room.max.min(part.top()));
            let below = Rangef::new(room.min.max(part.bottom()), room.max);
            if above.span() >= below.span() {
                above
            } else {
                below
            }
        })
}

/// Buttons on the right of Back, up to the logo.
pub(super) fn module(screen: Rect, index: usize) -> Rect {
    crate::footer::place(screen, unit(screen), index, 6)
}

/// What opens and closes in the 4.0 screen, in units.
#[derive(Clone, Copy)]
pub(crate) struct Heights {
    pub info: f32,
    /// Added under the filters.
    pub filters: f32,
}

// Rendering, input and the editor preview all use these frames. Hidden slots
// retain their geometry so restoring them doesn't displace their neighbours.
pub(crate) fn frames(
    screen: Rect,
    top_height: f32,
    settings: &InterfaceSettings,
    heights: Heights,
) -> [(Slot, Rect); 8] {
    if settings.preset() == Preset::Stable {
        return place(screen, classic(screen, top_height), settings);
    }
    place(screen, modern(screen, top_height, heights), settings)
}

fn classic(screen: Rect, top_height: f32) -> [Rect; 8] {
    let screen = canvas(screen, Preset::Stable);
    let narrow = narrow(screen);
    let (width, height) = if narrow { (650., 900.) } else { (1366., 768.) };
    let s = (screen.width() / width).min(screen.height() / height);
    let top = screen.top() + top_height + 2. * s;
    let f = if narrow { s * 0.72 } else { s };
    let bottom = screen.bottom() - 76. * f;
    let list_width = 640. * s;
    let info_height = 100. * s;
    let start = top + if narrow { info_height + 78. * s } else { 0. };
    let search = Rect::from_min_size(
        pos2(screen.right() - list_width, start),
        // LegacyListTop is 108 units below the toolbar, including the 2-unit inset.
        vec2(
            list_width,
            if !narrow {
                106. * s
            } else {
                115. * list_width / 605.
            },
        ),
    );
    let list = Rect::from_min_max(search.left_bottom(), pos2(screen.right(), bottom));
    let info = Rect::from_min_size(
        pos2(screen.left() + 5. * s, top),
        vec2(640. * s, info_height),
    );
    let rank_top = info.bottom() + if narrow { 4. } else { 17. } * s;
    let rank_width = if !narrow { 410. } else { 625. } * s;
    let rank_height = if narrow {
        68. * s
    } else {
        // Personal Best follows the footer, including on 4:3 and 16:10.
        bottom - rank_top - 35. * s
    };
    let ranking = Rect::from_min_size(
        pos2(screen.left() + 2. * s, rank_top),
        vec2(rank_width, rank_height),
    );
    let footer = Rect::from_min_max(pos2(screen.left(), bottom), screen.max);
    let back = Rect::from_min_size(footer.min + vec2(14., 16.) * f, vec2(155., 44.) * f);
    let mods = if !narrow {
        stable_button(screen, footer, s, 0)
    } else {
        Rect::from_min_size(footer.min + vec2(186., 10.) * f, vec2(108., 56.) * f)
    };
    let play = Rect::from_min_size(screen.max - vec2(142., 142.) * f, vec2(136., 136.) * f);
    [search, list, info, ranking, mods, footer, back, play]
}

fn place(screen: Rect, areas: [Rect; 8], settings: &InterfaceSettings) -> [(Slot, Rect); 8] {
    let screen = canvas(screen, settings.preset());
    let [search, list, info, ranking, mods, footer, back, play] = areas;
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
    .map(|(slot, rect, anchor)| (slot, placed(screen, rect, anchor, settings, slot)))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn info(info: f32) -> Heights {
        Heights { info, filters: 0. }
    }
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
            let slots = frames(outer, 0., &settings, info(39.));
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
        let slots = frames(screen, 0., &settings, info(39.));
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
                ] = frames(screen, 4. * unit(screen), &settings, info(28.7));
                for rect in [search, list, info, ranking, mods, footer, back] {
                    assert!(
                        rect.is_positive() && screen.expand(0.01).contains_rect(rect),
                        "{preset:?} {size:?} {rect:?}"
                    );
                }
                assert!(screen.contains(play.center()));
                assert!(info.bottom() <= ranking.top());
                assert!(search.bottom() <= list.top());
                // The 4.0 list goes on behind the footer.
                assert!(preset == Preset::Lazer || list.bottom() <= footer.top());
                assert!(!info.intersects(search) && !ranking.intersects(list));
                assert!(!mods.intersects(back) && !ranking.intersects(mods));
                assert!(list.height() > search.height());
            }
        }
    }

    #[test]
    fn full_hd_matches_the_approved_measures() {
        let screen = Rect::from_min_size(pos2(0., 0.), vec2(1920., 1080.));
        let settings = InterfaceSettings::default();
        let slots = frames(screen, 40., &settings, info(38.95));
        let want = [
            (Slot::Info, [0., 50., 920., 389.5]),
            (Slot::Ranking, [0., 448.5, 820., 531.5]),
            (Slot::Search, [1060., 50., 860., 157.]),
            (Slot::List, [1080., 224., 840., 856.]),
            (Slot::Back, [20., 1004., 260., 66.]),
            (Slot::Mods, [312., 996., 146., 84.]),
            (Slot::Play, [1670., 850., 310., 310.]),
        ];
        for (slot, [x, y, w, h]) in want {
            let rect = slots.iter().find(|s| s.0 == slot).unwrap().1;
            let want = Rect::from_min_size(pos2(x, y), vec2(w, h));
            assert!((rect.min - want.min).length() < 1., "{slot:?} {rect:?}");
            assert!((rect.size() - want.size()).length() < 1., "{slot:?}");
        }
        assert!((module(screen, 5).left() - 1082.).abs() < 1.);
    }

    #[test]
    fn the_list_makes_room_for_the_advanced_filters() {
        let settings = InterfaceSettings::default();
        for size in [vec2(1920., 1080.), vec2(1024., 768.), vec2(700., 900.)] {
            let screen = Rect::from_min_size(pos2(0., 0.), size);
            let at = |filters| {
                let heights = Heights { info: 28., filters };
                frames(screen, 40., &settings, heights)
            };
            let (closed, open) = (at(0.), at(8.2));
            let room = 8.2 * unit(screen);
            assert!((open[0].1.height() - closed[0].1.height() - room).abs() < 0.01);
            assert!((open[1].1.top() - closed[1].1.top() - room).abs() < 0.01);
            assert_eq!(open[1].1.bottom(), closed[1].1.bottom());
            assert_eq!(open[2..], closed[2..]);
        }
    }

    #[test]
    fn every_screen_has_the_same_buttons_at_the_bottom() {
        for size in [vec2(1920., 1080.), vec2(1024., 768.)] {
            let screen = Rect::from_min_size(pos2(0., 0.), size);
            let u = crate::topbar::unit(screen);
            assert_eq!(
                crate::footer::back_place(screen, u),
                modern(screen, 0., info(28.))[6]
            );
            // Library has three, Song Select six, the results up to eight.
            for (at, count) in [(0, 1), (2, 3), (5, 6)] {
                let other = crate::footer::place(screen, u, at, count);
                assert_eq!(other, module(screen, at), "{size}");
            }
            let last = crate::footer::place(screen, u, 7, 8);
            assert!(last.right() <= screen.right());
        }
    }

    #[test]
    fn nothing_covers_the_scroll_bar_wherever_the_logo_is() {
        for name in ["Ritsu", "Stable"] {
            let mut settings = InterfaceSettings::default();
            settings.select(name);
            for size in [vec2(1920., 1080.), vec2(1280., 960.), vec2(800., 1200.)] {
                let screen = Rect::from_min_size(pos2(0., 0.), size);
                let areas = frames(screen, 40., &settings, info(28.));
                let [list, footer, play] = [1, 5, 7].map(|i| areas[i].1);
                let room = bar_room(list, 0.025 * list.width(), [footer, play]);
                assert_eq!(room.min, list.top());
                assert_eq!(room.max, play.top().min(footer.top()).min(list.bottom()));
                assert_eq!(bar_room(list, 0.025 * list.width(), []), list.y_range());
                for step in 0..=20 {
                    let y = screen.top() + size.y * step as f32 / 20.;
                    let play = Rect::from_center_size(pos2(play.center().x, y), play.size());
                    let room = bar_room(list, 0.025 * list.width(), [footer, play]);
                    assert!(room.max <= play.top() || room.min >= play.bottom());
                    assert!(room.max <= footer.top());
                    assert!(room.span() > list.height() * 0.2, "{name} {size} {step}");
                }
                // Away from the bar, the logo takes nothing.
                let aside = play.translate(vec2(-play.width() * 2., 0.));
                assert_eq!(
                    bar_room(list, 0.025 * list.width(), [aside]),
                    list.y_range()
                );
            }
        }
    }

    #[test]
    fn footer_buttons_stop_before_the_logo() {
        for size in [vec2(1920., 1080.), vec2(1024., 768.), vec2(420., 720.)] {
            let screen = Rect::from_min_size(pos2(0., 0.), size);
            let play = modern(screen, 0., info(28.))[7];
            assert!(module(screen, 5).right() <= play.left() + 1.5 * unit(screen));
            assert!(module(screen, 0).left() > modern(screen, 0., info(28.))[6].right());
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
            let rect = frames(screen, 0., &settings, info(39.))[1].1;
            assert!((rect.max - screen.center() - vec2(20., -10.) * unit).length() < 0.001);
        }
    }

    #[test]
    fn copies_keep_right_anchor_and_apply_offsets_once_at_preview_scale() {
        let screen = Rect::from_min_size(pos2(31., 14.), vec2(683., 384.));
        let mut settings = InterfaceSettings::default();
        assert!(settings.select("Stable"));
        let original = frames(screen, 0., &settings, info(39.));
        assert_eq!(original[1].1.left(), 394.);
        assert_eq!(original[2].1.size(), vec2(320., 50.));
        assert_eq!(original[3].1.width(), 205.);
        assert!(settings.create("Test"));
        assert!(settings.set_placement(
            Slot::List,
            Placement {
                scale: 0.75,
                offset: [-100., 20.],
                visible: false,
                ..Default::default()
            }
        ));
        let changed = frames(screen, 0., &settings, info(39.));
        for ((slot, before), (_, after)) in original.into_iter().zip(changed) {
            if slot == Slot::List {
                assert_eq!(after.right_top(), before.right_top() + vec2(-50., 10.));
                assert!((after.size() - before.size() * 0.75).length() < 0.001);
            } else {
                assert_eq!(before, after);
            }
        }
        assert!(settings.select("Stable"));
        assert_eq!(frames(screen, 0., &settings, info(39.)), original);
    }
}
