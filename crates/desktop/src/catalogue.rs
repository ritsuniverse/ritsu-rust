//! Mirrors RitsuCatalogueSources.cs and RitsuUserAgent.cs. No credentials or arbitrary URLs.
use crate::{App, Library};
use reqwest::{blocking::Client, Url};
use ritsu_contracts::{catalogue::*, profiles::Ruleset};
use serde::Deserialize;
use std::{
    collections::HashSet,
    fs,
    io::{Read, Seek},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        Arc,
    },
    thread::JoinHandle,
    time::Duration,
};

const TORII: &str = "https://api.toriinova.com/api/v2/beatmapsets";
const HINAI: &str = "https://mirror.hinamizawa.ai";
const SAYOBOT: &str = "dl.sayobot.cn";
const NEKOHA: &str = "mirror.nekoha.moe";
type Result<T> = std::result::Result<T, String>;
type Job = JoinHandle<Result<()>>;
#[derive(Default)]
pub(super) struct Worker {
    job: Option<Job>,
    progress: Arc<Progress>,
    import: Option<(String, JoinHandle<Result<Option<String>>>)>,
    scan: Option<Scan>,
    revision: Option<u64>,
    /// Something arrived since the last reading.
    fresh: bool,
    /// Mark and name of the archives imported since then.
    imported: Vec<(String, String)>,
}
/// Reads the downloaded beatmaps again, with what arrived before it started.
struct Scan {
    revision: u64,
    fresh: bool,
    imported: Vec<(String, String)>,
    job: JoinHandle<Result<(Library, Option<crate::sources::Found>)>>,
}
/// Shared with the download on its way.
#[derive(Default)]
pub(crate) struct Progress {
    done: AtomicU32,
    stop: AtomicBool,
}
impl Progress {
    fn done(&self) -> f32 {
        f32::from_bits(self.done.load(Ordering::Relaxed))
    }
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

impl App {
    pub(super) fn catalogue_busy(&self) -> bool {
        self.catalogue.job.is_some() || self.catalogue.import.is_some()
    }
    pub(super) fn import_osz(&mut self, path: PathBuf) {
        if self.catalogue_busy() {
            self.ui
                .warn("Wait for the current catalogue or import operation.".into());
            return;
        }
        let profile = self.lib.dir.clone();
        let installed = self
            .lib
            .ids
            .iter()
            .filter(|id| !id.is_empty())
            .cloned()
            .collect();
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        self.ui
            .say(ritsu_lang::fill("notice.importing", &[("title", &name)]));
        self.catalogue.import = Some((
            name.into_owned(),
            std::thread::spawn(move || import_local(&profile, &path, &installed)),
        ));
    }
    pub(super) fn catalogue_request(&mut self, req: Request) {
        if let Request::Search(query, cursor) = req {
            self.discover.search(query, cursor);
            return;
        }
        if self.catalogue_busy() {
            self.ui
                .catalogue_result(Err("Please wait for the current operation.".into()));
            return;
        }
        if matches!(req, Request::Similar | Request::Page) {
            let page = matches!(req, Request::Page);
            let result = self
                .browser_library()
                .source(self.browser_selected())
                .and_then(|path| public_id(&path))
                .and_then(|id| {
                    crate::open_browser(if page {
                        crate::Site::Osu(id)
                    } else {
                        crate::Site::Similar(id)
                    })
                });
            self.ui.catalogue_notice(match result {
                Ok(()) if page => "Opened the beatmap in your browser".to_owned(),
                Ok(()) => "Opened recommendations in your browser".to_owned(),
                Err(error) => error,
            });
            return;
        }
        let dir = self.lib.dir.clone();
        let progress = Arc::new(Progress::default());
        self.catalogue.progress = progress.clone();
        self.catalogue.job = Some(std::thread::spawn(move || execute(req, &dir, &progress)));
    }

    /// For captures: a download that stays where it is.
    pub(super) fn sleep_as_download(&mut self, done: f32) {
        let progress = Progress::default();
        progress.done.store(done.to_bits(), Ordering::Relaxed);
        self.catalogue.progress = Arc::new(progress);
        self.catalogue.job = Some(std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(60));
            Ok(())
        }));
    }

    pub(super) fn poll_catalogue(&mut self) {
        let w = &mut self.catalogue;
        if self.ui.take_download_stop() {
            w.progress.stop.store(true, Ordering::Relaxed);
        }
        if let Some((name, job)) = w.import.take_if(|(_, job)| job.is_finished()) {
            match job
                .join()
                .unwrap_or_else(|_| Err("Import interrupted".into()))
            {
                Ok(mark) => {
                    w.fresh = true;
                    w.revision = None;
                    w.imported.push((mark.unwrap_or_default(), name));
                }
                Err(e) => self.ui.warn(format!(".osz · {e}")),
            }
        }
        if w.job.as_ref().is_some_and(|j| j.is_finished()) {
            let result = w
                .job
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Catalogue interrupted".into()));
            if result.is_ok() {
                w.fresh = true;
                w.revision = None;
            }
            self.ui.catalogue_result(result);
        }
        if let Some(mut scan) = w.scan.take_if(|scan| scan.job.is_finished()) {
            if scan.revision != self.link.revision {
                // The library changed meanwhile: announced by the next one.
                w.fresh |= scan.fresh;
                scan.imported.append(&mut w.imported);
                w.imported = scan.imported;
            } else {
                match scan
                    .job
                    .join()
                    .unwrap_or_else(|_| Err("Import interrupted".into()))
                {
                    Ok((extra, others)) => {
                        // Native-only archives leave the standard library unchanged.
                        let mut added = append(&mut self.lib, extra);
                        if let Some(found) = others {
                            added |= self.sources_found(found);
                        }
                        let w = &mut self.catalogue;
                        if scan.fresh || added {
                            self.loader.invalidate();
                            self.link.revision += 1;
                            if w.revision == Some(scan.revision) {
                                w.revision = Some(self.link.revision);
                            }
                        }
                        if scan.fresh {
                            for (mark, name) in &mut scan.imported {
                                let set = Some(mark.as_str());
                                let mut maps = self.lib.maps.iter();
                                if let Some(map) =
                                    maps.find(|map| map.catalogue.set_id.as_deref() == set)
                                {
                                    name.clone_from(&map.title);
                                }
                            }
                            self.ui.library_ready(scan.imported);
                        }
                    }
                    Err(e) => self.ui.warn(e),
                }
            }
        }
        // They join the library once the main one is there.
        let others = !self.lib.merged && !self.sources.is_empty() && !self.link.busy();
        let w = &mut self.catalogue;
        if w.scan.is_none() && (others || w.revision != Some(self.link.revision)) {
            let profile = self.lib.dir.clone();
            let others = others.then(|| {
                for state in &mut self.sources {
                    state.reading = true;
                }
                let roots: Vec<_> = self.sources.iter().map(|s| s.path.clone()).collect();
                (roots, crate::sources::Known::new(&self.lib))
            });
            w.revision = Some(self.link.revision);
            w.scan = Some(Scan {
                revision: self.link.revision,
                fresh: std::mem::take(&mut w.fresh),
                imported: std::mem::take(&mut w.imported),
                job: std::thread::spawn(move || {
                    let mut lib = Library::new(profile.clone());
                    let root = profile.join("downloads");
                    // Empty while the first set is on its way.
                    let any = fs::read_dir(&root).is_ok_and(|mut list| list.next().is_some());
                    if any {
                        check_root(&profile, &root)?;
                        if let Err(e) = lib.scan(&root) {
                            if crate::native_maps::ids(&root)?.is_empty() {
                                return Err(e);
                            }
                        }
                    }
                    let others = others
                        .map(|(roots, known)| {
                            crate::sources::gather(&profile, &roots, known, &lib.files)
                        })
                        .transpose()?;
                    Ok((lib, others))
                }),
            });
        }
        let busy = w.job.is_some() || w.import.is_some() || w.scan.is_some();
        self.ui.set_download(busy, w.progress.done());
    }
}

