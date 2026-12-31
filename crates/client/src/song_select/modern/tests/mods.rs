//! The same player, choosing mods.
use super::*;
use egui::pos2;
use ritsu_contracts::{
    picked::Picked,
    presets::{Edit, Preset},
    profiles::PlayConfig,
    song_select::{ModBadges, ModKeys, ModList},
};

const MANIA: &[(u32, &str)] = &[
    (1, "NF"),
    (64, "DT"),
    (576, "NC"),
    (8, "HD"),
    (1 << 20, "FI"),
    (1 << 15, "4K"),
    (1 << 18, "7K"),
];

fn standard(codes: &[&str]) -> PlayConfig {
    let mut config = PlayConfig::standard(0);
    codes.iter().for_each(|code| config.toggle(code));
    config
}

/// In front of the mods, with none chosen.
fn choosing() -> Player {
    let mut p = Player::new();
    p.config = PlayConfig::standard(0);
    p.press(Key::F1);
    p.frame(vec![]);
    assert!(p.client.song.mods_open);
    p
}

impl Player {
    fn over(&mut self, id: impl std::hash::Hash + std::fmt::Debug) {
        let at = self.rect(id).center();
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![]);
        self.frame(vec![]);
    }
    fn second(&mut self, id: impl std::hash::Hash + std::fmt::Debug) -> Action {
        let at = self.rect(id).center();
        self.click_at(at, PointerButton::Secondary)
    }
    fn write(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.into())]);
        self.frame(vec![]);
    }
    fn there(&mut self, id: impl std::hash::Hash) -> bool {
        self.frame(vec![]);
        self.ctx.read_response(Id::new(id)).is_some()
    }
}

#[test]
fn a_click_adds_a_mod_and_the_next_one_removes_it() {
    let mut p = choosing();
    assert!(p.says("Mod Select") && p.says("Hover a mod"));
    assert!(matches!(p.click(("mod", "DT")), Action::ApplyMods(_)));
    assert_eq!(p.config, standard(&["DT"]));
    p.click(("mod", "HT"));
    assert_eq!(p.config, standard(&["HT"]), "one speed at a time");
    p.click(("mod", "HD"));
    p.click(("mod", "HT"));
    assert_eq!(p.config, standard(&["HD"]));
    // The cross next to a chosen mod.
    let tag = Id::new(("mod-tag", "HD")).with("out");
    p.frame(vec![]);
    let at = p.ctx.read_response(tag).unwrap().rect.center();
    p.click_at(at, PointerButton::Primary);
    assert_eq!(p.config, standard(&[]));
}

#[test]
fn the_mod_under_the_pointer_shows_what_it_would_change() {
    let mut p = choosing();
    p.click(("mod", "EZ"));
    p.over(("mod", "HR"));
    let asked = p.client.mods_asked().cloned();
    assert_eq!(asked, Some(Picked::Standard(standard(&["HR"]))));
    assert!(p.says("With Hard Rock") && p.says("Replaces Easy"));
    let now = Insight {
        now: difficulty(7.77),
        multiplier: 1.12,
        pp: Some([1., 432., 3., 4.]),
        ..Default::default()
    };
    p.client.set_mods_insight(Some(Arc::new(now)));
    p.frame(vec![]);
    assert!(p.says("7.77") && p.says("432"));
    // Chosen, it says nothing more until the pointer comes back.
    p.click(("mod", "HR"));
    p.frame(vec![]);
    p.frame(vec![]);
    assert_eq!(p.config, standard(&["HR"]));
    assert!(p.client.mods_asked().is_none() && !p.says("Without"));
    p.over(("mod", "EZ"));
    p.over(("mod", "HR"));
    assert!(p.says("Without Hard Rock"));
}

#[test]
fn the_seed_that_was_shown_is_the_one_that_is_played() {
    let mut p = choosing();
    p.over(("mod", "RD"));
    let Some(Picked::Standard(shown)) = p.client.mods_asked().cloned() else {
        panic!("nothing asked");
    };
    p.click(("mod", "RD"));
    assert!(shown.seed.is_some());
    assert_eq!(p.config.seed, shown.seed);
}

