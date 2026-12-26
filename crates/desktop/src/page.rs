//! What the profile page shows, read on threads, and what it asks to change.
//! Banner framing follows LocalBannerFraming.cs (MIT).
use super::{atomic, preferences, profiles, speedrun, App, Audio, Context, Library};
use egui::ColorImage;
use profiles::native::{History, Sources};
use ritsu_contracts::{
    profiles::{
        page::{Ask, Card, Counting, Death, Kind, Reach, Rule, Section, Sheet},
        report::{Input, Map, Native, Report},
        Book, Edit, Play, Ruleset, PP_VERSION,
    },
    Action, LocalAction,
};
use std::{
    collections::{HashMap, HashSet},
    io::{Cursor, Read},
    path::{Path, PathBuf},
    sync::Arc,
    thread::{self, JoinHandle},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

mod banner;
mod recalculate;
mod sheet;
pub(super) use sheet::save as save_sheet;

/// Of the profile in use, in one mode.
struct Done {
    report: Arc<Report>,
    /// Where the plays of the other modes come from.
    history: Option<History>,
}
struct Others {
    cards: Vec<Card>,
    faces: Vec<(String, ColorImage)>,
}
#[derive(Default)]
pub(super) struct State {
    mode: Ruleset,
    reader: Option<JoinHandle<Result<Done, String>>>,
    others: Option<JoinHandle<Others>>,
    history: Option<History>,
    job: Option<JoinHandle<recalculate::Preview>>,
    /// The library the rows were worked out for.
    rows: Option<(u64, usize)>,
    /// Something changed what is shown.
    stale: bool,
    ready: bool,
    banner: bool,
    /// It was just chosen.
    fresh: bool,
}

fn now() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.unwrap_or_default().as_secs()
}

/// Rows of the library, by content or by the file name of a difficulty that
/// is not indexed yet.
struct Rows<'a> {
    ids: HashMap<&'a str, usize>,
    names: HashMap<&'a str, usize>,
}
impl<'a> Rows<'a> {
    fn new(library: &'a Library) -> Self {
        let mut rows = Self {
            ids: HashMap::new(),
            names: HashMap::new(),
        };
        for (i, id) in library.ids.iter().enumerate() {
            if !id.is_empty() {
                rows.ids.entry(id).or_insert(i);
            } else if let Some(name) = library.files.get(i).and_then(|f| f.file_name()) {
                if let Some(name) = name.to_str() {
                    rows.names.entry(name).or_insert(i);
                }
            }
        }
        rows
    }
    fn find(&self, map: &str, source: &str) -> Option<usize> {
        let named = || self.names.get(source).filter(|_| !source.is_empty());
        self.ids.get(map).or_else(named).copied()
    }
}

fn native(history: &History) -> Vec<Native> {
    let all = crate::mode_launch::mods(history.mode);
    let plays = history.book.plays.iter().enumerate();
    plays
        .map(|(i, play)| {
            let names = crate::native_hub::names(all, play.mods);
            let names = names.split(' ').filter(|name| *name != "NM");
            Native {
                mods: names.map(str::to_owned).collect(),
                grade: history.grades[i],
                failed: history.failed[i],
            }
        })
        .collect()
}
fn work_out(
    book: &Book,
    history: Option<History>,
    mode: Ruleset,
    maps: &HashMap<String, Map>,
) -> Done {
    let native = history.as_ref().map(native).unwrap_or_default();
    let mut report = Report::new(&Input {
        book: history.as_ref().map_or(book, |history| &history.book),
        mode,
        native: &native,
        maps,
        now: now(),
        zone: ritsu_client::zone(),
    });
    if let Some(history) = &history {
        report.struck = history.hits;
    }
    Done {
        report: Arc::new(report),
        history,
    }
}

