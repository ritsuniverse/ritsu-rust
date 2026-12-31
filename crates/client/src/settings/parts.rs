//! The parts of the screens, for what edits them: their names, the settings
//! that change them, and how the hand moves them.
use super::{
    Host, Seen,
    tree::{self, Item},
};
use egui::{Align2, Pos2, Rect, Vec2, vec2};
use ritsu_contracts::{
    interface::{Alignment, InterfaceSettings, Page, Placement, Slot},
    run::{Element, Hud},
};
use ritsu_lang::tr;

type Key = &'static str;

pub(crate) fn name(slot: Slot) -> &'static str {
    use Slot::*;
    tr(match slot {
        Search => "part.search",
        List => "part.list",
        Info => "part.info",
        Ranking => "part.ranking",
        Mods => "part.mods",
        Footer => "part.footer",
        Back => "part.back",
        TopBar => "part.top_bar",
        Play => "part.play",
        ModList => "part.mod_list",
        ModEffects => "part.mod_effects",
        LaunchMap => "part.launch_map",
        LaunchGoal => "part.launch_goal",
        LaunchQuick => "part.launch_quick",
        Hud(_, element) => return self::element(element),
        ResultHeader => "part.result_header",
        ResultPlayer => "part.result_player",
        ResultScore => "part.result_score",
        ResultCompare => "part.result_compare",
        ResultPerformance => "part.result_performance",
        ResultJudged => "part.result_judged",
        ResultAccuracy => "part.result_accuracy",
        ResultPlace => "part.result_place",
        ResultTimeline => "part.result_timeline",
        ProfileHead => "part.profile_head",
        ProfileNumbers => "part.profile_numbers",
        ProfileGrades => "part.profile_grades",
        ProfileSections => "part.profile_sections",
        HomeMenu => "part.home_menu",
        HomeLast => "part.home_last",
        HomeQueue => "part.home_queue",
        HomeSong => "part.home_song",
        HomeTip => "part.home_tip",
    })
}
fn element(element: Element) -> &'static str {
    use Element::*;
    tr(match element {
        Score => "part.hud.score",
        Accuracy => "part.hud.accuracy",
        Combo => "part.hud.combo",
        Health => "part.hud.health",
        Progress => "part.hud.progress",
        Board => "part.hud.board",
        Timing => "part.hud.timing",
        Mods => "part.hud.mods",
        Keys => "part.hud.keys",
        Pp => "part.hud.pp",
        PpTable => "part.hud.pp_table",
        Grade => "part.hud.grade",
        UnstableRate => "part.hud.unstable_rate",
        Judgements => "part.hud.judgements",
        Stars => "part.hud.stars",
        Bpm => "part.hud.bpm",
        Clicks => "part.hud.clicks",
        Pace => "part.hud.pace",
    })
}

impl Seen {
    pub(super) fn title(self) -> &'static str {
        tr(match self {
            Self::Home => "edit.screen.home",
            Self::Select => "edit.screen.select",
            Self::Mods => "edit.screen.mods",
            Self::Library => "edit.screen.library",
            Self::Get => "edit.screen.get",
            Self::Profile => "edit.screen.profile",
            Self::Launch => "edit.screen.launch",
            Self::Play => "edit.screen.play",
            Self::Pause => "edit.screen.pause",
            Self::Results => "edit.screen.results",
        })
    }
    /// Absent where nothing moves.
    pub(super) fn page(self) -> Option<Page> {
        Some(match self {
            Self::Select => Page::Select,
            Self::Mods => Page::Mods,
            Self::Launch => Page::Launch,
            Self::Play => Page::Play,
            Self::Results => Page::Results,
            Self::Profile => Page::Profile,
            Self::Home => Page::Home,
            Self::Library | Self::Get | Self::Pause => return None,
        })
    }
    /// The settings that change it.
    fn keys(self) -> &'static [Key] {
        match self {
            Self::Home => &["menu_buttons", "menu_motion", "tips", "toolbar", "parallax"],
            Self::Select => &[
                "panels",
                "stats",
                "changes",
                "best",
                "titles",
                "mod_badges",
                "converted",
                "expand",
                "select_blur",
            ],
            Self::Mods => &[
                "mod_list",
                "mod_badges",
                "mod_keys",
                "mod_search",
                "mod_effects",
            ],
            Self::Library => &["list_rows", "list_spread", "list_grouped", "list_details"],
            Self::Get => &["list_catalogue", "list_details"],
            Self::Profile => &[
                "profile_layout",
                "profile_first",
                "profile_showcase",
                "profile_grades",
                "profile_rows",
                "profile_coloured",
                "profile_scores",
                "profile_mastery",
                "profile_history",
                "profile_changes",
                "profile_goals",
                "profile_ranking",
            ],
            Self::Launch => &["loading", "before", "quick_edge", "start_key"],
            Self::Play => &[
                "skin_hud",
                "hud_layout",
                "hud_rests",
                "board",
                "overtake",
                "pace",
                "hud_score",
                "hud_accuracy",
                "hud_combo",
                "hud_health",
                "hud_progression",
                "hud_timing",
                "hud_keys",
                "hud_mods",
                "hud_pp",
                "hud_pp_table",
                "hud_grade",
                "hud_ur",
                "hud_judgements",
                "hud_stars",
                "hud_bpm",
                "hud_clicks",
            ],
            Self::Pause => &["pause_details", "pace", "resume"],
            Self::Results => &["results_layout", "against", "under", "next_up"],
        }
    }
}

