//! What the beatmap search shows: pages of results, covers and extracts. Asked
//! only while the player is on that screen, apart from the downloads, which go
//! on meanwhile. Follows RitsuCatalogueSources and RitsuCatalogueClient (MIT).
use crate::catalogue::{
    catalogue_client, cover_url, extract_url, fetch, hinai_status, parse, search_url, Progress,
};
use crate::App;
use ritsu_client::Cover;
use ritsu_contracts::catalogue::*;
use ritsu_framework::{preview::PreviewPlayer, Audio, Entrance, PreparedAudio};
use std::{
    io::Write,
    thread::JoinHandle,
    time::{Duration, Instant},
};

/// A catalogue that failed comes after the other for this long.
const PENALTY: Duration = Duration::from_secs(120);
/// Covers on their way at the same time.
const COVERS: usize = 6;
type Asked = (Query, Option<Cursor>);

#[derive(Default)]
pub(super) struct Worker {
    search: Option<(Asked, JoinHandle<Answer>)>,
    /// Asked while another search was running. Only the last one matters.
    next: Option<Asked>,
    health: Health,
    failed: Option<Instant>,
    ping: Option<JoinHandle<bool>>,
    covers: Vec<(Media, JoinHandle<Option<Cover>>)>,
    extract: Option<Extract>,
    /// Answers for the captures, which never use the network.
    pub staged: Option<Staged>,
}

pub(super) struct Staged {
    pub covers: Vec<std::path::PathBuf>,
    pub page: Result<Page, String>,
}

struct Answer {
    page: Result<Page, String>,
    /// The servers that were asked, and whether they answered.
    asked: Vec<(Source, bool)>,
}

struct Extract {
    media: Media,
    job: Option<JoinHandle<Result<PreparedAudio, String>>>,
    player: Option<(PreviewPlayer, Instant)>,
}

/// The servers to try, in order.
fn order(asked: Source, torii_failed: bool) -> Vec<Source> {
    match asked {
        Source::Auto if torii_failed => vec![Source::Hinai, Source::Torii],
        Source::Auto => vec![Source::Torii, Source::Hinai],
        one => vec![one],
    }
}

fn first(sources: Vec<Source>, get: impl Fn(Source) -> Result<Page, String>) -> Answer {
    let mut asked = vec![];
    let mut reason = String::new();
    for source in sources {
        match get(source) {
            Ok(page) => {
                asked.push((source, true));
                return Answer {
                    page: Ok(page),
                    asked,
                };
            }
            Err(error) => {
                asked.push((source, false));
                // One that answers badly says more than one out of reach.
                if reason.is_empty() || reason == UNREACHABLE {
                    reason = error;
                }
            }
        }
    }
    Answer {
        page: Err(reason),
        asked,
    }
}

fn get(url: reqwest::Url, seconds: u64, most: u64) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let client = catalogue_client(seconds)?;
    fetch(&client, url, &mut bytes, most, &Progress::default())?;
    Ok(bytes)
}

fn hear(media: Media) -> Result<PreparedAudio, String> {
    let bytes = get(extract_url(media), 20, 8 << 20)?;
    let mut file = tempfile::NamedTempFile::new().map_err(|e| e.to_string())?;
    file.write_all(&bytes).map_err(|e| e.to_string())?;
    let mut decoder = Audio::default();
    decoder.prepare_music(file.path())?;
    decoder.into_prepared()
}

impl Worker {
    pub fn search(&mut self, query: Query, cursor: Option<Cursor>) {
        self.next = Some((query, cursor));
        self.start();
    }

    fn start(&mut self) {
        if self.search.is_some() {
            return;
        }
        let Some(asked) = self.next.take() else {
            return;
        };
        if let Some(staged) = &self.staged {
            let page = staged.page.clone();
            let there = page.is_ok();
            self.health.hinai = Some(there);
            let answer = Answer {
                page,
                asked: vec![(Source::Torii, there)],
            };
            self.search = Some((asked, std::thread::spawn(move || answer)));
            return;
        }
        let (query, cursor) = asked.clone();
        let late = self.failed.is_some_and(|at| at.elapsed() < PENALTY);
        // A page comes from the server of the one before.
        let sources = match &cursor {
            Some(cursor) => vec![cursor.0],
            None => order(query.source, late),
        };
        let job = std::thread::spawn(move || {
            first(sources, |source| {
                let url = search_url(source, &query, cursor.as_ref());
                parse(&get(url, 20, 16 << 20)?, source, &query, cursor.as_ref())
            })
        });
        self.search = Some((asked, job));
        // The other one says if it is there, without a search.
        if self.health.hinai.is_none() && self.ping.is_none() {
            self.ping = Some(std::thread::spawn(|| {
                get(hinai_status(), 10, 1 << 20).is_ok()
            }));
        }
    }

    fn learn(&mut self, asked: &[(Source, bool)]) {
        for &(source, there) in asked {
            match source {
                Source::Hinai => self.health.hinai = Some(there),
                _ => {
                    self.health.torii = Some(there);
                    self.failed = (!there).then(Instant::now);
                }
            }
        }
    }
}

fn done<T>(job: &mut Option<JoinHandle<T>>) -> Option<std::thread::Result<T>> {
    let finished = job.take_if(|job| job.is_finished())?;
    Some(finished.join())
}

