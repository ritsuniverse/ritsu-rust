//! Shared native and converted difficulty selection for the non-standard modes.
use crate::{
    mode_index::Source, mode_launch::Request, native_maps::Entry, App, Audio, Library, Screen,
};
use egui::{Color32, Context, Event, Key};
use ritsu_framework::{keyboard, PreparedAudio};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    thread::{self, JoinHandle},
};
#[path = "native_controls.rs"]
pub(crate) mod controls;
type Task<T> = JoinHandle<Result<T, String>>;
pub(super) trait Mode<const N: usize>: Sized + 'static {
    type Replay: Send;
    const RULESET: ritsu_contracts::profiles::Ruleset;
    const TITLE: &'static str;
    const KEYS: &'static str;
    fn keys(keys: &mut ritsu_contracts::NativeKeys) -> &mut [u16; N];
    fn configure(&mut self, _settings: &ritsu_contracts::Settings) {}
    const LEGEND: &'static str;
    const MODS: &'static [(u32, &'static str)];
    fn scan(dir: &Path, link: Option<&Path>, folder: Option<&Path>) -> Result<Vec<Entry>, String>;
    fn list(dir: &Path, id: &str) -> Result<Vec<Row>, String>;
    fn read(path: &Path, id: &str) -> Result<Self::Replay, String>;
    fn import(path: &Path, md5: &str) -> Result<Self::Replay, String>;
    fn mods(replay: &Self::Replay) -> u32;
    fn replay_rate(replay: &Self::Replay) -> f64;
    fn clock_rate(&self) -> f64;
    fn start(
        track: Arc<Track>,
        mods: u32,
        speed: f64,
        offset: f64,
        replay: Option<Self::Replay>,
    ) -> Result<Self, String>;
    fn capture(audio: &mut Audio, keys: [u16; N]);
    fn run(
        &mut self,
        ctx: &Context,
        audio: &mut Audio,
        keys: [u16; N],
        dir: &Path,
        settings: &mut ritsu_contracts::Settings,
    ) -> Cmd;
    fn result_view(&self) -> Option<ritsu_client::results::NativeResult<'_>>;
    /// The end of a replay, without watching it.
    fn finish(&mut self) -> Result<(), String>;
    fn completed_live(&self) -> bool;
    fn replay(&mut self, cmd: Cmd) -> Option<Self::Replay>;
}
type ExportReplay = Box<dyn Fn(&Path, &str) -> Result<Vec<u8>, String> + Send>;
pub(super) struct Row {
    label: String,
    path: PathBuf,
    export: ExportReplay,
}
macro_rules! mode_io {
    ($maps:ident,$scores:ident) => {
        type Replay = Replay;
        const MODS: &'static [(u32, &'static str)] = MODS;
        fn scan(
            dir: &Path,
            link: Option<&Path>,
            folder: Option<&Path>,
        ) -> Result<Vec<crate::native_maps::Entry>, String> {
            crate::$maps::scan(dir, link, folder)
        }
        fn list(dir: &Path, id: &str) -> Result<Vec<crate::native_hub::Row>, String> {
            Ok(crate::$scores::list(dir, id)?
                .into_iter()
                .map(|(s, path)| {
                    let label = format!(
                        "{}  {}  {:.2}%  {}x  {}",
                        crate::native_hub::speed_label(
                            crate::native_hub::names(MODS, s.mods),
                            s.rate
                        ),
                        s.score,
                        s.acc,
                        s.combo,
                        if s.failed {
                            ritsu_lang::tr("prof.failed").into()
                        } else {
                            crate::native_hub::pp_label(s.pp)
                        }
                    );
                    crate::native_hub::Row::new(label, path, move |path, id| {
                        s.export(&crate::$scores::read(path, id)?.events)
                    })
                })
                .collect())
        }
        fn read(path: &Path, id: &str) -> Result<Replay, String> {
            crate::$scores::read(path, id)
        }
        fn import(path: &Path, md5: &str) -> Result<Replay, String> {
            crate::$scores::import(path, md5)
        }
        fn replay_rate(replay: &Replay) -> f64 {
            replay.rate
        }
        fn clock_rate(&self) -> f64 {
            self.engine.rate
        }
        fn mods(replay: &Replay) -> u32 {
            replay.mods
        }
    };
}
pub(super) use mode_io;
impl Row {
    pub(super) fn new(
        label: String,
        path: PathBuf,
        export: impl Fn(&Path, &str) -> Result<Vec<u8>, String> + Send + 'static,
    ) -> Self {
        Self {
            label,
            path,
            export: Box::new(export),
        }
    }
}
pub(super) fn names(mods: &[(u32, &str)], bits: u32) -> String {
    let names = mods
        .iter()
        .filter(|(bit, _)| {
            bits & bit == *bit
                && !(*bit == 64 && bits & 512 != 0 || *bit == 32 && bits & 16384 != 0)
        })
        .map(|(_, n)| *n)
        .collect::<Vec<_>>()
        .join(" ");
    if names.is_empty() {
        "NM".into()
    } else {
        names
    }
}
pub(super) fn speed_label(mut label: String, rate: Option<f64>) -> String {
    if let Some(rate) = rate {
        label.push_str(&format!(" {rate:.2}x"));
    }
    label
}
pub(super) fn toggle(bits: u32, bit: u32) -> u32 {
    ritsu_contracts::picked::toggle_flag(ritsu_contracts::profiles::Ruleset::Taiko, bits, bit)
}
pub(super) fn valid<const N: usize>(keys: [u16; N]) -> bool {
    keys.iter()
        .enumerate()
        .all(|(i, k)| keyboard::valid(*k) && !matches!(k, 27 | 32) && !keys[..i].contains(k))
}
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Choice {
    Native(usize),
    Convert(usize),
}
pub(super) struct Track {
    pub(super) title: String,
    pub(super) bytes: Vec<u8>,
    pub(super) id: String,
    pub(super) md5: String,
    pub(super) offset: i16,
    pub(super) music: PreparedAudio,
    pub(super) cue: f64,
}
pub(super) struct HubData<R> {
    pub(super) recording: Option<R>,
    pub(super) track: Arc<Track>,
    history: Vec<Row>,
}
pub(super) struct Hub<M: Mode<N>, const N: usize> {
    pub(super) scan: Option<Task<Vec<Entry>>>,
    lookup: Option<Task<(Option<usize>, PathBuf, String)>>,
    watch: Option<PathBuf>,
    local: Option<PathBuf>,
    /// Its results come at once.
    results: bool,
    direct: bool,
    pub(super) queue_completed: bool,
    result_command: Option<Cmd>,
    preview: Option<ritsu_framework::preview::PreviewPlayer>,
    pub(super) preview_attempted: bool,
    native: Vec<Entry>,
    pub(super) loading: Option<Task<HubData<M::Replay>>>,
    pub(super) data: Option<HubData<M::Replay>>,
    pub(super) choice: Choice,
    filter: String,
    mods: u32,
    rate: f64,
    keys: [u16; N],
    binding: Option<usize>,
    game: Option<M>,
    message: String,
    pub(super) offset: f64,
    selected_offset: f64,
    selected: usize,
}
impl<M: Mode<N>, const N: usize> Hub<M, N> {
    pub(super) fn new(app: &mut App) -> Option<Self> {
        if app.screen != Screen::Select || app.launch.is_some() || app.link.busy() {
            return None;
        }
        Some(Self::prepare(app, None))
    }
    pub(super) fn prepare(app: &mut App, request: Option<Request>) -> Self {
        let dir = app.lib.dir.clone();
        let link = app.link.root.clone();
        let folder = app.native_folder.clone();
        let keys = *M::keys(&mut app.settings.native_keys);
        let mut hub = Self {
            scan: request
                .is_none()
                .then(|| thread::spawn(move || M::scan(&dir, link.as_deref(), folder.as_deref()))),
            native: vec![],
            lookup: None,
            watch: None,
            local: None,
            results: false,
            queue_completed: false,
            result_command: None,
            direct: request.as_ref().is_some_and(|r| !r.advanced),
            preview: None,
            preview_attempted: false,
            loading: None,
            data: None,
            choice: Choice::Convert(app.selected),
            filter: String::new(),
            mods: 0,
            rate: 1.,
            keys,
            binding: None,
            game: None,
            message: String::new(),
            offset: app.settings.offset_ms as f64,
            selected_offset: app.settings.map_offset_ms as f64,
            selected: app.selected,
        };
        app.preview.stop();
        if let Some(request) = request {
            hub.mods = request.mods;
            hub.rate = request.rate;
            hub.local = request.local;
            hub.results = request.results;
            match request.source {
                Source::Native(entry) => hub.open_native(entry, &app.lib),
                Source::Convert(i) => hub.select(Choice::Convert(i), &app.lib),
            }
        } else if app.lib.maps.get(app.selected).is_some() {
            hub.select(hub.choice, &app.lib);
        }
        hub
    }
}
impl<M: Mode<N>, const N: usize> Hub<M, N> {
    pub(super) fn open_native(&mut self, entry: Entry, lib: &Library) {
        self.loading = None;
        self.native.push(entry);
        self.select(Choice::Native(self.native.len() - 1), lib);
    }
    pub(super) fn find_replay(&mut self, path: PathBuf, md5: String, lib: &Library) {
        self.loading = None;
        let mut sources = Library::new(lib.dir.clone());
        sources.files = lib.files.clone();
        sources.linked = lib.linked.clone();
        sources.others = lib.others.clone();

        self.lookup = Some(thread::spawn(move || {
            for i in 0..sources.files.len() {
                if sources
                    .source(i)
                    .and_then(|p| crate::osr::map_md5(&p))
                    .as_deref()
                    == Ok(md5.as_str())
                {
                    return Ok((Some(i), path, md5));
                }
            }
            Ok((None, path, md5))
        }));
    }
    fn select(&mut self, choice: Choice, lib: &Library) {
        if self.loading.is_some() {
            return;
        }
        self.preview = None;
        self.preview_attempted = false;
        self.choice = choice;
        self.data = None;
        self.message.clear();
        let direct = self.direct;
        let local = self.local.take();
        let requested_mods = self.mods;
        let requested_rate = self.rate;
        let dir = lib.dir.clone();
        let src = match choice {
            Choice::Native(i) => Ok(self.native[i].clone()),
            Choice::Convert(i) => Err(lib.selection(i)),
        };
        self.loading = Some(thread::spawn(move || {
            let mut audio = Audio::default();
            let (bytes, title, path, offset) = match src {
                Ok(entry) => (
                    entry.read()?,
                    entry.title,
                    entry.audio,
                    entry.online_offset_ms,
                ),
                Err(selected) => {
                    let lib = selected?;
                    let chart = lib.load_chart(0)?;
                    let bytes = std::fs::read(lib.source(0)?).map_err(|e| e.to_string())?;
                    if blake3::hash(&bytes).to_hex().as_str() != chart.id {
                        return Err("Beatmap has changed".into());
                    }
                    lib.prepare_hits(0, &mut audio)?;
                    (
                        bytes,
                        format!("{} [{}]", chart.info.title, chart.info.version),
                        chart.audio,
                        chart.info.catalogue.online_offset_ms,
                    )
                }
            };
            let id = blake3::hash(&bytes).to_hex().to_string();
            let md5 = format!("{:x}", md5::compute(&bytes));
            let cue = rosu_map::from_bytes::<rosu_map::section::general::General>(&bytes)
                .map_or(0., |m| f64::from(m.preview_time).max(0.));
            let recording = local.map(|path| M::read(&path, &id)).transpose()?;
            if recording.as_ref().is_some_and(|r| {
                M::mods(r) != requested_mods || M::replay_rate(r) != requested_rate
            }) {
                return Err("Replay mods changed. Reopen the score.".into());
            }
            let history = if direct {
                Vec::new()
            } else {
                M::list(&dir, &id)?
            };
            audio.prepare_music(&path)?;
            Ok(HubData {
                recording,
                track: Arc::new(Track {
                    title,
                    bytes,
                    id,
                    md5,
                    offset,
                    music: audio.into_prepared()?,
                    cue,
                }),
                history,
            })
        }));
    }
    fn launch(
        &mut self,
        dir: &std::path::Path,
        audio: &mut Audio,
        replay: Option<M::Replay>,
    ) -> Result<(), String> {
        let track = self
            .data
            .as_ref()
            .ok_or("Select a difficulty")?
            .track
            .clone();
        let mods = replay.as_ref().map_or(self.mods, M::mods);
        let speed = replay.as_ref().map_or(self.rate, M::replay_rate);
        let offset = -self.offset * speed
            + if self.choice == Choice::Convert(self.selected) {
                self.selected_offset
            } else {
                0.
            }
            + track.offset as f64 * speed;
        self.preview = None;
        self.preview_attempted = false;
        let live = replay.is_none();
        let mut game = M::start(track.clone(), mods, speed, offset, replay)?;
        if std::mem::take(&mut self.results) && !live {
            game.finish()?;
            self.game = Some(game);
            return Ok(());
        }
        audio.play_native(
            &track.music,
            ritsu_framework::MusicRate::native(mods, speed),
        )?;
        audio.seek_with_lead_in(-1500. * speed);
        if live {
            if let Err(error) =
                crate::recent::record(dir, M::RULESET, &track.id, std::time::SystemTime::now())
            {
                self.message = error;
            }
        }
        audio.resume();
        if live {
            M::capture(audio, self.keys);
        }
        self.game = Some(game);
        Ok(())
    }
    pub(super) fn results(
        &mut self,
    ) -> Option<(
        ritsu_client::results::NativeResult<'_>,
        &mut Option<Cmd>,
        &mut u32,
    )> {
        Some((
            self.game.as_ref()?.result_view()?,
            &mut self.result_command,
            &mut self.mods,
        ))
    }
    pub(super) fn in_game(&self) -> bool {
        self.game.is_some()
    }

