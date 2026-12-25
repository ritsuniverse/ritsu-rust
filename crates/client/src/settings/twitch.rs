use super::*;
use ritsu_contracts::twitch::{Settings, Status};

impl crate::Client {
    pub fn twitch_status(&mut self, status: Status) {
        self.settings.twitch = status;
    }
}

pub(super) fn show(ui: &mut Ui, s: &mut Settings, status: &Status, _: &mut Action) {
    part(ui, "Connection", |ui| {
        toggle(ui, &mut s.enabled, "Read requests from Twitch chat");
        ui.label("Anonymous and read-only. Apply settings to connect or disconnect.");
        if s.enabled {
            subpart(ui, "TWITCH CHANNEL");
            ui.add(
                egui::TextEdit::singleline(&mut s.channel)
                    .char_limit(256)
                    .hint_text("Channel name or twitch.tv URL"),
            );
            if let Err(message) = s.validate() {
                ui.colored_label(overlay::ACCENT, message);
            }
        }
        if !status.connection.is_empty() {
            ui.label(&status.connection);
        }
    });
    if !s.enabled {
        return;
    }
    part(ui, "Requests", |ui| {
        toggle(ui, &mut s.open, "Accept new requests");
        ui.label(format!(
            "{} pending · Review in the play queue (Tab).",
            status.requests.len()
        ));
        overlay::reach(ui, "Pending request limits");
        subpart(ui, "PENDING REQUEST LIMITS");
        ui.add(egui::Slider::new(&mut s.limit, 1..=50).text("Total"));
        ui.add(egui::Slider::new(&mut s.per_viewer, 1..=10).text("Per viewer"));
        overlay::reach(ui, "Star rating");
        subpart(ui, "STAR RATING");
        ui.add(
            egui::Slider::new(&mut s.min_stars, 0.0..=s.max_stars)
                .step_by(0.1)
                .text("Minimum"),
        );
        ui.add(
            egui::Slider::new(&mut s.max_stars, s.min_stars..=10.)
                .step_by(0.1)
                .text("Maximum (10 = unlimited)"),
        );
    });
    part(ui, "Moderation", |ui| {
        overlay::reach(ui, "Blocked viewers");
        subpart(ui, "BLOCKED VIEWERS");
        ui.add(
            egui::TextEdit::multiline(&mut s.blocked)
                .char_limit(4096)
                .desired_rows(3)
                .hint_text("Separate names with commas or spaces"),
        );
        ui.label("Blocking a viewer also removes their pending requests.");
    });
}
