//! Local queue based on RitsuBeatmapQueue and OsuGame.RitsuLibrary (MIT).
use super::*;
use ritsu_contracts::{
    mods::validate_native_rate,
    picked::Picked,
    profiles::{PlayConfig, Ruleset},
    QueueAction as Cmd, QueueLabel,
};
use ritsu_lang::{count, fill, tr};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

pub(crate) fn key(lib: &Library, i: usize) -> Option<String> {
    let file = lib.files.get(i)?;
    // A projected row keeps the lazer path but not the standard asset table.
    let linked_path = lib.linked_for(i).is_some()
        || lib
            .maps
            .get(i)?
            .catalogue
            .media_root
            .as_ref()
            .and_then(|root| crate::lazer::hashed(root, file.file_name()?.to_str()?))
            .as_ref()
            == Some(file);
    if linked_path {
        Some(format!("lazer:{}", file.file_name()?.to_str()?))
    } else {
        lib.ids
            .get(i)
            .filter(|id| !id.is_empty())
            .map(|id| format!("local:{id}"))
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct Playlist {
    name: String,
    maps: Vec<String>,
    /// Absent from the lists saved before the queue kept them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    mods: BTreeMap<String, Saved>,
}

/// A choice of mods on disk.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(crate) enum Saved {
    Standard(PlayConfig),
    Flags { mode: Ruleset, bits: u32, rate: f64 },
}

impl Saved {
    pub(crate) fn new(picked: &Picked) -> Self {
        match picked {
            Picked::Standard(config) => Self::Standard(config.clone()),
            &Picked::Flags {
                mode, bits, rate, ..
            } => Self::Flags { mode, bits, rate },
        }
    }
    /// Nothing when this version cannot play them.
    pub(crate) fn picked(&self) -> Option<Picked> {
        match self {
            Self::Standard(config) => {
                config.validate().ok()?;
                Some(Picked::Standard(config.clone()))
            }
            &Self::Flags { mode, bits, rate } => {
                validate_native_rate(bits, rate).ok()?;
                (mode != Ruleset::Osu).then(|| flags(mode, bits, rate))
            }
        }
    }
}

fn flags(mode: Ruleset, bits: u32, rate: f64) -> Picked {
    let all = crate::mode_launch::mods(mode);
    Picked::Flags {
        mode,
        bits,
        rate,
        all,
    }
}

#[derive(Default)]
pub(super) struct Store {
    revision: Option<u64>,
    by_key: HashMap<String, usize>,
    items: Vec<String>,
    current: Option<String>,
    /// Of the queued difficulties, for those the library on screen lacks.
    labels: HashMap<String, QueueLabel>,
    lists: Vec<Playlist>,
    read_error: Option<String>,
    dirty: bool,
    pending_advance: bool,
    /// The current mods, which the difficulties to come will keep.
    now: Option<Picked>,
    /// Stars by difficulty, with the mods they are for. None: unreadable.
    stars: HashMap<String, (Picked, Option<f64>)>,
    pub(super) job: Option<crate::songs::Job>,
}

impl Store {
    pub(super) fn linked_hashes(&self) -> impl Iterator<Item = &str> {
        self.items
            .iter()
            .chain(self.current.iter())
            .filter_map(|s| s.strip_prefix("lazer:"))
    }
    pub(super) fn contains_row(&self, lib: &Library, row: usize) -> bool {
        key(lib, row).is_some_and(|id| self.items.contains(&id))
    }
    /// Who asked for this difficulty.
    pub(super) fn credit(&mut self, lib: &Library, row: usize, viewer: String) {
        if let Some(id) = key(lib, row).filter(|id| self.items.contains(id)) {
            self.labels.entry(id).or_default().viewer = Some(viewer);
            self.dirty = true;
        }
    }
    pub(super) fn rated(&mut self, id: String, mods: Picked, stars: Option<f64>) {
        self.stars.insert(id, (mods, stars));
        self.dirty = true;
    }
    /// The first difficulty whose stars with its own mods are not known.
    pub(super) fn unrated(&self, now: &Picked) -> Option<(String, usize, Picked)> {
        self.items.iter().find_map(|id| {
            let mods = self.labels.get(id)?.mods.as_ref()?;
            let known = self.stars.get(id).is_some_and(|(known, _)| known == mods);
            if known || mods == now || mods.mode() != now.mode() {
                return None;
            }
            Some((id.clone(), *self.by_key.get(id)?, mods.clone()))
        })
    }
    /// Other mods than the current ones for a queued difficulty.
    pub(super) fn keep(&mut self, lib: &Library, row: usize, mods: Picked) {
        if let Some(id) = key(lib, row).filter(|id| self.items.contains(id)) {
            self.labels.entry(id).or_default().mods = Some(mods);
            self.dirty = true;
        }
    }
    pub(super) fn blocks_profile_switch(&self) -> bool {
        !self.items.is_empty() || self.current.is_some()
    }
    // Direct play rebuilds the mode index after a result. Wait for the
    // preferred map to be restored before resolving the next difficulty.
    pub(super) fn schedule_advance(&mut self) {
        self.pending_advance = self.current.is_some();
    }

    /// How many are left while it is being played, and the name of the next one.
    pub(super) fn waiting(&self) -> Option<(usize, String)> {
        self.current.as_ref()?;
        let next = self.items.iter().find(|id| self.by_key.contains_key(*id));
        let name = next.and_then(|id| self.labels.get(id));
        let left = self
            .items
            .iter()
            .filter(|id| self.by_key.contains_key(*id))
            .count();
        Some((
            left,
            name.map_or(String::new(), |label| label.title.clone()),
        ))
    }

    /// As after the first beatmap of a queue, for the captures.
    pub(super) fn run_for_check(&mut self) {
        self.current = self.items.first().cloned();
        self.dirty = true;
    }
    fn lookup(&self, n: usize) -> Result<usize, String> {
        self.items
            .get(n)
            .and_then(|id| self.by_key.get(id))
            .copied()
            .ok_or_else(|| tr("queue.missing").into())
    }
    fn first(&self) -> Option<(usize, usize)> {
        self.items
            .iter()
            .enumerate()
            .find_map(|(n, id)| self.by_key.get(id).map(|&i| (n, i)))
    }
    fn insert(&mut self, keys: impl IntoIterator<Item = String>) {
        let mut seen: HashSet<_> = self.items.iter().cloned().collect();
        for id in keys.into_iter().filter(|k| seen.insert(k.clone())) {
            self.join(&id);
            self.items.push(id);
        }
    }
    /// A new difficulty takes the current mods.
    fn join(&mut self, id: &str) {
        let label = QueueLabel {
            mods: self.now.clone(),
            ..QueueLabel::default()
        };
        self.labels.insert(id.to_owned(), label);
    }
    fn change(&mut self, cmd: Cmd, lib: &Library, selected: usize) -> Result<String, String> {
        let mut message = String::new();
        match cmd {
            Cmd::Next => return self.change(Cmd::First(selected), lib, selected),
            Cmd::First(row) => {
                let id = key(lib, row).ok_or_else(|| tr("queue.choose_first"))?;
                let name = title(lib, row);
                if self.items.first() == Some(&id) {
                    return Err(fill("queue.said_first", &[("name", &name)]));
                }
                if !self.items.contains(&id) {
                    self.join(&id);
                }
                self.items.retain(|k| k != &id);
                self.items.insert(0, id);
                message = fill("queue.said_after", &[("name", &name)]);
            }
            Cmd::Add => {
                if key(lib, selected).is_none() {
                    return Err(tr("queue.choose_first").into());
                }
                return self.change(Cmd::AddMany(vec![selected]), lib, selected);
            }
            Cmd::AddMany(rows) => {
                let rows = rows.into_iter().map(|row| (row, None)).collect();
                return self.change(Cmd::AddWith(rows), lib, selected);
            }
            Cmd::AddWith(rows) => {
                let (rows, mods): (Vec<_>, Vec<_>) = rows.into_iter().unzip();
                let new: Vec<_> = rows
                    .iter()
                    .zip(mods)
                    .filter_map(|(row, mods)| Some((key(lib, *row)?, mods?)))
                    .filter(|(id, _)| !self.items.contains(id))
                    .collect();
                let old = self.items.len();
                let one = <[usize; 1]>::try_from(rows.as_slice()).ok();
                self.insert(rows.into_iter().filter_map(|i| key(lib, i)));
                for (id, mods) in new {
                    self.labels.entry(id).or_default().mods = Some(mods);
                }
                let added = self.items.len() - old;
                message = match one {
                    Some([row]) if added == 0 => {
                        return Err(fill("queue.said_there", &[("name", &title(lib, row))]))
                    }
                    Some([row]) => fill("queue.said_added", &[("name", &title(lib, row))]),
                    None => count("queue.said_many", added),
                };
            }
            Cmd::Clear => {
                self.items.clear();
                self.current = None;
            }
            Cmd::Stop => self.current = None,
            Cmd::Remove(n) if n < self.items.len() => {
                self.items.remove(n);
            }
            Cmd::Mods(n) if n < self.items.len() => {
                self.labels.entry(self.items[n].clone()).or_default().mods = self.now.clone();
            }
            Cmd::Move(a, b) if a < self.items.len() && b < self.items.len() => {
                let item = self.items.remove(a);
                self.items.insert(b, item);
            }
            Cmd::Shuffle if self.items.len() > 1 => {
                use std::hash::{BuildHasher, RandomState};
                let hash = RandomState::new();
                let first = self.items[0].clone();
                self.items.sort_by_cached_key(|k| hash.hash_one(k));
                if self.items[0] == first {
                    self.items.rotate_left(1);
                }
            }
            Cmd::Load(i) | Cmd::Append(i) => {
                let list = self.lists.get(i).ok_or("Unknown playlist")?.clone();
                if matches!(cmd, Cmd::Load(_)) {
                    self.items.clear();
                    self.current = None;
                }
                let mut new = list.maps;
                new.retain(|id| !self.items.contains(id));
                self.insert(new.iter().cloned());
                for id in new {
                    if let Some(mods) = list.mods.get(&id).and_then(Saved::picked) {
                        self.labels.entry(id).or_default().mods = Some(mods);
                    }
                }
                let missing = self
                    .items
                    .iter()
                    .filter(|id| !self.by_key.contains_key(*id))
                    .count();
                if missing > 0 {
                    message = count("queue.said_missing", missing);
                }
            }
            Cmd::Save(_) | Cmd::Delete(_) => {
                if let Some(err) = &self.read_error {
                    return Err(err.clone());
                }
                let mut next = self.lists.clone();
                if let Cmd::Save(name) = cmd {
                    let name = name.trim();
                    if self.items.is_empty()
                        || name.is_empty()
                        || name.chars().count() > 64
                        || name.chars().any(char::is_control)
                    {
                        return Err("Queue a difficulty and enter a valid playlist name".into());
                    }
                    let mods = self.items.iter().filter_map(|id| {
                        let mods = self.labels.get(id)?.mods.as_ref()?;
                        Some((id.clone(), Saved::new(mods)))
                    });
                    let entry = Playlist {
                        name: name.into(),
                        maps: self.items.clone(),
                        mods: mods.collect(),
                    };
                    if let Some(existing) = next.iter_mut().find(|p| p.name == name) {
                        *existing = entry;
                    } else {
                        next.push(entry);
                    }
                    message = fill("queue.said_saved", &[("name", &name)]);
                } else if let Cmd::Delete(i) = cmd {
                    if i >= next.len() {
                        return Err("Unknown playlist".into());
                    }
                    let gone = next.remove(i);
                    message = fill("queue.said_deleted", &[("name", &gone.name)]);
                }
                atomic(
                    &lib.dir.join("playlists.json"),
                    &serde_json::to_vec_pretty(&next).map_err(|e| e.to_string())?,
                )?;
                self.lists = next;
            }
            _ => return Err("Queue has changed".into()),
        }
        self.dirty = true;
        Ok(message)
    }
}
impl App {
    pub(super) fn sync_queue(&mut self) {
        let revision = self.browser_revision();
        if self.queue.revision != Some(revision) {
            let lib = self.browser_library();
            let by_key = (0..lib.maps.len())
                .filter_map(|i| Some((key(lib, i)?, i)))
                .collect();
            let q = &mut self.queue;
            if q.revision.is_none() {
                match std::fs::read(self.lib.dir.join("playlists.json")) {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    bytes => match bytes
                        .map_err(|e| e.to_string())
                        .and_then(|v| serde_json::from_slice(&v).map_err(|e| e.to_string()))
                    {
                        Ok(data) => q.lists = data,
                        Err(err) => {
                            let msg = format!("Playlists unavailable (file preserved): {err}");
                            q.read_error = Some(msg.clone());
                            self.ui.queue_message(msg);
                        }
                    },
                }
            }
            q.by_key = by_key;
            q.revision = Some(revision);
            q.dirty = true;
        }
        let q = &mut self.queue;
        if std::mem::take(&mut q.dirty) {
            let lib = self.modes.projection.as_ref().unwrap_or(&self.lib);
            let (items, playing) = (&q.items, &q.current);
            let queued: HashSet<_> = items.iter().chain(playing).collect();
            q.labels.retain(|id, _| queued.contains(id));
            q.stars.retain(|id, _| queued.contains(id));
            for (id, label) in &mut q.labels {
                let known = q.stars.get(id);
                let known = known.filter(|(mods, _)| label.mods.as_ref() == Some(mods));
                label.stars = known.and_then(|known| known.1);
            }
            for id in items {
                if let Some(&row) = q.by_key.get(id) {
                    q.labels.entry(id.clone()).or_default().title = title(lib, row);
                }
            }
            let label = |id| q.labels.get(id).cloned().unwrap_or_default();
            self.ui.set_queue(
                q.items.iter().map(|id| q.by_key.get(id).copied()).collect(),
                q.items.iter().map(label).collect(),
                q.current.is_some(),
                q.lists
                    .iter()
                    .map(|p| (p.name.clone(), p.maps.len()))
                    .collect(),
            );
        }
    }
    fn queue_action(&mut self, action: Action, audio: &mut Audio) -> Result<(), String> {
        if self.modes.active() {
            self.mode_action(action, audio)
        } else {
            self.command(action, audio)
        }
    }
    fn take_queued(
        &mut self,
        n: usize,
        index: usize,
        run: bool,
        play: bool,
        audio: &mut Audio,
    ) -> Result<(), String> {
        let label = self.queue.labels.get(&self.queue.items[n]);
        let mods = label.and_then(|label| label.mods.clone());
        self.queue_action(Action::Select(index), audio)?;
        if play {
            self.ui.close_queue();
            self.play_queued(mods, audio)?;
        } else if let Some(mods) = mods {
            self.use_mods(mods, audio)?;
        }
        self.ui.reveal_difficulty(index);
        let id = self.queue.items.remove(n);
        if run {
            self.queue.current = Some(id);
        }
        self.queue.dirty = true;
        Ok(())
    }
    pub(super) fn picked(&self) -> Picked {
        match self.modes.mode {
            Some(mode) => flags(mode, self.mode_bits(), self.mode_rate()),
            None => Picked::Standard(self.config.clone()),
        }
    }
    /// The mods of a queued difficulty, unless they are for another mode.
    fn use_mods(&mut self, mods: Picked, audio: &mut Audio) -> Result<(), String> {
        let now = self.picked();
        if mods == now || mods.mode() != now.mode() {
            return Ok(());
        }
        let action = match mods {
            Picked::Standard(config) => Action::ApplyMods(config),
            Picked::Flags { bits, rate, .. } => Action::ModeMods(bits, rate),
        };
        self.queue_action(action, audio)
    }
    fn play_queued(&mut self, mods: Option<Picked>, audio: &mut Audio) -> Result<(), String> {
        let Some(mods) = mods else {
            return self.queue_action(Action::Play, audio);
        };
        match (mods, self.modes.mode) {
            (
                Picked::Flags {
                    mode, bits, rate, ..
                },
                Some(now),
            ) if mode == now => self.play_mode_with(bits, rate, audio),
            (mods, _) => {
                self.use_mods(mods, audio)?;
                self.queue_action(Action::Play, audio)
            }
        }
    }
    pub(super) fn queue_command(&mut self, cmd: Cmd, audio: &mut Audio) -> Result<(), String> {
        self.sync_queue();
        self.queue.now = Some(self.picked());
        match cmd {
            Cmd::Reveal(n) => {
                let index = self.queue.lookup(n)?;
                self.queue_action(Action::Select(index), audio)?;
                self.ui.reveal_difficulty(index);
            }
            Cmd::Start => {
                let (n, i) = self
                    .queue
                    .first()
                    .ok_or_else(|| tr("queue.none_playable"))?;
                self.take_queued(n, i, true, true, audio)?;
            }
            Cmd::Play(n) => self.take_queued(
                n,
                self.queue.lookup(n)?,
                self.queue.current.is_some(),
                true,
                audio,
            )?,
            _ => {
                let lib = self.modes.projection.as_ref().unwrap_or(&self.lib);
                let msg = self.queue.change(cmd, lib, self.browser_selected())?;
                if !msg.is_empty() {
                    self.ui.queue_done(msg);
                }
            }
        }
        self.sync_queue();
        Ok(())
    }
    pub(super) fn resume_mode_queue(&mut self, audio: &mut Audio) {
        if std::mem::take(&mut self.queue.pending_advance) {
            if let Err(message) = self.advance_queue(audio) {
                self.ui.queue_message(message);
            }
            self.sync_queue();
        }
    }
    pub(super) fn advance_queue(&mut self, audio: &mut Audio) -> Result<(), String> {
        if self.queue.current.is_none()
            || self.queue.current != key(self.browser_library(), self.browser_selected())
        {
            return Ok(());
        }
        if let Some((n, i)) = self.queue.first() {
            self.take_queued(n, i, true, false, audio)?;
        } else {
            self.queue.current = None;
            self.queue.dirty = true;
            self.ui.notify(tr("queue.done").into());
        }
        Ok(())
    }
}

/// A difficulty as the messages name it.
fn title(lib: &Library, row: usize) -> String {
    let map = lib.maps.get(row);
    map.map_or(String::new(), |m| format!("{} [{}]", m.title, m.version))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_queued_difficulty_keeps_who_asked_for_it() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().to_owned(), None).unwrap();
        let mut audio = Audio::default();
        app.queue_command(Cmd::AddMany(vec![0, 1]), &mut audio)
            .unwrap();
        app.queue.credit(&app.lib, 1, "mochi_tan".into());
        app.queue_command(Cmd::First(1), &mut audio).unwrap();
        let id = app.queue.items[0].clone();
        assert_eq!(app.queue.labels[&id].viewer.as_deref(), Some("mochi_tan"));
        assert_eq!(app.queue.labels[&id].title, title(&app.lib, 1));
        // The name stays when the library on screen has it no more.
        app.queue.by_key.remove(&id);
        app.queue.dirty = true;
        app.sync_queue();
        assert_eq!(app.ui.command_queue(), &[None, Some(0)]);
        assert_eq!(app.queue.labels[&id].title, title(&app.lib, 1));
        app.queue_command(Cmd::Remove(0), &mut audio).unwrap();
        assert!(!app.queue.labels.contains_key(&id));
    }
    #[test]
    fn each_queued_difficulty_is_played_with_its_own_mods() {
        use ritsu_contracts::mods::{DT, HD, HR};
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().to_owned(), None).unwrap();
        let mut audio = Audio::default();
        let config = PlayConfig::standard;
        app.config = config(HD | DT);
        app.queue_command(Cmd::AddMany(vec![1]), &mut audio)
            .unwrap();
        app.config = config(HR);
        app.queue_command(Cmd::AddMany(vec![0, 1]), &mut audio)
            .unwrap();
        app.config = config(0);
        app.queue_command(Cmd::AddMany(vec![2]), &mut audio)
            .unwrap();
        // Looking at one changes nothing.
        app.queue_command(Cmd::Reveal(0), &mut audio).unwrap();
        assert_eq!(app.config, config(0));
        app.queue_command(Cmd::Start, &mut audio).unwrap();
        assert_eq!((app.selected, app.config.mods), (1, HD | DT));
        app.command(Action::Back, &mut audio).unwrap();
        app.screen = Screen::Results;
        app.command(Action::Back, &mut audio).unwrap();
        assert_eq!((app.selected, app.config.mods), (0, HR));
        app.screen = Screen::Results;
        app.command(Action::Back, &mut audio).unwrap();
        assert_eq!((app.selected, app.config.mods), (2, 0));
    }
    #[test]
    fn a_collection_brings_its_own_mods() {
        use ritsu_contracts::{
            mods::{HD, HR},
            picked::Picked,
        };
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().to_owned(), None).unwrap();
        let mut audio = Audio::default();
        let saved = |mods| Some(Picked::Standard(PlayConfig::standard(mods)));
        app.config = PlayConfig::standard(HD);
        let mut add = |app: &mut App, rows| {
            app.queue_command(Cmd::AddWith(rows), &mut audio).unwrap();
        };
        add(&mut app, vec![(0, saved(HR)), (1, None)]);
        // One that waits already keeps the mods it had.
        add(&mut app, vec![(0, saved(0)), (2, saved(HD | HR))]);
        let mods = |id: &String| app.queue.labels[id].mods.clone();
        let mods: Vec<_> = app.queue.items.iter().map(mods).collect();
        assert_eq!(mods, [saved(HR), saved(HD), saved(HD | HR)]);
    }
    #[test]
    fn stars_follow_the_mods_of_each_queued_difficulty() {
        use ritsu_contracts::mods::DT;
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().to_owned(), None).unwrap();
        let mut audio = Audio::default();
        app.ui.open_queue();
        app.queue_command(Cmd::AddMany(vec![0]), &mut audio)
            .unwrap();
        app.config = PlayConfig::standard(DT);
        app.queue_command(Cmd::AddMany(vec![1]), &mut audio)
            .unwrap();
        app.config = PlayConfig::standard(0);
        let ctx = egui::Context::default();
        let stars = |app: &App, n: usize| app.queue.labels[&app.queue.items[n]].stars;
        let start = std::time::Instant::now();
        while stars(&app, 1).is_none() {
            app.queue_stars(&ctx);
            app.sync_queue();
            assert!(start.elapsed() < std::time::Duration::from_secs(30));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(stars(&app, 0), None, "the library has them");
        assert!(app.queue.unrated(&app.picked()).is_none());
        let fast = stars(&app, 1).unwrap();
        app.queue_command(Cmd::Mods(1), &mut audio).unwrap();
        assert_eq!(stars(&app, 1), None, "not those of the former mods");
        assert!(fast > 0.);
    }
    #[test]
    fn mods_of_a_queue_are_saved_and_can_be_changed() {
        use ritsu_contracts::mods::{HD, HR};
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().to_owned(), None).unwrap();
        let mut audio = Audio::default();
        let has = |app: &App, n: usize| {
            let mods = app.queue.labels[&app.queue.items[n]].mods.clone();
            mods.map_or(vec![], |mods| mods.codes())
        };
        app.config = PlayConfig::standard(HD);
        app.queue_command(Cmd::AddMany(vec![0, 1]), &mut audio)
            .unwrap();
        app.config = PlayConfig::standard(HR);
        app.queue_command(Cmd::Mods(1), &mut audio).unwrap();
        app.queue_command(Cmd::Move(1, 0), &mut audio).unwrap();
        assert_eq!((has(&app, 0), has(&app, 1)), (vec!["HR"], vec!["HD"]));
        app.queue_command(Cmd::Save("Evening".into()), &mut audio)
            .unwrap();
        let mut again = App::new(dir.path().to_owned(), None).unwrap();
        again.queue_command(Cmd::Load(0), &mut audio).unwrap();
        assert_eq!((has(&again, 0), has(&again, 1)), (vec!["HR"], vec!["HD"]));
        // One saved by an earlier version takes the current mods.
        let path = app.lib.dir.join("playlists.json");
        let maps = serde_json::to_string(&app.queue.items).unwrap();
        std::fs::write(&path, format!(r#"[{{"name":"Old","maps":{maps}}}]"#)).unwrap();
        let mut old = App::new(dir.path().to_owned(), None).unwrap();
        old.config = PlayConfig::standard(HD | HR);
        old.queue_command(Cmd::Load(0), &mut audio).unwrap();
        assert_eq!(has(&old, 1), ["HR", "HD"]);
    }
    #[test]
    fn a_difficulty_is_queued_only_once() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().to_owned(), None).unwrap();
        let mut audio = Audio::default();
        app.queue_command(Cmd::Add, &mut audio).unwrap();
        let name = title(&app.lib, 0);
        let said = |refused: Result<(), String>| refused.unwrap_err();
        assert_eq!(
            said(app.queue_command(Cmd::Add, &mut audio)),
            format!("{name} is already in the queue")
        );
        assert_eq!(
            said(app.queue_command(Cmd::First(0), &mut audio)),
            format!("{name} already plays next")
        );
        assert_eq!(app.queue.items.len(), 1);
    }
    #[test]
    fn playlists_roundtrip_reorder_and_isolate_profiles() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().to_owned(), None).unwrap();
        let mut audio = Audio::default();
        for cmd in [
            Cmd::AddMany(vec![0, 1, 1, 2]),
            Cmd::Move(2, 0),
            Cmd::Save("Morning".into()),
            Cmd::Clear,
            Cmd::Load(0),
            Cmd::Append(0),
        ] {
            app.queue_command(cmd, &mut audio).unwrap();
        }
        assert_eq!(app.queue.items.len(), 3);
        assert_eq!(app.queue.lookup(0), Ok(2));
        app.queue_command(Cmd::Next, &mut audio).unwrap();
        assert_eq!(app.queue.lookup(0), Ok(0));
        assert_eq!(app.queue.items.len(), 3);
        let mut again = App::new(dir.path().to_owned(), None).unwrap();
        again.queue_command(Cmd::Load(0), &mut audio).unwrap();
        assert_eq!(again.queue.lookup(0), Ok(2));
        let other = tempfile::tempdir().unwrap();
        let mut fresh = App::new(other.path().to_owned(), None).unwrap();
        assert!(fresh.queue_command(Cmd::Load(0), &mut audio).is_err());
        again.queue_command(Cmd::Delete(0), &mut audio).unwrap();
        assert!(again.queue.lists.is_empty());
    }
    #[test]
    fn queue_starts_then_selects_only_after_its_own_result() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().to_owned(), None).unwrap();
        let mut audio = Audio::default();
        app.queue_command(Cmd::AddMany(vec![1, 0]), &mut audio)
            .unwrap();
        app.queue.items.insert(0, "unavailable".into());
        app.queue_command(Cmd::Start, &mut audio).unwrap();
        assert_eq!(app.selected, 1);
        assert!(app.launch.is_some());
        app.command(Action::Back, &mut audio).unwrap();
        assert_eq!(app.selected, 1);
        app.selected = 2;
        app.screen = Screen::Results;
        app.command(Action::Back, &mut audio).unwrap();
        assert_eq!(app.selected, 2);
        app.selected = 1;
        app.screen = Screen::Results;
        app.command(Action::Back, &mut audio).unwrap();
        assert_eq!(app.selected, 0);
        assert!(app.launch.is_none());
        app.screen = Screen::Results;
        app.command(Action::Back, &mut audio).unwrap();
        assert!(app.queue.current.is_none());
    }
    #[test]
    fn queue_next_from_results_preserves_the_screen_and_attempt() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().to_owned(), None).unwrap();
        let mut audio = Audio::default();
        app.command(Action::Queue(Cmd::AddMany(vec![0, 1])), &mut audio)
            .unwrap();
        app.selected = 1;
        app.screen = Screen::Results;
        app.command(Action::Queue(Cmd::Next), &mut audio).unwrap();
        assert_eq!(app.screen, Screen::Results);
        assert_eq!(app.selected, 1);
        assert_eq!(app.ui.command_queue(), &[Some(1), Some(0)]);
        assert!(app.launch.is_none());
    }

    #[test]
    fn reveal_selects_without_launching_or_consuming_the_queue() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().to_owned(), None).unwrap();
        let mut audio = Audio::default();
        app.queue_command(Cmd::AddMany(vec![0, 1, 2]), &mut audio)
            .unwrap();
        let before = app.queue.items.clone();
        app.queue_command(Cmd::Reveal(2), &mut audio).unwrap();
        assert_eq!(app.selected, 2);
        assert!(app.launch.is_none());
        assert!(app.queue_command(Cmd::Reveal(3), &mut audio).is_err());
        assert_eq!(app.queue.items, before);
        assert_eq!(app.ui.command_queue(), &[Some(0), Some(1), Some(2)]);
    }

    fn wait_for_rows(app: &mut App) {
        let start = std::time::Instant::now();
        while app.browser_library().maps.is_empty() {
            app.tick_mode_index().unwrap();
            assert!(start.elapsed() < std::time::Duration::from_secs(30));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        app.sync_queue();
    }

    #[test]
    fn native_and_converted_playlist_survives_switch_reload_and_result() {
        use ritsu_contracts::profiles::Ruleset;
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let mut audio = Audio::default();
        let source = app.lib.source(0).unwrap();
        let path = source.with_file_name("native.osu");
        std::fs::write(
            &path,
            std::fs::read_to_string(&source)
                .unwrap()
                .replace("Mode: 0", "Mode: 1"),
        )
        .unwrap();
        let folder = path.parent().unwrap().to_owned();
        app.native_folder = Some(folder.clone());
        app.switch_mode(Ruleset::Taiko).unwrap();
        wait_for_rows(&mut app);
        let converted = app
            .browser_library()
            .files
            .iter()
            .position(|p| p == &source)
            .unwrap();
        assert_ne!(converted, 0);
        for cmd in [
            Cmd::AddMany(vec![0, converted]),
            Cmd::Save("Mixed".into()),
            Cmd::Reveal(1),
        ] {
            app.mode_action(Action::Queue(cmd), &mut audio).unwrap();
        }
        assert_eq!(app.browser_selected(), converted);
        app.switch_mode(Ruleset::Osu).unwrap();
        app.sync_queue();
        assert_eq!(app.ui.command_queue(), &[None, Some(0)]);
        assert!(app.queue_command(Cmd::Add, &mut audio).is_err());
        let mut app = App::new(dir.path().into(), None).unwrap();
        app.native_folder = Some(folder);
        app.switch_mode(Ruleset::Taiko).unwrap();
        wait_for_rows(&mut app);
        app.queue_command(Cmd::Load(0), &mut audio).unwrap();
        assert_eq!(app.ui.command_queue(), &[Some(0), Some(converted)]);
        app.queue_command(Cmd::Start, &mut audio).unwrap();
        assert!(app.practice.take().is_some() && app.launch.is_none());
        wait_for_rows(&mut app);
        app.resume_mode_queue(&mut audio);
        assert_eq!(app.browser_selected(), 0);
        app.queue.schedule_advance();
        app.resume_mode_queue(&mut audio);
        assert_eq!(app.browser_selected(), converted);
        assert!(app.ui.command_queue().is_empty() && app.practice.is_none());
        app.queue.schedule_advance();
        app.resume_mode_queue(&mut audio);
        assert!(app.queue.current.is_none());
    }

    #[test]
    fn queue_play_uses_the_active_conversion_and_leaves_standard_selection_alone() {
        use ritsu_contracts::profiles::Ruleset;
        for mode in [Ruleset::Mania, Ruleset::Catch, Ruleset::Taiko] {
            let dir = tempfile::tempdir().unwrap();
            let mut app = App::new(dir.path().into(), None).unwrap();
            let mut audio = Audio::default();
            app.selected = 1;
            app.switch_mode(mode).unwrap();
            wait_for_rows(&mut app);
            let hidden = ritsu_contracts::mods::HD;
            app.set_mode_config(hidden, 1.).unwrap();
            wait_for_rows(&mut app);
            let first = app.lib.files[0].clone();
            let row = |app: &App| {
                let files = &app.browser_library().files;
                files.iter().position(|p| *p == first).unwrap()
            };
            let cmd = Cmd::AddMany(vec![row(&app)]);
            app.queue_command(cmd, &mut audio).unwrap();
            app.set_mode_config(0, 1.).unwrap();
            wait_for_rows(&mut app);
            app.mode_action(Action::Queue(Cmd::Play(0)), &mut audio)
                .unwrap();
            assert_eq!(app.selected, 1);
            assert!(app.queue.items.is_empty() && app.launch.is_none());
            assert_eq!(app.mode_bits(), hidden, "with its own mods");
            assert_eq!(app.mania.is_some(), mode == Ruleset::Mania);
            assert_eq!(app.catch.is_some(), mode == Ruleset::Catch);
            assert_eq!(app.practice.is_some(), mode == Ruleset::Taiko);
        }
    }

    #[test]
    fn projected_lazer_map_keeps_its_existing_playlist_key() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let root = dir.path().join("files");
        let hash = "ab".repeat(32);
        app.lib.files[0] = crate::lazer::hashed(&root, &hash).unwrap();
        app.lib.maps[0].catalogue.media_root = Some(root);
        assert_eq!(key(&app.lib, 0), Some(format!("lazer:{hash}")));
    }

    #[test]
    fn invalid_playlist_is_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().to_owned(), None).unwrap();
        let path = app.lib.dir.join("playlists.json");
        std::fs::write(&path, "{").unwrap();
        let mut audio = Audio::default();
        app.queue_command(Cmd::Add, &mut audio).unwrap();
        assert!(app
            .queue_command(Cmd::Save("safe".into()), &mut audio)
            .is_err());
        assert_eq!(std::fs::read_to_string(path).unwrap(), "{");
    }
}
