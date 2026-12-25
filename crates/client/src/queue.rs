use super::*;
pub(crate) use ritsu_contracts::QueueAction as Command;

#[derive(Default)]
pub(super) struct State {
    pub open: bool,
    pub items: Vec<Option<usize>>,
    running: bool,
    playlists: Vec<(String, usize)>,
    message: String,
    requests: bool,
}
pub(crate) struct Panel<'a> {
    pub maps: &'a [MapInfo],
    pub selected: usize,
    pub items: &'a [Option<usize>],
    pub running: bool,
    pub playlists: &'a [(String, usize)],
    pub height: f32,
}
impl Client {
    pub fn command_queue(&self) -> &[Option<usize>] {
        &self.queue.items
    }
    pub fn open_queue(&mut self) {
        self.home = false;
        self.queue.open = true;
        self.queue.message.clear();
    }
    pub(crate) fn open_requests(&mut self) {
        self.open_queue();
        self.queue.requests = true;
    }
    pub fn queue_message(&mut self, message: String) {
        self.notify(message.clone());
        self.queue.message = message;
    }
    pub fn set_queue(
        &mut self,
        items: Vec<Option<usize>>,
        running: bool,
        playlists: Vec<(String, usize)>,
    ) {
        self.queue.items = items;
        self.queue.running = running;
        self.queue.playlists = playlists;
    }
    pub fn reveal_difficulty(&mut self, index: usize) {
        self.home = false;
        self.queue.open = false;
        if self.search_index.position(index).is_none() {
            self.search.clear();
            self.search_index.show_all();
        }
    }
    pub(super) fn queue_panel(&mut self, ctx: &Context, view: &View<'_>) -> Action {
        let size = ctx.screen_rect().size();
        let mut request = None;
        let response = egui::Modal::new("play-queue".into())
            .frame(
                egui::Frame::NONE
                    .fill(SURFACE)
                    .corner_radius(12.)
                    .inner_margin(10),
            )
            .show(ctx, |ui| {
                ui.set_width((size.x - 52.).clamp(240., 780.));
                if !self.queue.message.is_empty() {
                    ui.label(&self.queue.message);
                }
                if view.lazer_busy {
                    ui.disable();
                }

                let twitch = &self.settings.twitch;
                let enabled = !twitch.connection.is_empty();
                if enabled {
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(&mut self.queue.requests, false, "Play queue");
                        ui.selectable_value(
                            &mut self.queue.requests,
                            true,
                            format!("Twitch requests ({})", twitch.requests.len()),
                        );
                    });
                    if self.queue.requests {
                        request = twitch_requests(ui, twitch, size.y);
                        return None;
                    }
                }
                crate::queue_panel::show(
                    ui,
                    Panel {
                        maps: view.maps,
                        selected: view.selected,
                        items: &self.queue.items,
                        running: self.queue.running,
                        playlists: &self.queue.playlists,
                        height: (size.y - if enabled { 136. } else { 100. }).clamp(210., 680.),
                    },
                )
            });
        if response.should_close() || matches!(response.inner, Some(Command::Close)) {
            self.queue.open = false;
        } else if let Some(cmd) = request {
            if matches!(cmd, ritsu_contracts::twitch::Command::Search(_)) {
                self.queue.open = false;
            }
            return Action::Twitch(cmd);
        } else if let Some(cmd) = response.inner {
            self.queue.message.clear();
            return Action::Queue(cmd);
        }
        Action::None
    }
}

fn twitch_requests(
    ui: &mut egui::Ui,
    status: &ritsu_contracts::twitch::Status,
    height: f32,
) -> Option<ritsu_contracts::twitch::Command> {
    use ritsu_contracts::twitch::Command;
    let mut command = None;
    ui.colored_label(SECONDARY, &status.connection);
    egui::ScrollArea::vertical()
        .max_height((height - 164.).clamp(110., 600.))
        .show(ui, |ui| {
            if status.requests.is_empty() {
                ui.label("No pending requests");
            }
            for item in &status.requests {
                ui.push_id(item.id, |ui| {
                    ui.separator();
                    ui.label(&item.title);
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(SECONDARY, format!("@{}", item.viewer));
                        if item.resolving {
                            ui.label("Checking library…");
                        } else if item.installed {
                            if action(ui, "Add to queue", true).clicked() {
                                command = Some(Command::Accept(item.id));
                            }
                        } else if action(ui, "Search catalogue", false)
                            .on_hover_text("Not found locally. Review the ID before searching.")
                            .clicked()
                        {
                            command = Some(Command::Search(item.id));
                        }
                        if action(ui, "Dismiss", false).clicked() {
                            command = Some(Command::Dismiss(item.id));
                        }
                    });
                });
            }
        });
    command
}
