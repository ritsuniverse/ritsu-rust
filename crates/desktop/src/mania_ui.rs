use crate::{
    mania_maps::{self, Entry},
    mania_playback,
    mania_scores::{self as scores, Replay, Score, Strike},
    mode_index::Source,
    mode_launch::Request,
    App, Audio, Library, Screen,
};
use egui::{pos2, Align2, Color32, Context, Event, FontId, Key, Rect};
use ritsu_core::mania::{Engine, DS, KEY_FLAGS, KEY_MODS};
use ritsu_framework::{keyboard, GameplayInputKind, PreparedAudio};
use std::{
    path::PathBuf,
    sync::Arc,
    thread::{self, JoinHandle},
};

type Task<T> = JoinHandle<Result<T, String>>;
pub(super) const MODS: &[(u32, &str)] = &[
    (1, "NF"),
    (2, "EZ"),
    (256, "HT"),
    (16, "HR"),
    (32, "SD"),
    (16416, "PF"),
    (64, "DT"),
    (576, "NC"),
    (8, "HD"),
    (1024, "FL"),
    (1 << 20, "FI"),
    (1 << 30, "MR"),
    (DS, "DS"),
    (KEY_FLAGS[0], "1K"),
    (KEY_FLAGS[1], "2K"),
    (KEY_FLAGS[2], "3K"),
    (KEY_FLAGS[3], "4K"),
    (KEY_FLAGS[4], "5K"),
    (KEY_FLAGS[5], "6K"),
    (KEY_FLAGS[6], "7K"),
    (KEY_FLAGS[7], "8K"),
    (KEY_FLAGS[8], "9K"),
];
fn names(bits: u32) -> String {
    let mut names = MODS
        .iter()
        .filter(|(bit, _)| bit & (KEY_MODS | DS) == 0)
        .filter(|(bit, _)| {
            bits & bit == *bit
                && !(*bit == 64 && bits & 512 != 0 || *bit == 32 && bits & 16384 != 0)
        })
        .map(|(_, n)| *n)
        .collect::<Vec<_>>()
        .join(" ");
    if bits & DS != 0 {
        names.insert_str(0, "DS ");
    }
    if let Some(i) = KEY_FLAGS.iter().position(|k| bits & k != 0) {
        return format!("{}K {names}", i + 1);
    }
    if names.is_empty() {
        "NM".into()
    } else {
        names
    }
}
pub(super) fn toggle(bits: u32, bit: u32) -> u32 {
    ritsu_contracts::picked::toggle_flag(ritsu_contracts::profiles::Ruleset::Mania, bits, bit)
}
#[derive(Clone, Copy, PartialEq)]
enum Choice {
    Native(usize),
    Convert(usize),
}
struct Track {
    title: String,
    bytes: Vec<u8>,
    id: String,
    md5: String,
    offset: i16,
    music: PreparedAudio,
    cue: f64,
    keys: u8,
    stars: f64,
}
struct HubData {
    recording: Option<Replay>,
    // Direct launches already know the mods, so convert once on the loading thread.
    prepared: Option<Engine>,
    track: Arc<Track>,
    history: Vec<(Score, PathBuf)>,
}
pub(super) struct Hub {
    scan: Option<Task<Vec<Entry>>>,
    lookup: Option<Task<(Option<usize>, PathBuf, String)>>,
    watch: Option<PathBuf>,
    local: Option<PathBuf>,
    /// Its results come at once.
    results: bool,
    direct: bool,
    pub(super) queue_completed: bool,
    result_command: Option<Cmd>,
    preview: Option<ritsu_framework::preview::PreviewPlayer>,
    preview_attempted: bool,
    native: Vec<Entry>,
    loading: Option<Task<HubData>>,
    data: Option<HubData>,
    choice: Choice,
    filter: String,
    last_query: String,
    rows: Vec<(Choice, String)>,
    filtered: Vec<usize>,
    mods: u32,
    rate: f64,
    keys: keyboard::ManiaKeys,
    binding: Option<(u8, usize)>,
    game: Option<Game>,
    message: String,
    offset: f64,
    selected_offset: f64,
    selected: usize,
}
impl App {
    pub(super) fn start_mania(&mut self) {
        if self.screen != Screen::Select || self.launch.is_some() || self.link.busy() {
            return;
        }
        self.prepare_mania(None);
    }
    pub(super) fn prepare_mania(&mut self, request: Option<Request>) {
        let dir = self.lib.dir.clone();
        let link = self.link.root.clone();
        let folder = self.native_folder.clone();
        let keys = self.settings.native_keys.mania.clone();
        let mut hub = Hub {
            scan: request.is_none().then(|| {
                thread::spawn(move || mania_maps::scan(&dir, link.as_deref(), folder.as_deref()))
            }),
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
            choice: Choice::Convert(self.selected),
            filter: String::new(),
            last_query: String::new(),
            rows: vec![],
            filtered: vec![],
            mods: 0,
            rate: 1.,
            keys,
            binding: None,
            game: None,
            message: String::new(),
            offset: self.settings.offset_ms as f64,
            selected_offset: self.settings.map_offset_ms as f64,
            selected: self.selected,
        };
        self.preview.stop();
        if let Some(request) = request {
            hub.mods = request.mods;
            hub.rate = request.rate;
            hub.local = request.local;
            hub.results = request.results;
            match request.source {
                Source::Native(entry) => hub.open_native(entry, &self.lib),
                Source::Convert(i) => hub.select(Choice::Convert(i), &self.lib),
            }
        }
        self.mania = Some(hub);
    }
}
impl Hub {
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
        if matches!(choice, Choice::Native(_)) {
            self.mods &= !(KEY_MODS | DS);
        }
        self.choice = choice;
        self.data = None;
        self.message.clear();
        let direct = self.direct;
        let local = self.local.take();
        let requested_mods = self.mods;
        let requested_rate = self.rate;
        let initial_mods = if direct { self.mods } else { 0 };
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
            let engine = Engine::with_rate(
                &bytes,
                initial_mods,
                if direct { requested_rate } else { 1. },
            )?;
            let recording = local.map(|path| scores::read(&path, &id)).transpose()?;
            if recording
                .as_ref()
                .is_some_and(|r| r.mods != requested_mods || r.rate != requested_rate)
            {
                return Err("Replay mods changed. Reopen the score.".into());
            }
            let history = if direct {
                Vec::new()
            } else {
                scores::list(&dir, &id)?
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
                    keys: engine.keys(),
                    stars: engine.stars,
                }),
                prepared: direct.then_some(engine),
                history,
            })
        }));
    }
    fn launch(
        &mut self,
        dir: &std::path::Path,
        audio: &mut Audio,
        replay: Option<Replay>,
    ) -> Result<(), String> {
        let data = self.data.as_mut().ok_or("Select a difficulty")?;
        let track = data.track.clone();
        let mods = replay.as_ref().map_or(self.mods, |r| r.mods);
        let speed = replay.as_ref().map_or(self.rate, |r| r.rate);
        let engine = match data.prepared.take() {
            Some(engine) if mods == self.mods && engine.rate == speed => engine,
            _ => Engine::with_rate(&track.bytes, mods, speed)?,
        };
        if replay.as_ref().is_some_and(|r| r.keys != engine.keys()) {
            return Err("Replay key count does not match the map".into());
        }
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
        let mut game = Game {
            track,
            mods,
            engine,
            offset,
            controls: Default::default(),
            paused: false,
            done: false,
            replay: replay.is_some(),
            events: replay.map(|r| r.events).unwrap_or_default(),
            cursor: 0,
            held: 0,
            presses: [0; 32],
            result: None,
            message: String::new(),
        };
        if std::mem::take(&mut self.results) && !live {
            game.finish()?;
            self.game = Some(game);
            return Ok(());
        }
        audio.play_native(
            &game.track.music,
            ritsu_framework::MusicRate::native(mods, speed),
        )?;
        audio.seek_with_lead_in(-1500. * speed);
        if live {
            if let Err(error) = crate::recent::record(
                dir,
                ritsu_contracts::profiles::Ruleset::Mania,
                &game.track.id,
                std::time::SystemTime::now(),
            ) {
                self.message = error;
            }
        }
        audio.resume();
        if live {
            audio.set_mania_input(Some(self.keys.keys(game.engine.keys())));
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
            let cmd = self.result_command.take().unwrap_or_else(|| {
                game.frame(
                    ctx,
                    audio,
                    self.keys.keys(game.engine.keys()),
                    &lib.dir,
                    settings,
                )
            });
            if cmd == Cmd::PlayAgain {
                self.rate = game.engine.rate;
            }
            if cmd != Cmd::Stay {
                self.queue_completed = self.direct
                    && cmd != Cmd::PlayAgain
                    && (self.queue_completed || (game.done && !game.replay));
                let replay = if (game.replay && cmd != Cmd::PlayAgain) || cmd == Cmd::Watch {
                    Some(Replay {
                        mods: game.mods,
                        rate: game.engine.rate,
                        keys: game.engine.keys(),
                        events: std::mem::take(&mut game.events),
                    })
                } else {
                    None
                };
                audio.set_mania_input(None);
                audio.stop();
                self.game = None;
                if self.direct && cmd == Cmd::Back {
                    return true;
                }
                if let Some(data) = self.data.as_mut().filter(|_| !self.direct) {
                    match scores::list(&lib.dir, &data.track.id) {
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
                .unwrap_or_else(|_| Err("Mania scan interrupted".into()))
            {
                Ok(entries) => {
                    let present: std::collections::HashSet<_> =
                        self.native.iter().map(|e| e.path.clone()).collect();
                    self.native
                        .extend(entries.into_iter().filter(|e| !present.contains(&e.path)));
                    if self.lookup.is_none() && self.data.is_none() && self.loading.is_none() {
                        if !self.native.is_empty() {
                            self.select(Choice::Native(0), lib);
                        } else if self.selected < lib.maps.len() {
                            self.select(Choice::Convert(self.selected), lib);
                        }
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
                        self.message = "Mania replay difficulty not installed".into();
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
                        match {
                            let t = &self.data.as_ref().unwrap().track;
                            scores::import(&path, &t.md5, &t.bytes)
                        }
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
                match audio.preview_music_at_rate(
                    &track.music,
                    track.cue,
                    ritsu_framework::Entrance::Change,
                    ritsu_framework::MusicRate::native(self.mods, self.rate),
                ) {
                    Ok(player) => self.preview = Some(player),
                    Err(e) if self.message.is_empty() => {
                        self.message = format!("Preview unavailable · {e}")
                    }
                    Err(_) => {}
                }
            }
        }
        if self.scan.is_some() || self.loading.is_some() || self.lookup.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(32));
        }
        let esc = ctx.input(|i| i.key_pressed(Key::Escape));
        if let Some((count, index)) = self.binding {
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
                let mut keys = self.keys.clone();
                if !keys.bind(count, index, k) {
                    self.message = "Choose a distinct key. Esc is reserved.".into();
                } else {
                    match crate::library::atomic(
                        &lib.dir.join("mania-keys.json"),
                        &serde_json::to_vec(&keys).unwrap(),
                    ) {
                        Ok(()) => {
                            settings.native_keys.mania = keys.clone();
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
                play = Some(scores::import(&path, &data.track.md5, &data.track.bytes).map(Some));
            }
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button(ritsu_lang::tr("hub.back")).clicked() {
                    back = true;
                }
                ui.heading("osu!mania");
                if self.native.is_empty() && lib.maps.is_empty() && self.scan.is_none() {
                    ui.label(ritsu_lang::tr("hub.none"));
                }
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
                let rebuild = self.rows.len() != self.native.len() + lib.maps.len();
                if rebuild {
                    self.rows = self
                        .native
                        .iter()
                        .enumerate()
                        .map(|(i, m)| (Choice::Native(i), format!("Native · {}", m.title)))
                        .chain(lib.maps.iter().enumerate().map(|(i, m)| {
                            (
                                Choice::Convert(i),
                                format!("Convert · {} · {} [{}]", m.artist, m.title, m.version),
                            )
                        }))
                        .collect();
                }
                if rebuild || self.last_query != query {
                    self.filtered = self
                        .rows
                        .iter()
                        .enumerate()
                        .filter_map(|(i, (_, name))| {
                            let name = name.to_lowercase();
                            query
                                .split_whitespace()
                                .all(|word| name.contains(word))
                                .then_some(i)
                        })
                        .collect();
                    self.last_query = query;
                }
                if self.filtered.is_empty() && self.scan.is_none() {
                    ui.label(ritsu_lang::tr("hub.no_match"));
                }
                ui.add_enabled_ui(
                    self.loading.is_none() && self.lookup.is_none() && self.binding.is_none(),
                    |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("mania-list")
                            .show_rows(ui, 24., self.filtered.len(), |ui, range| {
                                for i in range {
                                    let (id, name) = &self.rows[self.filtered[i]];
                                    let button =
                                        egui::SelectableLabel::new(self.choice == *id, name);
                                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                                    if ui
                                        .add_sized([ui.available_width(), 24.], button)
                                        .on_hover_text(name)
                                        .clicked()
                                    {
                                        choice = Some(*id);
                                    }
                                }
                            });
                    },
                );
                egui::ScrollArea::vertical()
                    .id_salt("mania-detail")
                    .show(&mut col[1], |ui| {
                        if self.loading.is_some() {
                            ui.spinner();
                        }
                        if let Some(data) = &self.data {
                            ui.heading(&data.track.title);
                            ui.label(ritsu_lang::fill(
                                "hub.stars",
                                &[
                                    ("keys", &data.track.keys),
                                    ("stars", &format!("{:.2}", data.track.stars)),
                                ],
                            ));
                        }
                        ui.separator();
                        ui.strong(ritsu_lang::tr("select.mods"));
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(ritsu_lang::tr("mods.reset")).clicked() {
                                self.mods = 0;
                                self.rate = 1.;
                            }
                            for &(bit, name) in
                                MODS.iter().filter(|(bit, _)| bit & (KEY_MODS | DS) == 0)
                            {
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
                        if matches!(self.choice, Choice::Convert(_)) {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(ritsu_lang::tr("hub.conversion"));
                                if ui
                                    .selectable_label(self.mods & DS != 0, "DS")
                                    .on_hover_text(ritsu_lang::tr("hub.stages"))
                                    .clicked()
                                {
                                    self.mods ^= DS;
                                }
                                if ui
                                    .selectable_label(
                                        self.mods & KEY_MODS == 0,
                                        ritsu_lang::tr("hub.auto"),
                                    )
                                    .clicked()
                                {
                                    self.mods &= !KEY_MODS;
                                }
                                for (i, k) in KEY_FLAGS.iter().enumerate() {
                                    if ui
                                        .selectable_label(self.mods & k != 0, format!("{}K", i + 1))
                                        .clicked()
                                    {
                                        self.mods = (self.mods & !KEY_MODS) | k;
                                    }
                                }
                            });
                        }
                        let count = KEY_FLAGS
                            .iter()
                            .position(|k| self.mods & k != 0)
                            .map(|i| i as u8 + 1)
                            .unwrap_or_else(|| self.data.as_ref().map_or(4, |d| d.track.keys));
                        let count = if self.mods & DS != 0 {
                            count * 2
                        } else {
                            count
                        };
                        ui.strong(ritsu_lang::fill("hub.rebind", &[("keys", &count)]));

                        ui.horizontal_wrapped(|ui| {
                            for (i, &key) in self.keys.keys(count).iter().enumerate() {
                                if ui
                                    .button(if self.binding == Some((count, i)) {
                                        ritsu_lang::tr("hub.press").into()
                                    } else {
                                        keyboard::label(key)
                                    })
                                    .clicked()
                                {
                                    self.binding = Some((count, i));
                                    keyboard::arm(true);
                                }
                            }
                        });
                        if ui.small_button(ritsu_lang::tr("hub.reset")).clicked() {
                            let mut keys = self.keys.clone();
                            keys.reset(count);
                            match crate::library::atomic(
                                &lib.dir.join("mania-keys.json"),
                                &serde_json::to_vec(&keys).unwrap(),
                            ) {
                                Ok(()) => {
                                    settings.native_keys.mania = keys.clone();
                                    self.keys = keys;
                                    self.message.clear();
                                }
                                Err(e) => self.message = e,
                            }
                        }
                        ui.label(ritsu_lang::tr("hub.pause"));
                        ui.separator();
                        if let Some(data) = &self.data {
                            ui.add_enabled_ui(self.binding.is_none(), |ui| {
                                if ui
                                    .button(ritsu_lang::fill(
                                        "hub.play",
                                        &[
                                            ("mods", &names(self.mods)),
                                            ("rate", &format!("{:.2}", self.rate)),
                                        ],
                                    ))
                                    .clicked()
                                {
                                    play = Some(Ok(None));
                                }
                                if ui.button(ritsu_lang::tr("hub.open")).clicked() {
                                    if let Some(path) = ritsu_client::ruleset_replay_source() {
                                        play = Some(
                                            scores::import(
                                                &path,
                                                &data.track.md5,
                                                &data.track.bytes,
                                            )
                                            .map(Some),
                                        );
                                    }
                                }
                                ui.separator();
                                ui.strong(ritsu_lang::tr("hub.scores"));
                                if data.history.is_empty() {
                                    ui.label(ritsu_lang::tr("hub.no_score"));
                                }
                                for (s, path) in &data.history {
                                    ui.horizontal_wrapped(|ui| {
                                        if ui.button(ritsu_lang::tr("hub.watch")).clicked() {
                                            play =
                                                Some(scores::read(path, &data.track.id).map(Some));
                                        }
                                        ui.label(format!(
                                            "{}K  {}  {}  {:.2}%  {}x  {}",
                                            s.keys,
                                            crate::native_hub::speed_label(names(s.mods), s.rate),
                                            s.score,
                                            s.acc,
                                            s.combo,
                                            if s.failed {
                                                ritsu_lang::tr("prof.failed").into()
                                            } else {
                                                pp_label(s.pp)
                                            }
                                        ));
                                        if ui.button(ritsu_lang::tr("hub.export")).clicked() {
                                            if let Err(e) = scores::read(path, &data.track.id)
                                                .and_then(|r| export(s, &r.events))
                                            {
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
fn pp_label(pp: Option<f64>) -> String {
    pp.map_or_else(|| "— pp".into(), |v| format!("{v:.2} pp"))
}
fn export(score: &Score, events: &[Strike]) -> Result<(), String> {
    let bytes = score.export(events)?;
    if let Some(path) = ritsu_client::replay_destination() {
        crate::files::export_source(path, &bytes, false)?;
    }
    Ok(())
}
use crate::native_hub::Cmd;
struct Game {
    track: Arc<Track>,
    engine: Engine,
    mods: u32,
    offset: f64,
    controls: crate::native_hub::controls::Controls,
    paused: bool,
    done: bool,
    replay: bool,
    events: Vec<Strike>,
    cursor: usize,
    held: u32,
    presses: [u32; 32],
    result: Option<Score>,
    message: String,
}
impl Game {
    fn result_view(&self) -> Option<ritsu_client::results::NativeResult<'_>> {
        use ritsu_client::results::{Judgements, NativeResult};

        let r = self.result.as_ref()?;
        Some(NativeResult {
            id: &r.id,
            bits: r.mods,
            title: &self.track.title,
            mods: crate::native_hub::speed_label(names(r.mods), r.rate),
            stars: self.engine.stars,
            replay: self.replay,
            score: r.score,
            combo: r.combo,
            accuracy: r.acc,
            grade: r.grade(),
            pp: r.pp,
            failed: r.failed,
            message: &self.message,
            judgements: Judgements::Mania {
                keys: r.keys,
                perfect: r.perfect,
                great: r.great,
                good: r.good,
                ok: r.ok,
                meh: r.meh,
                miss: r.miss,
            },
        })
    }
    fn score(&self) -> Score {
        Score::from_engine(
            &self.engine,
            self.track.id.clone(),
            self.track.md5.clone(),
            self.mods,
            self.engine.keys(),
        )
    }
    /// The end of a replay, without watching it.
    fn finish(&mut self) -> Result<(), String> {
        self.replay_to(self.engine.end() + 1000.)?;
        self.done = true;
        self.result = Some(self.score());
        Ok(())
    }
    fn seek(&mut self, target: f64, audio: &mut Audio) -> Result<(), String> {
        self.replay_to(target)?;
        audio.seek_with_lead_in(target + self.offset);
        Ok(())
    }
    fn replay_to(&mut self, target: f64) -> Result<(), String> {
        let replay = Replay {
            mods: self.mods,
            rate: self.engine.rate,
            keys: self.engine.keys(),
            events: std::mem::take(&mut self.events),
        };
        let result = mania_playback::seek(&self.track.bytes, &replay, target);
        self.events = replay.events;
        (self.engine, self.cursor) = result?;
        (self.held, self.presses) = (0, [0; 32]);
        for i in 0..self.cursor {
            self.hold(self.events[i].1);
        }
        Ok(())
    }
    fn hold(&mut self, next: u32) {
        let struck = next & !self.held;
        for (lane, count) in self.presses.iter_mut().enumerate() {
            *count += struck >> lane & 1;
        }
        self.held = next;
    }
    fn sample(audio: &mut Audio, mask: u32, count: u8) {
        for lane in 0..count {
            if mask & (1 << lane) != 0 {
                let pan = (2. * f32::from(lane) + 1.) / f32::from(count) - 1.;
                audio.hit_sample_at(0, 1., pan);
            }
        }
    }
    fn strike(&mut self, t: f64, mask: u32, pressed: bool, audio: &mut Audio) {
        let next = if pressed {
            self.held | mask
        } else {
            self.held & !mask
        };
        if self.held == next {
            return;
        }
        let t = self.events.last().map_or(t, |e| t.max(e.0));
        self.hold(next);
        self.events.push(Strike(t, next));
        self.engine.input(t, next);
        if pressed {
            Self::sample(audio, mask, self.engine.keys());
        }
    }
    fn frame(
        &mut self,
        ctx: &Context,
        audio: &mut Audio,
        keys: &[u16],
        profile: &std::path::Path,
        settings: &mut ritsu_contracts::Settings,
    ) -> Cmd {
        use crate::native_hub::controls::{adjacent, Input, Session};
        let live = !self.replay;
        if live && !self.paused {
            crate::break_skip::offer(
                ctx,
                audio,
                settings,
                &self.engine.skips,
                self.engine.first_hit(),
                self.offset,
            );
        }
        let position = audio.position_ms() - self.offset;
        let command = self.controls.input(
            ctx,
            audio,
            settings,
            Session {
                mode: ritsu_contracts::profiles::Ruleset::Mania,
                replay: !live,
                paused: self.paused,
                position,
                end: self.engine.end(),
                first: self.engine.first_hit(),
                accuracy: self.engine.accuracy(),
                keys,
                dir: profile,
            },
            |forward| adjacent(&self.events, position, forward, |ev| ev.0),
        );
        let pause_after_input = matches!(command, Input::Pause);
        match command {
            Input::Exit(cmd) => return cmd,
            Input::Resume => {
                self.paused = false;
                audio.resume();
                if live {
                    audio.set_mania_input(Some(keys));
                }
            }
            Input::Seek(target, paused) => {
                self.paused = paused;
                if let Err(e) = self.seek(target, audio) {
                    self.message = e;
                }
            }
            _ => {}
        }
        let raw = if !self.done && !self.paused && !self.replay {
            audio.drain_mania_input()
        } else {
            None
        };
        let now = audio.position_ms() - self.offset;
        if !self.paused && !self.done {
            if self.replay {
                let previous = self.cursor;
                mania_playback::advance(&mut self.engine, &self.events, &mut self.cursor, now);
                for i in previous..self.cursor {
                    let event = self.events[i];
                    if event.1 & !self.held != 0 {
                        Self::sample(audio, event.1 & !self.held, self.engine.keys());
                    }
                    self.hold(event.1);
                }
            } else if let Some(raw) = raw {
                for ev in raw {
                    if let GameplayInputKind::Button { mask, pressed } = ev.kind {
                        self.strike((ev.ms - self.offset).min(now), mask, pressed, audio);
                    }
                }
            } else {
                ctx.input(|i| {
                    for ev in &i.events {
                        if let Event::Key {
                            key,
                            physical_key,
                            pressed,
                            repeat: false,
                            ..
                        } = ev
                        {
                            if let Some(k) = keys.iter().position(|v| {
                                Some(*v) == keyboard::fallback(physical_key.unwrap_or(*key))
                            }) {
                                self.strike(now, 1 << k, *pressed, audio);
                            }
                        }
                    }
                });
            }
            if pause_after_input {
                audio.pause();
                self.paused = true;
                if !self.replay {
                    self.strike(now, u32::MAX, false, audio);
                }
            }
            if !self.replay {
                self.engine.advance(now);
            }
            self.done = self.engine.finished(now);
            if self.done {
                self.paused = false;
                audio.pause();
                let s = self.score();
                if !self.replay {
                    self.message = match s.save(profile, &self.events) {
                        Ok(_) => "Saved locally".into(),
                        Err(e) => format!("Save failed · {e}"),
                    };
                }
                self.result = Some(s);
            }
            ctx.request_repaint();
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::from_rgb(22, 20, 35)))
            .show(ctx, |ui| self.draw(ui, now, keys, settings))
            .inner
    }
    fn draw(
        &self,
        ui: &mut egui::Ui,
        now: f64,
        keys: &[u16],
        settings: &ritsu_contracts::Settings,
    ) -> Cmd {
        let e = &self.engine;
        let r = ui.max_rect();
        let w = r.width();
        let s = (w / 1000.).min(r.height() / 500.).clamp(0.35, 2.);
        let p = ui.painter();
        if !self.done {
            let n = keys.len();
            let gap = if e.dual() { w * 0.035 } else { 0. };
            let lane = (64. * s).min((w * 0.94 - gap) / n as f32);
            let left = r.center().x - (lane * n as f32 + gap) / 2.;
            // Reserve the keycap strip above the lanes in upscroll, below in downscroll.
            let shift = if settings.mania_scroll_up {
                28. * s
            } else {
                0.
            };
            let top = r.top() + r.height() * 0.16 + shift;
            let bottom = r.top() + r.height() * 0.73 + shift;
            let (line, direction) = if settings.mania_scroll_up {
                (top, -1.)
            } else {
                (bottom, 1.)
            };
            // DrawableManiaRuleset.ComputeScrollTime (ppy, MIT), in map milliseconds.
            let range = 11485. * self.engine.rate / f64::from(settings.mania_scroll_speed);
            let x = |k: usize| left + (k as f32 + 0.5) * lane + if k >= n / 2 { gap } else { 0. };
            let y = |ms: f64| line - direction * (bottom - top) * ((ms - now) / range) as f32;
            let colour = |k: usize| {
                if k * 2 + 1 == n {
                    Color32::from_rgb(255, 195, 77)
                } else if k.min(n - 1 - k).is_multiple_of(2) {
                    Color32::from_rgb(231, 235, 255)
                } else {
                    Color32::from_rgb(109, 196, 255)
                }
            };
            for (k, key) in keys.iter().enumerate() {
                let pressed = self.held & (1 << k) != 0;
                let bg = if pressed {
                    Color32::from_rgb(67, 63, 95)
                } else {
                    Color32::from_rgb(35, 32, 49)
                };
                p.rect_filled(
                    Rect::from_min_max(
                        pos2(x(k) - lane / 2. + 1., top),
                        pos2(x(k) + lane / 2. - 1., bottom),
                    ),
                    0.,
                    bg,
                );
                let key_rect = Rect::from_center_size(
                    pos2(x(k), line + direction * 14. * s),
                    egui::vec2(lane - 2., 28. * s),
                );
                p.rect_filled(
                    key_rect,
                    2.,
                    if pressed {
                        colour(k)
                    } else {
                        Color32::from_rgb(55, 51, 75)
                    },
                );
                if settings.show_keys || self.replay {
                    p.with_clip_rect(key_rect).text(
                        key_rect.center(),
                        Align2::CENTER_CENTER,
                        ritsu_client::native_play::key_text(*key, Some(self.presses[k])),
                        FontId::proportional(17. * s),
                        if pressed { Color32::BLACK } else { colour(k) },
                    );
                }
            }
            let notes = p.with_clip_rect(Rect::from_min_max(
                pos2(left, top - 5. * s),
                pos2(w + r.left(), bottom + 5. * s),
            ));
            for (a, b, col, divisor) in e.visible_until(now + range * 1.05) {
                let k = col as usize;
                if k >= n || b < now - range * 0.05 {
                    continue;
                }
                let fade = |ms: f64| {
                    let d = ((ms - now) / self.engine.rate) as f32;
                    let mut alpha = 1f32;
                    if self.mods & 8 != 0 {
                        alpha *= ((d - 100.) / 240.).clamp(0., 1.);
                    }
                    if self.mods & (1 << 20) != 0 {
                        alpha *= ((660. - d) / 250.).clamp(0., 1.);
                    }
                    if self.mods & 1024 != 0 {
                        alpha *= ((460. - d) / 120.).clamp(0., 1.);
                    }
                    alpha
                };
                let note_colour = if settings.mania_timing_colours {
                    match divisor {
                        1 => Color32::WHITE,
                        2 => Color32::from_rgb(255, 90, 110),
                        3 => Color32::from_rgb(190, 130, 255),
                        4 => Color32::from_rgb(90, 180, 255),
                        6 => Color32::from_rgb(245, 180, 55),
                        8 => Color32::YELLOW,
                        12 => Color32::from_rgb(215, 145, 35),
                        16 => Color32::from_rgb(140, 90, 210),
                        _ => Color32::LIGHT_GREEN,
                    }
                } else {
                    colour(k)
                };
                let head = y(a.max(now));
                if b > a {
                    let tail = y(b);
                    let body = Rect::from_min_max(
                        pos2(x(k) - lane * 0.36, tail.min(head)),
                        pos2(x(k) + lane * 0.36, tail.max(head)),
                    );
                    notes.rect_filled(
                        body,
                        2.,
                        note_colour.gamma_multiply(0.58 * fade(b.min(now + 350.))),
                    );
                    notes.rect_filled(
                        Rect::from_center_size(pos2(x(k), tail), egui::vec2(lane - 4., 7. * s)),
                        2.,
                        note_colour.gamma_multiply(fade(b)),
                    );
                }
                notes.rect_filled(
                    Rect::from_center_size(pos2(x(k), head), egui::vec2(lane - 4., 12. * s)),
                    2.,
                    note_colour.gamma_multiply(fade(a)),
                );
            }
        }
        let mods = crate::native_hub::speed_label(names(self.mods), Some(e.rate));
        ritsu_client::native_play::Hud {
            title: &self.track.title,
            mode: format!("Mania {}K   {:.2}★   {}", e.keys(), e.stars, mods),
            score: e.score(),
            combo: e.combo,
            accuracy: e.accuracy(),
            health: e.health(),
            time: now,
            end: e.end(),
            counts: format!(
                "MAX {}   300 {}   200 {}   100 {}   50 {}   Miss {}",
                e.perfect, e.great, e.good, e.ok, e.meh, e.miss
            ),
            replay: self.replay,
            keys: &[],
            pressed: self.held,
            presses: &[],
        }
        .draw(ui, settings);
        Cmd::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MAP:&[u8]=b"osu file format v14\n[General]\nMode:3\n[Difficulty]\nCircleSize:4\nOverallDifficulty:5\nHPDrainRate:5\n[TimingPoints]\n0,500,4,2,1,50,1,0\n[HitObjects]\n64,96,1000,128,0,1800:0:0:0:0:\n448,96,1000,1,0\n";
    #[test]
    fn mania_mod_selection_is_valid() {
        for &(a, _) in MODS {
            for &(b, _) in MODS {
                let bits = toggle(a, b);
                ritsu_core::mania::validate_mods(bits).unwrap();
                assert_eq!(bits & b, b & if a == b { 0 } else { u32::MAX });
            }
        }
    }
    #[test]
    fn native_attempt_mania_restores_keys_and_exact_times() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let bytes = std::fs::read(app.lib.source(0).unwrap()).unwrap();
        let id = blake3::hash(&bytes).to_hex().to_string();
        let mods = KEY_FLAGS[3] | DS;
        let engine = Engine::with_mods(&bytes, mods).unwrap();
        let score = Score::from_engine(
            &engine,
            id.clone(),
            format!("{:x}", md5::compute(&bytes)),
            mods,
            engine.keys(),
        );
        let input = [Strike(101.125, 129), Strike(120.375, 0)];
        let path = score.save(&app.lib.dir, &input).unwrap();
        let mut audio = Audio::default();
        app.launch_request(
            ritsu_contracts::profiles::Ruleset::Mania,
            Request {
                source: Source::Convert(0),
                mods,
                rate: 1.,
                advanced: false,
                local: Some(path.clone()),
                results: true,
            },
            &mut audio,
        )
        .unwrap();
        // The results come without playing the song, and nothing is saved.
        let mut hub = app.mania.take().unwrap();
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while hub.results().is_none() {
            assert!(std::time::Instant::now() < until);
            let _ = Context::default().run(Default::default(), |ctx| {
                hub.frame(ctx, &mut audio, &app.lib, &mut app.settings);
            });
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let shown = hub.results().unwrap().0;
        assert!(shown.replay && shown.id == id);
        assert_eq!(scores::list(&app.lib.dir, &id).unwrap().len(), 1);
        app.launch_request(
            ritsu_contracts::profiles::Ruleset::Mania,
            Request {
                source: Source::Convert(0),
                mods,
                rate: 1.,
                advanced: false,
                local: Some(path),
                results: false,
            },
            &mut audio,
        )
        .unwrap();
        let mut hub = app.mania.take().unwrap();
        let data = hub.loading.take().unwrap().join().unwrap().unwrap();
        let replay = data.recording.unwrap();
        assert_eq!(replay.events, input);
        assert_eq!(replay.keys, 8);
        assert_eq!(replay.mods, mods);
        assert_eq!(data.prepared.unwrap().keys(), replay.keys);
    }

    #[test]
    fn direct_mania_preselects_conversion_and_key_mods() {
        use ritsu_contracts::profiles::Ruleset;
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let mut audio = Audio::default();
        let source = || Source::Convert(0);
        assert!(app
            .launch_mode(Ruleset::Mania, source(), 8 | (1 << 20), false, &mut audio)
            .is_err());
        assert!(app.mania.is_none());
        let mods = KEY_FLAGS[3] | DS;
        app.launch_mode(Ruleset::Mania, source(), mods, false, &mut audio)
            .unwrap();
        let mut hub = app.mania.take().unwrap();
        assert!(hub.direct && hub.scan.is_none() && hub.choice == Choice::Convert(0));
        assert_eq!(hub.mods, mods);
        let data = hub.loading.take().unwrap().join().unwrap().unwrap();
        assert_eq!(data.prepared.unwrap().keys(), 8);
    }

    #[test]
    fn mania_pause_focus_and_resume() {
        let mut audio = Audio::default();
        audio.start_silent(false);
        let ctx = Context::default();
        let mut m = Audio::default();
        let dir = tempfile::tempdir().unwrap();
        let demo = crate::library::demo(dir.path()).unwrap();
        let mut lib = Library::new(dir.path().into());
        lib.scan(&demo).unwrap();
        m.prepare_music(&lib.load_chart(0).unwrap().audio).unwrap();
        let track = Arc::new(Track {
            title: "Test".into(),
            bytes: MAP.to_vec(),
            id: blake3::hash(MAP).to_hex().to_string(),
            md5: format!("{:x}", md5::compute(MAP)),
            offset: 0,
            music: m.into_prepared().unwrap(),
            cue: 0.,
            keys: 4,
            stars: 0.,
        });
        let mut game = Game {
            track,
            mods: 0,
            engine: Engine::new(MAP).unwrap(),
            offset: 0.,
            controls: Default::default(),
            paused: false,
            done: false,
            replay: false,
            events: vec![],
            cursor: 0,
            held: 0,
            presses: [0; 32],
            result: None,
            message: String::new(),
        };
        let mut run = |game: &mut Game, key: Key, focused: bool| {
            let mut cmd = Cmd::Stay;
            let input = egui::RawInput {
                focused,
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(640., 360.),
                )),
                events: [true, false]
                    .into_iter()
                    .map(|pressed| Event::Key {
                        key,
                        physical_key: Some(key),
                        pressed,
                        repeat: false,
                        modifiers: Default::default(),
                    })
                    .collect(),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                cmd = game.frame(
                    ctx,
                    &mut audio,
                    &[68, 70, 74, 75],
                    dir.path(),
                    &mut Default::default(),
                )
            });
            cmd
        };
        run(&mut game, Key::Escape, true);
        assert!(game.paused);
        run(&mut game, Key::Escape, true);
        assert!(!game.paused);
        run(&mut game, Key::D, false);
        assert!(game.paused);
        run(&mut game, Key::Escape, true);
        assert!(!game.paused);
    }

    #[test]
    fn mania_result_and_watch_write_only_once() {
        let dir = tempfile::tempdir().unwrap();
        let demo = crate::library::demo(dir.path()).unwrap();
        let native = demo.join("chord.osu");
        std::fs::write(
            &native,
            String::from_utf8(MAP.to_vec())
                .unwrap()
                .replace("Mode:3", "Mode:3\nAudioFilename:pulse.wav"),
        )
        .unwrap();
        let mut app = App::new(dir.path().into(), Some(demo)).unwrap();
        let mut audio = Audio::default();
        app.command(ritsu_contracts::Action::ManiaPractice, &mut audio)
            .unwrap();
        let hub = app.mania.as_mut().unwrap();
        hub.native = hub.scan.take().unwrap().join().unwrap().unwrap();
        assert_eq!(hub.native.len(), 1);
        hub.select(Choice::Native(0), &app.lib);
        let data = hub.loading.take().unwrap().join().unwrap().unwrap();
        let track = data.track.clone();
        let id = track.id.clone();
        hub.data = Some(data);
        hub.filter = "native".into();
        hub.preview_attempted = true;
        let ctx = Context::default();
        let mut draw = |hub: &mut Hub, audio: &mut Audio| {
            let input = egui::RawInput {
                focused: true,
                screen_rect: Some(Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(640., 360.),
                )),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                assert!(!hub.frame(ctx, audio, &app.lib, &mut app.settings));
            });
        };
        draw(hub, &mut audio);
        assert_eq!(hub.filtered.len(), 1);
        let mut game = Game {
            engine: Engine::new(&track.bytes).unwrap(),
            track,
            mods: 0,
            offset: 0.,
            controls: Default::default(),
            paused: false,
            done: false,
            replay: false,
            events: vec![],
            cursor: 0,
            held: 0,
            presses: [0; 32],
            result: None,
            message: String::new(),
        };
        game.strike(1000.125, 1, true, &mut audio);
        game.strike(1000.125, 8, true, &mut audio);
        game.strike(1050., 8, false, &mut audio);
        game.strike(1800., 1, false, &mut audio);
        audio.start_silent(false);
        audio.seek_with_lead_in(3000.);
        hub.game = Some(game);
        draw(hub, &mut audio);
        draw(hub, &mut audio);
        let game = hub.game.as_mut().unwrap();
        let score = game.result.take().unwrap();
        assert_eq!((score.perfect, score.miss), (3, 0));
        let history = scores::list(dir.path(), &id).unwrap();
        assert_eq!(history.len(), 1);
        let replay = scores::read(&history[0].1, &id).unwrap();
        game.events = replay.events;
        game.replay = true;
        game.done = false;
        game.seek(1350., &mut audio).unwrap();
        assert_eq!(game.held, 1);
        audio.seek_with_lead_in(3000.);
        audio.resume();
        draw(hub, &mut audio);
        let result = hub.game.as_ref().unwrap().result.as_ref().unwrap();
        assert_eq!(
            (result.score, result.pp, result.perfect),
            (score.score, score.pp, score.perfect)
        );
        assert_eq!(scores::list(dir.path(), &id).unwrap().len(), 1);
        hub.game = None;
        hub.select(Choice::Convert(0), &app.lib);
        let converted = hub.loading.take().unwrap().join().unwrap().unwrap();
        assert_ne!(converted.track.id, id);
        assert!(converted.history.is_empty());
        assert_eq!(
            Engine::with_mods(&converted.track.bytes, KEY_FLAGS[3])
                .unwrap()
                .keys(),
            4
        );
    }
}