    pub(super) fn frame(
        &mut self,
        ctx: &Context,
        audio: &mut Audio,
        lib: &Library,
        settings: &mut ritsu_contracts::Settings,
    ) -> bool {
        if let Some(game) = &mut self.game {
            game.configure(settings);
            let cmd = self
                .result_command
                .take()
                .unwrap_or_else(|| game.run(ctx, audio, self.keys, &lib.dir, settings));
            if cmd == Cmd::PlayAgain {
                self.rate = game.clock_rate();
            }
            if cmd != Cmd::Stay {
                self.queue_completed = self.direct
                    && cmd != Cmd::PlayAgain
                    && (self.queue_completed || game.completed_live());
                let replay = game.replay(cmd);
                audio.stop();
                self.game = None;
                if self.direct && cmd == Cmd::Back {
                    return true;
                }
                if let Some(data) = self.data.as_mut().filter(|_| !self.direct) {
                    match M::list(&lib.dir, &data.track.id) {
                        Ok(rows) => data.history = rows,
                        Err(e) => self.message = e,
                    }
                }
                if cmd != Cmd::Back {
                    if let Err(e) = self.launch(&lib.dir, audio, replay) {
                        self.message = e;
                    }
                }
            }
            return false;
        }
        if self.direct && ctx.input(|i| i.key_pressed(Key::Escape)) {
            return true;
        }
        if self.scan.as_ref().is_some_and(|s| s.is_finished()) {
            match self
                .scan
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Map scan interrupted".into()))
            {
                Ok(entries) => {
                    let present: std::collections::HashSet<_> =
                        self.native.iter().map(|e| e.path.clone()).collect();
                    self.native
                        .extend(entries.into_iter().filter(|e| !present.contains(&e.path)));
                    if self.lookup.is_none()
                        && self.data.is_none()
                        && self.loading.is_none()
                        && !self.native.is_empty()
                    {
                        self.select(Choice::Native(0), lib);
                    }
                }
                Err(e) => self.message = e,
            }
        }
        if self.scan.is_none() && self.lookup.as_ref().is_some_and(|s| s.is_finished()) {
            match self
                .lookup
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Replay lookup interrupted".into()))
            {
                Ok((found, path, md5)) => {
                    let choice = found.map(Choice::Convert).or_else(|| {
                        self.native
                            .iter()
                            .position(|m| {
                                crate::osr::map_md5(&m.path).as_deref() == Ok(md5.as_str())
                            })
                            .map(Choice::Native)
                    });
                    if let Some(choice) = choice {
                        self.watch = Some(path);
                        self.select(choice, lib);
                    } else {
                        self.message = "Local replay difficulty not installed".into();
                    }
                }
                Err(e) => self.message = e,
            }
        }
        if self.loading.as_ref().is_some_and(|s| s.is_finished()) {
            match self
                .loading
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Loading interrupted".into()))
            {
                Ok(mut data) => {
                    let recording = data.recording.take();
                    self.data = Some(data);
                    if self.direct {
                        match self.launch(&lib.dir, audio, recording) {
                            Ok(()) => {
                                ctx.request_repaint();
                                return false;
                            }
                            Err(e) => self.message = e,
                        }
                    }
                    if let Some(path) = self.watch.take() {
                        match M::import(&path, &self.data.as_ref().unwrap().track.md5)
                            .and_then(|r| self.launch(&lib.dir, audio, Some(r)))
                        {
                            Ok(()) => return false,
                            Err(e) => self.message = e,
                        }
                    }
                }
                Err(e) => {
                    self.watch = None;
                    self.message = e;
                }
            }
        }
        if self.direct {
            return crate::mode_launch::waiting(ctx, &self.message);
        }
        if !self.preview_attempted && self.lookup.is_none() {
            if let Some(data) = &self.data {
                let track = &data.track;
                self.preview_attempted = true;
                self.preview = audio
                    .preview_music_at_rate(
                        &track.music,
                        track.cue,
                        ritsu_framework::Entrance::Change,
                        ritsu_framework::MusicRate::native(self.mods, self.rate),
                    )
                    .ok();
            }
        }
        if self.scan.is_some() || self.loading.is_some() || self.lookup.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(32));
        }
        let esc = ctx.input(|i| i.key_pressed(Key::Escape));
        if let Some(index) = self.binding {
            let key = keyboard::take().or_else(|| {
                ctx.input(|i| {
                    i.events.iter().find_map(|e| match e {
                        Event::Key {
                            key,
                            physical_key,
                            pressed: true,
                            repeat: false,
                            ..
                        } => keyboard::fallback(physical_key.unwrap_or(*key)),
                        _ => None,
                    })
                })
            });
            if esc || key.is_some() {
                self.binding = None;
                keyboard::arm(false);
            }
            if let Some(k) = key.filter(|_| !esc) {
                let mut keys = self.keys;
                keys[index] = k;
                if !valid(keys) {
                    self.message = "Choose distinct keys. Space and Esc are reserved.".into();
                } else {
                    match crate::library::atomic(
                        &lib.dir.join(M::KEYS),
                        &serde_json::to_vec(&keys.as_slice()).unwrap(),
                    ) {
                        Ok(()) => {
                            *M::keys(&mut settings.native_keys) = keys;
                            self.keys = keys;
                            self.message.clear();
                        }
                        Err(e) => self.message = e,
                    }
                }
            }
        } else if esc {
            return true;
        }
        let mut back = false;
        let mut choice = None;
        let mut play = None;
        if let Some(data) = &self.data {
            if let Some(path) = ctx.input(|i| {
                i.raw
                    .dropped_files
                    .iter()
                    .filter_map(|f| f.path.clone())
                    .find(|p| {
                        p.extension().is_some_and(|e| {
                            e.eq_ignore_ascii_case("osr") || e.eq_ignore_ascii_case("orr")
                        })
                    })
            }) {
                play = Some(M::import(&path, &data.track.md5).map(Some));
            }
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button(ritsu_lang::tr("hub.back")).clicked() {
                    back = true;
                }
                ui.heading(M::TITLE);
                if self.scan.is_some() {
                    ui.spinner();
                } else {
                    ui.label(ritsu_lang::fill(
                        "hub.count",
                        &[
                            ("native", &self.native.len()),
                            ("converted", &lib.maps.len()),
                        ],
                    ));
                }
            });
            if !self.message.is_empty() {
                ui.colored_label(Color32::LIGHT_RED, ritsu_lang::said(&self.message));
            }
            ui.columns(2, |col| {
                let ui = &mut col[0];
                ui.add(
                    egui::TextEdit::singleline(&mut self.filter)
                        .hint_text(ritsu_lang::tr("hub.search"))
                        .desired_width(f32::INFINITY),
                );
                let query = self.filter.to_lowercase();
                egui::ScrollArea::vertical()
                    .id_salt("ruleset-list")
                    .show(ui, |ui| {
                        ui.add_enabled_ui(self.loading.is_none() && self.lookup.is_none(), |ui| {
                            ui.strong(ritsu_lang::tr("hub.native"));
                            for (i, map) in self.native.iter().enumerate() {
                                if map.title.to_lowercase().contains(&query)
                                    && ui
                                        .selectable_label(
                                            self.choice == Choice::Native(i),
                                            &map.title,
                                        )
                                        .clicked()
                                {
                                    choice = Some(Choice::Native(i));
                                }
                            }
                            ui.separator();
                            ui.strong(ritsu_lang::tr("hub.from"));
                            for (i, map) in lib.maps.iter().enumerate() {
                                let name =
                                    format!("{} · {} [{}]", map.artist, map.title, map.version);
                                if name.to_lowercase().contains(&query)
                                    && ui
                                        .selectable_label(self.choice == Choice::Convert(i), name)
                                        .clicked()
                                {
                                    choice = Some(Choice::Convert(i));
                                }
                            }
                        });
                    });
                egui::ScrollArea::vertical()
                    .id_salt("ruleset-detail")
                    .show(&mut col[1], |ui| {
                        if self.loading.is_some() {
                            ui.spinner();
                        }
                        if let Some(data) = &self.data {
                            ui.heading(&data.track.title);
                        }
                        ui.separator();
                        ui.strong(ritsu_lang::tr("select.mods"));
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(ritsu_lang::tr("mods.reset")).clicked() {
                                self.mods = 0;
                                self.rate = 1.;
                            }
                            for &(bit, name) in M::MODS {
                                if ui
                                    .selectable_label(toggle(self.mods, bit) & bit == 0, name)
                                    .clicked()
                                {
                                    self.mods = toggle(self.mods, bit);
                                    if bit & (ritsu_contracts::mods::HT | ritsu_contracts::mods::NC)
                                        != 0
                                    {
                                        self.rate = ritsu_contracts::mods::native_rate(self.mods);
                                    }
                                }
                            }
                        });
                        ui.strong(ritsu_lang::tr(M::LEGEND));
                        ui.horizontal_wrapped(|ui| {
                            for (i, &key) in self.keys.iter().enumerate() {
                                if ui
                                    .button(if self.binding == Some(i) {
                                        ritsu_lang::tr("hub.press").into()
                                    } else {
                                        keyboard::label(key)
                                    })
                                    .clicked()
                                {
                                    self.binding = Some(i);
                                    keyboard::arm(true);
                                }
                            }
                        });
                        ui.label(ritsu_lang::tr("hub.pause"));
                        ui.separator();
                        if let Some(data) = &self.data {
                            ui.add_enabled_ui(self.binding.is_none(), |ui| {
                                if ui
                                    .button(ritsu_lang::fill(
                                        "hub.play",
                                        &[
                                            ("mods", &names(M::MODS, self.mods)),
                                            ("rate", &format!("{:.2}", self.rate)),
                                        ],
                                    ))
                                    .clicked()
                                {
                                    play = Some(Ok(None));
                                }
                                if ui.button(ritsu_lang::tr("hub.open")).clicked() {
                                    if let Some(path) = ritsu_client::ruleset_replay_source() {
                                        play = Some(M::import(&path, &data.track.md5).map(Some));
                                    }
                                }
                                ui.separator();
                                ui.strong(ritsu_lang::tr("hub.scores"));
                                if data.history.is_empty() {
                                    ui.label(ritsu_lang::tr("hub.no_score"));
                                }
                                for row in &data.history {
                                    let path = &row.path;
                                    ui.horizontal_wrapped(|ui| {
                                        if ui.button(ritsu_lang::tr("hub.watch")).clicked() {
                                            play = Some(M::read(path, &data.track.id).map(Some));
                                        }
                                        ui.label(&row.label);
                                        if ui.button(ritsu_lang::tr("hub.export")).clicked() {
                                            let result = (row.export)(path, &data.track.id)
                                                .and_then(|bytes| {
                                                    if let Some(path) =
                                                        ritsu_client::replay_destination()
                                                    {
                                                        crate::files::export_source(
                                                            path, &bytes, false,
                                                        )?;
                                                    }
                                                    Ok(())
                                                });
                                            if let Err(e) = result {
                                                self.message = e;
                                            }
                                        }
                                    });
                                }
                            });
                        }
                    });
            });
        });
        if let Some(c) = choice {
            self.select(c, lib);
        }
        if let Some(action) = play {
            if let Err(e) = action.and_then(|r| self.launch(&lib.dir, audio, r)) {
                self.message = e;
            }
        }
        back
    }
}
pub(super) fn pp_label(pp: Option<f64>) -> String {
    pp.map_or_else(|| "— pp".into(), |v| format!("{v:.2} pp"))
}
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Cmd {
    Stay,
    Back,
    Retry,
    Watch,
    PlayAgain,
}

