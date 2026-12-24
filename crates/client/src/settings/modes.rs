use super::*;

pub(super) fn bind(
    category: Category,
    s: &mut Settings,
    count: u8,
    index: usize,
    code: u16,
) -> Result<(), &'static str> {
    let keys: &mut [u16] = match category {
        Category::Taiko => &mut s.native_keys.taiko,
        Category::Catch => &mut s.native_keys.catch,
        Category::Mania => {
            return s
                .native_keys
                .mania
                .bind(count, index, code)
                .then_some(())
                .ok_or("Choose a distinct key for this column. Esc is reserved.");
        }
        _ => unreachable!(),
    };
    if !keyboard::valid(code)
        || matches!(code, 27 | 32)
        || keys
            .iter()
            .enumerate()
            .any(|(i, k)| i != index && *k == code)
    {
        return Err("Choose a distinct key. Space and Esc are reserved.");
    }
    keys[index] = code;
    Ok(())
}

pub(super) fn show(
    ui: &mut Ui,
    category: Category,
    s: &mut Settings,
    count: &mut u8,
    binding: &mut Option<usize>,
    error: &mut Option<&'static str>,
) {
    if category == Category::Mania {
        part(ui, "Gameplay", |ui| {
            toggle_default(ui, &mut s.mania_scroll_up, false, "Scroll upwards");
            setting_label(ui, "Scroll speed", &mut s.mania_scroll_speed, 8.);
            ui.add(
                egui::Slider::new(&mut s.mania_scroll_speed, 1.0..=40.0)
                    .step_by(0.1)
                    .fixed_decimals(1),
            );
            toggle_default(
                ui,
                &mut s.mania_timing_colours,
                false,
                "Timing-based note colouring",
            );
        });
    } else if category == Category::Taiko {
        part(ui, "Gameplay", |ui| {
            toggle_default(ui, &mut s.taiko_hit_animations, true, "Hit animations");
            if s.taiko_hit_animations {
                ui.indent("taiko-rate", |ui| {
                    toggle_default(
                        ui,
                        &mut s.taiko_rate_adjusted,
                        true,
                        "Rate-adjusted hit animations",
                    )
                });
            }
        });
    }
    part(ui, "Key bindings", |ui| {
        if category == Category::Mania {
            if *count == 0 {
                *count = 4;
            }
            ui.add_enabled_ui(binding.is_none(), |ui| {
                ui.add(
                    egui::Slider::new(count, 1..=ritsu_contracts::mania_keys::MAX_COLUMNS as u8)
                        .text("Columns"),
                );
            });
        }
        let defaults = ritsu_contracts::NativeKeys::default();
        let (keys, initial, names): (&[u16], &[u16], &[&str]) = match category {
            Category::Taiko => (
                &s.native_keys.taiko,
                &defaults.taiko,
                &["Left rim", "Left centre", "Right centre", "Right rim"],
            ),
            Category::Catch => (
                &s.native_keys.catch,
                &defaults.catch,
                &[
                    "Left",
                    "Right",
                    "Dash",
                    "Alternate left",
                    "Alternate right",
                    "Alternate dash",
                ],
            ),
            _ => (
                s.native_keys.mania.keys(*count),
                defaults.mania.keys(*count),
                &[],
            ),
        };
        ui.label(RichText::new("Select a binding and press a key. Esc cancels.").color(SECONDARY));
        for (i, key) in keys.iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                let active = *binding == Some(i);
                let name = names
                    .get(i)
                    .map_or_else(|| format!("Column {}", i + 1), |n| n.to_string());
                if ui
                    .selectable_label(
                        active,
                        if active {
                            "Press a key".into()
                        } else {
                            keyboard::label(*key)
                        },
                    )
                    .clicked()
                {
                    *binding = (!active).then_some(i);
                    *error = None;
                }
                ui.label(name);
            });
        }
        if let Some(message) = *error {
            ui.colored_label(overlay::ACCENT, message);
        }
        if keys != initial && reset_button(ui, "this layout") {
            match category {
                Category::Taiko => s.native_keys.taiko = defaults.taiko,
                Category::Catch => s.native_keys.catch = defaults.catch,
                _ => s.native_keys.mania.reset(*count),
            }
            *binding = None;
            *error = None;
        }
    });
}

#[test]
fn native_layouts_do_not_share_conflicts() {
    let mut s = Settings::default();
    assert!(bind(Category::Taiko, &mut s, 4, 0, 32).is_err());
    assert!(bind(Category::Catch, &mut s, 4, 0, 161).is_err());
    assert!(bind(Category::Mania, &mut s, 4, 0, 32).is_ok());
    assert!(bind(Category::Mania, &mut s, 4, 1, 32).is_err());
    assert_eq!(s.native_keys.mania.keys(5), [68, 70, 32, 74, 75]);
    assert!(bind(Category::Catch, &mut s, 0, 0, 68).is_ok());
}
