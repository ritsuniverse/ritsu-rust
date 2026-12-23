use super::{Settings, Ui, part, setting_label, subpart, toggle_default};
use egui::Slider;
use ritsu_contracts::TabletSettings;

fn resize(t: &mut TabletSettings, axis: usize, value: f32) {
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

fn fit(t: &mut TabletSettings, ratio: f32) {
    t.size = [
        (100. * ratio).clamp(1., 100.),
        (100. / ratio).clamp(1., 100.),
    ];
    t.centre = [50.; 2];
}

pub(super) fn show(ui: &mut Ui, settings: &mut Settings) {
    part(ui, "Tablet", |ui| {
        let t = &mut settings.tablet;
        if !cfg!(windows) {
            ui.label("Windows Ink is required for pen mapping.");
            return;
        }
        toggle_default(
            ui,
            &mut t.enabled,
            TabletSettings::default().enabled,
            "Use Windows Ink during gameplay",
        );
        if !t.enabled {
            return;
        }
        let status = ritsu_framework::tablet_status();
        if let Some((_, pressure)) = status {
            if let Some(p) = pressure {
                ui.label(format!("Pen detected · Last pressure {p:.1}%"));
            } else {
                ui.label("Pen detected · No pressure data. Contact triggers clicks.");
            }
        } else {
            ui.label("No pen detected yet. Hover over this window. Mouse-only drivers use the Windows cursor.");
        }
        subpart(ui, "ACTIVE AREA");
        ui.label("Percentages refer to the area mapped by Windows. The selected area fills the game window.");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Reset to full area").clicked() {
                t.size = [100.; 2];
                t.centre = [50.; 2];
                t.rotation = 0;
            }
            if ui
                .add_enabled(
                    status.is_some(),
                    egui::Button::new("Match game aspect ratio"),
                )
                .clicked()
                && let Some((ratio, _)) = status
            {
                let window = ui.ctx().screen_rect();
                fit(t, window.aspect_ratio() / ratio);
            }
        });
        if let Some((ratio, _)) = status {
            ui.label(format!(
                "Aspect ratio {:.3} : 1",
                ratio * t.size[0] / t.size[1]
            ));
        }
        toggle_default(
            ui,
            &mut t.lock_ratio,
            TabletSettings::default().lock_ratio,
            "Lock aspect ratio",
        );
        for (axis, label) in ["Width", "Height"].into_iter().enumerate() {
            let mut value = t.size[axis];
            setting_label(ui, label, &mut value, 100.);
            if ui
                .add(Slider::new(&mut value, 1.0..=100.0).suffix("%"))
                .changed()
                || value != t.size[axis]
            {
                resize(t, axis, value);
            }
        }
        for (value, label) in t
            .centre
            .iter_mut()
            .zip(["X offset (centre)", "Y offset (centre)"])
        {
            setting_label(ui, label, value, 50.);
            ui.add(Slider::new(value, 0.0..=100.0).suffix("%"));
        }
        setting_label(ui, "Rotation", &mut t.rotation, 0);
        ui.add(Slider::new(&mut t.rotation, 0..=360).suffix("°"));
        ui.horizontal_wrapped(|ui| {
            for angle in [0, 90, 180, 270] {
                ui.selectable_value(&mut t.rotation, angle, format!("{angle}°"));
            }
        });
        subpart(ui, "PEN TIP");
        toggle_default(
            ui,
            &mut t.disable_taps,
            TabletSettings::default().disable_taps,
            "Disable pen taps during gameplay",
        );
        if !t.disable_taps {
            setting_label(
                ui,
                "Tip pressure for click",
                &mut t.pressure,
                TabletSettings::default().pressure,
            );
            ui.add(
                Slider::new(&mut t.pressure, 0.0..=100.0)
                    .step_by(0.5)
                    .suffix("%"),
            );
        }
        if ui.button("Reset tablet settings").clicked() {
            *t = TabletSettings::default();
        }
    });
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
