//! The downloads. One at a time, whatever the screen. What the catalogues hold
//! is in `shelf::shop`.
use crate::notices::{About, Running};
use ritsu_contracts::{Action, MapInfo, catalogue::*, collections::Edit};

#[derive(Default)]
pub(super) struct Panel {
    arriving: Option<Download>,
    /// Part received, once the size is known.
    done: f32,
    /// Desktop is doing something else with the network or the library.
    busy: bool,
    /// The player gave up on the one arriving.
    cancelled: bool,
    stop: bool,
    /// Failures in a row.
    failures: u8,
    /// Arrived, but not in the library yet.
    landed: Vec<Download>,
    /// In the library, waiting for their collection: its number and their mark.
    filing: Vec<(u64, String)>,
    pending: std::collections::VecDeque<Download>,
}
impl super::Client {
    /// The end of a download.
    pub fn catalogue_result(&mut self, result: Result<(), String>) {
        let panel = &mut self.catalogue;
        let arriving = panel.arriving.take();
        let cancelled = std::mem::take(&mut panel.cancelled);
        panel.stop = false;
        panel.done = 0.;
        match result {
            Ok(()) => {
                panel.failures = 0;
                panel.landed.extend(arriving);
            }
            Err(_) if cancelled => {}
            Err(e) => {
                let Some(arriving) = arriving else {
                    self.warn(e);
                    return;
                };
                panel.failures += 1;
                let mut sets = vec![];
                // The others would only fail the same way.
                if panel.failures > 1 {
                    panel.failures = 0;
                    sets.extend(panel.pending.drain(..));
                }
                sets.push(arriving);
                self.notices.add(About::Failed { sets, reason: e }, false);
            }
        }
    }
    pub fn catalogue_notice(&mut self, message: String) {
        self.notices.say(message);
    }
}
impl super::Client {
    /// Every frame: whether desktop could start a download, and how far the
    /// current one is.
    pub fn set_download(&mut self, busy: bool, done: f32) {
        self.catalogue.busy = busy;
        self.catalogue.done = done;
    }
    /// Once, when the player gives up on the current download.
    pub fn take_download_stop(&mut self) -> bool {
        std::mem::take(&mut self.catalogue.stop)
    }
    /// The library was read again. `new` holds the mark and title of each set.
    pub fn library_ready(&mut self, mut new: Vec<(String, String)>) {
        let landed = std::mem::take(&mut self.catalogue.landed);
        let filed = landed.iter().filter_map(|d| Some((d.into?, d.set_id())));
        self.catalogue.filing.extend(filed);
        // Nothing is said of a collection when each one went to its own.
        let mut asked = landed.iter().map(|d| d.into);
        let into = asked.next().flatten();
        let into = into.filter(|id| asked.all(|other| other == Some(*id)));
        let rows = &self.search_index.named;
        let into = into.and_then(|id| rows.iter().find(|row| row.id == id));
        let mut into = into.map(|row| row.name.clone());
        let landed: Vec<_> = landed
            .iter()
            .map(|d| (d.set_id(), d.title.clone()))
            .collect();
        new.retain(|(id, _)| landed.iter().all(|(other, _)| id != other));
        for (sets, downloaded) in [(landed, true), (new, false)] {
            if !sets.is_empty() {
                let into = into.take().filter(|_| downloaded);
                let about = About::Ready {
                    sets,
                    downloaded,
                    into,
                };
                self.notices.add(about, false);
            }
        }
    }
    pub fn download(&mut self, sets: Vec<Download>) {
        self.catalogue.enqueue(sets);
    }
    pub(super) fn cancel_download(&mut self, id: u64) {
        let panel = &mut self.catalogue;
        if panel.arriving.as_ref().is_some_and(|d| d.id == id) {
            panel.cancelled = true;
            panel.stop = true;
        }
        panel.pending.retain(|d| d.id != id);
    }
    /// Downloads go on whatever the screen, one at a time.
    pub fn next_download(&mut self, library_busy: bool) -> Option<Request> {
        let panel = &mut self.catalogue;
        if library_busy || panel.busy {
            return None;
        }
        // Desktop did not hear of this one: what is under another page is
        // drawn without being followed.
        let again = panel.arriving.take().filter(|_| !panel.cancelled);
        panel.cancelled = false;
        let next = again.or_else(|| panel.pending.pop_front())?;
        panel.done = 0.;
        // Desktop starts it after this frame.
        panel.busy = true;
        Some(panel.arriving.insert(next).request())
    }
}
impl Panel {
    /// What was asked to go into a collection, once the library has it.
    pub(super) fn file(&mut self, maps: &[MapInfo], known: impl Fn(u64) -> bool) -> Action {
        self.filing.retain(|(node, _)| known(*node));
        for at in 0..self.filing.len() {
            let (node, mark) = &self.filing[at];
            let here = |map: &MapInfo| map.catalogue.set_id.as_deref() == Some(mark);
            let rows: Vec<_> = (0..maps.len()).filter(|&row| here(&maps[row])).collect();
            if !rows.is_empty() {
                let node = *node;
                self.filing.remove(at);
                return Action::Collection(Edit::Put(node, rows));
            }
        }
        Action::None
    }