#[test]
fn escape_closes_one_thing_at_a_time() {
    let mut p = choosing();
    p.press(Key::Tab);
    p.write("time");
    p.click(("mod", "DT"));
    p.click("mods-customise");
    assert!(p.client.mods.customise);
    p.press(Key::Escape);
    assert!(!p.client.mods.customise && p.says("Double Time"));
    assert!(!p.there(("mod", "HD")), "the search is still there");
    p.press(Key::Escape);
    assert!(p.there(("mod", "HD")) && p.client.song.mods_open);
    p.press(Key::Escape);
    assert!(!p.client.song.mods_open && !p.client.home);
}

#[test]
fn the_search_chooses_its_best_mod() {
    let mut p = choosing();
    p.press(Key::Tab);
    p.write("hidden");
    assert!(p.there(("mod", "HD")) && !p.there(("mod", "EZ")));
    p.press(Key::Enter);
    assert_eq!(p.config, standard(&["HD"]));
    p.press(Key::Enter);
    assert_eq!(p.config, standard(&[]), "the field keeps the keyboard");
    p.write("zzz");
    assert!(p.says("No mod matches"));
    p.press(Key::Enter);
    assert!(p.config.codes().is_empty() && p.client.song.mods_open);

    // Ready from the start when the player asks for it.
    let mut p = Player::new();
    p.settings.song_select.mod_search = true;
    p.press(Key::F1);
    p.write("flash");
    p.press(Key::Enter);
    assert!(p.config.active("FL"));
}

#[test]
fn a_right_click_opens_the_settings_of_a_mod() {
    let mut p = choosing();
    p.second(("mod", "WG"));
    p.frame(vec![]);
    assert!(p.config.active("WG") && p.client.mods.customise);
    assert!(p.says("Strength"));
    p.press(Key::Escape);
    // The columns come back to the left.
    p.frame(vec![]);
    p.second(("mod", "NF"));
    p.frame(vec![]);
    assert!(p.config.active("NF") && !p.client.mods.customise);
    assert!(p.says("No Fail has no settings"));
    // Alone, Difficulty Adjust changes nothing: its settings come with it.
    p.click(("mod", "DA"));
    p.frame(vec![]);
    assert!(p.client.mods.customise && p.says("Approach rate"));
}

#[test]
fn a_dragged_value_applies_when_it_is_released() {
    let mut p = choosing();
    p.second(("mod", "DT"));
    let id = Id::new(("mod-settings", "DT")).with("speed_change");
    p.frame(vec![]);
    let row = p.ctx.read_response(id).unwrap().rect;
    // From 1.01 to 2: the usual 1.5 is in the middle of the line.
    let y = row.bottom() - row.height() * 0.24;
    let from = pos2(row.center().x, y);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    p.frame(vec![Event::PointerMoved(from)]);
    p.frame(vec![button(from, true)]);
    let to = pos2(row.left() + row.width() * 0.75, y);
    let action = p.frame(vec![Event::PointerMoved(to)]);
    let action = (action, p.frame(vec![]));
    assert!(matches!(action, (Action::None, Action::None)), "{action:?}");
    let asked = p.client.mods_asked().map(Picked::rate);
    assert!(asked.is_some_and(|rate| rate > 1.6), "{asked:?}");
    assert_eq!(p.config.rate(), 1.5);
    p.frame(vec![button(to, false)]);
    p.frame(vec![]);
    assert_eq!(Some(p.config.rate()), asked);
    assert!(p.says(&format!("DT {:.2}×", p.config.rate())));
    // Its reset, next to the name of the mod.
    let reset = Id::new(("mod-settings", "DT")).with("reset");
    let at = p.ctx.read_response(reset).unwrap().rect.center();
    p.click_at(at, PointerButton::Primary);
    assert_eq!(p.config, standard(&["DT"]));
}