/// The settings that change one part.
fn keys(slot: Slot) -> &'static [Key] {
    match slot {
        Slot::List => &["panels", "titles", "best", "expand", "converted"],
        Slot::Info => &["stats", "changes"],
        Slot::Mods => &["mod_badges"],
        Slot::TopBar => &["toolbar", "clock"],
        Slot::ModList => &["mod_list", "mod_badges", "mod_keys", "mod_search"],
        Slot::ModEffects => &["mod_effects"],
        Slot::LaunchMap => &["loading"],
        Slot::LaunchGoal => &["before"],
        Slot::LaunchQuick => &["quick_edge"],
        Slot::Hud(_, Element::Board) => &["board", "overtake"],
        Slot::Hud(_, Element::Pace) => &["pace"],
        Slot::ResultCompare => &["against"],
        Slot::ResultTimeline => &["under"],
        Slot::HomeMenu => &["menu_buttons", "menu_motion", "parallax"],
        Slot::HomeTip => &["tips"],
        Slot::ProfileHead => &["profile_coloured"],
        Slot::ProfileNumbers => &["profile_first"],
        Slot::ProfileGrades => &["profile_showcase", "profile_grades"],
        Slot::ProfileSections => &[
            "profile_rows",
            "profile_scores",
            "profile_mastery",
            "profile_history",
            "profile_changes",
            "profile_goals",
            "profile_ranking",
        ],
        _ => &[],
    }
}

/// Of one part, or of the whole screen.
pub(super) fn options(host: &Host, on: Seen, slot: Option<Slot>) -> Vec<&'static Item> {
    let keys = slot.map_or_else(|| on.keys(), keys);
    let find = |key: &Key| {
        tree::items()
            .map(|(_, _, item)| item)
            .find(|i| i.key == *key)
    };
    let known = keys.iter().filter_map(find);
    known
        .filter(|item| (item.there)(host) && item.applies(host))
        .collect()
}

/// The layout of the HUD that the player sees.
pub(super) fn layout(host: &Host) -> Hud {
    host.now.play.layout(!host.skin.is_empty())
}
/// Whether the part is in the set as it is arranged now.
pub(super) fn here(host: &Host, on: Seen, slot: Slot) -> bool {
    let hud = layout(host);
    on.page() == Some(slot.page()) && !matches!(slot, Slot::Hud(of, _) if of != hud)
}

pub(super) fn hide(host: &mut Host, slot: Slot) {
    show(host, slot, false);
}
/// The elements of the HUD have a setting of their own.
pub(super) fn show(host: &mut Host, slot: Slot, shown: bool) {
    if let Slot::Hud(layout, element) = slot {
        host.now.show_in_hud(layout, element, shown);
        if !shown {
            return;
        }
    }
    change(&mut host.now.interface, slot, |place| place.visible = shown);
}
pub(super) fn shows(host: &Host, slot: Slot) -> bool {
    let kept = match slot {
        Slot::Hud(layout, element) => host.now.hud_shows(layout, element),
        _ => true,
    };
    kept && host.now.interface.placement(slot).visible
}

