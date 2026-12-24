use egui::{RichText, Ui};
use ritsu_contracts::{Action, MapInfo, View};
#[derive(Clone, Copy)]
pub enum Transport {
    Start,
    Toggle,
    Seek(f64),
}
pub(crate) struct Levels(pub [f32; crate::BARS]);
impl Default for Levels {
    fn default() -> Self {
        Self([0.; crate::BARS])
    }
}
#[derive(Default)]
pub(crate) struct Media {
    status: Option<(f64, f64, bool)>,
    pub(crate) beat: Option<ritsu_contracts::home::Beat>,
    pub(crate) levels: Levels,
    request: Option<Transport>,
    entries: std::collections::VecDeque<String>,
    last_error: Option<String>,
    history: ListeningHistory,
}
/// Indexes are valid only until the catalogue is replaced. Refreshes of
/// ratings and filters (the high half of library_revision) keep the same rows.
#[derive(Default)]
pub(crate) struct ListeningHistory {
    revision: u32,
    playing: Option<usize>,
    prior: std::collections::VecDeque<usize>,
    pub(crate) returning: Option<usize>,
}
impl ListeningHistory {
    pub(crate) fn observe(&mut self, revision: u32, maps: &[MapInfo], selected: Option<usize>) {
        if self.revision != revision {
            *self = Self {
                revision,
                ..Default::default()
            };
        }
        let Some(i) = selected.filter(|&i| i < maps.len()) else {
            return;
        };
        if self.playing == Some(i) {
            return;
        }
        let old = self.playing.replace(i);
        if self.returning.take() == Some(i) {
            self.prior.pop_back();
        } else if let Some(old) = old.filter(|&j| j < maps.len() && !same(&maps[j], &maps[i])) {
            if self.prior.len() >= 64 {
                self.prior.pop_front();
            }
            self.prior.push_back(old);
        }
    }

    pub(crate) fn previous(&self, maps: &[MapInfo], selected: usize) -> Option<usize> {
        let current = maps.get(selected)?;
        self.playing
            .filter(|&i| i < maps.len() && !same(&maps[i], current))
            .or_else(|| {
                self.prior
                    .back()
                    .copied()
                    .filter(|&i| i < maps.len() && !same(&maps[i], current))
            })
    }
}
impl crate::Client {
    pub(crate) fn observe_music(&mut self, view: &View<'_>) {
        self.media.history.observe(
            view.library_revision as u32,
            view.maps,
            self.media.status.map(|_| view.selected),
        );
    }