#[test]
fn letters_numbers_and_arrows_choose_mods() {
    let mut p = choosing();
    p.press(Key::D);
    assert_eq!(p.config, standard(&["DT"]));
    p.press(Key::D);
    assert_eq!(p.config, standard(&["NC"]));
    p.press(Key::D);
    assert_eq!(p.config, standard(&[]));
    p.press_with(Key::ArrowUp, Modifiers::CTRL);
    assert_eq!(p.config.rate(), 1.05);
    p.press(Key::Backspace);
    assert_eq!(p.config, standard(&[]));
    p.client.presets = vec![Preset {
        name: "Farm".into(),
        description: String::new(),
        config: standard(&["HD", "DT"]),
    }];
    p.press(Key::Num1);
    assert_eq!(p.config, standard(&["HD", "DT"]));
    p.press(Key::Num1);
    assert_eq!(p.config, standard(&[]));
    // The second one under "Difficulty Increase".
    p.settings.song_select.mod_keys = ModKeys::Sequential;
    p.press(Key::S);
    assert_eq!(p.config, standard(&["DT"]));
    p.press(Key::Enter);
    assert!(!p.client.song.mods_open);
}

#[test]
fn presets_are_used_named_and_deleted() {
    let mut p = choosing();
    p.client.presets = vec![Preset {
        name: "Farm".into(),
        description: String::new(),
        config: standard(&["HD", "DT"]),
    }];
    p.click(("mod-preset", 0usize));
    assert_eq!(p.config, standard(&["HD", "DT"]));
    // Already there: nothing to add.
    p.click("mod-preset-add");
    p.write("Copy");
    assert!(!p.says("Copy"));
    p.click(("mod", "HR"));
    p.click("mod-preset-add");
    p.write("Farm");
    assert!(matches!(p.press(Key::Enter), Action::None));
    assert!(p.says("already has this name"));
    p.write(" HR");
    let Action::Preset(Edit::Save(name, config)) = p.press(Key::Enter) else {
        panic!("not saved");
    };
    assert_eq!((name.as_str(), config), ("Farm HR", p.config.clone()));
    p.client
        .set_presets(p.client.presets.clone(), Some("Saved".into()));
    p.frame(vec![]);
    p.frame(vec![]);
    assert!(p.says("Preset “Farm HR” added"));

    // Use, Rename, Use current mods, Delete.
    let mut choose = |rows: usize| {
        p.second(("mod-preset", 0usize));
        (0..=rows).for_each(|_| drop(p.press(Key::ArrowDown)));
        p.press(Key::Enter)
    };
    let replaced = choose(2);
    assert!(matches!(replaced, Action::Preset(Edit::Save(name, _)) if name == "Farm"));
    assert!(matches!(choose(3), Action::None), "it asks first");
    p.press(Key::ArrowDown);
    let deleted = p.press(Key::Enter);
    assert!(
        matches!(deleted, Action::Preset(Edit::Delete(0))),
        "{deleted:?}"
    );
}

#[test]
fn the_buttons_below_reset_close_and_arrange() {
    use footer::Module;
    let mut p = choosing();
    p.click(("mod", "DT"));
    p.footer(Module::Reset);
    assert_eq!(p.config, standard(&[]));
    p.footer(Module::Done);
    assert!(!p.client.song.mods_open);
    p.press(Key::F1);
    p.press(Key::F1);
    assert!(!p.client.song.mods_open, "the same key closes them");
    p.press(Key::F1);
    p.click("song-back");
    assert!(!p.client.song.mods_open && !p.client.home);
    p.press(Key::F1);
    p.footer(Module::Edit);
    p.frame(vec![]);
    assert!(p.client.settings_open());
    p.client.settings = Default::default();
    assert!(p.client.song.mods_open);
}