    fn enqueue(&mut self, sets: Vec<Download>) {
        for set in sets {
            // One that was given up can be asked again before it has stopped.
            let arriving = self.arriving.iter().filter(|_| !self.cancelled);
            let known = self.pending.iter().chain(arriving);
            if known.into_iter().all(|other| other.id != set.id) {
                self.pending.push_back(set);
            }
        }
    }

    /// On their way, the current one first.
    pub(super) fn running(&self) -> Vec<Running> {
        let running = |set: &Download, done| Running {
            id: set.id,
            title: set.title.clone(),
            done,
        };
        let first = self.arriving.iter().filter(|_| !self.cancelled);
        first
            .map(|set| running(set, Some(self.done.clamp(0., 1.))))
            .chain(self.pending.iter().map(|set| running(set, None)))
            .collect()
    }

    /// Names of the sets still coming in, the current one first.
    pub(super) fn downloads(&self) -> Vec<String> {
        self.running().into_iter().map(|run| run.title).collect()
    }
}

#[cfg(test)]
fn set(id: u64) -> Download {
    Download {
        source: Source::Auto,
        id,
        video: false,
        title: format!("Song {id}"),
        into: None,
    }
}

#[test]
fn a_download_joins_its_collection_once_the_library_has_it() {
    let mut client = crate::Client::default();
    let into = |id, into| Download {
        into: Some(into),
        ..set(id)
    };
    client.download(vec![into(7, 3), into(8, 4)]);
    for _ in 0..2 {
        client.set_download(false, 0.);
        client.next_download(false);
        client.catalogue_result(Ok(()));
    }
    client.library_ready(vec![]);
    let map = |mark: &str| {
        let mut map = crate::song_select::tests::fixture_map();
        map.catalogue.set_id = Some(mark.into());
        map
    };
    // The collection of the second one was deleted meanwhile.
    let mut maps = vec![map("other")];
    let mut file = |maps: &[MapInfo]| client.catalogue.file(maps, |node| node == 3);
    assert!(matches!(file(&maps), Action::None));
    maps.extend([map("download-7"), map("download-8"), map("download-7")]);
    let Action::Collection(Edit::Put(3, rows)) = file(&maps) else {
        panic!("not filed");
    };
    assert_eq!(rows, [1, 3]);
    assert!(matches!(file(&maps), Action::None));
}

