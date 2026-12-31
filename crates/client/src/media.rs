pub(crate) mod player;
pub(crate) mod playlist;
#[cfg(test)]
mod tests;
use crate::notices::About;
use ritsu_contracts::{Action, MapInfo, View};
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Transport {
    Start,
    Toggle,
    Seek(f64),
}
/// The master volume, from the top bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Volume {
    Set(f32),
    Mute,
    /// Loud enough to hear the music again.
    Restore,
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
    pub(crate) volume: Option<Volume>,
    pub(crate) muted: bool,
    playlist: playlist::Playlist,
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

    /// Something happened: a card in the corner, then the list of the bell.
    pub fn notify(&mut self, message: String) {
        self.notices.add(About::Message(message), false);
    }
    pub fn reload_ready(&mut self, ready: bool) {
        self.notices.reload_requested = false;
        if ready {
            self.notices.add(About::Reload, false);
        } else if let Some(id) = self
            .notices
            .list()
            .iter()
            .find(|n| n.about == About::Reload)
            .map(|n| n.id)
        {
            self.notices.remove(id);
        }
    }
    pub fn take_reload_request(&mut self) -> bool {
        std::mem::take(&mut self.notices.reload_requested)
    }
    pub fn update_ready(&mut self, version: &str, remind: bool) {
        self.notices.update_ready(version, remind);
    }
    pub fn take_update_restart(&mut self) -> bool {
        std::mem::take(&mut self.notices.restart_update)
    }
    /// The player already sees it on the screen: only in the list.
    pub fn note(&mut self, message: String) {
        self.notices.add(About::Message(message), true);
    }
    /// Only passes in the corner.
    pub fn say(&mut self, text: String) {
        self.notices.say(text);
    }
    /// Something went wrong.
    pub fn warn(&mut self, message: String) {
        self.notices.add(About::Problem(message), false);
    }
    /// A map starts, and its music cannot be heard.
    /// The last plays were regularly early or late.
    pub fn advise_offset(&mut self, advice: ritsu_contracts::profiles::advice::Advice) {
        self.notices.add(About::Offset(advice), false);
    }
    /// After an error in the middle of a frame: the main menu, with nothing
    /// open over it.
    pub fn recover(&mut self) {
        self.settings = Default::default();
        self.data_source.open = false;
        self.clients.open = false;
        self.mods = Default::default();
        self.song.mods_open = false;
        self.close_queue();
        self.next = None;
        self.errand = None;
        self.asked = None;
        self.open_menu();
        self.notices.add(About::Crash, false);
    }
    /// What is on the screen, for the file about an error.
    pub fn place(&self) -> String {
        let open = [
            ("menu", self.is_home()),
            ("profile", self.profile_open()),
            ("library", self.library_open()),
            ("catalogue", self.catalogue_open()),
            ("settings", self.settings_open()),
            ("mods", self.choosing_mods()),
            ("score", self.scores.open.is_some()),
        ];
        let open = open.iter().filter(|(_, open)| *open).map(|(name, _)| *name);
        format!("open {}", open.collect::<Vec<_>>().join(", "))
    }
    pub fn warn_silence(&mut self) {
        self.notices.add(About::Silence, false);
    }
    /// Notices that the player did not see yet.
    pub fn unread(&self) -> usize {
        self.notices.unread()
    }
    pub fn take_volume(&mut self) -> Option<Volume> {
        self.media.volume.take()
    }
    /// What the notice about silence offers.
    pub fn restore_volume(&mut self) {
        self.media.volume = Some(Volume::Restore);
    }
    /// A dialog waits for an answer.
    pub fn asks(&self) -> bool {
        self.menu.confirming_exit()
    }
    /// The search of Song Select leaves no beatmap.
    pub fn finds_nothing(&self) -> bool {
        self.in_selection() && !self.search.is_empty() && self.song.empty
    }
    pub fn set_muted(&mut self, muted: bool) {
        self.media.muted = muted;
    }

    /// Keeps the playing order in step with the library and its collections.
    fn follow_songs(&mut self, view: &View<'_>) {
        self.media.playlist.update(
            view.library_revision as u32,
            view.maps,
            &self.search_index.named,
            view.selected,
            view.settings.bar.shuffle,
        );
    }
    /// The song after this one, when it ends.
    pub fn next_song(
        &mut self,
        maps: &[MapInfo],
        revision: u64,
        selected: usize,
        shuffle: bool,
    ) -> Option<usize> {
        let named = &self.search_index.named;
        let list = &mut self.media.playlist;
        list.update(revision as u32, maps, named, selected, shuffle);
        list.step(maps, selected, false)
    }
    fn has_other_songs(&self, view: &View<'_>) -> bool {
        self.media
            .playlist
            .step(view.maps, view.selected, false)
            .is_some()
    }
    /// The next song, or the one before. Five seconds in, going back starts
    /// the current one again.
    pub(crate) fn change_song(&mut self, view: &View<'_>, back: bool, action: &mut Action) {
        self.follow_songs(view);
        let selected = view.selected;
        if back && self.media.status.is_some_and(|(at, ..)| at >= 5.) {
            self.media.request = Some(Transport::Start);
            return;
        }
        let heard = back
            .then(|| self.media.history.previous(view.maps, selected))
            .flatten();
        let next = heard.or_else(|| self.media.playlist.step(view.maps, selected, back));
        if let Some(next) = next {
            self.media.start(next, selected, action);
            let history = &mut self.media.history;
            history.returning = heard.filter(|&i| history.playing != Some(i));
        }
    }
    pub fn set_transport(&mut self, status: Option<(f64, f64, bool)>) {
        self.media.status = status;
    }
    /// Seconds, length and whether it is paused.
    pub fn transport(&self) -> Option<(f64, f64, bool)> {
        self.media.status
    }
    pub fn ask_transport(&mut self, what: Transport) {
        self.media.request = Some(what);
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
                self.warn(e.to_owned());
            }
        }
    }
}
impl Media {
    /// Of the song playing now, in seconds.
    pub(crate) fn position(&self) -> Option<f64> {
        self.status.map(|status| status.0)
    }
    pub(crate) fn request(&mut self, what: Transport) {
        self.request = Some(what);
    }
    /// Nothing to hear.
    pub(crate) fn still(&self) -> bool {
        self.status.is_none_or(|(_, _, paused)| paused)
    }
    /// Plays this row from its beginning.
    fn start(&mut self, row: usize, selected: usize, action: &mut Action) {
        self.history.returning = None;
        self.request = Some(Transport::Start);
        if row != selected {
            *action = Action::Select(row);
        }
    }
}
fn same(a: &MapInfo, b: &MapInfo) -> bool {
    match (&a.catalogue.set_id, &b.catalogue.set_id) {
        (Some(x), Some(y)) if !x.is_empty() && x != "0" && x != "-1" => x == y,
        _ => a.artist == b.artist && a.title == b.title,
    }
}