/// Where a play stops, without its breaks: the first note to the last one.
fn drain(bytes: &[u8]) -> Option<f64> {
    let mut map = rosu_map::Beatmap::from_bytes(bytes).ok()?;
    let start = map.hit_objects.first()?.start_time;
    let ends = map.hit_objects.iter_mut().map(|o| o.end_time());
    let end = ends.reduce(f64::max)?;
    if !start.is_finite() || !end.is_finite() || end <= start {
        return None;
    }
    map.breaks
        .sort_unstable_by(|a, b| a.start_time.total_cmp(&b.start_time));
    let mut previous = start;
    let mut gaps = 0.;
    for rest in map.breaks {
        if !rest.start_time.is_finite() || !rest.end_time.is_finite() {
            continue;
        }
        let (from, to) = (rest.start_time.max(previous), rest.end_time.min(end));
        if to > from {
            gaps += to - from;
            previous = to;
        }
    }
    Some((end - start - gaps).max(0.))
}

/// A picture of any size, in a small square.
fn face(path: &Path) -> Option<ColorImage> {
    let mut bytes = Vec::new();
    let file = std::fs::File::open(path).ok()?;
    file.take(10 * 1024 * 1024).read_to_end(&mut bytes).ok()?;
    let mut reader = image::ImageReader::new(Cursor::new(bytes));
    reader = reader.with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    reader.limits(limits);
    let filter = image::imageops::FilterType::Triangle;
    let face = reader.decode().ok()?.resize_to_fill(128, 128, filter);
    let face = face.into_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([128, 128], &face))
}

/// What a profile keeps about itself. Older ones have no sheet.
fn card(root: &Path, id: String, name: String) -> Card {
    let dir = root.join(&id);
    let mut sheet = sheet::read(&dir);
    if sheet.created == 0 {
        let born = std::fs::metadata(&dir).and_then(|meta| meta.created());
        let born = born.ok().and_then(|at| at.duration_since(UNIX_EPOCH).ok());
        sheet.created = born.map_or(0, |at| at.as_secs());
    }
    Card {
        speedrun: dir.join(speedrun::FILE).is_file(),
        sheet,
        id,
        name,
        ..Default::default()
    }
}
fn others(root: &Path, mode: Ruleset, active: &str) -> Others {
    let mut all = Others {
        cards: vec![],
        faces: vec![],
    };
    for (id, name) in preferences::profiles(root) {
        let dir = root.join(&id);
        if let Some(face) = face(&dir.join("profile-picture.png")) {
            all.faces.push((id.clone(), face));
        }
        let mut card = card(root, id, name);
        card.known = card.id != active;
        if card.known {
            let book = if mode == Ruleset::Osu {
                profiles::read(&dir)
            } else {
                History::load(&dir, mode, Sources::default()).map(|history| history.book)
            };
            if let Ok(book) = book {
                let summary = book.summary();
                (card.pp, card.accuracy) = (summary.pp, summary.accuracy);
                (card.plays, card.country) = (book.plays.len(), book.country);
            }
            if mode != Ruleset::Osu {
                card.country = profiles::read(&dir).map_or_else(|_| String::new(), |b| b.country);
            }
        }
        all.cards.push(card);
    }
    all
}