impl App {
    /// Render a finished session instead of polling gameplay. The hub consumes
    /// Back, Watch or Retry in the same frame and keeps ownership of its audio.
    pub(super) fn native_results_frame(&mut self, ctx: &Context, audio: &mut Audio) -> bool {
        use ritsu_contracts::Action;
        let selected = self.browser_selected();
        let revision = self.browser_revision();
        let over = self.is_over();
        let Some((result, command, mods)) = self
            .practice
            .as_mut()
            .and_then(Hub::results)
            .or_else(|| self.catch.as_mut().and_then(Hub::results))
            .or_else(|| self.mania.as_mut().and_then(crate::mania_ui::Hub::results))
        else {
            self.speedrun.observe_result(None);
            return false;
        };
        self.speedrun.observe_result(
            (!result.replay && !result.failed).then(|| result.judgements.ruleset()),
        );
        self.over = result.failed && !result.replay && over;
        // An advanced session or opened replay need not be the selected row.
        // Never apply library edits to a different difficulty.
        let lib = self.modes.projection.as_ref().unwrap_or(&self.lib);
        let map = lib
            .ids
            .get(selected)
            .filter(|id| {
                id.as_str() == result.id && self.modes.mode == Some(result.judgements.ruleset())
            })
            .and_then(|_| lib.maps.get(selected));
        if self.ui.results_picker_open() && map.is_some() {
            if let Some(snapshot) = self.collections.sync(lib, revision) {
                self.ui.set_collections(snapshot);
            }
        }
        let action = self.ui.native_results(
            ctx,
            &result,
            map,
            selected,
            revision,
            &self.settings.interface,
        );
        match action {
            Action::Collection(edit) => {
                let status = self.collections.edit(lib, revision, edit);
                self.ui.results_edit_error(status.err());
            }
            Action::Queue(cmd) => {
                let status = self.queue_command(cmd, audio);
                self.ui.native_queue_result(status);
            }
            Action::Back | Action::Retry | Action::Replay => {
                *command = Some(match action {
                    Action::Back => Cmd::Back,
                    // There is no other try.
                    Action::Retry if self.over => Cmd::Back,
                    Action::Retry => {
                        *mods = result.bits;
                        Cmd::PlayAgain
                    }
                    _ => Cmd::Watch,
                });
                return false;
            }
            _ => {}
        }
        true
    }
}
#[cfg(test)]
mod shared_select_tests {
    use super::*;
    use ritsu_contracts::profiles::Ruleset;