    pub fn notify(&mut self, message: String) {
        if !message.trim().is_empty() {
            self.media.entries.truncate(49);
            self.media.entries.push_front(message);
        }
    }
    pub fn set_transport(&mut self, status: Option<(f64, f64, bool)>) {
        self.media.status = status;
    }
    /// Beat and loudness of the song playing now, for the main menu.
    pub fn set_music(
        &mut self,
        beat: Option<ritsu_contracts::home::Beat>,
        levels: [f32; crate::BARS],
    ) {
        self.media.beat = beat;
        self.media.levels.0 = levels;
    }
    pub fn take_transport(&mut self) -> Option<Transport> {
        self.media.request.take()
    }
    pub(crate) fn observe_error(&mut self, error: Option<&str>) {
        if self.media.last_error.as_deref() != error {
            self.media.last_error = error.map(str::to_owned);
            if let Some(e) = error {
                self.notify(e.to_owned())
            }
        }
    }
}
fn same(a: &MapInfo, b: &MapInfo) -> bool {
    match (&a.catalogue.set_id, &b.catalogue.set_id) {
        (Some(x), Some(y)) if !x.is_empty() && x != "0" && x != "-1" => x == y,
        _ => a.artist == b.artist && a.title == b.title,
    }
}
fn tracks(maps: &[MapInfo], i: usize, prev: bool) -> impl Iterator<Item = usize> + '_ {
    (1..maps.len()).map(move |d| {
        if prev {
            (i + maps.len() - d) % maps.len()
        } else {
            (i + d) % maps.len()
        }
    })
}
pub fn next_track(maps: &[MapInfo], i: usize, prev: bool) -> Option<usize> {
    let current = maps.get(i)?;
    tracks(maps, i, prev).find(|&j| !same(current, &maps[j]))
}
#[test]
fn notification_history_is_bounded_and_repeated_frames_do_not_duplicate_errors() {
    let mut client = crate::Client::default();
    for n in 0..55 {
        client.notify(n.to_string());
    }
    client.observe_error(Some("load failed"));
    client.observe_error(Some("load failed"));
    assert_eq!(client.media.entries.len(), 50);
    assert_eq!(client.media.entries[0], "load failed");
    assert_eq!(client.media.entries[1], "54");
    client.set_transport(Some((12.3, 95., true)));
    client.media.request = Some(Transport::Seek(27.));
    assert!(matches!(
        client.take_transport(),
        Some(Transport::Seek(27.))
    ));
    assert!(client.take_transport().is_none());
}
fn clock(t: f64) -> String {
    let t = t as u64;
    format!("{}:{:02}", t / 60, t % 60)
}
pub(crate) struct Panel<'a, 'v> {
    pub media: &'a mut Media,
    pub view: &'a View<'v>,
    pub action: &'a mut Action,
}
impl Panel<'_, '_> {
    pub fn notifications(&mut self, ui: &mut Ui) {
        let list = &mut self.media.entries;
        if list.is_empty() {
            ui.label("No recent notifications");
            return;
        }
        if ui.button("Clear all").clicked() {
            list.clear();
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for msg in list {
                ui.separator();
                ui.add(egui::Label::new(msg.as_str()).wrap());
                ui.add_space(8.);
            }
        });
    }
    pub fn music(&mut self, ui: &mut Ui, s: f32) {
        let maps = self.view.maps;
        let i = self.view.selected;
        let Some(now) = maps.get(i) else {
            ui.label("No beatmap selected");
            return;
        };
        ui.label(RichText::new(&now.title).size(16. * s).strong());
        ui.label(&now.artist);
        let status = self.media.status;
        if let Some((mut t, len, _)) = status {
            ui.spacing_mut().slider_width = ui.available_width();
            let response = ui.add(egui::Slider::new(&mut t, 0.0..=len).show_value(false));
            if response.changed() {
                self.media.request = Some(Transport::Seek(t));
            }
            ui.label(format!("{}   /   {}", clock(t), clock(len)));
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        } else {
            ui.weak("Audio unavailable or loading");
        }
        ui.horizontal(|ui| {
            for (dir, label) in [
                (Some(true), "Previous"),
                (
                    None,
                    if status.is_some_and(|p| p.2) {
                        "Play"
                    } else {
                        "Pause"
                    },
                ),
                (Some(false), "Next"),
            ] {
                let previous = if dir == Some(true) {
                    self.media.history.previous(maps, i)
                } else {
                    None
                };
                let target = previous.or_else(|| dir.and_then(|prev| next_track(maps, i, prev)));
                if ui
                    .add_enabled(
                        if dir.is_none() {
                            status.is_some()
                        } else {
                            target.is_some()
                        },
                        egui::Button::new(label).min_size(egui::vec2(73. * s, 28. * s)),
                    )
                    .clicked()
                {
                    if let Some(j) = target {
                        self.media.history.returning =
                            previous.filter(|&j| self.media.history.playing != Some(j));
                        self.media.request = Some(Transport::Start);
                        *self.action = Action::Select(j)
                    } else {
                        self.media.request = Some(Transport::Toggle)
                    }
                }
            }
        });
        ui.separator();
        ui.label(RichText::new("Up next").strong().color(crate::theme::PINK));
        let mut seen = vec![i];
        for j in tracks(maps, i, false) {
            if seen.iter().any(|&k| same(&maps[k], &maps[j])) {
                continue;
            }
            seen.push(j);
            if ui
                .add(
                    egui::Button::new(format!("{}  ·  {}", maps[j].title, maps[j].artist))
                        .truncate()
                        .frame(false),
                )
                .clicked()
            {
                self.media.history.returning = None;
                self.media.request = Some(Transport::Start);
                *self.action = Action::Select(j)
            }
            if seen.len() == 6 {
                break;
            }
        }
        if seen.len() == 1 {
            ui.weak("No other tracks");
        }
    }
}