#[test]
fn a_download_nobody_started_is_asked_again() {
    let mut client = crate::Client::default();
    client.download(vec![set(7), set(8)]);
    for _ in 0..2 {
        // Desktop has nothing on its way.
        client.set_download(false, 0.);
        let asked = client.next_download(false);
        assert!(matches!(asked, Some(Request::Download(_, 7))));
        assert!(client.next_download(false).is_none(), "once a frame");
    }
    client.set_download(true, 0.2);
    assert!(client.next_download(false).is_none());
    // Given up, then wanted after all.
    client.cancel_download(7);
    client.download(vec![set(7)]);
    client.catalogue_result(Err("Cancelled".into()));
    client.set_download(false, 0.);
    let next = client.next_download(false);
    assert!(matches!(next, Some(Request::Download(_, 8))));
    client.catalogue_result(Ok(()));
    client.set_download(false, 0.);
    let next = client.next_download(false);
    assert!(matches!(next, Some(Request::Download(_, 7))));
}

#[test]
fn downloads_go_on_after_the_catalogue_closes() {
    let mut client = crate::Client::default();
    client.open_catalogue();
    client.download(vec![set(7), set(42), set(7)]);
    client.home();
    assert!(client.next_download(true).is_none());
    assert!(matches!(
        client.next_download(false),
        Some(Request::Download(_, 7))
    ));
    client.set_download(true, 0.25);
    assert!(client.next_download(false).is_none());
    let running = client.catalogue.running();
    assert_eq!(running.len(), 2);
    assert_eq!(
        (running[0].title.as_str(), running[0].done),
        ("Song 7", Some(0.25))
    );
    assert_eq!(
        (running[1].title.as_str(), running[1].done),
        ("Song 42", None)
    );
    assert_eq!(client.catalogue.downloads(), ["Song 7", "Song 42"]);
    client.catalogue_result(Ok(()));
    // Nothing to play before the library knows it.
    assert!(client.notices.list().is_empty());
    client.library_ready(vec![
        ("download-7".into(), "Song 7".into()),
        ("download-osz-1".into(), "Dropped".into()),
    ]);
    let about: Vec<_> = client
        .notices
        .list()
        .iter()
        .map(|n| n.about.clone())
        .collect();
    let ready = |id: &str, title: &str, downloaded| About::Ready {
        sets: vec![(id.into(), title.into())],
        downloaded,
        into: None,
    };
    assert_eq!(
        about,
        [
            ready("download-osz-1", "Dropped", false),
            ready("download-7", "Song 7", true)
        ]
    );
}

#[test]
fn two_failures_in_a_row_stop_the_others_and_all_can_be_tried_again() {
    let mut client = crate::Client::default();
    client.download((1..=4).map(set).collect());
    for id in 1..=2 {
        client.set_download(false, 0.);
        assert!(client.next_download(false).is_some(), "{id}");
        client.catalogue_result(Err(UNREACHABLE.into()));
    }
    assert!(client.catalogue.downloads().is_empty());
    assert_eq!(client.notices.list().len(), 1);
    let id = client.notices.list()[0].id;
    let Some(crate::notices::Follow::Retry(sets)) = client.notices.follow(id) else {
        panic!("nothing to try again");
    };
    assert_eq!(sets.iter().map(|d| d.id).collect::<Vec<_>>(), [1, 3, 4, 2]);
    // One failure alone lets the next one start.
    client.download(vec![set(1), set(3)]);
    client.set_download(false, 0.);
    client.next_download(false);
    client.catalogue_result(Err("HTTP 404".into()));
    assert_eq!(client.catalogue.downloads(), ["Song 3"]);
}

#[test]
fn a_cancelled_download_leaves_without_a_word() {
    let mut client = crate::Client::default();
    client.download(vec![set(1), set(2)]);
    client.next_download(false);
    client.cancel_download(2);
    assert!(!client.take_download_stop());
    client.cancel_download(1);
    assert!(client.catalogue.running().is_empty());
    assert!(client.take_download_stop() && !client.take_download_stop());
    client.catalogue_result(Err("Cancelled".into()));
    assert!(client.notices.list().is_empty());
}
