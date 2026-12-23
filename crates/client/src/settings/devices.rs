use super::{part, setting_label, subpart};
use egui::{ComboBox, Ui};
use ritsu_contracts::{AudioOutput, Settings};
use ritsu_framework::output;
use std::time::{Duration, Instant};

#[derive(Default, Clone)]
struct Devices {
    scanned: Option<Instant>,
    scanning: bool,
    items: Vec<AudioOutput>,
    error: Option<String>,
}

impl Devices {
    fn label(&self, selected: Option<&AudioOutput>) -> String {
        let Some(selected) = selected else {
            return "System default".into();
        };
        if let Some(item) = self.items.iter().find(|item| item.id == selected.id) {
            let peers = self.items.iter().filter(|d| d.name == item.name);
            if peers.clone().count() > 1 {
                let index = peers.enumerate().find(|(_, d)| d.id == item.id).unwrap().0;
                return format!("{} ({})", item.name, index + 1);
            }
            return item.name.clone();
        }
        if self.scanned.is_some() && self.error.is_none() {
            format!("{} (unavailable)", selected.name)
        } else {
            selected.name.clone()
        }
    }
}

fn buffer_label(frames: u32) -> String {
    match frames {
        0 => "Driver default".into(),
        512 => "512 frames (recommended)".into(),
        n => format!("{n} frames"),
    }
}

pub(super) fn audio(ui: &mut Ui, settings: &mut Settings) {
    part(ui, "Audio devices", |ui| {
        subpart(ui, "Playback");
        let key = ui.id().with("output-list");
        let devices = ui
            .data_mut(|d| d.get_temp::<Devices>(key))
            .unwrap_or_default();
        setting_label(
            ui,
            "Output device",
            &mut settings.audio_output,
            Settings::default().audio_output,
        );
        ComboBox::from_id_salt("audio-output")
            .width(ui.available_width())
            .truncate()
            .selected_text(devices.label(settings.audio_output.as_ref()))
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut settings.audio_output, None, "System default");
                for item in &devices.items {
                    let selected = settings
                        .audio_output
                        .as_ref()
                        .is_some_and(|s| s.id == item.id);
                    if ui
                        .selectable_label(selected, devices.label(Some(item)))
                        .clicked()
                    {
                        settings.audio_output = Some(item.clone());
                    }
                }
            });
        let refresh = ui
            .add_enabled(
                !devices.scanning,
                egui::Button::new(if devices.scanning {
                    "Scanning…"
                } else {
                    "Refresh devices"
                }),
            )
            .clicked();
        if !devices.scanning
            && (refresh
                || devices
                    .scanned
                    .is_none_or(|t| t.elapsed() >= Duration::from_secs(5)))
        {
            let ctx = ui.ctx().clone();
            ui.data_mut(|d| {
                d.insert_temp(
                    key,
                    Devices {
                        scanning: true,
                        ..devices.clone()
                    },
                )
            });
            std::thread::spawn(move || {
                let list = output::devices();
                let result = Devices {
                    scanned: Some(Instant::now()),
                    scanning: false,
                    error: list.as_ref().err().cloned(),
                    items: list.unwrap_or_default(),
                };
                ctx.data_mut(|d| d.insert_temp(key, result));
                ctx.request_repaint();
            });
        }
        if let Some(error) = devices.error {
            ui.small(format!("Could not list outputs. {error}"));
        } else if devices.scanned.is_some() && devices.items.is_empty() {
            ui.small("No output devices detected.");
        } else if let Some(selected) = &settings.audio_output
            && devices.scanned.is_some()
            && !devices.items.iter().any(|d| d.id == selected.id)
        {
            ui.small("Ritsu will try the system default and keep your preference.");
        }

        ui.add_space(8.);
        setting_label(
            ui,
            "Output buffer",
            &mut settings.audio_buffer,
            Settings::default().audio_buffer,
        );
        ComboBox::from_id_salt("audio-buffer")
            .width(ui.available_width())
            .selected_text(buffer_label(settings.audio_buffer))
            .show_ui(ui, |ui| {
                for frames in output::BUFFER_SIZES {
                    ui.selectable_value(&mut settings.audio_buffer, frames, buffer_label(frames));
                }
            });
        ui.small("Smaller buffers reduce latency. Increase the buffer if the sound breaks up. The driver may use a different size.");
        if let Some(status) = output::status(ui.ctx()) {
            ui.small(status);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duplicate_names_and_missing_preference_remain_distinguishable() {
        let device = |id: &str| AudioOutput {
            id: id.into(),
            name: "USB DAC".into(),
        };
        let list = Devices {
            scanned: Some(Instant::now()),
            items: vec![device("a"), device("b")],
            ..Default::default()
        };
        assert_eq!(list.label(None), "System default");
        assert_eq!(list.label(Some(&device("b"))), "USB DAC (2)");
        assert_eq!(list.label(Some(&device("c"))), "USB DAC (unavailable)");
    }
}