// An archive can wrap its difficulties inside a subfolder.
pub(super) fn download_set(root: &Path, path: &Path) -> Option<String> {
    let folder = path.strip_prefix(root).ok()?.iter().next()?.to_str()?;
    Some(format!("download-{folder}"))
}

pub(super) fn append(lib: &mut Library, extra: Library) -> bool {
    let before = lib.files.len();
    let downloads = extra.dir.join("downloads").canonicalize().ok();
    let seen: HashSet<_> = lib.files.iter().cloned().collect();
    let mut ids: HashSet<_> = lib
        .ids
        .iter()
        .filter(|id| !id.is_empty())
        .cloned()
        .collect();
    for (((path, mut map), id), cover) in extra
        .files
        .into_iter()
        .zip(extra.maps)
        .zip(extra.ids)
        .zip(extra.covers)
    {
        if seen.contains(&path) {
            continue;
        }
        map.catalogue.set_id = downloads
            .as_deref()
            .and_then(|root| download_set(root, &path));
        // Keep catalogue IDs addressable, but hide repeated difficulties in local sets.
        if !ids.insert(id.clone())
            && map
                .catalogue
                .set_id
                .as_deref()
                .is_some_and(|s| s.starts_with("download-osz-"))
        {
            continue;
        }
        lib.files.push(path);
        lib.maps.push(map);
        lib.ids.push(id);
        lib.covers.push(cover);
    }
    before != lib.files.len()
}

// SoloSongSelect.GetSimilarBeatmapsUrl uses a difficulty ID, never a set ID.
fn public_id(path: &Path) -> Result<i32> {
    let file = fs::File::open(path).map_err(err)?;
    let mut bytes = vec![];
    file.take((16 << 20) + 1)
        .read_to_end(&mut bytes)
        .map_err(err)?;
    if bytes.len() > 16 << 20 {
        return Err("Beatmap file too large".into());
    }
    let metadata =
        rosu_map::from_bytes::<rosu_map::section::metadata::Metadata>(&bytes).map_err(err)?;
    let id = metadata.beatmap_id;
    if id <= 0 {
        return Err("This difficulty has no public beatmap ID".into());
    }
    Ok(id)
}

fn download_url(source: Source, id: u64, video: bool) -> Url {
    let url = match source {
        Source::Torii => format!("{TORII}/{id}/download?noVideo={}", u8::from(!video)),
        _ => format!(
            "{HINAI}/api/d/{id}{}",
            if video { "" } else { "?noVideo=1" }
        ),
    };
    Url::parse(&url).unwrap()
}

pub(super) fn catalogue_client(seconds: u64) -> Result<Client> {
    Client::builder()
        .user_agent("Ritsu/local (+https://github.com/Azuuryy/ritsu)")
        .referer(false)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if followed(attempt.previous(), attempt.url()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(seconds))
        .build()
        .map_err(err)
}

/// An answer can send elsewhere on the same site. A download from Torii can
/// also go on to Nekoha, or to Sayobot, which then picks one of its servers.
fn followed(previous: &[Url], url: &Url) -> bool {
    let (Some(first), Some(last)) = (previous.first(), previous.last()) else {
        return false;
    };
    let usual = url.port_or_known_default() == Some(443);
    let host = url.host_str().unwrap_or_default();
    let download = first.as_str().starts_with(TORII) && first.path().ends_with("/download");
    let sayobot = |host: &str| host.ends_with(".sayobot.cn");
    previous.len() <= 4
        && url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && (usual && first.host_str() == Some(host)
            || download && usual && [SAYOBOT, NEKOHA].contains(&host)
            || download && sayobot(host) && last.host_str().is_some_and(sayobot))
}

fn execute(req: Request, dir: &Path, progress: &Progress) -> Result<()> {
    if let Request::Download(_, id) | Request::DownloadVideo(_, id) = &req {
        let root = dir.join("downloads");
        if root.exists() {
            check_root(dir, &root)?;
            if root.join(id.to_string()).try_exists().map_err(err)? {
                return Err("Already downloaded".into());
            }
        }
    }
    let client = catalogue_client(120)?;
    let source = match &req {
        Request::Download(s, _) | Request::DownloadVideo(s, _) => *s,
        _ => return Err("Browser action only".into()),
    };
    let (id, video) = match req {
        Request::Download(_, id) => (id, false),
        Request::DownloadVideo(_, id) => (id, true),
        _ => return Err("Browser action only".into()),
    };
    let sources: &[Source] = match source {
        Source::Auto => &[Source::Torii, Source::Hinai],
        Source::Torii => &[Source::Torii],
        Source::Hinai => &[Source::Hinai],
    };
    const MOST: u64 = 256 << 20;
    insist(
        sources,
        PAUSE,
        progress,
        move |source| open(&client, download_url(source, id, video), MOST),
        |reply| {
            let mut file = tempfile::tempfile().map_err(err)?;
            let length = reply.content_length();
            progress.done.store(0, Ordering::Relaxed);
            receive(reply, length, &mut file, MOST, progress)?;
            file.rewind().map_err(err)?;
            let origin = if video {
                Origin::CatalogueVideo(id)
            } else {
                Origin::Catalogue(id)
            };
            install(dir, origin, file).map(|_| ())
        },
    )
}
/// Torii first gets a beatmap it does not have yet, for up to half a minute.
/// After this, the other one is asked too.
const PATIENCE: Duration = Duration::from_secs(2);

/// Between two rounds, when a source said that it was not ready.
const PAUSE: Duration = Duration::from_secs(2);
/// Torii sends to a site of someone else while it has no copy of its own.
/// Only Sayobot and Nekoha are followed: see `followed`.
const ELSEWHERE: &str = "This beatmap is not on the server yet";

/// Asks again, up to three rounds, when a source had a passing problem.
fn insist<R: Send + 'static>(
    sources: &[Source],
    pause: Duration,
    progress: &Progress,
    ask: impl Fn(Source) -> Result<R> + Send + Sync + 'static,
    mut take: impl FnMut(R) -> Result<()>,
) -> Result<()> {
    let ask = Arc::new(ask);
    for left in (0..3).rev() {
        let ask = ask.clone();
        let result = race(sources, PATIENCE, progress, move |s| ask(s), &mut take);
        let passing = |e: &String| e.contains(ELSEWHERE) || e.contains("HTTP 5");
        if left == 0 || !result.as_ref().is_err_and(passing) {
            return result;
        }
        let since = std::time::Instant::now();
        while since.elapsed() < pause && !progress.stopped() {
            std::thread::sleep(pause.min(Duration::from_millis(50)));
        }
    }
    unreachable!()
}