#[test]
fn the_other_modes_choose_among_their_own() {
    let mut p = Player::new();
    p.client.select_ruleset(Ruleset::Mania, 0, MANIA);
    p.maps
        .iter_mut()
        .for_each(|map| map.catalogue.converted = true);
    p.press(Key::F1);
    p.frame(vec![]);
    assert!(p.there(("mod", "FI")) && !p.there(("mod", "RX")));
    assert!(!p.there("mod-preset-add"), "presets are only for osu!");
    assert!(matches!(p.click(("mod", "4K")), Action::ModeMods(..)));
    p.click(("mod", "7K"));
    assert_eq!(p.client.mode.mods, 1 << 18);
    p.press_with(Key::ArrowUp, Modifiers::CTRL);
    assert_eq!(
        (p.client.mode.mods, p.client.mode.rate),
        (1 << 18 | 64, 1.05)
    );
    p.footer(footer::Module::Reset);
    assert_eq!((p.client.mode.mods, p.client.mode.rate), (0, 1.));
}

#[test]
fn a_play_that_gives_no_pp_says_why() {
    let mut p = choosing();
    assert!(p.says("Counts towards your local PP"));
    p.click(("mod", "BL"));
    p.click(("mod", "AT"));
    p.frame(vec![]);
    assert!(p.says("No local PP"));
    let why = p.texts().iter().find(|t| t.text.starts_with("Because of"));
    let why = why.unwrap().text.clone();
    assert!(why.contains("AT") && why.contains("BL"), "{why}");
}

fn fits(size: egui::Vec2) {
    let looks = [
        (ModBadges::Both, "en"),
        (ModBadges::Icon, "fr"),
        (ModBadges::Text, "en"),
    ];
    for list in [ModList::Detailed, ModList::Compact, ModList::Tiles] {
        for (badges, lang) in looks {
            // The other tests, side by side, stay in English.
            ritsu_lang::with(lang, || {
                let mut p = Player::new();
                p.size = size;
                p.settings.language = lang.into();
                p.settings.song_select.mod_list = list;
                p.settings.song_select.mod_badges = badges;
                p.config = standard(&["HR", "DT", "HD", "FL", "WG"]);
                p.press(Key::F1);
                p.over(("mod", "EZ"));
                let screen = Rect::from_min_size(Pos2::ZERO, size);
                for text in p.texts() {
                    let shown = text.rect.intersect(text.clip);
                    assert!(
                        !shown.is_positive() || screen.expand(1.).contains_rect(shown),
                        "{size:?} {list:?} {badges:?} {lang}: {}",
                        text.text
                    );
                }
            });
        }
    }
}
#[test]
fn every_style_fits_a_wide_window() {
    fits(vec2(1920., 1080.));
}
#[test]
fn every_style_fits_a_small_window() {
    fits(vec2(1024., 768.));
}
#[test]
fn every_style_fits_a_tall_window() {
    fits(vec2(720., 1280.));
}

#[test]
fn the_keyboard_goes_from_the_search_to_the_mods() {
    let mut p = choosing();
    p.press(Key::Tab);
    p.write("wig");
    p.press(Key::Tab);
    p.press(Key::Space);
    assert_eq!(p.config, standard(&["WG"]));
}

#[test]
fn a_chosen_mod_does_not_show_its_colour_around_the_icon() {
    for list in [ModList::Detailed, ModList::Compact] {
        let mut p = choosing();
        p.settings.song_select.mod_list = list;
        p.config = standard(&["HR"]);
        p.frame(vec![]);
        let u = p.size.y / 108.;
        let row = p.rect(("mod", "HR"));
        let red = p.painted_in(egui::Color32::from_rgb(0xff, 0x66, 0x66));
        let row_red: Vec<_> = red
            .iter()
            .filter(|at| row.expand(1.).contains(**at))
            .collect();
        assert!(!row_red.is_empty());
        assert!(
            row_red.iter().all(|at| at.x > row.left() + 4. * u),
            "{row_red:?}"
        );
    }
}