/// A protected set is copied by the first change. The HUD belongs to the skin.
pub(super) fn change(sets: &mut InterfaceSettings, slot: Slot, edit: impl FnOnce(&mut Placement)) {
    let mut place = sets.placement(slot);
    let before = place;
    edit(&mut place);
    place.scale = place
        .scale
        .clamp(*Placement::SCALES.start(), *Placement::SCALES.end());
    place.offset = place.offset.map(|v| v.clamp(-3000., 3000.));
    place.opacity = place.opacity.clamp(0., 1.);
    if place != before {
        sets.make_part_editable(slot);
        sets.set_placement(slot, place);
    }
}

pub(super) fn reset(host: &mut Host, on: Seen, slot: Slot) {
    let sets = &mut host.now.interface;
    if matches!(slot, Slot::Hud(..)) && sets.placement(slot) != Placement::default() {
        sets.make_part_editable(slot);
    }
    sets.reset_component(slot);
    if let Slot::Hud(layout, element) = slot {
        let usual = host.usual.hud_shows(layout, element);
        host.now.show_in_hud(layout, element, usual);
    }
    for item in options(host, on, Some(slot)) {
        item.restore(host);
    }
}
/// The whole screen as it was at first.
pub(super) fn reset_all(host: &mut Host, on: Seen) {
    if on == Seen::Play && host.now.skin_hud().is_some() {
        // The skin follows the player again.
        return host.now.set_skin_hud(None);
    }
    if let Some(page) = on.page() {
        let hud = layout(host);
        let same = |slot: Slot| match slot {
            Slot::Hud(layout, _) => layout == hud,
            _ => true,
        };
        host.now
            .interface
            .reset_page(|slot| slot.page() == page && same(slot));
        if page == Page::Play {
            host.now.play.usual_elements(hud);
        }
    }
    for item in options(host, on, None) {
        // The layout of the HUD is not a part of what it shows.
        if !matches!(item.key, "hud_layout" | "skin_hud") {
            item.restore(host);
        }
    }
}

/// Points of the window for one unit of a placement.
pub(super) fn unit(screen: Rect) -> f32 {
    (screen.width() / 1366.)
        .min(screen.height() / 768.)
        .max(0.001)
}
/// The place in the middle, or one of the eight around it.
pub(super) fn grid(index: u8) -> Align2 {
    let axis = [egui::Align::Min, egui::Align::Center, egui::Align::Max];
    Align2([axis[index as usize % 3], axis[index as usize / 3]])
}
/// Follows another point of the window with another point of the part, which
/// stays where it is.
pub(super) fn attach(
    sets: &mut InterfaceSettings,
    screen: Rect,
    slot: Slot,
    rect: Rect,
    to: Alignment,
) {
    sets.make_part_editable(slot);
    if !sets.set_alignment(slot, Some(to)) {
        return;
    }
    let from: Pos2 = grid(to.origin).pos_in_rect(&rect);
    let point = grid(to.anchor).pos_in_rect(&screen);
    let offset = (from - point) / unit(screen);
    change(sets, slot, |place| place.offset = offset.into());
}