impl App {
    /// Polls what is read, while the page is open.
    pub(super) fn page_frame(&mut self, ctx: &Context) {
        self.finish_estimates();
        if !self.ui.profile_open() {
            if self.page.reader.is_none() && self.page.ready {
                self.page = State {
                    job: self.page.job.take(),
                    ..Default::default()
                };
            }
            return;
        }
        if !self.page.banner {
            self.page.banner = true;
            let fresh = std::mem::take(&mut self.page.fresh);
            self.show_banner(ctx, fresh);
        }
        if self.page.reader.as_ref().is_some_and(|r| r.is_finished()) {
            let read = self.page.reader.take().map(JoinHandle::join);
            match read {
                Some(Ok(Ok(done))) => {
                    self.page.history = done.history;
                    self.show_report(done.report);
                }
                Some(Ok(Err(e))) => self.ui.warn(e),
                _ => self.ui.warn("The profile could not be read.".into()),
            }
        }
        if self.page.others.as_ref().is_some_and(|r| r.is_finished()) {
            if let Some(Ok(mut read)) = self.page.others.take().map(JoinHandle::join) {
                self.fill_card(&mut read.cards);
                self.ui.set_profile_cards(read.cards);
                for (id, face) in read.faces {
                    self.ui.set_profile_face(ctx, id, face);
                }
            }
        }
        if self.page.reader.is_none() && std::mem::take(&mut self.page.stale) {
            if let Err(e) = self.read_page(self.page.mode) {
                self.ui.warn(e);
            }
        }
        if self.page.ready && self.page.rows != Some(self.page_library()) {
            // Lengths and stars come from it.
            self.page.stale = true;
            self.page.rows = Some(self.page_library());
            let rows = self.page_rows(&self.ui.profile_report().clone());
            self.ui.set_profile_rows(rows);
        }
        if self.page.reader.is_some() || self.page.others.is_some() || self.page.job.is_some() {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
    }
    /// What waited for the library.
    pub(super) fn ask_again(&mut self, audio: &mut Audio) {
        if self.link.busy() {
            return;
        }
        let Some(action) = self.waiting.take() else {
            return;
        };
        if self.screen == crate::Screen::Select && self.launch.is_none() {
            if let Err(e) = self.command(action, audio) {
                self.ui.warn(e);
            }
        }
    }
    fn page_library(&self) -> (u64, usize) {
        (self.browser_revision(), self.browser_library().ids.len())
    }
    fn page_rows(&self, report: &Report) -> HashMap<String, usize> {
        let rows = Rows::new(self.browser_library());
        let entries = report.entries.iter();
        entries
            .filter_map(|e| Some((e.map.clone(), rows.find(&e.map, &e.source)?)))
            .collect()
    }
    fn show_report(&mut self, report: Arc<Report>) {
        let rows = self.page_rows(&report);
        self.page.rows = Some(self.page_library());
        self.page.ready = true;
        self.ui.set_profile_report(report, rows);
        let mut cards = self.ui.profile_cards().to_vec();
        self.fill_card(&mut cards);
        self.ui.set_profile_cards(cards);
    }
    /// The numbers of the profile in use are those of the page.
    fn fill_card(&self, cards: &mut [Card]) {
        let active = self.ui.player_list().0;
        if let Some(card) = cards.iter_mut().find(|card| card.id == active) {
            let report = self.ui.profile_report();
            card.sheet = Sheet {
                created: card.sheet.created,
                ..self.sheet
            };
            card.country = self.ui.command_book().country.clone();
            (card.pp, card.accuracy) = (report.pp, report.accuracy);
            card.plays = report.entries.len();
            card.known = self.page.ready;
        }
    }
    /// The profile was changed from somewhere else.
    pub(super) fn page_changed(&mut self) {
        self.page.stale = self.page.ready;
    }

    fn read_page(&mut self, mode: Ruleset) -> Result<(), String> {
        self.page.mode = mode;
        let book = self.ui.command_book().clone();
        let library = self.browser_library();
        let rows = Rows::new(library);
        let drained = self.settings.drain_playtime;
        let known = |row: usize| Map {
            ms: library.maps[row].duration_ms,
            stars: library.maps[row].difficulty.as_ref().map(|d| d.stars),
        };
        let mut maps = HashMap::new();
        let mut files = vec![];
        if mode == Ruleset::Osu {
            for play in &book.plays {
                if maps.contains_key(&play.map) {
                    continue;
                }
                if let Some(row) = rows.find(&play.map, &play.source) {
                    maps.insert(play.map.clone(), known(row));
                    if let Some(path) = library.source(row).ok().filter(|_| drained) {
                        files.push((play.map.clone(), path));
                    }
                }
            }
        } else {
            maps.extend(
                rows.ids
                    .iter()
                    .map(|(id, row)| ((*id).to_owned(), known(*row))),
            );
        }
        let dir = self.lib.dir.clone();
        let sources = (mode != Ruleset::Osu).then(|| Sources::new(self, mode));
        let work = move || {
            let history = sources.map(|sources| History::load(&dir, mode, sources));
            let history = history.transpose()?;
            if let Some(history) = history.as_ref().filter(|_| drained) {
                files.extend(
                    history
                        .maps
                        .iter()
                        .map(|(id, path)| (id.clone(), path.clone())),
                );
            }
            for (id, path) in files {
                let small = std::fs::metadata(&path).is_ok_and(|meta| meta.len() <= 8_000_000);
                let bytes = small.then(|| std::fs::read(&path).ok()).flatten();
                if let Some(ms) = bytes.and_then(|bytes| drain(&bytes)) {
                    maps.entry(id).or_default().ms = ms;
                }
            }
            Ok(work_out(&book, history, mode, &maps))
        };
        let builder = thread::Builder::new().name("profile-page".into());
        self.page.reader = Some(builder.spawn(work).map_err(|e| e.to_string())?);
        self.page.stale = false;
        Ok(())
    }
    fn read_cards(&mut self) -> Result<(), String> {
        let root = self.lib.dir.parent().ok_or("Missing profile root")?;
        let root = root.to_owned();
        let active = self.ui.player_list().0.to_owned();
        let old = self.ui.profile_cards();
        // Names and colours now, the numbers when they are read.
        let mut cards: Vec<_> = preferences::profiles(&root)
            .into_iter()
            .map(|(id, name)| match old.iter().find(|card| card.id == id) {
                Some(card) => Card {
                    name,
                    ..card.clone()
                },
                None => card(&root, id, name),
            })
            .collect();
        self.fill_card(&mut cards);
        self.ui.set_profile_cards(cards);
        let mode = self.page.mode;
        let builder = thread::Builder::new().name("profile-cards".into());
        let read = builder.spawn(move || others(&root, mode, &active));
        self.page.others = Some(read.map_err(|e| e.to_string())?);
        Ok(())
    }

    pub(super) fn page_ask(&mut self, ask: Ask, audio: &mut Audio) -> Result<(), String> {
        let root = self.lib.dir.parent().ok_or("Missing profile root")?;
        let root = root.to_owned();
        match ask {
            Ask::Read(mode) => {
                self.read_page(mode)?;
                self.read_cards()?;
            }
            Ask::Create(kind, name) => self.create_profile(kind, &name, audio)?,
            Ask::Rename(id, name) => {
                preferences::rename(&root, &id, &name)?;
                self.list_profiles(&root);
                self.read_cards()?;
            }
            Ask::Archive(id) => self.archive_profile(&id, audio)?,
            Ask::Order(ids) => {
                let known: HashSet<_> = preferences::profiles(&root)
                    .into_iter()
                    .map(|(id, _)| id)
                    .collect();
                if ids.len() != known.len() || !ids.iter().all(|id| known.contains(id)) {
                    return Err("The profiles changed. Open the page again.".into());
                }
                let order = serde_json::to_vec(&ids).map_err(|e| e.to_string())?;
                atomic(&root.join("profile-order.json"), &order)?;
                self.list_profiles(&root);
                self.read_cards()?;
            }
            Ask::Sheet(next) => {
                // How it dies and since when are decided once.
                let next = Sheet {
                    created: self.sheet.created,
                    death: self.sheet.death,
                    ..next
                };
                sheet::save(&self.lib.dir, &next)?;
                let ruled = (next.rule, next.mods) != (self.sheet.rule, self.sheet.mods);
                self.sheet = next;
                let mut cards = self.ui.profile_cards().to_vec();
                self.fill_card(&mut cards);
                self.ui.set_profile_cards(cards);
                if ruled {
                    self.keep_rules();
                }
            }
            Ask::Picture(Some(path)) => {
                self.profile_picture(&path, true)?;
                self.read_cards()?;
            }
            Ask::Picture(None) => {
                let path = self.lib.dir.join("profile-picture.png");
                if path.is_file() {
                    std::fs::remove_file(path).map_err(|e| e.to_string())?;
                }
                let active = self.ui.player_list().0.to_owned();
                self.ui.clear_profile_picture(&active);
            }
            Ask::Banner(change) => self.change_banner(change)?,
            Ask::Count(play, reach, count) => {
                let edit = match reach {
                    Reach::Play => Edit::Score(play, count),
                    Reach::Map => Edit::Map(play, count),
                    Reach::Set => Edit::Set(play, count),
                };
                self.edit_page(vec![edit])?;
            }
            Ask::Rules(counting) => self.edit_page(rules(counting))?,
            Ask::Transfer(play, id) => {
                if self.page.mode != Ruleset::Osu {
                    return Err("Only osu!standard plays can be moved.".into());
                }
                self.transfer_play(play, &id)?;
                self.read_page(self.page.mode)?;
                self.read_cards()?;
            }
            Ask::Estimate => self.estimate_again()?,
        }
        Ok(())
    }

    /// Kept in the book of the profile, or in the one of the other mode.
    fn edit_page(&mut self, edits: Vec<Edit>) -> Result<(), String> {
        if self.page.mode == Ruleset::Osu {
            // Missing replay files are only hidden on the screen: the file is
            // changed from what it holds.
            let mut book = profiles::read(&self.lib.dir)?;
            self.same_plays(&book)?;
            for edit in edits {
                book.edit(edit)?;
            }
            self.save_profile_book(book)?;
            self.load_profile_book()?;
        } else {
            let history = self.page.history.as_mut();
            let history = history.ok_or("Wait for the scores to be read.")?;
            let mut book = history.book.clone();
            for edit in edits {
                book.edit(edit)?;
            }
            history.save(book)?;
            self.speedrun.refresh(self.page.mode);
        }
        self.read_page(self.page.mode)
    }
    fn same_plays(&self, disk: &Book) -> Result<(), String> {
        let shown = self.ui.command_book();
        let same = |a: &Play, b: &Play| {
            (&a.map, a.unix_seconds, a.score, a.mods) == (&b.map, b.unix_seconds, b.score, b.mods)
                && a.config == b.config
        };
        let all = disk.plays.iter().zip(&shown.plays);
        if disk.plays.len() == shown.plays.len() && all.into_iter().all(|(a, b)| same(a, b)) {
            Ok(())
        } else {
            Err("The scores changed. Open the page again.".into())
        }
    }

    /// For the captures.
    pub(super) fn keep_banner(
        &mut self,
        banner: ritsu_contracts::profiles::page::Banner,
    ) -> Result<(), String> {
        self.change_banner(banner)?;
        self.page.fresh = false;
        Ok(())
    }
    fn list_profiles(&mut self, root: &Path) {
        let active = self.ui.player_list().0.to_owned();
        self.ui.set_profiles(active, preferences::profiles(root));
    }
    fn create_profile(&mut self, kind: Kind, name: &str, audio: &mut Audio) -> Result<(), String> {
        if !self.ui.can_leave_preferences(&self.settings) {
            return Err("Your last change is being saved. Try again.".into());
        }
        let mode = self.page.mode;
        if kind == Kind::Speedrun {
            self.start_speedrun(mode, name, audio)?;
        } else {
            let sheet = Sheet {
                created: now(),
                death: match kind {
                    Kind::Sudden => Death::Sudden,
                    Kind::Perfect => Death::Perfect,
                    _ => Death::Never,
                },
                rule: match kind {
                    Kind::Ruled => Rule::Only,
                    _ => Rule::Free,
                },
                ..Default::default()
            };
            let like = preferences::Setup::of(self);
            self.activate_profile(audio, |root| {
                let dir = preferences::create(root, name, None)?;
                like.set_up(&dir);
                sheet::save(&dir, &sheet)?;
                Ok(dir)
            })?;
            self.switch_mode(mode)?;
        }
        if kind == Kind::Ruled {
            self.ui.open_profile_rules();
        } else {
            self.ui.open_profile(None);
        }
        Ok(())
    }
    /// Another profile is used first when it is the one in use.
    fn archive_profile(&mut self, id: &str, audio: &mut Audio) -> Result<(), String> {
        if id == preferences::FIRST {
            return Err("The first profile always stays.".into());
        }
        let root = self.lib.dir.parent().ok_or("Missing profile root")?;
        if root.join(id) == self.lib.dir {
            self.leave_profile(audio)?;
        }
        self.local_action(LocalAction::ArchiveProfile(id.into()), audio)?;
        if !self.ui.profile_open() {
            self.ui.open_profile(None);
        }
        // Its card is gone now, the others are read again.
        self.read_page(self.modes.mode.unwrap_or(Ruleset::Osu))?;
        self.read_cards()?;
        Ok(())
    }
    fn leave_profile(&mut self, audio: &mut Audio) -> Result<(), String> {
        let current = self.lib.dir.clone();
        let mode = self.modes.mode.unwrap_or(Ruleset::Osu);
        self.activate_profile(audio, |root| {
            let all = preferences::profiles(root).into_iter();
            let mut all = all.map(|(id, _)| root.join(id));
            all.find(|dir| *dir != current)
                .ok_or_else(|| "The only profile always stays.".into())
        })?;
        self.switch_mode(mode)
    }

    /// After `init_profiles`: the mods of the profile in use.
    pub(super) fn load_sheet(&mut self) {
        self.sheet = sheet::read(&self.lib.dir);
        if let Some(config) = self.sheet.start() {
            self.config = config;
        }
        self.keep_rules();
    }
    /// Takes away the mods this profile does not allow, and puts the one it
    /// always plays with. Says it when something went away.
    pub(super) fn keep_rules(&mut self) {
        use ritsu_contracts::picked::Picked;
        if self.synthetic || self.playtest.is_some() {
            return;
        }
        let sheet = self.sheet;
        let mut picked = Picked::Standard(self.config.clone());
        let mut gone = sheet.enforce(&mut picked);
        if let Picked::Standard(config) = picked {
            if config != self.config {
                self.config = config;
                self.filter_revision = self.filter_revision.wrapping_add(1);
            }
        }
        if let Some(mode) = self.modes.mode {
            let mut picked = Picked::Flags {
                mode,
                bits: self.mode_bits(),
                rate: self.mode_rate(),
                all: crate::mode_launch::mods(mode),
            };
            gone = sheet.enforce(&mut picked);
            if let Picked::Flags { bits, rate, .. } = picked {
                if bits != self.mode_bits() {
                    if let Err(e) = self.set_mode_config(bits, rate) {
                        self.ui.warn(e);
                    }
                }
            }
        }
        if !gone.is_empty() {
            let mods = gone.join(" ");
            let text = ritsu_lang::fill("prof.not_allowed", &[("mods", &mods)]);
            self.ui.notify(text);
        }
    }

    /// The play that just failed was the last one of this profile.
    pub(super) fn is_over(&self) -> bool {
        self.sheet.death != Death::Never
            && !self.synthetic
            && self.playtest.is_none()
            && !self.lib.dir.ends_with(preferences::FIRST)
    }
    /// Once the failed play is left: the profile goes to the archives.
    pub(super) fn bury(&mut self, audio: &mut Audio) {
        if !self.over
            || self.screen != crate::Screen::Select
            || self.link.busy()
            || self.loader.pending()
            || self.practice.is_some()
            || self.catch.is_some()
            || self.mania.is_some()
        {
            return;
        }
        self.over = false;
        let name = self.ui.player_name();
        let id = self.lib.dir.file_name().map(|id| id.to_string_lossy());
        let Some(id) = id.map(|id| id.into_owned()) else {
            return;
        };
        match self.archive_profile(&id, audio) {
            Ok(()) => {
                let text = ritsu_lang::fill("prof.buried", &[("name", &name)]);
                self.ui.notify(text);
            }
            Err(e) => self.ui.warn(e),
        }
    }

    /// The page, or one of its sections.
    pub(super) fn open_player(&mut self, section: Option<Section>) {
        self.ui.open_profile(section);
    }
}

/// These use the files of the library, or change the profile in use.
pub(super) fn needs_library(action: &Action) -> bool {
    match action {
        Action::Page(ask) => matches!(
            ask,
            Ask::Create(..) | Ask::Archive(_) | Ask::Transfer(..) | Ask::Estimate
        ),
        Action::Local(ask) => matches!(
            ask,
            LocalAction::Switch(_) | LocalAction::Create(_) | LocalAction::ArchiveProfile(_)
        ),
        _ => false,
    }
}

fn rules(counting: Counting) -> Vec<Edit> {
    vec![
        Edit::RankedOnly(!counting.every_map),
        Edit::IgnoreUnrankedMods(counting.unranked_mods),
        Edit::ExcludeModified(counting.skip_modified),
        Edit::Assist(counting.assist),
    ]
}

#[cfg(test)]
mod tests;