#[test]
fn a_part_of_the_settings_shows_its_screen_behind() {
    let mut p = Player::new();
    p.client.open_settings(&Settings::default());
    p.client.select_settings_category("screens");
    for _ in 0..6 {
        p.frame(vec![]);
    }
    p.client.open_queue();
    p.click(("set-fold", "mods"));
    p.frame(vec![]);
    assert!(p.client.song.mods_open && !p.client.home);
    assert!(p.client.settings_open() && !p.client.queue.open);
    p.click(("set-fold", "menus"));
    p.frame(vec![]);
    assert!(p.client.home && !p.client.song.mods_open);
    p.click(("set-fold", "select"));
    p.frame(vec![]);
    assert!(!p.client.home && !p.client.song.mods_open);
    assert!(p.client.settings_open());
}

#[test]
fn speed_shortcuts_change_the_map_without_moving_the_selection() {
    for stable in [false, true] {
        let mut p = Player::new();
        if stable {
            assert!(p.settings.interface.select("Stable"));
            p.frame(vec![]);
        }
        p.config = standard(&["HD"]);
        for (key, rate, speed) in [
            (Key::ArrowUp, 1.05, "DT"),
            (Key::ArrowUp, 1.10, "DT"),
            (Key::ArrowDown, 1.05, "DT"),
            (Key::ArrowDown, 1., ""),
            (Key::ArrowDown, 0.95, "HT"),
            (Key::ArrowUp, 1., ""),
        ] {
            assert!(matches!(
                p.press_with(key, Modifiers::CTRL),
                Action::ApplyMods(_)
            ));
            assert_eq!(p.config.rate(), rate);
            assert!(p.config.active("HD"));
            assert_eq!(p.config.active("DT"), speed == "DT");
            assert_eq!(p.config.active("HT"), speed == "HT");
            assert_eq!(p.selected, 1);
            assert!(!p.client.song.mods_open);
        }
        assert!(matches!(p.press(Key::ArrowUp), Action::Select(0)));
    }
}

#[test]
fn speed_shortcuts_follow_bindings_and_leave_search_and_menus_alone() {
    let mut p = Player::new();
    p.settings
        .shortcuts
        .insert("IncreaseModSpeed".into(), "Ctrl+J".into());
    crate::shortcuts::install(&p.ctx, &p.settings);
    p.press_with(Key::ArrowUp, Modifiers::CTRL);
    assert_eq!(p.config.rate(), 1.);
    p.press_with(Key::J, Modifiers::CTRL);
    assert_eq!(p.config.rate(), 1.05);
    p.press(Key::F1);
    p.frame(vec![]);
    p.press_with(Key::ArrowUp, Modifiers::CTRL);
    assert_eq!(p.config.rate(), 1.05);
    p.press_with(Key::J, Modifiers::CTRL);
    assert_eq!(p.config.rate(), 1.10);
    p.press(Key::F1);
    p.frame(vec![]);
    p.press(Key::F3);
    p.press_with(Key::ArrowDown, Modifiers::CTRL);
    assert_eq!(p.config.rate(), 1.10);
    p.press(Key::Escape);
    p.press_with(Key::F, Modifiers::CTRL);
    p.press_with(Key::ArrowDown, Modifiers::CTRL);
    assert_eq!(p.config.rate(), 1.10);
}

#[test]
fn speed_shortcuts_apply_to_native_difficulties_too() {
    let mut p = Player::new();
    p.client.select_ruleset(Ruleset::Mania, 8, MANIA);
    p.maps
        .iter_mut()
        .for_each(|map| map.catalogue.converted = true);
    p.frame(vec![]);
    assert!(matches!(
        p.press_with(Key::ArrowUp, Modifiers::CTRL),
        Action::ModeMods(72, 1.05)
    ));
    assert!(matches!(
        p.press_with(Key::ArrowDown, Modifiers::CTRL),
        Action::ModeMods(8, 1.)
    ));
}
