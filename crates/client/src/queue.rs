//! The play queue: one panel over Song Select and the main menu, which go on
//! behind it. Follows the C# client's RitsuQueuePanel (MIT) and the approved
//! preview. It only reports what is asked, desktop owns the queue.
mod panel;
mod rows;
pub(crate) use panel::{icon, line};

use super::*;
use crate::{carousel::thumbnails::Cache, presentation::lazer::Cover, song_select};
use egui::{Area, Id, LayerId, Order, Rect, Sense};
use panel::{Ask, Facts, Frame, Look};
pub(crate) use ritsu_contracts::QueueAction as Command;
use ritsu_contracts::{QueueLabel, interface::Slot, picked::Picked, twitch};
use ritsu_framework::ui::{escape, motion};
use ritsu_lang::tr;

#[derive(Default)]
pub(super) struct State {
    pub open: bool,
    pub items: Vec<Option<usize>>,
    labels: Vec<QueueLabel>,
    running: bool,
    saved: Vec<(String, usize)>,
    look: Look,
    covers: Cache,
    /// The screen it was opened on: it closes with it, except when one of its
    /// rows leads elsewhere.
    home: bool,
    follow: bool,
}

const LAYER: &str = "ritsu-queue";

impl Client {
    pub fn command_queue(&self) -> &[Option<usize>] {
        &self.queue.items
    }
    pub fn queue_is_open(&self) -> bool {
        self.queue.open
    }
    pub fn open_queue(&mut self) {
        self.queue.open = true;
        self.queue.home = self.home;
    }
    pub(super) fn toggle_queue(&mut self) {
        if self.queue.open {
            self.close_queue();
        } else {
            self.open_queue();
        }
    }
    /// The next beatmap starts.
    pub fn close_queue(&mut self) {
        self.queue.open = false;
        self.queue.look = Look::default();
    }
    /// What could not be done.
    pub fn queue_message(&mut self, message: String) {
        self.say(message);
    }
    /// What was done, unless the open panel already shows it.
    pub fn queue_done(&mut self, message: String) {
        if !self.queue.open {
            self.say(message);
        }
    }
    pub fn set_queue(
        &mut self,
        items: Vec<Option<usize>>,
        labels: Vec<QueueLabel>,
        running: bool,
        saved: Vec<(String, usize)>,
    ) {
        self.queue.items = items;
        self.queue.labels = labels;
        self.queue.running = running;
        self.queue.saved = saved;
    }
    pub fn reveal_difficulty(&mut self, index: usize) {
        self.home = false;
        self.close_library();
        if self.search_index.position(index).is_none() {
            self.search.clear();
            self.search_index.show_all();
        }
    }

    /// The pointer is over the panel: the wheel is not for the volume.
    pub(super) fn over_queue(&self, ctx: &Context) -> bool {
        let at = ctx.input(|i| i.pointer.hover_pos());
        let over = at.and_then(|at| ctx.layer_id_at(at));
        self.queue.open && over == Some(layer())
    }

    /// Before the screen, which then gets the keys that are left.
    pub(super) fn queue_panel(&mut self, ctx: &Context, view: &View<'_>) -> Action {
        let elsewhere = self.settings_open()
            || self.data_source.open
            || self.profile_open()
            || self.song.modal();
        if self.queue.home != self.home {
            self.queue.home = self.home;
            self.queue.open &= std::mem::take(&mut self.queue.follow);
        }
        if elsewhere && !self.settings_open() {
            self.queue.open = false;
        }
        let shown = motion::toggle(ctx, Id::new("queue-shown"), self.queue.open, 0.12);
        if shown <= 0. || elsewhere {
            return Action::None;
        }
        let revision = view.library_revision as u32;
        self.queue.covers.poll(ctx, revision);
        let library = self.library_open();
        let listed = !self.home && !self.song.empty;
        let selected = if library {
            self.shelf.chosen()
        } else {
            listed.then_some(view.selected)
        };
        let chosen = selected.filter(|_| !view.lazer_busy);
        let chosen = chosen.and_then(|row| Some((row, view.maps.get(row)?)));
        let cover = self.heading.cover(0.);
        let facts = Facts {
            maps: view.maps,
            items: &self.queue.items,
            labels: &self.queue.labels,
            running: self.queue.running,
            saved: &self.queue.saved,
            home: self.home && !library,
            chosen,
            cover: cover.map(|(_, texture)| Cover::of(&texture)),
            now: self.picked(view),
            twitch: &self.settings.host.twitch,
            rules: &view.settings.twitch,
            busy: view.lazer_busy,
        };
        let screen = ctx.screen_rect();
        let bar = if self.home || library {
            topbar::height(ctx)
        } else {
            topbar::selection_height(ctx, view.settings.interface.placement(Slot::TopBar))
        };
        let look = &mut self.queue.look;
        let frame = Frame::new(screen, bar, song_select::unit(screen), &facts, look);
        let open = self.queue.open;
        // The newest thing closes first: a drag, a name being typed, the panel.
        let back = open && escape(ctx, Id::new(LAYER));
        if back && !look.cancel() {
            self.queue.open = false;
        }
        let covers = &mut self.queue.covers;
        let asked = Area::new(Id::new(LAYER))
            .order(Order::Middle)
            .fixed_pos(frame.panel.min)
            .constrain(false)
            .default_size(frame.panel.size())
            .fade_in(false)
            .interactable(open)
            .sense(Sense::click())
            .show(ctx, |ui| {
                ui.set_min_size(frame.panel.size());
                ui.set_opacity(shown);
                if view.lazer_busy {
                    ui.disable();
                }
                panel::show(ui, &frame, look, covers, &facts)
            })
            .inner;
        match asked.filter(|_| open) {
            None => Action::None,
            Some(Ask::Shut) => {
                self.queue.open = false;
                Action::None
            }
            Some(ask @ (Ask::Settings | Ask::Channel)) => {
                let mut settings = view.settings.clone();
                // Its field is only there when the chat is read.
                settings.twitch.enabled |= matches!(ask, Ask::Channel);
                self.open_settings(&settings);
                self.select_settings_category("twitch");
                Action::None
            }
            Some(Ask::Copy(link)) => {
                ctx.copy_text(link);
                self.say(tr("queue.copied").into());
                Action::None
            }
            Some(Ask::Twitch(command)) => Action::Twitch(command),
            Some(Ask::Queue(command)) => {
                match command {
                    // In its place at once, desktop answers with the next frame.
                    Command::Move(from, to) => {
                        let item = self.queue.items.remove(from);
                        self.queue.items.insert(to, item);
                        let label = self.queue.labels.remove(from);
                        self.queue.labels.insert(to, label);
                    }
                    Command::Reveal(_) => self.queue.follow = self.home,
                    _ => {}
                }
                // The one of the Library is not the one desktop knows.
                Action::Queue(match (command, chosen) {
                    (Command::Add, Some((row, _))) if library => Command::AddMany(vec![row]),
                    (Command::Next, Some((row, _))) if library => Command::First(row),
                    (command, _) => command,
                })
            }
        }
    }
}

fn layer() -> LayerId {
    LayerId::new(Order::Middle, Id::new(LAYER))
}