/// Takes the first answer that is good to the end. The next source is asked
/// when the ones before are slow or have failed. Giving up never waits.
fn race<R: Send + 'static>(
    sources: &[Source],
    patience: Duration,
    progress: &Progress,
    ask: impl Fn(Source) -> Result<R> + Send + Sync + 'static,
    mut take: impl FnMut(R) -> Result<()>,
) -> Result<()> {
    let ask = Arc::new(ask);
    let (tx, rx) = std::sync::mpsc::channel();
    let mut failed: Vec<Option<String>> = vec![None; sources.len()];
    let (mut asked, mut answers) = (0, 0);
    let mut since = std::time::Instant::now();
    loop {
        if progress.stopped() {
            return Err("Cancelled".into());
        }
        if asked < sources.len() && (answers == asked || since.elapsed() >= patience) {
            let (at, source) = (asked, sources[asked]);
            let (ask, tx) = (ask.clone(), tx.clone());
            std::thread::spawn(move || {
                // Nobody listens any more once another one has answered.
                let _ = tx.send((at, ask(source)));
            });
            asked += 1;
            since = std::time::Instant::now();
        }
        if let Ok((at, answer)) = rx.recv_timeout(Duration::from_millis(50)) {
            answers += 1;
            match answer.and_then(&mut take) {
                Ok(()) => return Ok(()),
                Err(e) => failed[at] = Some(e),
            }
        } else if answers == sources.len() {
            break;
        }
    }
    let failed: Vec<_> = failed.into_iter().flatten().collect();
    if failed.iter().all(|e| *e == failed[0]) {
        return Err(failed[0].clone());
    }
    let named = |(source, e): (&Source, &String)| match source {
        Source::Hinai => format!("Hinai · {e}"),
        _ => format!("Torii · {e}"),
    };
    let named: Vec<_> = sources.iter().zip(&failed).map(named).collect();
    Err(named.join(" / "))
}
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
pub(super) fn fetch(
    client: &Client,
    url: Url,
    out: &mut impl std::io::Write,
    max: u64,
    progress: &Progress,
) -> Result<()> {
    let reply = open(client, url, max)?;
    let length = reply.content_length();
    receive(reply, length, out, max, progress)
}
fn open(client: &Client, url: Url, max: u64) -> Result<reqwest::blocking::Response> {
    let r = client.get(url).send().map_err(|e| {
        if e.is_connect() || e.is_timeout() {
            UNREACHABLE.into()
        } else {
            err(e.without_url())
        }
    })?;
    if r.status().is_redirection() {
        return Err(ELSEWHERE.into());
    }
    if !r.status().is_success() {
        return Err(format!("HTTP {}", r.status()));
    }
    if r.content_length().is_some_and(|len| len > max) {
        return Err("Response too large".into());
    }
    Ok(r)
}
fn receive(
    mut from: impl Read,
    length: Option<u64>,
    out: &mut impl std::io::Write,
    max: u64,
    progress: &Progress,
) -> Result<()> {
    let mut buffer = vec![0; 64 << 10];
    let mut got = 0;
    loop {
        if progress.stopped() {
            return Err("Cancelled".into());
        }
        let count = match from.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(count) => count,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(err(e)),
        };
        got += count as u64;
        if got > max {
            return Err("Response too large".into());
        }
        out.write_all(&buffer[..count]).map_err(err)?;
        if let Some(length) = length.filter(|&length| length > 0) {
            let done = (got as f64 / length as f64) as f32;
            progress.done.store(done.to_bits(), Ordering::Relaxed);
        }
    }
}
fn mode_id(mode: Ruleset) -> u8 {
    match mode {
        Ruleset::Osu => 0,
        Ruleset::Taiko => 1,
        Ruleset::Catch => 2,
        Ruleset::Mania => 3,
    }
}