    #[test]
    fn result_keeps_converted_map_and_routes_footer_actions() {
        use ritsu_contracts::Action;
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let mut audio = Audio::default();
        app.switch_mode(Ruleset::Taiko).unwrap();
        let start = std::time::Instant::now();
        while app.browser_library().maps.is_empty() {
            app.tick_mode_index().unwrap();
            assert!(start.elapsed() < std::time::Duration::from_secs(30));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        app.mode_action(Action::Play, &mut audio).unwrap();
        let hub = app.practice.as_mut().unwrap();
        let data = hub.loading.take().unwrap().join().unwrap().unwrap();
        let id = data.track.id.clone();
        hub.game = Some(
            crate::taiko::Game::start(data.track.clone(), hub.mods, hub.rate, 0., None).unwrap(),
        );
        hub.data = Some(data);
        let ctx = Context::default();
        audio.start_silent(false);
        audio.seek_with_lead_in(600000.);
        let _ = ctx.run(Default::default(), |ctx| {
            hub.frame(ctx, &mut audio, &app.lib, &mut app.settings);
        });
        let row = hub.results().unwrap().0;
        assert_eq!(row.id, id);
        assert!(!row.replay);
        assert_eq!(app.browser_library().ids[app.browser_selected()], id);
        let draw = |app: &mut App, audio: &mut Audio, width: f32, events: Vec<Event>| {
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, width * 0.5625),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    app.native_results_frame(ctx, audio);
                },
            );
        };
        draw(&mut app, &mut audio, 480., vec![]);
        draw(&mut app, &mut audio, 1280., vec![]);
        let click = |app: &mut App, audio: &mut Audio, x: f32| {
            let pos = egui::pos2(x, 685.);
            for pressed in [true, false] {
                draw(
                    app,
                    audio,
                    1280.,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            pressed,
                            button: egui::PointerButton::Primary,
                            modifiers: Default::default(),
                        },
                    ],
                );
            }
        };
        click(&mut app, &mut audio, 240.);
        assert!(app.practice.as_mut().unwrap().result_command.take() == Some(Cmd::Watch));
        click(&mut app, &mut audio, 1200.);
        assert!(app.practice.as_mut().unwrap().result_command.take() == Some(Cmd::PlayAgain));
        click(&mut app, &mut audio, 1060.);
        assert!(app.ui.results_picker_open());
        draw(&mut app, &mut audio, 1280., vec![]);
        assert_eq!(crate::taiko_scores::list(dir.path(), &id).unwrap().len(), 1);
    }
    #[test]
    fn preselected_hubs_skip_scan_and_pause_before_exiting() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let mut audio = Audio::default();
        let source = app.lib.source(app.selected).unwrap();
        let path = source.with_file_name("native.osu");
        std::fs::write(
            &path,
            std::fs::read_to_string(source)
                .unwrap()
                .replace("Mode: 0", "Mode: 1"),
        )
        .unwrap();
        let entry = crate::taiko_maps::single(&path).unwrap();
        assert!(app
            .launch_mode(
                Ruleset::Catch,
                Source::Native(entry.clone()),
                0,
                false,
                &mut audio
            )
            .is_err());
        app.launch_mode(Ruleset::Taiko, Source::Native(entry), 64, false, &mut audio)
            .unwrap();
        let mut hub = app.practice.take().unwrap();
        assert!(hub.direct && hub.scan.is_none() && hub.mods == 64);
        assert!(hub.choice == Choice::Native(0));
        let data = hub.loading.take().unwrap().join().unwrap().unwrap();
        hub.game = Some(
            crate::taiko::Game::start(data.track.clone(), hub.mods, hub.rate, 0., None).unwrap(),
        );
        hub.data = Some(data);
        let mut input = egui::RawInput::default();
        input.events.push(Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        });
        let mut exited = false;
        let _ = Context::default().run(input, |ctx| {
            exited |= hub.frame(ctx, &mut audio, &app.lib, &mut app.settings);
        });
        assert!(!exited && hub.game.is_some());
        hub.result_command = Some(Cmd::Back);
        assert!(hub.frame(&Context::default(), &mut audio, &app.lib, &mut app.settings));
        assert!(hub.game.is_none() && !hub.queue_completed);

        app.launch_mode(
            Ruleset::Catch,
            Source::Convert(app.selected),
            8,
            true,
            &mut audio,
        )
        .unwrap();
        let mut catch = app.catch.take().unwrap();
        assert!(!catch.direct && catch.scan.is_none() && catch.mods == 8);
        assert!(catch.choice == Choice::Convert(app.selected));
        catch.loading.take().unwrap().join().unwrap().unwrap();
    }
}