/// How far the hand moved a part, in units of a placement. Close to its usual
/// place, it goes back to it.
pub(super) fn dragged(start: [f32; 2], delta: Vec2, unit: f32, free: bool) -> [f32; 2] {
    let to = Vec2::from(start) + delta / unit;
    [to.x, to.y].map(|v| {
        let v = v.round();
        if !free && v.abs() < 8. { 0. } else { v }
    })
}
/// What a corner that is pulled gives, from the middle of the part.
pub(super) fn resized(scale: f32, middle: Pos2, from: Pos2, to: Pos2, free: bool) -> f32 {
    let far = from.distance(middle).max(1.);
    let next = scale * to.distance(middle) / far;
    let next = (next * 100.).round() / 100.;
    let next = if !free && (next - 1.).abs() < 0.03 {
        1.
    } else {
        next
    };
    next.clamp(*Placement::SCALES.start(), *Placement::SCALES.end())
}
/// The way the arrows ask to move, nothing without them.
pub(super) fn arrows(ctx: &egui::Context, small: f32, large: f32) -> Vec2 {
    ctx.input_mut(|i| {
        let step = if i.modifiers.shift { large } else { small };
        let mut way = |key| {
            let on = i.key_pressed(key);
            if on {
                i.consume_key(i.modifiers, key);
            }
            f32::from(on)
        };
        use egui::Key::*;
        vec2(
            way(ArrowRight) - way(ArrowLeft),
            way(ArrowDown) - way(ArrowUp),
        ) * step
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    const ALL: [Seen; 10] = [
        Seen::Pause,
        Seen::Home,
        Seen::Select,
        Seen::Mods,
        Seen::Library,
        Seen::Get,
        Seen::Profile,
        Seen::Launch,
        Seen::Play,
        Seen::Results,
    ];

    #[test]
    fn every_part_and_every_screen_has_a_name_and_known_settings() {
        for (language, _) in ritsu_lang::all() {
            ritsu_lang::with(language, || {
                let hud = Element::ALL.into_iter().chain([Element::Pace]);
                let hud = hud.map(|e| Slot::Hud(Hud::Lazer, e));
                for slot in Slot::FIXED.into_iter().chain(hud) {
                    assert!(!name(slot).starts_with("part."), "{slot:?}");
                }
                for seen in ALL {
                    assert!(!seen.title().starts_with("edit."), "{seen:?}");
                }
            });
        }
        let hud = [Element::Board, Element::Pace].map(|e| Slot::Hud(Hud::Lazer, e));
        let parts = Slot::FIXED.into_iter().chain(hud).flat_map(keys);
        for key in parts.chain(ALL.into_iter().flat_map(Seen::keys)) {
            assert!(
                tree::items().any(|(_, _, item)| item.key == *key),
                "{key} is not a setting"
            );
        }
    }

    #[test]
    fn a_part_stays_where_it_is_when_it_follows_another_point() {
        let screen = Rect::from_min_size(pos2(0., 0.), vec2(1920., 1080.));
        let rect = Rect::from_min_size(pos2(300., 200.), vec2(400., 100.));
        let mut sets = InterfaceSettings::default();
        for (anchor, origin) in [(0, 0), (8, 4), (2, 6), (4, 4)] {
            let to = Alignment { anchor, origin };
            attach(&mut sets, screen, Slot::ResultScore, rect, to);
            let now = crate::song_select::placed(
                screen,
                rect,
                Align2::CENTER_CENTER,
                &sets,
                Slot::ResultScore,
            );
            assert!(
                now.min.distance(rect.min) < 0.01,
                "{anchor} {origin} {now:?}"
            );
        }
    }

    #[test]
    fn a_part_goes_back_to_its_place_when_it_is_close() {
        assert_eq!(dragged([0., 0.], vec2(10., 60.), 2., false), [0., 30.]);
        assert_eq!(dragged([0., 0.], vec2(10., 60.), 2., true), [5., 30.]);
        let middle = pos2(100., 100.);
        let at = |x: f32| pos2(100. + x, 100.);
        assert_eq!(resized(1., middle, at(50.), at(75.), false), 1.5);
        assert_eq!(resized(1.5, middle, at(75.), at(51.), false), 1.);
        assert_eq!(resized(1., middle, at(50.), at(900.), false), 3.);
    }

    #[test]
    fn resetting_a_screen_leaves_the_others() {
        let mut host = Host::default();
        change(&mut host.now.interface, Slot::Info, |p| p.scale = 2.);
        change(&mut host.now.interface, Slot::ResultScore, |p| p.scale = 2.);
        host.now.play.last_attempt = true;
        hide(&mut host, Slot::Hud(Hud::Lazer, Element::Combo));
        reset_all(&mut host, Seen::Results);
        assert_eq!(host.now.interface.placement(Slot::ResultScore).scale, 1.);
        assert_eq!(host.now.interface.placement(Slot::Info).scale, 2.);
        assert!(!host.now.play.last_attempt);
        assert!(!host.now.hud_shows(Hud::Lazer, Element::Combo));
        reset_all(&mut host, Seen::Play);
        assert!(host.now.hud_shows(Hud::Lazer, Element::Combo));
        // Moved for one skin: it follows the player again.
        let slot = Slot::Hud(Hud::Lazer, Element::Combo);
        change(&mut host.now.interface, slot, |p| p.scale = 2.);
        assert!(host.now.skin_hud().is_some());
        reset_all(&mut host, Seen::Play);
        assert!(host.now.skin_hud().is_none());
        assert_eq!(host.now.interface.placement(slot).scale, 1.);
    }
}
