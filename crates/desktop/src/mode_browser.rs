//! A projected row number is never an index into the standard library.
use crate::{
    mode_index::{self, Index, Source},
    mode_launch, Action, App, Audio, Library, Screen,
};
use egui::Context;
use ritsu_client::PreparedBackground;
use ritsu_contracts::{profiles::Ruleset, MapInfo};
use ritsu_framework::PreparedAudio;
use std::{
    path::{Path, PathBuf},
    thread::JoinHandle,
    time::Duration,
};

struct Job<T>(u64, JoinHandle<Result<T, String>>);
type Media = (PathBuf, PreparedAudio, PreparedBackground);
#[derive(Default)]
pub(super) struct Browser {
    pub(super) mode: Option<Ruleset>,
    pub(super) projection: Option<Library>,
    bits: [u32; 4],
    speeds: [Option<f64>; 4],
    selected: usize,
    // Read-only rows while a new projection is being calculated.
    previous: Option<(Vec<MapInfo>, usize, u64)>,
    /// The file of its selected row.
    before: Option<Source>,
    prefer: Option<PathBuf>,
    revision: u64,
    library: u64,
    index: Option<Vec<Source>>,
    scan: Option<Job<Index>>,
    generation: u64,
    pending: Option<Job<Media>>,
    ready: Option<(PathBuf, PreparedAudio)>,
    retained: Option<(PathBuf, PreparedAudio)>,
    requested: bool,
    pub(super) refresh_after_play: bool,
    /// Goes up when the plays of a mode may have changed.
    pub(super) plays: u64,
}
type Rows<'a> = (&'a [MapInfo], usize, u64, Option<&'a Path>);
impl Browser {
    pub fn active(&self) -> bool {
        self.mode.is_some()
    }
    pub fn view(&self) -> (&[MapInfo], usize, u64, Option<&Path>) {
        let maps = self
            .projection
            .as_ref()
            .map_or(&[][..], |idx| idx.maps.as_slice());
        (
            maps,
            self.selected,
            self.revision | (1 << 31),
            maps.get(self.selected)
                .and_then(|m| m.catalogue.thumbnail.as_deref()),
        )
    }
    pub(super) fn replay_source(&self, mode: Ruleset, id: &str) -> Option<Source> {
        if self.mode != Some(mode) {
            return None;
        }
        let index = self.projection.as_ref()?.ids.iter().position(|v| v == id)?;
        self.index.as_ref()?.get(index).cloned()
    }
    pub(super) fn source(&self) -> Option<&Source> {
        self.index.as_ref()?.get(self.selected)
    }
    pub(super) fn row(&self, row: usize) -> Option<&Source> {
        self.index.as_ref()?.get(row)
    }
    /// Also while the same rows are worked out again with other mods.
    pub(super) fn current(&self) -> Option<&Source> {
        self.source().or(self.before.as_ref())
    }
    fn invalidate_media(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.requested = false;
        self.ready = None;
    }
    pub(super) fn preparing(&self) -> bool {
        self.active() && self.index.is_none()
    }
    pub(super) fn previous_view(&self) -> Option<Rows<'_>> {
        let (maps, selected, rev) = self.previous.as_ref()?;
        Some((
            maps,
            *selected,
            *rev,
            maps.get(*selected)?.catalogue.thumbnail.as_deref(),
        ))
    }
    fn reproject(&mut self, dir: &Path) {
        let previous = if !self.active() {
            None
        } else if self.index.is_some() {
            self.projection
                .take()
                .map(|p| (p.maps, self.selected, self.revision | (1 << 31)))
        } else {
            self.previous.take()
        };
        let before = self.current().cloned();
        self.invalidate(dir);
        self.previous = previous;
        self.before = before;
    }
    /// Back to osu!, forgetting what was on its way.
    pub(super) fn leave(&mut self, dir: &Path) {
        self.mode = None;
        self.invalidate(dir);
        self.scan = None;
        self.pending = None;
        self.prefer = None;
        self.retained = None;
    }
    fn invalidate(&mut self, dir: &Path) {
        self.previous = None;
        self.before = None;
        self.plays += u64::from(self.refresh_after_play);
        self.refresh_after_play = false;
        self.projection = self.active().then(|| Library::new(dir.to_owned()));
        self.index = None;
        self.selected = 0;
        self.revision = self.revision.wrapping_add(1);
        self.invalidate_media();
    }
}
impl App {
    pub(super) fn browser_library(&self) -> &Library {
        self.modes.projection.as_ref().unwrap_or(&self.lib)
    }
    pub(super) fn browser_revision(&self) -> u64 {
        if self.modes.active() {
            self.modes.view().2
        } else {
            self.lib.page_revision(self.link.revision)
        }
    }
    pub(super) fn browser_selected(&self) -> usize {
        if self.modes.active() {
            self.modes.selected
        } else {
            self.selected
        }
    }
    fn mode_path(&self) -> Option<PathBuf> {
        match self.modes.source()? {
            Source::Native(e) => Some(e.path.clone()),
            Source::Convert(i) => self.lib.files.get(*i).cloned(),
        }
    }
    pub(super) fn switch_mode(&mut self, mode: Ruleset) -> Result<(), String> {
        if self.screen != Screen::Select || self.launch.is_some() {
            return Ok(());
        }
        let old = self.modes.mode.unwrap_or(Ruleset::Osu);
        if old == mode {
            return Ok(());
        }
        self.modes.prefer = if self.modes.active() {
            self.mode_path().or_else(|| self.modes.prefer.clone())
        } else {
            self.lib.files.get(self.selected).cloned()
        };
        if self.modes.library == self.link.revision {
            if let Some(Source::Convert(i)) = self.modes.source() {
                self.selected = *i;
            }
        }
        let retained = if self.modes.active() {
            self.modes
                .ready
                .take()
                .or_else(|| self.modes.retained.take())
        } else {
            self.loader
                .preview(self.link.revision, self.selected)
                .map(|(path, music, _)| (path.to_owned(), music.clone()))
        };
        self.modes.retained = if mode != Ruleset::Osu && self.modes.prefer.is_some() {
            retained
        } else {
            None
        };
        self.modes.mode = (mode != Ruleset::Osu).then_some(mode);
        self.commands = Default::default();
        self.modes.library = self.link.revision;
        self.modes.reproject(&self.lib.dir);
        // Preserve the live mixer and background until the new selection resolves.
        // Preview::track switches only when the resolved audio path changes.
        self.loader.invalidate();
        self.ui.select_ruleset(
            mode,
            self.modes.bits[mode as usize],
            mode_launch::mods(mode),
        );
        self.ui.set_mode_rate(self.mode_rate());
        Ok(())
    }
    pub(super) fn toggle_mode_mod(&mut self, bit: u32) -> Result<(), String> {
        let Some(mode) = self.modes.mode else {
            return Ok(());
        };
        let current = self.modes.bits[mode as usize];
        let bits = if bit == 0 {
            0
        } else {
            mode_launch::toggle(mode, current, bit)
        };
        if bit & (ritsu_contracts::mods::HT | ritsu_contracts::mods::NC) != 0 || bit == 0 {
            self.set_mode_bits(bits);
            Ok(())
        } else {
            self.set_mode_config(bits, self.mode_rate())
        }
    }
    pub(super) fn mode_bits(&self) -> u32 {
        self.modes
            .mode
            .map_or(0, |mode| self.modes.bits[mode as usize])
    }
    pub(super) fn set_mode_bits(&mut self, bits: u32) {
        self.update_mode(bits, None);
    }
    pub(super) fn mode_rate(&self) -> f64 {
        self.modes
            .mode
            .and_then(|m| self.modes.speeds[m as usize])
            .unwrap_or_else(|| ritsu_contracts::mods::native_rate(self.mode_bits()))
    }
    pub(super) fn set_mode_rate(&mut self, rate: f64) -> Result<(), String> {
        self.set_mode_config(mode_launch::speed_bits(self.mode_bits(), rate), rate)
    }
    /// All its mods at once, and its speed.
    pub(super) fn set_mode_config(&mut self, bits: u32, rate: f64) -> Result<(), String> {
        use ritsu_contracts::mods::{native_rate, validate_native_rate};
        validate_native_rate(bits, rate)?;
        self.update_mode(bits, (rate != native_rate(bits)).then_some(rate));
        Ok(())
    }
    /// Plays the chosen row with these mods. The rows, still those of the
    /// mods before, are worked out again after the play.
    pub(super) fn play_mode_with(
        &mut self,
        bits: u32,
        rate: f64,
        audio: &mut Audio,
    ) -> Result<(), String> {
        use ritsu_contracts::mods::{native_rate, validate_native_rate};
        validate_native_rate(bits, rate)?;
        let Some(mode) = self.modes.mode else {
            return Ok(());
        };
        let i = mode as usize;
        let before = (self.modes.bits[i], self.modes.speeds[i]);
        self.modes.bits[i] = bits;
        self.modes.speeds[i] = (rate != native_rate(bits)).then_some(rate);
        let played = self.mode_action(Action::Play, audio);
        if played.is_err() {
            (self.modes.bits[i], self.modes.speeds[i]) = before;
        }
        self.ui
            .select_ruleset(mode, self.mode_bits(), mode_launch::mods(mode));
        self.ui.set_mode_rate(self.mode_rate());
        played
    }
    fn update_mode(&mut self, bits: u32, speed: Option<f64>) {
        let Some(mode) = self.modes.mode else { return };
        if self.mode_bits() != bits || self.modes.speeds[mode as usize] != speed {
            if self.modes.index.is_some() {
                self.modes.prefer = self.mode_path();
                self.modes.retained = self.modes.ready.take();
            }
            self.modes.bits[mode as usize] = bits;
            self.modes.speeds[mode as usize] = speed;
            self.modes.reproject(&self.lib.dir);
            self.ui.select_ruleset(mode, bits, mode_launch::mods(mode));
            self.ui.set_mode_rate(self.mode_rate());
        }
    }
    pub(super) fn tick_mode_index(&mut self) -> Result<(), String> {
        let Some(mode) = self.modes.mode else {
            return Ok(());
        };
        if self.modes.library != self.link.revision {
            self.commands = Default::default();
            self.modes.library = self.link.revision;
            self.modes.prefer = None;
            self.modes.retained = None;
            self.modes.invalidate(&self.lib.dir);
            self.preview.rest();
        }
        if self.modes.refresh_after_play {
            self.modes.invalidate(&self.lib.dir);
        }
        if self.modes.index.is_some() || self.link.busy() {
            return Ok(());
        }
        if let Some(Job(_, task)) = &self.modes.scan {
            if !task.is_finished() {
                return Ok(());
            }
            let Job(token, handle) = self.modes.scan.take().unwrap();
            if token == self.modes.revision {
                let result = handle
                    .join()
                    .unwrap_or_else(|_| Err("Index worker failed".into()));
                let idx = result.unwrap_or_else(|e| {
                    self.ui.warn(e);
                    Index {
                        maps: vec![],
                        ids: vec![],
                        rows: vec![],
                    }
                });
                let retained = self.modes.retained.take();
                if let Some(path) = self.modes.prefer.take() {
                    let matched = idx.rows.iter().position(|row| match row {
                        Source::Native(e) => e.path == path,
                        Source::Convert(i) => self.lib.files.get(*i) == Some(&path),
                    });
                    self.modes.selected = matched.unwrap_or_default();
                    if matched.is_some() && retained.is_some() {
                        self.modes.ready = retained;
                        self.modes.requested = true;
                    }
                }
                if idx.rows.is_empty() {
                    self.preview.stop();
                    self.ui.set_background(None);
                }
                // This library only maps UI rows to persistent identities. Gameplay
                // still resolves assets through Source and its original store.
                let mut projection = Library::new(self.lib.dir.clone());
                projection.files = idx
                    .rows
                    .iter()
                    .map(|r| match r {
                        Source::Native(e) => e.path.clone(),
                        Source::Convert(i) => self.lib.files[*i].clone(),
                    })
                    .collect();
                projection.covers = idx
                    .maps
                    .iter()
                    .map(|m| m.catalogue.thumbnail.clone())
                    .collect();
                projection.maps = idx.maps;
                projection.ids = idx.ids;
                self.modes.projection = Some(projection);
                self.modes.previous = None;
                self.modes.before = None;
                self.modes.index = Some(idx.rows);
                self.modes.revision = self.modes.revision.wrapping_add(1);
                return Ok(());
            }
        }
        let mods = self.modes.bits[mode as usize];
        let rate = self.mode_rate();
        let (dir, link, folder) = (
            self.lib.dir.clone(),
            self.link.root.clone(),
            self.native_folder.clone(),
        );
        let standard = self.lib.maps.clone();
        let files = self.lib.files.clone();
        let store = self.lib.linked.clone();
        let others = self.lib.others.clone();
        let linked: Vec<_> = (0..files.len())
            .map(|i| self.lib.linked_for(i).is_some())
            .collect();
        let task = std::thread::Builder::new()
            .name("song-index".into())
            .spawn(move || {
                let sources = files
                    .iter()
                    .zip(linked)
                    .map(|(p, linked)| {
                        if linked {
                            let own = others.get(p).and_then(|extra| extra.store.as_ref());
                            own.or(store.as_ref())?.resolve(p).ok()
                        } else {
                            p.canonicalize().ok().filter(|v| v == p)
                        }
                    })
                    .collect();
                let favorites = crate::favorites::read(&dir).unwrap_or_default();
                let mut index =
                    mode_index::build(mode, (mods, rate), dir, link, folder, standard, sources)?;
                for (map, row) in index.maps.iter_mut().zip(&index.rows) {
                    map.favorite = favorites.contains(match row {
                        Source::Native(e) => &e.path,
                        Source::Convert(i) => &files[*i],
                    });
                }
                Ok(index)
            })
            .map_err(|e| e.to_string())?;
        self.modes.scan = Some(Job(self.modes.revision, task));
        Ok(())
    }
    fn mode_media(&mut self, audio: &mut Audio) -> Result<(), String> {
        let cmd = self.ui.take_transport();
        let enabled = self.ui.preview_enabled() && !self.link.busy();
        if self.link.busy() {
            self.preview.rest();
        } else if !enabled {
            self.preview.stop();
        }
        if let Some(Job(_, task)) = &self.modes.pending {
            if !task.is_finished() {
                return Ok(());
            }
            let Job(token, handle) = self.modes.pending.take().unwrap();
            if token == self.modes.generation {
                let (path, music, bg) = handle.join().map_err(|_| "Preview worker failed")??;
                self.ui.install_background(bg);
                self.modes.ready = Some((path, music));
            }
        }
        if !self.modes.requested {
            let Some(source) = self.modes.source().cloned() else {
                return Ok(());
            };
            self.modes.requested = true;
            let lib = match &source {
                Source::Convert(i) => Some(self.lib.selection(*i)?),
                _ => None,
            };
            let handle = std::thread::Builder::new()
                .name("song-media".into())
                .spawn(move || {
                    let (path, cover) = match source {
                        Source::Native(e) => {
                            e.read()?;
                            (e.audio, e.cover)
                        }
                        Source::Convert(_) => {
                            let chart = lib.unwrap().load_chart(0)?;
                            (chart.audio, chart.background)
                        }
                    };
                    let mut decoder = Audio::default();
                    decoder.prepare_music(&path)?;
                    Ok((
                        path,
                        decoder.into_prepared()?,
                        PreparedBackground::load(cover.as_deref()),
                    ))
                })
                .map_err(|e| e.to_string())?;
            self.modes.pending = Some(Job(self.modes.generation, handle));
        }
        if let Some((path, music)) = &self.modes.ready {
            let offset = self.modes.view().0[self.modes.selected]
                .difficulty
                .as_ref()
                .map_or(0., |d| d.preview_ms);
            if enabled {
                self.preview.track(
                    audio,
                    path,
                    music,
                    offset,
                    cmd,
                    ritsu_framework::MusicRate::native(self.mode_bits(), self.mode_rate()),
                )?;
            }
        }
        Ok(())
    }
    pub(super) fn mode_action(&mut self, action: Action, audio: &mut Audio) -> Result<(), String> {
        let Some(mode) = self.modes.mode else {
            return Ok(());
        };
        match action {
            Action::None => {}
            Action::Select(i) => {
                if i != self.modes.selected && i < self.modes.view().0.len() {
                    self.modes.selected = i;
                    self.modes.invalidate_media();
                }
            }
            Action::Favorite(i) => {
                let Some(index) = &mut self.modes.projection else {
                    return Ok(());
                };
                let Some(source) = self.modes.index.as_ref().and_then(|rows| rows.get(i)) else {
                    return Ok(());
                };
                index.maps[i].favorite = match source {
                    Source::Native(e) => crate::favorites::toggle_path(&self.lib.dir, &e.path)?,
                    Source::Convert(row) => {
                        self.favorites.toggle(&mut self.lib, *row)?;
                        self.filter_revision = self.filter_revision.wrapping_add(1);
                        self.lib.maps[*row].favorite
                    }
                };
                self.modes.revision = self.modes.revision.wrapping_add(1 << 32);
            }
            Action::Play | Action::Replay | Action::ModeAdvanced => {
                let Some(source) = self.modes.source().cloned() else {
                    return Ok(());
                };
                self.preview.stop();
                self.ui.set_transport(None);
                self.launch_mode(
                    mode,
                    source,
                    self.modes.bits[mode as usize],
                    !matches!(action, Action::Play),
                    audio,
                )?;
                // Keep the projection for results, including the selected row's
                // persistent key. Rebuild history when Song Select resumes.
                self.modes.prefer = self.mode_path();
                self.modes.refresh_after_play = true;
                self.modes.invalidate_media();
            }
            Action::PlayRow(row) => {
                self.mode_action(Action::Select(row), audio)?;
                self.mode_action(Action::Play, audio)?;
            }
            Action::ModeMod(bit) => self.toggle_mode_mod(bit)?,
            Action::ModeMods(bits, rate) => self.set_mode_config(bits, rate)?,
            Action::ChooseMode(next) => self.switch_mode(next)?,
            Action::Bar(_)
            | Action::SongSelect(_)
            | Action::ProfileLook(_)
            | Action::Page(_)
            | Action::ShowConverted(_)
            | Action::HideDifficulty
            | Action::Simulate
            | Action::Palette
            | Action::PlayerProfile
            | Action::Workshop
            | Action::Speedrun
            | Action::NativeReplay(..)
            | Action::Collection(_)
            | Action::Queue(_)
            | Action::Catalogue(_)
            | Action::ImportOsz(_)
            | Action::Twitch(_)
            | Action::Settings(_)
            | Action::Client(_)
            | Action::Skin(_)
            | Action::Local(_)
            | Action::Precalc(_)
            | Action::RenameSkin(_)
            | Action::PinSkin
            | Action::RemoveSkin
            | Action::ExportSkin(_) => self.command(action, audio)?,
            _ => {
                self.switch_mode(Ruleset::Osu)?;
                self.command(action, audio)?;
            }
        }
        Ok(())
    }
    pub(super) fn mode_frame(&mut self, ctx: &Context, audio: &mut Audio) {
        if !self.link.busy() {
            self.poll_catalogue();
        }
        if let Err(e) = self.tick_mode_index() {
            self.ui.warn(e);
        }
        self.sync_hidden();
        self.sync_queue();
        if self.modes.index.is_some() {
            self.resume_mode_queue(audio);
            if self.practice.is_some() || self.catch.is_some() || self.mania.is_some() {
                return;
            }
        }
        let rev = self.browser_revision();
        if let Some(snapshot) = self
            .collections
            .sync(self.modes.projection.as_ref().unwrap_or(&self.lib), rev)
        {
            self.ui.set_collections(snapshot);
        }
        if let Err(e) = self.mode_media(audio) {
            self.preview.stop();
            self.ui.warn(e);
        }
        self.ui.set_transport(self.preview.status());
        if self.modes.index.is_none() {
            ctx.set_cursor_icon(egui::CursorIcon::Progress);
        }
        if self.modes.index.is_none() || self.modes.pending.is_some() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        if self.sessions.open() {
            ritsu_client::underlay(ctx, || self.draw(ctx));
            self.show_session_dialog(ctx);
            return;
        }
        if self.modes.index.is_some() && self.commands_frame(ctx, audio) {
            return;
        }
        if self.modes.preparing() && !self.link.busy() && !self.ui.settings_open() {
            // The mods do not depend on the rows: several can be chosen quickly.
            if self.ui.choosing_mods() {
                if let action @ Action::ModeMods(..) = self.draw(ctx) {
                    if let Err(e) = self.mode_action(action, audio) {
                        self.ui.warn(e);
                    }
                }
                return;
            }
            // Never route input for an old row to a different ruleset.
            ritsu_client::underlay(ctx, || self.draw(ctx));
            return;
        }
        let action = self.draw(ctx);
        if self.ui.is_home() {
            let _ = self.switch_mode(Ruleset::Osu);
            self.ui.home();
            return;
        }
        if let Err(e) = self.mode_action(action, audio) {
            self.ui.warn(e);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wait(app: &mut App) {
        let start = std::time::Instant::now();
        while app.modes.index.is_none() {
            app.tick_mode_index().unwrap();
            assert!(start.elapsed() < Duration::from_secs(30));
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    #[test]
    fn mixed_collection_preserves_hidden_native_and_resolves_converts() {
        use ritsu_contracts::collections::Edit;
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let mut audio = Audio::default();
        let source = app.lib.source(0).unwrap();
        let native = source.with_file_name("native.osu");
        std::fs::write(
            &native,
            std::fs::read_to_string(&source)
                .unwrap()
                .replace("Mode: 0", "Mode: 1")
                .replace("Title:", "Title:NativeFixture "),
        )
        .unwrap();
        app.native_folder = Some(native.parent().unwrap().to_owned());
        app.switch_mode(Ruleset::Taiko).unwrap();
        wait(&mut app);
        let rev = app.browser_revision();
        let lib = app.modes.projection.as_ref().unwrap();
        let converted = lib.files.iter().position(|f| f == &source).unwrap();
        assert_ne!(converted, 0);
        app.collections.sync(lib, rev).unwrap();
        let id = app
            .collections
            .edit(lib, rev, Edit::Create(None, "Mixed".into()))
            .unwrap()
            .unwrap();
        app.mode_action(
            Action::Collection(Edit::Put(id, vec![0, converted])),
            &mut audio,
        )
        .unwrap();
        app.switch_mode(Ruleset::Osu).unwrap();
        let snapshot = app
            .collections
            .sync(&app.lib, app.browser_revision())
            .unwrap();
        assert_eq!(
            snapshot.rows[0].maps.iter().copied().collect::<Vec<_>>(),
            [0]
        );
        app.switch_mode(Ruleset::Taiko).unwrap();
        wait(&mut app);
        let snapshot = app
            .collections
            .sync(
                app.modes.projection.as_ref().unwrap(),
                app.browser_revision(),
            )
            .unwrap();
        assert_eq!(snapshot.rows[0].maps.len(), 2);
    }
    #[test]
    fn profile_opens_in_selected_mode() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().into(), None).unwrap();
        let mut audio = Audio::default();
        for mode in [Ruleset::Taiko, Ruleset::Catch, Ruleset::Mania] {
            app.switch_mode(mode).unwrap();
            app.mode_action(Action::PlayerProfile, &mut audio).unwrap();
            assert!(app.ui.profile_open());
            assert_eq!(app.modes.mode, Some(mode));
            app.ui.home();
        }
    }
    #[test]
    fn mods_chosen_quickly_all_count() {
        use egui::{Key, Modifiers};
        use ritsu_contracts::mods::{HD, HR};
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().to_owned(), None).unwrap();
        let mut audio = Audio::default();
        let ctx = Context::default();
        app.switch_mode(Ruleset::Mania).unwrap();
        wait(&mut app);
        let mut frame = |app: &mut App, key: Option<Key>| {
            let press = |key, pressed| egui::Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            };
            let size = egui::vec2(1920., 1080.);
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events: key.map_or(vec![], |k| vec![press(k, true), press(k, false)]),
                focused: true,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.mode_frame(ctx, &mut audio));
        };
        app.ui.reveal_map();
        frame(&mut app, None);
        frame(&mut app, None);
        frame(&mut app, Some(Key::F1));
        frame(&mut app, None);
        assert!(app.ui.choosing_mods());
        frame(&mut app, Some(Key::A));
        assert_eq!(app.mode_bits(), HR);
        assert!(app.modes.preparing());
        frame(&mut app, Some(Key::F));
        assert_eq!(app.mode_bits(), HR | HD);
        // Any other key still waits for the new rows.
        frame(&mut app, Some(Key::Enter));
        assert!(app.mania.is_none() && app.modes.preparing());
        app.modes.invalidate(&app.lib.dir);
    }
    #[test]
    fn the_chosen_mods_are_worked_out_before_the_new_rows() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().to_owned(), None).unwrap();
        let ctx = Context::default();
        app.switch_mode(Ruleset::Mania).unwrap();
        wait(&mut app);
        app.ui.reveal_map();
        let answer = |app: &mut App, harder: bool| {
            let start = std::time::Instant::now();
            loop {
                app.song_frame(&ctx);
                let known = app.ui.song_insight();
                if known.is_some_and(|i| (i.now.hp > i.plain.hp) == harder) {
                    return;
                }
                assert!(start.elapsed() < Duration::from_secs(10), "{harder}");
                std::thread::sleep(Duration::from_millis(5));
            }
        };
        answer(&mut app, false);
        app.set_mode_config(ritsu_contracts::mods::HR, 1.).unwrap();
        app.song_frame(&ctx);
        assert!(app.ui.song_insight().is_none(), "not the former numbers");
        answer(&mut app, true);
        assert!(app.modes.preparing());
        app.modes.invalidate(&app.lib.dir);
    }
    #[test]
    fn rapid_switch_rejects_stale_rows_and_preserves_standard() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(dir.path().to_owned(), None).unwrap();
        let mut audio = Audio::default();
        let ctx = Context::default();
        let files = app.lib.files.clone();
        app.switch_mode(Ruleset::Taiko).unwrap();
        app.tick_mode_index().unwrap();
        for mode in [Ruleset::Mania, Ruleset::Catch, Ruleset::Taiko] {
            app.switch_mode(mode).unwrap();
            let _ = ctx.run(Default::default(), |ctx| {
                app.draw(ctx);
            });
            wait(&mut app);
            let row = app.modes.view().0.first().expect("demo conversion");
            assert!(row.catalogue.converted);
            assert_eq!(row.catalogue.keys.is_some(), mode == Ruleset::Mania);
            let _ = ctx.run(Default::default(), |ctx| {
                app.draw(ctx);
            });
            let bit = mode_launch::mods(mode)[0].0;
            app.toggle_mode_mod(bit).unwrap();
            assert!(app.modes.preparing());
            assert!(!app.modes.previous_view().unwrap().0.is_empty());
            wait(&mut app);
            assert!(app.modes.previous_view().is_none());
            assert!(!app.modes.view().0.is_empty());
            app.toggle_mode_mod(0).unwrap();
            wait(&mut app);
        }
        app.mode_action(Action::Favorite(0), &mut audio).unwrap();
        assert!(app.modes.view().0[0].favorite);
        app.switch_mode(Ruleset::Osu).unwrap();
        assert!(!app.modes.active());
        assert!(app.lib.maps[app.selected].favorite);
        assert_eq!(app.lib.files, files);
    }
}