impl App {
    /// Before the songs of the library, which leave room for an extract.
    pub(super) fn discover_frame(&mut self, ctx: &egui::Context, audio: &mut Audio) {
        let worker = &mut self.discover;
        if let Some(((query, cursor), job)) = worker.search.take_if(|(_, job)| job.is_finished()) {
            let answer = job.join().unwrap_or_else(|_| Answer {
                page: Err("The search stopped".into()),
                asked: vec![],
            });
            worker.learn(&answer.asked);
            self.ui.catalogue_found(Found {
                query,
                more: cursor.is_some(),
                page: answer.page,
                health: worker.health,
            });
            worker.start();
        }
        if let Some(there) = done(&mut worker.ping) {
            worker.health.hinai = Some(there.unwrap_or(false));
            self.ui.catalogue_health(worker.health);
        }
        let (ready, coming): (Vec<_>, Vec<_>) = std::mem::take(&mut worker.covers)
            .into_iter()
            .partition(|(_, job)| job.is_finished());
        worker.covers = coming;
        for (media, job) in ready {
            let cover = job.join().ok().flatten();
            self.ui.set_catalogue_cover(ctx, media, cover);
        }
        let room = COVERS - worker.covers.len();
        for media in self.ui.take_catalogue_covers(room) {
            let staged = worker.staged.as_ref().map(|staged| {
                let at = media.id as usize % staged.covers.len();
                staged.covers[at].clone()
            });
            let job = std::thread::spawn(move || {
                let bytes = match staged {
                    Some(file) => std::fs::read(file).ok()?,
                    None => get(cover_url(media), 20, 4 << 20).ok()?,
                };
                Cover::decode(&bytes)
            });
            worker.covers.push((media, job));
        }
        let busy = worker.search.is_some() || !worker.covers.is_empty() || worker.ping.is_some();
        if busy {
            ctx.request_repaint_after(Duration::from_millis(32));
        }
        self.extract_frame(ctx, audio);
    }

    fn extract_frame(&mut self, ctx: &egui::Context, audio: &mut Audio) {
        let wanted = self.ui.listens();
        let now = &mut self.discover.extract;
        if now.as_ref().map(|extract| extract.media) != wanted {
            // It leaves with a fade.
            *now = wanted.map(|media| Extract {
                media,
                job: Some(std::thread::spawn(move || hear(media))),
                player: None,
            });
        }
        let Some(extract) = now else { return };
        ctx.request_repaint_after(Duration::from_millis(32));
        if let Some(ready) = done(&mut extract.job) {
            let ready = ready.unwrap_or_else(|_| Err("The extract stopped".into()));
            match ready.and_then(|music| audio.preview_music(&music, 0., Entrance::Change)) {
                Ok(player) => extract.player = Some((player, Instant::now())),
                Err(_) => return self.ui.stop_listening(true),
            }
        }
        if let Some((player, since)) = &extract.player {
            // The mixer would start it again.
            let (_, seconds, _) = player.position();
            if player.finished() || since.elapsed().as_secs_f64() >= seconds - 0.05 {
                self.ui.stop_listening(false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(source: Source) -> Page {
        Page {
            source,
            sets: vec![],
            next: None,
            total: None,
        }
    }

    #[test]
    fn the_other_server_answers_when_the_first_does_not() {
        let sources = order(Source::Auto, false);
        assert_eq!(sources, [Source::Torii, Source::Hinai]);
        let answer = first(sources, |source| match source {
            Source::Torii => Err(UNREACHABLE.into()),
            other => Ok(page(other)),
        });
        assert_eq!(answer.page.unwrap().source, Source::Hinai);
        let mut worker = Worker::default();
        worker.learn(&answer.asked);
        let health = Health {
            torii: Some(false),
            hinai: Some(true),
        };
        assert_eq!(worker.health, health);
        assert!(worker.failed.is_some());
        assert_eq!(order(Source::Auto, true)[0], Source::Hinai);
        // One chosen by the player is never replaced.
        assert_eq!(order(Source::Torii, true), [Source::Torii]);
        worker.learn(&[(Source::Torii, true)]);
        assert!(worker.failed.is_none());
    }

    #[test]
    fn the_reason_kept_is_the_one_that_says_something() {
        let answer = first(order(Source::Auto, false), |source| {
            Err(if source == Source::Torii {
                "HTTP 500".into()
            } else {
                UNREACHABLE.into()
            })
        });
        assert_eq!(answer.page.unwrap_err(), "HTTP 500");
    }

    #[test]
    fn only_the_last_search_waits_for_its_turn() {
        let mut worker = Worker::default();
        let idle = std::thread::spawn(|| Answer {
            page: Err(String::new()),
            asked: vec![],
        });
        worker.search = Some(((Query::default(), None), idle));
        for text in ["a", "ab", "abc"] {
            let query = Query {
                text: text.into(),
                ..Default::default()
            };
            worker.search(query, None);
        }
        assert_eq!(worker.next.unwrap().0.text, "abc");
    }

    #[test]
    #[ignore = "contacts both public catalogues"]
    fn live_search_cover_and_extract() {
        for source in [Source::Torii, Source::Hinai] {
            let query = Query {
                source,
                ..Default::default()
            };
            let url = search_url(source, &query, None);
            let bytes = get(url, 20, 16 << 20).unwrap();
            let page = parse(&bytes, source, &query, None).unwrap();
            assert!(page.sets.len() > 20, "{source:?}: {}", page.sets.len());
            let ends = [page.sets.first(), page.sets.last()];
            for set in ends.into_iter().flatten() {
                assert!(set.seconds > 0 && set.bpm > 0., "{set:?}");
                let cover = get(cover_url(set.media), 20, 4 << 20).unwrap();
                assert!(Cover::decode(&cover).is_some(), "{set:?}");
            }
            hear(page.sets[page.sets.len() - 1].media).unwrap();
        }
    }
}