pub(super) fn search_url(source: Source, q: &Query, c: Option<&Cursor>) -> Url {
    let torii = source == Source::Torii;
    let mut url = Url::parse(&if torii {
        format!("{TORII}/search")
    } else {
        format!("{HINAI}/v3/osu/beatmaps/search/v2")
    })
    .unwrap();
    let mode = q.ruleset.map(|mode| mode_id(mode).to_string());
    let mut p = url.query_pairs_mut();
    p.append_pair(if torii { "q" } else { "query" }, q.text.trim());
    if let Some(mode) = &mode {
        p.append_pair(if torii { "m" } else { "mode" }, mode);
    }
    if torii {
        p.append_pair("s", q.status)
            .append_pair("nsfw", if q.explicit { "true" } else { "false" });
        if q.converts {
            p.append_pair("c", "converts");
        }
        if !q.torii {
            p.append_pair("hide_local", "true");
        }
        if !q.ai {
            p.append_pair("hide_ai", "true");
        }
    } else {
        p.append_pair("limit", "50")
            .append_pair("explicit", if q.explicit { "show" } else { "hide" });
        // It has no name for all those with a leaderboard: see `parse`.
        if !matches!(q.status, "any" | "leaderboard") {
            p.append_pair("status", q.status);
        }
    }
    for (value, name, other) in [(q.genre, "g", "genre"), (q.language, "l", "language")] {
        if value > 0 {
            p.append_pair(if torii { name } else { other }, &value.to_string());
        }
    }
    let extras = [(q.video, "video"), (q.storyboard, "storyboard")];
    let extras: Vec<_> = extras.iter().filter(|e| e.0).map(|e| e.1).collect();
    if !extras.is_empty() {
        let (name, between) = if torii { ("e", ".") } else { ("extra", ",") };
        p.append_pair(name, &extras.join(between));
    }
    let way = if q.ascending { "asc" } else { "desc" };
    p.append_pair("sort", &format!("{}_{way}", q.sort));
    if let Some(Cursor(_, v)) = c {
        p.append_pair(if torii { "cursor_string" } else { "page" }, v);
    }
    drop(p);
    url
}
/// Addresses made here from a number: nothing received is ever followed.
pub(super) fn cover_url(media: Media) -> Url {
    let id = media.id;
    let url = match (media.source, media.local) {
        (Source::Hinai, _) => format!("{HINAI}/v3/osu/beatmaps/cover/{id}?type=card@2x"),
        (_, true) => format!("https://api.toriinova.com/file/beatmapsets/{id}/covers/card@2x.jpg"),
        _ => format!("{TORII}/{id}/covers/card@2x.jpg"),
    };
    Url::parse(&url).unwrap()
}
pub(super) fn extract_url(media: Media) -> Url {
    let id = media.id;
    let url = match media.source {
        Source::Hinai => format!("{HINAI}/v3/osu/music/preview/{id}"),
        _ => format!("https://api.toriinova.com/api/private/audio/beatmapset/{id}"),
    };
    Url::parse(&url).unwrap()
}
pub(super) fn hinai_status() -> Url {
    Url::parse(&format!("{HINAI}/api/status")).unwrap()
}
#[derive(Deserialize)]
struct Listing {
    beatmapsets: Vec<Raw>,
    cursor_string: Option<String>,
    total: Option<u64>,
}
#[derive(Deserialize)]
struct Raw {
    id: u64,
    title: String,
    artist: String,
    creator: String,
    status: String,
    beatmaps: Vec<Difficulty>,
    #[serde(default)]
    is_local: bool,
}
#[derive(Deserialize)]
struct Difficulty {
    mode: Option<String>,
    mode_int: Option<u8>,
    difficulty_rating: f32,
    version: String,
    #[serde(default)]
    total_length: u32,
    bpm: Option<f64>,
}
impl Difficulty {
    fn ruleset(&self) -> Option<Ruleset> {
        Some(match (self.mode_int, self.mode.as_deref()) {
            (Some(0), _) | (None, Some("osu")) => Ruleset::Osu,
            (Some(1), _) | (None, Some("taiko")) => Ruleset::Taiko,
            (Some(2), _) | (None, Some("fruits" | "catch")) => Ruleset::Catch,
            (Some(3), _) | (None, Some("mania")) => Ruleset::Mania,
            _ => return None,
        })
    }
}
fn status(name: &str) -> Option<i32> {
    Some(match name {
        "graveyard" => -2,
        "wip" => -1,
        "pending" => 0,
        "ranked" => 1,
        "approved" => 2,
        "qualified" => 3,
        "loved" => 4,
        _ => return None,
    })
}
pub(super) fn parse(bytes: &[u8], source: Source, q: &Query, c: Option<&Cursor>) -> Result<Page> {
    let raw: Listing = serde_json::from_slice(bytes).map_err(err)?;
    let next = if source == Source::Torii {
        raw.cursor_string
            .filter(|v| !v.is_empty() && c.is_none_or(|old| old.1 != *v))
    } else if raw.beatmapsets.is_empty() {
        None
    } else {
        Some((c.and_then(|v| v.1.parse::<u32>().ok()).unwrap_or_default() + 1).to_string())
    };
    let mut sets = vec![];
    for row in raw.beatmapsets {
        let status = status(&row.status);
        if q.status == "leaderboard" && status.is_none_or(|status| status < 1) {
            continue;
        }
        let (mut seconds, mut bpm) = (0, 0.);
        let mut charts = vec![];
        for chart in row.beatmaps {
            let Some(mode) = chart.ruleset() else {
                continue;
            };
            let wanted = q
                .ruleset
                .is_none_or(|wanted| wanted == mode || q.converts && mode == Ruleset::Osu);
            if !wanted {
                continue;
            }
            seconds = seconds.max(chart.total_length);
            bpm = chart.bpm.filter(|bpm| bpm.is_finite()).unwrap_or(bpm);
            charts.push(Chart {
                name: chart.version,
                stars: f64::from(chart.difficulty_rating),
                mode,
            });
        }
        if charts.is_empty() {
            continue;
        }
        charts.sort_by(|a, b| a.stars.total_cmp(&b.stars));
        sets.push(Set {
            id: row.id,
            title: row.title,
            artist: row.artist,
            creator: row.creator,
            status,
            charts,
            seconds,
            bpm,
            media: Media {
                source,
                id: row.id,
                local: row.is_local,
            },
        });
    }
    Ok(Page {
        source,
        sets,
        next: next.map(|v| Cursor(source, v)),
        total: raw.total,
    })
}

pub(super) fn check_root(dir: &Path, root: &Path) -> Result<()> {
    if root.canonicalize().map_err(err)? != dir.canonicalize().map_err(err)?.join("downloads") {
        return Err("Invalid downloads folder".into());
    }
    Ok(())
}
enum Origin<'a> {
    Catalogue(u64),
    CatalogueVideo(u64),
    Local(&'a HashSet<String>, bool),
}
pub(super) fn drop_archive(
    dir: &Path,
    path: &Path,
    installed: &HashSet<String>,
) -> Result<Option<Library>> {
    let file = fs::File::open(path).map_err(err)?;
    if file.metadata().map_err(err)?.len() > 256 << 20 {
        return Err("Archive exceeds 256 MiB".into());
    }
    let result = install(
        dir,
        Origin::Local(installed, true),
        std::io::BufReader::new(file),
    )?;
    let mut lib = Library::new(dir.into());
    match result {
        Installed::Folder(dest) => {
            lib.scan(&dest)?;
        }
        Installed::Existing(id) => lib.ids.push(id),
        Installed::Native => return Ok(None),
    }
    Ok(Some(lib))
}
/// Returns the mark of its beatmaps, unless they belong to another mode.
fn import_local(dir: &Path, path: &Path, installed: &HashSet<String>) -> Result<Option<String>> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("osz"))
        || !path.is_file()
    {
        return Err("Choose a local .osz file".into());
    }
    let file = fs::File::open(path).map_err(err)?;
    if file.metadata().map_err(err)?.len() > 256 << 20 {
        return Err("Archive exceeds 256 MiB".into());
    }
    let result = install(
        dir,
        Origin::Local(installed, false),
        std::io::BufReader::new(file),
    )?;
    Ok(match result {
        Installed::Folder(folder) => folder
            .file_name()
            .and_then(|name| name.to_str())
            .map(|name| format!("download-{name}")),
        Installed::Native | Installed::Existing(_) => None,
    })
}

#[derive(Debug)]
enum Installed {
    Native,
    Folder(PathBuf),
    Existing(String),
}
fn install(dir: &Path, origin: Origin<'_>, input: impl Read + Seek) -> Result<Installed> {
    let root = dir.join("downloads");
    fs::create_dir_all(&root).map_err(err)?;
    check_root(dir, &root)?;
    let stage = tempfile::tempdir_in(dir).map_err(err)?;
    let mut zip = zip::ZipArchive::new(input).map_err(err)?;
    if zip.len() > 5000 {
        return Err("Too many files".into());
    }
    // Local and catalogue sets may share one enclosing folder. Strip it
    // before applying the same single-component checks to every file.
    let wrapper = zip
        .root_dir(|p: &Path| {
            p.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("osu"))
        })
        .map_err(err)?;
    let mut budget = 512u64 << 20;
    for i in 0..zip.len() {
        let entry = zip.by_index(i).map_err(err)?;
        if entry.is_dir() {
            continue;
        }
        let path = entry.enclosed_name().ok_or("Unsafe archive path")?;
        let name = entry.name().map_err(err)?;
        if entry.is_symlink() || name.contains(['\\', ':']) || name.split('/').any(|p| p == "..") {
            continue;
        }
        let path = match &wrapper {
            Some(root) => {
                let Ok(path) = path.strip_prefix(root) else {
                    continue;
                };
                path
            }
            None => path.as_path(),
        };
        if path.components().count() != 1 {
            continue;
        }
        let path = Path::new(path.file_name().ok_or("Unsafe archive path")?);
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !matches!(
            ext.as_str(),
            "osu" | "mp3" | "wav" | "ogg" | "flac" | "jpg" | "jpeg" | "png"
        ) && !(matches!(origin, Origin::CatalogueVideo(_))
            && matches!(
                ext.as_str(),
                "mp4" | "avi" | "webm" | "mkv" | "flv" | "mov" | "wmv" | "mpeg" | "mpg"
            ))
        {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .split('.')
            .next()
            .unwrap_or("")
            .trim_end()
            .to_ascii_uppercase();
        if matches!(
            stem.as_str(),
            "CON" | "PRN" | "NUL" | "AUX" | "CONIN$" | "CONOUT$"
        ) || (stem.starts_with("LPT") && stem.len() == 4)
            || stem.starts_with("COM") && stem.len() == 4
        {
            continue;
        }
        let size = entry.size();
        budget = budget.checked_sub(size).ok_or("Archive too large")?;
        if size > 128 << 20 || (ext == "osu" && size > 16 << 20) {
            return Err("File too large".into());
        }
        let mut out = fs::File::create_new(stage.path().join(path)).map_err(err)?;
        if std::io::copy(&mut entry.take(size + 1), &mut out).map_err(err)? != size {
            return Err("Invalid file length".into());
        }
    }
    let mut staged = Library::new(dir.into());
    let standard = staged.scan(stage.path());
    let mut ids = crate::native_maps::ids(stage.path())?;
    if ids.is_empty() {
        standard?;
    }
    let native_only = staged.ids.is_empty();
    ids.extend(staged.ids);
    let dest = match origin {
        Origin::Catalogue(id) | Origin::CatalogueVideo(id) => root.join(id.to_string()),
        Origin::Local(installed, reveal) => {
            if ids.iter().all(|id| installed.contains(id)) {
                if let Some(id) = ids.first().filter(|_| reveal) {
                    return Ok(Installed::Existing(id.clone()));
                }
                return Err("Already in your library".into());
            }
            // Fixed-width chart IDs make the key independent of ZIP order, names and compression.
            ids.sort_unstable();
            ids.dedup();
            let hash = blake3::hash(ids.concat().as_bytes());
            root.join(format!("osz-{hash}"))
        }
    };
    if dest.try_exists().map_err(err)? {
        return Err("Already installed in this profile".into());
    }
    fs::rename(stage.path(), &dest).map_err(err)?;
    Ok(if native_only {
        Installed::Native
    } else {
        Installed::Folder(dest)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor as Bytes, Write};

    #[test]
    fn similar_uses_public_difficulty_id_only() {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join("test.osu");
        for id in ["-1", "0", "11&token=bad", "37"] {
            fs::write(
                &file,
                format!("osu file format v14\n[Metadata]\nBeatmapSetID:12\nBeatmapID:{id}\n"),
            )
            .unwrap();
            let found = public_id(&file);
            if id == "37" {
                assert_eq!(found, Ok(37));
            } else {
                assert!(found.is_err());
            }
        }
    }

    #[test]
    fn a_slow_source_does_not_keep_a_download_waiting() {
        use std::sync::Mutex;
        const BOTH: [Source; 2] = [Source::Torii, Source::Hinai];
        const LONG: Duration = Duration::from_secs(20);
        let run = |torii: (u64, Result<u8>), hinai: Result<u8>, patience| {
            let asked = Arc::new(Mutex::new(vec![]));
            let seen = asked.clone();
            let mut got = vec![];
            let result = race(
                &BOTH,
                patience,
                &Progress::default(),
                move |source| {
                    seen.lock().unwrap().push(source);
                    if source == Source::Torii {
                        std::thread::sleep(Duration::from_millis(torii.0));
                        return torii.1.clone();
                    }
                    hinai.clone()
                },
                |answer| {
                    got.push(answer);
                    // The end of this one never comes.
                    (answer != 9).then_some(()).ok_or("cut".into())
                },
            );
            let asked = asked.lock().unwrap().len();
            (result, got, asked)
        };
        let soon = Duration::from_millis(20);
        let start = std::time::Instant::now();
        assert_eq!(run((8000, Ok(1)), Ok(2), soon), (Ok(()), vec![2], 2));
        assert!(start.elapsed() < Duration::from_secs(4));
        // The other one is left alone when the first is quick.
        assert_eq!(run((0, Ok(1)), Ok(2), LONG), (Ok(()), vec![1], 1));
        // It takes over at once from one that fails, even halfway.
        assert_eq!(run((0, Err("no".into())), Ok(2), LONG).0, Ok(()));
        assert_eq!(run((0, Ok(9)), Ok(2), LONG), (Ok(()), vec![9, 2], 2));
        assert!(start.elapsed() < Duration::from_secs(8));
        let failed = run((0, Err("HTTP 503".into())), Err("HTTP 404".into()), LONG);
        assert_eq!(failed.0, Err("Torii · HTTP 503 / Hinai · HTTP 404".into()));
        let gone = || Err(UNREACHABLE.to_owned());
        assert_eq!(run((0, gone()), gone(), LONG).0, Err(UNREACHABLE.into()));
    }

    #[test]
    fn a_source_that_is_not_ready_is_asked_again() {
        use std::sync::atomic::AtomicUsize;
        let run = |answers: &'static [&'static str]| {
            let count = Arc::new(AtomicUsize::new(0));
            let asked = count.clone();
            let result = insist(
                &[Source::Torii],
                Duration::from_millis(5),
                &Progress::default(),
                move |_| match answers[asked.fetch_add(1, Ordering::Relaxed)] {
                    "" => Ok(()),
                    e => Err(e.to_string()),
                },
                |()| Ok(()),
            );
            (result, count.load(Ordering::Relaxed))
        };
        assert_eq!(run(&[ELSEWHERE, ""]), (Ok(()), 2));
        assert_eq!(
            run(&["HTTP 503 Service Unavailable", ELSEWHERE, ""]),
            (Ok(()), 3)
        );
        let never = ["HTTP 500 Internal Server Error"; 4];
        let never: &'static [&'static str] = Box::leak(Box::new(never));
        assert_eq!(run(never), (Err(never[0].into()), 3));
        // Asking again would not change these.
        assert_eq!(run(&["HTTP 404 Not Found", ""]).1, 1);
        assert_eq!(run(&["Response too large", ""]).1, 1);
    }

    #[test]
    fn a_redirect_to_another_site_is_not_followed() {
        use std::net::TcpListener;
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a", server.local_addr().unwrap());
        let job = std::thread::spawn(move || {
            let (mut s, _) = server.accept().unwrap();
            let _ = s.read(&mut [0; 2048]);
            s.write_all(b"HTTP/1.1 302 Found\r\nLocation: https://example.invalid/b\r\nContent-Length: 0\r\n\r\n")
                .unwrap();
        });
        let client = catalogue_client(5).unwrap();
        let reply = open(&client, Url::parse(&url).unwrap(), 9);
        assert_eq!(reply.err().as_deref(), Some(ELSEWHERE));
        job.join().unwrap();
    }

    #[test]
    fn a_download_from_torii_can_go_on_to_two_other_sites() {
        let url = |s: &str| Url::parse(s).unwrap();
        let torii = download_url(Source::Torii, 7, false);
        let sayobot = url("https://dl.sayobot.cn/beatmaps/download/novideo/7");
        let server = url("https://tc1.sayobot.cn:25225/beatmaps/0/7/novideo");
        let from_torii = [torii.clone()];
        let nekoha = url("https://mirror.nekoha.moe/api/beatmapsets/7/download?noVideo=1");
        assert!(followed(&from_torii, &sayobot));
        assert!(followed(&from_torii, &nekoha));
        assert!(followed(&[torii.clone(), sayobot.clone()], &server));
        assert!(followed(
            &from_torii,
            &url("https://api.toriinova.com/file/cache/beatmapsets/7.osz")
        ));
        for other in [
            "http://mirror.nekoha.moe/api/beatmapsets/7/download",
            "https://nekoha.moe/api/beatmapsets/7/download",
            "https://example.com/7",
            "http://dl.sayobot.cn/beatmaps/download/novideo/7",
            "https://dl.sayobot.cn:25225/beatmaps/download/novideo/7",
            "https://a@dl.sayobot.cn/beatmaps/download/novideo/7",
            "https://dl.sayobot.cn.example.com/7",
            "https://evilsayobot.cn/7",
            server.as_str(),
        ] {
            assert!(!followed(&from_torii, &url(other)), "{other}");
        }
        // Sayobot only sends to its own servers, still in https.
        let from_sayobot = [torii, sayobot.clone()];
        for other in ["https://example.com/7", "http://tc1.sayobot.cn:25225/7"] {
            assert!(!followed(&from_sayobot, &url(other)), "{other}");
        }
        // Searches, covers and hinai have no reason to go there.
        let search = search_url(Source::Torii, &Query::default(), None);
        for first in [search, download_url(Source::Hinai, 7, false)] {
            assert!(!followed(std::slice::from_ref(&first), &sayobot));
            assert!(!followed(&[first], &nekoha));
        }
    }

    #[test]
    fn giving_up_does_not_wait_for_the_answer() {
        let progress = Progress::default();
        progress.stop.store(true, Ordering::Relaxed);
        let start = std::time::Instant::now();
        let slow = |_| {
            std::thread::sleep(Duration::from_secs(8));
            Ok(())
        };
        let result = race(&[Source::Torii], PATIENCE, &progress, slow, |()| Ok(()));
        assert_eq!(result, Err("Cancelled".into()));
        assert!(start.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn video_requests_follow_each_mirror() {
        for provider in [Source::Torii, Source::Hinai] {
            assert_eq!(download_url(provider, 7, false).query(), Some("noVideo=1"));
        }
        assert_eq!(
            download_url(Source::Torii, 7, true).query(),
            Some("noVideo=0")
        );
        assert_eq!(
            download_url(Source::Hinai, 7, true).as_str(),
            format!("{HINAI}/api/d/7")
        );
    }

    #[test]
    fn provider_mode_and_mixed_set_difficulties_follow_query() {
        let listing = br#"{"beatmapsets":[{"id":42,"artist":"A","title":"T","creator":"C","status":"loved","beatmaps":[
            {"mode":"osu","difficulty_rating":1.0,"version":"Normal"},
            {"mode_int":1,"difficulty_rating":2.0,"version":"Oni"},
            {"mode":"fruits","difficulty_rating":3.0,"version":"Rain"},
            {"mode":"mania","difficulty_rating":4.0,"version":"4K"}
        ]}]}"#;
        for (ruleset, id, label) in [
            (Ruleset::Osu, "0", "Normal"),
            (Ruleset::Taiko, "1", "Oni"),
            (Ruleset::Catch, "2", "Rain"),
            (Ruleset::Mania, "3", "4K"),
        ] {
            let query = Query {
                ruleset: Some(ruleset),
                ..Default::default()
            };
            for (provider, key) in [(Source::Torii, "m"), (Source::Hinai, "mode")] {
                let url = search_url(provider, &query, None);
                assert!(url.query_pairs().any(|(k, v)| k == key && v == id));
                let page = parse(listing, provider, &query, None).unwrap();
                assert_eq!(page.sets[0].charts.len(), 1);
                assert_eq!(page.sets[0].charts[0].name, label);
                assert_eq!(page.sets[0].status, Some(4));
            }
        }
    }

    #[test]
    fn native_download_refreshes_browser_and_preserves_nested_set_identity() {
        let tmp = tempfile::tempdir().unwrap();
        let profile = tmp.path().join("profile");
        let mut app = App::new(profile.clone(), None).unwrap();
        let before = app.link.revision;
        let standard = app.lib.files.clone();
        let map = include_str!("../../../fixtures/pulse.osu").replace("Mode: 0", "Mode: 1");
        install(
            &profile,
            Origin::Catalogue(77),
            pack("Nested/map.osu", "Nested/pulse.wav", map.as_bytes()),
        )
        .unwrap();
        app.catalogue.job = Some(std::thread::spawn(|| Ok(())));
        let start = std::time::Instant::now();
        loop {
            app.poll_catalogue();
            if !app.catalogue_busy() && app.catalogue.scan.is_none() {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(app.link.revision > before);
        assert_eq!(app.lib.files, standard);
        let rows = crate::taiko_maps::scan(&profile, None, None).unwrap();
        assert_eq!(
            rows[0].info.catalogue.set_id.as_deref(),
            Some("download-77")
        );
    }

    #[test]
    fn provider_cursor_and_filters() {
        let q = Query {
            text: "A & B".into(),
            status: "ranked",
            ..Default::default()
        };
        let page = parse(
            br#"{"beatmapsets":[],"cursor_string":"a&b=c"}"#,
            Source::Torii,
            &q,
            None,
        )
        .unwrap();
        let url = search_url(Source::Torii, &q, page.next.as_ref());
        assert!(url.as_str().contains("q=A+%26+B&m=0&s=ranked&nsfw=false"));
        assert!(url.as_str().contains("sort=ranked_desc"));
        assert!(url.as_str().ends_with("cursor_string=a%26b%3Dc"));
        let page=parse(br#"{"beatmapsets":[{"id":7,"title":"Title","artist":"Artist","creator":"Mapper","status":"ranked","beatmaps":[{"mode":"osu","difficulty_rating":3.0,"version":"Normal"},{"mode_int":1,"difficulty_rating":4.0,"version":"Taiko"}]}]}"#, Source::Hinai,&q,None).unwrap();
        assert_eq!(page.sets[0].charts.len(), 1);
        let url = search_url(Source::Hinai, &q, page.next.as_ref());
        assert!(url.as_str().contains("&mode=0&"));
        assert!(url.as_str().contains("&explicit=hide&status=ranked&"));
        assert!(url.as_str().ends_with("page=1"));
        assert!(parse(
            br#"{"beatmapsets":[]}"#,
            Source::Hinai,
            &q,
            page.next.as_ref()
        )
        .unwrap()
        .next
        .is_none());
    }

    #[test]
    fn every_filter_reaches_the_server_that_knows_it() {
        let all = Query {
            ruleset: None,
            status: "leaderboard",
            sort: "title",
            ascending: true,
            genre: 3,
            language: 2,
            video: true,
            storyboard: true,
            converts: true,
            torii: false,
            ai: false,
            ..Default::default()
        };
        let torii = search_url(Source::Torii, &all, None);
        let query = "q=&s=leaderboard&nsfw=false&c=converts&hide_local=true&hide_ai=true\
            &g=3&l=2&e=video.storyboard&sort=title_asc";
        assert_eq!(torii.query(), Some(query));
        let hinai = search_url(Source::Hinai, &all, None);
        let query = "query=&limit=50&explicit=hide&genre=3&language=2\
            &extra=video%2Cstoryboard&sort=title_asc";
        assert_eq!(hinai.query(), Some(query));
    }

    #[test]
    fn a_set_says_all_that_its_card_shows() {
        let listing = br#"{"beatmapsets":[
            {"id":9,"artist":"A","title":"T","creator":"C","status":"pending","beatmaps":[
                {"mode":"osu","difficulty_rating":1.0,"version":"Normal"}]},
            {"id":8,"artist":"A","title":"T","creator":"C","status":"approved","is_local":true,"beatmaps":[
                {"mode":"osu","difficulty_rating":5.25,"version":"Hard","total_length":90,"bpm":180.0},
                {"mode":"osu","difficulty_rating":2.0,"version":"Easy","total_length":88,"bpm":180.0},
                {"mode":"mania","difficulty_rating":4.0,"version":"4K","total_length":90,"bpm":180.0}]}]}"#;
        let every = Query {
            ruleset: None,
            ..Default::default()
        };
        let page = parse(listing, Source::Torii, &every, None).unwrap();
        // A pending set has no leaderboard.
        assert_eq!(page.sets.len(), 1);
        let set = &page.sets[0];
        let names: Vec<_> = set.charts.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Easy", "4K", "Hard"]);
        assert_eq!((set.status, set.seconds, set.bpm), (Some(2), 90, 180.));
        assert_eq!(
            cover_url(set.media).as_str(),
            "https://api.toriinova.com/file/beatmapsets/8/covers/card@2x.jpg"
        );
        let converts = Query {
            ruleset: Some(Ruleset::Mania),
            converts: true,
            ..Default::default()
        };
        let page = parse(listing, Source::Torii, &converts, None).unwrap();
        assert_eq!(page.sets[0].charts.len(), 3);
    }
    fn archive(name: &str) -> Bytes<Vec<u8>> {
        pack(
            name,
            "pulse.wav",
            include_bytes!("../../../fixtures/pulse.osu"),
        )
    }
    fn pack(name: &str, audio: &str, chart: &[u8]) -> Bytes<Vec<u8>> {
        let mut zip = zip::ZipWriter::new(Bytes::new(Vec::new()));
        for (path, data) in [
            (name, chart),
            (audio, b"sample"),
            ("ignored.exe", b"ignored"),
            ("clip.mp4", b"dummy"),
        ] {
            zip.start_file(path, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap()
    }
    #[test]
    fn native_catch_archive_is_indexed_once_even_with_a_disconnected_source() {
        let tmp = tempfile::tempdir().unwrap();
        let profile = tmp.path().join("profile");
        let archive = tmp.path().join("map.osz");
        let map = include_str!("../../../fixtures/pulse.osu").replace("Mode: 0", "Mode: 2");
        fs::write(
            &archive,
            pack("Catch.osu", "pulse.wav", map.as_bytes()).into_inner(),
        )
        .unwrap();
        assert!(drop_archive(&profile, &archive, &HashSet::new())
            .unwrap()
            .is_none());
        let rows =
            crate::catch_maps::scan(&profile, Some(&tmp.path().join("missing")), None).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].read().unwrap(), map.as_bytes());
        assert!(crate::taiko_maps::single(&rows[0].path).is_none());
        assert!(crate::catch_maps::single(&rows[0].path).is_some());
        assert!(crate::taiko_maps::scan(&profile, None, None)
            .unwrap()
            .is_empty());
        assert_eq!(
            crate::catch_maps::scan(&profile, None, Some(&profile.join("downloads")))
                .unwrap()
                .len(),
            1
        );
        assert!(import_local(&profile, &archive, &HashSet::new()).is_err());
        assert!(Library::new(profile.clone())
            .scan(&profile.join("downloads"))
            .is_err());
    }
    #[test]
    fn native_taiko_archive_stays_out_of_standard_library() {
        let tmp = tempfile::tempdir().unwrap();
        let profile = tmp.path().join("profile");
        let archive = tmp.path().join("map.osz");
        let map = include_str!("../../../fixtures/pulse.osu").replace("Mode: 0", "Mode: 1");
        let data = pack("Native.osu", "pulse.wav", map.as_bytes()).into_inner();
        fs::write(&archive, &data).unwrap();
        assert!(drop_archive(&profile, &archive, &HashSet::new())
            .unwrap()
            .is_none());
        let rows = crate::taiko_maps::scan(&profile, None, None).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].read().unwrap(), map.as_bytes());
        assert_eq!(fs::read(&archive).unwrap(), data);
        assert!(import_local(&profile, &archive, &HashSet::new()).is_err());
        assert!(Library::new(profile.clone())
            .scan(&profile.join("downloads"))
            .is_err());
    }
    #[test]
    fn local_set_persists_and_deduplicates_by_playable_chart() {
        let tmp = tempfile::tempdir().unwrap();
        let profile = tmp.path().join("profile");
        let source = tmp.path().join("set.OSZ");
        let data = pack(
            "Wrapper/Hard.osu",
            "Wrapper/pulse.wav",
            include_bytes!("../../../fixtures/pulse.osu"),
        )
        .into_inner();
        fs::write(&source, &data).unwrap();
        import_local(&profile, &source, &HashSet::new()).unwrap();
        assert_eq!(fs::read(&source).unwrap(), data);
        let mut extra = Library::new(profile.clone());
        extra.scan(&profile.join("downloads")).unwrap();
        assert_eq!(extra.files.len(), 1);
        assert!(extra.files[0].ends_with("Hard.osu"));
        extra.load_chart(0).unwrap();
        let other = tmp.path().join("renamed.osz");
        fs::write(&other, archive("renamed.osu").into_inner()).unwrap();
        assert!(import_local(&profile, &other, &HashSet::new())
            .unwrap_err()
            .contains("Already installed"));
        let installed = extra.ids.into_iter().collect();
        let fresh = tmp.path().join("fresh");
        assert!(import_local(&fresh, &other, &installed)
            .unwrap_err()
            .contains("Already in your library"));
        assert_eq!(fs::read_dir(profile.join("downloads")).unwrap().count(), 1);
        assert_eq!(fs::read_dir(fresh.join("downloads")).unwrap().count(), 0);
    }

    #[test]
    fn a_download_reports_its_part_done_and_stops_on_request() {
        let progress = Progress::default();
        let data = vec![7; 100_000];
        let mut out = vec![];
        receive(&data[..], Some(200_000), &mut out, 1 << 20, &progress).unwrap();
        assert_eq!(out, data);
        assert!((progress.done() - 0.5).abs() < 0.001);
        assert!(receive(&data[..], None, &mut vec![], 99_999, &progress).is_err());
        progress.stop.store(true, Ordering::Relaxed);
        out.clear();
        assert!(receive(&data[..], None, &mut out, 1 << 20, &progress).is_err());
        assert!(out.is_empty());
    }

    #[test]
    fn a_server_that_does_not_answer_is_said_in_plain_words() {
        // A port of this computer that nothing listens to any more.
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .unwrap()
            .port();
        let client = Client::builder().no_proxy().build().unwrap();
        let url = Url::parse(&format!("http://127.0.0.1:{port}/")).unwrap();
        let answer = fetch(&client, url, &mut vec![], 100, &Progress::default());
        assert_eq!(answer, Err(UNREACHABLE.into()));
    }

    #[test]
    fn only_what_just_arrived_is_announced() {
        let tmp = tempfile::tempdir().unwrap();
        let profile = tmp.path().join("profile");
        let source = tmp.path().join("set.osz");
        fs::write(&source, archive("pulse.osu").into_inner()).unwrap();
        for first in [true, false] {
            let mut app = App::new(profile.clone(), None).unwrap();
            // Without it, the archive is one of the bundled beatmaps.
            app.lib.ids.iter_mut().for_each(String::clear);
            if first {
                app.import_osz(source.clone());
            }
            let start = std::time::Instant::now();
            loop {
                app.poll_catalogue();
                if !app.catalogue_busy() && app.catalogue.scan.is_none() {
                    break;
                }
                assert!(start.elapsed() < Duration::from_secs(10));
                std::thread::sleep(Duration::from_millis(2));
            }
            assert_eq!(app.ui.unread(), usize::from(first), "first {first}");
        }
    }

    #[test]
    fn local_import_refreshes_a_linked_library_and_survives_restart() {
        let tmp = tempfile::tempdir().unwrap();
        let profile = tmp.path().join("profile");
        let store = tmp.path().join("lazer-files");
        fs::create_dir(&store).unwrap();
        let row = serde_json::json!({"map":"aa".repeat(32),"audio":"bb".repeat(32),"hits":[null,null,null,null],"background":null,"artist":"Ritsu","title":"Linked","creator":"","version":"Hard","count":16,"duration_ms":13000});
        let source = tmp.path().join("set.osz");
        fs::write(&source, archive("pulse.osu").into_inner()).unwrap();
        for first in [true, false] {
            let mut app = App::new(profile.clone(), None).unwrap();
            app.lib =
                crate::lazer::from_rows(profile.clone(), store.clone(), row.to_string().as_bytes())
                    .unwrap();
            if first {
                app.import_osz(source.clone());
                assert!(app.catalogue_busy());
            }
            let start = std::time::Instant::now();
            loop {
                app.poll_catalogue();
                if !app.catalogue_busy() && app.catalogue.scan.is_none() {
                    break;
                }
                assert!(start.elapsed() < Duration::from_secs(10));
                std::thread::sleep(Duration::from_millis(2));
            }
            assert_eq!(app.lib.files.len(), 2);
            assert!(app.lib.linked_for(0).is_some());
            assert!(app.lib.linked_for(1).is_none());
            app.lib.load_chart(1).unwrap();
            assert_eq!(fs::read_dir(&store).unwrap().count(), 0);
        }
    }

    #[test]
    fn local_import_rejects_bad_inputs_without_publishing_a_set() {
        let tmp = tempfile::tempdir().unwrap();
        let profile = tmp.path().join("profile");
        for (name, data) in [
            ("wrong.zip", archive("map.osu").into_inner()),
            ("broken.osz", vec![0; 20]),
            ("escape.osz", archive("../escape.osu").into_inner()),
            (
                "missing.osz",
                pack(
                    "map.osu",
                    "other.wav",
                    include_bytes!("../../../fixtures/pulse.osu"),
                )
                .into_inner(),
            ),
        ] {
            let path = tmp.path().join(name);
            fs::write(&path, data).unwrap();
            assert!(import_local(&profile, &path, &HashSet::new()).is_err());
        }
        assert!(!profile.join("escape.osu").exists());
        assert_eq!(fs::read_dir(profile.join("downloads")).unwrap().count(), 0);
        assert_eq!(fs::read_dir(profile).unwrap().count(), 1);
    }

    #[test]
    fn catalogue_video_is_opt_in_and_does_not_expand_executable_allowlist() {
        let temp = tempfile::tempdir().unwrap();
        install(temp.path(), Origin::CatalogueVideo(7), archive("pulse.osu")).unwrap();
        assert!(temp.path().join("downloads/7/clip.mp4").exists());
        assert!(!temp.path().join("downloads/7/ignored.exe").exists());
    }
    #[test]
    fn profile_import_is_atomic_and_deduplicated() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        assert!(install(dir, Origin::Catalogue(7), archive("../escape.osu")).is_err());
        assert!(!dir.join("escape.osu").exists());
        assert!(!dir.join("downloads/7").exists());
        install(dir, Origin::Catalogue(7), archive("pulse.osu")).unwrap();
        assert!(!dir.join("downloads/7/ignored.exe").exists());
        assert!(!dir.join("downloads/7/clip.mp4").exists());
        assert!(install(dir, Origin::Catalogue(7), archive("overwritten.osu")).is_err());
        let mut lib = Library::new(dir.into());
        for expected in [true, false] {
            let mut extra = Library::new(dir.into());
            extra.scan(&dir.join("downloads")).unwrap();
            assert_eq!(append(&mut lib, extra), expected);
        }
        assert_eq!(lib.maps.len(), 1);
        lib.selection(0).unwrap().load_chart(0).unwrap();
    }
    fn live(source: Source, cursor: Option<&Cursor>) -> Page {
        let q = Query {
            source,
            text: "freedom dive".into(),
            status: "any",
            ..Default::default()
        };
        let mut bytes = vec![];
        let client = catalogue_client(20).unwrap();
        let url = search_url(source, &q, cursor);
        fetch(&client, url, &mut bytes, 16 << 20, &Progress::default()).unwrap();
        parse(&bytes, source, &q, cursor).unwrap()
    }
    #[test]
    #[ignore = "contacts the two configured catalogues"]
    fn live_search() {
        for source in [Source::Torii, Source::Hinai] {
            let page = live(source, None);
            assert!(!page.sets.is_empty());
            assert!(page.next.is_some());
            let second = live(source, page.next.as_ref());
            // Torii starts each page with its own beatmaps.
            let known = |set: &Set| page.sets.iter().any(|old| old.id == set.id);
            assert!(second.sets.iter().any(|set| !known(set)), "{source:?}");
            let mut bytes = vec![];
            let client = catalogue_client(20).unwrap();
            let url = cover_url(page.sets[0].media);
            fetch(&client, url, &mut bytes, 4 << 20, &Progress::default()).unwrap();
            assert!(ritsu_client::Cover::decode(&bytes).is_some(), "{source:?}");
        }
    }
    #[test]
    #[ignore = "contacts the two configured catalogues"]
    fn live_catalogue() {
        for source in [Source::Torii, Source::Hinai] {
            let temp = tempfile::tempdir().unwrap();
            let set = live(source, None).sets[0].id;
            let request = Request::Download(source, set);
            execute(request, temp.path(), &Progress::default()).unwrap();
        }
    }
}
